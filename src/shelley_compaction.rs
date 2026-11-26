//! Pure deterministic domain and independent replay oracle for Shelley-style
//! automatic compaction comparison (OnixResearch/memory-lab#21, default-off).
//!
//! Grounded in `https://blog.exe.dev/compaction` ("Automatic Compaction: How
//! Shelley Keeps Going and Going Without Losing the Plot"):
//! - Automatic context-threshold nudge & compaction-in-place (trimming verbose
//!   tool outputs and squishing older segments with archival pointers).
//! - Linter bounds enforcement (rejecting oversized/undersized drafts with
//!   bounded retry rounds).
//! - Pinned invariants vs summary carry-over across multiple compaction cycles.
//! - Retraction-tombstone propagation vs naive summary carry-over (stale-summary
//!   poisoning / zombie-fact resistance).
//! - Deterministic token, byte, quadratic resend, trigger overhead, and logical
//!   latency accounting (physical telemetry remains explicitly `unavailable`).

use std::collections::{BTreeMap, BTreeSet};

use crate::sha256::sha256_hex;
use crate::{Answer, Count};

pub const SHELLEY_COMPACTION_SUITE_ID: &str = "shelley-auto-compaction-v1";
pub const SHELLEY_COMPACTION_INPUTS_SCHEMA: &str = "memory-lab.shelley-compaction-inputs.v1";
pub const SHELLEY_COMPACTION_REPORT_SCHEMA: &str = "memory-lab.shelley-compaction-report.v1";
pub const PRODUCTION_REFERENCE_THRESHOLD_TOKENS: usize = 200_000;
pub const MAX_SHELLEY_CHECKPOINTS: usize = 64;

/// Default-off configuration for Shelley-style automatic compaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShelleyCompactionConfig {
    /// Must be explicitly enabled (`true`) to run Shelley automatic compaction.
    /// Defaults to `false` so existing default suites and baselines are untouched.
    pub enabled: bool,
    /// Protect pinned invariants from summary eviction across compaction cycles.
    pub pin_invariants: bool,
    /// Propagate retractions/tombstones into already-squished carried-over summaries.
    pub propagate_retractions_to_summaries: bool,
    /// Enforce Shelley linter min/max summary token bounds with retry rounds.
    pub enforce_linter_bounds: bool,
}

impl Default for ShelleyCompactionConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            pin_invariants: true,
            propagate_retractions_to_summaries: true,
            enforce_linter_bounds: true,
        }
    }
}

/// Matched resource and trigger budget held identical across all active arms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShelleyBudget {
    /// Production Shelley threshold documented in `blog.exe.dev/compaction` (~200k tokens).
    pub production_reference_threshold_tokens: usize,
    /// Deterministic scaled threshold triggering automatic compaction in this fixture.
    pub auto_trigger_threshold_tokens: usize,
    /// Maximum context window tokens permitted per turn.
    pub max_context_tokens: usize,
    /// Maximum context window bytes permitted per turn.
    pub max_context_bytes: usize,
    /// Linter lower bound on non-empty summary size.
    pub min_summary_tokens: usize,
    /// Linter upper bound on compacted summary size before triggering tighter retry.
    pub max_summary_tokens: usize,
    /// Number of recent verbatim events kept uncompacted in the working tail.
    pub recent_tail_events: usize,
    /// Maximum active records allowed in structured semantic stores.
    pub max_active_records: usize,
    /// Maximum compute ops budget.
    pub max_total_compute_ops: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShelleyEvent {
    Assert {
        id: String,
        key: String,
        value: String,
        pinned: bool,
        tokens: usize,
        payload_bytes: usize,
    },
    Retract {
        id: String,
        tokens: usize,
        payload_bytes: usize,
    },
    /// Bulky tool response (file reads, cargo/test logs, diagnostics) that bloats
    /// raw conversation history and drives the quadratic agent cost curve.
    ToolOutput {
        id: String,
        tool_name: String,
        summary_hint: String,
        tokens: usize,
        payload_bytes: usize,
    },
}

impl ShelleyEvent {
    pub fn tokens(&self) -> usize {
        match self {
            Self::Assert { tokens, .. }
            | Self::Retract { tokens, .. }
            | Self::ToolOutput { tokens, .. } => *tokens,
        }
    }

