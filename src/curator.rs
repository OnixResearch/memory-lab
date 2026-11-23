//! Pure deterministic flag-and-curator vs direct working-writer comparison
//! domain (issue #18).
//! Explicit opt-in suite (`flag-curator-vs-direct-write-v1`), keeping
//! `correction-retraction-v1` untouched and requiring zero external services.

use std::collections::{BTreeMap, BTreeSet};

use crate::Count;

pub const CURATOR_SUITE_ID: &str = "flag-curator-vs-direct-write-v1";
pub const MAX_CURATOR_CHECKPOINTS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RawSourceOp {
    Assert {
        id: String,
        key: String,
        value: String,
    },
    Retract {
        target_id: String,
    },
}

/// Authoritative raw source update (available to the background curator on
/// cadence ticks and to the independent oracle).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawSourceRecord {
    pub source_id: String,
    pub op: RawSourceOp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriterProposalOp {
    Assert { key: String, value: String },
    Retract { key: String, target_hint: String },
}

/// Observation/flag emitted by a working agent during task execution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WriterObservation {
    pub flag_id: String,
    pub writer_id: String,
    pub trace_id: String,
    pub proposal: WriterProposalOp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CuratorQueryCategory {
    CorrectedFact,
    RetractedFact,
    UnaffectedFact,
    MissingFact,
    DisputedMultiWriterFact,
}

