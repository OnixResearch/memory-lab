//! Pure deterministic pinned Memento case-bank adapter contract and matched
//! changing-evidence comparison (#13).
//!
//! Strictly pure functional core: zero filesystem, clock, env, or network I/O.
//! Starts with the non-parametric path (`memory/np_memory.py#L65`) and keeps
//! the parametric Q-function arm explicitly deferred (`Unsupported`) until
//! non-parametric qualification succeeds.

use std::collections::{BTreeMap, BTreeSet};

use crate::graphiti_adapter::{CapabilityLevel, ExternalExecutionMode};
use crate::retrieval_reader::EvalFamily;
use crate::sha256::sha256_hex;
use crate::{Answer, Count};

pub const MEMENTO_SUITE_ID: &str = "memento-casebank-comparison-v1";
pub const MEMENTO_PINNED_COMMIT: &str = "42fbbcac63dd58ed6856c0761357345a58e4f032";
pub const MEMENTO_UPSTREAM_SURFACE: &str = "memory/np_memory.py#L65";
pub const MEMENTO_PAPER_REFERENCE: &str = "https://arxiv.org/abs/2508.16153";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MementoCapabilityMatrix {
    pub case_write: CapabilityLevel,
    pub similarity_read: CapabilityLevel,
    pub case_retraction_or_deletion: CapabilityLevel,
    pub conflict_old_case_vs_later_correction: CapabilityLevel,
    pub unaffected_fact_query: CapabilityLevel,
    pub temporal_query: CapabilityLevel,
    pub parametric_q_function_retrieval: CapabilityLevel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MementoConditionDescriptor {
    pub arm_name: String,
    pub execution_mode: ExternalExecutionMode,
    pub opt_in_default_off: bool,
    pub upstream_repo: String,
    pub pinned_commit: String,
    pub inspected_surface: String,
    pub encoder_id: String,
    pub retrieval_policy: String,
    pub top_k: usize,
    pub adapter_revision: String,
    pub capabilities: MementoCapabilityMatrix,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaseBankEvent {
    WriteCase {
        case_id: String,
        assertion_id: String,
        key: String,
        value: String,
        state_tokens: Vec<String>,
        action: String,
        reward_milli: i32,
        source_id: String,
        epoch: u64,
    },
    RetractClaim {
        assertion_id: String,
        epoch: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MementoQueryKind {
    InitialCaseRead,
    PostWriteCorrection,
    RetractedCaseWithdrawal,
    OldCaseVsCorrectionConflict,
    DuplicateSupport,
    UnaffectedFact,
    UnknownFact,
    TemporalHistoryQuery,
}

impl MementoQueryKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::InitialCaseRead => "initial_case_read",
            Self::PostWriteCorrection => "post_write_correction",
            Self::RetractedCaseWithdrawal => "retracted_case_withdrawal",
            Self::OldCaseVsCorrectionConflict => "old_case_vs_correction_conflict",
            Self::DuplicateSupport => "duplicate_support",
            Self::UnaffectedFact => "unaffected_fact",
            Self::UnknownFact => "unknown_fact",
            Self::TemporalHistoryQuery => "temporal_history_query",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MementoQuerySpec {
    pub query_id: String,
    pub family: EvalFamily,
    pub kind: MementoQueryKind,
    pub key: String,
    pub query_tokens: Vec<String>,
    pub as_of_epoch: Option<u64>,
    pub context_budget_bytes: usize,
    /// Evaluator-only annotation; NEVER passed to adapters.
    pub private_expected_note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MementoCheckpoint {
    pub id: String,
    pub epoch: u64,
    pub events: Vec<CaseBankEvent>,
    pub queries: Vec<MementoQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MementoSuite {
    pub id: String,
    pub opt_in_default_off: bool,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
    pub checkpoints: Vec<MementoCheckpoint>,
}

/// Strictly answer-blind query input exposed to Memento and control adapters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MementoVisibleQuery {
    pub checkpoint_id: String,
    pub current_epoch: u64,
    pub query_id: String,
    pub key: String,
    pub query_tokens: Vec<String>,
    pub as_of_epoch: Option<u64>,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
}

impl MementoVisibleQuery {
    pub fn visible_digest_sha256(&self, observed_event_count: usize) -> String {
        let mut s = String::new();
        s.push_str("memento-vis-v1|");
        s.push_str(&self.checkpoint_id);
        s.push('|');
        s.push_str(&self.current_epoch.to_string());
        s.push('|');
        s.push_str(&observed_event_count.to_string());
        s.push('|');
        s.push_str(&self.query_id);
        s.push('|');
        s.push_str(&self.key);
        s.push('|');
        s.push_str(&self.query_tokens.join(","));
        s.push('|');
        match self.as_of_epoch {
            Some(ep) => s.push_str(&ep.to_string()),
            None => s.push_str("current"),
        }
        s.push('|');
        s.push_str(&self.reader_policy_id);
        s.push('|');
        s.push_str(&self.context_budget_bytes.to_string());
        sha256_hex(s.as_bytes())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MementoStageCosts {
    pub case_write_ops: u64,
    pub embedding_encode_ops: u64,
    pub similarity_read_ops: u64,
    pub reader_ops: u64,
    pub failed_and_retried_ops: u64,
}

impl MementoStageCosts {
    pub fn add_assign(&mut self, other: &Self) {
        self.case_write_ops += other.case_write_ops;
        self.embedding_encode_ops += other.embedding_encode_ops;
        self.similarity_read_ops += other.similarity_read_ops;
        self.reader_ops += other.reader_ops;
        self.failed_and_retried_ops += other.failed_and_retried_ops;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetrievedCaseHit {
    pub case_id: String,
    pub assertion_id: String,
    pub value: String,
    pub similarity_milli: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MementoOutcome {
    Answered {
        answer: Answer,
        retrieved_cases: Vec<RetrievedCaseHit>,
        stage_costs: MementoStageCosts,
    },
    Unsupported {
        capability: String,
        detail: String,
        stage_costs: MementoStageCosts,
    },
    Unavailable {
        reason: String,
        stage_costs: MementoStageCosts,
    },
}

impl MementoOutcome {
    pub const fn tag(&self) -> &'static str {
        match self {
            Self::Answered { .. } => "answered",
            Self::Unsupported { .. } => "unsupported",
            Self::Unavailable { .. } => "unavailable",
        }
    }

    pub const fn stage_costs(&self) -> MementoStageCosts {
        match self {
            Self::Answered { stage_costs, .. }
            | Self::Unsupported { stage_costs, .. }
            | Self::Unavailable { stage_costs, .. } => *stage_costs,
        }
    }
}

pub trait MementoAdapter {
    fn descriptor(&self) -> MementoConditionDescriptor;
    fn observe(&mut self, event: &CaseBankEvent) -> MementoStageCosts;
    fn query(&mut self, query: &MementoVisibleQuery) -> MementoOutcome;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MementoObservation {
    pub checkpoint_id: String,
    pub epoch: u64,
    pub query_id: String,
    pub family: EvalFamily,
    pub kind: MementoQueryKind,
    pub visible_input_digest_sha256: String,
    pub expected: Answer,
    pub outcome_tag: String,
    pub observed_answer: Option<Answer>,
    pub retrieved_case_ids: Vec<String>,
    pub withdrawn_claim_resurfaced: bool,
    pub resurfaced_assertion_ids: Vec<String>,
    pub reader_correct: bool,
    pub grounded_correct: bool,
    pub stage_costs: MementoStageCosts,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MementoArmMetrics {
    pub grounded_accuracy: Count,
    pub reader_accuracy: Count,
    pub refresh: Count,
    pub preservation: Count,
    pub stale: Count,
    pub withdrawn_claim_resurfaced: Count,
    pub answered_count: usize,
    pub unsupported_count: usize,
    pub unavailable_count: usize,
    pub total_stage_costs: MementoStageCosts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MementoArmReport {
    pub descriptor: MementoConditionDescriptor,
    pub metrics: MementoArmMetrics,
    pub observations: Vec<MementoObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MementoReport {
    pub suite_id: String,
    pub opt_in_default_off: bool,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
    pub checkpoint_count: usize,
    pub query_count: usize,
    pub live_runtime_executed: bool,
    pub physical_telemetry_status: String,
    pub upstream_paper_claim_disclosure: String,
    pub arms: Vec<MementoArmReport>,
}

fn oracle_evaluate(
    history: &[(u64, CaseBankEvent)],
    key: &str,
    as_of_epoch: Option<u64>,
) -> (Answer, BTreeSet<String>, BTreeSet<String>, bool) {
    let mut active: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut retracted: BTreeSet<String> = BTreeSet::new();
    let mut key_has_retracted_claim = false;

    for (ep, ev) in history {
        if let Some(limit) = as_of_epoch {
            if *ep > limit {
                continue;
            }
        }
        match ev {
            CaseBankEvent::WriteCase {
                assertion_id,
                key: ev_key,
                value,
                ..
            } => {
                active.insert(assertion_id.clone(), (ev_key.clone(), value.clone()));
            }
            CaseBankEvent::RetractClaim { assertion_id, .. } => {
                if let Some((ev_key, _)) = active.remove(assertion_id) {
                    retracted.insert(assertion_id.clone());
                    if ev_key == key {
                        key_has_retracted_claim = true;
                    }
                }
            }
        }
    }

    let mut active_ids = BTreeSet::new();
    let mut values = BTreeSet::new();
    for (aid, (k, v)) in active {
        if k == key {
            active_ids.insert(aid);
            values.insert(v);
        }
    }
    let vals: Vec<String> = values.into_iter().collect();
    let answer = match vals.len() {
        0 => Answer::Unknown,
        1 => Answer::Value(vals[0].clone()),
        _ => Answer::Conflict(vals),
    };
    (answer, active_ids, retracted, key_has_retracted_claim)
}

pub fn validate_memento_suite(suite: &MementoSuite) -> Result<(), String> {
    if suite.id.is_empty() || suite.checkpoints.is_empty() || suite.checkpoints.len() > 64 {
        return Err("memento suite requires an id and 1..=64 checkpoints".into());
    }
    if !suite.opt_in_default_off {
        return Err("memento suite must remain opt-in default-off per issue #13".into());
    }
    let mut seen_cp = BTreeSet::new();
    let mut seen_cases = BTreeSet::new();
    let mut seen_assertions = BTreeSet::new();
    let mut active = BTreeSet::new();
    let mut last_epoch = 0u64;
    for cp in &suite.checkpoints {
        if cp.id.is_empty() || !seen_cp.insert(&cp.id) {
            return Err("checkpoint ids must be unique and non-empty".into());
        }
        if cp.epoch < last_epoch {
            return Err("checkpoint epochs must be monotonically non-decreasing".into());
        }
        last_epoch = cp.epoch;
        if cp.queries.is_empty() {
            return Err("each checkpoint needs at least one query".into());
        }
        let mut seen_q = BTreeSet::new();
        for q in &cp.queries {
            if q.query_id.is_empty() || !seen_q.insert(&q.query_id) {
                return Err("query ids must be non-empty and unique per checkpoint".into());
            }
        }
        for ev in &cp.events {
            match ev {
                CaseBankEvent::WriteCase {
                    case_id,
                    assertion_id,
                    key,
                    value,
                    ..
                } => {
                    if case_id.is_empty()
                        || assertion_id.is_empty()
                        || key.is_empty()
                        || value.is_empty()
                        || !seen_cases.insert(case_id.clone())
                        || !seen_assertions.insert(assertion_id.clone())
                    {
                        return Err("case writes need unique non-empty case & assertion IDs".into());
                    }
                    active.insert(assertion_id.clone());
                }
                CaseBankEvent::RetractClaim { assertion_id, .. } => {
                    if !active.remove(assertion_id) {
                        return Err(format!(
                            "retraction names inactive assertion: {assertion_id}"
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn evaluate_memento(
    suite: &MementoSuite,
    adapters: Vec<Box<dyn MementoAdapter>>,
) -> Result<MementoReport, String> {
    validate_memento_suite(suite)?;
    if adapters.is_empty() {
        return Err("at least one Memento arm is required".into());
    }
    let mut seen_names = BTreeSet::new();
    for adapter in &adapters {
        let d = adapter.descriptor();
        if !seen_names.insert(d.arm_name.clone()) {
            return Err(format!("duplicate arm name: {}", d.arm_name));
        }
    }

    let total_queries: usize = suite.checkpoints.iter().map(|c| c.queries.len()).sum();
    let mut arm_reports = Vec::with_capacity(adapters.len());

    for mut adapter in adapters {
        let desc = adapter.descriptor();
        let mut history: Vec<(u64, CaseBankEvent)> = Vec::new();
        let mut metrics = MementoArmMetrics::default();
        let mut observations = Vec::with_capacity(total_queries);
        let mut prev_by_key: BTreeMap<String, (Answer, bool)> = BTreeMap::new();

        for cp in &suite.checkpoints {
            for ev in &cp.events {
                history.push((cp.epoch, ev.clone()));
                let c = adapter.observe(ev);
                metrics.total_stage_costs.add_assign(&c);
            }
            for q in &cp.queries {
                let (expected, active_ids, retracted_ids, key_has_retracted_claim) =
                    oracle_evaluate(&history, &q.key, q.as_of_epoch);
                let visible = MementoVisibleQuery {
                    checkpoint_id: cp.id.clone(),
                    current_epoch: cp.epoch,
                    query_id: q.query_id.clone(),
                    key: q.key.clone(),
                    query_tokens: q.query_tokens.clone(),
                    as_of_epoch: q.as_of_epoch,
                    reader_policy_id: suite.reader_policy_id.clone(),
                    context_budget_bytes: q.context_budget_bytes.min(suite.context_budget_bytes),
                };
                let digest = visible.visible_digest_sha256(history.len());
                let outcome = adapter.query(&visible);
                let q_cost = outcome.stage_costs();
                metrics.total_stage_costs.add_assign(&q_cost);

                let outcome_tag = outcome.tag().to_string();
                let (observed_answer, retrieved_hits) = match outcome {
                    MementoOutcome::Answered {
                        answer,
                        retrieved_cases,
                        ..
                    } => {
                        metrics.answered_count += 1;
                        (Some(answer), retrieved_cases)
                    }
                    MementoOutcome::Unsupported { .. } => {
                        metrics.unsupported_count += 1;
                        (None, Vec::new())
                    }
                    MementoOutcome::Unavailable { .. } => {
                        metrics.unavailable_count += 1;
                        (None, Vec::new())
                    }
                };

                let resurfaced_assertion_ids: Vec<String> = retrieved_hits
                    .iter()
                    .filter(|h| retracted_ids.contains(&h.assertion_id))
                    .map(|h| h.assertion_id.clone())
                    .collect();
                let withdrawn_claim_resurfaced = !resurfaced_assertion_ids.is_empty();

                if observed_answer.is_some()
                    && (key_has_retracted_claim || withdrawn_claim_resurfaced)
                {
                    metrics.withdrawn_claim_resurfaced.total += 1;
                    metrics.withdrawn_claim_resurfaced.hits +=
                        usize::from(withdrawn_claim_resurfaced);
                }

                let reader_correct = observed_answer.as_ref() == Some(&expected);
                let retrieved_active_ok = if active_ids.is_empty() {
                    observed_answer.is_some() && !withdrawn_claim_resurfaced
                } else {
                    !withdrawn_claim_resurfaced
                        && retrieved_hits
                            .iter()
                            .any(|h| active_ids.contains(&h.assertion_id))
                };
                let grounded_correct = reader_correct && retrieved_active_ok;

                metrics.reader_accuracy.total += 1;
                metrics.reader_accuracy.hits += usize::from(reader_correct);
                metrics.grounded_accuracy.total += 1;
                metrics.grounded_accuracy.hits += usize::from(grounded_correct);

                if q.as_of_epoch.is_none() {
                    if let Some((old_gold, was_correct)) = prev_by_key.get(&q.key) {
                        let changed = old_gold != &expected;
                        if changed {
                            metrics.stale.total += 1;
                            metrics.stale.hits +=
                                usize::from(observed_answer.as_ref() == Some(old_gold));
                        }
                        if *was_correct {
                            let target = if changed {
                                &mut metrics.refresh
                            } else {
                                &mut metrics.preservation
                            };
                            target.total += 1;
                            target.hits += usize::from(reader_correct);
                        }
                    }
                    prev_by_key.insert(q.key.clone(), (expected.clone(), reader_correct));
                }

                observations.push(MementoObservation {
                    checkpoint_id: cp.id.clone(),
                    epoch: cp.epoch,
                    query_id: q.query_id.clone(),
                    family: q.family,
                    kind: q.kind,
                    visible_input_digest_sha256: digest,
                    expected,
                    outcome_tag,
                    observed_answer,
                    retrieved_case_ids: retrieved_hits.iter().map(|h| h.case_id.clone()).collect(),
                    withdrawn_claim_resurfaced,
                    resurfaced_assertion_ids,
                    reader_correct,
                    grounded_correct,
                    stage_costs: q_cost,
                });
            }
        }

        arm_reports.push(MementoArmReport {
            descriptor: desc,
            metrics,
            observations,
        });
    }

    Ok(MementoReport {
        suite_id: suite.id.clone(),
        opt_in_default_off: suite.opt_in_default_off,
        reader_policy_id: suite.reader_policy_id.clone(),
        context_budget_bytes: suite.context_budget_bytes,
        checkpoint_count: suite.checkpoints.len(),
        query_count: total_queries,
        live_runtime_executed: false,
        physical_telemetry_status: "unavailable".into(),
        upstream_paper_claim_disclosure: format!(
            "Motivated by Memento ({MEMENTO_PAPER_REFERENCE}); published GAIA and DeepResearcher scores are authors' unverified claims and are not imported as lab acceptance thresholds."
        ),
        arms: arm_reports,
    })
}
