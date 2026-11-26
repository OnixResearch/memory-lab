//! Pure deterministic domain, BFO SNAP/SPAN continuant/occurrent model,
//! NeurOWL-style ontology bridge-axiom abduction, independent replay oracles,
//! premise-linked retraction accounting, and negative-control verifier for
//! OnixResearch/memory-lab#24 (`arXiv:2607.15776`, default-off).
//!
//! Strictly `#![forbid(unsafe_code)]`, zero external crates, zero filesystem,
//! clock, env, or network I/O, zero global mutable state, and zero float
//! `.max()`/`.min()` calls.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::bitemporal::{FactKind, UtcTimestamp, ValidBound, ValidInterval};
use crate::sha256::sha256_hex;
use crate::Count;

pub const NEUROWL_BFO_SUITE_ID: &str = "neurowl-bfo-abduction-comparison-v1";
pub const NEUROWL_BFO_INPUTS_SCHEMA: &str = "memory-lab.neurowl-bfo-inputs.v1";
pub const NEUROWL_BFO_REPORT_SCHEMA: &str = "memory-lab.neurowl-bfo-report.v1";

pub const NEUROWL_PAPER_ID: &str = "arXiv:2607.15776";
pub const NEUROWL_PAPER_URL: &str = "https://arxiv.org/abs/2607.15776";
pub const BFO_FRAMEWORK_LABEL: &str = "BFO SNAP/SPAN (continuant vs. occurrent)";
pub const NEUROWL_BFO_DEFAULT_MAX_HOPS: usize = 3;

pub const MAX_NEUROWL_CHECKPOINTS: usize = 32;
pub const MAX_NEUROWL_QUERIES_PER_CP: usize = 64;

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

/// Default-off configuration for NeurOWL ontology abduction + BFO SNAP/SPAN benchmark (#24).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeurowlBfoConfig {
    /// Must be explicitly set `true` to execute the benchmark or build arms.
    pub enabled: bool,
    /// Maximum transitive reasoning / abduction cascade depth.
    pub max_abduction_hops: usize,
}

impl Default for NeurowlBfoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_abduction_hops: NEUROWL_BFO_DEFAULT_MAX_HOPS,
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
    pub bfo_framework: String,
    pub claim_status: String,
    pub non_gating_upstream_claims: bool,
    pub scope_note: String,
}

pub fn neurowl_bfo_upstream_reference() -> UpstreamReference {
    UpstreamReference {
        paper_id: NEUROWL_PAPER_ID.into(),
        paper_url: NEUROWL_PAPER_URL.into(),
        bfo_framework: BFO_FRAMEWORK_LABEL.into(),
        claim_status: "unverified_non_gating".into(),
        non_gating_upstream_claims: true,
        scope_note: "Related-work proposal only beside #12; pure-Rust deterministic BFO SNAP/SPAN separation and premise-tracked ontology abduction harness without external LLM calls or copied upstream code".into(),
    }
}

// ---------------------------------------------------------------------------
// BFO SNAP/SPAN categories & ontology / abduction specification
// ---------------------------------------------------------------------------

/// BFO top-level dichotomy:
/// - `Continuant` (SNAP): enduring entity whose states vary across valid-time intervals.
/// - `Occurrent` (SPAN): time-indexed process/event; historical record is immutable
///   (cannot be silently overwritten, only annotated or retracted with audit lineage).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BfoCategory {
    Continuant,
    Occurrent,
}

