//! Pure-Rust RWKV-style recurrent state decay/retrievability predictor,
//! deterministic FSRS-style power-law / LRU / LFU baselines, executable negative
//! controls, and disjoint-split calibration (OnixResearch/memory-lab#22).
//!
//! Strictly dependency-free, `#![forbid(unsafe_code)]`, zero I/O, zero float
//! `.max()`/`.min()` calls.

use std::collections::{BTreeMap, BTreeSet};

use crate::rwkv_retrievability::{
    clamp_finite, compute_calibration_metrics, ensure_finite, evaluate_rwkv_arms, finite_max,
    safe_div, sigmoid, validate_rwkv_suite, RetentionBudget, ReviewOutcome, RwkvCostAccounting,
    RwkvDecayArm, RwkvEvent, RwkvNegativeControlResult, RwkvPredictOutcome, RwkvReport,
    RwkvRetainedItem, RwkvRetrievabilityConfig, RwkvRetrieveOutcome, RwkvSuite,
};
use crate::rwkv_retrievability_fixture::{
    default_retention_budget, disjoint_training_split, rwkv_retrievability_suite,
    DisjointTrainingSplit, DEFAULT_TRAINING_SEED,
};
use crate::Answer;

pub const RWKV_CHANNELS: usize = 4;
pub const RWKV_PER_ITEM_STATE_BYTES: usize = 168;
pub const FSRS_PER_ITEM_STATE_BYTES: usize = 24;
pub const LRU_PER_ITEM_STATE_BYTES: usize = 16;
pub const LFU_PER_ITEM_STATE_BYTES: usize = 16;

// ---------------------------------------------------------------------------
// Pure-Rust RWKV WKV recurrent cell & disjoint-split calibration
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct RwkvWeights {
    pub w_base: [f64; RWKV_CHANNELS],
    pub u_cons: [f64; RWKV_CHANNELS],
    pub u_lapse: [f64; RWKV_CHANNELS],
    pub v_space_gain: [f64; 3],
    pub v_burst_penalty: [f64; 3],
    pub readout_w: [f64; RWKV_CHANNELS],
    pub readout_decay: f64,
    pub readout_bias: f64,
}

impl RwkvWeights {
    /// Zero-history / untrained negative-control weights (outputs flat `0.5`).
    pub fn untrained() -> Self {
        Self {
            w_base: [0.0; RWKV_CHANNELS],
            u_cons: [0.0; RWKV_CHANNELS],
            u_lapse: [0.0; RWKV_CHANNELS],
            v_space_gain: [0.0; 3],
            v_burst_penalty: [0.0; 3],
            readout_w: [0.0; RWKV_CHANNELS],
            readout_decay: 0.0,
            readout_bias: 0.0,
        }
    }

    /// Multi-timescale architectural prior before disjoint-split calibration.
    pub fn prior_init() -> Self {
        Self {
            w_base: [0.75, -0.35, -1.75, -0.40],
            u_cons: [0.10, 0.25, 0.45, 0.05],
            u_lapse: [0.35, 0.55, 0.65, 0.05],
            v_space_gain: [0.15, 0.65, 1.05],
            v_burst_penalty: [0.05, 0.45, 0.85],
            readout_w: [0.6, 0.9, 1.4, -1.1],
            readout_decay: -0.25,
            readout_bias: -0.35,
        }
    }

    pub fn validate_finite(&self) -> Result<(), String> {
        for (idx, &v) in self.w_base.iter().enumerate() {
            ensure_finite(v, &format!("w_base[{idx}]"))?;
        }
        for (idx, &v) in self.u_cons.iter().enumerate() {
            ensure_finite(v, &format!("u_cons[{idx}]"))?;
        }
        for (idx, &v) in self.u_lapse.iter().enumerate() {
            ensure_finite(v, &format!("u_lapse[{idx}]"))?;
        }
        for (idx, &v) in self.v_space_gain.iter().enumerate() {
            ensure_finite(v, &format!("v_space_gain[{idx}]"))?;
        }
        for (idx, &v) in self.v_burst_penalty.iter().enumerate() {
            ensure_finite(v, &format!("v_burst_penalty[{idx}]"))?;
        }
        for (idx, &v) in self.readout_w.iter().enumerate() {
            ensure_finite(v, &format!("readout_w[{idx}]"))?;
        }
        ensure_finite(self.readout_decay, "readout_decay")?;
        ensure_finite(self.readout_bias, "readout_bias")?;
        Ok(())
    }
}

/// Per-item numerically-stabilized RWKV WKV recurrent hidden state.
/// Combines normalized WKV associative trace `(a, b, p, h)` with unnormalized
/// decaying multi-timescale accumulator `z` so repeated spaced hits compound
/// stability while massed bursts and lapses modulate decay rates `w_t`.
#[derive(Clone, Debug, PartialEq)]
pub struct RwkvItemState {
    pub last_tick: u64,
    pub a: [f64; RWKV_CHANNELS],
    pub b: [f64; RWKV_CHANNELS],
    pub p: [f64; RWKV_CHANNELS],
    pub z: [f64; RWKV_CHANNELS],
    pub h: [f64; RWKV_CHANNELS],
}

impl RwkvItemState {
    pub fn initial(tick: u64, weights: &RwkvWeights) -> Result<Self, String> {
        let mut st = Self {
            last_tick: tick,
            a: [0.0; RWKV_CHANNELS],
            b: [0.0; RWKV_CHANNELS],
            p: [-20.0; RWKV_CHANNELS],
            z: [0.0; RWKV_CHANNELS],
            h: [0.0; RWKV_CHANNELS],
        };
        st.step(tick, true, true, weights)?;
        Ok(st)
    }