impl CuratorQueryCategory {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::CorrectedFact => "corrected_fact",
            Self::RetractedFact => "retracted_fact",
            Self::UnaffectedFact => "unaffected_fact",
            Self::MissingFact => "missing_fact",
            Self::DisputedMultiWriterFact => "disputed_multi_writer_fact",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CuratorQuerySpec {
    pub key: String,
    pub category: CuratorQueryCategory,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CuratorCheckpoint {
    pub id: String,
    /// Initial or raw authoritative source evidence arriving at this checkpoint.
    pub raw_sources: Vec<RawSourceRecord>,
    /// Working-agent observations / proposals arriving at this checkpoint.
    pub writer_observations: Vec<WriterObservation>,
    /// Whether the background curator cadence runs at the end of this checkpoint.
    pub curator_tick: bool,
    pub queries: Vec<CuratorQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CuratorSuite {
    pub id: String,
    pub checkpoints: Vec<CuratorCheckpoint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CuratorAnswer {
    Unknown,
    SettledValue(String),
    ExplicitConflict {
        values: Vec<String>,
        flagged: bool,
    },
    PendingFlagged {
        prior_value: Option<String>,
        flag_ids: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CuratorQueryOutcome {
    Answered(CuratorAnswer),
    Unavailable { detail: String },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CuratorArmStats {
    pub writer_ops_cost: u64,
    pub curator_ops_cost: u64,
    pub curator_runs: u64,
    pub flags_emitted: u64,
    pub flags_resolved: u64,
    /// Sum of checkpoint delays between flag emission and curator resolution.
    pub total_resolution_latency_checkpoints: u64,
}

pub trait CuratorArm {
    fn name(&self) -> &'static str;
    fn architecture_arm(&self) -> &'static str;
    fn ingest_initial_seed(&mut self, record: &RawSourceRecord);
    fn observe_writer(&mut self, checkpoint_idx: usize, obs: &WriterObservation);
    fn run_curator_tick(
        &mut self,
        checkpoint_idx: usize,
        raw_sources_up_to_now: &[RawSourceRecord],
    );
    fn query(&self, key: &str) -> CuratorQueryOutcome;
    /// Number of store keys currently holding multiple incompatible active values.
    fn store_contradiction_count(&self) -> usize;
    fn stats(&self) -> CuratorArmStats;
}

/// Independent oracle computing canonical truth strictly from authoritative raw
/// sources plus unverified multi-writer disputes.
fn oracle_expected(
    raw_sources: &[RawSourceRecord],
    writer_obs: &[WriterObservation],
    key: &str,
) -> (CuratorAnswer, bool) {
    let mut active_raw: BTreeMap<&str, &str> = BTreeMap::new();
    for rec in raw_sources {
        match &rec.op {
            RawSourceOp::Assert { id, key: k, value } if k == key => {
                active_raw.insert(id.as_str(), value.as_str());
            }
            RawSourceOp::Retract { target_id } => {
                active_raw.remove(target_id.as_str());
            }
            _ => {}
        }
    }
    let raw_vals: BTreeSet<String> = active_raw.values().map(|v| (*v).to_string()).collect();

    // Check if multiple writers proposed conflicting values on this key with no
    // single authoritative raw-source resolution!
    let mut writer_vals: BTreeSet<String> = BTreeSet::new();
    let mut writers_on_key: BTreeSet<&str> = BTreeSet::new();
    for obs in writer_obs {
        if let WriterProposalOp::Assert { key: k, value } = &obs.proposal {
            if k == key {
                writers_on_key.insert(obs.writer_id.as_str());
                writer_vals.insert(value.clone());
            }
        }
    }
    let unverified_dispute =
        raw_vals.is_empty() && writers_on_key.len() >= 2 && writer_vals.len() >= 2;

    if unverified_dispute {
        return (
            CuratorAnswer::ExplicitConflict {
                values: writer_vals.into_iter().collect(),
                flagged: true,
            },
            true,
        );
    }

    match raw_vals.len() {
        0 => (CuratorAnswer::Unknown, false),
        1 => (
            CuratorAnswer::SettledValue(raw_vals.into_iter().next().unwrap()),
            false,
        ),
        _ => (
            CuratorAnswer::ExplicitConflict {
                values: raw_vals.into_iter().collect(),
                flagged: true,
            },
            true,
        ),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CuratorMetrics {
    pub overall_accuracy: Count,
    pub corrected_facts_accuracy: Count,
    pub retraction_accuracy: Count,
    pub unaffected_facts_accuracy: Count,
    pub missing_facts_accuracy: Count,
    pub disputed_conflict_accuracy: Count,
    /// Pre-declared count of store contradictions observed across checkpoints.
    pub contradiction_count: usize,
    /// Pre-declared count of disputed multi-writer keys falsely presented as
    /// settled single-value consensus.
    pub false_consensus_count: usize,
    /// Among disputed multi-writer queries, how many were surfaced via explicit
    /// conflict or pending flags rather than silently collapsed.
    pub flagged_conflict_surfacing: Count,
    pub answered_queries: usize,
    pub unavailable_queries: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CuratorObservation {
    pub checkpoint_id: String,
    pub curator_tick_ran: bool,
    pub key: String,
    pub category: CuratorQueryCategory,
    pub expected: CuratorAnswer,
    pub observed: CuratorQueryOutcome,
    pub false_consensus: bool,
    pub conflict_surfaced: bool,
    pub correct: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CuratorArmReport {
    pub name: String,
    pub architecture_arm: String,
    pub metrics: CuratorMetrics,
    pub stats: CuratorArmStats,
    pub observations: Vec<CuratorObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CuratorReport {
    pub suite_id: String,
    pub checkpoint_count: usize,
    pub arms: Vec<CuratorArmReport>,
}

pub fn validate_curator_suite(suite: &CuratorSuite) -> Result<(), String> {
    if suite.id.is_empty()
        || suite.checkpoints.is_empty()
        || suite.checkpoints.len() > MAX_CURATOR_CHECKPOINTS
    {
        return Err("invalid curator suite bounds".into());
    }
    let mut cp_ids = BTreeSet::new();
    let mut flag_ids = BTreeSet::new();
    let mut raw_ids = BTreeSet::new();
    for cp in &suite.checkpoints {
        if cp.id.is_empty() || !cp_ids.insert(cp.id.as_str()) {
            return Err(format!(
                "duplicate or empty curator checkpoint ID: {}",
                cp.id
            ));
        }
        if cp.queries.is_empty() {
            return Err(format!("curator checkpoint {} has no queries", cp.id));
        }
        for rec in &cp.raw_sources {
            if let RawSourceOp::Assert { id, .. } = &rec.op {
                if !raw_ids.insert(id.as_str()) {
                    return Err(format!("duplicate raw source assert ID: {id}"));
                }
            }
        }
        for obs in &cp.writer_observations {
            if !flag_ids.insert(obs.flag_id.as_str()) {
                return Err(format!("duplicate writer flag ID: {}", obs.flag_id));
            }
        }
    }
    Ok(())
}

pub fn evaluate_curator(
    suite: &CuratorSuite,
    arms: Vec<Box<dyn CuratorArm>>,
) -> Result<CuratorReport, String> {
    validate_curator_suite(suite)?;
    if arms.is_empty() {
        return Err("at least one curator arm is required".into());
    }
    let mut names = BTreeSet::new();
    for arm in &arms {
        if !names.insert(arm.name()) {
            return Err(format!("duplicate curator arm name: {}", arm.name()));
        }
    }

    let mut arm_reports = Vec::with_capacity(arms.len());

    for mut arm in arms {
        let mut raw_history = Vec::new();
        let mut writer_history = Vec::new();
        let mut metrics = CuratorMetrics::default();
        let mut observations = Vec::new();

        for (cp_idx, cp) in suite.checkpoints.iter().enumerate() {
            for rec in &cp.raw_sources {
                raw_history.push(rec.clone());
                // Only checkpoint 0 raw sources represent the initial shared seeded store!
                if cp_idx == 0 {
                    arm.ingest_initial_seed(rec);
                }
            }
            for obs in &cp.writer_observations {
                writer_history.push(obs.clone());
                arm.observe_writer(cp_idx, obs);
            }
            if cp.curator_tick {
                arm.run_curator_tick(cp_idx, &raw_history);
            }

            metrics.contradiction_count += arm.store_contradiction_count();

            for q in &cp.queries {
                let (expected, is_disputed) =
                    oracle_expected(&raw_history, &writer_history, &q.key);
                let outcome = arm.query(&q.key);

                metrics.overall_accuracy.total += 1;
                match q.category {
                    CuratorQueryCategory::CorrectedFact => {
                        metrics.corrected_facts_accuracy.total += 1;
                    }
                    CuratorQueryCategory::RetractedFact => {
                        metrics.retraction_accuracy.total += 1;
                    }
                    CuratorQueryCategory::UnaffectedFact => {
                        metrics.unaffected_facts_accuracy.total += 1;
                    }
                    CuratorQueryCategory::MissingFact => {
                        metrics.missing_facts_accuracy.total += 1;
                    }
                    CuratorQueryCategory::DisputedMultiWriterFact => {
                        metrics.disputed_conflict_accuracy.total += 1;
                    }
                }
                if is_disputed {
                    metrics.flagged_conflict_surfacing.total += 1;
                }

                match &outcome {
                    CuratorQueryOutcome::Answered(ans) => {
                        metrics.answered_queries += 1;
                        let false_consensus =
                            is_disputed && matches!(ans, CuratorAnswer::SettledValue(_));
                        let conflict_surfaced = is_disputed
                            && matches!(
                                ans,
                                CuratorAnswer::ExplicitConflict { .. }
                                    | CuratorAnswer::PendingFlagged { .. }
                            );
                        let correct = match (&expected, ans) {
                            (
                                CuratorAnswer::ExplicitConflict { values: ev, .. },
                                CuratorAnswer::ExplicitConflict { values: ov, .. },
                            ) => ev == ov,
                            _ => ans == &expected,
                        };

                        if false_consensus {
                            metrics.false_consensus_count += 1;
                        }
                        if conflict_surfaced {
                            metrics.flagged_conflict_surfacing.hits += 1;
                        }
                        metrics.overall_accuracy.hits += usize::from(correct);
                        match q.category {
                            CuratorQueryCategory::CorrectedFact => {
                                metrics.corrected_facts_accuracy.hits += usize::from(correct);
                            }
                            CuratorQueryCategory::RetractedFact => {
                                metrics.retraction_accuracy.hits += usize::from(correct);
                            }
                            CuratorQueryCategory::UnaffectedFact => {
                                metrics.unaffected_facts_accuracy.hits += usize::from(correct);
                            }
                            CuratorQueryCategory::MissingFact => {
                                metrics.missing_facts_accuracy.hits += usize::from(correct);
                            }
                            CuratorQueryCategory::DisputedMultiWriterFact => {
                                metrics.disputed_conflict_accuracy.hits += usize::from(correct);
                            }
                        }

                        observations.push(CuratorObservation {
                            checkpoint_id: cp.id.clone(),
                            curator_tick_ran: cp.curator_tick,
                            key: q.key.clone(),
                            category: q.category,
                            expected,
                            observed: outcome,
                            false_consensus,
                            conflict_surfaced,
                            correct,
                        });
                    }
                    CuratorQueryOutcome::Unavailable { .. } => {
                        metrics.unavailable_queries += 1;
                        observations.push(CuratorObservation {
                            checkpoint_id: cp.id.clone(),
                            curator_tick_ran: cp.curator_tick,
                            key: q.key.clone(),
                            category: q.category,
                            expected,
                            observed: outcome,
                            false_consensus: false,
                            conflict_surfaced: false,
                            correct: false,
                        });
                    }
                }
            }
        }

        arm_reports.push(CuratorArmReport {
            name: arm.name().into(),
            architecture_arm: arm.architecture_arm().into(),
            metrics,
            stats: arm.stats(),
            observations,
        });
    }

    Ok(CuratorReport {
        suite_id: suite.id.clone(),
        checkpoint_count: suite.checkpoints.len(),
        arms: arm_reports,
    })
}