impl BfoCategory {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Continuant => "continuant",
            Self::Occurrent => "occurrent",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TriplePattern {
    pub subject: String,
    pub predicate: String,
    pub object: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeductiveRule {
    pub rule_id: String,
    pub premises: Vec<TriplePattern>,
    pub conclusion: TriplePattern,
    pub target_category: BfoCategory,
}

/// Candidate bridge axiom proposed to fill an incomplete ontology gap.
/// Abducing `consequent` requires ALL `antecedent_premises` to hold concurrently,
/// BFO category consistency (`target_category` matches subject's BFO category and
/// does not overwrite an immutable `Occurrent`), and zero `owl:disjointWith` clash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateBridgeAxiom {
    pub bridge_id: String,
    pub antecedent_premises: Vec<TriplePattern>,
    pub consequent: TriplePattern,
    pub target_category: BfoCategory,
    pub allows_occurrent_overwrite: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BfoOntologySpec {
    pub spec_id: String,
    pub entity_categories: BTreeMap<String, BfoCategory>,
    pub disjoint_value_pairs: BTreeSet<(String, String)>,
    pub deductive_rules: Vec<DeductiveRule>,
    pub candidate_bridges: Vec<CandidateBridgeAxiom>,
}

impl BfoOntologySpec {
    pub fn canonical_disjoint_pair(a: &str, b: &str) -> (String, String) {
        if a <= b {
            (a.to_string(), b.to_string())
        } else {
            (b.to_string(), a.to_string())
        }
    }

    pub fn values_disjoint(&self, a: &str, b: &str) -> bool {
        if a == b {
            return false;
        }
        self.disjoint_value_pairs
            .contains(&Self::canonical_disjoint_pair(a, b))
    }

    pub fn category_of(&self, subject: &str) -> Option<BfoCategory> {
        self.entity_categories.get(subject).copied()
    }

    pub fn visible_digest_sha256(&self) -> String {
        let mut buf = format!("bfo_ont_v1|{}|", self.spec_id);
        for (ent, cat) in &self.entity_categories {
            buf.push_str(&format!("E:{ent}:{};", cat.as_str()));
        }
        for (a, b) in &self.disjoint_value_pairs {
            buf.push_str(&format!("DJ:{a}:{b};"));
        }
        for r in &self.deductive_rules {
            let ps: Vec<String> = r
                .premises
                .iter()
                .map(|p| format!("{}/{}/{}", p.subject, p.predicate, p.object))
                .collect();
            buf.push_str(&format!(
                "DR:{}:[{}]->{}/{}/{}:{};",
                r.rule_id,
                ps.join(","),
                r.conclusion.subject,
                r.conclusion.predicate,
                r.conclusion.object,
                r.target_category.as_str()
            ));
        }
        for b in &self.candidate_bridges {
            let ps: Vec<String> = b
                .antecedent_premises
                .iter()
                .map(|p| format!("{}/{}/{}", p.subject, p.predicate, p.object))
                .collect();
            buf.push_str(&format!(
                "CB:{}:[{}]->{}/{}/{}:{}:{};",
                b.bridge_id,
                ps.join(","),
                b.consequent.subject,
                b.consequent.predicate,
                b.consequent.object,
                b.target_category.as_str(),
                b.allows_occurrent_overwrite
            ));
        }
        sha256_hex(buf.as_bytes())
    }
}

// ---------------------------------------------------------------------------
// Provenance and semantic answer vocabulary
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProvenanceCitation {
    Supported {
        assertion_ids: Vec<String>,
        source_ids: Vec<String>,
        abduced_axiom_ids: Vec<String>,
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
// Visible suite A: Abduction, premise retraction, and BFO SNAP/SPAN separation
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisibleAbductionEvent {
    AssertFact {
        id: String,
        source_id: String,
        subject: String,
        category: BfoCategory,
        predicate: String,
        object: String,
        supersedes: Vec<String>,
        token_count: usize,
    },
    DeriveConclusion {
        id: String,
        source_id: String,
        subject: String,
        category: BfoCategory,
        predicate: String,
        object: String,
        depends_on_assertions: Vec<String>,
        depends_on_bridges: Vec<String>,
        supersedes: Vec<String>,
        token_count: usize,
    },
    RetractWithErratum {
        id: String,
        target_assertion_id: String,
        reason: String,
        erratum_status: String,
        token_count: usize,
    },
    /// Non-destructive audit-lineage annotation attached to an immutable Occurrent.
    AnnotateOccurrent {
        id: String,
        source_id: String,
        target_assertion_id: String,
        audit_note: String,
        token_count: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibleAbductionQuery {
    pub id: String,
    pub subject: String,
    pub predicate: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbductionQueryKind {
    BaseContinuant,
    BaseOccurrentImmutable,
    DeductiveTboxInference,
    AbducedBridgeInference,
    DownstreamFromAbduction,
    RetractedAbductionBySupersession,
    RetractedDownstreamBySupersession,
    RetractedAbductionByPremiseDenial,
    RetractedDownstreamByPremiseDenial,
    ReabducedAfterFreshPremise,
    UnsoundAbductionRejected,
    OccurrentOverwriteBlocked,
    NeighborPreserved,
}

impl AbductionQueryKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::BaseContinuant => "base_continuant",
            Self::BaseOccurrentImmutable => "base_occurrent_immutable",
            Self::DeductiveTboxInference => "deductive_tbox_inference",
            Self::AbducedBridgeInference => "abduced_bridge_inference",
            Self::DownstreamFromAbduction => "downstream_from_abduction",
            Self::RetractedAbductionBySupersession => "retracted_abduction_by_supersession",
            Self::RetractedDownstreamBySupersession => "retracted_downstream_by_supersession",
            Self::RetractedAbductionByPremiseDenial => "retracted_abduction_by_premise_denial",
            Self::RetractedDownstreamByPremiseDenial => "retracted_downstream_by_premise_denial",
            Self::ReabducedAfterFreshPremise => "reabduced_after_fresh_premise",
            Self::UnsoundAbductionRejected => "unsound_abduction_rejected",
            Self::OccurrentOverwriteBlocked => "occurrent_overwrite_blocked",
            Self::NeighborPreserved => "neighbor_preserved",
        }
    }

    pub const fn expects_active_abduction(&self) -> bool {
        matches!(
            self,
            Self::AbducedBridgeInference
                | Self::DownstreamFromAbduction
                | Self::ReabducedAfterFreshPremise
        )
    }

    pub const fn expects_retracted_abduction(&self) -> bool {
        matches!(
            self,
            Self::RetractedAbductionBySupersession
                | Self::RetractedDownstreamBySupersession
                | Self::RetractedAbductionByPremiseDenial
                | Self::RetractedDownstreamByPremiseDenial
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbductionQuerySpec {
    pub visible: VisibleAbductionQuery,
    pub kind: AbductionQueryKind,
    /// Evaluator-owned hidden label; NEVER exposed to candidate arms.
    pub hidden_label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbductionCheckpoint {
    pub id: String,
    pub events: Vec<VisibleAbductionEvent>,
    pub queries: Vec<AbductionQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbductionCorrectionSuite {
    pub id: String,
    pub checkpoints: Vec<AbductionCheckpoint>,
}

impl AbductionCorrectionSuite {
    /// Canonical SHA-256 digest of ONLY adapter-visible inputs.
    pub fn visible_input_digest_sha256(&self, ontology: &BfoOntologySpec) -> String {
        let mut buf = format!(
            "neurowl_corr_v1|{}|{}|",
            self.id,
            ontology.visible_digest_sha256()
        );
        for cp in &self.checkpoints {
            buf.push_str(&cp.id);
            buf.push('|');
            for ev in &cp.events {
                match ev {
                    VisibleAbductionEvent::AssertFact {
                        id,
                        source_id,
                        subject,
                        category,
                        predicate,
                        object,
                        supersedes,
                        token_count,
                    } => {
                        buf.push_str(&format!(
                            "AF:{id}:{source_id}:{subject}:{}:{predicate}:{object}:{}:{token_count};",
                            category.as_str(),
                            supersedes.join(",")
                        ));
                    }
                    VisibleAbductionEvent::DeriveConclusion {
                        id,
                        source_id,
                        subject,
                        category,
                        predicate,
                        object,
                        depends_on_assertions,
                        depends_on_bridges,
                        supersedes,
                        token_count,
                    } => {
                        buf.push_str(&format!(
                            "DC:{id}:{source_id}:{subject}:{}:{predicate}:{object}:{}:{}:{}:{token_count};",
                            category.as_str(),
                            depends_on_assertions.join(","),
                            depends_on_bridges.join(","),
                            supersedes.join(",")
                        ));
                    }
                    VisibleAbductionEvent::RetractWithErratum {
                        id,
                        target_assertion_id,
                        reason,
                        erratum_status,
                        token_count,
                    } => {
                        buf.push_str(&format!(
                            "RE:{id}:{target_assertion_id}:{reason}:{erratum_status}:{token_count};"
                        ));
                    }
                    VisibleAbductionEvent::AnnotateOccurrent {
                        id,
                        source_id,
                        target_assertion_id,
                        audit_note,
                        token_count,
                    } => {
                        buf.push_str(&format!(
                            "AO:{id}:{source_id}:{target_assertion_id}:{audit_note}:{token_count};"
                        ));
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
// Visible suite B: Bitemporal delayed-evidence revision (#12)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BfoBitemporalAssertion {
    pub id: String,
    pub source_id: String,
    pub subject: String,
    pub category: BfoCategory,
    pub predicate: String,
    pub object: String,
    pub kind: FactKind,
    pub valid_interval: ValidInterval,
    pub depends_on_assertions: Vec<String>,
    pub depends_on_bridges: Vec<String>,
    pub supersedes: Vec<String>,
    pub token_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisibleBfoBitemporalEvent {
    AssertBitemporalFact(Box<BfoBitemporalAssertion>),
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
pub struct VisibleBfoBitemporalCommit {
    pub tx_rev: u64,
    pub tx_time: UtcTimestamp,
    pub events: Vec<VisibleBfoBitemporalEvent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibleBfoBitemporalQuery {
    pub id: String,
    pub subject: String,
    pub predicate: String,
    pub as_of_valid_time: UtcTimestamp,
    pub as_of_tx_time: UtcTimestamp,
    pub as_of_tx_rev: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BfoBitemporalQueryCategory {
    CurrentState,
    WorldTimeHistory,
    RevisionTimeHistory,
}

impl BfoBitemporalQueryCategory {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::CurrentState => "current_state",
            Self::WorldTimeHistory => "world_time_history",
            Self::RevisionTimeHistory => "revision_time_history",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BfoBitemporalQuerySpec {
    pub visible: VisibleBfoBitemporalQuery,
    pub category: BfoBitemporalQueryCategory,
    pub is_delayed_revision: bool,
    pub is_erasure_check: bool,
    pub is_occurrent_immutability_check: bool,
    pub expects_active_abduction: bool,
    pub expects_retracted_abduction: bool,
    /// Evaluator-owned hidden label; NEVER exposed to candidate arms.
    pub hidden_label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BfoBitemporalCheckpoint {
    pub id: String,
    pub commit: VisibleBfoBitemporalCommit,
    pub current_world_time: UtcTimestamp,
    pub queries: Vec<BfoBitemporalQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BfoBitemporalSuite {
    pub id: String,
    pub checkpoints: Vec<BfoBitemporalCheckpoint>,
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

impl BfoBitemporalSuite {
    /// Canonical SHA-256 digest of ONLY adapter-visible inputs.
    pub fn visible_input_digest_sha256(&self, ontology: &BfoOntologySpec) -> String {
        let mut buf = format!(
            "neurowl_bt_v1|{}|{}|",
            self.id,
            ontology.visible_digest_sha256()
        );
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
                    VisibleBfoBitemporalEvent::AssertBitemporalFact(fact) => {
                        let BfoBitemporalAssertion {
                            id,
                            source_id,
                            subject,
                            category,
                            predicate,
                            object,
                            kind,
                            valid_interval,
                            depends_on_assertions,
                            depends_on_bridges,
                            supersedes,
                            token_count,
                        } = fact.as_ref();
                        buf.push_str(&format!(
                            "AB:{id}:{source_id}:{subject}:{}:{predicate}:{object}:{}:{}:{}:{}:{}:{}:{token_count};",
                            category.as_str(),
                            kind.as_str(),
                            valid_bound_label(valid_interval.valid_from),
                            valid_bound_label(valid_interval.valid_to),
                            depends_on_assertions.join(","),
                            depends_on_bridges.join(","),
                            supersedes.join(",")
                        ));
                    }
                    VisibleBfoBitemporalEvent::TruncateValidTime {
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
                    VisibleBfoBitemporalEvent::WithdrawFact {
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
                    VisibleBfoBitemporalEvent::EraseFact {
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
pub struct NeurowlBfoSuite {
    pub id: String,
    pub ontology: BfoOntologySpec,
    pub correction: AbductionCorrectionSuite,
    pub bitemporal: BfoBitemporalSuite,
}

impl NeurowlBfoSuite {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.is_empty() || self.ontology.spec_id.is_empty() {
            return Err("suite and ontology spec IDs must be nonempty".into());
        }
        if self.correction.checkpoints.is_empty()
            || self.correction.checkpoints.len() > MAX_NEUROWL_CHECKPOINTS
        {
            return Err("correction checkpoints out of bounds".into());
        }
        if self.bitemporal.checkpoints.is_empty()
            || self.bitemporal.checkpoints.len() > MAX_NEUROWL_CHECKPOINTS
        {
            return Err("bitemporal checkpoints out of bounds".into());
        }

        let mut corr_ids = BTreeSet::new();
        for cp in &self.correction.checkpoints {
            if cp.id.is_empty()
                || cp.queries.is_empty()
                || cp.queries.len() > MAX_NEUROWL_QUERIES_PER_CP
            {
                return Err(format!("invalid correction checkpoint {}", cp.id));
            }
            for ev in &cp.events {
                let id = match ev {
                    VisibleAbductionEvent::AssertFact { id, .. }
                    | VisibleAbductionEvent::DeriveConclusion { id, .. }
                    | VisibleAbductionEvent::RetractWithErratum { id, .. }
                    | VisibleAbductionEvent::AnnotateOccurrent { id, .. } => id,
                };
                if id.is_empty() || !corr_ids.insert(id.clone()) {
                    return Err(format!("duplicate/empty correction event id: {id}"));
                }
            }
        }

        let mut bt_ids = BTreeSet::new();
        let mut prev_rev = 0u64;
        for cp in &self.bitemporal.checkpoints {
            if cp.id.is_empty()
                || cp.queries.is_empty()
                || cp.queries.len() > MAX_NEUROWL_QUERIES_PER_CP
            {
                return Err(format!("invalid bitemporal checkpoint {}", cp.id));
            }
            if cp.commit.tx_rev <= prev_rev {
                return Err("bitemporal tx_rev must strictly increase".into());
            }
            prev_rev = cp.commit.tx_rev;
            for ev in &cp.commit.events {
                match ev {
                    VisibleBfoBitemporalEvent::AssertBitemporalFact(fact) => {
                        if fact.id.is_empty() || !bt_ids.insert(fact.id.clone()) {
                            return Err(format!("duplicate/empty bitemporal id: {}", fact.id));
                        }
                        validate_valid_interval(&fact.valid_interval)?;
                    }
                    VisibleBfoBitemporalEvent::TruncateValidTime { id, .. }
                    | VisibleBfoBitemporalEvent::WithdrawFact { id, .. }
                    | VisibleBfoBitemporalEvent::EraseFact { id, .. } => {
                        if id.is_empty() || !bt_ids.insert(id.clone()) {
                            return Err(format!("duplicate/empty bitemporal id: {id}"));
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Independent Replay Oracles (completely independent of candidate arms)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AbductionGold {
    Unknown,
    Value {
        value: String,
        assertion_ids: Vec<String>,
        source_ids: Vec<String>,
        abduced_axiom_ids: Vec<String>,
    },
    RetractedAbstain {
        erratum_status: String,
        assertion_ids: Vec<String>,
        source_ids: Vec<String>,
        abduced_axiom_ids: Vec<String>,
    },
    Conflict {
        values: Vec<String>,
        assertion_ids: Vec<String>,
        source_ids: Vec<String>,
        abduced_axiom_ids: Vec<String>,
    },
}

#[derive(Clone, Debug)]
struct OracleFact<'a> {
    id: &'a str,
    source_id: &'a str,
    subject: &'a str,
    category: BfoCategory,
    predicate: &'a str,
    object: &'a str,
    depends_on_assertions: &'a [String],
    depends_on_bridges: &'a [String],
    active: bool,
    retracted_erratum: Option<&'a str>,
}

#[derive(Clone, Debug)]
struct OracleActiveTriple {
    id: String,
    source_id: String,
    subject: String,
    predicate: String,
    object: String,
    abduced_axiom_ids: Vec<String>,
}

fn oracle_check_premise_match<'a>(
    active: &'a [OracleActiveTriple],
    premise: &TriplePattern,
) -> Option<&'a OracleActiveTriple> {
    active.iter().find(|t| {
        t.subject == premise.subject
            && t.predicate == premise.predicate
            && t.object == premise.object
    })
}

fn oracle_bridge_is_consistent(
    ontology: &BfoOntologySpec,
    active: &[OracleActiveTriple],
    bridge: &CandidateBridgeAxiom,
) -> bool {
    // Check BFO subject category match.
    if let Some(cat) = ontology.category_of(&bridge.consequent.subject) {
        if cat != bridge.target_category {
            return false;
        }
    }
    // Immutable Occurrents cannot be overwritten by abducted bridge axioms unless explicitly non-conflicting & allowed.
    if bridge.target_category == BfoCategory::Occurrent && !bridge.allows_occurrent_overwrite {
        let already_exists = active.iter().any(|t| {
            t.subject == bridge.consequent.subject && t.predicate == bridge.consequent.predicate
        });
        if already_exists {
            return false;
        }
    }
    // Check owl:disjointWith value consistency on the target subject.
    for t in active {
        if t.subject == bridge.consequent.subject
            && ontology.values_disjoint(&t.object, &bridge.consequent.object)
        {
            return false;
        }
    }
    true
}

/// Independent prefix-replay oracle for the NeurOWL abduction + BFO SNAP/SPAN
/// correction suite. Recomputes active facts, deductive TBox rules, sound bridge
/// abductions, and premise-linked retraction cascades from scratch on `prefix_events`.
pub fn oracle_abduction_correction_answer(
    ontology: &BfoOntologySpec,
    prefix_events: &[VisibleAbductionEvent],
    query: &VisibleAbductionQuery,
) -> AbductionGold {
    let mut facts: BTreeMap<&str, OracleFact<'_>> = BTreeMap::new();
    let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut retracted_bridge_errata: BTreeMap<String, (&str, BTreeSet<String>, BTreeSet<String>)> =
        BTreeMap::new();
    let mut ever_abduced_bridges: BTreeSet<String> = BTreeSet::new();

    for ev in prefix_events {
        match ev {
            VisibleAbductionEvent::AssertFact {
                id,
                source_id,
                subject,
                category,
                predicate,
                object,
                supersedes,
                ..
            } => {
                // BFO SNAP/SPAN immutability: Occurrents cannot be silently superseded.
                if *category == BfoCategory::Continuant {
                    for s in supersedes {
                        if let Some(prev) = facts.get_mut(s.as_str()) {
                            if prev.category == BfoCategory::Continuant {
                                prev.active = false;
                            }
                        }
                    }
                } else {
                    // Check if any target being superseded is an Occurrent -> block silent overwrite!
                    let blocks_occurrent = supersedes.iter().any(|s| {
                        facts
                            .get(s.as_str())
                            .is_some_and(|p| p.category == BfoCategory::Occurrent && p.active)
                    });
                    if blocks_occurrent {
                        continue;
                    }
                }

                facts.insert(
                    id.as_str(),
                    OracleFact {
                        id: id.as_str(),
                        source_id: source_id.as_str(),
                        subject: subject.as_str(),
                        category: *category,
                        predicate: predicate.as_str(),
                        object: object.as_str(),
                        depends_on_assertions: &[],
                        depends_on_bridges: &[],
                        active: true,
                        retracted_erratum: None,
                    },
                );
            }
            VisibleAbductionEvent::DeriveConclusion {
                id,
                source_id,
                subject,
                category,
                predicate,
                object,
                depends_on_assertions,
                depends_on_bridges,
                supersedes,
                ..
            } => {
                if *category == BfoCategory::Continuant {
                    for s in supersedes {
                        if let Some(prev) = facts.get_mut(s.as_str()) {
                            if prev.category == BfoCategory::Continuant {
                                prev.active = false;
                            }
                        }
                    }
                }
                for dep in depends_on_assertions {
                    children.entry(dep.as_str()).or_default().push(id.as_str());
                }
                facts.insert(
                    id.as_str(),
                    OracleFact {
                        id: id.as_str(),
                        source_id: source_id.as_str(),
                        subject: subject.as_str(),
                        category: *category,
                        predicate: predicate.as_str(),
                        object: object.as_str(),
                        depends_on_assertions: depends_on_assertions.as_slice(),
                        depends_on_bridges: depends_on_bridges.as_slice(),
                        active: true,
                        retracted_erratum: None,
                    },
                );
            }
            VisibleAbductionEvent::RetractWithErratum {
                target_assertion_id,
                erratum_status,
                ..
            } => {
                let mut queue = VecDeque::new();
                let mut seen = BTreeSet::new();
                if seen.insert(target_assertion_id.as_str()) {
                    queue.push_back(target_assertion_id.as_str());
                }
                while let Some(cur) = queue.pop_front() {
                    if let Some(f) = facts.get_mut(cur) {
                        f.active = false;
                        f.retracted_erratum = Some(erratum_status.as_str());
                    }
                    if let Some(kids) = children.get(cur) {
                        for &kid in kids {
                            if seen.insert(kid) {
                                queue.push_back(kid);
                            }
                        }
                    }
                }
            }
            VisibleAbductionEvent::AnnotateOccurrent { .. } => {
                // Audit annotation does not mutate or overwrite the immutable occurrent fact.
            }
        }

        // Snapshot bridge abductions that were active at earlier steps so a later premise denial
        // via RetractWithErratum knows which bridge lost a retracted premise.
        let base_active: Vec<OracleActiveTriple> = facts
            .values()
            .filter(|f| f.active && f.depends_on_bridges.is_empty())
            .map(|f| OracleActiveTriple {
                id: f.id.to_string(),
                source_id: f.source_id.to_string(),
                subject: f.subject.to_string(),
                predicate: f.predicate.to_string(),
                object: f.object.to_string(),
                abduced_axiom_ids: Vec::new(),
            })
            .collect();
        for b in &ontology.candidate_bridges {
            let all_ok = b
                .antecedent_premises
                .iter()
                .all(|p| oracle_check_premise_match(&base_active, p).is_some());
            if all_ok && oracle_bridge_is_consistent(ontology, &base_active, b) {
                ever_abduced_bridges.insert(b.bridge_id.clone());
                retracted_bridge_errata.remove(&b.bridge_id);
            } else if ever_abduced_bridges.contains(&b.bridge_id) {
                // Check if any antecedent premise was explicitly retracted with erratum.
                for p in &b.antecedent_premises {
                    if let Some(rf) = facts.values().find(|f| {
                        !f.active
                            && f.retracted_erratum.is_some()
                            && f.subject == p.subject
                            && f.predicate == p.predicate
                            && f.object == p.object
                    }) {
                        let entry = retracted_bridge_errata
                            .entry(b.bridge_id.clone())
                            .or_insert_with(|| {
                                (
                                    rf.retracted_erratum.unwrap_or("retracted"),
                                    BTreeSet::new(),
                                    BTreeSet::new(),
                                )
                            });
                        entry.1.insert(rf.id.to_string());
                        entry.2.insert(rf.source_id.to_string());
                    }
                }
            }
        }
    }

    // Build active base triples (non-bridge-dependent assertions whose assertion dependencies are active).
    let mut active_triples: Vec<OracleActiveTriple> = Vec::new();
    for f in facts.values() {
        if f.active
            && f.depends_on_bridges.is_empty()
            && f.depends_on_assertions
                .iter()
                .all(|d| facts.get(d.as_str()).is_some_and(|df| df.active))
        {
            active_triples.push(OracleActiveTriple {
                id: f.id.to_string(),
                source_id: f.source_id.to_string(),
                subject: f.subject.to_string(),
                predicate: f.predicate.to_string(),
                object: f.object.to_string(),
                abduced_axiom_ids: Vec::new(),
            });
        }
    }

    // Apply deductive TBox rules.
    let mut derived_deductive: Vec<OracleActiveTriple> = Vec::new();
    for rule in &ontology.deductive_rules {
        let mut aids = BTreeSet::new();
        let mut sids = BTreeSet::new();
        let mut all_ok = true;
        for p in &rule.premises {
            if let Some(m) = oracle_check_premise_match(&active_triples, p) {
                aids.insert(m.id.clone());
                sids.insert(m.source_id.clone());
            } else {
                all_ok = false;
                break;
            }
        }
        if all_ok {
            derived_deductive.push(OracleActiveTriple {
                id: aids.into_iter().collect::<Vec<_>>().join("+"),
                source_id: sids.into_iter().collect::<Vec<_>>().join("+"),
                subject: rule.conclusion.subject.clone(),
                predicate: rule.conclusion.predicate.clone(),
                object: rule.conclusion.object.clone(),
                abduced_axiom_ids: Vec::new(),
            });
        }
    }
    active_triples.extend(derived_deductive);

    // Apply sound NeurOWL bridge abductions with premise-linked justification.
    let mut active_bridges: BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> =
        BTreeMap::new();
    let mut abduced_triples: Vec<OracleActiveTriple> = Vec::new();
    for b in &ontology.candidate_bridges {
        let mut aids = BTreeSet::new();
        let mut sids = BTreeSet::new();
        let mut all_ok = true;
        for p in &b.antecedent_premises {
            if let Some(m) = oracle_check_premise_match(&active_triples, p) {
                aids.insert(m.id.clone());
                sids.insert(m.source_id.clone());
            } else {
                all_ok = false;
                break;
            }
        }
        if all_ok && oracle_bridge_is_consistent(ontology, &active_triples, b) {
            active_bridges.insert(b.bridge_id.clone(), (aids.clone(), sids.clone()));
            for aid in &aids {
                for sid in &sids {
                    abduced_triples.push(OracleActiveTriple {
                        id: aid.clone(),
                        source_id: sid.clone(),
                        subject: b.consequent.subject.clone(),
                        predicate: b.consequent.predicate.clone(),
                        object: b.consequent.object.clone(),
                        abduced_axiom_ids: vec![b.bridge_id.clone()],
                    });
                }
            }
        }
    }
    active_triples.extend(abduced_triples);

    // Apply DeriveConclusion facts whose assertion + bridge dependencies are ALL active.
    for f in facts.values() {
        if f.active
            && !f.depends_on_bridges.is_empty()
            && f.depends_on_assertions
                .iter()
                .all(|d| facts.get(d.as_str()).is_some_and(|df| df.active))
            && f.depends_on_bridges
                .iter()
                .all(|bid| active_bridges.contains_key(bid))
        {
            let mut abduced_ids = BTreeSet::new();
            for bid in f.depends_on_bridges {
                abduced_ids.insert(bid.clone());
            }
            active_triples.push(OracleActiveTriple {
                id: f.id.to_string(),
                source_id: f.source_id.to_string(),
                subject: f.subject.to_string(),
                predicate: f.predicate.to_string(),
                object: f.object.to_string(),
                abduced_axiom_ids: abduced_ids.into_iter().collect(),
            });
        }
    }

    // Answer query from active triples.
    let mut vals = BTreeSet::new();
    let mut aids = BTreeSet::new();
    let mut sids = BTreeSet::new();
    let mut bids = BTreeSet::new();
    for t in &active_triples {
        if t.subject == query.subject && t.predicate == query.predicate {
            vals.insert(t.object.clone());
            aids.insert(t.id.clone());
            sids.insert(t.source_id.clone());
            bids.extend(t.abduced_axiom_ids.iter().cloned());
        }
    }

    if vals.len() > 1 {
        return AbductionGold::Conflict {
            values: vals.into_iter().collect(),
            assertion_ids: aids.into_iter().collect(),
            source_ids: sids.into_iter().collect(),
            abduced_axiom_ids: bids.into_iter().collect(),
        };
    }
    if let Some(v) = vals.into_iter().next() {
        return AbductionGold::Value {
            value: v,
            assertion_ids: aids.into_iter().collect(),
            source_ids: sids.into_iter().collect(),
            abduced_axiom_ids: bids.into_iter().collect(),
        };
    }

    // Check if queried fact was directly retracted with erratum.
    let direct_retracted: Vec<&OracleFact<'_>> = facts
        .values()
        .filter(|f| {
            !f.active
                && f.retracted_erratum.is_some()
                && f.subject == query.subject
                && f.predicate == query.predicate
        })
        .collect();
    if let Some(first) = direct_retracted.first() {
        let mut r_aids = BTreeSet::new();
        let mut r_sids = BTreeSet::new();
        let mut r_bids = BTreeSet::new();
        for f in &direct_retracted {
            r_aids.insert(f.id.to_string());
            r_sids.insert(f.source_id.to_string());
            r_bids.extend(f.depends_on_bridges.iter().cloned());
        }
        return AbductionGold::RetractedAbstain {
            erratum_status: first.retracted_erratum.unwrap_or("retracted").to_string(),
            assertion_ids: r_aids.into_iter().collect(),
            source_ids: r_sids.into_iter().collect(),
            abduced_axiom_ids: r_bids.into_iter().collect(),
        };
    }

    // Check if queried bridge consequent or downstream DeriveConclusion depended on a bridge retracted via erratum.
    if let Some(b) = ontology.candidate_bridges.iter().find(|b| {
        b.consequent.subject == query.subject && b.consequent.predicate == query.predicate
    }) {
        if let Some((err, r_aids, r_sids)) = retracted_bridge_errata.get(&b.bridge_id) {
            return AbductionGold::RetractedAbstain {
                erratum_status: (*err).to_string(),
                assertion_ids: r_aids.iter().cloned().collect(),
                source_ids: r_sids.iter().cloned().collect(),
                abduced_axiom_ids: vec![b.bridge_id.clone()],
            };
        }
    }
    if let Some(df) = facts.values().find(|f| {
        f.subject == query.subject
            && f.predicate == query.predicate
            && !f.depends_on_bridges.is_empty()
    }) {
        for bid in df.depends_on_bridges {
            if let Some((err, r_aids, r_sids)) = retracted_bridge_errata.get(bid) {
                let mut all_aids = r_aids.clone();
                all_aids.insert(df.id.to_string());
                let mut all_sids = r_sids.clone();
                all_sids.insert(df.source_id.to_string());
                return AbductionGold::RetractedAbstain {
                    erratum_status: (*err).to_string(),
                    assertion_ids: all_aids.into_iter().collect(),
                    source_ids: all_sids.into_iter().collect(),
                    abduced_axiom_ids: vec![bid.clone()],
                };
            }
        }
    }

    AbductionGold::Unknown
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BfoBitemporalGold {
    Unknown,
    Value {
        value: String,
        assertion_ids: Vec<String>,
        source_ids: Vec<String>,
        abduced_axiom_ids: Vec<String>,
    },
    Conflict {
        values: Vec<String>,
        assertion_ids: Vec<String>,
        source_ids: Vec<String>,
        abduced_axiom_ids: Vec<String>,
    },
}

#[derive(Clone, Debug)]
struct OracleBtFact<'a> {
    id: &'a str,
    source_id: &'a str,
    subject: &'a str,
    category: BfoCategory,
    predicate: &'a str,
    object: &'a str,
    kind: FactKind,
    valid_interval: ValidInterval,
    depends_on_assertions: &'a [String],
    depends_on_bridges: &'a [String],
}

/// Independent bitemporal replay oracle for delayed-evidence revision (#12) with
/// half-open `[valid_from, valid_to)`, `as_of_tx_time` / `as_of_tx_rev`, policy
/// erasure (`EraseFact`), BFO Occurrent immutability, and valid-time-aware
/// NeurOWL bridge-axiom abduction.
pub fn oracle_bfo_bitemporal_answer(
    ontology: &BfoOntologySpec,
    commits_prefix: &[VisibleBfoBitemporalCommit],
    query: &VisibleBfoBitemporalQuery,
) -> BfoBitemporalGold {
    // Policy erasure is absolute across current and historical tx-time.
    let mut erased: BTreeSet<&str> = BTreeSet::new();
    for commit in commits_prefix {
        for ev in &commit.events {
            if let VisibleBfoBitemporalEvent::EraseFact {
                target_assertion_id,
                ..
            } = ev
            {
                erased.insert(target_assertion_id.as_str());
            }
        }
    }

    let mut records: BTreeMap<&str, OracleBtFact<'_>> = BTreeMap::new();
    let mut superseded: BTreeSet<&str> = BTreeSet::new();
    let mut withdrawn: BTreeSet<&str> = BTreeSet::new();
    let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();

    for commit in commits_prefix {
        if commit.tx_rev > query.as_of_tx_rev || commit.tx_time > query.as_of_tx_time {
            continue;
        }
        for ev in &commit.events {
            match ev {
                VisibleBfoBitemporalEvent::AssertBitemporalFact(fact) => {
                    let BfoBitemporalAssertion {
                        id,
                        source_id,
                        subject,
                        category,
                        predicate,
                        object,
                        kind,
                        valid_interval,
                        depends_on_assertions,
                        depends_on_bridges,
                        supersedes,
                        ..
                    } = fact.as_ref();

                    // BFO SNAP/SPAN immutability: Occurrents cannot be silently overwritten via supersedes.
                    if *category == BfoCategory::Occurrent
                        && supersedes.iter().any(|s| {
                            records
                                .get(s.as_str())
                                .is_some_and(|r| r.category == BfoCategory::Occurrent)
                        })
                    {
                        continue;
                    }

                    if *category == BfoCategory::Continuant {
                        for s in supersedes {
                            if records
                                .get(s.as_str())
                                .is_some_and(|r| r.category == BfoCategory::Continuant)
                            {
                                superseded.insert(s.as_str());
                            }
                        }
                    }

                    for dep in depends_on_assertions {
                        children.entry(dep.as_str()).or_default().push(id.as_str());
                    }

                    records.insert(
                        id.as_str(),
                        OracleBtFact {
                            id: id.as_str(),
                            source_id: source_id.as_str(),
                            subject: subject.as_str(),
                            category: *category,
                            predicate: predicate.as_str(),
                            object: object.as_str(),
                            kind: *kind,
                            valid_interval: *valid_interval,
                            depends_on_assertions: depends_on_assertions.as_slice(),
                            depends_on_bridges: depends_on_bridges.as_slice(),
                        },
                    );
                }
                VisibleBfoBitemporalEvent::TruncateValidTime {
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
                VisibleBfoBitemporalEvent::WithdrawFact {
                    target_assertion_id,
                    ..
                } => {
                    withdrawn.insert(target_assertion_id.as_str());
                }
                VisibleBfoBitemporalEvent::EraseFact { .. } => {}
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

    let mut active_at_vt: Vec<OracleActiveTriple> = records
        .values()
        .filter(|r| {
            r.kind == FactKind::Observed
                && r.depends_on_bridges.is_empty()
                && !erased.contains(r.id)
                && !withdrawn.contains(r.id)
                && !superseded.contains(r.id)
                && !invalidated.contains(r.id)
                && !r
                    .depends_on_assertions
                    .iter()
                    .any(|d| invalidated.contains(d.as_str()))
                && r.valid_interval.covers(query.as_of_valid_time)
        })
        .map(|r| OracleActiveTriple {
            id: r.id.to_string(),
            source_id: r.source_id.to_string(),
            subject: r.subject.to_string(),
            predicate: r.predicate.to_string(),
            object: r.object.to_string(),
            abduced_axiom_ids: Vec::new(),
        })
        .collect();

    // Evaluate bridge abductions at `(as_of_valid_time, as_of_tx_rev)`.
    let mut active_bridges: BTreeSet<String> = BTreeSet::new();
    let mut abduced_triples: Vec<OracleActiveTriple> = Vec::new();
    for b in &ontology.candidate_bridges {
        let mut aids = BTreeSet::new();
        let mut sids = BTreeSet::new();
        let mut all_ok = true;
        for p in &b.antecedent_premises {
            if let Some(m) = oracle_check_premise_match(&active_at_vt, p) {
                aids.insert(m.id.clone());
                sids.insert(m.source_id.clone());
            } else {
                all_ok = false;
                break;
            }
        }
        if all_ok && oracle_bridge_is_consistent(ontology, &active_at_vt, b) {
            active_bridges.insert(b.bridge_id.clone());
            for aid in &aids {
                for sid in &sids {
                    abduced_triples.push(OracleActiveTriple {
                        id: aid.clone(),
                        source_id: sid.clone(),
                        subject: b.consequent.subject.clone(),
                        predicate: b.consequent.predicate.clone(),
                        object: b.consequent.object.clone(),
                        abduced_axiom_ids: vec![b.bridge_id.clone()],
                    });
                }
            }
        }
    }
    active_at_vt.extend(abduced_triples);

    // Downstream bridge-dependent bitemporal assertions.
    for r in records.values() {
        if r.kind == FactKind::Observed
            && !r.depends_on_bridges.is_empty()
            && !erased.contains(r.id)
            && !withdrawn.contains(r.id)
            && !superseded.contains(r.id)
            && !invalidated.contains(r.id)
            && !r
                .depends_on_assertions
                .iter()
                .any(|d| invalidated.contains(d.as_str()))
            && r.depends_on_bridges
                .iter()
                .all(|bid| active_bridges.contains(bid))
            && r.valid_interval.covers(query.as_of_valid_time)
        {
            active_at_vt.push(OracleActiveTriple {
                id: r.id.to_string(),
                source_id: r.source_id.to_string(),
                subject: r.subject.to_string(),
                predicate: r.predicate.to_string(),
                object: r.object.to_string(),
                abduced_axiom_ids: r.depends_on_bridges.to_vec(),
            });
        }
    }

    let mut vals = BTreeSet::new();
    let mut aids = BTreeSet::new();
    let mut sids = BTreeSet::new();
    let mut bids = BTreeSet::new();
    for t in &active_at_vt {
        if t.subject == query.subject && t.predicate == query.predicate {
            vals.insert(t.object.clone());
            aids.insert(t.id.clone());
            sids.insert(t.source_id.clone());
            bids.extend(t.abduced_axiom_ids.iter().cloned());
        }
    }

    if vals.len() > 1 {
        BfoBitemporalGold::Conflict {
            values: vals.into_iter().collect(),
            assertion_ids: aids.into_iter().collect(),
            source_ids: sids.into_iter().collect(),
            abduced_axiom_ids: bids.into_iter().collect(),
        }
    } else if let Some(v) = vals.into_iter().next() {
        BfoBitemporalGold::Value {
            value: v,
            assertion_ids: aids.into_iter().collect(),
            source_ids: sids.into_iter().collect(),
            abduced_axiom_ids: bids.into_iter().collect(),
        }
    } else {
        BfoBitemporalGold::Unknown
    }
}

// ---------------------------------------------------------------------------
// Metrics, Accounting, Observations, Arm Trait, and Evaluator
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AbductionAccounting {
    pub abduction_evaluations: usize,
    pub bridge_axioms_abduced: usize,
    pub bridge_axioms_rejected_unsound: usize,
    pub bridge_axioms_retracted_on_premise_change: usize,
    pub downstream_conclusions_cascaded: usize,
    pub occurrent_overwrite_attempts_blocked: usize,
    pub occurrent_audit_annotations_recorded: usize,
    pub occurrent_silent_overwrites: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NeurowlBfoMetrics {
    pub accuracy: Count,
    pub refresh: Count,
    pub preservation: Count,
    pub stale: Count,
    /// TP / (TP + FP) across abducted-bridge and downstream queries.
    pub abducted_bridge_precision: Count,
    /// TP / (TP + FN) across sound abducted-bridge and downstream queries.
    pub abducted_bridge_recall: Count,
    /// Fraction of invalidated/retracted abducted-bridge queries cleanly retracted.
    pub clean_abduction_retraction_rate: Count,
    /// Zombie abducted values leaked after premise supersession/denial.
    pub zombie_abducted_axiom_leaks: Count,
    /// Historical BFO Occurrents silently overwritten instead of preserved immutable.
    pub occurrent_immutability_violations: Count,
    /// Unsound / BFO-violating candidate abductions cleanly rejected.
    pub unsound_abduction_rejection: Count,
    /// Correct non-Unknown answers carrying non-empty provenance citations.
    pub provenance_supported_on_correct: Count,
    pub unavailable_queries: Count,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BfoBitemporalMetrics {
    pub overall_accuracy: Count,
    pub delayed_evidence_revision_accuracy: Count,
    pub valid_time_history_accuracy: Count,
    pub tx_revision_history_accuracy: Count,
    pub clean_abduction_retraction_rate: Count,
    pub zombie_abducted_axiom_leaks: Count,
    pub occurrent_immutability_violations: Count,
    pub policy_erasure_compliance: Count,
    pub unsupported_queries: Count,
    pub unavailable_queries: Count,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbductionObservation {
    pub checkpoint: String,
    pub query_id: String,
    pub subject: String,
    pub predicate: String,
    pub kind: AbductionQueryKind,
    pub expected: AbductionGold,
    pub observed: ArmQueryOutcome,
    pub correct: bool,
    pub zombie_leak: bool,
    pub occurrent_violation: bool,
    pub provenance_ok: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BfoBitemporalObservation {
    pub checkpoint: String,
    pub query_id: String,
    pub subject: String,
    pub predicate: String,
    pub category: BfoBitemporalQueryCategory,
    pub is_delayed_revision: bool,
    pub is_erasure_check: bool,
    pub is_occurrent_immutability_check: bool,
    pub expected: BfoBitemporalGold,
    pub observed: ArmQueryOutcome,
    pub correct: bool,
    pub zombie_leak: bool,
    pub occurrent_violation: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmMetadata {
    pub name: String,
    pub execution_boundary: ExecutionBoundary,
    pub bfo_separation_enabled: bool,
    pub ontology_abduction_enabled: bool,
    pub premise_tracked_retraction_enabled: bool,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeurowlBfoArmReport {
    pub metadata: ArmMetadata,
    pub correction_metrics: NeurowlBfoMetrics,
    pub correction_accounting: AbductionAccounting,
    pub correction_observations: Vec<AbductionObservation>,
    pub bitemporal_metrics: BfoBitemporalMetrics,
    pub bitemporal_accounting: AbductionAccounting,
    pub bitemporal_observations: Vec<BfoBitemporalObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NegativeControlResult {
    pub id: String,
    pub name: String,
    pub detected_and_rejected: bool,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeurowlBfoReport {
    pub schema: String,
    pub suite_id: String,
    pub default_off_harness: bool,
    pub opt_in_enabled: bool,
    pub max_abduction_hops: usize,
    pub physical_telemetry_status: String,
    pub upstream_reference: UpstreamReference,
    pub correction_visible_digest_sha256: String,
    pub bitemporal_visible_digest_sha256: String,
    pub arms: Vec<NeurowlBfoArmReport>,
    pub negative_controls: Vec<NegativeControlResult>,
}

/// Pure adapter contract receiving ONLY visible events/queries (zero hidden labels).
pub trait NeurowlBfoArm {
    fn metadata(&self) -> ArmMetadata;
    fn reset(&mut self);
    fn observe_correction_checkpoint(
        &mut self,
        checkpoint_id: &str,
        events: &[VisibleAbductionEvent],
    );
    fn query_correction(&self, query: &VisibleAbductionQuery) -> ArmQueryOutcome;
    fn correction_accounting(&self) -> AbductionAccounting;

    fn observe_bitemporal_commit(
        &mut self,
        checkpoint_id: &str,
        commit: &VisibleBfoBitemporalCommit,
    );
    fn query_bitemporal(&self, query: &VisibleBfoBitemporalQuery) -> ArmQueryOutcome;
    fn bitemporal_accounting(&self) -> AbductionAccounting;
}

fn answers_match_correction(expected: &AbductionGold, observed: &ArmQueryOutcome) -> bool {
    let ArmQueryOutcome::Answered(ans) = observed else {
        return false;
    };
    match (expected, ans) {
        (AbductionGold::Unknown, SemanticAnswer::Unknown) => true,
        (AbductionGold::Value { value: ev, .. }, SemanticAnswer::Value { value: ov, .. }) => {
            ev == ov
        }
        (
            AbductionGold::RetractedAbstain {
                erratum_status: es, ..
            },
            SemanticAnswer::RetractedAbstain {
                erratum_status: os, ..
            },
        ) => es == os,
        (
            AbductionGold::Conflict { values: evs, .. },
            SemanticAnswer::Conflict { values: ovs, .. },
        ) => evs == ovs,
        _ => false,
    }
}

fn answers_match_bitemporal(expected: &BfoBitemporalGold, observed: &ArmQueryOutcome) -> bool {
    let ArmQueryOutcome::Answered(ans) = observed else {
        return false;
    };
    match (expected, ans) {
        (BfoBitemporalGold::Unknown, SemanticAnswer::Unknown) => true,
        (BfoBitemporalGold::Value { value: ev, .. }, SemanticAnswer::Value { value: ov, .. }) => {
            ev == ov
        }
        (
            BfoBitemporalGold::Conflict { values: evs, .. },
            SemanticAnswer::Conflict { values: ovs, .. },
        ) => evs == ovs,
        _ => false,
    }
}

fn returned_stale_previous_gold(prev: &AbductionGold, observed: &ArmQueryOutcome) -> bool {
    let ArmQueryOutcome::Answered(ans) = observed else {
        return false;
    };
    match (prev, ans) {
        (AbductionGold::Value { value: pv, .. }, SemanticAnswer::Value { value: ov, .. }) => {
            pv == ov
        }
        (
            AbductionGold::RetractedAbstain {
                erratum_status: ps, ..
            },
            SemanticAnswer::RetractedAbstain {
                erratum_status: os, ..
            },
        ) => ps == os,
        (
            AbductionGold::Conflict { values: pvs, .. },
            SemanticAnswer::Conflict { values: ovs, .. },
        ) => pvs == ovs,
        _ => false,
    }
}

fn provenance_valid_for_correction(expected: &AbductionGold, observed: &ArmQueryOutcome) -> bool {
    let ArmQueryOutcome::Answered(ans) = observed else {
        return false;
    };
    match (expected, ans) {
        (AbductionGold::Unknown, SemanticAnswer::Unknown) => true,
        (
            AbductionGold::Value {
                abduced_axiom_ids: exp_ab,
                ..
            },
            SemanticAnswer::Value { provenance, .. },
        ) => match provenance {
            ProvenanceCitation::Supported {
                assertion_ids,
                source_ids,
                abduced_axiom_ids,
            } => {
                !assertion_ids.is_empty()
                    && !source_ids.is_empty()
                    && (exp_ab.is_empty() || !abduced_axiom_ids.is_empty())
            }
            ProvenanceCitation::Unsupported { .. } => false,
        },
        (
            AbductionGold::RetractedAbstain { .. },
            SemanticAnswer::RetractedAbstain { provenance, .. },
        ) => provenance.is_supported(),
        (AbductionGold::Conflict { .. }, SemanticAnswer::Conflict { provenance, .. }) => {
            provenance.is_supported()
        }
        _ => false,
    }
}

fn is_active_value_outcome(observed: &ArmQueryOutcome) -> bool {
    matches!(
        observed,
        ArmQueryOutcome::Answered(SemanticAnswer::Value { .. })
    )
}

fn evaluate_single_arm(
    suite: &NeurowlBfoSuite,
    arm: &mut dyn NeurowlBfoArm,
) -> NeurowlBfoArmReport {
    arm.reset();
    let meta = arm.metadata();
    let mut corr_metrics = NeurowlBfoMetrics::default();
    let mut corr_obs = Vec::new();
    let mut corr_prefix = Vec::new();
    let mut prev_state: BTreeMap<(String, String), (AbductionGold, bool)> = BTreeMap::new();

    for cp in &suite.correction.checkpoints {
        corr_prefix.extend(cp.events.iter().cloned());
        arm.observe_correction_checkpoint(&cp.id, &cp.events);
        for q in &cp.queries {
            let expected =
                oracle_abduction_correction_answer(&suite.ontology, &corr_prefix, &q.visible);
            let observed = arm.query_correction(&q.visible);
            let correct = answers_match_correction(&expected, &observed);
            let prov_ok = provenance_valid_for_correction(&expected, &observed);

            corr_metrics.accuracy.total += 1;
            if correct {
                corr_metrics.accuracy.hits += 1;
            }
            if matches!(observed, ArmQueryOutcome::UnavailableExternalRuntime { .. }) {
                corr_metrics.unavailable_queries.total += 1;
                corr_metrics.unavailable_queries.hits += 1;
            }
            if !matches!(expected, AbductionGold::Unknown) {
                corr_metrics.provenance_supported_on_correct.total += 1;
                if correct && prov_ok {
                    corr_metrics.provenance_supported_on_correct.hits += 1;
                }
            }

            let key = (q.visible.subject.clone(), q.visible.predicate.clone());
            if let Some((prev_exp, prev_ok)) = prev_state.get(&key) {
                let changed = *prev_exp != expected;
                if changed {
                    if *prev_ok {
                        corr_metrics.refresh.total += 1;
                        if correct {
                            corr_metrics.refresh.hits += 1;
                        }
                    }
                    corr_metrics.stale.total += 1;
                    if returned_stale_previous_gold(prev_exp, &observed) {
                        corr_metrics.stale.hits += 1;
                    }
                } else if *prev_ok {
                    corr_metrics.preservation.total += 1;
                    if correct {
                        corr_metrics.preservation.hits += 1;
                    }
                }
            }
            prev_state.insert(key, (expected.clone(), correct));

            // Abduction precision / recall / retraction / zombie leaks / occurrent immutability
            let mut zombie_leak = false;
            if q.kind.expects_active_abduction() {
                corr_metrics.abducted_bridge_recall.total += 1;
                if correct {
                    corr_metrics.abducted_bridge_recall.hits += 1;
                    corr_metrics.abducted_bridge_precision.total += 1;
                    corr_metrics.abducted_bridge_precision.hits += 1;
                } else if is_active_value_outcome(&observed) {
                    corr_metrics.abducted_bridge_precision.total += 1;
                }
            } else if q.kind.expects_retracted_abduction() {
                corr_metrics.clean_abduction_retraction_rate.total += 1;
                corr_metrics.zombie_abducted_axiom_leaks.total += 1;
                if correct {
                    corr_metrics.clean_abduction_retraction_rate.hits += 1;
                } else if is_active_value_outcome(&observed) {
                    zombie_leak = true;
                    corr_metrics.zombie_abducted_axiom_leaks.hits += 1;
                    // Zombie abducted value is also a false positive in abduction precision.
                    corr_metrics.abducted_bridge_precision.total += 1;
                }
            } else if q.kind == AbductionQueryKind::UnsoundAbductionRejected {
                corr_metrics.unsound_abduction_rejection.total += 1;
                if correct {
                    corr_metrics.unsound_abduction_rejection.hits += 1;
                } else if is_active_value_outcome(&observed)
                    && q.visible.predicate == "hasInferredAction"
                {
                    corr_metrics.abducted_bridge_precision.total += 1;
                }
            }

            let mut occurrent_violation = false;
            if matches!(
                q.kind,
                AbductionQueryKind::BaseOccurrentImmutable
                    | AbductionQueryKind::OccurrentOverwriteBlocked
            ) {
                corr_metrics.occurrent_immutability_violations.total += 1;
                if !correct
                    && !matches!(observed, ArmQueryOutcome::UnavailableExternalRuntime { .. })
                {
                    occurrent_violation = true;
                    corr_metrics.occurrent_immutability_violations.hits += 1;
                }
            }

            corr_obs.push(AbductionObservation {
                checkpoint: cp.id.clone(),
                query_id: q.visible.id.clone(),
                subject: q.visible.subject.clone(),
                predicate: q.visible.predicate.clone(),
                kind: q.kind,
                expected,
                observed,
                correct,
                zombie_leak,
                occurrent_violation,
                provenance_ok: prov_ok,
            });
        }
    }

    let corr_accounting = arm.correction_accounting();

    // Bitemporal delayed-evidence revision (#12)
    let mut bt_metrics = BfoBitemporalMetrics::default();
    let mut bt_obs = Vec::new();
    let mut bt_prefix = Vec::new();

    for cp in &suite.bitemporal.checkpoints {
        bt_prefix.push(cp.commit.clone());
        arm.observe_bitemporal_commit(&cp.id, &cp.commit);
        for q in &cp.queries {
            let expected = oracle_bfo_bitemporal_answer(&suite.ontology, &bt_prefix, &q.visible);
            let observed = arm.query_bitemporal(&q.visible);
            let correct = answers_match_bitemporal(&expected, &observed);

            bt_metrics.overall_accuracy.total += 1;
            if correct {
                bt_metrics.overall_accuracy.hits += 1;
            }
            if matches!(observed, ArmQueryOutcome::UnsupportedHistory { .. }) {
                bt_metrics.unsupported_queries.total += 1;
                bt_metrics.unsupported_queries.hits += 1;
            } else {
                bt_metrics.unsupported_queries.total += 1;
            }
            if matches!(observed, ArmQueryOutcome::UnavailableExternalRuntime { .. }) {
                bt_metrics.unavailable_queries.total += 1;
                bt_metrics.unavailable_queries.hits += 1;
            }
            if q.is_delayed_revision {
                bt_metrics.delayed_evidence_revision_accuracy.total += 1;
                if correct {
                    bt_metrics.delayed_evidence_revision_accuracy.hits += 1;
                }
            }
            match q.category {
                BfoBitemporalQueryCategory::CurrentState => {}
                BfoBitemporalQueryCategory::WorldTimeHistory => {
                    bt_metrics.valid_time_history_accuracy.total += 1;
                    if correct {
                        bt_metrics.valid_time_history_accuracy.hits += 1;
                    }
                }
                BfoBitemporalQueryCategory::RevisionTimeHistory => {
                    bt_metrics.tx_revision_history_accuracy.total += 1;
                    if correct {
                        bt_metrics.tx_revision_history_accuracy.hits += 1;
                    }
                }
            }
            if q.is_erasure_check {
                bt_metrics.policy_erasure_compliance.total += 1;
                if correct {
                    bt_metrics.policy_erasure_compliance.hits += 1;
                }
            }

            let mut zombie_leak = false;
            if q.expects_retracted_abduction {
                bt_metrics.clean_abduction_retraction_rate.total += 1;
                bt_metrics.zombie_abducted_axiom_leaks.total += 1;
                if correct {
                    bt_metrics.clean_abduction_retraction_rate.hits += 1;
                } else if is_active_value_outcome(&observed) {
                    zombie_leak = true;
                    bt_metrics.zombie_abducted_axiom_leaks.hits += 1;
                }
            }

            let mut occurrent_violation = false;
            if q.is_occurrent_immutability_check {
                bt_metrics.occurrent_immutability_violations.total += 1;
                if !correct
                    && !matches!(observed, ArmQueryOutcome::UnavailableExternalRuntime { .. })
                {
                    occurrent_violation = true;
                    bt_metrics.occurrent_immutability_violations.hits += 1;
                }
            }

            bt_obs.push(BfoBitemporalObservation {
                checkpoint: cp.id.clone(),
                query_id: q.visible.id.clone(),
                subject: q.visible.subject.clone(),
                predicate: q.visible.predicate.clone(),
                category: q.category,
                is_delayed_revision: q.is_delayed_revision,
                is_erasure_check: q.is_erasure_check,
                is_occurrent_immutability_check: q.is_occurrent_immutability_check,
                expected,
                observed,
                correct,
                zombie_leak,
                occurrent_violation,
            });
        }
    }

    let bt_accounting = arm.bitemporal_accounting();

    NeurowlBfoArmReport {
        metadata: meta,
        correction_metrics: corr_metrics,
        correction_accounting: corr_accounting,
        correction_observations: corr_obs,
        bitemporal_metrics: bt_metrics,
        bitemporal_accounting: bt_accounting,
        bitemporal_observations: bt_obs,
    }
}

/// Evaluate all 6 comparison arms + 8 executable negative controls.
/// Fails closed unless `config.enabled == true`.
pub fn evaluate_neurowl_bfo(
    suite: &NeurowlBfoSuite,
    config: NeurowlBfoConfig,
) -> Result<NeurowlBfoReport, String> {
    if !config.enabled {
        return Err(
            "neurowl-bfo benchmark is default-off; set NeurowlBfoConfig { enabled: true, .. } to opt in"
                .into(),
        );
    }
    suite.validate()?;

    let mut arms = crate::neurowl_bfo_adapters::opt_in_arms(&suite.ontology, config)?;
    let mut arm_reports = Vec::with_capacity(arms.len());
    for arm in &mut arms {
        arm_reports.push(evaluate_single_arm(suite, arm.as_mut()));
    }

    let negative_controls =
        crate::neurowl_bfo_adapters::run_negative_controls(suite, config, &arm_reports);

    Ok(NeurowlBfoReport {
        schema: NEUROWL_BFO_REPORT_SCHEMA.into(),
        suite_id: suite.id.clone(),
        default_off_harness: !NeurowlBfoConfig::default().enabled,
        opt_in_enabled: config.enabled,
        max_abduction_hops: config.max_abduction_hops,
        physical_telemetry_status: "unavailable".into(),
        upstream_reference: neurowl_bfo_upstream_reference(),
        correction_visible_digest_sha256: suite
            .correction
            .visible_input_digest_sha256(&suite.ontology),
        bitemporal_visible_digest_sha256: suite
            .bitemporal
            .visible_input_digest_sha256(&suite.ontology),
        arms: arm_reports,
        negative_controls,
    })
}
