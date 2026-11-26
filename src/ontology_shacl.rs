//! Pure deterministic domain, RDF/OWL + SHACL constraint model, independent
//! replay oracles, closed-loop repair accounting, and negative-control verifier
//! for closed-loop ontology construction + SHACL/OWL validation under changing
//! evidence (`arXiv:2604.20795`, OnixResearch/memory-lab#23, default-off).
//!
//! Strictly `#![forbid(unsafe_code)]`, zero external crates, zero filesystem,
//! clock, env, or network I/O, zero global mutable state, and zero float
//! `.max()`/`.min()` calls.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::bitemporal::{FactKind, UtcTimestamp, ValidBound, ValidInterval};
use crate::sha256::sha256_hex;
use crate::Count;

pub const ONTOLOGY_SHACL_SUITE_ID: &str = "ontology-shacl-validation-comparison-v1";
pub const ONTOLOGY_SHACL_INPUTS_SCHEMA: &str = "memory-lab.ontology-shacl-inputs.v1";
pub const ONTOLOGY_SHACL_REPORT_SCHEMA: &str = "memory-lab.ontology-shacl-report.v1";

pub const ONTOLOGY_SHACL_PAPER_ID: &str = "arXiv:2604.20795";
pub const ONTOLOGY_SHACL_PAPER_URL: &str = "https://arxiv.org/abs/2604.20795";
pub const ONTOLOGY_SHACL_DEFAULT_MAX_REPAIR_ITERS: usize = 3;

pub const MAX_ONTOLOGY_CHECKPOINTS: usize = 32;
pub const MAX_ONTOLOGY_QUERIES_PER_CP: usize = 64;

// ---------------------------------------------------------------------------
// Finite-checked ratio helper (ZERO `.max()` / `.min()` on floats)
// ---------------------------------------------------------------------------

pub fn safe_ratio(hits: usize, total: usize) -> Option<f64> {
    if total == 0 {
        None
    } else {
        let q = (hits as f64) / (total as f64);
        if q.is_finite() {
            Some(q)
        } else {
            None
        }
    }
}

// ---------------------------------------------------------------------------
// Default-off configuration, non-gating reference, and execution boundary
// ---------------------------------------------------------------------------

/// Default-off configuration for closed-loop ontology + SHACL/OWL benchmark (#23).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OntologyShaclConfig {
    /// Must be explicitly set `true` to execute the ontology/SHACL benchmark.
    pub enabled: bool,
    /// Bounded closed-loop validation-feedback-repair iteration cap.
    pub max_repair_iterations: usize,
}

impl Default for OntologyShaclConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_repair_iterations: ONTOLOGY_SHACL_DEFAULT_MAX_REPAIR_ITERS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionBoundary {
    BoundedContractHarness,
    UnavailableExternalRuntime,
}

