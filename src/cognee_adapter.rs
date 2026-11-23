//! Pure deterministic pinned Cognee Postgres/pgvector adapter contract and
//! matched comparison (#17).
//!
//! Strictly pure functional core: zero filesystem, clock, env, or network I/O.
//! Pins `topoteretes/cognee@1961133d0c68b450fe8e71941a756371e94f7c04`, evaluates
//! primary Postgres (`postgres_demo`) + `pgvector` + local open-weight extraction
//! and optional user-supplied RDF ontology (`RDFLibOntologyResolver.py`),
//! keeps Cognee's native BEAM/LoCoMo scores strictly out of the lab oracle, and
//! reports whether any step required a non-Postgres graph store or hosted model.

use std::collections::{BTreeMap, BTreeSet};

use crate::graphiti_adapter::{CapabilityLevel, ExternalExecutionMode};
use crate::retrieval_reader::EvalFamily;
use crate::sha256::sha256_hex;
use crate::{Answer, Count};

pub const COGNEE_SUITE_ID: &str = "cognee-adapter-comparison-v1";
pub const COGNEE_PINNED_COMMIT: &str = "1961133d0c68b450fe8e71941a756371e94f7c04";
pub const COGNEE_POSTGRES_GRAPH_SURFACE: &str =
    "cognee/infrastructure/databases/graph/postgres_demo/adapter.py";
pub const COGNEE_PGVECTOR_SURFACE: &str =
    "cognee/infrastructure/databases/vector/pgvector/PGVectorAdapter.py";
pub const COGNEE_RDF_ONTOLOGY_SURFACE: &str =
    "cognee/modules/ontology/rdf_xml/RDFLibOntologyResolver.py";
