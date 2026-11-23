//! Pure deterministic Memorilla learned-memory-token adapter contract and
//! StudyBench-style corpus-preparation cost accounting (#16, #9).
//!
//! Strictly pure functional core: zero filesystem, clock, env, or network I/O.
//! Compares static learned memory tokens vs re-encode-on-change learned tokens
//! alongside explicit-memory controls and an explicitly unavailable live
//! `Memorilla-Qwen3-8B` GPU runtime arm.

use std::collections::{BTreeMap, BTreeSet};

use crate::graphiti_adapter::{CapabilityLevel, ExternalExecutionMode};
use crate::retrieval_reader::EvalFamily;
use crate::sha256::sha256_hex;
use crate::{Answer, Count};

pub const MEMORILLA_SUITE_ID: &str = "memorilla-adapter-comparison-v1";
pub const MEMORILLA_PAPER_REFERENCE: &str = "https://arxiv.org/abs/2610.21375";
pub const MEMORILLA_REPO_REFERENCE: &str = "https://github.com/snap-stanford/memorilla";
pub const MEMORILLA_CHECKPOINT_REFERENCE: &str =
    "https://huggingface.co/memorilla/Memorilla-Qwen3-8B";
pub const MEMORILLA_BOOKMARK_REFERENCE: &str = "https://x.com/techNmak/status/2119053163453981086";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemorillaCapabilityMatrix {
    pub corpus_token_encoding: CapabilityLevel,
    pub fixed_budget_query_read: CapabilityLevel,
    pub incremental_assertion_retraction: CapabilityLevel,
    pub simultaneous_conflict_preservation: CapabilityLevel,
    pub exact_span_provenance_citations: CapabilityLevel,
    pub temporal_bitemporal_query: CapabilityLevel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemorillaConditionDescriptor {
    pub arm_name: String,
    pub execution_mode: ExternalExecutionMode,
    pub upstream_repo: String,
    pub checkpoint_ref: String,
    pub upstream_pin_status: String,
    pub memory_token_slots: usize,
    pub reencode_policy: String,
    pub adapter_revision: String,
    pub capabilities: MemorillaCapabilityMatrix,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemorillaEvent {
    AddDocument {
        doc_id: String,
        assertion_id: String,
        key: String,
        value: String,
        text: String,
        epoch: u64,
    },
    RetractDocument {
        assertion_id: String,
        epoch: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemorillaQueryKind {
    InitialEncodedFact,
    PostEncodingCorrection,
    PostEncodingRetraction,
    DuplicateIndependentSupport,
    SimultaneousConflict,
    UnaffectedFact,
    UnknownFact,
    TemporalHistoryQuery,
}

impl MemorillaQueryKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::InitialEncodedFact => "initial_encoded_fact",
            Self::PostEncodingCorrection => "post_encoding_correction",
            Self::PostEncodingRetraction => "post_encoding_retraction",
            Self::DuplicateIndependentSupport => "duplicate_independent_support",
            Self::SimultaneousConflict => "simultaneous_conflict",
            Self::UnaffectedFact => "unaffected_fact",
            Self::UnknownFact => "unknown_fact",
            Self::TemporalHistoryQuery => "temporal_history_query",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemorillaQuerySpec {
    pub query_id: String,
    pub family: EvalFamily,
    pub kind: MemorillaQueryKind,
    pub key: String,
    pub as_of_epoch: Option<u64>,
    pub context_budget_bytes: usize,
    /// Evaluator-only annotation; NEVER exposed during corpus preparation or querying.
    pub private_expected_note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemorillaCheckpoint {
    pub id: String,
    pub epoch: u64,
    pub events: Vec<MemorillaEvent>,
    pub queries: Vec<MemorillaQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemorillaSuite {
    pub id: String,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
    pub memory_token_slots: usize,
    pub checkpoints: Vec<MemorillaCheckpoint>,
}

/// Strictly question-blind corpus snapshot passed to Phase 1 corpus-only
/// preparation (per #9 StudyBench discipline).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorpusPrepSnapshot {
    pub checkpoint_id: String,
    pub epoch: u64,
    pub active_docs: Vec<(String, String, String, String)>,
}

impl CorpusPrepSnapshot {
    pub fn corpus_prep_digest_sha256(&self) -> String {
        let mut s = String::new();
        s.push_str("memorilla-prep-v1|");
        s.push_str(&self.checkpoint_id);
        s.push('|');
        s.push_str(&self.epoch.to_string());
        for (doc_id, aid, k, v) in &self.active_docs {
            s.push('|');
            s.push_str(doc_id);
            s.push(':');
            s.push_str(aid);
            s.push(':');
            s.push_str(k);
            s.push('=');
            s.push_str(v);
        }
        sha256_hex(s.as_bytes())
    }
}

/// Strictly answer-blind query input passed to Phase 2 inference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemorillaVisibleQuery {
    pub checkpoint_id: String,
    pub current_epoch: u64,
    pub query_id: String,
    pub key: String,
    pub as_of_epoch: Option<u64>,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
}

impl MemorillaVisibleQuery {
    pub fn visible_digest_sha256(&self, observed_event_count: usize) -> String {
        let mut s = String::new();
        s.push_str("memorilla-vis-v1|");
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
pub struct MemorillaStageCosts {
    pub initial_corpus_prep_ops: u64,
    pub reencode_prep_ops: u64,
    pub failed_prep_ops: u64,
    pub reencode_passes: u64,
    pub query_read_ops: u64,
    pub reader_inference_ops: u64,
}

impl MemorillaStageCosts {
    pub fn add_assign(&mut self, other: &Self) {
        self.initial_corpus_prep_ops += other.initial_corpus_prep_ops;
        self.reencode_prep_ops += other.reencode_prep_ops;
        self.failed_prep_ops += other.failed_prep_ops;
        self.reencode_passes += other.reencode_passes;
        self.query_read_ops += other.query_read_ops;
        self.reader_inference_ops += other.reader_inference_ops;
    }

    pub const fn total_prep_ops(&self) -> u64 {
        self.initial_corpus_prep_ops + self.reencode_prep_ops + self.failed_prep_ops
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemorillaOutcome {
    Answered {
        answer: Answer,
        cited_assertion_ids: Vec<String>,
        bank_corpus_digest_sha256: String,
        bank_epoch: u64,
        stage_costs: MemorillaStageCosts,
    },
    Unsupported {
        capability: String,
        detail: String,
        stage_costs: MemorillaStageCosts,
    },
    Unavailable {
        reason: String,
        stage_costs: MemorillaStageCosts,
    },
}

impl MemorillaOutcome {
    pub const fn tag(&self) -> &'static str {
        match self {
            Self::Answered { .. } => "answered",
            Self::Unsupported { .. } => "unsupported",
            Self::Unavailable { .. } => "unavailable",
        }
    }

    pub const fn stage_costs(&self) -> MemorillaStageCosts {
        match self {
            Self::Answered { stage_costs, .. }
            | Self::Unsupported { stage_costs, .. }
            | Self::Unavailable { stage_costs, .. } => *stage_costs,
        }
    }
}

pub trait MemorillaAdapter {
    fn descriptor(&self) -> MemorillaConditionDescriptor;
    /// Phase 1: strictly question-blind corpus preparation from active snapshot.
    fn prepare_corpus(&mut self, snapshot: &CorpusPrepSnapshot) -> MemorillaStageCosts;
    /// Phase 2: answer-blind query against the prepared token bank or store.
    fn query(&mut self, query: &MemorillaVisibleQuery) -> MemorillaOutcome;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemorillaObservation {
    pub checkpoint_id: String,
    pub epoch: u64,
    pub query_id: String,
    pub family: EvalFamily,
    pub kind: MemorillaQueryKind,
    pub corpus_prep_digest_sha256: String,
    pub visible_input_digest_sha256: String,
    pub expected: Answer,
    pub outcome_tag: String,
    pub observed_answer: Option<Answer>,
    pub bank_epoch: Option<u64>,
    pub cited_assertion_ids: Vec<String>,
    pub citations_valid: bool,
    pub reader_correct: bool,
    pub grounded_correct: bool,
    pub stage_costs: MemorillaStageCosts,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemorillaArmMetrics {
    pub reader_accuracy: Count,
    pub grounded_accuracy: Count,
    pub citation_validity: Count,
    pub refresh: Count,
    pub preservation: Count,
    pub stale: Count,
    pub answered_count: usize,
    pub unsupported_count: usize,
    pub unavailable_count: usize,
    pub total_stage_costs: MemorillaStageCosts,
    pub amortized_prep_ops_per_query_x1000: u64,
    pub break_even_queries_vs_explicit_scan: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemorillaArmReport {
    pub descriptor: MemorillaConditionDescriptor,
    pub metrics: MemorillaArmMetrics,
    pub observations: Vec<MemorillaObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemorillaReport {
    pub suite_id: String,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
    pub memory_token_slots: usize,
    pub checkpoint_count: usize,
    pub query_count: usize,
    pub corpus_prep_saw_downstream_questions: bool,
    pub live_runtime_executed: bool,
    pub physical_telemetry_status: String,
    pub upstream_claim_disclosure: String,
    pub arms: Vec<MemorillaArmReport>,
}

fn active_snapshot(
    checkpoint_id: &str,
    epoch: u64,
    history: &[(u64, MemorillaEvent)],
) -> CorpusPrepSnapshot {
    let mut active: BTreeMap<String, (String, String, String)> = BTreeMap::new();
    for (_, ev) in history {
        match ev {
            MemorillaEvent::AddDocument {
                doc_id,
                assertion_id,
                key,
                value,
                ..
            } => {
                active.insert(
                    assertion_id.clone(),
                    (doc_id.clone(), key.clone(), value.clone()),
                );
            }
            MemorillaEvent::RetractDocument { assertion_id, .. } => {
                active.remove(assertion_id);
            }
        }
    }
    let active_docs = active
        .into_iter()
        .map(|(aid, (doc_id, key, value))| (doc_id, aid, key, value))
        .collect();
    CorpusPrepSnapshot {
        checkpoint_id: checkpoint_id.into(),
        epoch,
        active_docs,
    }
}

fn oracle_evaluate(
    history: &[(u64, MemorillaEvent)],
    key: &str,
    as_of_epoch: Option<u64>,
) -> (Answer, BTreeSet<String>) {
    let mut active: BTreeMap<String, (String, String)> = BTreeMap::new();
    for (ep, ev) in history {
        if let Some(limit) = as_of_epoch {
            if *ep > limit {
                continue;
            }
        }
        match ev {
            MemorillaEvent::AddDocument {
                assertion_id,
                key: ev_key,
                value,
                ..
            } => {
                active.insert(assertion_id.clone(), (ev_key.clone(), value.clone()));
            }
            MemorillaEvent::RetractDocument { assertion_id, .. } => {
                active.remove(assertion_id);
            }
        }
    }
    let mut ids = BTreeSet::new();
    let mut vals = BTreeSet::new();
    for (aid, (k, v)) in active {
        if k == key {
            ids.insert(aid);
            vals.insert(v);
        }
    }
    let list: Vec<String> = vals.into_iter().collect();
    let ans = match list.len() {
        0 => Answer::Unknown,
        1 => Answer::Value(list[0].clone()),
        _ => Answer::Conflict(list),
    };
    (ans, ids)
}

pub fn validate_memorilla_suite(suite: &MemorillaSuite) -> Result<(), String> {
    if suite.id.is_empty() || suite.checkpoints.is_empty() || suite.checkpoints.len() > 64 {
        return Err("memorilla suite requires an id and 1..=64 checkpoints".into());
    }
    if suite.memory_token_slots == 0 {
        return Err("memory_token_slots must be > 0".into());
    }
    let mut seen_cp = BTreeSet::new();
    let mut seen_aids = BTreeSet::new();
    let mut active = BTreeSet::new();
    let mut last_epoch = 0u64;
    for cp in &suite.checkpoints {
        if cp.id.is_empty() || !seen_cp.insert(&cp.id) {
            return Err("checkpoint ids must be non-empty and unique".into());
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
                MemorillaEvent::AddDocument {
                    doc_id,
                    assertion_id,
                    key,
                    value,
                    ..
                } => {
                    if doc_id.is_empty()
                        || assertion_id.is_empty()
                        || key.is_empty()
                        || value.is_empty()
                        || !seen_aids.insert(assertion_id.clone())
                    {
                        return Err("documents require unique non-empty fields".into());
                    }
                    active.insert(assertion_id.clone());
                }
                MemorillaEvent::RetractDocument { assertion_id, .. } => {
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

pub fn evaluate_memorilla(
    suite: &MemorillaSuite,
    adapters: Vec<Box<dyn MemorillaAdapter>>,
) -> Result<MemorillaReport, String> {
    validate_memorilla_suite(suite)?;
    if adapters.is_empty() {
        return Err("at least one Memorilla arm is required".into());
    }
    let mut seen_names = BTreeSet::new();
    for a in &adapters {
        let d = a.descriptor();
        if !seen_names.insert(d.arm_name.clone()) {
            return Err(format!("duplicate arm name: {}", d.arm_name));
        }
    }

    let total_queries: usize = suite.checkpoints.iter().map(|c| c.queries.len()).sum();
    let mut arm_reports = Vec::with_capacity(adapters.len());

    for mut adapter in adapters {
        let desc = adapter.descriptor();
        let mut history: Vec<(u64, MemorillaEvent)> = Vec::new();
        let mut metrics = MemorillaArmMetrics::default();
        let mut observations = Vec::with_capacity(total_queries);
        let mut prev_by_key: BTreeMap<String, (Answer, bool)> = BTreeMap::new();

        for cp in &suite.checkpoints {
            for ev in &cp.events {
                history.push((cp.epoch, ev.clone()));
            }
            // Phase 1: strictly question-blind corpus preparation snapshot!
            let snapshot = active_snapshot(&cp.id, cp.epoch, &history);
            let prep_digest = snapshot.corpus_prep_digest_sha256();
            let prep_cost = adapter.prepare_corpus(&snapshot);
            metrics.total_stage_costs.add_assign(&prep_cost);

            // Phase 2: answer-blind querying.
            for q in &cp.queries {
                let (expected, expected_ids) = oracle_evaluate(&history, &q.key, q.as_of_epoch);
                let visible = MemorillaVisibleQuery {
                    checkpoint_id: cp.id.clone(),
                    current_epoch: cp.epoch,
                    query_id: q.query_id.clone(),
                    key: q.key.clone(),
                    as_of_epoch: q.as_of_epoch,
                    reader_policy_id: suite.reader_policy_id.clone(),
                    context_budget_bytes: q.context_budget_bytes.min(suite.context_budget_bytes),
                };
                let vis_digest = visible.visible_digest_sha256(history.len());
                let outcome = adapter.query(&visible);
                let q_cost = outcome.stage_costs();
                metrics.total_stage_costs.add_assign(&q_cost);

                let outcome_tag = outcome.tag().to_string();
                let (observed_answer, cited_ids, bank_epoch) = match outcome {
                    MemorillaOutcome::Answered {
                        answer,
                        cited_assertion_ids,
                        bank_epoch,
                        ..
                    } => {
                        metrics.answered_count += 1;
                        (Some(answer), cited_assertion_ids, Some(bank_epoch))
                    }
                    MemorillaOutcome::Unsupported { .. } => {
                        metrics.unsupported_count += 1;
                        (None, Vec::new(), None)
                    }
                    MemorillaOutcome::Unavailable { .. } => {
                        metrics.unavailable_count += 1;
                        (None, Vec::new(), None)
                    }
                };

                let cited_set: BTreeSet<&str> = cited_ids.iter().map(String::as_str).collect();
                let expected_set: BTreeSet<&str> =
                    expected_ids.iter().map(String::as_str).collect();
                let citations_valid = observed_answer.is_some() && cited_set == expected_set;
                let reader_correct = observed_answer.as_ref() == Some(&expected);
                let grounded_correct = reader_correct && citations_valid;

                metrics.reader_accuracy.total += 1;
                metrics.reader_accuracy.hits += usize::from(reader_correct);
                metrics.citation_validity.total += 1;
                metrics.citation_validity.hits += usize::from(citations_valid);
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

                observations.push(MemorillaObservation {
                    checkpoint_id: cp.id.clone(),
                    epoch: cp.epoch,
                    query_id: q.query_id.clone(),
                    family: q.family,
                    kind: q.kind,
                    corpus_prep_digest_sha256: prep_digest.clone(),
                    visible_input_digest_sha256: vis_digest,
                    expected,
                    outcome_tag,
                    observed_answer,
                    bank_epoch,
                    cited_assertion_ids: cited_ids,
                    citations_valid,
                    reader_correct,
                    grounded_correct,
                    stage_costs: q_cost,
                });
            }
        }

        const EXPLICIT_SCAN_READ_OPS_PER_QUERY: u64 = 6;
        let total_prep = metrics.total_stage_costs.total_prep_ops();
        metrics.amortized_prep_ops_per_query_x1000 = if total_queries == 0 {
            0
        } else {
            (total_prep * 1000) / total_queries as u64
        };
        // Compute break-even query horizon from actual answered-query read savings vs
        // explicit scan (6 read ops/query); return None if no queries answered or no savings.
        let answered_read_ops: u64 = observations
            .iter()
            .filter(|o| o.outcome_tag == "answered")
            .map(|o| o.stage_costs.query_read_ops)
            .sum();
        let explicit_total_read_ops =
            (metrics.answered_count as u64) * EXPLICIT_SCAN_READ_OPS_PER_QUERY;
        metrics.break_even_queries_vs_explicit_scan = if total_prep > 0
            && metrics.answered_count > 0
            && answered_read_ops < explicit_total_read_ops
        {
            let total_saved_ops = explicit_total_read_ops - answered_read_ops;
            Some((total_prep * metrics.answered_count as u64).div_ceil(total_saved_ops))
        } else {
            None
        };

        arm_reports.push(MemorillaArmReport {
            descriptor: desc,
            metrics,
            observations,
        });
    }

    Ok(MemorillaReport {
        suite_id: suite.id.clone(),
        reader_policy_id: suite.reader_policy_id.clone(),
        context_budget_bytes: suite.context_budget_bytes,
        memory_token_slots: suite.memory_token_slots,
        checkpoint_count: suite.checkpoints.len(),
        query_count: total_queries,
        corpus_prep_saw_downstream_questions: false,
        live_runtime_executed: false,
        physical_telemetry_status: "unavailable".into(),
        upstream_claim_disclosure: format!(
            "Grounded in Memorilla ({MEMORILLA_PAPER_REFERENCE}; {MEMORILLA_REPO_REFERENCE}; {MEMORILLA_CHECKPOINT_REFERENCE}; {MEMORILLA_BOOKMARK_REFERENCE}). Author claims are unverified; live Memorilla-Qwen3-8B GPU inference is unavailable offline."
        ),
        arms: arm_reports,
    })
}