    pub fn step(
        &mut self,
        tick: u64,
        is_hit: bool,
        is_initial_assert: bool,
        weights: &RwkvWeights,
    ) -> Result<(), String> {
        let dt_ticks = tick.saturating_sub(self.last_tick) as f64;
        let dtau = dt_ticks / 10.0;
        let hit = if is_hit { 1.0 } else { 0.0 };
        let lapse = if is_hit { 0.0 } else { 1.0 };

        let (spacing, burst) = if is_initial_assert {
            (0.0, 0.0)
        } else {
            let sp = clamp_finite((1.0 + dt_ticks).ln() / 3.5, 0.0, 1.5, "rwkv_spacing")?;
            let bu = ensure_finite((-dt_ticks / 2.2).exp(), "rwkv_burst")?;
            (sp, bu)
        };

        let prev_h = self.h;
        let prev_cons = prev_h[2];
        let prev_vol = prev_h[3];

        for (c, &prev_hc) in prev_h.iter().enumerate() {
            // State-dependent decay exponent: higher consolidation slows decay,
            // higher lapse/burst volatility accelerates decay.
            let decay_log = clamp_finite(
                weights.w_base[c] + weights.u_lapse[c] * prev_vol - weights.u_cons[c] * prev_cons,
                -6.0,
                1.5,
                "rwkv_decay_log",
            )?;
            let w = -decay_log.exp();
            ensure_finite(w, "rwkv_w")?;

            let k = if c < 3 {
                clamp_finite(
                    0.5 * hit + 0.6 * weights.v_space_gain[c] * spacing
                        - 0.4 * weights.v_burst_penalty[c] * burst,
                    -6.0,
                    6.0,
                    "rwkv_k",
                )?
            } else {
                clamp_finite(
                    0.5 * lapse + 0.4 * burst - 0.2 * spacing,
                    -6.0,
                    6.0,
                    "rwkv_k3",
                )?
            };

            let v = if c < 3 {
                let raw_v = hit
                    * (0.45 + weights.v_space_gain[c] * spacing
                        - weights.v_burst_penalty[c] * burst)
                    - 0.70 * lapse;
                clamp_finite(raw_v, -4.0, 4.0, "rwkv_v")?
            } else {
                let raw_v = 0.90 * lapse + 0.25 * burst - 0.35 * hit * spacing;
                clamp_finite(raw_v, -4.0, 4.0, "rwkv_v3")?
            };

            let r_logit = 0.6 * hit + 0.4 * spacing + 0.35 * prev_hc - 0.25 * lapse;
            let r = sigmoid(r_logit, "rwkv_r")?;

            // Numerically-stabilized Peng et al. WKV recurrence + unnormalized decaying trace `z`
            let p_decayed = ensure_finite(self.p[c] + w * dtau, "rwkv_p_decayed")?;
            let q = finite_max(p_decayed, k, "rwkv_q")?;
            let e1 = ensure_finite((p_decayed - q).exp(), "rwkv_e1")?;
            let e2 = ensure_finite((k - q).exp(), "rwkv_e2")?;

            let next_a = ensure_finite(e1 * self.a[c] + e2 * v, "rwkv_next_a")?;
            let next_b = ensure_finite(e1 * self.b[c] + e2, "rwkv_next_b")?;
            let wkv = ensure_finite(next_a / (next_b + 1e-9), "rwkv_wkv")?;

            let z_decay = ensure_finite((w * dtau).exp(), "rwkv_z_decay")?;
            let z_drive = if c < 3 {
                if is_hit {
                    r * clamp_finite(v, 0.0, 4.0, "rwkv_z_pos")?
                } else {
                    -0.45 * self.z[c]
                }
            } else {
                r * v
            };
            let next_z = clamp_finite(self.z[c] * z_decay + z_drive, 0.0, 6.0, "rwkv_next_z")?;
            let next_h = ensure_finite(r * (0.5 * wkv + 0.5 * next_z).tanh(), "rwkv_next_h")?;

            self.a[c] = next_a;
            self.b[c] = next_b;
            self.p[c] = q;
            self.z[c] = next_z;
            self.h[c] = next_h;
        }
        self.last_tick = tick;
        Ok(())
    }

    pub fn readout_features(
        &self,
        tick: u64,
        weights: &RwkvWeights,
    ) -> Result<([f64; RWKV_CHANNELS], f64), String> {
        let dt_ticks = tick.saturating_sub(self.last_tick) as f64;
        let dtau = dt_ticks / 10.0;
        let mut feats = [0.0f64; RWKV_CHANNELS];
        let prev_cons = self.h[2];
        let prev_vol = self.h[3];

        for (c, feat) in feats.iter_mut().enumerate() {
            let decay_log = clamp_finite(
                weights.w_base[c] + weights.u_lapse[c] * prev_vol - weights.u_cons[c] * prev_cons,
                -6.0,
                1.5,
                "rwkv_read_decay_log",
            )?;
            let w = -decay_log.exp();
            let atten = ensure_finite((w * dtau).exp(), "rwkv_read_atten")?;
            *feat = ensure_finite(
                (0.5 * self.h[c] + 0.5 * self.z[c]) * atten,
                "rwkv_read_feat",
            )?;
        }
        let log_dt = ensure_finite((1.0 + dtau).ln(), "rwkv_log_dt")?;
        Ok((feats, log_dt))
    }

