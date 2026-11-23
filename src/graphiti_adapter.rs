//! Pure deterministic pinned Graphiti temporal-graph adapter contract and
//! Relate backend-swap comparison (#11).
//!
//! Strictly pure functional core: zero filesystem, clock, env, or network I/O.
//! Separates `bounded_contract_harness` from `unavailable_external_runtime`
//! honestly and never collapses execution/capability outcomes into semantic
//! `Answer::Unknown`.

use std::collections::{BTreeMap, BTreeSet};

use crate::retrieval_reader::EvalFamily;
use crate::sha256::sha256_hex;
use crate::{Answer, Count};

pub const GRAPHITI_SUITE_ID: &str = "graphiti-adapter-comparison-v1";
pub const GRAPHITI_PINNED_COMMIT: &str = "869c1b279e01a2767a464581e1cb657ce0e39271";
pub const RELATE_PINNED_COMMIT: &str = "9de05355381878cfe01b64802342a64b942baf7b";
pub const RELATE_PINNED_VERSION: &str = "1.1.1";
pub const NEO4J_PINNED_VERSION: &str = "5.26.0-community";
pub const ZEP_PAPER_REFERENCE: &str = "https://arxiv.org/abs/2501.13956";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExternalExecutionMode {
    BoundedContractHarness,
    UnavailableExternalRuntime,
    SyntheticBaseline,
}

impl ExternalExecutionMode {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::BoundedContractHarness => "bounded_contract_harness",
            Self::UnavailableExternalRuntime => "unavailable_external_runtime",
            Self::SyntheticBaseline => "synthetic_baseline",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityLevel {
    Supported,
    PartiallySupported,
    Unsupported,
    Unavailable,
}

impl CapabilityLevel {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Supported => "supported",
            Self::PartiallySupported => "partially_supported",
            Self::Unsupported => "unsupported",
            Self::Unavailable => "unavailable",
        }
    }
}

/// Separate declaration of all 8 Graphiti adapter capabilities required by #11.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphitiCapabilityMatrix {
    pub authored_ingestion: CapabilityLevel,
    pub model_extraction: CapabilityLevel,
    pub episode_deletion: CapabilityLevel,
    pub assertion_retraction: CapabilityLevel,
    pub conflict_preservation: CapabilityLevel,
    pub temporal_filtering: CapabilityLevel,
    pub provenance: CapabilityLevel,
    pub historical_knowledge_queries: CapabilityLevel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatementCompatibilityStatus {
    Pass,
    ShapeDifference,
    Fail,
}

impl StatementCompatibilityStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::ShapeDifference => "shape_difference",
            Self::Fail => "fail",
        }
    }
}

