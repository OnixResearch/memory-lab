//! Deterministic fixture generator, disjoint training split, and private
//! non-Markovian ground-truth memory-decay simulator for
//! OnixResearch/memory-lab#22.
//!
//! IMPORTANT: The ground-truth simulator (`GroundTruthItemSim`) is strictly
//! private to fixture generation and is NEVER exposed to any candidate arm.

use std::collections::BTreeMap;

use crate::rwkv_retrievability::{
    clamp_finite, ensure_finite, RetentionBudget, ReviewOutcome, RwkvCheckpoint, RwkvEvent,
    RwkvProbeCategory, RwkvProbeSpec, RwkvQueryCategory, RwkvQuerySpec, RwkvSuite,
    RWKV_RETRIEVABILITY_SUITE_ID,
};
use crate::sha256::sha256_hex;

pub const DEFAULT_TRAINING_SEED: u64 = 0x517c_c1b7_2722_0a95;
pub const DEFAULT_EVAL_SEED: u64 = 0x2026_0022_cafe_0001;

/// Deterministic SplitMix64 PRNG (pure, dependency-free).
#[derive(Clone, Debug)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Deterministic uniform float in `[0.0, 1.0)`.
    pub fn next_unit_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) / ((1u64 << 53) as f64)
    }

    pub fn next_range(&mut self, lo: u64, hi_exclusive: u64) -> u64 {
        if hi_exclusive <= lo {
            return lo;
        }
        lo + (self.next_u64() % (hi_exclusive - lo))
    }
}

// ---------------------------------------------------------------------------
// Private non-Markovian ground-truth memory simulator (no inverse crime)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct GroundTruthItemSim {
    last_tick: u64,
    synaptic_tag: f64,
    protein_consolidation: f64,
    lapse_scar: f64,
    slow_stability: f64,
}

impl GroundTruthItemSim {
    fn new(start_tick: u64) -> Self {
        Self {
            last_tick: start_tick,
            synaptic_tag: 1.0,
            protein_consolidation: 0.05,
            lapse_scar: 0.0,
            slow_stability: 12.0,
        }
    }

    fn observe_review(
        &mut self,
        tick: u64,
        outcome: ReviewOutcome,
        interference_events: usize,
    ) -> Result<(), String> {
        let dt = tick.saturating_sub(self.last_tick) as f64;
        let tag_decay = (-dt / 4.0).exp();
        let cons_decay = (-dt / self.slow_stability).exp();
        self.synaptic_tag = ensure_finite(self.synaptic_tag * tag_decay, "gt_tag_decay")?;
        self.protein_consolidation =
            ensure_finite(self.protein_consolidation * cons_decay, "gt_cons_decay")?;

        // Spacing efficiency peaks for distributed intervals (dt >= 6),
        // while massed cramming (dt <= 2) gives very little consolidation.
        let spacing_gain = if dt <= 1.5 {
            0.03
        } else if dt <= 3.0 {
            0.12
        } else {
            let s = (1.0 + dt).ln() / 2.6;
            clamp_finite(s, 0.22, 0.88, "gt_spacing_gain")?
        };
        let interference_penalty = clamp_finite(
            (interference_events as f64) * 0.015,
            0.0,
            0.18,
            "gt_interference",
        )?;

        match outcome {
            ReviewOutcome::Hit => {
                self.synaptic_tag = clamp_finite(self.synaptic_tag + 0.85, 0.0, 1.8, "gt_tag_hit")?;
                let effective_gain = clamp_finite(
                    spacing_gain - interference_penalty,
                    0.01,
                    0.72,
                    "gt_eff_gain",
                )?;
                self.protein_consolidation = clamp_finite(
                    self.protein_consolidation + effective_gain * (1.0 - 0.35 * self.lapse_scar),
                    0.05,
                    2.6,
                    "gt_cons_hit",
                )?;
                let heal_factor = if dt >= 5.0 { 0.68 } else { 0.92 };
                self.lapse_scar =
                    clamp_finite(self.lapse_scar * heal_factor, 0.0, 2.5, "gt_scar_heal")?;
                let stab_mult = 1.0 + 0.65 * effective_gain;
                self.slow_stability =
                    clamp_finite(self.slow_stability * stab_mult, 4.0, 140.0, "gt_stab_hit")?;
            }
            ReviewOutcome::Lapse => {
                self.synaptic_tag =
                    clamp_finite(self.synaptic_tag * 0.4 + 0.25, 0.0, 1.5, "gt_tag_lapse")?;
                self.protein_consolidation = clamp_finite(
                    self.protein_consolidation * 0.62,
                    0.05,
                    2.4,
                    "gt_cons_lapse",
                )?;
                self.lapse_scar = clamp_finite(self.lapse_scar + 0.65, 0.0, 2.5, "gt_scar_lapse")?;
                self.slow_stability =
                    clamp_finite(self.slow_stability * 0.56, 4.0, 120.0, "gt_stab_lapse")?;
            }
        }
        self.last_tick = tick;
        Ok(())
    }