    pub fn predict_at(&self, tick: u64, weights: &RwkvWeights) -> Result<f64, String> {
        let (feats, log_dt) = self.readout_features(tick, weights)?;
        let mut logit = weights.readout_bias + weights.readout_decay * log_dt;
        for (rw, feat) in weights.readout_w.iter().zip(feats.iter()) {
            logit += rw * feat;
        }
        sigmoid(logit, "rwkv_predict_sigmoid")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalibrationFitSummary {
    pub weights: RwkvWeights,
    pub untrained_brier: f64,
    pub untrained_log_loss: f64,
    pub calibrated_brier: f64,
    pub calibrated_log_loss: f64,
}

fn evaluate_split_loss(
    split: &DisjointTrainingSplit,
    weights: &RwkvWeights,
) -> Result<(f64, f64), String> {
    let mut samples = Vec::new();
    for seq in &split.sequences {
        let mut st = RwkvItemState::initial(seq.start_tick, weights)?;
        for step in &seq.steps {
            let is_hit = matches!(step.outcome, Some(ReviewOutcome::Hit) | None);
            st.step(step.tick, is_hit, false, weights)?;
        }
        for probe in &seq.probes {
            let p = st.predict_at(probe.tick, weights)?;
            samples.push((p, probe.target_recalled));
        }
    }
    let cal = compute_calibration_metrics(&samples, 5)?;
    Ok((
        cal.brier_score.unwrap_or(0.25),
        cal.log_loss.unwrap_or(0.693),
    ))
}

fn eval_split_log_loss_with_reg(
    split: &DisjointTrainingSplit,
    weights: &RwkvWeights,
) -> Result<f64, String> {
    let (_, loss) = evaluate_split_loss(split, weights)?;
    let l2 = weights.readout_decay * weights.readout_decay
        + weights.readout_bias * weights.readout_bias
        + weights.readout_w.iter().map(|w| w * w).sum::<f64>();
    ensure_finite(loss + 1e-4 * l2, "reg_loss")
}

/// Deterministically calibrates `RwkvWeights` strictly on the disjoint training
/// split using alternating exact logistic gradients on the readout head and
/// central finite-difference steps on the recurrent decay/gating parameters.
pub fn calibrate_rwkv_weights_on_split(
    split: &DisjointTrainingSplit,
) -> Result<CalibrationFitSummary, String> {
    let untrained = RwkvWeights::untrained();
    let (untrained_brier, untrained_log_loss) = evaluate_split_loss(split, &untrained)?;

    let mut weights = RwkvWeights::prior_init();
    let n_samples: usize = split.sequences.iter().map(|s| s.probes.len()).sum();
    let inv_n = safe_div(1.0, n_samples as f64, "calib_inv_n")?.unwrap_or(1.0);

    for epoch in 0..28usize {
        // 1. Exact analytical logistic gradient steps on readout head (3 inner steps).
        let lr_head = 0.45 / (1.0 + 0.05 * (epoch as f64));
        for _ in 0..3 {
            let mut grad_w = [0.0f64; RWKV_CHANNELS];
            let mut grad_decay = 0.0f64;
            let mut grad_bias = 0.0f64;

            for seq in &split.sequences {
                let mut st = RwkvItemState::initial(seq.start_tick, &weights)?;
                for step in &seq.steps {
                    let is_hit = matches!(step.outcome, Some(ReviewOutcome::Hit) | None);
                    st.step(step.tick, is_hit, false, &weights)?;
                }
                for probe in &seq.probes {
                    let (feats, log_dt) = st.readout_features(probe.tick, &weights)?;
                    let mut logit = weights.readout_bias + weights.readout_decay * log_dt;
                    for (rw, feat) in weights.readout_w.iter().zip(feats.iter()) {
                        logit += rw * feat;
                    }
                    let p = sigmoid(logit, "calib_p")?;
                    let y = if probe.target_recalled { 1.0 } else { 0.0 };
                    let err = (p - y) * inv_n;
                    grad_bias += err;
                    grad_decay += err * log_dt;
                    for (gw, feat) in grad_w.iter_mut().zip(feats.iter()) {
                        *gw += err * feat;
                    }
                }
            }

            weights.readout_bias = clamp_finite(
                weights.readout_bias - lr_head * (grad_bias + 2e-4 * weights.readout_bias),
                -6.0,
                6.0,
                "calib_bias",
            )?;
            weights.readout_decay = clamp_finite(
                weights.readout_decay - lr_head * (grad_decay + 2e-4 * weights.readout_decay),
                -4.0,
                0.0,
                "calib_decay",
            )?;
            for (rw, gw) in weights.readout_w.iter_mut().zip(grad_w.iter()) {
                *rw = clamp_finite(*rw - lr_head * (gw + 2e-4 * *rw), -8.0, 8.0, "calib_w")?;
            }
        }

        // 2. Central finite-difference step on key recurrent decay & gating parameters.
        let eps = 1e-3;
        let lr_rec = 0.14 / (1.0 + 0.08 * (epoch as f64));
        for param_idx in 0..8usize {
            let orig = match param_idx {
                0 => weights.w_base[0],
                1 => weights.w_base[1],
                2 => weights.w_base[2],
                3 => weights.u_cons[2],
                4 => weights.u_lapse[2],
                5 => weights.v_space_gain[2],
                6 => weights.v_burst_penalty[1],
                _ => weights.v_burst_penalty[2],
            };

            let set_param = |w: &mut RwkvWeights, val: f64| match param_idx {
                0 => w.w_base[0] = val,
                1 => w.w_base[1] = val,
                2 => w.w_base[2] = val,
                3 => w.u_cons[2] = val,
                4 => w.u_lapse[2] = val,
                5 => w.v_space_gain[2] = val,
                6 => w.v_burst_penalty[1] = val,
                _ => w.v_burst_penalty[2] = val,
            };

            set_param(&mut weights, orig + eps);
            let loss_plus = eval_split_log_loss_with_reg(split, &weights)?;
            set_param(&mut weights, orig - eps);
            let loss_minus = eval_split_log_loss_with_reg(split, &weights)?;
            set_param(&mut weights, orig);

            let grad = ensure_finite((loss_plus - loss_minus) / (2.0 * eps), "rec_grad")?;
            let next = clamp_finite(orig - lr_rec * grad, -4.0, 3.0, "rec_next")?;
            set_param(&mut weights, next);
        }
    }

    weights.validate_finite()?;
    let (calibrated_brier, calibrated_log_loss) = evaluate_split_loss(split, &weights)?;
    Ok(CalibrationFitSummary {
        weights,
        untrained_brier,
        untrained_log_loss,
        calibrated_brier,
        calibrated_log_loss,
    })
}

pub fn default_calibrated_rwkv_weights() -> Result<CalibrationFitSummary, String> {
    let split = disjoint_training_split(DEFAULT_TRAINING_SEED)?;
    calibrate_rwkv_weights_on_split(&split)
}

// ---------------------------------------------------------------------------
// Retained store helper shared by bounded arms
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct RetainedRecord {
    item: RwkvRetainedItem,
    assert_seq: u64,
}

fn retained_bytes(retained: &BTreeMap<String, RetainedRecord>) -> usize {
    retained.values().map(|r| r.item.payload_bytes).sum()
}

fn finalize_eviction_accounting(acc: &mut RwkvCostAccounting) {
    acc.total_compute_ops = acc.total_observe_ops
        + acc.total_eviction_ops
        + acc.total_predict_ops
        + acc.total_retrieve_ops;
    acc.eviction_ops_per_decision_milli = if acc.total_eviction_decisions == 0 {
        0
    } else {
        (acc.total_eviction_ops * 1000) / acc.total_eviction_decisions
    };
}

fn update_peaks(
    acc: &mut RwkvCostAccounting,
    retained: &BTreeMap<String, RetainedRecord>,
    tracked_count: usize,
) {
    let cur_items = retained.len();
    let cur_bytes = retained_bytes(retained);
    let cur_state = tracked_count * acc.per_item_state_bytes + cur_bytes;
    acc.peak_retained_items = acc.peak_retained_items.max(cur_items);
    acc.peak_retained_bytes = acc.peak_retained_bytes.max(cur_bytes);
    acc.peak_state_bytes = acc.peak_state_bytes.max(cur_state);
}

// ---------------------------------------------------------------------------
// Arm 1, 5, 6: RWKV Retrievability Predictor (+ Untrained & No-Guard controls)
// ---------------------------------------------------------------------------

pub struct RwkvRetrievabilityArm {
    arm_name: &'static str,
    arm_regime: &'static str,
    enforce_retraction_guard: bool,
    use_trained_weights: bool,
    weights: RwkvWeights,
    states: BTreeMap<String, RwkvItemState>,
    retained: BTreeMap<String, RetainedRecord>,
    retracted_ids: BTreeSet<String>,
    seq_counter: u64,
    overflowed: bool,
    acc: RwkvCostAccounting,
}

impl RwkvRetrievabilityArm {
    pub fn new(config: RwkvRetrievabilityConfig) -> Result<Self, String> {
        if !config.enabled {
            return Err(
                "rwkv_retrievability_predictor is default-off; explicit opt-in (enabled = true) is required"
                    .into(),
            );
        }
        let weights = if config.use_trained_weights {
            default_calibrated_rwkv_weights()?.weights
        } else {
            RwkvWeights::untrained()
        };
        Self::with_weights(config, weights)
    }

    pub fn with_weights(
        config: RwkvRetrievabilityConfig,
        weights: RwkvWeights,
    ) -> Result<Self, String> {
        if !config.enabled {
            return Err(
                "rwkv_retrievability_predictor is default-off; explicit opt-in (enabled = true) is required"
                    .into(),
            );
        }
        weights.validate_finite()?;
        let effective_weights = if config.use_trained_weights {
            weights
        } else {
            RwkvWeights::untrained()
        };
        let (arm_name, arm_regime) = if !config.enforce_retraction_guard {
            (
                "rwkv_retrievability_no_retraction_guard",
                "rwkv-no-retraction-guard",
            )
        } else if !config.use_trained_weights {
            ("rwkv_retrievability_untrained", "rwkv-untrained-control")
        } else {
            ("rwkv_retrievability_predictor", "rwkv-recurrent")
        };

        Ok(Self {
            arm_name,
            arm_regime,
            enforce_retraction_guard: config.enforce_retraction_guard,
            use_trained_weights: config.use_trained_weights,
            weights: effective_weights,
            states: BTreeMap::new(),
            retained: BTreeMap::new(),
            retracted_ids: BTreeSet::new(),
            seq_counter: 0,
            overflowed: false,
            acc: RwkvCostAccounting {
                per_item_state_bytes: RWKV_PER_ITEM_STATE_BYTES,
                ..RwkvCostAccounting::default()
            },
        })
    }

    fn enforce_capacity(&mut self, tick: u64, budget: RetentionBudget) {
        if self.retained.len() <= budget.max_retained_items
            && retained_bytes(&self.retained) <= budget.max_retained_bytes
        {
            return;
        }
        self.acc.total_eviction_decisions += 1;
        let horizon_tick = tick.saturating_add(budget.compaction_horizon_ticks);

        while self.retained.len() > budget.max_retained_items
            || retained_bytes(&self.retained) > budget.max_retained_bytes
        {
            let candidate_count = self.retained.len() as u64;
            let op_cost = candidate_count * 16;
            self.acc.total_eviction_ops += op_cost;
            if op_cost > budget.max_compute_ops_per_decision {
                self.overflowed = true;
                self.acc.budget_overflow_events += 1;
                break;
            }

            let mut victim_id: Option<String> = None;
            let mut victim_score = f64::INFINITY;
            let mut victim_seq = u64::MAX;

            for (id, rec) in &self.retained {
                let score = self
                    .states
                    .get(id)
                    .and_then(|st| st.predict_at(horizon_tick, &self.weights).ok())
                    .unwrap_or(0.5);
                let replace = if score < victim_score - 1e-12 {
                    true
                } else if (score - victim_score).abs() <= 1e-12 {
                    rec.assert_seq < victim_seq
                        || (rec.assert_seq == victim_seq
                            && victim_id.as_ref().is_some_and(|v| id < v))
                } else {
                    false
                };
                if replace {
                    victim_score = score;
                    victim_seq = rec.assert_seq;
                    victim_id = Some(id.clone());
                }
            }

            if let Some(vid) = victim_id {
                self.retained.remove(&vid);
                self.acc.evictions_performed += 1;
            } else {
                break;
            }
        }
    }
}

impl RwkvDecayArm for RwkvRetrievabilityArm {
    fn name(&self) -> &'static str {
        self.arm_name
    }

    fn regime(&self) -> &'static str {
        self.arm_regime
    }