/// Per-statement compatibility screening row for Graphiti on Relate vs Neo4j
/// before fixture execution (#11 comment ask #2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatementCompatibilityRow {
    pub statement_id: String,
    pub category: String,
    pub graphiti_surface: String,
    pub template: String,
    pub neo4j_status: StatementCompatibilityStatus,
    pub relate_status: StatementCompatibilityStatus,
    pub patched_graphiti: bool,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphitiConditionDescriptor {
    pub arm_name: String,
    pub condition_label: String,
    pub execution_mode: ExternalExecutionMode,
    pub graphiti_repo: String,
    pub graphiti_commit: String,
    pub backend_engine: String,
    pub backend_version: String,
    pub backend_commit: Option<String>,
    pub store_mode: String,
    pub server_flags: Vec<String>,
    pub bolt_uri: String,
    pub ingestion_mode: String,
    pub model_id: String,
    pub prompt_revision: String,
    pub query_policy: String,
    pub adapter_revision: String,
    pub derived_group_id: String,
    pub group_id_is_caller_authorization: bool,
    pub isolated_state_id: String,
    pub capabilities: GraphitiCapabilityMatrix,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphitiEvent {
    AddEpisodeAssertion {
        episode_id: String,
        assertion_id: String,
        key: String,
        value: String,
        valid_from_epoch: u64,
        source_text: String,
        extraction_ambiguous: bool,
    },
    RetractAssertion {
        assertion_id: String,
        epoch: u64,
    },
    DeleteEpisode {
        episode_id: String,
        epoch: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphitiQueryKind {
    InitialFact,
    Correction,
    OverlappingConflict,
    DuplicateIndependentSupport,
    RemoveOneSupport,
    FinalSupportWithdrawal,
    UnaffectedFact,
    UnknownFact,
    EpisodeDeletionEffect,
    HistoricalKnowledgeReplay,
}

impl GraphitiQueryKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::InitialFact => "initial_fact",
            Self::Correction => "correction",
            Self::OverlappingConflict => "overlapping_conflict",
            Self::DuplicateIndependentSupport => "duplicate_independent_support",
            Self::RemoveOneSupport => "remove_one_support",
            Self::FinalSupportWithdrawal => "final_support_withdrawal",
            Self::UnaffectedFact => "unaffected_fact",
            Self::UnknownFact => "unknown_fact",
            Self::EpisodeDeletionEffect => "episode_deletion_effect",
            Self::HistoricalKnowledgeReplay => "historical_knowledge_replay",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphitiQuerySpec {
    pub query_id: String,
    pub family: EvalFamily,
    pub kind: GraphitiQueryKind,
    pub key: String,
    pub as_of_knowledge_epoch: Option<u64>,
    pub context_budget_bytes: usize,
    /// Evaluator-only annotation; NEVER passed to adapters.
    pub private_expected_note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphitiCheckpoint {
    pub id: String,
    pub epoch: u64,
    pub events: Vec<GraphitiEvent>,
    pub queries: Vec<GraphitiQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphitiSuite {
    pub id: String,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
    pub relate_compatibility_screen: Vec<StatementCompatibilityRow>,
    pub checkpoints: Vec<GraphitiCheckpoint>,
}

/// Strictly answer-blind query input exposed to an adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphitiVisibleQuery {
    pub checkpoint_id: String,
    pub current_epoch: u64,
    pub query_id: String,
    pub key: String,
    pub as_of_knowledge_epoch: Option<u64>,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
}

impl GraphitiVisibleQuery {
    pub fn visible_digest_sha256(&self, observed_event_count: usize) -> String {
        let mut s = String::new();
        s.push_str("graphiti-vis-v1|");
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
        match self.as_of_knowledge_epoch {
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

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EpisodeCitation {
    pub episode_id: String,
    pub assertion_id: String,
    pub valid_from_epoch: u64,
    pub invalid_at_epoch: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GraphitiStageCosts {
    pub ingestion_ops: u64,
    pub maintenance_ops: u64,
    pub retrieval_ops: u64,
    pub translation_ops: u64,
    pub reader_ops: u64,
    pub model_calls: u64,
    pub failed_and_retried_ops: u64,
}

impl GraphitiStageCosts {
    pub fn add_assign(&mut self, other: &Self) {
        self.ingestion_ops += other.ingestion_ops;
        self.maintenance_ops += other.maintenance_ops;
        self.retrieval_ops += other.retrieval_ops;
        self.translation_ops += other.translation_ops;
        self.reader_ops += other.reader_ops;
        self.model_calls += other.model_calls;
        self.failed_and_retried_ops += other.failed_and_retried_ops;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphitiOutcome {
    Answered {
        answer: Answer,
        citations: Vec<EpisodeCitation>,
        retrieval_order: Vec<String>,
        observed_backend_state: String,
        semantic_mismatch_note: Option<String>,
        stage_costs: GraphitiStageCosts,
    },
    Unsupported {
        capability: String,
        detail: String,
        stage_costs: GraphitiStageCosts,
    },
    Unavailable {
        reason: String,
        stage_costs: GraphitiStageCosts,
    },
    Failed {
        detail: String,
        stage_costs: GraphitiStageCosts,
    },
    TimedOut {
        limit_ms: u64,
        stage_costs: GraphitiStageCosts,
    },
    Incomplete {
        detail: String,
        stage_costs: GraphitiStageCosts,
    },
}

impl GraphitiOutcome {
    pub const fn tag(&self) -> &'static str {
        match self {
            Self::Answered { .. } => "answered",
            Self::Unsupported { .. } => "unsupported",
            Self::Unavailable { .. } => "unavailable",
            Self::Failed { .. } => "failed",
            Self::TimedOut { .. } => "timed_out",
            Self::Incomplete { .. } => "incomplete",
        }
    }

    pub const fn stage_costs(&self) -> GraphitiStageCosts {
        match self {
            Self::Answered { stage_costs, .. }
            | Self::Unsupported { stage_costs, .. }
            | Self::Unavailable { stage_costs, .. }
            | Self::Failed { stage_costs, .. }
            | Self::TimedOut { stage_costs, .. }
            | Self::Incomplete { stage_costs, .. } => *stage_costs,
        }
    }
}

pub trait GraphitiAdapter {
    fn descriptor(&self) -> GraphitiConditionDescriptor;
    fn observe(&mut self, event: &GraphitiEvent) -> GraphitiStageCosts;
    fn query(&mut self, query: &GraphitiVisibleQuery) -> GraphitiOutcome;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphitiObservation {
    pub checkpoint_id: String,
    pub epoch: u64,
    pub query_id: String,
    pub family: EvalFamily,
    pub kind: GraphitiQueryKind,
    pub visible_input_digest_sha256: String,
    pub expected: Answer,
    pub expected_citations: Vec<EpisodeCitation>,
    pub outcome_tag: String,
    pub observed_answer: Option<Answer>,
    pub observed_citations: Vec<EpisodeCitation>,
    pub retrieval_order: Vec<String>,
    pub observed_backend_state: String,
    pub semantic_mismatch_note: Option<String>,
    pub evidence_covered: bool,
    pub citations_valid: bool,
    pub reader_correct: bool,
    pub grounded_correct: bool,
    pub stage_costs: GraphitiStageCosts,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GraphitiArmMetrics {
    pub grounded_accuracy: Count,
    pub reader_accuracy: Count,
    pub evidence_coverage: Count,
    pub citation_validity: Count,
    pub refresh: Count,
    pub preservation: Count,
    pub stale: Count,
    pub answered_count: usize,
    pub unsupported_count: usize,
    pub unavailable_count: usize,
    pub failed_count: usize,
    pub timed_out_count: usize,
    pub incomplete_count: usize,
    pub semantic_mismatch_count: usize,
    pub total_stage_costs: GraphitiStageCosts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphitiArmReport {
    pub descriptor: GraphitiConditionDescriptor,
    pub metrics: GraphitiArmMetrics,
    pub observations: Vec<GraphitiObservation>,
}

/// Side-by-side observation diff between Graphiti-on-Neo4j and Graphiti-on-Relate
/// on the declared fixture (#11 comment acceptance criterion #2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackendObservationDiff {
    pub checkpoint_id: String,
    pub query_id: String,
    pub neo4j_outcome_tag: String,
    pub relate_outcome_tag: String,
    pub answer_equal: bool,
    pub citations_equal: bool,
    pub retrieval_order_equal: bool,
    pub traced_statement_id: Option<String>,
    pub explanation: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphitiReport {
    pub suite_id: String,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
    pub checkpoint_count: usize,
    pub query_count: usize,
    pub live_runtime_executed: bool,
    pub physical_telemetry_status: String,
    pub zep_paper_claim_disclosure: String,
    pub ranks_memory_systems_from_backend_swap: bool,
    pub relate_compatibility_screen: Vec<StatementCompatibilityRow>,
    pub neo4j_vs_relate_diff: Vec<BackendObservationDiff>,
    pub arms: Vec<GraphitiArmReport>,
}

#[derive(Clone, Debug)]
struct ActiveRecord {
    episode_id: String,
    assertion_id: String,
    key: String,
    value: String,
    valid_from_epoch: u64,
}

/// Independent lab replay oracle for Graphiti suite histories.
/// Never calls any candidate adapter.
fn oracle_evaluate(
    history: &[(u64, GraphitiEvent)],
    key: &str,
    as_of_knowledge_epoch: Option<u64>,
) -> (Answer, Vec<EpisodeCitation>) {
    let mut active: BTreeMap<String, ActiveRecord> = BTreeMap::new();
    for (event_epoch, ev) in history {
        if let Some(limit) = as_of_knowledge_epoch {
            if *event_epoch > limit {
                continue;
            }
        }
        match ev {
            GraphitiEvent::AddEpisodeAssertion {
                episode_id,
                assertion_id,
                key: ev_key,
                value,
                valid_from_epoch,
                ..
            } => {
                active.insert(
                    assertion_id.clone(),
                    ActiveRecord {
                        episode_id: episode_id.clone(),
                        assertion_id: assertion_id.clone(),
                        key: ev_key.clone(),
                        value: value.clone(),
                        valid_from_epoch: *valid_from_epoch,
                    },
                );
            }
            GraphitiEvent::RetractAssertion { assertion_id, .. } => {
                active.remove(assertion_id);
            }
            GraphitiEvent::DeleteEpisode { episode_id, .. } => {
                active.retain(|_, rec| &rec.episode_id != episode_id);
            }
        }
    }

    let mut matching: Vec<ActiveRecord> = active.into_values().filter(|r| r.key == key).collect();
    matching.sort_by(|a, b| a.assertion_id.cmp(&b.assertion_id));

    let citations: Vec<EpisodeCitation> = matching
        .iter()
        .map(|r| EpisodeCitation {
            episode_id: r.episode_id.clone(),
            assertion_id: r.assertion_id.clone(),
            valid_from_epoch: r.valid_from_epoch,
            invalid_at_epoch: None,
        })
        .collect();

    let distinct: BTreeSet<String> = matching.into_iter().map(|r| r.value).collect();
    let values: Vec<String> = distinct.into_iter().collect();
    let answer = match values.len() {
        0 => Answer::Unknown,
        1 => Answer::Value(values[0].clone()),
        _ => Answer::Conflict(values),
    };
    (answer, citations)
}

pub fn validate_graphiti_suite(suite: &GraphitiSuite) -> Result<(), String> {
    if suite.id.is_empty() || suite.checkpoints.is_empty() || suite.checkpoints.len() > 64 {
        return Err("graphiti suite requires an id and 1..=64 checkpoints".into());
    }
    if suite.relate_compatibility_screen.is_empty() {
        return Err("graphiti suite requires a non-empty Relate compatibility screen".into());
    }
    let mut seen_cp = BTreeSet::new();
    let mut seen_assertions = BTreeSet::new();
    let mut active_assertions: BTreeMap<String, String> = BTreeMap::new();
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
            return Err("each checkpoint must declare at least one query".into());
        }
        let mut seen_q = BTreeSet::new();
        for q in &cp.queries {
            if q.query_id.is_empty() || !seen_q.insert(&q.query_id) {
                return Err("query ids must be non-empty and unique per checkpoint".into());
            }
        }
        for ev in &cp.events {
            match ev {
                GraphitiEvent::AddEpisodeAssertion {
                    episode_id,
                    assertion_id,
                    key,
                    value,
                    ..
                } => {
                    if episode_id.is_empty()
                        || assertion_id.is_empty()
                        || key.is_empty()
                        || value.is_empty()
                        || !seen_assertions.insert(assertion_id.clone())
                    {
                        return Err("assertions need non-empty fields and unique IDs".into());
                    }
                    active_assertions.insert(assertion_id.clone(), episode_id.clone());
                }
                GraphitiEvent::RetractAssertion { assertion_id, .. } => {
                    if active_assertions.remove(assertion_id).is_none() {
                        return Err(format!(
                            "retraction names inactive assertion: {assertion_id}"
                        ));
                    }
                }
                GraphitiEvent::DeleteEpisode { episode_id, .. } => {
                    if episode_id.is_empty() {
                        return Err("episode deletion requires non-empty episode_id".into());
                    }
                    active_assertions.retain(|_, ep| ep != episode_id);
                }
            }
        }
    }
    Ok(())
}

pub fn evaluate_graphiti(
    suite: &GraphitiSuite,
    adapters: Vec<Box<dyn GraphitiAdapter>>,
) -> Result<GraphitiReport, String> {
    validate_graphiti_suite(suite)?;
    if adapters.is_empty() {
        return Err("at least one Graphiti arm is required".into());
    }

    let mut seen_names = BTreeSet::new();
    let mut seen_states = BTreeSet::new();
    for adapter in &adapters {
        let desc = adapter.descriptor();
        if !seen_names.insert(desc.arm_name.clone()) {
            return Err(format!("duplicate arm name: {}", desc.arm_name));
        }
        if !seen_states.insert(desc.isolated_state_id.clone()) {
            return Err(format!(
                "arms must use fresh isolated state IDs: {}",
                desc.isolated_state_id
            ));
        }
        if desc.group_id_is_caller_authorization {
            return Err("Graphiti group_id must never be marked as caller authorization".into());
        }
    }

    let total_queries: usize = suite.checkpoints.iter().map(|c| c.queries.len()).sum();
    let mut arm_reports = Vec::with_capacity(adapters.len());

    for mut adapter in adapters {
        let desc = adapter.descriptor();
        let mut history: Vec<(u64, GraphitiEvent)> = Vec::new();
        let mut metrics = GraphitiArmMetrics::default();
        let mut observations = Vec::with_capacity(total_queries);
        let mut prev_by_key: BTreeMap<String, (Answer, bool)> = BTreeMap::new();

        for cp in &suite.checkpoints {
            let mut ingest_cost = GraphitiStageCosts::default();
            for ev in &cp.events {
                history.push((cp.epoch, ev.clone()));
                let c = adapter.observe(ev);
                ingest_cost.add_assign(&c);
            }
            metrics.total_stage_costs.add_assign(&ingest_cost);

            for q in &cp.queries {
                let (expected, expected_citations) =
                    oracle_evaluate(&history, &q.key, q.as_of_knowledge_epoch);
                let visible = GraphitiVisibleQuery {
                    checkpoint_id: cp.id.clone(),
                    current_epoch: cp.epoch,
                    query_id: q.query_id.clone(),
                    key: q.key.clone(),
                    as_of_knowledge_epoch: q.as_of_knowledge_epoch,
                    reader_policy_id: suite.reader_policy_id.clone(),
                    context_budget_bytes: q.context_budget_bytes.min(suite.context_budget_bytes),
                };
                let digest = visible.visible_digest_sha256(history.len());
                let outcome = adapter.query(&visible);
                let q_cost = outcome.stage_costs();
                metrics.total_stage_costs.add_assign(&q_cost);

                let outcome_tag = outcome.tag().to_string();
                let (
                    observed_answer,
                    observed_citations,
                    retrieval_order,
                    observed_backend_state,
                    semantic_mismatch_note,
                ) = match outcome {
                    GraphitiOutcome::Answered {
                        answer,
                        citations,
                        retrieval_order,
                        observed_backend_state,
                        semantic_mismatch_note,
                        ..
                    } => {
                        metrics.answered_count += 1;
                        if semantic_mismatch_note.is_some() {
                            metrics.semantic_mismatch_count += 1;
                        }
                        (
                            Some(answer),
                            citations,
                            retrieval_order,
                            observed_backend_state,
                            semantic_mismatch_note,
                        )
                    }
                    GraphitiOutcome::Unsupported {
                        capability, detail, ..
                    } => {
                        metrics.unsupported_count += 1;
                        (
                            None,
                            Vec::new(),
                            Vec::new(),
                            format!("unsupported:{capability}:{detail}"),
                            None,
                        )
                    }
                    GraphitiOutcome::Unavailable { reason, .. } => {
                        metrics.unavailable_count += 1;
                        (
                            None,
                            Vec::new(),
                            Vec::new(),
                            format!("unavailable:{reason}"),
                            None,
                        )
                    }
                    GraphitiOutcome::Failed { detail, .. } => {
                        metrics.failed_count += 1;
                        (
                            None,
                            Vec::new(),
                            Vec::new(),
                            format!("failed:{detail}"),
                            None,
                        )
                    }
                    GraphitiOutcome::TimedOut { limit_ms, .. } => {
                        metrics.timed_out_count += 1;
                        (
                            None,
                            Vec::new(),
                            Vec::new(),
                            format!("timed_out:{limit_ms}ms"),
                            None,
                        )
                    }
                    GraphitiOutcome::Incomplete { detail, .. } => {
                        metrics.incomplete_count += 1;
                        (
                            None,
                            Vec::new(),
                            Vec::new(),
                            format!("incomplete:{detail}"),
                            None,
                        )
                    }
                };

                let expected_ids: BTreeSet<&str> = expected_citations
                    .iter()
                    .map(|c| c.assertion_id.as_str())
                    .collect();
                let observed_ids: BTreeSet<&str> = observed_citations
                    .iter()
                    .map(|c| c.assertion_id.as_str())
                    .collect();

                let evidence_covered = if expected_ids.is_empty() {
                    observed_answer.is_some() && observed_ids.is_empty()
                } else {
                    expected_ids.is_subset(&observed_ids)
                };
                let citations_valid = observed_answer.is_some()
                    && observed_citations.iter().all(|c| {
                        expected_ids.contains(c.assertion_id.as_str())
                            && c.invalid_at_epoch.is_none()
                    })
                    && (expected_ids.is_empty() || !observed_citations.is_empty());
                let reader_correct = observed_answer.as_ref() == Some(&expected);
                let grounded_correct = reader_correct && citations_valid && evidence_covered;

                metrics.reader_accuracy.total += 1;
                metrics.reader_accuracy.hits += usize::from(reader_correct);
                metrics.evidence_coverage.total += 1;
                metrics.evidence_coverage.hits += usize::from(evidence_covered);
                metrics.citation_validity.total += 1;
                metrics.citation_validity.hits += usize::from(citations_valid);
                metrics.grounded_accuracy.total += 1;
                metrics.grounded_accuracy.hits += usize::from(grounded_correct);

                // Track transition metrics on current-state queries keyed by fact key.
                if q.as_of_knowledge_epoch.is_none() {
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

                observations.push(GraphitiObservation {
                    checkpoint_id: cp.id.clone(),
                    epoch: cp.epoch,
                    query_id: q.query_id.clone(),
                    family: q.family,
                    kind: q.kind,
                    visible_input_digest_sha256: digest,
                    expected,
                    expected_citations,
                    outcome_tag,
                    observed_answer,
                    observed_citations,
                    retrieval_order,
                    observed_backend_state,
                    semantic_mismatch_note,
                    evidence_covered,
                    citations_valid,
                    reader_correct,
                    grounded_correct,
                    stage_costs: q_cost,
                });
            }
        }

        arm_reports.push(GraphitiArmReport {
            descriptor: desc,
            metrics,
            observations,
        });
    }

    let neo4j_vs_relate_diff = compute_neo4j_vs_relate_diff(&arm_reports);

    Ok(GraphitiReport {
        suite_id: suite.id.clone(),
        reader_policy_id: suite.reader_policy_id.clone(),
        context_budget_bytes: suite.context_budget_bytes,
        checkpoint_count: suite.checkpoints.len(),
        query_count: total_queries,
        live_runtime_executed: false,
        physical_telemetry_status: "unavailable".into(),
        zep_paper_claim_disclosure: format!(
            "Motivated by Zep ({ZEP_PAPER_REFERENCE}); authors' Jan 2025 scores are unverified upstream claims and not reproduced by this offline bounded contract harness."
        ),
        ranks_memory_systems_from_backend_swap: false,
        relate_compatibility_screen: suite.relate_compatibility_screen.clone(),
        neo4j_vs_relate_diff,
        arms: arm_reports,
    })
}

fn compute_neo4j_vs_relate_diff(arms: &[GraphitiArmReport]) -> Vec<BackendObservationDiff> {
    let Some(neo4j) = arms
        .iter()
        .find(|a| a.descriptor.arm_name == "graphiti-neo4j-authored-contract")
    else {
        return Vec::new();
    };
    let Some(relate) = arms
        .iter()
        .find(|a| a.descriptor.arm_name == "graphiti-relate-authored-contract")
    else {
        return Vec::new();
    };

    neo4j
        .observations
        .iter()
        .zip(relate.observations.iter())
        .map(|(n, r)| {
            let outcome_equal = n.outcome_tag == r.outcome_tag;
            let answer_equal = n.observed_answer == r.observed_answer;
            let citations_equal = n.observed_citations == r.observed_citations;
            let retrieval_order_equal = n.retrieval_order == r.retrieval_order;
            let (traced_statement_id, explanation) =
                if outcome_equal && answer_equal && citations_equal && retrieval_order_equal {
                    (
                        None,
                        "identical_observations_across_graphiti_on_neo4j_and_graphiti_on_relate"
                            .into(),
                    )
                } else if outcome_equal && answer_equal && citations_equal && !retrieval_order_equal
                {
                    (
                        Some("stmt-fulltext-query-relationships".into()),
                        "Relate db.index.fulltext.queryRelationships tie-breaks equal BM25 scores by edge UUID whereas Neo4j preserves insertion score order (ADR 0578 shape difference).".into(),
                    )
                } else {
                    (
                        None,
                        "unexplained_divergence_between_neo4j_and_relate".into(),
                    )
                };
            BackendObservationDiff {
                checkpoint_id: n.checkpoint_id.clone(),
                query_id: n.query_id.clone(),
                neo4j_outcome_tag: n.outcome_tag.clone(),
                relate_outcome_tag: r.outcome_tag.clone(),
                answer_equal,
                citations_equal,
                retrieval_order_equal,
                traced_statement_id,
                explanation,
            }
        })
        .collect()
}
