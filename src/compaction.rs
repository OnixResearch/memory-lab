//! Pure deterministic single-action vs full-history and periodic/threshold
//! compaction comparison domain (issue #15).
//! Evaluates corrected facts, retracted facts, unaffected facts, missing facts,
//! and unresolved conflicts under matched memory & compute budgets while keeping
//! retrieval/compaction coverage separate from reader quality.

use std::collections::{BTreeMap, BTreeSet};

use crate::{Answer, Count};

pub const COMPACTION_SUITE_ID: &str = "compaction-regimes-v1";
pub const MAX_COMPACTION_CHECKPOINTS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompactionBudget {
    pub max_context_bytes: usize,
    pub max_active_records: usize,
    pub threshold_bytes: usize,
    pub max_total_compute_ops: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompactionEvent {
    Assert {
        id: String,
        key: String,
        value: String,
        payload_bytes: usize,
    },
    Retract {
        id: String,
    },
    /// Action-trace output volume that grows raw history without adding a fact.
    NoiseAction {
        id: String,
        summary: String,
        payload_bytes: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompactionQueryCategory {
    CorrectedFact,
    RetractedFact,
    UnaffectedFact,
    MissingFact,
    ConflictFact,
}

impl CompactionQueryCategory {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::CorrectedFact => "corrected_fact",
            Self::RetractedFact => "retracted_fact",
            Self::UnaffectedFact => "unaffected_fact",
            Self::MissingFact => "missing_fact",
            Self::ConflictFact => "conflict_fact",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompactionQuerySpec {
    pub key: String,
    pub category: CompactionQueryCategory,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompactionCheckpoint {
    pub id: String,
    pub events: Vec<CompactionEvent>,
    pub queries: Vec<CompactionQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompactionSuite {
    pub id: String,
    pub budget: CompactionBudget,
    pub checkpoints: Vec<CompactionCheckpoint>,
}

/// Compacted/retained record delivered by a compaction arm to the fixed reader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompactedItem {
    pub assertion_id: String,
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompactionRetrieveOutcome {
    Delivered(Vec<CompactedItem>),
    BudgetOverflow { detail: String },
    Unavailable { detail: String },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompactionOverheadStats {
    pub peak_context_bytes: usize,
    pub total_compaction_runs: u64,
    pub compaction_overhead_ops: u64,
    pub total_compute_ops: u64,
    pub budget_overflow_events: u64,
}

pub trait CompactionArm {
    fn name(&self) -> &'static str;
    fn regime(&self) -> &'static str;
    fn observe(&mut self, event: &CompactionEvent, budget: CompactionBudget);
    fn retrieve(&mut self, key: &str, budget: CompactionBudget) -> CompactionRetrieveOutcome;
    fn stats(&self) -> CompactionOverheadStats;
}

/// Independent event-replay oracle: computes `(expected_answer, active_ids, retracted_values)`
/// strictly from raw event history without calling any compactor.
fn oracle_state(
    history: &[CompactionEvent],
    key: &str,
) -> (Answer, BTreeSet<String>, BTreeSet<String>) {
    let mut all_for_key: BTreeMap<&str, &str> = BTreeMap::new();
    let mut active: BTreeMap<&str, &str> = BTreeMap::new();
    for ev in history {
        match ev {
            CompactionEvent::Assert {
                id, key: k, value, ..
            } if k == key => {
                all_for_key.insert(id.as_str(), value.as_str());
                active.insert(id.as_str(), value.as_str());
            }
            CompactionEvent::Retract { id } => {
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

/// Fixed deterministic reader shared across all compaction arms so retrieval/compaction
/// coverage stays strictly separate from reader quality.
fn fixed_compaction_reader(delivered: &[CompactedItem]) -> Answer {
    let vals: BTreeSet<String> = delivered.iter().map(|i| i.value.clone()).collect();
    match vals.len() {
        0 => Answer::Unknown,
        1 => Answer::Value(vals.into_iter().next().unwrap()),
        _ => Answer::Conflict(vals.into_iter().collect()),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompactionMetrics {
    pub overall_accuracy: Count,
    pub corrected_facts_accuracy: Count,
    pub retraction_fidelity: Count,
    /// Lower is better: retracted/stale value returned on retracted or corrected queries.
    pub stale_fact_retention: Count,
    pub unaffected_facts_accuracy: Count,
    pub missing_facts_accuracy: Count,
    pub conflict_preservation: Count,
    /// Decoupled retrieval quality: required active assertion IDs preserved in compacted context.
    pub retrieval_coverage: Count,
    /// Decoupled reader quality conditioned on exact retrieval coverage.
    pub reader_accuracy_given_coverage: Count,
    pub answered_queries: usize,
    pub budget_overflow_queries: usize,
    pub unavailable_queries: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompactionObservation {
    pub checkpoint_id: String,
    pub key: String,
    pub category: CompactionQueryCategory,
    pub expected: Answer,
    pub observed_status: String,
    pub observed_answer: Option<Answer>,
    pub delivered_ids: Vec<String>,
    pub retrieval_covered: bool,
    pub stale_retained: bool,
    pub correct: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompactionArmReport {
    pub name: String,
    pub regime: String,
    pub metrics: CompactionMetrics,
    pub overhead: CompactionOverheadStats,
    pub observations: Vec<CompactionObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompactionReport {
    pub suite_id: String,
    pub budget: CompactionBudget,
    pub checkpoint_count: usize,
    pub arms: Vec<CompactionArmReport>,
}

pub fn validate_compaction_suite(suite: &CompactionSuite) -> Result<(), String> {
    if suite.id.is_empty()
        || suite.checkpoints.is_empty()
        || suite.checkpoints.len() > MAX_COMPACTION_CHECKPOINTS
    {
        return Err("invalid compaction suite bounds".into());
    }
    if suite.budget.max_context_bytes == 0 || suite.budget.max_active_records == 0 {
        return Err("compaction budget must be positive".into());
    }
    let mut seen_ids = BTreeSet::new();
    let mut active_asserts = BTreeSet::new();
    for cp in &suite.checkpoints {
        if cp.id.is_empty() || cp.queries.is_empty() {
            return Err("compaction checkpoint needs id and queries".into());
        }
        for ev in &cp.events {
            match ev {
                CompactionEvent::Assert { id, .. } => {
                    if !seen_ids.insert(id.as_str()) {
                        return Err(format!("duplicate compaction event ID: {id}"));
                    }
                    active_asserts.insert(id.as_str());
                }
                CompactionEvent::Retract { id } => {
                    if !active_asserts.remove(id.as_str()) {
                        return Err(format!("retraction names no active assertion: {id}"));
                    }
                }
                CompactionEvent::NoiseAction { id, .. } => {
                    if !seen_ids.insert(id.as_str()) {
                        return Err(format!("duplicate compaction noise ID: {id}"));
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn evaluate_compaction(
    suite: &CompactionSuite,
    arms: Vec<Box<dyn CompactionArm>>,
) -> Result<CompactionReport, String> {
    validate_compaction_suite(suite)?;
    if arms.is_empty() {
        return Err("at least one compaction arm is required".into());
    }
    let mut names = BTreeSet::new();
    for arm in &arms {
        if !names.insert(arm.name()) {
            return Err(format!("duplicate compaction arm name: {}", arm.name()));
        }
    }

    let mut arm_reports = Vec::with_capacity(arms.len());

    for mut arm in arms {
        let mut history = Vec::new();
        let mut metrics = CompactionMetrics::default();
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
                    CompactionQueryCategory::CorrectedFact => {
                        metrics.corrected_facts_accuracy.total += 1;
                    }
                    CompactionQueryCategory::RetractedFact => {
                        metrics.retraction_fidelity.total += 1;
                    }
                    CompactionQueryCategory::UnaffectedFact => {
                        metrics.unaffected_facts_accuracy.total += 1;
                    }
                    CompactionQueryCategory::MissingFact => {
                        metrics.missing_facts_accuracy.total += 1;
                    }
                    CompactionQueryCategory::ConflictFact => {
                        metrics.conflict_preservation.total += 1;
                    }
                }
                if !retracted_vals.is_empty() {
                    metrics.stale_fact_retention.total += 1;
                }
                metrics.retrieval_coverage.total += 1;

                match outcome {
                    CompactionRetrieveOutcome::Delivered(items) => {
                        metrics.answered_queries += 1;
                        let delivered_ids: Vec<String> =
                            items.iter().map(|i| i.assertion_id.clone()).collect();
                        let delivered_set: BTreeSet<String> =
                            delivered_ids.iter().cloned().collect();
                        let retrieval_covered = delivered_set == expected_ids;
                        let observed = fixed_compaction_reader(&items);
                        let correct = observed == expected;
                        let stale_retained = !retracted_vals.is_empty()
                            && items.iter().any(|i| retracted_vals.contains(&i.value));

                        metrics.overall_accuracy.hits += usize::from(correct);
                        metrics.retrieval_coverage.hits += usize::from(retrieval_covered);
                        if retrieval_covered {
                            metrics.reader_accuracy_given_coverage.total += 1;
                            metrics.reader_accuracy_given_coverage.hits += usize::from(correct);
                        }
                        if stale_retained {
                            metrics.stale_fact_retention.hits += 1;
                        }
                        match q.category {
                            CompactionQueryCategory::CorrectedFact => {
                                metrics.corrected_facts_accuracy.hits += usize::from(correct);
                            }
                            CompactionQueryCategory::RetractedFact => {
                                metrics.retraction_fidelity.hits += usize::from(correct);
                            }
                            CompactionQueryCategory::UnaffectedFact => {
                                metrics.unaffected_facts_accuracy.hits += usize::from(correct);
                            }
                            CompactionQueryCategory::MissingFact => {
                                metrics.missing_facts_accuracy.hits += usize::from(correct);
                            }
                            CompactionQueryCategory::ConflictFact => {
                                metrics.conflict_preservation.hits += usize::from(correct);
                            }
                        }

                        observations.push(CompactionObservation {
                            checkpoint_id: cp.id.clone(),
                            key: q.key.clone(),
                            category: q.category,
                            expected,
                            observed_status: "delivered".into(),
                            observed_answer: Some(observed),
                            delivered_ids,
                            retrieval_covered,
                            stale_retained,
                            correct,
                        });
                    }
                    CompactionRetrieveOutcome::BudgetOverflow { detail } => {
                        metrics.budget_overflow_queries += 1;
                        observations.push(CompactionObservation {
                            checkpoint_id: cp.id.clone(),
                            key: q.key.clone(),
                            category: q.category,
                            expected,
                            observed_status: format!("budget_overflow:{detail}"),
                            observed_answer: None,
                            delivered_ids: Vec::new(),
                            retrieval_covered: false,
                            stale_retained: false,
                            correct: false,
                        });
                    }
                    CompactionRetrieveOutcome::Unavailable { detail } => {
                        metrics.unavailable_queries += 1;
                        observations.push(CompactionObservation {
                            checkpoint_id: cp.id.clone(),
                            key: q.key.clone(),
                            category: q.category,
                            expected,
                            observed_status: format!("unavailable:{detail}"),
                            observed_answer: None,
                            delivered_ids: Vec::new(),
                            retrieval_covered: false,
                            stale_retained: false,
                            correct: false,
                        });
                    }
                }
            }
        }

        arm_reports.push(CompactionArmReport {
            name: arm.name().into(),
            regime: arm.regime().into(),
            metrics,
            overhead: arm.stats(),
            observations,
        });
    }

    Ok(CompactionReport {
        suite_id: suite.id.clone(),
        budget: suite.budget,
        checkpoint_count: suite.checkpoints.len(),
        arms: arm_reports,
    })
}