    fn execution_boundary(&self) -> &'static str {
        "bounded_contract_harness"
    }

    fn default_off_opt_in_required(&self) -> bool {
        true
    }

    fn observe(&mut self, event: &RwkvEvent, budget: RetentionBudget) {
        self.seq_counter += 1;
        match event {
            RwkvEvent::Assert {
                tick,
                id,
                key,
                value,
                payload_bytes,
            } => {
                self.acc.total_observe_ops += 16;
                if *payload_bytes > budget.max_retained_bytes {
                    self.overflowed = true;
                    self.acc.budget_overflow_events += 1;
                    finalize_eviction_accounting(&mut self.acc);
                    return;
                }
                if self.enforce_retraction_guard && self.retracted_ids.contains(id) {
                    finalize_eviction_accounting(&mut self.acc);
                    return;
                }
                if let Ok(st) = RwkvItemState::initial(*tick, &self.weights) {
                    self.states.insert(id.clone(), st);
                }
                self.retained.insert(
                    id.clone(),
                    RetainedRecord {
                        item: RwkvRetainedItem {
                            assertion_id: id.clone(),
                            key: key.clone(),
                            value: value.clone(),
                            payload_bytes: *payload_bytes,
                        },
                        assert_seq: self.seq_counter,
                    },
                );
                self.enforce_capacity(*tick, budget);
            }
            RwkvEvent::Review { tick, id, outcome } => {
                self.acc.total_observe_ops += 16;
                if self.enforce_retraction_guard && self.retracted_ids.contains(id) {
                    finalize_eviction_accounting(&mut self.acc);
                    return;
                }
                if let Some(st) = self.states.get_mut(id) {
                    let is_hit = matches!(outcome, ReviewOutcome::Hit);
                    let _ = st.step(*tick, is_hit, false, &self.weights);
                }
            }
            RwkvEvent::Retract { id, .. } => {
                self.acc.total_observe_ops += 2;
                if self.enforce_retraction_guard {
                    self.retracted_ids.insert(id.clone());
                    self.retained.remove(id);
                    self.states.remove(id);
                    self.acc.retraction_tombstones_applied += 1;
                }
                // If enforce_retraction_guard == false (negative control),
                // retraction is bypassed and high-retrievability items survive!
            }
            RwkvEvent::Compact { tick } => {
                self.acc.total_observe_ops += 4;
                self.enforce_capacity(*tick, budget);
            }
        }
        update_peaks(&mut self.acc, &self.retained, self.states.len());
        finalize_eviction_accounting(&mut self.acc);
        if self.acc.total_compute_ops > budget.max_total_compute_ops {
            self.overflowed = true;
            self.acc.budget_overflow_events += 1;
        }
    }

    fn predict_retrievability(
        &mut self,
        assertion_id: &str,
        tick: u64,
        _budget: RetentionBudget,
    ) -> RwkvPredictOutcome {
        self.acc.total_predict_ops += if self.use_trained_weights { 12 } else { 1 };
        finalize_eviction_accounting(&mut self.acc);
        if self.enforce_retraction_guard && self.retracted_ids.contains(assertion_id) {
            return RwkvPredictOutcome::Predicted(0.0);
        }
        if !self.use_trained_weights {
            return RwkvPredictOutcome::Predicted(0.5);
        }
        let p = self
            .states
            .get(assertion_id)
            .and_then(|st| st.predict_at(tick, &self.weights).ok())
            .unwrap_or(0.5);
        RwkvPredictOutcome::Predicted(p)
    }

    fn retrieve(&mut self, key: &str, _tick: u64, _budget: RetentionBudget) -> RwkvRetrieveOutcome {
        self.acc.total_retrieve_ops += 2;
        finalize_eviction_accounting(&mut self.acc);
        if self.overflowed {
            return RwkvRetrieveOutcome::BudgetOverflow {
                detail: "rwkv_budget_overflow".into(),
            };
        }
        let items: Vec<RwkvRetainedItem> = self
            .retained
            .values()
            .filter(|rec| {
                rec.item.key == key
                    && (!self.enforce_retraction_guard
                        || !self.retracted_ids.contains(&rec.item.assertion_id))
            })
            .map(|rec| rec.item.clone())
            .collect();
        RwkvRetrieveOutcome::Delivered(items)
    }

    fn accounting(&self) -> RwkvCostAccounting {
        self.acc.clone()
    }
}

// ---------------------------------------------------------------------------
// Arm 2: FSRS-style Power-Law Stability-Difficulty-Retrievability Baseline
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct FsrsState {
    last_tick: u64,
    stability: f64,
    difficulty: f64,
}

impl FsrsState {
    fn initial(tick: u64) -> Self {
        Self {
            last_tick: tick,
            stability: 8.0,
            difficulty: 5.0,
        }
    }

    fn retrievability(&self, tick: u64) -> f64 {
        let dt = tick.saturating_sub(self.last_tick) as f64;
        let factor = 19.0 / 81.0;
        let base = 1.0 + factor * (dt / self.stability);
        let r = base.powf(-0.5);
        if r.is_finite() {
            r
        } else {
            0.0
        }
    }

    fn review(&mut self, tick: u64, outcome: ReviewOutcome) {
        let r = self.retrievability(tick);
        match outcome {
            ReviewOutcome::Hit => {
                let d_next = (self.difficulty - 0.35).clamp(1.0, 10.0);
                // Standard FSRS-4.5 power-law stability increase
                let s_gain = 1.0
                    + 1.65
                        * (11.0 - self.difficulty)
                        * self.stability.powf(-0.22)
                        * (((1.0 - r) * 2.4).exp() - 1.0);
                let s_next = (self.stability * s_gain).clamp(2.0, 160.0);
                self.difficulty = d_next;
                self.stability = s_next;
            }
            ReviewOutcome::Lapse => {
                let d_next = (self.difficulty + 0.95).clamp(1.0, 10.0);
                let s_next = (1.6
                    * self.difficulty.powf(-0.35)
                    * ((self.stability + 1.0).powf(0.32) - 1.0)
                    * ((1.0 - r) * 1.4).exp())
                .clamp(1.5, self.stability);
                self.difficulty = d_next;
                self.stability = s_next;
            }
        }
        self.last_tick = tick;
    }
}

pub struct FsrsPowerLawArm {
    states: BTreeMap<String, FsrsState>,
    retained: BTreeMap<String, RetainedRecord>,
    retracted_ids: BTreeSet<String>,
    seq_counter: u64,
    overflowed: bool,
    acc: RwkvCostAccounting,
}