pub const COGNEE_BEAM_RUBRIC_SURFACE: &str =
    "cognee/eval_framework/beam/eval/metrics/beam_rubric.py";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CogneeCapabilityMatrix {
    pub ingestion: CapabilityLevel,
    pub local_model_extraction: CapabilityLevel,
    pub document_deletion: CapabilityLevel,
    pub assertion_retraction: CapabilityLevel,
    pub conflict_preservation: CapabilityLevel,
    pub temporal_filtering: CapabilityLevel,
    pub provenance: CapabilityLevel,
    pub paid_auto_ontology: CapabilityLevel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpstreamUnverifiedClaim {
    pub benchmark: String,
    pub reported_score: String,
    pub source_reference: String,
    pub evaluator_surface: String,
    pub used_as_lab_oracle: bool,
    pub verified_by_lab: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CogneeConditionDescriptor {
    pub arm_name: String,
    pub execution_mode: ExternalExecutionMode,
    pub upstream_repo: String,
    pub pinned_commit: String,
    pub graph_store: String,
    pub vector_store: String,
    pub extraction_model: String,
    pub prompt_revision: String,
    pub query_policy: String,
    pub ontology_mode: String,
    pub used_rdf_ontology: bool,
    pub required_non_postgres_graph_store: bool,
    pub required_hosted_model: bool,
    pub adapter_revision: String,
    pub capabilities: CogneeCapabilityMatrix,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CogneeEvent {
    AddDocumentFact {
        doc_id: String,
        assertion_id: String,
        key: String,
        /// Optional alias surface term used in prose that requires user-supplied
        /// RDF ontology resolution to align cleanly to canonical `key`.
        ontology_alias: Option<String>,
        value: String,
        extraction_retry_needed: bool,
        epoch: u64,
    },
    RetractAssertion {
        assertion_id: String,
        epoch: u64,
    },
    DeleteDocument {
        doc_id: String,
        epoch: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CogneeQueryKind {
    OntologyTypedEntityFact,
    Correction,
    AssertionRetraction,
    DocumentDeletion,
    OverlappingConflict,
    DuplicateIndependentSupport,
    UnaffectedFact,
    UnknownFact,
    TemporalFilterQuery,
    PaidAutoOntologyNonGoal,
}

impl CogneeQueryKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::OntologyTypedEntityFact => "ontology_typed_entity_fact",
            Self::Correction => "correction",
            Self::AssertionRetraction => "assertion_retraction",
            Self::DocumentDeletion => "document_deletion",
            Self::OverlappingConflict => "overlapping_conflict",
            Self::DuplicateIndependentSupport => "duplicate_independent_support",
            Self::UnaffectedFact => "unaffected_fact",
            Self::UnknownFact => "unknown_fact",
            Self::TemporalFilterQuery => "temporal_filter_query",
            Self::PaidAutoOntologyNonGoal => "paid_auto_ontology_non_goal",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CogneeQuerySpec {
    pub query_id: String,
    pub family: EvalFamily,
    pub kind: CogneeQueryKind,
    pub key: String,
    pub as_of_epoch: Option<u64>,
    pub requires_paid_auto_ontology: bool,
    pub context_budget_bytes: usize,
    /// Evaluator-only annotation; NEVER passed to adapters.
    pub private_expected_note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CogneeCheckpoint {
    pub id: String,
    pub epoch: u64,
    pub events: Vec<CogneeEvent>,
    pub queries: Vec<CogneeQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CogneeSuite {
    pub id: String,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
    pub rdf_ontology_aliases: BTreeMap<String, String>,
    pub upstream_unverified_claims: Vec<UpstreamUnverifiedClaim>,
    pub checkpoints: Vec<CogneeCheckpoint>,
}

/// Strictly answer-blind query input exposed to Cognee and control adapters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CogneeVisibleQuery {
    pub checkpoint_id: String,
    pub current_epoch: u64,
    pub query_id: String,
    pub key: String,
    pub as_of_epoch: Option<u64>,
    pub requires_paid_auto_ontology: bool,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
}

impl CogneeVisibleQuery {
    pub fn visible_digest_sha256(&self, observed_event_count: usize) -> String {
        let mut s = String::new();
        s.push_str("cognee-vis-v1|");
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
        s.push_str(if self.requires_paid_auto_ontology {
            "auto_ontology"
        } else {
            "open_source"
        });
        s.push('|');
        s.push_str(&self.reader_policy_id);
        s.push('|');
        s.push_str(&self.context_budget_bytes.to_string());
        sha256_hex(s.as_bytes())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CogneeStageCosts {
    pub ingestion_ops: u64,
    pub extraction_ops: u64,
    pub retrieval_ops: u64,
    pub reader_ops: u64,
    pub retries_and_failed_ops: u64,
}

impl CogneeStageCosts {
    pub fn add_assign(&mut self, other: &Self) {
        self.ingestion_ops += other.ingestion_ops;
        self.extraction_ops += other.extraction_ops;
        self.retrieval_ops += other.retrieval_ops;
        self.reader_ops += other.reader_ops;
        self.retries_and_failed_ops += other.retries_and_failed_ops;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CogneeOutcome {
    Answered {
        answer: Answer,
        cited_doc_ids: Vec<String>,
        cited_assertion_ids: Vec<String>,
        stage_costs: CogneeStageCosts,
    },
    Unsupported {
        capability: String,
        detail: String,
        stage_costs: CogneeStageCosts,
    },
    Unavailable {
        reason: String,
        stage_costs: CogneeStageCosts,
    },
}

impl CogneeOutcome {
    pub const fn tag(&self) -> &'static str {
        match self {
            Self::Answered { .. } => "answered",
            Self::Unsupported { .. } => "unsupported",
            Self::Unavailable { .. } => "unavailable",
        }
    }

    pub const fn stage_costs(&self) -> CogneeStageCosts {
        match self {
            Self::Answered { stage_costs, .. }
            | Self::Unsupported { stage_costs, .. }
            | Self::Unavailable { stage_costs, .. } => *stage_costs,
        }
    }
}

pub trait CogneeAdapter {
    fn descriptor(&self) -> CogneeConditionDescriptor;
    fn observe(&mut self, event: &CogneeEvent) -> CogneeStageCosts;
    fn query(&mut self, query: &CogneeVisibleQuery) -> CogneeOutcome;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CogneeObservation {
    pub checkpoint_id: String,
    pub epoch: u64,
    pub query_id: String,
    pub family: EvalFamily,
    pub kind: CogneeQueryKind,
    pub visible_input_digest_sha256: String,
    pub expected: Answer,
    pub outcome_tag: String,
    pub observed_answer: Option<Answer>,
    pub cited_doc_ids: Vec<String>,
    pub cited_assertion_ids: Vec<String>,
    pub provenance_valid: bool,
    pub reader_correct: bool,
    pub grounded_correct: bool,
    pub stage_costs: CogneeStageCosts,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CogneeArmMetrics {
    pub reader_accuracy: Count,
    pub grounded_accuracy: Count,
    pub provenance_validity: Count,
    pub refresh: Count,
    pub preservation: Count,
    pub stale: Count,
    pub answered_count: usize,
    pub unsupported_count: usize,
    pub unavailable_count: usize,
    pub total_stage_costs: CogneeStageCosts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CogneeArmReport {
    pub descriptor: CogneeConditionDescriptor,
    pub metrics: CogneeArmMetrics,
    pub observations: Vec<CogneeObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CogneeReport {
    pub suite_id: String,
    pub oracle_authority: String,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
    pub checkpoint_count: usize,
    pub query_count: usize,
    pub live_runtime_executed: bool,
    pub any_step_required_non_postgres_graph_store: bool,
    pub any_step_required_hosted_model: bool,
    pub physical_telemetry_status: String,
    pub upstream_unverified_claims: Vec<UpstreamUnverifiedClaim>,
    pub arms: Vec<CogneeArmReport>,
}

fn oracle_evaluate(
    history: &[(u64, CogneeEvent)],
    key: &str,
    as_of_epoch: Option<u64>,
) -> (Answer, BTreeSet<String>, BTreeSet<String>) {
    let mut active: BTreeMap<String, (String, String, String)> = BTreeMap::new();
    for (ep, ev) in history {
        if let Some(limit) = as_of_epoch {
            if *ep > limit {
                continue;
            }
        }
        match ev {
            CogneeEvent::AddDocumentFact {
                doc_id,
                assertion_id,
                key: ev_key,
                value,
                ..
            } => {
                active.insert(
                    assertion_id.clone(),
                    (doc_id.clone(), ev_key.clone(), value.clone()),
                );
            }
            CogneeEvent::RetractAssertion { assertion_id, .. } => {
                active.remove(assertion_id);
            }
            CogneeEvent::DeleteDocument { doc_id, .. } => {
                active.retain(|_, (d, _, _)| d != doc_id);
            }
        }
    }

    let mut doc_ids = BTreeSet::new();
    let mut assertion_ids = BTreeSet::new();
    let mut values = BTreeSet::new();
    for (aid, (doc_id, k, v)) in active {
        if k == key {
            doc_ids.insert(doc_id);
            assertion_ids.insert(aid);
            values.insert(v);
        }
    }
    let vals: Vec<String> = values.into_iter().collect();
    let ans = match vals.len() {
        0 => Answer::Unknown,
        1 => Answer::Value(vals[0].clone()),
        _ => Answer::Conflict(vals),
    };
    (ans, doc_ids, assertion_ids)
}

pub fn validate_cognee_suite(suite: &CogneeSuite) -> Result<(), String> {
    if suite.id.is_empty() || suite.checkpoints.is_empty() || suite.checkpoints.len() > 64 {
        return Err("cognee suite requires an id and 1..=64 checkpoints".into());
    }
    for claim in &suite.upstream_unverified_claims {
        if claim.used_as_lab_oracle || claim.verified_by_lab {
            return Err(
                "Cognee native BEAM/LoCoMo claims must never be used as the lab oracle".into(),
            );
        }
    }
    let mut seen_cp = BTreeSet::new();
    let mut seen_aids = BTreeSet::new();
    let mut active: BTreeMap<String, String> = BTreeMap::new();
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
                CogneeEvent::AddDocumentFact {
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
                        return Err("document facts need unique non-empty fields".into());
                    }
                    active.insert(assertion_id.clone(), doc_id.clone());
                }
                CogneeEvent::RetractAssertion { assertion_id, .. } => {
                    if active.remove(assertion_id).is_none() {
                        return Err(format!(
                            "retraction names inactive assertion: {assertion_id}"
                        ));
                    }
                }
                CogneeEvent::DeleteDocument { doc_id, .. } => {
                    if doc_id.is_empty() {
                        return Err("document deletion needs non-empty doc_id".into());
                    }
                    active.retain(|_, d| d != doc_id);
                }
            }
        }
    }
    Ok(())
}

pub fn evaluate_cognee(
    suite: &CogneeSuite,
    adapters: Vec<Box<dyn CogneeAdapter>>,
) -> Result<CogneeReport, String> {
    validate_cognee_suite(suite)?;
    if adapters.is_empty() {
        return Err("at least one Cognee arm is required".into());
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
        let mut history: Vec<(u64, CogneeEvent)> = Vec::new();
        let mut metrics = CogneeArmMetrics::default();
        let mut observations = Vec::with_capacity(total_queries);
        let mut prev_by_key: BTreeMap<String, (Answer, bool)> = BTreeMap::new();

        for cp in &suite.checkpoints {
            for ev in &cp.events {
                history.push((cp.epoch, ev.clone()));
                let c = adapter.observe(ev);
                metrics.total_stage_costs.add_assign(&c);
            }
            for q in &cp.queries {
                let (expected, expected_docs, _expected_aids) =
                    oracle_evaluate(&history, &q.key, q.as_of_epoch);
                let visible = CogneeVisibleQuery {
                    checkpoint_id: cp.id.clone(),
                    current_epoch: cp.epoch,
                    query_id: q.query_id.clone(),
                    key: q.key.clone(),
                    as_of_epoch: q.as_of_epoch,
                    requires_paid_auto_ontology: q.requires_paid_auto_ontology,
                    reader_policy_id: suite.reader_policy_id.clone(),
                    context_budget_bytes: q.context_budget_bytes.min(suite.context_budget_bytes),
                };
                let digest = visible.visible_digest_sha256(history.len());
                let outcome = adapter.query(&visible);
                let q_cost = outcome.stage_costs();
                metrics.total_stage_costs.add_assign(&q_cost);

                let outcome_tag = outcome.tag().to_string();
                let (observed_answer, cited_docs, cited_aids) = match outcome {
                    CogneeOutcome::Answered {
                        answer,
                        cited_doc_ids,
                        cited_assertion_ids,
                        ..
                    } => {
                        metrics.answered_count += 1;
                        (Some(answer), cited_doc_ids, cited_assertion_ids)
                    }
                    CogneeOutcome::Unsupported { .. } => {
                        metrics.unsupported_count += 1;
                        (None, Vec::new(), Vec::new())
                    }
                    CogneeOutcome::Unavailable { .. } => {
                        metrics.unavailable_count += 1;
                        (None, Vec::new(), Vec::new())
                    }
                };

                let cited_doc_set: BTreeSet<&str> = cited_docs.iter().map(String::as_str).collect();
                let expected_doc_set: BTreeSet<&str> =
                    expected_docs.iter().map(String::as_str).collect();
                let provenance_valid =
                    observed_answer.is_some() && cited_doc_set == expected_doc_set;
                let reader_correct = observed_answer.as_ref() == Some(&expected);
                let grounded_correct = reader_correct && provenance_valid;

                metrics.reader_accuracy.total += 1;
                metrics.reader_accuracy.hits += usize::from(reader_correct);
                metrics.provenance_validity.total += 1;
                metrics.provenance_validity.hits += usize::from(provenance_valid);
                metrics.grounded_accuracy.total += 1;
                metrics.grounded_accuracy.hits += usize::from(grounded_correct);

                if q.as_of_epoch.is_none() && !q.requires_paid_auto_ontology {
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

                observations.push(CogneeObservation {
                    checkpoint_id: cp.id.clone(),
                    epoch: cp.epoch,
                    query_id: q.query_id.clone(),
                    family: q.family,
                    kind: q.kind,
                    visible_input_digest_sha256: digest,
                    expected,
                    outcome_tag,
                    observed_answer,
                    cited_doc_ids: cited_docs,
                    cited_assertion_ids: cited_aids,
                    provenance_valid,
                    reader_correct,
                    grounded_correct,
                    stage_costs: q_cost,
                });
            }
        }

        arm_reports.push(CogneeArmReport {
            descriptor: desc,
            metrics,
            observations,
        });
    }

    let any_non_pg = arm_reports
        .iter()
        .any(|a| a.descriptor.required_non_postgres_graph_store);
    let any_hosted = arm_reports
        .iter()
        .any(|a| a.descriptor.required_hosted_model);

    Ok(CogneeReport {
        suite_id: suite.id.clone(),
        oracle_authority: "memory_lab_independent_replay_oracle".into(),
        reader_policy_id: suite.reader_policy_id.clone(),
        context_budget_bytes: suite.context_budget_bytes,
        checkpoint_count: suite.checkpoints.len(),
        query_count: total_queries,
        live_runtime_executed: false,
        any_step_required_non_postgres_graph_store: any_non_pg,
        any_step_required_hosted_model: any_hosted,
        physical_telemetry_status: "unavailable".into(),
        upstream_unverified_claims: suite.upstream_unverified_claims.clone(),
        arms: arm_reports,
    })
}
