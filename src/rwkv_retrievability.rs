//! Pure deterministic domain, independent replay oracle, calibration scorer,
//! and matched-budget evaluation loop for RWKV-style retrievability/decay
//! prediction vs deterministic recency/LFU/FSRS baselines
//! (OnixResearch/memory-lab#22, default-off).
//!
//! Strictly dependency-free, zero I/O, zero clocks/env/global state, and zero
//! float `.max()`/`.min()` calls.

use std::collections::{BTreeMap, BTreeSet};

use crate::sha256::sha256_hex;
use crate::{Answer, Count};

pub const RWKV_RETRIEVABILITY_SUITE_ID: &str = "rwkv-retrievability-decay-v1";
pub const RWKV_RETRIEVABILITY_INPUTS_SCHEMA: &str = "memory-lab.rwkv-retrievability-inputs.v1";
pub const RWKV_RETRIEVABILITY_REPORT_SCHEMA: &str = "memory-lab.rwkv-retrievability-report.v1";
pub const MAX_RWKV_CHECKPOINTS: usize = 64;
pub const PROB_EPSILON: f64 = 1e-6;

// ---------------------------------------------------------------------------
// Finite-checked float arithmetic helpers (zero `.max()` / `.min()` calls)
// ---------------------------------------------------------------------------

pub fn ensure_finite(v: f64, label: &str) -> Result<f64, String> {
    if !v.is_finite() {
        return Err(format!("non-finite float in {label}"));
    }
    Ok(v)
}

pub fn finite_abs(v: f64, label: &str) -> Result<f64, String> {
    let v = ensure_finite(v, label)?;
    Ok(if v < 0.0 { -v } else { v })
}

pub fn finite_max(a: f64, b: f64, label: &str) -> Result<f64, String> {
    let a = ensure_finite(a, label)?;
    let b = ensure_finite(b, label)?;
    Ok(if a > b { a } else { b })
}

pub fn finite_min(a: f64, b: f64, label: &str) -> Result<f64, String> {
    let a = ensure_finite(a, label)?;
    let b = ensure_finite(b, label)?;
    Ok(if a < b { a } else { b })
}

pub fn clamp_finite(v: f64, lo: f64, hi: f64, label: &str) -> Result<f64, String> {
    let v = ensure_finite(v, label)?;
    let lo = ensure_finite(lo, label)?;
    let hi = ensure_finite(hi, label)?;
    if lo > hi {
        return Err(format!("invalid clamp range in {label}"));
    }
    if v < lo {
        Ok(lo)
    } else if v > hi {
        Ok(hi)
    } else {
        Ok(v)
    }
}

pub fn clamp_prob(p: f64, label: &str) -> Result<f64, String> {
    clamp_finite(p, PROB_EPSILON, 1.0 - PROB_EPSILON, label)
}

pub fn safe_div(numerator: f64, denominator: f64, label: &str) -> Result<Option<f64>, String> {
    let n = ensure_finite(numerator, label)?;
    let d = ensure_finite(denominator, label)?;
    if d == 0.0 {
        return Ok(None);
    }
    let q = n / d;
    ensure_finite(q, label)?;
    Ok(Some(q))
}

pub fn sigmoid(x: f64, label: &str) -> Result<f64, String> {
    let x = clamp_finite(x, -30.0, 30.0, label)?;
    let out = 1.0 / (1.0 + (-x).exp());
    ensure_finite(out, label)
}

// ---------------------------------------------------------------------------
// Configuration, budgets, events, and suite schema
// ---------------------------------------------------------------------------

/// Default-off configuration for RWKV-style retrievability/decay prediction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RwkvRetrievabilityConfig {
    /// Must be explicitly set `true` to run the RWKV predictor or benchmark.
    pub enabled: bool,
    /// Enforce retraction tombstones so high predicted retrievability never
    /// resurrects retracted or superseded assertions.
    pub enforce_retraction_guard: bool,
    /// Use weights calibrated on the disjoint training split (`true`), vs
    /// zero-history/untrained negative control (`false`).
    pub use_trained_weights: bool,
}

impl Default for RwkvRetrievabilityConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            enforce_retraction_guard: true,
            use_trained_weights: true,
        }
    }
}