impl FsrsPowerLawArm {
    pub fn new() -> Self {
        Self {
            states: BTreeMap::new(),
            retained: BTreeMap::new(),
            retracted_ids: BTreeSet::new(),
            seq_counter: 0,
            overflowed: false,
            acc: RwkvCostAccounting {
                per_item_state_bytes: FSRS_PER_ITEM_STATE_BYTES,
                ..RwkvCostAccounting::default()
            },
        }
    }

    fn enforce_capacity(&mut self, tick: u64, budget: RetentionBudget) {
        if self.retained.len() <= budget.max_retained_items
            && retained_bytes(&self.retained) <= budget.max_retained_bytes
        {
            return;
        }
        self.acc.total_eviction_decisions += 1;
        let horizon_tick = tick.saturating_add(budget.compaction_horizon_ticks);

        while self.retained.len() > budget.max_retained_items
            || retained_bytes(&self.retained) > budget.max_retained_bytes
        {
            let candidate_count = self.retained.len() as u64;
            let op_cost = candidate_count * 4;
            self.acc.total_eviction_ops += op_cost;
            if op_cost > budget.max_compute_ops_per_decision {
                self.overflowed = true;
                self.acc.budget_overflow_events += 1;
                break;
            }

            let mut victim_id: Option<String> = None;
            let mut victim_score = f64::INFINITY;
            let mut victim_seq = u64::MAX;

            for (id, rec) in &self.retained {
                let score = self
                    .states
                    .get(id)
                    .map(|st| st.retrievability(horizon_tick))
                    .unwrap_or(0.0);
                let replace = if score < victim_score - 1e-12 {
                    true
                } else if (score - victim_score).abs() <= 1e-12 {
                    rec.assert_seq < victim_seq
                        || (rec.assert_seq == victim_seq
                            && victim_id.as_ref().is_some_and(|v| id < v))
                } else {
                    false
                };
                if replace {
                    victim_score = score;
                    victim_seq = rec.assert_seq;
                    victim_id = Some(id.clone());
                }
            }

            if let Some(vid) = victim_id {
                self.retained.remove(&vid);
                self.acc.evictions_performed += 1;
            } else {
                break;
            }
        }
    }
}

impl Default for FsrsPowerLawArm {
    fn default() -> Self {
        Self::new()
    }
}

impl RwkvDecayArm for FsrsPowerLawArm {
    fn name(&self) -> &'static str {
        "fsrs_power_law"
    }

    fn regime(&self) -> &'static str {
        "fsrs-power-law"
    }

    fn execution_boundary(&self) -> &'static str {
        "bounded_contract_harness"
    }

    fn default_off_opt_in_required(&self) -> bool {
        false
    }

    fn observe(&mut self, event: &RwkvEvent, budget: RetentionBudget) {
        self.seq_counter += 1;
        match event {
            RwkvEvent::Assert {
                tick,
                id,
                key,
                value,
                payload_bytes,
            } => {
                self.acc.total_observe_ops += 4;
                if *payload_bytes > budget.max_retained_bytes {
                    self.overflowed = true;
                    self.acc.budget_overflow_events += 1;
                    finalize_eviction_accounting(&mut self.acc);
                    return;
                }
                if self.retracted_ids.contains(id) {
                    finalize_eviction_accounting(&mut self.acc);
                    return;
                }
                self.states.insert(id.clone(), FsrsState::initial(*tick));
                self.retained.insert(
                    id.clone(),
                    RetainedRecord {
                        item: RwkvRetainedItem {
                            assertion_id: id.clone(),
                            key: key.clone(),
                            value: value.clone(),
                            payload_bytes: *payload_bytes,
                        },
                        assert_seq: self.seq_counter,
                    },
                );
                self.enforce_capacity(*tick, budget);
            }
            RwkvEvent::Review { tick, id, outcome } => {
                self.acc.total_observe_ops += 4;
                if self.retracted_ids.contains(id) {
                    finalize_eviction_accounting(&mut self.acc);
                    return;
                }
                if let Some(st) = self.states.get_mut(id) {
                    st.review(*tick, *outcome);
                }
            }
            RwkvEvent::Retract { id, .. } => {
                self.acc.total_observe_ops += 2;
                self.retracted_ids.insert(id.clone());
                self.retained.remove(id);
                self.states.remove(id);
                self.acc.retraction_tombstones_applied += 1;
            }
            RwkvEvent::Compact { tick } => {
                self.acc.total_observe_ops += 2;
                self.enforce_capacity(*tick, budget);
            }
        }
        update_peaks(&mut self.acc, &self.retained, self.states.len());
        finalize_eviction_accounting(&mut self.acc);
    }

    fn predict_retrievability(
        &mut self,
        assertion_id: &str,
        tick: u64,
        _budget: RetentionBudget,
    ) -> RwkvPredictOutcome {
        self.acc.total_predict_ops += 4;
        finalize_eviction_accounting(&mut self.acc);
        if self.retracted_ids.contains(assertion_id) {
            return RwkvPredictOutcome::Predicted(0.0);
        }
        let r = self
            .states
            .get(assertion_id)
            .map(|st| st.retrievability(tick))
            .unwrap_or(0.5);
        RwkvPredictOutcome::Predicted(r)
    }

    fn retrieve(&mut self, key: &str, _tick: u64, _budget: RetentionBudget) -> RwkvRetrieveOutcome {
        self.acc.total_retrieve_ops += 2;
        finalize_eviction_accounting(&mut self.acc);
        if self.overflowed {
            return RwkvRetrieveOutcome::BudgetOverflow {
                detail: "fsrs_budget_overflow".into(),
            };
        }
        let items: Vec<RwkvRetainedItem> = self
            .retained
            .values()
            .filter(|rec| {
                rec.item.key == key && !self.retracted_ids.contains(&rec.item.assertion_id)
            })
            .map(|rec| rec.item.clone())
            .collect();
        RwkvRetrieveOutcome::Delivered(items)
    }

    fn accounting(&self) -> RwkvCostAccounting {
        self.acc.clone()
    }
}

// ---------------------------------------------------------------------------
// Arm 3: Deterministic Recency / LRU Baseline
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct LruState {
    last_tick: u64,
    last_seq: u64,
}

pub struct RecencyLruArm {
    states: BTreeMap<String, LruState>,
    retained: BTreeMap<String, RetainedRecord>,
    retracted_ids: BTreeSet<String>,
    seq_counter: u64,
    overflowed: bool,
    acc: RwkvCostAccounting,
}

impl RecencyLruArm {
    pub fn new() -> Self {
        Self {
            states: BTreeMap::new(),
            retained: BTreeMap::new(),
            retracted_ids: BTreeSet::new(),
            seq_counter: 0,
            overflowed: false,
            acc: RwkvCostAccounting {
                per_item_state_bytes: LRU_PER_ITEM_STATE_BYTES,
                ..RwkvCostAccounting::default()
            },
        }
    }

    fn enforce_capacity(&mut self, budget: RetentionBudget) {
        if self.retained.len() <= budget.max_retained_items
            && retained_bytes(&self.retained) <= budget.max_retained_bytes
        {
            return;
        }
        self.acc.total_eviction_decisions += 1;

        while self.retained.len() > budget.max_retained_items
            || retained_bytes(&self.retained) > budget.max_retained_bytes
        {
            let candidate_count = self.retained.len() as u64;
            let op_cost = candidate_count;
            self.acc.total_eviction_ops += op_cost;

            let mut victim_id: Option<String> = None;
            let mut victim_tick = u64::MAX;
            let mut victim_seq = u64::MAX;

            for id in self.retained.keys() {
                let st = self.states.get(id).copied().unwrap_or(LruState {
                    last_tick: 0,
                    last_seq: 0,
                });
                let replace = st.last_tick < victim_tick
                    || (st.last_tick == victim_tick && st.last_seq < victim_seq)
                    || (st.last_tick == victim_tick
                        && st.last_seq == victim_seq
                        && victim_id.as_ref().is_some_and(|v| id < v));
                if replace {
                    victim_tick = st.last_tick;
                    victim_seq = st.last_seq;
                    victim_id = Some(id.clone());
                }
            }
            if let Some(vid) = victim_id {
                self.retained.remove(&vid);
                self.acc.evictions_performed += 1;
            } else {
                break;
            }
        }
    }
}