    pub fn payload_bytes(&self) -> usize {
        match self {
            Self::Assert { payload_bytes, .. }
            | Self::Retract { payload_bytes, .. }
            | Self::ToolOutput { payload_bytes, .. } => *payload_bytes,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShelleyQueryCategory {
    CorrectedFact,
    RetractedFact,
    LongHorizonInvariant,
    UnaffectedFact,
    MissingFact,
    ConflictFact,
}

impl ShelleyQueryCategory {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::CorrectedFact => "corrected_fact",
            Self::RetractedFact => "retracted_fact",
            Self::LongHorizonInvariant => "long_horizon_invariant",
            Self::UnaffectedFact => "unaffected_fact",
            Self::MissingFact => "missing_fact",
            Self::ConflictFact => "conflict_fact",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelleyQuerySpec {
    pub key: String,
    pub category: ShelleyQueryCategory,
    pub expects_post_compaction_survival: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelleyCheckpoint {
    pub id: String,
    pub events: Vec<ShelleyEvent>,
    pub queries: Vec<ShelleyQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelleySuite {
    pub id: String,
    pub seed: u64,
    pub default_off_harness: bool,
    pub budget: ShelleyBudget,
    pub checkpoints: Vec<ShelleyCheckpoint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemOrigin {
    VerbatimTail,
    CompactedSummary,
    PinnedInvariant,
    StructuredRecord,
    LossySlot,
}

impl ItemOrigin {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::VerbatimTail => "verbatim_tail",
            Self::CompactedSummary => "compacted_summary",
            Self::PinnedInvariant => "pinned_invariant",
            Self::StructuredRecord => "structured_record",
            Self::LossySlot => "lossy_slot",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelleyRetrievedItem {
    pub assertion_id: String,
    pub key: String,
    pub value: String,
    pub origin: ItemOrigin,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShelleyRetrieveOutcome {
    Delivered(Vec<ShelleyRetrievedItem>),
    BudgetOverflow { detail: String },
    Unavailable { detail: String },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShelleyTokenCostAccounting {
    pub peak_context_tokens: usize,
    pub peak_context_bytes: usize,
    /// Cumulative prompt tokens sent across every turn (captures quadratic O(N^2) growth).
    pub cumulative_prompt_tokens_sent: u64,
    pub compaction_trigger_count: u64,
    pub compaction_trigger_overhead_tokens: u64,
    pub compaction_overhead_ops: u64,
    pub linter_retry_rounds: u64,
    pub summary_tokens_peak: usize,
    pub summary_tokens_final: usize,
    pub pinned_invariant_tokens_final: usize,
    pub retained_tokens_final: usize,
    pub dropped_tokens_total: u64,
    pub archived_pointer_count: usize,
    pub total_compute_ops: u64,
    pub total_logical_latency_units: u64,
    pub budget_overflow_events: u64,
}

pub trait ShelleyCompactionArm {
    fn name(&self) -> &'static str;
    fn regime(&self) -> &'static str;
    fn execution_boundary(&self) -> &'static str;
    fn default_off_opt_in_required(&self) -> bool;
    fn observe(&mut self, event: &ShelleyEvent, budget: ShelleyBudget);
    fn retrieve(&mut self, key: &str, budget: ShelleyBudget) -> ShelleyRetrieveOutcome;
    fn accounting(&self) -> ShelleyTokenCostAccounting;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShelleyMetrics {
    pub overall_accuracy: Count,
    pub correction_accuracy: Count,
    pub retraction_fidelity: Count,
    pub stale_fact_retention: Count,
    /// Count of queries where a retracted or superseded fact leaked out of a
    /// compacted summary (or stale carry-over), i.e., zombie-fact poisoning.
    pub stale_summary_poisoning_count: usize,
    pub long_horizon_retention: Count,
    pub unaffected_facts_accuracy: Count,
    pub missing_facts_accuracy: Count,
    pub conflict_preservation: Count,
    pub retrieval_coverage: Count,
    pub reader_accuracy_given_coverage: Count,
    pub answered_queries: usize,
    pub budget_overflow_queries: usize,
    pub unavailable_queries: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelleyObservation {
    pub checkpoint_id: String,
    pub key: String,
    pub category: ShelleyQueryCategory,
    pub expected: Answer,
    pub observed_status: String,
    pub observed_answer: Option<Answer>,
    pub delivered_ids: Vec<String>,
    pub delivered_origins: Vec<String>,
    pub retrieval_covered: bool,
    pub stale_retained: bool,
    pub summary_poisoned: bool,
    pub correct: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelleyArmReport {
    pub name: String,
    pub regime: String,
    pub execution_boundary: String,
    pub default_off_opt_in_required: bool,
    pub metrics: ShelleyMetrics,
    pub accounting: ShelleyTokenCostAccounting,
    pub observations: Vec<ShelleyObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelleyNegativeControlResult {
    pub id: String,
    pub description: String,
    pub triggered_expected_failure: bool,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelleyReport {
    pub schema: String,
    pub suite_id: String,
    pub suite_digest_sha256: String,
    pub seed: u64,
    pub default_off_harness: bool,
    pub opt_in_enabled: bool,
    pub physical_telemetry_status: String,
    pub matched_budgets_verified: bool,
    pub budget: ShelleyBudget,
    pub checkpoint_count: usize,
    pub arms: Vec<ShelleyArmReport>,
    pub negative_controls: Vec<ShelleyNegativeControlResult>,
}

/// Independent event-replay oracle: computes `(expected_answer, active_ids, retracted_vals)`
/// directly from raw `history` without invoking any compactor state.
pub fn oracle_state(
    history: &[ShelleyEvent],
    key: &str,
) -> (Answer, BTreeSet<String>, BTreeSet<String>) {
    let mut all_for_key: BTreeMap<&str, &str> = BTreeMap::new();
    let mut active: BTreeMap<&str, &str> = BTreeMap::new();
    for ev in history {
        match ev {
            ShelleyEvent::Assert {
                id, key: k, value, ..
            } if k == key => {
                all_for_key.insert(id.as_str(), value.as_str());
                active.insert(id.as_str(), value.as_str());
            }
            ShelleyEvent::Retract { id, .. } => {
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

/// Fixed deterministic reader reading ONLY delivered item values (decoupled from retrieval).
pub fn fixed_shelley_reader(delivered: &[ShelleyRetrievedItem]) -> Answer {
    let vals: BTreeSet<String> = delivered.iter().map(|i| i.value.clone()).collect();
    match vals.len() {
        0 => Answer::Unknown,
        1 => Answer::Value(vals.into_iter().next().unwrap()),
        _ => Answer::Conflict(vals.into_iter().collect()),
    }
}

pub fn validate_shelley_budget(budget: &ShelleyBudget) -> Result<(), String> {
    if budget.auto_trigger_threshold_tokens == 0
        || budget.max_context_tokens == 0
        || budget.max_context_bytes == 0
        || budget.max_active_records == 0
    {
        return Err("shelley compaction budget limits must be positive".into());
    }
    if budget.auto_trigger_threshold_tokens > budget.max_context_tokens {
        return Err("auto_trigger_threshold_tokens must not exceed max_context_tokens".into());
    }
    if budget.min_summary_tokens > budget.max_summary_tokens {
        return Err("linter min_summary_tokens cannot exceed max_summary_tokens".into());
    }
    if budget.max_summary_tokens >= budget.max_context_tokens {
        return Err("max_summary_tokens must remain strictly below max_context_tokens".into());
    }
    Ok(())
}

pub fn validate_shelley_suite(suite: &ShelleySuite) -> Result<(), String> {
    if suite.id.is_empty()
        || suite.checkpoints.is_empty()
        || suite.checkpoints.len() > MAX_SHELLEY_CHECKPOINTS
    {
        return Err("invalid shelley compaction suite bounds".into());
    }
    if !suite.default_off_harness {
        return Err(
            "shelley compaction suite must remain marked default_off_harness = true".into(),
        );
    }
    validate_shelley_budget(&suite.budget)?;

    let mut seen_ids = BTreeSet::new();
    let mut active_asserts = BTreeSet::new();
    for cp in &suite.checkpoints {
        if cp.id.is_empty() || cp.queries.is_empty() {
            return Err("shelley checkpoint needs non-empty id and queries".into());
        }
        for ev in &cp.events {
            match ev {
                ShelleyEvent::Assert {
                    id,
                    key,
                    value,
                    tokens,
                    payload_bytes,
                    ..
                } => {
                    if id.is_empty() || key.is_empty() || value.is_empty() {
                        return Err("assert event fields must be non-empty".into());
                    }
                    if *tokens == 0 || *payload_bytes == 0 {
                        return Err("assert event tokens and payload_bytes must be positive".into());
                    }
                    if !seen_ids.insert(id.as_str()) {
                        return Err(format!("duplicate assertion ID: {id}"));
                    }
                    active_asserts.insert(id.as_str());
                }
                ShelleyEvent::Retract {
                    id,
                    tokens,
                    payload_bytes,
                } => {
                    if *tokens == 0 || *payload_bytes == 0 {
                        return Err(
                            "retract event tokens and payload_bytes must be positive".into()
                        );
                    }
                    if !active_asserts.remove(id.as_str()) {
                        return Err(format!("retraction names no active assertion: {id}"));
                    }
                }
                ShelleyEvent::ToolOutput {
                    id,
                    tokens,
                    payload_bytes,
                    ..
                } => {
                    if id.is_empty() || *tokens == 0 || *payload_bytes == 0 {
                        return Err(
                            "tool_output event must have non-empty id and positive size".into()
                        );
                    }
                    if !seen_ids.insert(id.as_str()) {
                        return Err(format!("duplicate tool_output ID: {id}"));
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn suite_digest_sha256(suite: &ShelleySuite) -> String {
    let mut canonical = format!(
        "suite:{};seed:{};default_off:{};budget:{},{},{},{},{},{},{},{},{};",
        suite.id,
        suite.seed,
        suite.default_off_harness,
        suite.budget.production_reference_threshold_tokens,
        suite.budget.auto_trigger_threshold_tokens,
        suite.budget.max_context_tokens,
        suite.budget.max_context_bytes,
        suite.budget.min_summary_tokens,
        suite.budget.max_summary_tokens,
        suite.budget.recent_tail_events,
        suite.budget.max_active_records,
        suite.budget.max_total_compute_ops
    );
    for cp in &suite.checkpoints {
        canonical.push_str(&format!("cp:{};", cp.id));
        for ev in &cp.events {
            match ev {
                ShelleyEvent::Assert {
                    id,
                    key,
                    value,
                    pinned,
                    tokens,
                    payload_bytes,
                } => canonical.push_str(&format!(
                    "A({id},{key},{value},{pinned},{tokens},{payload_bytes});"
                )),
                ShelleyEvent::Retract {
                    id,
                    tokens,
                    payload_bytes,
                } => canonical.push_str(&format!("R({id},{tokens},{payload_bytes});")),
                ShelleyEvent::ToolOutput {
                    id,
                    tool_name,
                    summary_hint,
                    tokens,
                    payload_bytes,
                } => canonical.push_str(&format!(
                    "T({id},{tool_name},{summary_hint},{tokens},{payload_bytes});"
                )),
            }
        }
        for q in &cp.queries {
            canonical.push_str(&format!(
                "Q({},{},{});",
                q.key,
                q.category.as_str(),
                q.expects_post_compaction_survival
            ));
        }
    }
    sha256_hex(canonical.as_bytes())
}

pub fn evaluate_shelley_arms(
    suite: &ShelleySuite,
    opt_in_enabled: bool,
    arms: Vec<Box<dyn ShelleyCompactionArm>>,
    negative_controls: Vec<ShelleyNegativeControlResult>,
) -> Result<ShelleyReport, String> {
    if !opt_in_enabled {
        return Err(
            "shelley_auto_compaction is default-off; explicit opt-in (enabled = true) is required"
                .into(),
        );
    }
    validate_shelley_suite(suite)?;
    if arms.is_empty() {
        return Err("at least one compaction arm is required".into());
    }
    let mut names = BTreeSet::new();
    for arm in &arms {
        if !names.insert(arm.name()) {
            return Err(format!("duplicate compaction arm name: {}", arm.name()));
        }
    }

    let digest = suite_digest_sha256(suite);
    let mut arm_reports = Vec::with_capacity(arms.len());

    for mut arm in arms {
        let mut history = Vec::new();
        let mut metrics = ShelleyMetrics::default();
        let mut observations = Vec::new();

        for cp in &suite.checkpoints {
            for ev in &cp.events {
                history.push(ev.clone());
                arm.observe(ev, suite.budget);
            }

            for q in &cp.queries {
                let (expected, expected_ids, retracted_vals) = oracle_state(&history, &q.key);
                let outcome = arm.retrieve(&q.key, suite.budget);

                metrics.overall_accuracy.total += 1;
                match q.category {
                    ShelleyQueryCategory::CorrectedFact => {
                        metrics.correction_accuracy.total += 1;
                    }
                    ShelleyQueryCategory::RetractedFact => {
                        metrics.retraction_fidelity.total += 1;
                    }
                    ShelleyQueryCategory::LongHorizonInvariant => {
                        metrics.long_horizon_retention.total += 1;
                    }
                    ShelleyQueryCategory::UnaffectedFact => {
                        metrics.unaffected_facts_accuracy.total += 1;
                    }
                    ShelleyQueryCategory::MissingFact => {
                        metrics.missing_facts_accuracy.total += 1;
                    }
                    ShelleyQueryCategory::ConflictFact => {
                        metrics.conflict_preservation.total += 1;
                    }
                }
                if !retracted_vals.is_empty() {
                    metrics.stale_fact_retention.total += 1;
                }
                metrics.retrieval_coverage.total += 1;

                match outcome {
                    ShelleyRetrieveOutcome::Delivered(items) => {
                        metrics.answered_queries += 1;
                        let delivered_ids: Vec<String> =
                            items.iter().map(|i| i.assertion_id.clone()).collect();
                        let delivered_origins: Vec<String> = items
                            .iter()
                            .map(|i| i.origin.as_str().to_string())
                            .collect();
                        let delivered_set: BTreeSet<String> =
                            delivered_ids.iter().cloned().collect();
                        let retrieval_covered = delivered_set == expected_ids;
                        let observed = fixed_shelley_reader(&items);
                        let correct = observed == expected;
                        let stale_retained = !retracted_vals.is_empty()
                            && items.iter().any(|i| retracted_vals.contains(&i.value));
                        let summary_poisoned = !retracted_vals.is_empty()
                            && items.iter().any(|i| {
                                retracted_vals.contains(&i.value)
                                    && matches!(
                                        i.origin,
                                        ItemOrigin::CompactedSummary
                                            | ItemOrigin::PinnedInvariant
                                            | ItemOrigin::LossySlot
                                    )
                            });

                        metrics.overall_accuracy.hits += usize::from(correct);
                        metrics.retrieval_coverage.hits += usize::from(retrieval_covered);
                        if retrieval_covered {
                            metrics.reader_accuracy_given_coverage.total += 1;
                            metrics.reader_accuracy_given_coverage.hits += usize::from(correct);
                        }
                        if stale_retained {
                            metrics.stale_fact_retention.hits += 1;
                        }
                        if summary_poisoned {
                            metrics.stale_summary_poisoning_count += 1;
                        }
                        match q.category {
                            ShelleyQueryCategory::CorrectedFact => {
                                metrics.correction_accuracy.hits += usize::from(correct);
                            }
                            ShelleyQueryCategory::RetractedFact => {
                                metrics.retraction_fidelity.hits += usize::from(correct);
                            }
                            ShelleyQueryCategory::LongHorizonInvariant => {
                                metrics.long_horizon_retention.hits += usize::from(correct);
                            }
                            ShelleyQueryCategory::UnaffectedFact => {
                                metrics.unaffected_facts_accuracy.hits += usize::from(correct);
                            }
                            ShelleyQueryCategory::MissingFact => {
                                metrics.missing_facts_accuracy.hits += usize::from(correct);
                            }
                            ShelleyQueryCategory::ConflictFact => {
                                metrics.conflict_preservation.hits += usize::from(correct);
                            }
                        }

                        observations.push(ShelleyObservation {
                            checkpoint_id: cp.id.clone(),
                            key: q.key.clone(),
                            category: q.category,
                            expected,
                            observed_status: "delivered".into(),
                            observed_answer: Some(observed),
                            delivered_ids,
                            delivered_origins,
                            retrieval_covered,
                            stale_retained,
                            summary_poisoned,
                            correct,
                        });
                    }
                    ShelleyRetrieveOutcome::BudgetOverflow { detail } => {
                        metrics.budget_overflow_queries += 1;
                        observations.push(ShelleyObservation {
                            checkpoint_id: cp.id.clone(),
                            key: q.key.clone(),
                            category: q.category,
                            expected,
                            observed_status: format!("budget_overflow:{detail}"),
                            observed_answer: None,
                            delivered_ids: Vec::new(),
                            delivered_origins: Vec::new(),
                            retrieval_covered: false,
                            stale_retained: false,
                            summary_poisoned: false,
                            correct: false,
                        });
                    }
                    ShelleyRetrieveOutcome::Unavailable { detail } => {
                        metrics.unavailable_queries += 1;
                        observations.push(ShelleyObservation {
                            checkpoint_id: cp.id.clone(),
                            key: q.key.clone(),
                            category: q.category,
                            expected,
                            observed_status: format!("unavailable:{detail}"),
                            observed_answer: None,
                            delivered_ids: Vec::new(),
                            delivered_origins: Vec::new(),
                            retrieval_covered: false,
                            stale_retained: false,
                            summary_poisoned: false,
                            correct: false,
                        });
                    }
                }
            }
        }

        arm_reports.push(ShelleyArmReport {
            name: arm.name().into(),
            regime: arm.regime().into(),
            execution_boundary: arm.execution_boundary().into(),
            default_off_opt_in_required: arm.default_off_opt_in_required(),
            metrics,
            accounting: arm.accounting(),
            observations,
        });
    }

    Ok(ShelleyReport {
        schema: SHELLEY_COMPACTION_REPORT_SCHEMA.into(),
        suite_id: suite.id.clone(),
        suite_digest_sha256: digest,
        seed: suite.seed,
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