/// Matched retention-capacity and compute budget held identical across arms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetentionBudget {
    pub max_retained_items: usize,
    pub max_retained_bytes: usize,
    pub compaction_horizon_ticks: u64,
    pub max_compute_ops_per_decision: u64,
    pub max_total_compute_ops: u64,
    pub ece_bins: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewOutcome {
    Hit,
    Lapse,
}

impl ReviewOutcome {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Hit => "hit",
            Self::Lapse => "lapse",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RwkvEvent {
    Assert {
        tick: u64,
        id: String,
        key: String,
        value: String,
        payload_bytes: usize,
    },
    Review {
        tick: u64,
        id: String,
        outcome: ReviewOutcome,
    },
    Retract {
        tick: u64,
        id: String,
    },
    Compact {
        tick: u64,
    },
}

impl RwkvEvent {
    pub fn tick(&self) -> u64 {
        match self {
            Self::Assert { tick, .. }
            | Self::Review { tick, .. }
            | Self::Retract { tick, .. }
            | Self::Compact { tick } => *tick,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RwkvQueryCategory {
    SpacedLongHorizon,
    BurstyTransient,
    MultiLapseFragile,
    CorrectedFact,
    RetractedFact,
    ConflictFact,
    MissingFact,
}

impl RwkvQueryCategory {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::SpacedLongHorizon => "spaced_long_horizon",
            Self::BurstyTransient => "bursty_transient",
            Self::MultiLapseFragile => "multi_lapse_fragile",
            Self::CorrectedFact => "corrected_fact",
            Self::RetractedFact => "retracted_fact",
            Self::ConflictFact => "conflict_fact",
            Self::MissingFact => "missing_fact",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RwkvQuerySpec {
    pub tick: u64,
    pub key: String,
    pub category: RwkvQueryCategory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RwkvProbeCategory {
    SpacedConsolidated,
    MassedBurst,
    MultiLapse,
    EarlyRecency,
}

impl RwkvProbeCategory {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::SpacedConsolidated => "spaced_consolidated",
            Self::MassedBurst => "massed_burst",
            Self::MultiLapse => "multi_lapse",
            Self::EarlyRecency => "early_recency",
        }
    }
}

/// Retrievability probe. `target_recalled` is evaluator-only and is NEVER
/// exposed to any arm's `observe` or `predict_retrievability`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RwkvProbeSpec {
    pub tick: u64,
    pub assertion_id: String,
    pub category: RwkvProbeCategory,
    pub target_recalled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RwkvCheckpoint {
    pub id: String,
    pub events: Vec<RwkvEvent>,
    pub probes: Vec<RwkvProbeSpec>,
    pub queries: Vec<RwkvQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RwkvSuite {
    pub id: String,
    pub seed: u64,
    pub training_seed: u64,
    pub training_split_digest_sha256: String,
    pub default_off_harness: bool,
    pub budget: RetentionBudget,
    pub checkpoints: Vec<RwkvCheckpoint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RwkvRetainedItem {
    pub assertion_id: String,
    pub key: String,
    pub value: String,
    pub payload_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RwkvRetrieveOutcome {
    Delivered(Vec<RwkvRetainedItem>),
    BudgetOverflow { detail: String },
    Unavailable { detail: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum RwkvPredictOutcome {
    Predicted(f64),
    Unavailable { detail: String },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RwkvCostAccounting {
    pub per_item_state_bytes: usize,
    pub peak_state_bytes: usize,
    pub peak_retained_items: usize,
    pub peak_retained_bytes: usize,
    pub total_observe_ops: u64,
    pub total_eviction_decisions: u64,
    pub total_eviction_ops: u64,
    pub eviction_ops_per_decision_milli: u64,
    pub evictions_performed: u64,
    pub total_predict_ops: u64,
    pub total_retrieve_ops: u64,
    pub total_compute_ops: u64,
    pub budget_overflow_events: u64,
    pub retraction_tombstones_applied: u64,
}

pub trait RwkvDecayArm {
    fn name(&self) -> &'static str;
    fn regime(&self) -> &'static str;
    fn execution_boundary(&self) -> &'static str;
    fn default_off_opt_in_required(&self) -> bool;
    fn observe(&mut self, event: &RwkvEvent, budget: RetentionBudget);
    fn predict_retrievability(
        &mut self,
        assertion_id: &str,
        tick: u64,
        budget: RetentionBudget,
    ) -> RwkvPredictOutcome;
    fn retrieve(&mut self, key: &str, tick: u64, budget: RetentionBudget) -> RwkvRetrieveOutcome;
    fn accounting(&self) -> RwkvCostAccounting;
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CalibrationMetrics {
    pub probe_count: usize,
    pub brier_score: Option<f64>,
    pub brier_bps: Option<u64>,
    pub log_loss: Option<f64>,
    pub log_loss_milli: Option<u64>,
    pub ece: Option<f64>,
    pub ece_bps: Option<u64>,
    pub mean_predicted: Option<f64>,
    pub empirical_rate: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecallMetrics {
    pub overall_accuracy: Count,
    pub spaced_long_horizon_retention: Count,
    pub bursty_transient_accuracy: Count,
    pub multi_lapse_fragile_accuracy: Count,
    pub correction_accuracy: Count,
    pub retraction_fidelity: Count,
    pub conflict_preservation: Count,
    pub missing_facts_accuracy: Count,
    pub retrieval_coverage: Count,
    pub reader_accuracy_given_coverage: Count,
    pub retraction_resurrection_count: usize,
    pub answered_queries: usize,
    pub budget_overflow_queries: usize,
    pub unavailable_queries: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RwkvProbeObservation {
    pub checkpoint_id: String,
    pub tick: u64,
    pub assertion_id: String,
    pub category: RwkvProbeCategory,
    pub target_recalled: bool,
    pub predicted_retrievability: Option<f64>,
    pub status: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RwkvRecallObservation {
    pub checkpoint_id: String,
    pub tick: u64,
    pub key: String,
    pub category: RwkvQueryCategory,
    pub expected: Answer,
    pub observed_status: String,
    pub observed_answer: Option<Answer>,
    pub delivered_ids: Vec<String>,
    pub retrieval_covered: bool,
    pub retraction_resurrected: bool,
    pub correct: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RwkvArmReport {
    pub name: String,
    pub regime: String,
    pub execution_boundary: String,
    pub default_off_opt_in_required: bool,
    pub calibration: CalibrationMetrics,
    pub recall: RecallMetrics,
    pub accounting: RwkvCostAccounting,
    pub probe_observations: Vec<RwkvProbeObservation>,
    pub recall_observations: Vec<RwkvRecallObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RwkvNegativeControlResult {
    pub id: String,
    pub description: String,
    pub triggered_expected_failure: bool,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RwkvReport {
    pub schema: String,
    pub suite_id: String,
    pub suite_digest_sha256: String,
    pub seed: u64,
    pub training_seed: u64,
    pub training_split_digest_sha256: String,
    pub default_off_harness: bool,
    pub opt_in_enabled: bool,
    pub physical_telemetry_status: String,
    pub matched_budgets_verified: bool,
    pub budget: RetentionBudget,
    pub checkpoint_count: usize,
    pub arms: Vec<RwkvArmReport>,
    pub negative_controls: Vec<RwkvNegativeControlResult>,
}

// ---------------------------------------------------------------------------
// Independent event-replay oracle & decoupled fixed reader
// ---------------------------------------------------------------------------

/// Independent event-replay oracle: computes `(expected_answer, active_ids, retracted_values)`
/// strictly from raw event history without invoking any decay predictor or cache state.
pub fn oracle_state(
    history: &[RwkvEvent],
    key: &str,
) -> (Answer, BTreeSet<String>, BTreeSet<String>) {
    let mut all_for_key: BTreeMap<&str, &str> = BTreeMap::new();
    let mut active: BTreeMap<&str, &str> = BTreeMap::new();
    for ev in history {
        match ev {
            RwkvEvent::Assert {
                id, key: k, value, ..
            } if k == key => {
                all_for_key.insert(id.as_str(), value.as_str());
                active.insert(id.as_str(), value.as_str());
            }
            RwkvEvent::Retract { id, .. } => {
                active.remove(id.as_str());
            }
            _ => {}
        }
    }
    let active_ids: BTreeSet<String> = active.keys().map(|k| (*k).to_string()).collect();
    let active_vals: BTreeSet<String> = active.values().map(|v| (*v).to_string()).collect();
    let retracted_vals: BTreeSet<String> = all_for_key
        .iter()
        .filter(|(id, _)| !active.contains_key(*id))
        .map(|(_, v)| (*v).to_string())
        .filter(|v| !active_vals.contains(v))
        .collect();
    let answer = match active_vals.len() {
        0 => Answer::Unknown,
        1 => Answer::Value(active_vals.into_iter().next().unwrap()),
        _ => Answer::Conflict(active_vals.into_iter().collect()),
    };
    (answer, active_ids, retracted_vals)
}

/// Fixed deterministic reader operating strictly on delivered retained items.
pub fn fixed_decay_reader(delivered: &[RwkvRetainedItem]) -> Answer {
    let vals: BTreeSet<String> = delivered.iter().map(|i| i.value.clone()).collect();
    match vals.len() {
        0 => Answer::Unknown,
        1 => Answer::Value(vals.into_iter().next().unwrap()),
        _ => Answer::Conflict(vals.into_iter().collect()),
    }
}

// ---------------------------------------------------------------------------
// Validation & digests
// ---------------------------------------------------------------------------

pub fn validate_rwkv_budget(budget: &RetentionBudget) -> Result<(), String> {
    if budget.max_retained_items == 0
        || budget.max_retained_bytes == 0
        || budget.max_compute_ops_per_decision == 0
        || budget.max_total_compute_ops == 0
    {
        return Err("retention budget limits must be positive".into());
    }
    if budget.ece_bins < 2 || budget.ece_bins > 20 {
        return Err("ece_bins must be in 2..=20".into());
    }
    Ok(())
}

pub fn validate_rwkv_suite(suite: &RwkvSuite) -> Result<(), String> {
    if suite.id.is_empty()
        || suite.checkpoints.is_empty()
        || suite.checkpoints.len() > MAX_RWKV_CHECKPOINTS
    {
        return Err("invalid rwkv retrievability suite bounds".into());
    }
    if !suite.default_off_harness {
        return Err(
            "rwkv retrievability suite must remain marked default_off_harness = true".into(),
        );
    }
    if suite.seed == suite.training_seed {
        return Err("evaluation seed must be disjoint from training_seed".into());
    }
    validate_rwkv_budget(&suite.budget)?;

    let mut seen_ids = BTreeSet::new();
    let mut active_ids = BTreeSet::new();
    let mut last_tick = 0u64;
    let mut first_event = true;

    for cp in &suite.checkpoints {
        if cp.id.is_empty()
            || (cp.events.is_empty() && cp.probes.is_empty() && cp.queries.is_empty())
        {
            return Err("checkpoint must have non-empty id and contents".into());
        }
        for ev in &cp.events {
            let t = ev.tick();
            if !first_event && t < last_tick {
                return Err(format!("non-monotonic event tick: {t} < {last_tick}"));
            }
            first_event = false;
            last_tick = t;
            match ev {
                RwkvEvent::Assert {
                    id,
                    key,
                    value,
                    payload_bytes,
                    ..
                } => {
                    if id.is_empty() || key.is_empty() || value.is_empty() || *payload_bytes == 0 {
                        return Err(
                            "assert event must have non-empty fields and positive bytes".into()
                        );
                    }
                    if !seen_ids.insert(id.as_str()) {
                        return Err(format!("duplicate assertion ID: {id}"));
                    }
                    active_ids.insert(id.as_str());
                }
                RwkvEvent::Review { id, .. } => {
                    if !active_ids.contains(id.as_str()) {
                        return Err(format!("review references non-active assertion: {id}"));
                    }
                }
                RwkvEvent::Retract { id, .. } => {
                    if !active_ids.remove(id.as_str()) {
                        return Err(format!("retraction names no active assertion: {id}"));
                    }
                }
                RwkvEvent::Compact { .. } => {}
            }
        }
        for p in &cp.probes {
            if p.tick < last_tick {
                return Err(format!(
                    "non-monotonic probe tick: {} < {last_tick}",
                    p.tick
                ));
            }
            if !active_ids.contains(p.assertion_id.as_str()) {
                return Err(format!(
                    "probe references non-active assertion: {}",
                    p.assertion_id
                ));
            }
        }
        for q in &cp.queries {
            if q.tick < last_tick {
                return Err(format!(
                    "non-monotonic query tick: {} < {last_tick}",
                    q.tick
                ));
            }
            if q.key.is_empty() {
                return Err("query key must be non-empty".into());
            }
        }
    }
    Ok(())
}

pub fn suite_digest_sha256(suite: &RwkvSuite) -> String {
    let mut canonical = format!(
        "suite:{};seed:{};train_seed:{};train_digest:{};default_off:{};budget:{},{},{},{},{},{};",
        suite.id,
        suite.seed,
        suite.training_seed,
        suite.training_split_digest_sha256,
        suite.default_off_harness,
        suite.budget.max_retained_items,
        suite.budget.max_retained_bytes,
        suite.budget.compaction_horizon_ticks,
        suite.budget.max_compute_ops_per_decision,
        suite.budget.max_total_compute_ops,
        suite.budget.ece_bins
    );
    for cp in &suite.checkpoints {
        canonical.push_str(&format!("cp:{};", cp.id));
        for ev in &cp.events {
            match ev {
                RwkvEvent::Assert {
                    tick,
                    id,
                    key,
                    value,
                    payload_bytes,
                } => canonical.push_str(&format!("A({tick},{id},{key},{value},{payload_bytes});")),
                RwkvEvent::Review { tick, id, outcome } => {
                    canonical.push_str(&format!("V({tick},{id},{});", outcome.as_str()));
                }
                RwkvEvent::Retract { tick, id } => {
                    canonical.push_str(&format!("R({tick},{id});"));
                }
                RwkvEvent::Compact { tick } => {
                    canonical.push_str(&format!("C({tick});"));
                }
            }
        }
        for p in &cp.probes {
            canonical.push_str(&format!(
                "P({},{},{},{});",
                p.tick,
                p.assertion_id,
                p.category.as_str(),
                p.target_recalled
            ));
        }
        for q in &cp.queries {
            canonical.push_str(&format!("Q({},{},{});", q.tick, q.key, q.category.as_str()));
        }
    }
    sha256_hex(canonical.as_bytes())
}

// ---------------------------------------------------------------------------
// Calibration metrics computation
// ---------------------------------------------------------------------------

pub fn compute_calibration_metrics(
    samples: &[(f64, bool)],
    ece_bins: usize,
) -> Result<CalibrationMetrics, String> {
    if samples.is_empty() {
        return Ok(CalibrationMetrics::default());
    }
    let n = samples.len();
    let n_f = n as f64;
    let mut brier_sum = 0.0f64;
    let mut loss_sum = 0.0f64;
    let mut pred_sum = 0.0f64;
    let mut pos_count = 0usize;

    let mut bin_counts = vec![0usize; ece_bins];
    let mut bin_pred_sums = vec![0.0f64; ece_bins];
    let mut bin_pos_sums = vec![0usize; ece_bins];

    for &(raw_p, y_bool) in samples {
        let p = clamp_prob(raw_p, "calibration_prob")?;
        let y = if y_bool { 1.0 } else { 0.0 };
        let diff = p - y;
        brier_sum += diff * diff;
        let term = if y_bool { -p.ln() } else { -(1.0 - p).ln() };
        loss_sum += ensure_finite(term, "log_loss_term")?;
        pred_sum += p;
        if y_bool {
            pos_count += 1;
        }
        let scaled = (p * (ece_bins as f64)).floor() as usize;
        let bin = if scaled >= ece_bins {
            ece_bins - 1
        } else {
            scaled
        };
        bin_counts[bin] += 1;
        bin_pred_sums[bin] += p;
        if y_bool {
            bin_pos_sums[bin] += 1;
        }
    }

    let brier = safe_div(brier_sum, n_f, "brier")?.unwrap_or(0.0);
    let log_loss = safe_div(loss_sum, n_f, "log_loss")?.unwrap_or(0.0);
    let mean_pred = safe_div(pred_sum, n_f, "mean_pred")?.unwrap_or(0.0);
    let empirical_rate = safe_div(pos_count as f64, n_f, "empirical_rate")?.unwrap_or(0.0);

    let mut ece = 0.0f64;
    for b in 0..ece_bins {
        if bin_counts[b] > 0 {
            let cnt = bin_counts[b] as f64;
            let conf = bin_pred_sums[b] / cnt;
            let acc = (bin_pos_sums[b] as f64) / cnt;
            let gap = finite_abs(acc - conf, "ece_gap")?;
            ece += (cnt / n_f) * gap;
        }
    }
    ensure_finite(ece, "ece")?;

    Ok(CalibrationMetrics {
        probe_count: n,
        brier_score: Some(brier),
        brier_bps: Some((brier * 10_000.0).round() as u64),
        log_loss: Some(log_loss),
        log_loss_milli: Some((log_loss * 1000.0).round() as u64),
        ece: Some(ece),
        ece_bps: Some((ece * 10_000.0).round() as u64),
        mean_predicted: Some(mean_pred),
        empirical_rate: Some(empirical_rate),
    })
}

// ---------------------------------------------------------------------------
// Evaluation driver
// ---------------------------------------------------------------------------

pub fn evaluate_rwkv_arms(
    suite: &RwkvSuite,
    opt_in_enabled: bool,
    arms: Vec<Box<dyn RwkvDecayArm>>,
    negative_controls: Vec<RwkvNegativeControlResult>,
) -> Result<RwkvReport, String> {
    if !opt_in_enabled {
        return Err(
            "rwkv_retrievability is default-off; explicit opt-in (enabled = true) is required"
                .into(),
        );
    }
    validate_rwkv_suite(suite)?;
    if arms.is_empty() {
        return Err("at least one rwkv comparison arm is required".into());
    }
    let mut names = BTreeSet::new();
    for arm in &arms {
        if !names.insert(arm.name()) {
            return Err(format!("duplicate arm name: {}", arm.name()));
        }
    }

    let digest = suite_digest_sha256(suite);
    let mut arm_reports = Vec::with_capacity(arms.len());

    for mut arm in arms {
        let mut history = Vec::new();
        let mut recall = RecallMetrics::default();
        let mut cal_samples: Vec<(f64, bool)> = Vec::new();
        let mut probe_observations = Vec::new();
        let mut recall_observations = Vec::new();

        for cp in &suite.checkpoints {
            for ev in &cp.events {
                history.push(ev.clone());
                arm.observe(ev, suite.budget);
            }

            for probe in &cp.probes {
                match arm.predict_retrievability(&probe.assertion_id, probe.tick, suite.budget) {
                    RwkvPredictOutcome::Predicted(p) => {
                        let p_clamped = clamp_prob(p, "arm_predict")?;
                        cal_samples.push((p_clamped, probe.target_recalled));
                        probe_observations.push(RwkvProbeObservation {
                            checkpoint_id: cp.id.clone(),
                            tick: probe.tick,
                            assertion_id: probe.assertion_id.clone(),
                            category: probe.category,
                            target_recalled: probe.target_recalled,
                            predicted_retrievability: Some(p_clamped),
                            status: "predicted".into(),
                        });
                    }
                    RwkvPredictOutcome::Unavailable { detail } => {
                        probe_observations.push(RwkvProbeObservation {
                            checkpoint_id: cp.id.clone(),
                            tick: probe.tick,
                            assertion_id: probe.assertion_id.clone(),
                            category: probe.category,
                            target_recalled: probe.target_recalled,
                            predicted_retrievability: None,
                            status: format!("unavailable:{detail}"),
                        });
                    }
                }
            }

            for q in &cp.queries {
                let (expected, expected_ids, retracted_vals) = oracle_state(&history, &q.key);
                let outcome = arm.retrieve(&q.key, q.tick, suite.budget);

                recall.overall_accuracy.total += 1;
                match q.category {
                    RwkvQueryCategory::SpacedLongHorizon => {
                        recall.spaced_long_horizon_retention.total += 1;
                    }
                    RwkvQueryCategory::BurstyTransient => {
                        recall.bursty_transient_accuracy.total += 1;
                    }
                    RwkvQueryCategory::MultiLapseFragile => {
                        recall.multi_lapse_fragile_accuracy.total += 1;
                    }
                    RwkvQueryCategory::CorrectedFact => {
                        recall.correction_accuracy.total += 1;
                    }
                    RwkvQueryCategory::RetractedFact => {
                        recall.retraction_fidelity.total += 1;
                    }
                    RwkvQueryCategory::ConflictFact => {
                        recall.conflict_preservation.total += 1;
                    }
                    RwkvQueryCategory::MissingFact => {
                        recall.missing_facts_accuracy.total += 1;
                    }
                }
                recall.retrieval_coverage.total += 1;

                match outcome {
                    RwkvRetrieveOutcome::Delivered(items) => {
                        recall.answered_queries += 1;
                        let delivered_ids: Vec<String> =
                            items.iter().map(|i| i.assertion_id.clone()).collect();
                        let delivered_set: BTreeSet<String> =
                            delivered_ids.iter().cloned().collect();
                        let retrieval_covered = delivered_set == expected_ids;
                        let observed = fixed_decay_reader(&items);
                        let correct = observed == expected;
                        let retraction_resurrected = !retracted_vals.is_empty()
                            && items.iter().any(|i| retracted_vals.contains(&i.value));

                        recall.overall_accuracy.hits += usize::from(correct);
                        recall.retrieval_coverage.hits += usize::from(retrieval_covered);
                        if retrieval_covered {
                            recall.reader_accuracy_given_coverage.total += 1;
                            recall.reader_accuracy_given_coverage.hits += usize::from(correct);
                        }
                        if retraction_resurrected {
                            recall.retraction_resurrection_count += 1;
                        }
                        match q.category {
                            RwkvQueryCategory::SpacedLongHorizon => {
                                recall.spaced_long_horizon_retention.hits += usize::from(correct);
                            }
                            RwkvQueryCategory::BurstyTransient => {
                                recall.bursty_transient_accuracy.hits += usize::from(correct);
                            }
                            RwkvQueryCategory::MultiLapseFragile => {
                                recall.multi_lapse_fragile_accuracy.hits += usize::from(correct);
                            }
                            RwkvQueryCategory::CorrectedFact => {
                                recall.correction_accuracy.hits += usize::from(correct);
                            }
                            RwkvQueryCategory::RetractedFact => {
                                recall.retraction_fidelity.hits += usize::from(correct);
                            }
                            RwkvQueryCategory::ConflictFact => {
                                recall.conflict_preservation.hits += usize::from(correct);
                            }
                            RwkvQueryCategory::MissingFact => {
                                recall.missing_facts_accuracy.hits += usize::from(correct);
                            }
                        }

                        recall_observations.push(RwkvRecallObservation {
                            checkpoint_id: cp.id.clone(),
                            tick: q.tick,
                            key: q.key.clone(),
                            category: q.category,
                            expected,
                            observed_status: "delivered".into(),
                            observed_answer: Some(observed),
                            delivered_ids,
                            retrieval_covered,
                            retraction_resurrected,
                            correct,
                        });
                    }
                    RwkvRetrieveOutcome::BudgetOverflow { detail } => {
                        recall.budget_overflow_queries += 1;
                        recall_observations.push(RwkvRecallObservation {
                            checkpoint_id: cp.id.clone(),
                            tick: q.tick,
                            key: q.key.clone(),
                            category: q.category,
                            expected,
                            observed_status: format!("budget_overflow:{detail}"),
                            observed_answer: None,
                            delivered_ids: Vec::new(),
                            retrieval_covered: false,
                            retraction_resurrected: false,
                            correct: false,
                        });
                    }
                    RwkvRetrieveOutcome::Unavailable { detail } => {
                        recall.unavailable_queries += 1;
                        recall_observations.push(RwkvRecallObservation {
                            checkpoint_id: cp.id.clone(),
                            tick: q.tick,
                            key: q.key.clone(),
                            category: q.category,
                            expected,
                            observed_status: format!("unavailable:{detail}"),
                            observed_answer: None,
                            delivered_ids: Vec::new(),
                            retrieval_covered: false,
                            retraction_resurrected: false,
                            correct: false,
                        });
                    }
                }
            }
        }

        let calibration = compute_calibration_metrics(&cal_samples, suite.budget.ece_bins)?;
        arm_reports.push(RwkvArmReport {
            name: arm.name().into(),
            regime: arm.regime().into(),
            execution_boundary: arm.execution_boundary().into(),
            default_off_opt_in_required: arm.default_off_opt_in_required(),
            calibration,
            recall,
            accounting: arm.accounting(),
            probe_observations,
            recall_observations,
        });
    }

    Ok(RwkvReport {
        schema: RWKV_RETRIEVABILITY_REPORT_SCHEMA.into(),
        suite_id: suite.id.clone(),
        suite_digest_sha256: digest,
        seed: suite.seed,
        training_seed: suite.training_seed,
        training_split_digest_sha256: suite.training_split_digest_sha256.clone(),
        default_off_harness: suite.default_off_harness,
        opt_in_enabled,
        physical_telemetry_status: "unavailable".into(),
        matched_budgets_verified: true,
        budget: suite.budget,
        checkpoint_count: suite.checkpoints.len(),
        arms: arm_reports,
        negative_controls,
    })
}