impl Default for RecencyLruArm {
    fn default() -> Self {
        Self::new()
    }
}

impl RwkvDecayArm for RecencyLruArm {
    fn name(&self) -> &'static str {
        "recency_lru"
    }

    fn regime(&self) -> &'static str {
        "recency-lru"
    }

    fn execution_boundary(&self) -> &'static str {
        "bounded_contract_harness"
    }

    fn default_off_opt_in_required(&self) -> bool {
        false
    }

    fn observe(&mut self, event: &RwkvEvent, budget: RetentionBudget) {
        self.seq_counter += 1;
        match event {
            RwkvEvent::Assert {
                tick,
                id,
                key,
                value,
                payload_bytes,
            } => {
                self.acc.total_observe_ops += 1;
                if *payload_bytes > budget.max_retained_bytes {
                    self.overflowed = true;
                    self.acc.budget_overflow_events += 1;
                    finalize_eviction_accounting(&mut self.acc);
                    return;
                }
                if self.retracted_ids.contains(id) {
                    finalize_eviction_accounting(&mut self.acc);
                    return;
                }
                self.states.insert(
                    id.clone(),
                    LruState {
                        last_tick: *tick,
                        last_seq: self.seq_counter,
                    },
                );
                self.retained.insert(
                    id.clone(),
                    RetainedRecord {
                        item: RwkvRetainedItem {
                            assertion_id: id.clone(),
                            key: key.clone(),
                            value: value.clone(),
                            payload_bytes: *payload_bytes,
                        },
                        assert_seq: self.seq_counter,
                    },
                );
                self.enforce_capacity(budget);
            }
            RwkvEvent::Review { tick, id, .. } => {
                self.acc.total_observe_ops += 1;
                if self.retracted_ids.contains(id) {
                    finalize_eviction_accounting(&mut self.acc);
                    return;
                }
                if let Some(st) = self.states.get_mut(id) {
                    st.last_tick = *tick;
                    st.last_seq = self.seq_counter;
                }
            }
            RwkvEvent::Retract { id, .. } => {
                self.acc.total_observe_ops += 1;
                self.retracted_ids.insert(id.clone());
                self.retained.remove(id);
                self.states.remove(id);
                self.acc.retraction_tombstones_applied += 1;
            }
            RwkvEvent::Compact { .. } => {
                self.acc.total_observe_ops += 1;
                self.enforce_capacity(budget);
            }
        }
        update_peaks(&mut self.acc, &self.retained, self.states.len());
        finalize_eviction_accounting(&mut self.acc);
    }

    fn predict_retrievability(
        &mut self,
        assertion_id: &str,
        tick: u64,
        _budget: RetentionBudget,
    ) -> RwkvPredictOutcome {
        self.acc.total_predict_ops += 1;
        finalize_eviction_accounting(&mut self.acc);
        if self.retracted_ids.contains(assertion_id) {
            return RwkvPredictOutcome::Predicted(0.0);
        }
        let p = self
            .states
            .get(assertion_id)
            .map(|st| {
                let dt = tick.saturating_sub(st.last_tick) as f64;
                (-dt / 14.0).exp()
            })
            .unwrap_or(0.5);
        RwkvPredictOutcome::Predicted(p)
    }

    fn retrieve(&mut self, key: &str, _tick: u64, _budget: RetentionBudget) -> RwkvRetrieveOutcome {
        self.acc.total_retrieve_ops += 2;
        finalize_eviction_accounting(&mut self.acc);
        if self.overflowed {
            return RwkvRetrieveOutcome::BudgetOverflow {
                detail: "lru_budget_overflow".into(),
            };
        }
        let items: Vec<RwkvRetainedItem> = self
            .retained
            .values()
            .filter(|rec| {
                rec.item.key == key && !self.retracted_ids.contains(&rec.item.assertion_id)
            })
            .map(|rec| rec.item.clone())
            .collect();
        RwkvRetrieveOutcome::Delivered(items)
    }

    fn accounting(&self) -> RwkvCostAccounting {
        self.acc.clone()
    }
}

// ---------------------------------------------------------------------------
// Arm 4: Deterministic Frequency / LFU Baseline
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct LfuState {
    access_count: u64,
    last_tick: u64,
}

pub struct FrequencyLfuArm {
    states: BTreeMap<String, LfuState>,
    retained: BTreeMap<String, RetainedRecord>,
    retracted_ids: BTreeSet<String>,
    seq_counter: u64,
    overflowed: bool,
    acc: RwkvCostAccounting,
}

impl FrequencyLfuArm {
    pub fn new() -> Self {
        Self {
            states: BTreeMap::new(),
            retained: BTreeMap::new(),
            retracted_ids: BTreeSet::new(),
            seq_counter: 0,
            overflowed: false,
            acc: RwkvCostAccounting {
                per_item_state_bytes: LFU_PER_ITEM_STATE_BYTES,
                ..RwkvCostAccounting::default()
            },
        }
    }

    fn enforce_capacity(&mut self, budget: RetentionBudget) {
        if self.retained.len() <= budget.max_retained_items
            && retained_bytes(&self.retained) <= budget.max_retained_bytes
        {
            return;
        }
        self.acc.total_eviction_decisions += 1;

        while self.retained.len() > budget.max_retained_items
            || retained_bytes(&self.retained) > budget.max_retained_bytes
        {
            let candidate_count = self.retained.len() as u64;
            self.acc.total_eviction_ops += candidate_count;

            let mut victim_id: Option<String> = None;
            let mut victim_count = u64::MAX;
            let mut victim_tick = u64::MAX;

            for id in self.retained.keys() {
                let st = self.states.get(id).copied().unwrap_or(LfuState {
                    access_count: 0,
                    last_tick: 0,
                });
                let replace = st.access_count < victim_count
                    || (st.access_count == victim_count && st.last_tick < victim_tick)
                    || (st.access_count == victim_count
                        && st.last_tick == victim_tick
                        && victim_id.as_ref().is_some_and(|v| id < v));
                if replace {
                    victim_count = st.access_count;
                    victim_tick = st.last_tick;
                    victim_id = Some(id.clone());
                }
            }
            if let Some(vid) = victim_id {
                self.retained.remove(&vid);
                self.acc.evictions_performed += 1;
            } else {
                break;
            }
        }
    }
}

impl Default for FrequencyLfuArm {
    fn default() -> Self {
        Self::new()
    }
}