impl ExecutionBoundary {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::BoundedContractHarness => "bounded_contract_harness",
            Self::UnavailableExternalRuntime => "unavailable_external_runtime",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpstreamReference {
    pub paper_id: String,
    pub paper_url: String,
    pub claim_status: String,
    pub non_gating_upstream_claims: bool,
    pub scope_note: String,
}

pub fn ontology_shacl_upstream_reference() -> UpstreamReference {
    UpstreamReference {
        paper_id: ONTOLOGY_SHACL_PAPER_ID.into(),
        paper_url: ONTOLOGY_SHACL_PAPER_URL.into(),
        claim_status: "unverified_non_gating".into(),
        non_gating_upstream_claims: true,
        scope_note: "Related-work proposal only; pure-Rust deterministic SHACL/OWL closed-loop contract harness without external LLM calls or copied upstream code".into(),
    }
}

// ---------------------------------------------------------------------------
// Formal RDF/OWL TBox + SHACL constraint schema
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PredicateShape {
    pub predicate: String,
    /// `rdfs:domain`: required `rdf:type` class on subject.
    pub domain_class: String,
    /// `rdfs:range`: required type/datatype on object.
    pub range_type: String,
    /// `sh:maxCount`: `Some(1)` for functional predicates (`owl:FunctionalProperty`).
    pub max_count: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OntologySchema {
    pub schema_id: String,
    pub classes: BTreeSet<String>,
    /// Normalized symmetric `(min_class, max_class)` `owl:disjointWith` pairs.
    pub disjoint_pairs: BTreeSet<(String, String)>,
    pub predicate_shapes: BTreeMap<String, PredicateShape>,
}

impl OntologySchema {
    pub fn canonical_disjoint_pair(a: &str, b: &str) -> (String, String) {
        if a <= b {
            (a.to_string(), b.to_string())
        } else {
            (b.to_string(), a.to_string())
        }
    }

    pub fn are_disjoint(&self, a: &str, b: &str) -> bool {
        if a == b {
            return false;
        }
        self.disjoint_pairs
            .contains(&Self::canonical_disjoint_pair(a, b))
    }

    pub fn visible_digest_sha256(&self) -> String {
        let mut buf = format!("schema_v1|{}|", self.schema_id);
        for c in &self.classes {
            buf.push_str(&format!("C:{c};"));
        }
        for (a, b) in &self.disjoint_pairs {
            buf.push_str(&format!("DJ:{a}:{b};"));
        }
        for (p, shape) in &self.predicate_shapes {
            buf.push_str(&format!(
                "P:{p}:{}:{}:{};",
                shape.domain_class,
                shape.range_type,
                shape
                    .max_count
                    .map_or_else(|| "none".to_string(), |n| n.to_string())
            ));
        }
        sha256_hex(buf.as_bytes())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShaclViolationKind {
    DisjointClass,
    DomainRange,
    CardinalityMaxCount1,
}

impl ShaclViolationKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::DisjointClass => "owl:disjointWith",
            Self::DomainRange => "rdfs:domain_range",
            Self::CardinalityMaxCount1 => "sh:maxCount_1",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ViolationSignature {
    pub checkpoint_id: String,
    pub subject: String,
    pub predicate: String,
    pub kind: ShaclViolationKind,
}

// ---------------------------------------------------------------------------
// Provenance and semantic answer vocabulary
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProvenanceCitation {
    Supported {
        assertion_ids: Vec<String>,
        source_ids: Vec<String>,
    },
    Unsupported {
        reason: String,
    },
}

impl ProvenanceCitation {
    pub fn is_supported(&self) -> bool {
        matches!(self, Self::Supported { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SemanticAnswer {
    Unknown,
    Value {
        value: String,
        provenance: ProvenanceCitation,
    },
    RetractedAbstain {
        erratum_status: String,
        provenance: ProvenanceCitation,
    },
    Conflict {
        values: Vec<String>,
        provenance: ProvenanceCitation,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArmQueryOutcome {
    Answered(SemanticAnswer),
    UnsupportedHistory { detail: String },
    UnavailableExternalRuntime { detail: String },
}

// ---------------------------------------------------------------------------
// Visible suite events & queries (strictly gold-label blind)
// ---------------------------------------------------------------------------

/// Visible candidate normalization metadata from the source span (never gold labels).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateRepairOption {
    pub repaired_subject_type: Option<String>,
    pub repaired_object: Option<String>,
    pub repaired_object_type: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisibleCorrectionEvent {
    AssertTriple {
        id: String,
        source_id: String,
        subject: String,
        proposed_subject_type: String,
        predicate: String,
        proposed_object: String,
        proposed_object_type: String,
        supersedes: Vec<String>,
        repair_option: Option<CandidateRepairOption>,
        token_count: usize,
    },
    DeriveTriple {
        id: String,
        source_id: String,
        subject: String,
        proposed_subject_type: String,
        predicate: String,
        proposed_object: String,
        proposed_object_type: String,
        depends_on: Vec<String>,
        supersedes: Vec<String>,
        repair_option: Option<CandidateRepairOption>,
        token_count: usize,
    },
    RetractWithErratum {
        id: String,
        reason: String,
        erratum_status: String,
        token_count: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibleCorrectionQuery {
    pub id: String,
    pub subject: String,
    pub predicate: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorrectionQueryKind {
    BaseActive,
    RepairableSchemaFact,
    UnrepairableHallucination,
    TransitiveDerived,
    RetractedRoot,
    TransitiveInvalidated,
    DisjointClassConflict,
    DisjointClassResolvedAfterRetraction,
    CardinalityConflict,
    PostFixSupersession,
    NeighborControl,
    UnknownKey,
}

impl CorrectionQueryKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::BaseActive => "base_active",
            Self::RepairableSchemaFact => "repairable_schema_fact",
            Self::UnrepairableHallucination => "unrepairable_hallucination",
            Self::TransitiveDerived => "transitive_derived",
            Self::RetractedRoot => "retracted_root",
            Self::TransitiveInvalidated => "transitive_invalidated",
            Self::DisjointClassConflict => "disjoint_class_conflict",
            Self::DisjointClassResolvedAfterRetraction => {
                "disjoint_class_resolved_after_retraction"
            }
            Self::CardinalityConflict => "cardinality_conflict",
            Self::PostFixSupersession => "post_fix_supersession",
            Self::NeighborControl => "neighbor_control",
            Self::UnknownKey => "unknown_key",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorrectionQuerySpec {
    pub visible: VisibleCorrectionQuery,
    pub kind: CorrectionQueryKind,
    /// Evaluator-owned hidden label; NEVER exposed to candidate arms.
    pub hidden_label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorrectionCheckpoint {
    pub id: String,
    pub events: Vec<VisibleCorrectionEvent>,
    pub queries: Vec<CorrectionQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorrectionSuite {
    pub id: String,
    pub checkpoints: Vec<CorrectionCheckpoint>,
}

fn append_repair_opt_digest(buf: &mut String, opt: &Option<CandidateRepairOption>) {
    match opt {
        None => buf.push_str("none"),
        Some(r) => {
            buf.push_str(&format!(
                "some({},{},{})",
                r.repaired_subject_type.as_deref().unwrap_or(""),
                r.repaired_object.as_deref().unwrap_or(""),
                r.repaired_object_type.as_deref().unwrap_or("")
            ));
        }
    }
}

impl CorrectionSuite {
    /// Canonical SHA-256 digest of ONLY adapter-visible inputs.
    pub fn visible_input_digest_sha256(&self, schema: &OntologySchema) -> String {
        let mut buf = format!(
            "ont_corr_v1|{}|{}|",
            self.id,
            schema.visible_digest_sha256()
        );
        for cp in &self.checkpoints {
            buf.push_str(&cp.id);
            buf.push('|');
            for ev in &cp.events {
                match ev {
                    VisibleCorrectionEvent::AssertTriple {
                        id,
                        source_id,
                        subject,
                        proposed_subject_type,
                        predicate,
                        proposed_object,
                        proposed_object_type,
                        supersedes,
                        repair_option,
                        token_count,
                    } => {
                        buf.push_str(&format!(
                            "A:{id}:{source_id}:{subject}:{proposed_subject_type}:{predicate}:{proposed_object}:{proposed_object_type}:{}:{token_count}:",
                            supersedes.join(",")
                        ));
                        append_repair_opt_digest(&mut buf, repair_option);
                        buf.push(';');
                    }
                    VisibleCorrectionEvent::DeriveTriple {
                        id,
                        source_id,
                        subject,
                        proposed_subject_type,
                        predicate,
                        proposed_object,
                        proposed_object_type,
                        depends_on,
                        supersedes,
                        repair_option,
                        token_count,
                    } => {
                        buf.push_str(&format!(
                            "D:{id}:{source_id}:{subject}:{proposed_subject_type}:{predicate}:{proposed_object}:{proposed_object_type}:{}:{}:{token_count}:",
                            depends_on.join(","),
                            supersedes.join(",")
                        ));
                        append_repair_opt_digest(&mut buf, repair_option);
                        buf.push(';');
                    }
                    VisibleCorrectionEvent::RetractWithErratum {
                        id,
                        reason,
                        erratum_status,
                        token_count,
                    } => {
                        buf.push_str(&format!("R:{id}:{reason}:{erratum_status}:{token_count};"));
                    }
                }
            }
            for q in &cp.queries {
                buf.push_str(&format!(
                    "Q:{}:{}:{};",
                    q.visible.id, q.visible.subject, q.visible.predicate
                ));
            }
        }
        sha256_hex(buf.as_bytes())
    }
}

// ---------------------------------------------------------------------------
// Bitemporal suite types
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitemporalTripleAssertion {
    pub id: String,
    pub source_id: String,
    pub subject: String,
    pub proposed_subject_type: String,
    pub predicate: String,
    pub proposed_object: String,
    pub proposed_object_type: String,
    pub kind: FactKind,
    pub valid_interval: ValidInterval,
    pub depends_on: Vec<String>,
    pub supersedes: Vec<String>,
    pub repair_option: Option<CandidateRepairOption>,
    pub token_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisibleBitemporalEvent {
    AssertTripleFact(Box<BitemporalTripleAssertion>),
    TruncateValidTime {
        id: String,
        source_id: String,
        target_assertion_id: String,
        new_valid_to: ValidBound,
        reason: String,
        token_count: usize,
    },
    WithdrawFact {
        id: String,
        source_id: String,
        target_assertion_id: String,
        reason: String,
        token_count: usize,
    },
    EraseFact {
        id: String,
        source_id: String,
        target_assertion_id: String,
        reason: String,
        token_count: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibleBitemporalCommit {
    pub tx_rev: u64,
    pub tx_time: UtcTimestamp,
    pub events: Vec<VisibleBitemporalEvent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibleBitemporalQuery {
    pub id: String,
    pub subject: String,
    pub predicate: String,
    pub as_of_valid_time: UtcTimestamp,
    pub as_of_tx_time: UtcTimestamp,
    pub as_of_tx_rev: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BitemporalQueryCategory {
    CurrentState,
    WorldTimeHistory,
    RevisionTimeHistory,
}

impl BitemporalQueryCategory {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::CurrentState => "current_state",
            Self::WorldTimeHistory => "world_time_history",
            Self::RevisionTimeHistory => "revision_time_history",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitemporalQuerySpec {
    pub visible: VisibleBitemporalQuery,
    pub category: BitemporalQueryCategory,
    pub is_delayed_correction: bool,
    pub is_erasure_check: bool,
    pub is_boundary_or_unknown: bool,
    pub is_ontology_constraint_check: bool,
    /// Evaluator-owned hidden label; NEVER exposed to candidate arms.
    pub hidden_label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitemporalCheckpoint {
    pub id: String,
    pub commit: VisibleBitemporalCommit,
    pub current_world_time: UtcTimestamp,
    pub queries: Vec<BitemporalQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitemporalSuite {
    pub id: String,
    pub checkpoints: Vec<BitemporalCheckpoint>,
}

fn valid_bound_label(b: ValidBound) -> String {
    match b {
        ValidBound::At(ts) => ts.to_rfc3339_utc(),
        ValidBound::Unbounded => "unbounded".into(),
        ValidBound::Unknown => "unknown".into(),
    }
}

fn validate_valid_interval(interval: &ValidInterval) -> Result<(), String> {
    if let (ValidBound::At(s), ValidBound::At(e)) = (interval.valid_from, interval.valid_to) {
        if s >= e {
            return Err("half-open valid_interval requires valid_from < valid_to".into());
        }
    }
    Ok(())
}

impl BitemporalSuite {
    /// Canonical SHA-256 digest of ONLY adapter-visible inputs.
    pub fn visible_input_digest_sha256(&self, schema: &OntologySchema) -> String {
        let mut buf = format!("ont_bt_v1|{}|{}|", self.id, schema.visible_digest_sha256());
        for cp in &self.checkpoints {
            buf.push_str(&format!(
                "{}:{}:{}:{};",
                cp.id,
                cp.commit.tx_rev,
                cp.commit.tx_time.to_rfc3339_utc(),
                cp.current_world_time.to_rfc3339_utc()
            ));
            for ev in &cp.commit.events {
                match ev {
                    VisibleBitemporalEvent::AssertTripleFact(fact) => {
                        let BitemporalTripleAssertion {
                            id,
                            source_id,
                            subject,
                            proposed_subject_type,
                            predicate,
                            proposed_object,
                            proposed_object_type,
                            kind,
                            valid_interval,
                            depends_on,
                            supersedes,
                            repair_option,
                            token_count,
                        } = fact.as_ref();
                        buf.push_str(&format!(
                            "AF:{id}:{source_id}:{subject}:{proposed_subject_type}:{predicate}:{proposed_object}:{proposed_object_type}:{}:{}:{}:{}:{}:{token_count}:",
                            kind.as_str(),
                            valid_bound_label(valid_interval.valid_from),
                            valid_bound_label(valid_interval.valid_to),
                            depends_on.join(","),
                            supersedes.join(",")
                        ));
                        append_repair_opt_digest(&mut buf, repair_option);
                        buf.push(';');
                    }
                    VisibleBitemporalEvent::TruncateValidTime {
                        id,
                        source_id,
                        target_assertion_id,
                        new_valid_to,
                        reason,
                        token_count,
                    } => {
                        buf.push_str(&format!(
                            "TR:{id}:{source_id}:{target_assertion_id}:{}:{reason}:{token_count};",
                            valid_bound_label(*new_valid_to)
                        ));
                    }
                    VisibleBitemporalEvent::WithdrawFact {
                        id,
                        source_id,
                        target_assertion_id,
                        reason,
                        token_count,
                    } => {
                        buf.push_str(&format!(
                            "WF:{id}:{source_id}:{target_assertion_id}:{reason}:{token_count};"
                        ));
                    }
                    VisibleBitemporalEvent::EraseFact {
                        id,
                        source_id,
                        target_assertion_id,
                        reason,
                        token_count,
                    } => {
                        buf.push_str(&format!(
                            "EF:{id}:{source_id}:{target_assertion_id}:{reason}:{token_count};"
                        ));
                    }
                }
            }
            for q in &cp.queries {
                buf.push_str(&format!(
                    "BQ:{}:{}:{}:{}:{}:{};",
                    q.visible.id,
                    q.visible.subject,
                    q.visible.predicate,
                    q.visible.as_of_valid_time.to_rfc3339_utc(),
                    q.visible.as_of_tx_time.to_rfc3339_utc(),
                    q.visible.as_of_tx_rev
                ));
            }
        }
        sha256_hex(buf.as_bytes())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OntologyShaclSuite {
    pub id: String,
    pub schema: OntologySchema,
    pub correction: CorrectionSuite,
    pub bitemporal: BitemporalSuite,
}

// ---------------------------------------------------------------------------
// SHACL/OWL validation & repair accounting
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OntologyValidationMetrics {
    pub shacl_validation_passes: usize,
    pub closed_loop_repair_iterations: usize,
    pub repairs_succeeded: usize,
    pub repairs_quarantined: usize,
    pub revalidation_passes_on_retraction: usize,
    pub violations_caught_total: usize,
    pub violations_caught_disjointness: usize,
    pub violations_caught_domain_range: usize,
    pub violations_caught_cardinality: usize,
    pub violations_missed_total: usize,
    pub violations_missed_disjointness: usize,
    pub violations_missed_domain_range: usize,
    pub violations_missed_cardinality: usize,
    pub spurious_violations: usize,
    pub explicit_record_bytes: usize,
    pub incremental_ops: usize,
}

// ---------------------------------------------------------------------------
// Arm trait & metadata
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmMetadata {
    pub name: String,
    pub description: String,
    pub execution_boundary: ExecutionBoundary,
    pub validates_shacl_owl: bool,
    pub closed_loop_repair_enabled: bool,
    pub retraction_revalidation_enabled: bool,
    pub supports_explicit_provenance: bool,
    pub supports_transitive_lineage: bool,
    pub supports_bitemporal_history: bool,
}

pub trait OntologyShaclArm {
    fn metadata(&self) -> ArmMetadata;
    fn observe_correction_checkpoint(
        &mut self,
        checkpoint_id: &str,
        events: &[VisibleCorrectionEvent],
    ) -> Result<(), String>;
    fn query_correction(
        &mut self,
        query: &VisibleCorrectionQuery,
    ) -> Result<ArmQueryOutcome, String>;
    fn observe_bitemporal_commit(
        &mut self,
        checkpoint_id: &str,
        commit: &VisibleBitemporalCommit,
    ) -> Result<(), String>;
    fn query_bitemporal(
        &mut self,
        query: &VisibleBitemporalQuery,
    ) -> Result<ArmQueryOutcome, String>;
    fn correction_detected_violations(&self) -> BTreeSet<ViolationSignature>;
    fn bitemporal_detected_violations(&self) -> BTreeSet<ViolationSignature>;
    fn correction_validation_metrics(&self) -> OntologyValidationMetrics;
    fn bitemporal_validation_metrics(&self) -> OntologyValidationMetrics;
}

// ---------------------------------------------------------------------------
// Independent stateless replay oracles (zero shared code with candidate arms)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CorrectionGold {
    Unknown,
    Value {
        value: String,
        assertion_ids: Vec<String>,
        source_ids: Vec<String>,
    },
    RetractedAbstain {
        erratum_status: String,
        retracted_ids: Vec<String>,
        source_ids: Vec<String>,
    },
    Conflict {
        values: Vec<String>,
        assertion_ids: Vec<String>,
        source_ids: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BitemporalGold {
    Unknown,
    Value {
        value: String,
        assertion_ids: Vec<String>,
        source_ids: Vec<String>,
    },
    Conflict {
        values: Vec<String>,
        assertion_ids: Vec<String>,
        source_ids: Vec<String>,
    },
}

struct OracleResolvedTriple<'a> {
    id: &'a str,
    source_id: &'a str,
    subject: &'a str,
    subject_type: &'a str,
    predicate: &'a str,
    object: &'a str,
    depends_on: &'a [String],
}

fn oracle_resolve_candidate<'a>(
    schema: &OntologySchema,
    proposed_subject_type: &'a str,
    predicate: &str,
    proposed_object: &'a str,
    proposed_object_type: &'a str,
    repair_option: &'a Option<CandidateRepairOption>,
) -> Option<(&'a str, &'a str, &'a str, bool)> {
    let shape = schema.predicate_shapes.get(predicate)?;
    let domain_ok = proposed_subject_type == shape.domain_class;
    let range_ok = proposed_object_type == shape.range_type;
    if domain_ok && range_ok {
        return Some((
            proposed_subject_type,
            proposed_object,
            proposed_object_type,
            false,
        ));
    }
    let Some(opt) = repair_option else {
        return None;
    };
    let rep_sub = opt
        .repaired_subject_type
        .as_deref()
        .unwrap_or(proposed_subject_type);
    let rep_obj = opt.repaired_object.as_deref().unwrap_or(proposed_object);
    let rep_obj_type = opt
        .repaired_object_type
        .as_deref()
        .unwrap_or(proposed_object_type);
    if rep_sub == shape.domain_class && rep_obj_type == shape.range_type {
        Some((rep_sub, rep_obj, rep_obj_type, true))
    } else {
        None
    }
}

/// Independent correction-retraction replay oracle enforcing `rdfs:domain`/`rdfs:range`,
/// `owl:disjointWith` (including domain-entailed class membership), `sh:maxCount 1`,
/// transitive `depends_on` invalidation, and `supersedes`.
pub fn oracle_correction_answer(
    schema: &OntologySchema,
    events_prefix: &[VisibleCorrectionEvent],
    subject: &str,
    predicate: &str,
) -> CorrectionGold {
    let mut nodes: BTreeMap<&str, OracleResolvedTriple<'_>> = BTreeMap::new();
    let mut retracted_direct: BTreeMap<&str, &str> = BTreeMap::new();
    let mut superseded: BTreeSet<&str> = BTreeSet::new();
    let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();

    for ev in events_prefix {
        match ev {
            VisibleCorrectionEvent::AssertTriple {
                id,
                source_id,
                subject: sub,
                proposed_subject_type,
                predicate: pred,
                proposed_object,
                proposed_object_type,
                supersedes,
                repair_option,
                ..
            } => {
                if let Some((rep_sub, rep_obj, _, _)) = oracle_resolve_candidate(
                    schema,
                    proposed_subject_type,
                    pred,
                    proposed_object,
                    proposed_object_type,
                    repair_option,
                ) {
                    for s in supersedes {
                        superseded.insert(s.as_str());
                    }
                    nodes.insert(
                        id.as_str(),
                        OracleResolvedTriple {
                            id: id.as_str(),
                            source_id: source_id.as_str(),
                            subject: sub.as_str(),
                            subject_type: rep_sub,
                            predicate: pred.as_str(),
                            object: rep_obj,
                            depends_on: &[],
                        },
                    );
                }
            }
            VisibleCorrectionEvent::DeriveTriple {
                id,
                source_id,
                subject: sub,
                proposed_subject_type,
                predicate: pred,
                proposed_object,
                proposed_object_type,
                depends_on,
                supersedes,
                repair_option,
                ..
            } => {
                if let Some((rep_sub, rep_obj, _, _)) = oracle_resolve_candidate(
                    schema,
                    proposed_subject_type,
                    pred,
                    proposed_object,
                    proposed_object_type,
                    repair_option,
                ) {
                    for s in supersedes {
                        superseded.insert(s.as_str());
                    }
                    for dep in depends_on {
                        children.entry(dep.as_str()).or_default().push(id.as_str());
                    }
                    nodes.insert(
                        id.as_str(),
                        OracleResolvedTriple {
                            id: id.as_str(),
                            source_id: source_id.as_str(),
                            subject: sub.as_str(),
                            subject_type: rep_sub,
                            predicate: pred.as_str(),
                            object: rep_obj,
                            depends_on: depends_on.as_slice(),
                        },
                    );
                }
            }
            VisibleCorrectionEvent::RetractWithErratum {
                id, erratum_status, ..
            } => {
                retracted_direct.insert(id.as_str(), erratum_status.as_str());
            }
        }
    }

    // Transitive BFS invalidation from retracted roots.
    let mut invalidated_by: BTreeMap<&str, &str> = BTreeMap::new();
    let mut queue: VecDeque<(&str, &str)> = VecDeque::new();
    for (&root_id, &status) in &retracted_direct {
        invalidated_by.insert(root_id, status);
        queue.push_back((root_id, status));
    }
    while let Some((cur, status)) = queue.pop_front() {
        if let Some(kids) = children.get(cur) {
            for &kid in kids {
                if !invalidated_by.contains_key(kid) {
                    invalidated_by.insert(kid, status);
                    queue.push_back((kid, status));
                }
            }
        }
    }

    // Active surviving triples.
    let active: Vec<&OracleResolvedTriple<'_>> = nodes
        .values()
        .filter(|n| {
            !superseded.contains(n.id)
                && !invalidated_by.contains_key(n.id)
                && !n
                    .depends_on
                    .iter()
                    .any(|d| invalidated_by.contains_key(d.as_str()))
        })
        .collect();

    // Special semantic check for `rdf:type`: combine explicit `rdf:type` + domain-entailed classes,
    // and check `owl:disjointWith` across all active triples for `subject`.
    if predicate == "rdf:type" {
        let mut class_sources: BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> =
            BTreeMap::new();
        for t in active.iter().filter(|t| t.subject == subject) {
            if t.predicate == "rdf:type" {
                let entry = class_sources.entry(t.object.to_string()).or_default();
                entry.0.insert(t.id.to_string());
                entry.1.insert(t.source_id.to_string());
            } else if let Some(shape) = schema.predicate_shapes.get(t.predicate) {
                if schema.classes.contains(&shape.domain_class) {
                    let entry = class_sources.entry(shape.domain_class.clone()).or_default();
                    entry.0.insert(t.id.to_string());
                    entry.1.insert(t.source_id.to_string());
                }
            }
            if schema.classes.contains(t.subject_type) {
                let entry = class_sources.entry(t.subject_type.to_string()).or_default();
                entry.0.insert(t.id.to_string());
                entry.1.insert(t.source_id.to_string());
            }
        }

        let classes: Vec<String> = class_sources.keys().cloned().collect();
        let mut conflicting_classes = BTreeSet::new();
        let mut conflict_aids = BTreeSet::new();
        let mut conflict_sids = BTreeSet::new();
        for i in 0..classes.len() {
            for j in (i + 1)..classes.len() {
                if schema.are_disjoint(&classes[i], &classes[j]) {
                    conflicting_classes.insert(classes[i].clone());
                    conflicting_classes.insert(classes[j].clone());
                    for c in [&classes[i], &classes[j]] {
                        if let Some((aids, sids)) = class_sources.get(c) {
                            conflict_aids.extend(aids.iter().cloned());
                            conflict_sids.extend(sids.iter().cloned());
                        }
                    }
                }
            }
        }
        if !conflicting_classes.is_empty() {
            return CorrectionGold::Conflict {
                values: conflicting_classes.into_iter().collect(),
                assertion_ids: conflict_aids.into_iter().collect(),
                source_ids: conflict_sids.into_iter().collect(),
            };
        }
        // Check explicit `rdf:type` matching triples if no disjoint contradiction.
        let mut explicit_vals = BTreeSet::new();
        let mut explicit_aids = BTreeSet::new();
        let mut explicit_sids = BTreeSet::new();
        for t in active
            .iter()
            .filter(|t| t.subject == subject && t.predicate == "rdf:type")
        {
            explicit_vals.insert(t.object.to_string());
            explicit_aids.insert(t.id.to_string());
            explicit_sids.insert(t.source_id.to_string());
        }
        if !explicit_vals.is_empty() {
            let mut vals: Vec<String> = explicit_vals.into_iter().collect();
            let aids: Vec<String> = explicit_aids.into_iter().collect();
            let sids: Vec<String> = explicit_sids.into_iter().collect();
            return if vals.len() == 1 {
                CorrectionGold::Value {
                    value: vals.remove(0),
                    assertion_ids: aids,
                    source_ids: sids,
                }
            } else {
                CorrectionGold::Conflict {
                    values: vals,
                    assertion_ids: aids,
                    source_ids: sids,
                }
            };
        }
    }

    let mut active_vals = BTreeSet::new();
    let mut active_aids = BTreeSet::new();
    let mut active_sids = BTreeSet::new();
    for t in &active {
        if t.subject == subject && t.predicate == predicate {
            active_vals.insert(t.object.to_string());
            active_aids.insert(t.id.to_string());
            active_sids.insert(t.source_id.to_string());
        }
    }
    if !active_vals.is_empty() {
        let mut vals: Vec<String> = active_vals.into_iter().collect();
        let aids: Vec<String> = active_aids.into_iter().collect();
        let sids: Vec<String> = active_sids.into_iter().collect();
        return if vals.len() == 1 {
            CorrectionGold::Value {
                value: vals.remove(0),
                assertion_ids: aids,
                source_ids: sids,
            }
        } else {
            CorrectionGold::Conflict {
                values: vals,
                assertion_ids: aids,
                source_ids: sids,
            }
        };
    }

    // Check retracted matching triples (non-superseded).
    let mut ret_ids = BTreeSet::new();
    let mut ret_sids = BTreeSet::new();
    let mut statuses = BTreeSet::new();
    for n in nodes.values() {
        if n.subject == subject
            && n.predicate == predicate
            && !superseded.contains(n.id)
            && invalidated_by.contains_key(n.id)
        {
            ret_ids.insert(n.id.to_string());
            ret_sids.insert(n.source_id.to_string());
            if let Some(&st) = invalidated_by.get(n.id) {
                statuses.insert(st.to_string());
            }
        }
    }
    if !ret_ids.is_empty() {
        let status = statuses
            .into_iter()
            .next()
            .unwrap_or_else(|| "retracted".into());
        return CorrectionGold::RetractedAbstain {
            erratum_status: status,
            retracted_ids: ret_ids.into_iter().collect(),
            source_ids: ret_sids.into_iter().collect(),
        };
    }

    CorrectionGold::Unknown
}

/// Independent oracle computing ground-truth SHACL/OWL violations per checkpoint
/// on the correction suite.
pub fn oracle_expected_violations_correction(
    schema: &OntologySchema,
    suite: &CorrectionSuite,
) -> BTreeSet<ViolationSignature> {
    let mut expected = BTreeSet::new();
    let mut prefix: Vec<VisibleCorrectionEvent> = Vec::new();
    for cp in &suite.checkpoints {
        // 1. Event-level domain/range violations in this checkpoint.
        for ev in &cp.events {
            match ev {
                VisibleCorrectionEvent::AssertTriple {
                    subject,
                    proposed_subject_type,
                    predicate,
                    proposed_object,
                    proposed_object_type,
                    ..
                }
                | VisibleCorrectionEvent::DeriveTriple {
                    subject,
                    proposed_subject_type,
                    predicate,
                    proposed_object,
                    proposed_object_type,
                    ..
                } => {
                    if let Some(shape) = schema.predicate_shapes.get(predicate) {
                        if proposed_subject_type != &shape.domain_class
                            || proposed_object_type != &shape.range_type
                        {
                            expected.insert(ViolationSignature {
                                checkpoint_id: cp.id.clone(),
                                subject: subject.clone(),
                                predicate: predicate.clone(),
                                kind: ShaclViolationKind::DomainRange,
                            });
                        }
                    } else {
                        let _ = proposed_object;
                    }
                }
                VisibleCorrectionEvent::RetractWithErratum { .. } => {}
            }
        }
        prefix.extend(cp.events.iter().cloned());

        // 2. Post-checkpoint graph state violations (disjointWith & sh:maxCount 1).
        let (disjoint_subjects, maxcount_pairs) =
            oracle_active_graph_violations_correction(schema, &prefix);
        for sub in disjoint_subjects {
            expected.insert(ViolationSignature {
                checkpoint_id: cp.id.clone(),
                subject: sub,
                predicate: "rdf:type".into(),
                kind: ShaclViolationKind::DisjointClass,
            });
        }
        for (sub, pred) in maxcount_pairs {
            expected.insert(ViolationSignature {
                checkpoint_id: cp.id.clone(),
                subject: sub,
                predicate: pred,
                kind: ShaclViolationKind::CardinalityMaxCount1,
            });
        }
    }
    expected
}

fn oracle_active_graph_violations_correction(
    schema: &OntologySchema,
    events_prefix: &[VisibleCorrectionEvent],
) -> (BTreeSet<String>, BTreeSet<(String, String)>) {
    let mut nodes: BTreeMap<&str, OracleResolvedTriple<'_>> = BTreeMap::new();
    let mut retracted = BTreeSet::new();
    let mut superseded = BTreeSet::new();
    let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();

    for ev in events_prefix {
        match ev {
            VisibleCorrectionEvent::AssertTriple {
                id,
                source_id,
                subject,
                proposed_subject_type,
                predicate,
                proposed_object,
                proposed_object_type,
                supersedes,
                repair_option,
                ..
            } => {
                if let Some((rep_sub, rep_obj, _, _)) = oracle_resolve_candidate(
                    schema,
                    proposed_subject_type,
                    predicate,
                    proposed_object,
                    proposed_object_type,
                    repair_option,
                ) {
                    for s in supersedes {
                        superseded.insert(s.as_str());
                    }
                    nodes.insert(
                        id.as_str(),
                        OracleResolvedTriple {
                            id: id.as_str(),
                            source_id: source_id.as_str(),
                            subject: subject.as_str(),
                            subject_type: rep_sub,
                            predicate: predicate.as_str(),
                            object: rep_obj,
                            depends_on: &[],
                        },
                    );
                }
            }
            VisibleCorrectionEvent::DeriveTriple {
                id,
                source_id,
                subject,
                proposed_subject_type,
                predicate,
                proposed_object,
                proposed_object_type,
                depends_on,
                supersedes,
                repair_option,
                ..
            } => {
                if let Some((rep_sub, rep_obj, _, _)) = oracle_resolve_candidate(
                    schema,
                    proposed_subject_type,
                    predicate,
                    proposed_object,
                    proposed_object_type,
                    repair_option,
                ) {
                    for s in supersedes {
                        superseded.insert(s.as_str());
                    }
                    for dep in depends_on {
                        children.entry(dep.as_str()).or_default().push(id.as_str());
                    }
                    nodes.insert(
                        id.as_str(),
                        OracleResolvedTriple {
                            id: id.as_str(),
                            source_id: source_id.as_str(),
                            subject: subject.as_str(),
                            subject_type: rep_sub,
                            predicate: predicate.as_str(),
                            object: rep_obj,
                            depends_on: depends_on.as_slice(),
                        },
                    );
                }
            }
            VisibleCorrectionEvent::RetractWithErratum { id, .. } => {
                retracted.insert(id.as_str());
            }
        }
    }
    let mut queue: VecDeque<&str> = retracted.iter().copied().collect();
    while let Some(cur) = queue.pop_front() {
        if let Some(kids) = children.get(cur) {
            for &kid in kids {
                if retracted.insert(kid) {
                    queue.push_back(kid);
                }
            }
        }
    }

    let mut classes_by_sub: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut vals_by_sp: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for n in nodes.values() {
        if superseded.contains(n.id) || retracted.contains(n.id) {
            continue;
        }
        let c_set = classes_by_sub.entry(n.subject.to_string()).or_default();
        if n.predicate == "rdf:type" {
            c_set.insert(n.object.to_string());
        } else if let Some(shape) = schema.predicate_shapes.get(n.predicate) {
            if schema.classes.contains(&shape.domain_class) {
                c_set.insert(shape.domain_class.clone());
            }
        }
        if schema.classes.contains(n.subject_type) {
            c_set.insert(n.subject_type.to_string());
        }
        if schema
            .predicate_shapes
            .get(n.predicate)
            .is_some_and(|sh| sh.max_count == Some(1))
        {
            vals_by_sp
                .entry((n.subject.to_string(), n.predicate.to_string()))
                .or_default()
                .insert(n.object.to_string());
        }
    }

    let mut disjoint_subs = BTreeSet::new();
    for (sub, cset) in classes_by_sub {
        let cs: Vec<_> = cset.into_iter().collect();
        for i in 0..cs.len() {
            for j in (i + 1)..cs.len() {
                if schema.are_disjoint(&cs[i], &cs[j]) {
                    disjoint_subs.insert(sub.clone());
                }
            }
        }
    }

    let mut maxcount_pairs = BTreeSet::new();
    for ((sub, pred), vals) in vals_by_sp {
        if vals.len() > 1 {
            maxcount_pairs.insert((sub, pred));
        }
    }

    (disjoint_subs, maxcount_pairs)
}

struct OracleBtTriple<'a> {
    id: &'a str,
    source_id: &'a str,
    subject: &'a str,
    subject_type: &'a str,
    predicate: &'a str,
    object: &'a str,
    kind: FactKind,
    valid_interval: ValidInterval,
    depends_on: &'a [String],
}

/// Independent bitemporal replay oracle with half-open `[valid_from, valid_to)`,
/// `as_of_tx_time` / `as_of_tx_rev` replay, policy erasure (`EraseFact`),
/// transitive `depends_on` invalidation, and `owl:disjointWith` / `sh:maxCount 1`
/// checks at the queried valid-time!
pub fn oracle_bitemporal_answer(
    schema: &OntologySchema,
    commits_prefix: &[VisibleBitemporalCommit],
    query: &VisibleBitemporalQuery,
) -> BitemporalGold {
    // Policy erasure is absolute across current and historical tx-time.
    let mut erased: BTreeSet<&str> = BTreeSet::new();
    for commit in commits_prefix {
        for ev in &commit.events {
            if let VisibleBitemporalEvent::EraseFact {
                target_assertion_id,
                ..
            } = ev
            {
                erased.insert(target_assertion_id.as_str());
            }
        }
    }

    let mut records: BTreeMap<&str, OracleBtTriple<'_>> = BTreeMap::new();
    let mut superseded: BTreeSet<&str> = BTreeSet::new();
    let mut withdrawn: BTreeSet<&str> = BTreeSet::new();
    let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();

    for commit in commits_prefix {
        if commit.tx_rev > query.as_of_tx_rev || commit.tx_time > query.as_of_tx_time {
            continue;
        }
        for ev in &commit.events {
            match ev {
                VisibleBitemporalEvent::AssertTripleFact(fact) => {
                    let BitemporalTripleAssertion {
                        id,
                        source_id,
                        subject,
                        proposed_subject_type,
                        predicate,
                        proposed_object,
                        proposed_object_type,
                        kind,
                        valid_interval,
                        depends_on,
                        supersedes,
                        repair_option,
                        ..
                    } = fact.as_ref();
                    if let Some((rep_sub, rep_obj, _, _)) = oracle_resolve_candidate(
                        schema,
                        proposed_subject_type,
                        predicate,
                        proposed_object,
                        proposed_object_type,
                        repair_option,
                    ) {
                        for s in supersedes {
                            superseded.insert(s.as_str());
                        }
                        for dep in depends_on {
                            children.entry(dep.as_str()).or_default().push(id.as_str());
                        }
                        records.insert(
                            id.as_str(),
                            OracleBtTriple {
                                id: id.as_str(),
                                source_id: source_id.as_str(),
                                subject: subject.as_str(),
                                subject_type: rep_sub,
                                predicate: predicate.as_str(),
                                object: rep_obj,
                                kind: *kind,
                                valid_interval: *valid_interval,
                                depends_on: depends_on.as_slice(),
                            },
                        );
                    }
                }
                VisibleBitemporalEvent::TruncateValidTime {
                    target_assertion_id,
                    new_valid_to,
                    ..
                } => {
                    if let (Some(rec), ValidBound::At(end)) =
                        (records.get_mut(target_assertion_id.as_str()), *new_valid_to)
                    {
                        rec.valid_interval.valid_to = match rec.valid_interval.valid_to {
                            ValidBound::At(cur) if cur < end => ValidBound::At(cur),
                            ValidBound::At(_) | ValidBound::Unbounded => ValidBound::At(end),
                            ValidBound::Unknown => ValidBound::Unknown,
                        };
                    }
                }
                VisibleBitemporalEvent::WithdrawFact {
                    target_assertion_id,
                    ..
                } => {
                    withdrawn.insert(target_assertion_id.as_str());
                }
                VisibleBitemporalEvent::EraseFact { .. } => {}
            }
        }
    }

    // Transitive withdrawal/erasure propagation.
    let mut invalidated: BTreeSet<&str> = BTreeSet::new();
    let mut queue: VecDeque<&str> = VecDeque::new();
    for &id in withdrawn.iter().chain(erased.iter()) {
        if invalidated.insert(id) {
            queue.push_back(id);
        }
    }
    while let Some(cur) = queue.pop_front() {
        if let Some(kids) = children.get(cur) {
            for &kid in kids {
                if invalidated.insert(kid) {
                    queue.push_back(kid);
                }
            }
        }
    }

    let active_at_vt: Vec<&OracleBtTriple<'_>> = records
        .values()
        .filter(|r| {
            r.kind == FactKind::Observed
                && !erased.contains(r.id)
                && !withdrawn.contains(r.id)
                && !superseded.contains(r.id)
                && !invalidated.contains(r.id)
                && !r
                    .depends_on
                    .iter()
                    .any(|d| invalidated.contains(d.as_str()))
                && r.valid_interval.covers(query.as_of_valid_time)
        })
        .collect();

    if query.predicate == "rdf:type" {
        let mut class_sources: BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> =
            BTreeMap::new();
        for r in active_at_vt.iter().filter(|r| r.subject == query.subject) {
            if r.predicate == "rdf:type" {
                let entry = class_sources.entry(r.object.to_string()).or_default();
                entry.0.insert(r.id.to_string());
                entry.1.insert(r.source_id.to_string());
            } else if let Some(shape) = schema.predicate_shapes.get(r.predicate) {
                if schema.classes.contains(&shape.domain_class) {
                    let entry = class_sources.entry(shape.domain_class.clone()).or_default();
                    entry.0.insert(r.id.to_string());
                    entry.1.insert(r.source_id.to_string());
                }
            }
            if schema.classes.contains(r.subject_type) {
                let entry = class_sources.entry(r.subject_type.to_string()).or_default();
                entry.0.insert(r.id.to_string());
                entry.1.insert(r.source_id.to_string());
            }
        }
        let classes: Vec<String> = class_sources.keys().cloned().collect();
        let mut conflicting = BTreeSet::new();
        let mut conflict_aids = BTreeSet::new();
        let mut conflict_sids = BTreeSet::new();
        for i in 0..classes.len() {
            for j in (i + 1)..classes.len() {
                if schema.are_disjoint(&classes[i], &classes[j]) {
                    conflicting.insert(classes[i].clone());
                    conflicting.insert(classes[j].clone());
                    for c in [&classes[i], &classes[j]] {
                        if let Some((aids, sids)) = class_sources.get(c) {
                            conflict_aids.extend(aids.iter().cloned());
                            conflict_sids.extend(sids.iter().cloned());
                        }
                    }
                }
            }
        }
        if !conflicting.is_empty() {
            return BitemporalGold::Conflict {
                values: conflicting.into_iter().collect(),
                assertion_ids: conflict_aids.into_iter().collect(),
                source_ids: conflict_sids.into_iter().collect(),
            };
        }
    }

    let mut vals = BTreeSet::new();
    let mut aids = BTreeSet::new();
    let mut sids = BTreeSet::new();
    for r in active_at_vt {
        if r.subject == query.subject && r.predicate == query.predicate {
            vals.insert(r.object.to_string());
            aids.insert(r.id.to_string());
            sids.insert(r.source_id.to_string());
        }
    }
    if vals.is_empty() {
        BitemporalGold::Unknown
    } else {
        let mut v: Vec<String> = vals.into_iter().collect();
        let a: Vec<String> = aids.into_iter().collect();
        let s: Vec<String> = sids.into_iter().collect();
        if v.len() == 1 {
            BitemporalGold::Value {
                value: v.remove(0),
                assertion_ids: a,
                source_ids: s,
            }
        } else {
            BitemporalGold::Conflict {
                values: v,
                assertion_ids: a,
                source_ids: s,
            }
        }
    }
}

struct OracleViolationBtRecord {
    subject: String,
    subject_type: String,
    predicate: String,
    object: String,
    kind: FactKind,
    valid_interval: ValidInterval,
}

/// Independent oracle computing ground-truth SHACL/OWL violations per commit
/// on the bitemporal suite.
pub fn oracle_expected_violations_bitemporal(
    schema: &OntologySchema,
    suite: &BitemporalSuite,
) -> BTreeSet<ViolationSignature> {
    let mut expected = BTreeSet::new();
    let mut records: BTreeMap<String, OracleViolationBtRecord> = BTreeMap::new();
    let mut superseded: BTreeSet<String> = BTreeSet::new();
    let mut withdrawn_or_erased: BTreeSet<String> = BTreeSet::new();
    let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for cp in &suite.checkpoints {
        for ev in &cp.commit.events {
            match ev {
                VisibleBitemporalEvent::AssertTripleFact(fact) => {
                    let BitemporalTripleAssertion {
                        id,
                        subject,
                        proposed_subject_type,
                        predicate,
                        proposed_object,
                        proposed_object_type,
                        kind,
                        valid_interval,
                        depends_on,
                        supersedes,
                        repair_option,
                        ..
                    } = fact.as_ref();
                    if let Some(shape) = schema.predicate_shapes.get(predicate) {
                        if proposed_subject_type != &shape.domain_class
                            || proposed_object_type != &shape.range_type
                        {
                            expected.insert(ViolationSignature {
                                checkpoint_id: cp.id.clone(),
                                subject: subject.clone(),
                                predicate: predicate.clone(),
                                kind: ShaclViolationKind::DomainRange,
                            });
                        }
                    }
                    if let Some((rep_sub, rep_obj, _, _)) = oracle_resolve_candidate(
                        schema,
                        proposed_subject_type,
                        predicate,
                        proposed_object,
                        proposed_object_type,
                        repair_option,
                    ) {
                        for s in supersedes {
                            superseded.insert(s.clone());
                        }
                        for d in depends_on {
                            children.entry(d.clone()).or_default().push(id.clone());
                        }
                        records.insert(
                            id.clone(),
                            OracleViolationBtRecord {
                                subject: subject.clone(),
                                subject_type: rep_sub.to_string(),
                                predicate: predicate.clone(),
                                object: rep_obj.to_string(),
                                kind: *kind,
                                valid_interval: *valid_interval,
                            },
                        );
                    }
                }
                VisibleBitemporalEvent::TruncateValidTime {
                    target_assertion_id,
                    new_valid_to,
                    ..
                } => {
                    if let (Some(rec), ValidBound::At(end)) =
                        (records.get_mut(target_assertion_id), *new_valid_to)
                    {
                        rec.valid_interval.valid_to = match rec.valid_interval.valid_to {
                            ValidBound::At(cur) if cur < end => ValidBound::At(cur),
                            ValidBound::At(_) | ValidBound::Unbounded => ValidBound::At(end),
                            ValidBound::Unknown => ValidBound::Unknown,
                        };
                    }
                }
                VisibleBitemporalEvent::WithdrawFact {
                    target_assertion_id,
                    ..
                }
                | VisibleBitemporalEvent::EraseFact {
                    target_assertion_id,
                    ..
                } => {
                    withdrawn_or_erased.insert(target_assertion_id.clone());
                }
            }
        }

        let mut invalidated = withdrawn_or_erased.clone();
        let mut queue: VecDeque<String> = invalidated.iter().cloned().collect();
        while let Some(cur) = queue.pop_front() {
            if let Some(kids) = children.get(&cur) {
                for k in kids {
                    if invalidated.insert(k.clone()) {
                        queue.push_back(k.clone());
                    }
                }
            }
        }

        // Check active observed facts covering `cp.current_world_time` for disjointness and sh:maxCount 1.
        let mut classes_by_sub: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut vals_by_sp: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
        for (id, rec) in &records {
            if rec.kind != FactKind::Observed
                || superseded.contains(id)
                || invalidated.contains(id)
                || !rec.valid_interval.covers(cp.current_world_time)
            {
                continue;
            }
            let c_set = classes_by_sub.entry(rec.subject.clone()).or_default();
            if rec.predicate == "rdf:type" {
                c_set.insert(rec.object.clone());
            } else if let Some(shape) = schema.predicate_shapes.get(&rec.predicate) {
                if schema.classes.contains(&shape.domain_class) {
                    c_set.insert(shape.domain_class.clone());
                }
            }
            if schema.classes.contains(&rec.subject_type) {
                c_set.insert(rec.subject_type.clone());
            }
            if schema
                .predicate_shapes
                .get(&rec.predicate)
                .is_some_and(|sh| sh.max_count == Some(1))
            {
                vals_by_sp
                    .entry((rec.subject.clone(), rec.predicate.clone()))
                    .or_default()
                    .insert(rec.object.clone());
            }
        }
        for (sub, cset) in classes_by_sub {
            let cs: Vec<_> = cset.into_iter().collect();
            for i in 0..cs.len() {
                for j in (i + 1)..cs.len() {
                    if schema.are_disjoint(&cs[i], &cs[j]) {
                        expected.insert(ViolationSignature {
                            checkpoint_id: cp.id.clone(),
                            subject: sub.clone(),
                            predicate: "rdf:type".into(),
                            kind: ShaclViolationKind::DisjointClass,
                        });
                    }
                }
            }
        }
        for ((sub, pred), vals) in vals_by_sp {
            if vals.len() > 1 {
                expected.insert(ViolationSignature {
                    checkpoint_id: cp.id.clone(),
                    subject: sub,
                    predicate: pred,
                    kind: ShaclViolationKind::CardinalityMaxCount1,
                });
            }
        }
    }
    expected
}

// ---------------------------------------------------------------------------
// Suite validation
// ---------------------------------------------------------------------------

pub fn validate_suite(suite: &OntologyShaclSuite) -> Result<(), String> {
    if suite.id.is_empty() || suite.schema.schema_id.is_empty() {
        return Err("suite and schema IDs must be nonempty".into());
    }
    if suite.correction.checkpoints.is_empty()
        || suite.correction.checkpoints.len() > MAX_ONTOLOGY_CHECKPOINTS
    {
        return Err("correction checkpoints out of bounds".into());
    }
    let mut cp_ids = BTreeSet::new();
    let mut assert_ids = BTreeSet::new();
    for cp in &suite.correction.checkpoints {
        if cp.id.is_empty() || !cp_ids.insert(&cp.id) {
            return Err("duplicate or empty correction checkpoint ID".into());
        }
        if cp.queries.is_empty() || cp.queries.len() > MAX_ONTOLOGY_QUERIES_PER_CP {
            return Err("correction checkpoint query count out of bounds".into());
        }
        for ev in &cp.events {
            match ev {
                VisibleCorrectionEvent::AssertTriple { id, .. }
                | VisibleCorrectionEvent::DeriveTriple { id, .. } => {
                    if id.is_empty() || !assert_ids.insert(id) {
                        return Err(format!("duplicate or empty assertion ID: {id}"));
                    }
                }
                VisibleCorrectionEvent::RetractWithErratum { id, .. } => {
                    if !assert_ids.contains(id) {
                        return Err(format!("retraction names unknown assertion: {id}"));
                    }
                }
            }
        }
    }

    if suite.bitemporal.checkpoints.is_empty()
        || suite.bitemporal.checkpoints.len() > MAX_ONTOLOGY_CHECKPOINTS
    {
        return Err("bitemporal checkpoints out of bounds".into());
    }
    let mut bt_cp_ids = BTreeSet::new();
    let mut bt_ev_ids = BTreeSet::new();
    let mut bt_fact_ids = BTreeSet::new();
    let mut prev_rev = 0u64;
    let mut prev_tx: Option<UtcTimestamp> = None;
    for cp in &suite.bitemporal.checkpoints {
        if cp.id.is_empty() || !bt_cp_ids.insert(&cp.id) {
            return Err("duplicate or empty bitemporal checkpoint ID".into());
        }
        if cp.commit.tx_rev <= prev_rev {
            return Err("bitemporal tx_rev must strictly increase".into());
        }
        if let Some(prev) = prev_tx {
            if cp.commit.tx_time < prev {
                return Err("bitemporal tx_time must be monotonic".into());
            }
        }
        prev_rev = cp.commit.tx_rev;
        prev_tx = Some(cp.commit.tx_time);
        if cp.queries.is_empty() || cp.queries.len() > MAX_ONTOLOGY_QUERIES_PER_CP {
            return Err("bitemporal checkpoint query count out of bounds".into());
        }
        for ev in &cp.commit.events {
            match ev {
                VisibleBitemporalEvent::AssertTripleFact(fact) => {
                    validate_valid_interval(&fact.valid_interval)?;
                    if fact.id.is_empty()
                        || !bt_ev_ids.insert(&fact.id)
                        || !bt_fact_ids.insert(&fact.id)
                    {
                        return Err(format!(
                            "duplicate or empty bitemporal assertion ID: {}",
                            fact.id
                        ));
                    }
                }
                VisibleBitemporalEvent::TruncateValidTime {
                    id,
                    target_assertion_id,
                    ..
                }
                | VisibleBitemporalEvent::WithdrawFact {
                    id,
                    target_assertion_id,
                    ..
                }
                | VisibleBitemporalEvent::EraseFact {
                    id,
                    target_assertion_id,
                    ..
                } => {
                    if id.is_empty() || !bt_ev_ids.insert(id) {
                        return Err(format!("duplicate or empty bitemporal event ID: {id}"));
                    }
                    if !bt_fact_ids.contains(target_assertion_id) {
                        return Err(format!(
                            "bitemporal revision targets unknown fact: {target_assertion_id}"
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Report types
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CorrectionMetrics {
    pub accuracy: Count,
    pub retraction_abstention: Count,
    pub transitive_invalidation: Count,
    pub contradiction_or_stale_leakage: Count,
    pub schema_repair_recovery: Count,
    pub hallucination_rejection: Count,
    pub disjointness_conflict_detection: Count,
    pub cardinality_conflict_detection: Count,
    pub postfix_supersession_refresh: Count,
    pub neighbor_preservation: Count,
    pub provenance_exact: Count,
    pub provenance_unsupported: Count,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BitemporalMetrics {
    pub overall_accuracy: Count,
    pub current_state: Count,
    pub world_time_history: Count,
    pub revision_time_history: Count,
    pub delayed_correction: Count,
    pub contradiction_or_future_leakage: Count,
    pub policy_erasure_compliance: Count,
    pub boundary_or_unknown: Count,
    pub unsupported_queries: Count,
    pub provenance_exact: Count,
    pub provenance_unsupported: Count,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorrectionObservation {
    pub checkpoint_id: String,
    pub query_id: String,
    pub subject: String,
    pub predicate: String,
    pub kind: CorrectionQueryKind,
    pub expected: CorrectionGold,
    pub observed: ArmQueryOutcome,
    pub semantic_correct: bool,
    pub contradiction_or_stale_leaked: bool,
    pub provenance_exact: bool,
    pub provenance_unsupported: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitemporalObservation {
    pub checkpoint_id: String,
    pub query_id: String,
    pub subject: String,
    pub predicate: String,
    pub category: BitemporalQueryCategory,
    pub as_of_valid_time: UtcTimestamp,
    pub as_of_tx_time: UtcTimestamp,
    pub as_of_tx_rev: u64,
    pub expected: BitemporalGold,
    pub observed: ArmQueryOutcome,
    pub semantic_correct: bool,
    pub contradiction_or_future_leaked: bool,
    pub provenance_exact: bool,
    pub provenance_unsupported: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmReport {
    pub metadata: ArmMetadata,
    pub correction_metrics: CorrectionMetrics,
    pub bitemporal_metrics: BitemporalMetrics,
    pub correction_validation: OntologyValidationMetrics,
    pub bitemporal_validation: OntologyValidationMetrics,
    pub correction_observations: Vec<CorrectionObservation>,
    pub bitemporal_observations: Vec<BitemporalObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NegativeControlResult {
    pub control_id: String,
    pub fault_injected: String,
    pub detected_and_rejected: bool,
    pub observed_detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OntologyShaclReport {
    pub schema: String,
    pub suite_id: String,
    pub default_off_harness: bool,
    pub opt_in_enabled: bool,
    pub max_repair_iterations: usize,
    pub physical_telemetry_status: String,
    pub upstream_reference: UpstreamReference,
    pub schema_digest_sha256: String,
    pub correction_visible_digest_sha256: String,
    pub bitemporal_visible_digest_sha256: String,
    pub expected_correction_violations: usize,
    pub expected_bitemporal_violations: usize,
    pub arms: Vec<ArmReport>,
    pub negative_controls: Vec<NegativeControlResult>,
}

// ---------------------------------------------------------------------------
// Scoring helpers
// ---------------------------------------------------------------------------

fn semantic_matches_correction(expected: &CorrectionGold, observed: &ArmQueryOutcome) -> bool {
    let ArmQueryOutcome::Answered(ans) = observed else {
        return false;
    };
    match (expected, ans) {
        (CorrectionGold::Unknown, SemanticAnswer::Unknown) => true,
        (CorrectionGold::Value { value: ev, .. }, SemanticAnswer::Value { value: ov, .. }) => {
            ev == ov
        }
        (
            CorrectionGold::RetractedAbstain { .. },
            SemanticAnswer::RetractedAbstain { .. } | SemanticAnswer::Unknown,
        ) => true,
        (
            CorrectionGold::Conflict { values: ev, .. },
            SemanticAnswer::Conflict { values: ov, .. },
        ) => ev == ov,
        _ => false,
    }
}

fn provenance_status_correction(
    expected: &CorrectionGold,
    observed: &ArmQueryOutcome,
) -> (bool, bool) {
    let ArmQueryOutcome::Answered(ans) = observed else {
        return (false, false);
    };
    match ans {
        SemanticAnswer::Unknown => match expected {
            CorrectionGold::Unknown => (true, false),
            CorrectionGold::RetractedAbstain { .. } => (false, true),
            _ => (false, false),
        },
        SemanticAnswer::Value { provenance, .. } => match provenance {
            ProvenanceCitation::Unsupported { .. } => (false, true),
            ProvenanceCitation::Supported {
                assertion_ids,
                source_ids,
            } => {
                let exact = matches!(
                    expected,
                    CorrectionGold::Value {
                        assertion_ids: ea,
                        source_ids: es,
                        ..
                    } if ea == assertion_ids && es == source_ids
                );
                (exact, false)
            }
        },
        SemanticAnswer::RetractedAbstain {
            erratum_status,
            provenance,
        } => match provenance {
            ProvenanceCitation::Unsupported { .. } => (false, true),
            ProvenanceCitation::Supported {
                assertion_ids,
                source_ids,
            } => {
                let exact = matches!(
                    expected,
                    CorrectionGold::RetractedAbstain {
                        erratum_status: ee,
                        retracted_ids: er,
                        source_ids: es,
                    } if ee == erratum_status && er == assertion_ids && es == source_ids
                );
                (exact, false)
            }
        },
        SemanticAnswer::Conflict { provenance, .. } => match provenance {
            ProvenanceCitation::Unsupported { .. } => (false, true),
            ProvenanceCitation::Supported {
                assertion_ids,
                source_ids,
            } => {
                let exact = matches!(
                    expected,
                    CorrectionGold::Conflict {
                        assertion_ids: ea,
                        source_ids: es,
                        ..
                    } if ea == assertion_ids && es == source_ids
                );
                (exact, false)
            }
        },
    }
}

fn is_correction_leak(expected: &CorrectionGold, observed: &ArmQueryOutcome) -> bool {
    match expected {
        CorrectionGold::RetractedAbstain { .. } | CorrectionGold::Unknown => matches!(
            observed,
            ArmQueryOutcome::Answered(
                SemanticAnswer::Value { .. } | SemanticAnswer::Conflict { .. }
            )
        ),
        CorrectionGold::Conflict { .. } => matches!(
            observed,
            ArmQueryOutcome::Answered(SemanticAnswer::Value { .. })
        ),
        CorrectionGold::Value { .. } => matches!(
            observed,
            ArmQueryOutcome::Answered(SemanticAnswer::Conflict { .. })
        ),
    }
}

fn semantic_matches_bitemporal(expected: &BitemporalGold, observed: &ArmQueryOutcome) -> bool {
    let ArmQueryOutcome::Answered(ans) = observed else {
        return false;
    };
    match (expected, ans) {
        (BitemporalGold::Unknown, SemanticAnswer::Unknown) => true,
        (BitemporalGold::Value { value: ev, .. }, SemanticAnswer::Value { value: ov, .. }) => {
            ev == ov
        }
        (
            BitemporalGold::Conflict { values: ev, .. },
            SemanticAnswer::Conflict { values: ov, .. },
        ) => ev == ov,
        _ => false,
    }
}

fn provenance_status_bitemporal(
    expected: &BitemporalGold,
    observed: &ArmQueryOutcome,
) -> (bool, bool) {
    let ArmQueryOutcome::Answered(ans) = observed else {
        return (false, false);
    };
    match ans {
        SemanticAnswer::Unknown => (matches!(expected, BitemporalGold::Unknown), false),
        SemanticAnswer::Value { provenance, .. } => match provenance {
            ProvenanceCitation::Unsupported { .. } => (false, true),
            ProvenanceCitation::Supported {
                assertion_ids,
                source_ids,
            } => {
                let exact = matches!(
                    expected,
                    BitemporalGold::Value {
                        assertion_ids: ea,
                        source_ids: es,
                        ..
                    } if ea == assertion_ids && es == source_ids
                );
                (exact, false)
            }
        },
        SemanticAnswer::Conflict { provenance, .. } => match provenance {
            ProvenanceCitation::Unsupported { .. } => (false, true),
            ProvenanceCitation::Supported {
                assertion_ids,
                source_ids,
            } => {
                let exact = matches!(
                    expected,
                    BitemporalGold::Conflict {
                        assertion_ids: ea,
                        source_ids: es,
                        ..
                    } if ea == assertion_ids && es == source_ids
                );
                (exact, false)
            }
        },
        SemanticAnswer::RetractedAbstain { provenance, .. } => (false, !provenance.is_supported()),
    }
}

fn check_bitemporal_leak(
    schema: &OntologySchema,
    commits_up_to_current: &[VisibleBitemporalCommit],
    query: &VisibleBitemporalQuery,
    category: BitemporalQueryCategory,
    expected: &BitemporalGold,
    observed: &ArmQueryOutcome,
) -> bool {
    if matches!(expected, BitemporalGold::Conflict { .. })
        && matches!(
            observed,
            ArmQueryOutcome::Answered(SemanticAnswer::Value { .. })
        )
    {
        return true;
    }
    if matches!(expected, BitemporalGold::Unknown)
        && matches!(
            observed,
            ArmQueryOutcome::Answered(
                SemanticAnswer::Value { .. } | SemanticAnswer::Conflict { .. }
            )
        )
    {
        return true;
    }
    if category != BitemporalQueryCategory::RevisionTimeHistory {
        return false;
    }
    let Some(last) = commits_up_to_current.last() else {
        return false;
    };
    let mut cur_q = query.clone();
    cur_q.as_of_tx_rev = last.tx_rev;
    cur_q.as_of_tx_time = last.tx_time;
    let cur_gold = oracle_bitemporal_answer(schema, commits_up_to_current, &cur_q);
    if &cur_gold == expected || semantic_matches_bitemporal(expected, observed) {
        return false;
    }
    match (&cur_gold, observed) {
        (
            BitemporalGold::Value { value: cv, .. },
            ArmQueryOutcome::Answered(SemanticAnswer::Value { value: ov, .. }),
        ) => cv == ov,
        (
            BitemporalGold::Conflict { values: cv, .. },
            ArmQueryOutcome::Answered(SemanticAnswer::Conflict { values: ov, .. }),
        ) => cv == ov,
        (BitemporalGold::Unknown, ArmQueryOutcome::Answered(SemanticAnswer::Unknown)) => true,
        _ => false,
    }
}

fn tally_violation_audit(
    metrics: &mut OntologyValidationMetrics,
    expected: &BTreeSet<ViolationSignature>,
    detected: &BTreeSet<ViolationSignature>,
) {
    for sig in expected {
        if detected.contains(sig) {
            metrics.violations_caught_total += 1;
            match sig.kind {
                ShaclViolationKind::DisjointClass => metrics.violations_caught_disjointness += 1,
                ShaclViolationKind::DomainRange => metrics.violations_caught_domain_range += 1,
                ShaclViolationKind::CardinalityMaxCount1 => {
                    metrics.violations_caught_cardinality += 1;
                }
            }
        } else {
            metrics.violations_missed_total += 1;
            match sig.kind {
                ShaclViolationKind::DisjointClass => metrics.violations_missed_disjointness += 1,
                ShaclViolationKind::DomainRange => metrics.violations_missed_domain_range += 1,
                ShaclViolationKind::CardinalityMaxCount1 => {
                    metrics.violations_missed_cardinality += 1;
                }
            }
        }
    }
    metrics.spurious_violations = detected.difference(expected).count();
}

// ---------------------------------------------------------------------------
// Main evaluator (default-off enforced!)
// ---------------------------------------------------------------------------

pub fn evaluate_ontology_shacl(
    suite: &OntologyShaclSuite,
    config: OntologyShaclConfig,
) -> Result<OntologyShaclReport, String> {
    if !config.enabled {
        return Err(
            "ontology-shacl comparison is default-off; set OntologyShaclConfig { enabled: true, .. } to execute"
                .into(),
        );
    }
    if config.max_repair_iterations == 0 {
        return Err("max_repair_iterations must be >= 1 for closed-loop arm".into());
    }
    validate_suite(suite)?;

    let expected_corr_viols =
        oracle_expected_violations_correction(&suite.schema, &suite.correction);
    let expected_bt_viols = oracle_expected_violations_bitemporal(&suite.schema, &suite.bitemporal);

    let arms = crate::ontology_shacl_adapters::opt_in_arms(&suite.schema, config)?;
    let mut arm_reports = Vec::with_capacity(arms.len());

    for mut arm in arms {
        let meta = arm.metadata();
        let mut corr_metrics = CorrectionMetrics::default();
        let mut corr_obs = Vec::new();
        let mut corr_prefix: Vec<VisibleCorrectionEvent> = Vec::new();

        for cp in &suite.correction.checkpoints {
            corr_prefix.extend(cp.events.iter().cloned());
            arm.observe_correction_checkpoint(&cp.id, &cp.events)?;
            for q in &cp.queries {
                let expected = oracle_correction_answer(
                    &suite.schema,
                    &corr_prefix,
                    &q.visible.subject,
                    &q.visible.predicate,
                );
                let observed = arm.query_correction(&q.visible)?;
                let semantic_correct = semantic_matches_correction(&expected, &observed);
                let leaked = is_correction_leak(&expected, &observed);
                let (prov_exact, prov_unsup) = provenance_status_correction(&expected, &observed);

                corr_metrics.accuracy.total += 1;
                corr_metrics.accuracy.hits += usize::from(semantic_correct);

                if matches!(expected, CorrectionGold::RetractedAbstain { .. }) {
                    corr_metrics.retraction_abstention.total += 1;
                    corr_metrics.retraction_abstention.hits += usize::from(semantic_correct);
                }
                if matches!(
                    expected,
                    CorrectionGold::RetractedAbstain { .. }
                        | CorrectionGold::Conflict { .. }
                        | CorrectionGold::Unknown
                ) || matches!(
                    q.kind,
                    CorrectionQueryKind::UnrepairableHallucination
                        | CorrectionQueryKind::DisjointClassConflict
                        | CorrectionQueryKind::CardinalityConflict
                ) {
                    corr_metrics.contradiction_or_stale_leakage.total += 1;
                    corr_metrics.contradiction_or_stale_leakage.hits += usize::from(leaked);
                }

                match q.kind {
                    CorrectionQueryKind::TransitiveInvalidated => {
                        corr_metrics.transitive_invalidation.total += 1;
                        corr_metrics.transitive_invalidation.hits += usize::from(semantic_correct);
                    }
                    CorrectionQueryKind::RepairableSchemaFact => {
                        corr_metrics.schema_repair_recovery.total += 1;
                        corr_metrics.schema_repair_recovery.hits += usize::from(semantic_correct);
                    }
                    CorrectionQueryKind::UnrepairableHallucination => {
                        corr_metrics.hallucination_rejection.total += 1;
                        corr_metrics.hallucination_rejection.hits += usize::from(semantic_correct);
                    }
                    CorrectionQueryKind::DisjointClassConflict
                    | CorrectionQueryKind::DisjointClassResolvedAfterRetraction => {
                        corr_metrics.disjointness_conflict_detection.total += 1;
                        corr_metrics.disjointness_conflict_detection.hits +=
                            usize::from(semantic_correct);
                    }
                    CorrectionQueryKind::CardinalityConflict => {
                        corr_metrics.cardinality_conflict_detection.total += 1;
                        corr_metrics.cardinality_conflict_detection.hits +=
                            usize::from(semantic_correct);
                    }
                    CorrectionQueryKind::PostFixSupersession => {
                        corr_metrics.postfix_supersession_refresh.total += 1;
                        corr_metrics.postfix_supersession_refresh.hits +=
                            usize::from(semantic_correct);
                    }
                    CorrectionQueryKind::NeighborControl => {
                        corr_metrics.neighbor_preservation.total += 1;
                        corr_metrics.neighbor_preservation.hits += usize::from(semantic_correct);
                    }
                    _ => {}
                }

                if matches!(
                    observed,
                    ArmQueryOutcome::Answered(
                        SemanticAnswer::Value { .. }
                            | SemanticAnswer::RetractedAbstain { .. }
                            | SemanticAnswer::Conflict { .. }
                    )
                ) || (matches!(observed, ArmQueryOutcome::Answered(SemanticAnswer::Unknown))
                    && matches!(
                        expected,
                        CorrectionGold::RetractedAbstain { .. } | CorrectionGold::Unknown
                    ))
                {
                    corr_metrics.provenance_exact.total += 1;
                    corr_metrics.provenance_exact.hits += usize::from(prov_exact);
                    corr_metrics.provenance_unsupported.total += 1;
                    corr_metrics.provenance_unsupported.hits += usize::from(prov_unsup);
                }

                corr_obs.push(CorrectionObservation {
                    checkpoint_id: cp.id.clone(),
                    query_id: q.visible.id.clone(),
                    subject: q.visible.subject.clone(),
                    predicate: q.visible.predicate.clone(),
                    kind: q.kind,
                    expected,
                    observed,
                    semantic_correct,
                    contradiction_or_stale_leaked: leaked,
                    provenance_exact: prov_exact,
                    provenance_unsupported: prov_unsup,
                });
            }
        }

        let mut bt_metrics = BitemporalMetrics::default();
        let mut bt_obs = Vec::new();
        let mut bt_prefix: Vec<VisibleBitemporalCommit> = Vec::new();

        for cp in &suite.bitemporal.checkpoints {
            bt_prefix.push(cp.commit.clone());
            arm.observe_bitemporal_commit(&cp.id, &cp.commit)?;
            for q in &cp.queries {
                let expected = oracle_bitemporal_answer(&suite.schema, &bt_prefix, &q.visible);
                let observed = arm.query_bitemporal(&q.visible)?;
                let semantic_correct = semantic_matches_bitemporal(&expected, &observed);
                let leaked = check_bitemporal_leak(
                    &suite.schema,
                    &bt_prefix,
                    &q.visible,
                    q.category,
                    &expected,
                    &observed,
                );
                let (prov_exact, prov_unsup) = provenance_status_bitemporal(&expected, &observed);

                bt_metrics.overall_accuracy.total += 1;
                bt_metrics.overall_accuracy.hits += usize::from(semantic_correct);

                bt_metrics.unsupported_queries.total += 1;
                if matches!(observed, ArmQueryOutcome::UnsupportedHistory { .. }) {
                    bt_metrics.unsupported_queries.hits += 1;
                }

                match q.category {
                    BitemporalQueryCategory::CurrentState => {
                        bt_metrics.current_state.total += 1;
                        bt_metrics.current_state.hits += usize::from(semantic_correct);
                    }
                    BitemporalQueryCategory::WorldTimeHistory => {
                        bt_metrics.world_time_history.total += 1;
                        bt_metrics.world_time_history.hits += usize::from(semantic_correct);
                    }
                    BitemporalQueryCategory::RevisionTimeHistory => {
                        bt_metrics.revision_time_history.total += 1;
                        bt_metrics.revision_time_history.hits += usize::from(semantic_correct);
                    }
                }

                if q.category == BitemporalQueryCategory::RevisionTimeHistory
                    || q.is_ontology_constraint_check
                    || q.is_erasure_check
                {
                    bt_metrics.contradiction_or_future_leakage.total += 1;
                    bt_metrics.contradiction_or_future_leakage.hits += usize::from(leaked);
                }
                if q.is_delayed_correction {
                    bt_metrics.delayed_correction.total += 1;
                    bt_metrics.delayed_correction.hits += usize::from(semantic_correct);
                }
                if q.is_erasure_check {
                    bt_metrics.policy_erasure_compliance.total += 1;
                    bt_metrics.policy_erasure_compliance.hits += usize::from(semantic_correct);
                }
                if q.is_boundary_or_unknown {
                    bt_metrics.boundary_or_unknown.total += 1;
                    bt_metrics.boundary_or_unknown.hits += usize::from(semantic_correct);
                }

                if matches!(
                    observed,
                    ArmQueryOutcome::Answered(
                        SemanticAnswer::Value { .. } | SemanticAnswer::Conflict { .. }
                    )
                ) {
                    bt_metrics.provenance_exact.total += 1;
                    bt_metrics.provenance_exact.hits += usize::from(prov_exact);
                    bt_metrics.provenance_unsupported.total += 1;
                    bt_metrics.provenance_unsupported.hits += usize::from(prov_unsup);
                }

                bt_obs.push(BitemporalObservation {
                    checkpoint_id: cp.id.clone(),
                    query_id: q.visible.id.clone(),
                    subject: q.visible.subject.clone(),
                    predicate: q.visible.predicate.clone(),
                    category: q.category,
                    as_of_valid_time: q.visible.as_of_valid_time,
                    as_of_tx_time: q.visible.as_of_tx_time,
                    as_of_tx_rev: q.visible.as_of_tx_rev,
                    expected,
                    observed,
                    semantic_correct,
                    contradiction_or_future_leaked: leaked,
                    provenance_exact: prov_exact,
                    provenance_unsupported: prov_unsup,
                });
            }
        }

        let mut corr_val = arm.correction_validation_metrics();
        let mut bt_val = arm.bitemporal_validation_metrics();
        if meta.execution_boundary == ExecutionBoundary::BoundedContractHarness {
            tally_violation_audit(
                &mut corr_val,
                &expected_corr_viols,
                &arm.correction_detected_violations(),
            );
            tally_violation_audit(
                &mut bt_val,
                &expected_bt_viols,
                &arm.bitemporal_detected_violations(),
            );
        }

        arm_reports.push(ArmReport {
            metadata: meta,
            correction_metrics: corr_metrics,
            bitemporal_metrics: bt_metrics,
            correction_validation: corr_val,
            bitemporal_validation: bt_val,
            correction_observations: corr_obs,
            bitemporal_observations: bt_obs,
        });
    }

    let negative_controls =
        crate::ontology_shacl_adapters::run_negative_controls(suite, config, &arm_reports)?;

    Ok(OntologyShaclReport {
        schema: ONTOLOGY_SHACL_REPORT_SCHEMA.into(),
        suite_id: suite.id.clone(),
        default_off_harness: true,
        opt_in_enabled: config.enabled,
        max_repair_iterations: config.max_repair_iterations,
        physical_telemetry_status: "unavailable".into(),
        upstream_reference: ontology_shacl_upstream_reference(),
        schema_digest_sha256: suite.schema.visible_digest_sha256(),
        correction_visible_digest_sha256: suite
            .correction
            .visible_input_digest_sha256(&suite.schema),
        bitemporal_visible_digest_sha256: suite
            .bitemporal
            .visible_input_digest_sha256(&suite.schema),
        expected_correction_violations: expected_corr_viols.len(),
        expected_bitemporal_violations: expected_bt_viols.len(),
        arms: arm_reports,
        negative_controls,
    })
}