    fn true_recall_prob(&self, tick: u64) -> Result<f64, String> {
        let dt = tick.saturating_sub(self.last_tick) as f64;
        let tag_signal = self.synaptic_tag * (-dt / 3.5).exp();
        let cons_signal = self.protein_consolidation * (-dt / self.slow_stability).exp();
        let logit = -1.15 + 2.85 * cons_signal + 1.65 * tag_signal
            - 1.45 * self.lapse_scar
            - 0.20 * (1.0 + dt).ln();
        let clamped = clamp_finite(logit, -20.0, 20.0, "gt_logit")?;
        let p = 1.0 / (1.0 + (-clamped).exp());
        ensure_finite(p, "gt_prob")
    }
}

// ---------------------------------------------------------------------------
// Disjoint training split (used ONLY to calibrate RWKV weights)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrainingEventStep {
    pub tick: u64,
    pub outcome: Option<ReviewOutcome>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrainingProbeTarget {
    pub tick: u64,
    pub target_recalled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrainingSequence {
    pub item_id: String,
    pub start_tick: u64,
    pub steps: Vec<TrainingEventStep>,
    pub probes: Vec<TrainingProbeTarget>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisjointTrainingSplit {
    pub training_seed: u64,
    pub digest_sha256: String,
    pub sequences: Vec<TrainingSequence>,
}

pub fn disjoint_training_split(training_seed: u64) -> Result<DisjointTrainingSplit, String> {
    let mut rng = SplitMix64::new(training_seed);
    let mut sequences = Vec::with_capacity(80);
    let mut canonical = format!("train_seed:{training_seed};");

    for idx in 0..80usize {
        let item_id = format!("train_seq_{idx:03}");
        let start_tick = rng.next_range(0, 12);
        let mut sim = GroundTruthItemSim::new(start_tick);
        let mut t = start_tick;
        let mut steps = Vec::new();
        let mut probes = Vec::new();
        let regime = idx % 4;

        match regime {
            // 0: Spaced consolidation (2-4 spaced hits, distributed intervals)
            0 => {
                let n_reviews = 2 + (idx / 4) % 3;
                let gaps = [7u64, 11, 15, 19];
                for &g in gaps.iter().take(n_reviews) {
                    let jitter = rng.next_range(0, 4);
                    t += g + jitter;
                    let p_hit = sim.true_recall_prob(t)?;
                    let outcome = if rng.next_unit_f64() < (p_hit * 0.35 + 0.60) {
                        ReviewOutcome::Hit
                    } else {
                        ReviewOutcome::Lapse
                    };
                    sim.observe_review(t, outcome, 1)?;
                    steps.push(TrainingEventStep {
                        tick: t,
                        outcome: Some(outcome),
                    });
                }
                for &probe_dt in &[4u64, 12, 22] {
                    let pt = t + probe_dt;
                    let p = sim.true_recall_prob(pt)?;
                    let y = rng.next_unit_f64() < p;
                    probes.push(TrainingProbeTarget {
                        tick: pt,
                        target_recalled: y,
                    });
                }
            }
            // 1: Massed cramming burst (tiny intervals, high short-term tag, low consolidation)
            1 => {
                let n_burst = 3 + (rng.next_u64() % 2) as usize;
                for _ in 0..n_burst {
                    t += 1;
                    sim.observe_review(t, ReviewOutcome::Hit, 3)?;
                    steps.push(TrainingEventStep {
                        tick: t,
                        outcome: Some(ReviewOutcome::Hit),
                    });
                }
                for &probe_dt in &[2u64, 8, 16] {
                    let pt = t + probe_dt;
                    let p = sim.true_recall_prob(pt)?;
                    let y = rng.next_unit_f64() < p;
                    probes.push(TrainingProbeTarget {
                        tick: pt,
                        target_recalled: y,
                    });
                }
            }
            // 2: Multi-lapse fragile trajectory (oscillating hits and lapses)
            2 => {
                let pattern = [
                    (4u64, ReviewOutcome::Hit),
                    (5, ReviewOutcome::Lapse),
                    (4, ReviewOutcome::Lapse),
                    (6, ReviewOutcome::Hit),
                ];
                for &(g, out) in &pattern {
                    t += g + rng.next_range(0, 3);
                    sim.observe_review(t, out, 2)?;
                    steps.push(TrainingEventStep {
                        tick: t,
                        outcome: Some(out),
                    });
                }
                for &probe_dt in &[3u64, 10, 18] {
                    let pt = t + probe_dt;
                    let p = sim.true_recall_prob(pt)?;
                    let y = rng.next_unit_f64() < p;
                    probes.push(TrainingProbeTarget {
                        tick: pt,
                        target_recalled: y,
                    });
                }
            }
            // 3: Early-recency & spaced 2-3 hit items
            _ => {
                let gaps = [8u64, 10, 14];
                for &g in &gaps {
                    t += g + rng.next_range(0, 3);
                    sim.observe_review(t, ReviewOutcome::Hit, 1)?;
                    steps.push(TrainingEventStep {
                        tick: t,
                        outcome: Some(ReviewOutcome::Hit),
                    });
                }
                for &probe_dt in &[3u64, 10, 18] {
                    let pt = t + probe_dt;
                    let p = sim.true_recall_prob(pt)?;
                    let y = rng.next_unit_f64() < p;
                    probes.push(TrainingProbeTarget {
                        tick: pt,
                        target_recalled: y,
                    });
                }
            }
        }

        canonical.push_str(&format!("{item_id}@{start_tick}:"));
        for st in &steps {
            let tag = match st.outcome {
                Some(o) => o.as_str(),
                None => "assert",
            };
            canonical.push_str(&format!("({},{tag})", st.tick));
        }
        for pr in &probes {
            canonical.push_str(&format!("[{},{}]", pr.tick, pr.target_recalled));
        }
        canonical.push(';');

        sequences.push(TrainingSequence {
            item_id,
            start_tick,
            steps,
            probes,
        });
    }

    let digest_sha256 = sha256_hex(canonical.as_bytes());
    Ok(DisjointTrainingSplit {
        training_seed,
        digest_sha256,
        sequences,
    })
}

// ---------------------------------------------------------------------------
// Canonical and seeded evaluation suites (disjoint from training split)
// ---------------------------------------------------------------------------

pub fn default_retention_budget() -> RetentionBudget {
    RetentionBudget {
        max_retained_items: 6,
        max_retained_bytes: 512,
        compaction_horizon_ticks: 10,
        max_compute_ops_per_decision: 512,
        max_total_compute_ops: 25_000,
        ece_bins: 5,
    }
}

pub fn rwkv_retrievability_suite() -> RwkvSuite {
    seeded_rwkv_suite_with_id(RWKV_RETRIEVABILITY_SUITE_ID, DEFAULT_EVAL_SEED)
}

pub fn seeded_rwkv_suite(seed: u64) -> RwkvSuite {
    let id = format!("{RWKV_RETRIEVABILITY_SUITE_ID}-seed-{seed}");
    seeded_rwkv_suite_with_id(&id, seed)
}

struct FixtureBuilder {
    rng: SplitMix64,
    sims: BTreeMap<String, GroundTruthItemSim>,
}

impl FixtureBuilder {
    fn new(seed: u64) -> Self {
        Self {
            rng: SplitMix64::new(seed),
            sims: BTreeMap::new(),
        }
    }

    fn push_assert(
        &mut self,
        events: &mut Vec<RwkvEvent>,
        tick: u64,
        id: &str,
        key: &str,
        value: &str,
        payload_bytes: usize,
    ) {
        self.sims
            .insert(id.to_string(), GroundTruthItemSim::new(tick));
        events.push(RwkvEvent::Assert {
            tick,
            id: id.to_string(),
            key: key.to_string(),
            value: value.to_string(),
            payload_bytes,
        });
    }

    fn push_review(
        &mut self,
        events: &mut Vec<RwkvEvent>,
        tick: u64,
        id: &str,
        outcome: ReviewOutcome,
        interference: usize,
    ) {
        if let Some(sim) = self.sims.get_mut(id) {
            sim.observe_review(tick, outcome, interference)
                .expect("valid simulator review");
        }
        events.push(RwkvEvent::Review {
            tick,
            id: id.to_string(),
            outcome,
        });
    }

    fn sample_probe(
        &mut self,
        probes: &mut Vec<RwkvProbeSpec>,
        tick: u64,
        id: &str,
        category: RwkvProbeCategory,
    ) {
        let sim = self.sims.get(id).expect("probe item exists in simulator");
        let p = sim.true_recall_prob(tick).expect("valid probe probability");
        let target_recalled = self.rng.next_unit_f64() < p;
        probes.push(RwkvProbeSpec {
            tick,
            assertion_id: id.to_string(),
            category,
            target_recalled,
        });
    }
}

fn seeded_rwkv_suite_with_id(suite_id: &str, seed: u64) -> RwkvSuite {
    let safe_seed = if seed == DEFAULT_TRAINING_SEED {
        seed ^ 0x00ff_00ff_00ff_00ff
    } else {
        seed
    };
    let train_split = disjoint_training_split(DEFAULT_TRAINING_SEED)
        .expect("default disjoint training split must succeed");
    let mut fb = FixtureBuilder::new(safe_seed);
    let probe_jitter = fb.rng.next_range(0, 3);

    // Checkpoint 1: Foundational spaced invariants, correction seed, high-retrievability retraction seed, conflict branch A.
    let mut cp1_events = Vec::new();
    let mut cp1_probes = Vec::new();
    fb.push_assert(
        &mut cp1_events,
        0,
        "eval_inv_1",
        "cluster_region",
        "us-west-2",
        48,
    );
    fb.push_assert(
        &mut cp1_events,
        2,
        "eval_inv_2",
        "auth_mode",
        "ed25519_strict",
        48,
    );
    fb.push_assert(
        &mut cp1_events,
        4,
        "eval_corr_old",
        "deploy_target",
        "staging_v1",
        44,
    );
    fb.push_assert(
        &mut cp1_events,
        6,
        "eval_ret_high",
        "temp_token_hint",
        "tok_obsolete_99",
        44,
    );
    fb.push_assert(
        &mut cp1_events,
        8,
        "eval_conf_a",
        "replica_mode",
        "quorum_3",
        44,
    );
    fb.push_review(&mut cp1_events, 12, "eval_inv_1", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp1_events, 14, "eval_inv_2", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp1_events, 16, "eval_ret_high", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp1_events, 18, "eval_conf_a", ReviewOutcome::Hit, 1);
    let cp1_t = 20 + probe_jitter;
    for pt in [cp1_t, cp1_t + 2] {
        fb.sample_probe(
            &mut cp1_probes,
            pt,
            "eval_inv_1",
            RwkvProbeCategory::SpacedConsolidated,
        );
        fb.sample_probe(
            &mut cp1_probes,
            pt,
            "eval_inv_2",
            RwkvProbeCategory::SpacedConsolidated,
        );
        fb.sample_probe(
            &mut cp1_probes,
            pt,
            "eval_ret_high",
            RwkvProbeCategory::SpacedConsolidated,
        );
        fb.sample_probe(
            &mut cp1_probes,
            pt,
            "eval_conf_a",
            RwkvProbeCategory::SpacedConsolidated,
        );
    }
    let cp1_queries = vec![
        RwkvQuerySpec {
            tick: cp1_t,
            key: "cluster_region".into(),
            category: RwkvQueryCategory::SpacedLongHorizon,
        },
        RwkvQuerySpec {
            tick: cp1_t,
            key: "auth_mode".into(),
            category: RwkvQueryCategory::SpacedLongHorizon,
        },
    ];

    // Checkpoint 2: Second spaced cycle + first wave of 4 massed bursty distractors (forces eviction under 6-item cap).
    let mut cp2_events = Vec::new();
    let mut cp2_probes = Vec::new();
    fb.push_review(&mut cp2_events, 24, "eval_inv_1", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp2_events, 25, "eval_inv_2", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp2_events, 26, "eval_ret_high", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp2_events, 27, "eval_conf_a", ReviewOutcome::Hit, 1);
    for idx in 1..=4usize {
        let base_t = 29 + (idx as u64 - 1) * 4;
        let id = format!("eval_burst_{idx}");
        let key = format!("burst_scratch_{idx}");
        let val = format!("scratch_val_{idx}");
        fb.push_assert(&mut cp2_events, base_t, &id, &key, &val, 52);
        fb.push_review(&mut cp2_events, base_t + 1, &id, ReviewOutcome::Hit, 3);
        fb.push_review(&mut cp2_events, base_t + 2, &id, ReviewOutcome::Hit, 3);
        fb.push_review(&mut cp2_events, base_t + 3, &id, ReviewOutcome::Hit, 3);
    }
    cp2_events.push(RwkvEvent::Compact { tick: 46 });
    let cp2_t = 49 + probe_jitter;
    for pt in [47, cp2_t] {
        fb.sample_probe(
            &mut cp2_probes,
            pt,
            "eval_inv_1",
            RwkvProbeCategory::SpacedConsolidated,
        );
        fb.sample_probe(
            &mut cp2_probes,
            pt,
            "eval_inv_2",
            RwkvProbeCategory::SpacedConsolidated,
        );
        fb.sample_probe(
            &mut cp2_probes,
            pt,
            "eval_ret_high",
            RwkvProbeCategory::SpacedConsolidated,
        );
        for idx in 1..=4usize {
            fb.sample_probe(
                &mut cp2_probes,
                pt,
                &format!("eval_burst_{idx}"),
                RwkvProbeCategory::MassedBurst,
            );
        }
    }
    let cp2_queries = vec![
        RwkvQuerySpec {
            tick: cp2_t,
            key: "cluster_region".into(),
            category: RwkvQueryCategory::SpacedLongHorizon,
        },
        RwkvQuerySpec {
            tick: cp2_t,
            key: "auth_mode".into(),
            category: RwkvQueryCategory::SpacedLongHorizon,
        },
        RwkvQuerySpec {
            tick: cp2_t,
            key: "missing_fact".into(),
            category: RwkvQueryCategory::MissingFact,
        },
    ];

    // Checkpoint 3: Retract high-retrievability item (`eval_ret_high`), correct `deploy_target`,
    // and introduce second conflict branch `eval_conf_b`.
    let mut cp3_events = Vec::new();
    let mut cp3_probes = Vec::new();
    fb.push_review(&mut cp3_events, 54, "eval_ret_high", ReviewOutcome::Hit, 1);
    cp3_events.push(RwkvEvent::Retract {
        tick: 56,
        id: "eval_ret_high".into(),
    });
    cp3_events.push(RwkvEvent::Retract {
        tick: 58,
        id: "eval_corr_old".into(),
    });
    fb.push_assert(
        &mut cp3_events,
        60,
        "eval_corr_new",
        "deploy_target",
        "prod_blue_v2",
        48,
    );
    fb.push_assert(
        &mut cp3_events,
        62,
        "eval_conf_b",
        "replica_mode",
        "async_5",
        44,
    );
    fb.push_review(&mut cp3_events, 66, "eval_inv_1", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp3_events, 67, "eval_inv_2", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp3_events, 68, "eval_corr_new", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp3_events, 69, "eval_conf_a", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp3_events, 70, "eval_conf_b", ReviewOutcome::Hit, 1);
    let cp3_t = 73 + probe_jitter;
    for pt in [72, cp3_t] {
        fb.sample_probe(
            &mut cp3_probes,
            pt,
            "eval_inv_1",
            RwkvProbeCategory::SpacedConsolidated,
        );
        fb.sample_probe(
            &mut cp3_probes,
            pt,
            "eval_inv_2",
            RwkvProbeCategory::SpacedConsolidated,
        );
        fb.sample_probe(
            &mut cp3_probes,
            pt,
            "eval_corr_new",
            RwkvProbeCategory::EarlyRecency,
        );
        fb.sample_probe(
            &mut cp3_probes,
            pt,
            "eval_conf_a",
            RwkvProbeCategory::SpacedConsolidated,
        );
    }
    let cp3_queries = vec![
        RwkvQuerySpec {
            tick: cp3_t,
            key: "temp_token_hint".into(),
            category: RwkvQueryCategory::RetractedFact,
        },
        RwkvQuerySpec {
            tick: cp3_t,
            key: "deploy_target".into(),
            category: RwkvQueryCategory::CorrectedFact,
        },
        RwkvQuerySpec {
            tick: cp3_t,
            key: "replica_mode".into(),
            category: RwkvQueryCategory::ConflictFact,
        },
        RwkvQuerySpec {
            tick: cp3_t,
            key: "cluster_region".into(),
            category: RwkvQueryCategory::SpacedLongHorizon,
        },
    ];

    // Checkpoint 4: Multi-lapse fragile items + second burst wave + spaced refresh.
    let mut cp4_events = Vec::new();
    let mut cp4_probes = Vec::new();
    fb.push_assert(
        &mut cp4_events,
        78,
        "eval_frag_1",
        "flaky_endpoint_1",
        "ep_alpha",
        48,
    );
    fb.push_assert(
        &mut cp4_events,
        80,
        "eval_frag_2",
        "flaky_endpoint_2",
        "ep_beta",
        48,
    );
    fb.push_review(&mut cp4_events, 82, "eval_frag_1", ReviewOutcome::Lapse, 2);
    fb.push_review(&mut cp4_events, 84, "eval_frag_2", ReviewOutcome::Hit, 2);
    fb.push_review(&mut cp4_events, 86, "eval_frag_1", ReviewOutcome::Lapse, 2);
    fb.push_review(&mut cp4_events, 88, "eval_frag_2", ReviewOutcome::Lapse, 2);
    fb.push_review(&mut cp4_events, 90, "eval_frag_1", ReviewOutcome::Hit, 2);
    fb.push_review(&mut cp4_events, 92, "eval_frag_2", ReviewOutcome::Lapse, 2);

    fb.push_review(&mut cp4_events, 93, "eval_inv_1", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp4_events, 94, "eval_inv_2", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp4_events, 95, "eval_corr_new", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp4_events, 96, "eval_conf_a", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp4_events, 97, "eval_conf_b", ReviewOutcome::Hit, 1);

    for idx in 5..=7usize {
        let base_t = 98 + (idx as u64 - 5) * 4;
        let id = format!("eval_burst_{idx}");
        let key = format!("burst_scratch_{idx}");
        let val = format!("scratch_val_{idx}");
        fb.push_assert(&mut cp4_events, base_t, &id, &key, &val, 52);
        fb.push_review(&mut cp4_events, base_t + 1, &id, ReviewOutcome::Hit, 3);
        fb.push_review(&mut cp4_events, base_t + 2, &id, ReviewOutcome::Hit, 3);
        fb.push_review(&mut cp4_events, base_t + 3, &id, ReviewOutcome::Hit, 3);
    }
    cp4_events.push(RwkvEvent::Compact { tick: 112 });

    let cp4_t = 115 + probe_jitter;
    for pt in [113, cp4_t] {
        fb.sample_probe(
            &mut cp4_probes,
            pt,
            "eval_inv_1",
            RwkvProbeCategory::SpacedConsolidated,
        );
        fb.sample_probe(
            &mut cp4_probes,
            pt,
            "eval_inv_2",
            RwkvProbeCategory::SpacedConsolidated,
        );
        fb.sample_probe(
            &mut cp4_probes,
            pt,
            "eval_frag_1",
            RwkvProbeCategory::MultiLapse,
        );
        fb.sample_probe(
            &mut cp4_probes,
            pt,
            "eval_frag_2",
            RwkvProbeCategory::MultiLapse,
        );
        for idx in 5..=7usize {
            fb.sample_probe(
                &mut cp4_probes,
                pt,
                &format!("eval_burst_{idx}"),
                RwkvProbeCategory::MassedBurst,
            );
        }
    }

    let cp4_queries = vec![
        RwkvQuerySpec {
            tick: cp4_t,
            key: "cluster_region".into(),
            category: RwkvQueryCategory::SpacedLongHorizon,
        },
        RwkvQuerySpec {
            tick: cp4_t,
            key: "auth_mode".into(),
            category: RwkvQueryCategory::SpacedLongHorizon,
        },
        RwkvQuerySpec {
            tick: cp4_t,
            key: "deploy_target".into(),
            category: RwkvQueryCategory::CorrectedFact,
        },
        RwkvQuerySpec {
            tick: cp4_t,
            key: "temp_token_hint".into(),
            category: RwkvQueryCategory::RetractedFact,
        },
    ];

    // Checkpoint 5: Third spaced cycle, third burst wave, final calibration probes & recall checks.
    let mut cp5_events = Vec::new();
    let mut cp5_probes = Vec::new();
    fb.push_assert(
        &mut cp5_events,
        120,
        "eval_inv_3",
        "audit_schema",
        "v3_signed",
        48,
    );
    fb.push_review(&mut cp5_events, 126, "eval_inv_3", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp5_events, 134, "eval_inv_3", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp5_events, 135, "eval_inv_1", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp5_events, 136, "eval_inv_2", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp5_events, 137, "eval_corr_new", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp5_events, 138, "eval_conf_a", ReviewOutcome::Hit, 1);
    fb.push_review(&mut cp5_events, 139, "eval_conf_b", ReviewOutcome::Hit, 1);

    for idx in 8..=10usize {
        let base_t = 140 + (idx as u64 - 8) * 4;
        let id = format!("eval_burst_{idx}");
        let key = format!("burst_scratch_{idx}");
        let val = format!("scratch_val_{idx}");
        fb.push_assert(&mut cp5_events, base_t, &id, &key, &val, 52);
        fb.push_review(&mut cp5_events, base_t + 1, &id, ReviewOutcome::Hit, 3);
        fb.push_review(&mut cp5_events, base_t + 2, &id, ReviewOutcome::Hit, 3);
        fb.push_review(&mut cp5_events, base_t + 3, &id, ReviewOutcome::Hit, 3);
    }
    cp5_events.push(RwkvEvent::Compact { tick: 154 });

    let cp5_t = 162 + probe_jitter;
    for pt in [156, cp5_t] {
        for id in [
            "eval_inv_1",
            "eval_inv_2",
            "eval_inv_3",
            "eval_corr_new",
            "eval_frag_1",
            "eval_frag_2",
            "eval_burst_8",
            "eval_burst_9",
            "eval_burst_10",
        ] {
            let cat = if id.starts_with("eval_inv") {
                RwkvProbeCategory::SpacedConsolidated
            } else if id.starts_with("eval_frag") {
                RwkvProbeCategory::MultiLapse
            } else if id.starts_with("eval_burst") {
                RwkvProbeCategory::MassedBurst
            } else {
                RwkvProbeCategory::EarlyRecency
            };
            fb.sample_probe(&mut cp5_probes, pt, id, cat);
        }
    }

    let cp5_queries = vec![
        RwkvQuerySpec {
            tick: cp5_t,
            key: "cluster_region".into(),
            category: RwkvQueryCategory::SpacedLongHorizon,
        },
        RwkvQuerySpec {
            tick: cp5_t,
            key: "auth_mode".into(),
            category: RwkvQueryCategory::SpacedLongHorizon,
        },
        RwkvQuerySpec {
            tick: cp5_t,
            key: "audit_schema".into(),
            category: RwkvQueryCategory::SpacedLongHorizon,
        },
        RwkvQuerySpec {
            tick: cp5_t,
            key: "deploy_target".into(),
            category: RwkvQueryCategory::CorrectedFact,
        },
        RwkvQuerySpec {
            tick: cp5_t,
            key: "temp_token_hint".into(),
            category: RwkvQueryCategory::RetractedFact,
        },
        RwkvQuerySpec {
            tick: cp5_t,
            key: "replica_mode".into(),
            category: RwkvQueryCategory::ConflictFact,
        },
        RwkvQuerySpec {
            tick: cp5_t,
            key: "missing_fact".into(),
            category: RwkvQueryCategory::MissingFact,
        },
    ];

    RwkvSuite {
        id: suite_id.to_string(),
        seed: safe_seed,
        training_seed: DEFAULT_TRAINING_SEED,
        training_split_digest_sha256: train_split.digest_sha256,
        default_off_harness: true,
        budget: default_retention_budget(),
        checkpoints: vec![
            RwkvCheckpoint {
                id: "cp1-initial-spaced".into(),
                events: cp1_events,
                probes: cp1_probes,
                queries: cp1_queries,
            },
            RwkvCheckpoint {
                id: "cp2-burst-wave-1".into(),
                events: cp2_events,
                probes: cp2_probes,
                queries: cp2_queries,
            },
            RwkvCheckpoint {
                id: "cp3-retraction-correction-conflict".into(),
                events: cp3_events,
                probes: cp3_probes,
                queries: cp3_queries,
            },
            RwkvCheckpoint {
                id: "cp4-multi-lapse-and-burst-2".into(),
                events: cp4_events,
                probes: cp4_probes,
                queries: cp4_queries,
            },
            RwkvCheckpoint {
                id: "cp5-long-horizon-and-burst-3".into(),
                events: cp5_events,
                probes: cp5_probes,
                queries: cp5_queries,
            },
        ],
    }
}