impl RwkvDecayArm for FrequencyLfuArm {
    fn name(&self) -> &'static str {
        "frequency_lfu"
    }

    fn regime(&self) -> &'static str {
        "frequency-lfu"
    }

    fn execution_boundary(&self) -> &'static str {
        "bounded_contract_harness"
    }

    fn default_off_opt_in_required(&self) -> bool {
        false
    }

    fn observe(&mut self, event: &RwkvEvent, budget: RetentionBudget) {
        self.seq_counter += 1;
        match event {
            RwkvEvent::Assert {
                tick,
                id,
                key,
                value,
                payload_bytes,
            } => {
                self.acc.total_observe_ops += 1;
                if *payload_bytes > budget.max_retained_bytes {
                    self.overflowed = true;
                    self.acc.budget_overflow_events += 1;
                    finalize_eviction_accounting(&mut self.acc);
                    return;
                }
                if self.retracted_ids.contains(id) {
                    finalize_eviction_accounting(&mut self.acc);
                    return;
                }
                self.states.insert(
                    id.clone(),
                    LfuState {
                        access_count: 1,
                        last_tick: *tick,
                    },
                );
                self.retained.insert(
                    id.clone(),
                    RetainedRecord {
                        item: RwkvRetainedItem {
                            assertion_id: id.clone(),
                            key: key.clone(),
                            value: value.clone(),
                            payload_bytes: *payload_bytes,
                        },
                        assert_seq: self.seq_counter,
                    },
                );
                self.enforce_capacity(budget);
            }
            RwkvEvent::Review { tick, id, .. } => {
                self.acc.total_observe_ops += 1;
                if self.retracted_ids.contains(id) {
                    finalize_eviction_accounting(&mut self.acc);
                    return;
                }
                if let Some(st) = self.states.get_mut(id) {
                    st.access_count += 1;
                    st.last_tick = *tick;
                }
            }
            RwkvEvent::Retract { id, .. } => {
                self.acc.total_observe_ops += 1;
                self.retracted_ids.insert(id.clone());
                self.retained.remove(id);
                self.states.remove(id);
                self.acc.retraction_tombstones_applied += 1;
            }
            RwkvEvent::Compact { .. } => {
                self.acc.total_observe_ops += 1;
                self.enforce_capacity(budget);
            }
        }
        update_peaks(&mut self.acc, &self.retained, self.states.len());
        finalize_eviction_accounting(&mut self.acc);
    }

    fn predict_retrievability(
        &mut self,
        assertion_id: &str,
        tick: u64,
        _budget: RetentionBudget,
    ) -> RwkvPredictOutcome {
        self.acc.total_predict_ops += 2;
        finalize_eviction_accounting(&mut self.acc);
        if self.retracted_ids.contains(assertion_id) {
            return RwkvPredictOutcome::Predicted(0.0);
        }
        let p = self
            .states
            .get(assertion_id)
            .and_then(|st| {
                let dt = tick.saturating_sub(st.last_tick) as f64;
                let logit = -0.9 + 0.42 * (st.access_count as f64) - 0.03 * dt;
                sigmoid(logit, "lfu_predict").ok()
            })
            .unwrap_or(0.5);
        RwkvPredictOutcome::Predicted(p)
    }

    fn retrieve(&mut self, key: &str, _tick: u64, _budget: RetentionBudget) -> RwkvRetrieveOutcome {
        self.acc.total_retrieve_ops += 2;
        finalize_eviction_accounting(&mut self.acc);
        if self.overflowed {
            return RwkvRetrieveOutcome::BudgetOverflow {
                detail: "lfu_budget_overflow".into(),
            };
        }
        let items: Vec<RwkvRetainedItem> = self
            .retained
            .values()
            .filter(|rec| {
                rec.item.key == key && !self.retracted_ids.contains(&rec.item.assertion_id)
            })
            .map(|rec| rec.item.clone())
            .collect();
        RwkvRetrieveOutcome::Delivered(items)
    }

    fn accounting(&self) -> RwkvCostAccounting {
        self.acc.clone()
    }
}

// ---------------------------------------------------------------------------
// Arm 7: Unavailable External Anki RWKV Checkpoint
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct UnavailableExternalAnkiRwkvArm {
    acc: RwkvCostAccounting,
}

impl RwkvDecayArm for UnavailableExternalAnkiRwkvArm {
    fn name(&self) -> &'static str {
        "rwkv_external_anki_checkpoint_unavailable"
    }

    fn regime(&self) -> &'static str {
        "external-anki-rwkv"
    }

    fn execution_boundary(&self) -> &'static str {
        "unavailable_external_runtime"
    }

    fn default_off_opt_in_required(&self) -> bool {
        false
    }

    fn observe(&mut self, _event: &RwkvEvent, _budget: RetentionBudget) {}

    fn predict_retrievability(
        &mut self,
        _assertion_id: &str,
        _tick: u64,
        _budget: RetentionBudget,
    ) -> RwkvPredictOutcome {
        RwkvPredictOutcome::Unavailable {
            detail: "external_anki_rwkv_checkpoint_not_executed_offline".into(),
        }
    }

    fn retrieve(
        &mut self,
        _key: &str,
        _tick: u64,
        _budget: RetentionBudget,
    ) -> RwkvRetrieveOutcome {
        RwkvRetrieveOutcome::Unavailable {
            detail: "external_anki_rwkv_checkpoint_not_executed_offline".into(),
        }
    }

    fn accounting(&self) -> RwkvCostAccounting {
        self.acc.clone()
    }
}

// ---------------------------------------------------------------------------
// Opt-in arm assembly, executable negative controls, and benchmark runner
// ---------------------------------------------------------------------------

pub fn opt_in_arms(config: RwkvRetrievabilityConfig) -> Result<Vec<Box<dyn RwkvDecayArm>>, String> {
    if !config.enabled {
        return Err(
            "rwkv_retrievability is default-off; explicit opt-in (enabled = true) is required"
                .into(),
        );
    }
    let weights = if config.use_trained_weights {
        default_calibrated_rwkv_weights()?.weights
    } else {
        RwkvWeights::untrained()
    };
    opt_in_arms_with_weights(config, &weights)
}

fn opt_in_arms_with_weights(
    config: RwkvRetrievabilityConfig,
    weights: &RwkvWeights,
) -> Result<Vec<Box<dyn RwkvDecayArm>>, String> {
    if !config.enabled {
        return Err(
            "rwkv_retrievability is default-off; explicit opt-in (enabled = true) is required"
                .into(),
        );
    }
    let main_rwkv = RwkvRetrievabilityArm::with_weights(
        RwkvRetrievabilityConfig {
            enabled: true,
            enforce_retraction_guard: config.enforce_retraction_guard,
            use_trained_weights: config.use_trained_weights,
        },
        weights.clone(),
    )?;
    let untrained_rwkv = RwkvRetrievabilityArm::with_weights(
        RwkvRetrievabilityConfig {
            enabled: true,
            enforce_retraction_guard: true,
            use_trained_weights: false,
        },
        RwkvWeights::untrained(),
    )?;
    let no_guard_rwkv = RwkvRetrievabilityArm::with_weights(
        RwkvRetrievabilityConfig {
            enabled: true,
            enforce_retraction_guard: false,
            use_trained_weights: true,
        },
        weights.clone(),
    )?;

    Ok(vec![
        Box::new(main_rwkv),
        Box::new(FsrsPowerLawArm::new()),
        Box::new(RecencyLruArm::new()),
        Box::new(FrequencyLfuArm::new()),
        Box::new(untrained_rwkv),
        Box::new(no_guard_rwkv),
        Box::new(UnavailableExternalAnkiRwkvArm::default()),
    ])
}

pub fn run_executable_negative_controls(
    suite: &RwkvSuite,
) -> Result<Vec<RwkvNegativeControlResult>, String> {
    let weights =
        calibrate_rwkv_weights_on_split(&disjoint_training_split(suite.training_seed)?)?.weights;
    run_executable_negative_controls_with_weights(suite, &weights)
}

fn run_executable_negative_controls_with_weights(
    suite: &RwkvSuite,
    weights: &RwkvWeights,
) -> Result<Vec<RwkvNegativeControlResult>, String> {
    // NC-01: Default-off guard rejects default config.
    let default_cfg = RwkvRetrievabilityConfig::default();
    let nc01_triggered = !default_cfg.enabled
        && RwkvRetrievabilityArm::new(default_cfg).is_err()
        && opt_in_arms(default_cfg).is_err()
        && evaluate_rwkv_arms(suite, default_cfg.enabled, Vec::new(), Vec::new()).is_err();
    let nc01 = RwkvNegativeControlResult {
        id: "nc_01_default_off_guard".into(),
        description: "Default RwkvRetrievabilityConfig::default() must have enabled == false and block opt-in constructors/evaluators".into(),
        triggered_expected_failure: nc01_triggered,
        detail: format!("default.enabled={}, constructors_blocked={nc01_triggered}", default_cfg.enabled),
    };

    // NC-02: Retraction-resurrection without guard leaks high-retrievability retracted item.
    let no_guard = RwkvRetrievabilityArm::with_weights(
        RwkvRetrievabilityConfig {
            enabled: true,
            enforce_retraction_guard: false,
            use_trained_weights: true,
        },
        weights.clone(),
    )?;
    let nc02_report = evaluate_rwkv_arms(suite, true, vec![Box::new(no_guard)], Vec::new())?;
    let nc02_resurrected = nc02_report.arms[0].recall.retraction_resurrection_count;
    let nc02 = RwkvNegativeControlResult {
        id: "nc_02_retraction_resurrection_without_guard".into(),
        description: "Bypassing retraction tombstone filtering causes high-retrievability retracted items to resurrect".into(),
        triggered_expected_failure: nc02_resurrected > 0,
        detail: format!("retraction_resurrection_count={nc02_resurrected}"),
    };

    // NC-03: Untrained / zero-history RWKV control exhibits degraded flat calibration.
    let untrained = RwkvRetrievabilityArm::with_weights(
        RwkvRetrievabilityConfig {
            enabled: true,
            enforce_retraction_guard: true,
            use_trained_weights: false,
        },
        RwkvWeights::untrained(),
    )?;
    let trained = RwkvRetrievabilityArm::with_weights(
        RwkvRetrievabilityConfig {
            enabled: true,
            enforce_retraction_guard: true,
            use_trained_weights: true,
        },
        weights.clone(),
    )?;
    let nc03_report = evaluate_rwkv_arms(
        suite,
        true,
        vec![Box::new(trained), Box::new(untrained)],
        Vec::new(),
    )?;
    let trained_brier = nc03_report.arms[0].calibration.brier_score.unwrap_or(1.0);
    let untrained_brier = nc03_report.arms[1].calibration.brier_score.unwrap_or(0.0);
    let nc03_triggered = untrained_brier > trained_brier + 0.04;
    let nc03 = RwkvNegativeControlResult {
        id: "nc_03_untrained_zero_history_rwkv".into(),
        description: "Zero-weight / zero-history RWKV control yields uncalibrated flat predictions worse than calibrated RWKV".into(),
        triggered_expected_failure: nc03_triggered,
        detail: format!("trained_brier={trained_brier:.4}, untrained_brier={untrained_brier:.4}"),
    };

    // NC-04: Matched capacity overflow / invalid budget rejection.
    let mut bad_budget_suite = suite.clone();
    bad_budget_suite.budget.max_retained_items = 0;
    let bad_budget_rejected = validate_rwkv_suite(&bad_budget_suite).is_err();
    let mut tight_arm = RwkvRetrievabilityArm::with_weights(
        RwkvRetrievabilityConfig {
            enabled: true,
            enforce_retraction_guard: true,
            use_trained_weights: true,
        },
        weights.clone(),
    )?;
    let tiny_budget = RetentionBudget {
        max_retained_bytes: 16,
        ..default_retention_budget()
    };
    tight_arm.observe(
        &RwkvEvent::Assert {
            tick: 0,
            id: "oversize_1".into(),
            key: "k".into(),
            value: "v".into(),
            payload_bytes: 64,
        },
        tiny_budget,
    );
    let overflow_outcome = tight_arm.retrieve("k", 1, tiny_budget);
    let overflow_caught = matches!(overflow_outcome, RwkvRetrieveOutcome::BudgetOverflow { .. });
    let nc04 = RwkvNegativeControlResult {
        id: "nc_04_matched_capacity_overflow_rejection".into(),
        description: "Zero-capacity budgets are rejected at validation and oversized payloads trigger explicit BudgetOverflow".into(),
        triggered_expected_failure: bad_budget_rejected && overflow_caught,
        detail: format!("bad_budget_rejected={bad_budget_rejected}, overflow_caught={overflow_caught}"),
    };

    // NC-05: Non-monotonic tick & unknown retraction rejected.
    let mut non_mono = suite.clone();
    non_mono.checkpoints[0].events.push(RwkvEvent::Retract {
        tick: 0,
        id: "nonexistent_id".into(),
    });
    let non_mono_rejected = validate_rwkv_suite(&non_mono).is_err();
    let nc05 = RwkvNegativeControlResult {
        id: "nc_05_non_monotonic_tick_or_unknown_retract_rejected".into(),
        description:
            "Suite validation rejects non-monotonic timestamps and retractions of non-active IDs"
                .into(),
        triggered_expected_failure: non_mono_rejected,
        detail: format!("invalid_suite_rejected={non_mono_rejected}"),
    };

    // NC-06: Disjoint training vs evaluation split has zero seed/ID overlap.
    let split = disjoint_training_split(suite.training_seed)?;
    let train_ids: BTreeSet<&str> = split.sequences.iter().map(|s| s.item_id.as_str()).collect();
    let mut eval_ids = BTreeSet::new();
    for cp in &suite.checkpoints {
        for ev in &cp.events {
            if let RwkvEvent::Assert { id, .. } = ev {
                eval_ids.insert(id.as_str());
            }
        }
    }
    let overlap_count = train_ids.intersection(&eval_ids).count();
    let seed_disjoint = suite.seed != suite.training_seed;
    let nc06_passed = overlap_count == 0 && seed_disjoint;
    let nc06 = RwkvNegativeControlResult {
        id: "nc_06_disjoint_split_zero_overlap".into(),
        description:
            "Disjoint calibration split shares zero seeds or item IDs with the evaluation suite"
                .into(),
        triggered_expected_failure: nc06_passed,
        detail: format!("id_overlap={overlap_count}, seed_disjoint={seed_disjoint}"),
    };

    Ok(vec![nc01, nc02, nc03, nc04, nc05, nc06])
}

pub fn evaluate_rwkv_retrievability(
    suite: &RwkvSuite,
    config: RwkvRetrievabilityConfig,
) -> Result<RwkvReport, String> {
    if !config.enabled {
        return Err(
            "rwkv_retrievability is default-off; explicit opt-in (enabled = true) is required"
                .into(),
        );
    }
    let split = disjoint_training_split(suite.training_seed)?;
    let weights = calibrate_rwkv_weights_on_split(&split)?.weights;
    let arms = opt_in_arms_with_weights(config, &weights)?;
    let negative_controls = run_executable_negative_controls_with_weights(suite, &weights)?;
    evaluate_rwkv_arms(suite, config.enabled, arms, negative_controls)
}

pub fn run_default_opt_in_benchmark() -> Result<(RwkvSuite, RwkvReport), String> {
    let suite = rwkv_retrievability_suite();
    let cfg = RwkvRetrievabilityConfig {
        enabled: true,
        ..RwkvRetrievabilityConfig::default()
    };
    let report = evaluate_rwkv_retrievability(&suite, cfg)?;
    Ok((suite, report))
}

#[allow(dead_code)]
fn _assert_answer_type_reachable(_ans: Answer) {}
