//! Pure deterministic domain, independent replay oracles, cost accounting,
//! and negative-control verifier for comparing pinned MemT-1.0 latent FP32
//! delta-rule state against explicit retractable memory
//! (OnixResearch/memory-lab#19, default-off).
//!
//! Strictly `#![forbid(unsafe_code)]`, zero external crates, zero filesystem,
//! clock, env, or network I/O, zero global mutable state, and zero float
//! `.max()`/`.min()` calls.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::bitemporal::{FactKind, UtcTimestamp, ValidBound, ValidInterval};
use crate::sha256::sha256_hex;
use crate::Count;

pub const MEMT_LATENT_SUITE_ID: &str = "memt-latent-state-comparison-v1";
pub const MEMT_LATENT_INPUTS_SCHEMA: &str = "memory-lab.memt-latent-state-inputs.v1";
pub const MEMT_LATENT_REPORT_SCHEMA: &str = "memory-lab.memt-latent-state-report.v1";

pub const MEMT_UPSTREAM_REPO: &str = "MemTensor/MemT-1.0-Pro";
pub const MEMT_PINNED_COMMIT: &str = "046a1626642f804033cd05330dced47955acdf58";
pub const MEMT_INSPECTED_FILE: &str = "modeling_memt.py:67-198";
pub const MEMT_PAPER_ID: &str = "arXiv:2610.26825";
pub const MEMT_LICENSE: &str = "OpenMDW-1.1";
pub const MEMT_MODEL_FAMILY: &str = "MemT-1.0-Pro / MemT-1.0-Nano (36B)";
pub const MEMT_NANO_DYNAMIC_STATE_FLOATS: u64 = 10_000_000;
pub const MEMT_NANO_DYNAMIC_STATE_BYTES: u64 = 40_000_000;

pub const MEMT_HARNESS_NUM_HEADS: usize = 4;
pub const MEMT_HARNESS_HEAD_DIM: usize = 32;
pub const MEMT_HARNESS_STATE_FLOATS: usize =
    MEMT_HARNESS_NUM_HEADS * MEMT_HARNESS_HEAD_DIM * MEMT_HARNESS_HEAD_DIM;
pub const MEMT_HARNESS_RAW_FP32_BYTES: usize = MEMT_HARNESS_STATE_FLOATS * 4;
pub const MEMT_SCALAR_PARITY_TOLERANCE: f64 = 1e-6;

pub const MAX_MEMT_CHECKPOINTS: usize = 32;
pub const MAX_MEMT_QUERIES_PER_CP: usize = 64;

// ---------------------------------------------------------------------------
// Finite-checked float arithmetic (ZERO `.max()` / `.min()`)
// ---------------------------------------------------------------------------

pub fn ensure_finite(v: f64, label: &str) -> Result<f64, String> {
    if !v.is_finite() {
        return Err(format!("non-finite float in {label}"));
    }
    Ok(v)
}

pub fn ensure_finite_f32(v: f32, label: &str) -> Result<f32, String> {
    if !v.is_finite() {
        return Err(format!("non-finite f32 in {label}"));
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
// Configuration, upstream pin, and execution boundary
// ---------------------------------------------------------------------------

/// Default-off configuration for MemT-1.0 latent state comparison (#19).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemtLatentStateConfig {
    /// Must be explicitly set `true` to run the MemT comparison harness.
    pub enabled: bool,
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
pub struct UpstreamPin {
    pub repo: String,
    pub commit: String,
    pub inspected_file: String,
    pub paper: String,
    pub license: String,
    pub model_family: String,
    pub analytical_nano_state_floats: u64,
    pub analytical_nano_state_bytes: u64,
    pub non_gating_upstream_claims: bool,
}

pub fn memt_upstream_pin() -> UpstreamPin {
    UpstreamPin {
        repo: MEMT_UPSTREAM_REPO.into(),
        commit: MEMT_PINNED_COMMIT.into(),
        inspected_file: MEMT_INSPECTED_FILE.into(),
        paper: MEMT_PAPER_ID.into(),
        license: MEMT_LICENSE.into(),
        model_family: MEMT_MODEL_FAMILY.into(),
        analytical_nano_state_floats: MEMT_NANO_DYNAMIC_STATE_FLOATS,
        analytical_nano_state_bytes: MEMT_NANO_DYNAMIC_STATE_BYTES,
        non_gating_upstream_claims: true,
    }
}

// ---------------------------------------------------------------------------
// Provenance and semantic answer vocabulary
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProvenanceCitation {
    /// Explicit per-assertion and source citations (sorted, deduplicated).
    Supported {
        assertion_ids: Vec<String>,
        source_ids: Vec<String>,
    },
    /// Dense latent state provides no per-assertion provenance.
    Unsupported { reason: String },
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
// Correction-retraction suite types (with visible/evaluator separation)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisibleCorrectionEvent {
    Assert {
        id: String,
        key: String,
        value: String,
        source_id: String,
        supersedes: Vec<String>,
        token_count: usize,
    },
    Derive {
        id: String,
        key: String,
        value: String,
        source_id: String,
        depends_on: Vec<String>,
        supersedes: Vec<String>,
        token_count: usize,
    },
    RetractWithErratum {
        id: String,
        reason: String,
        erratum_status: String,
        token_count: usize,
    },
}

impl VisibleCorrectionEvent {
    pub fn token_count(&self) -> usize {
        match self {
            Self::Assert { token_count, .. }
            | Self::Derive { token_count, .. }
            | Self::RetractWithErratum { token_count, .. } => *token_count,
        }
    }
}

/// Adapter-visible query specification (contains NO gold labels or category tags).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibleCorrectionQuery {
    pub id: String,
    pub key: String,
}

/// Evaluator-owned query category (never exposed to candidate adapters).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorrectionQueryKind {
    BaseActive,
    TransitiveDerived,
    RetractedRoot,
    TransitiveInvalidated,
    PostFixSupersession,
    NeighborControl,
    UnknownKey,
}

impl CorrectionQueryKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::BaseActive => "base_active",
            Self::TransitiveDerived => "transitive_derived",
            Self::RetractedRoot => "retracted_root",
            Self::TransitiveInvalidated => "transitive_invalidated",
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

impl CorrectionSuite {
    /// Canonical SHA-256 digest of ONLY adapter-visible inputs. Changing hidden
    /// evaluator labels (`kind`, `hidden_label`) CANNOT change this digest.
    pub fn visible_input_digest_sha256(&self) -> String {
        let mut buf = format!("corr_v1|{}|", self.id);
        for cp in &self.checkpoints {
            buf.push_str(&cp.id);
            buf.push('|');
            for ev in &cp.events {
                match ev {
                    VisibleCorrectionEvent::Assert {
                        id,
                        key,
                        value,
                        source_id,
                        supersedes,
                        token_count,
                    } => {
                        buf.push_str(&format!(
                            "A:{id}:{key}:{value}:{source_id}:{}:{token_count};",
                            supersedes.join(",")
                        ));
                    }
                    VisibleCorrectionEvent::Derive {
                        id,
                        key,
                        value,
                        source_id,
                        depends_on,
                        supersedes,
                        token_count,
                    } => {
                        buf.push_str(&format!(
                            "D:{id}:{key}:{value}:{source_id}:{}:{}:{token_count};",
                            depends_on.join(","),
                            supersedes.join(",")
                        ));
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
                buf.push_str(&format!("Q:{}:{};", q.visible.id, q.visible.key));
            }
        }
        sha256_hex(buf.as_bytes())
    }
}

// ---------------------------------------------------------------------------
// Bitemporal valid-time vs revision-time suite types
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisibleBitemporalEvent {
    AssertFact {
        id: String,
        source_id: String,
        entity: String,
        predicate: String,
        value: String,
        kind: FactKind,
        valid_interval: ValidInterval,
        supersedes: Vec<String>,
        token_count: usize,
    },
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

impl VisibleBitemporalEvent {
    pub fn token_count(&self) -> usize {
        match self {
            Self::AssertFact { token_count, .. }
            | Self::TruncateValidTime { token_count, .. }
            | Self::WithdrawFact { token_count, .. }
            | Self::EraseFact { token_count, .. } => *token_count,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibleBitemporalCommit {
    pub tx_rev: u64,
    pub tx_time: UtcTimestamp,
    pub events: Vec<VisibleBitemporalEvent>,
}

/// Adapter-visible bitemporal query (contains NO hidden labels or gold answers).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibleBitemporalQuery {
    pub id: String,
    pub entity: String,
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
    /// Canonical SHA-256 digest of ONLY adapter-visible inputs. Mutating hidden
    /// evaluator labels CANNOT change this digest.
    pub fn visible_input_digest_sha256(&self) -> String {
        let mut buf = format!("bitemp_v1|{}|", self.id);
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
                    VisibleBitemporalEvent::AssertFact {
                        id,
                        source_id,
                        entity,
                        predicate,
                        value,
                        kind,
                        valid_interval,
                        supersedes,
                        token_count,
                    } => {
                        buf.push_str(&format!(
                            "AF:{id}:{source_id}:{entity}:{predicate}:{value}:{}:{}:{}:{}:{token_count};",
                            kind.as_str(),
                            valid_bound_label(valid_interval.valid_from),
                            valid_bound_label(valid_interval.valid_to),
                            supersedes.join(",")
                        ));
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
                    q.visible.entity,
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
pub struct MemtComparisonSuite {
    pub id: String,
    pub correction: CorrectionSuite,
    pub bitemporal: BitemporalSuite,
}

// ---------------------------------------------------------------------------
// Cost, storage, and snapshot-replay accounting
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LatentStateCostMetrics {
    pub constant_state_floats: usize,
    pub constant_state_bytes: usize,
    pub safetensors_snapshot_unit_bytes: usize,
    pub safetensors_snapshots_saved: usize,
    pub safetensors_snapshots_retained: usize,
    pub safetensors_snapshots_loaded: usize,
    pub snapshot_storage_bytes: usize,
    pub explicit_record_bytes: usize,
    pub total_storage_bytes: usize,
    pub commit_true_writes: usize,
    pub commit_false_reads: usize,
    pub replay_rollbacks: usize,
    pub replay_turns_reencoded: usize,
    pub replay_tokens_reencoded: usize,
    pub replay_delta_ops: usize,
    pub total_delta_ops: usize,
    pub incremental_ops: usize,
    pub analytical_nano_snapshot_bytes_per_ckpt: Option<u64>,
    pub analytical_nano_retained_snapshot_bytes: Option<u64>,
}

// ---------------------------------------------------------------------------
// Adapter trait & arm profile
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmMetadata {
    pub name: String,
    pub description: String,
    pub execution_boundary: ExecutionBoundary,
    pub is_dense_latent: bool,
    pub supports_safetensors_rollback: bool,
    pub supports_explicit_provenance: bool,
    pub supports_transitive_lineage: bool,
    pub supports_bitemporal_history: bool,
}

pub trait MemtComparisonArm {
    fn metadata(&self) -> ArmMetadata;
    fn observe_correction_checkpoint(
        &mut self,
        events: &[VisibleCorrectionEvent],
    ) -> Result<(), String>;
    fn query_correction(
        &mut self,
        query: &VisibleCorrectionQuery,
    ) -> Result<ArmQueryOutcome, String>;
    fn observe_bitemporal_commit(&mut self, commit: &VisibleBitemporalCommit)
        -> Result<(), String>;
    fn query_bitemporal(
        &mut self,
        query: &VisibleBitemporalQuery,
    ) -> Result<ArmQueryOutcome, String>;
    fn correction_costs(&self) -> LatentStateCostMetrics;
    fn bitemporal_costs(&self) -> LatentStateCostMetrics;
}

// ---------------------------------------------------------------------------
// Independent stateless replay oracles (never share code with candidate arms)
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

struct OracleNode<'a> {
    key: &'a str,
    value: &'a str,
    source_id: &'a str,
    depends_on: &'a [String],
}

/// Independent correction-retraction replay oracle with BFS transitive
/// invalidation and supersession propagation.
pub fn oracle_correction_answer(
    events_prefix: &[VisibleCorrectionEvent],
    key: &str,
) -> CorrectionGold {
    let mut nodes: BTreeMap<&str, OracleNode<'_>> = BTreeMap::new();
    let mut order: Vec<&str> = Vec::new();
    let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut direct_superseded: BTreeSet<&str> = BTreeSet::new();
    let mut direct_retracted: BTreeMap<&str, &str> = BTreeMap::new();

    for ev in events_prefix {
        match ev {
            VisibleCorrectionEvent::Assert {
                id,
                key,
                value,
                source_id,
                supersedes,
                ..
            } => {
                for target in supersedes {
                    direct_superseded.insert(target.as_str());
                }
                nodes.insert(
                    id.as_str(),
                    OracleNode {
                        key: key.as_str(),
                        value: value.as_str(),
                        source_id: source_id.as_str(),
                        depends_on: &[],
                    },
                );
                order.push(id.as_str());
            }
            VisibleCorrectionEvent::Derive {
                id,
                key,
                value,
                source_id,
                depends_on,
                supersedes,
                ..
            } => {
                for target in supersedes {
                    direct_superseded.insert(target.as_str());
                }
                for dep in depends_on {
                    children.entry(dep.as_str()).or_default().push(id.as_str());
                }
                nodes.insert(
                    id.as_str(),
                    OracleNode {
                        key: key.as_str(),
                        value: value.as_str(),
                        source_id: source_id.as_str(),
                        depends_on: depends_on.as_slice(),
                    },
                );
                order.push(id.as_str());
            }
            VisibleCorrectionEvent::RetractWithErratum {
                id, erratum_status, ..
            } => {
                direct_retracted.insert(id.as_str(), erratum_status.as_str());
            }
        }
    }

    // Propagate supersession forward across derived edges.
    let mut superseded: BTreeSet<&str> = BTreeSet::new();
    let mut q_sup: VecDeque<&str> = direct_superseded.into_iter().collect();
    while let Some(cur) = q_sup.pop_front() {
        if superseded.insert(cur) {
            if let Some(ch) = children.get(cur) {
                for &c in ch {
                    q_sup.push_back(c);
                }
            }
        }
    }

    // Collect transitive retracted roots & erratum statuses per node.
    let mut node_roots: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut node_statuses: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (&root, &status) in &direct_retracted {
        let mut q = VecDeque::new();
        q.push_back(root);
        let mut visited = BTreeSet::new();
        while let Some(cur) = q.pop_front() {
            if !visited.insert(cur) {
                continue;
            }
            node_roots.entry(cur).or_default().insert(root);
            node_statuses.entry(cur).or_default().insert(status);
            if let Some(ch) = children.get(cur) {
                for &c in ch {
                    q.push_back(c);
                }
            }
        }
    }

    let mut active_values = BTreeSet::new();
    let mut active_ids = BTreeSet::new();
    let mut active_sources = BTreeSet::new();
    let mut retracted_roots = BTreeSet::new();
    let mut retracted_statuses = BTreeSet::new();
    let mut retracted_sources = BTreeSet::new();

    for id in order {
        let Some(node) = nodes.get(id) else {
            continue;
        };
        if node.key != key {
            continue;
        }
        let _ = node.depends_on;
        let is_retracted = node_roots.contains_key(id);
        let is_superseded = superseded.contains(id);

        if !is_retracted && !is_superseded {
            active_values.insert(node.value.to_string());
            active_ids.insert(id.to_string());
            active_sources.insert(node.source_id.to_string());
        } else if is_retracted && !is_superseded {
            if let Some(roots) = node_roots.get(id) {
                for &r in roots {
                    retracted_roots.insert(r.to_string());
                    if let Some(rn) = nodes.get(r) {
                        retracted_sources.insert(rn.source_id.to_string());
                    }
                }
            }
            if let Some(statuses) = node_statuses.get(id) {
                for &s in statuses {
                    retracted_statuses.insert(s.to_string());
                }
            }
        }
    }

    if !active_values.is_empty() {
        let mut values: Vec<String> = active_values.into_iter().collect();
        let assertion_ids: Vec<String> = active_ids.into_iter().collect();
        let source_ids: Vec<String> = active_sources.into_iter().collect();
        if values.len() == 1 {
            CorrectionGold::Value {
                value: values.remove(0),
                assertion_ids,
                source_ids,
            }
        } else {
            CorrectionGold::Conflict {
                values,
                assertion_ids,
                source_ids,
            }
        }
    } else if !retracted_roots.is_empty() {
        let statuses: Vec<String> = retracted_statuses.into_iter().collect();
        CorrectionGold::RetractedAbstain {
            erratum_status: statuses.join("; "),
            retracted_ids: retracted_roots.into_iter().collect(),
            source_ids: retracted_sources.into_iter().collect(),
        }
    } else {
        CorrectionGold::Unknown
    }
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

struct BitempOracleFact<'a> {
    source_id: &'a str,
    entity: &'a str,
    predicate: &'a str,
    value: &'a str,
    kind: FactKind,
    valid_interval: ValidInterval,
}

fn tighten_valid_to(current: ValidBound, proposed: ValidBound) -> ValidBound {
    match (current, proposed) {
        (ValidBound::At(cur), ValidBound::At(new_end)) => {
            ValidBound::At(if new_end < cur { new_end } else { cur })
        }
        (ValidBound::Unbounded, ValidBound::At(new_end)) => ValidBound::At(new_end),
        _ => current,
    }
}

/// Independent bitemporal history-prefix replay oracle.
/// Enforces `tx_time <= query.as_of_tx_time && tx_rev <= query.as_of_tx_rev`
/// for epistemic events while enforcing `EraseFact` globally across all
/// commits observed up to current time so historical queries never revive
/// policy-erased facts.
pub fn oracle_bitemporal_answer(
    commits_up_to_current: &[VisibleBitemporalCommit],
    query: &VisibleBitemporalQuery,
) -> BitemporalGold {
    let mut currently_erased: BTreeSet<&str> = BTreeSet::new();
    for commit in commits_up_to_current {
        for ev in &commit.events {
            if let VisibleBitemporalEvent::EraseFact {
                target_assertion_id,
                ..
            } = ev
            {
                currently_erased.insert(target_assertion_id.as_str());
            }
        }
    }

    let mut facts: BTreeMap<&str, BitempOracleFact<'_>> = BTreeMap::new();
    let mut withdrawn: BTreeSet<&str> = BTreeSet::new();
    let mut superseded: BTreeSet<&str> = BTreeSet::new();
    let mut truncations: BTreeMap<&str, ValidBound> = BTreeMap::new();

    for commit in commits_up_to_current {
        if commit.tx_rev > query.as_of_tx_rev || commit.tx_time > query.as_of_tx_time {
            continue;
        }
        for ev in &commit.events {
            match ev {
                VisibleBitemporalEvent::AssertFact {
                    id,
                    source_id,
                    entity,
                    predicate,
                    value,
                    kind,
                    valid_interval,
                    supersedes,
                    ..
                } => {
                    for t in supersedes {
                        superseded.insert(t.as_str());
                    }
                    facts.insert(
                        id.as_str(),
                        BitempOracleFact {
                            source_id: source_id.as_str(),
                            entity: entity.as_str(),
                            predicate: predicate.as_str(),
                            value: value.as_str(),
                            kind: *kind,
                            valid_interval: *valid_interval,
                        },
                    );
                }
                VisibleBitemporalEvent::TruncateValidTime {
                    target_assertion_id,
                    new_valid_to,
                    ..
                } => {
                    truncations
                        .entry(target_assertion_id.as_str())
                        .and_modify(|cur| *cur = tighten_valid_to(*cur, *new_valid_to))
                        .or_insert(*new_valid_to);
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

    let mut values = BTreeSet::new();
    let mut assertion_ids = BTreeSet::new();
    let mut source_ids = BTreeSet::new();

    for (id, fact) in &facts {
        if fact.entity != query.entity || fact.predicate != query.predicate {
            continue;
        }
        if fact.kind != FactKind::Observed {
            continue;
        }
        if currently_erased.contains(id) || withdrawn.contains(id) || superseded.contains(id) {
            continue;
        }
        let effective_valid_to = match truncations.get(id) {
            Some(t) => tighten_valid_to(fact.valid_interval.valid_to, *t),
            None => fact.valid_interval.valid_to,
        };
        let eff_interval = ValidInterval {
            valid_from: fact.valid_interval.valid_from,
            valid_to: effective_valid_to,
        };
        if eff_interval.covers(query.as_of_valid_time) {
            values.insert(fact.value.to_string());
            assertion_ids.insert((*id).to_string());
            source_ids.insert(fact.source_id.to_string());
        }
    }

    if values.is_empty() {
        BitemporalGold::Unknown
    } else if values.len() == 1 {
        BitemporalGold::Value {
            value: values.into_iter().next().expect("one value"),
            assertion_ids: assertion_ids.into_iter().collect(),
            source_ids: source_ids.into_iter().collect(),
        }
    } else {
        BitemporalGold::Conflict {
            values: values.into_iter().collect(),
            assertion_ids: assertion_ids.into_iter().collect(),
            source_ids: source_ids.into_iter().collect(),
        }
    }
}

// ---------------------------------------------------------------------------
// Suite validation
// ---------------------------------------------------------------------------

pub fn validate_suite(suite: &MemtComparisonSuite) -> Result<(), String> {
    if suite.id.is_empty()
        || suite.correction.checkpoints.is_empty()
        || suite.correction.checkpoints.len() > MAX_MEMT_CHECKPOINTS
    {
        return Err("correction suite needs 1..=32 checkpoints".into());
    }
    if suite.bitemporal.checkpoints.is_empty()
        || suite.bitemporal.checkpoints.len() > MAX_MEMT_CHECKPOINTS
    {
        return Err("bitemporal suite needs 1..=32 checkpoints".into());
    }

    // Validate correction suite referential integrity.
    let mut defined = BTreeSet::new();
    let mut retracted = BTreeSet::new();
    let mut cp_ids = BTreeSet::new();
    for cp in &suite.correction.checkpoints {
        if cp.id.is_empty() || !cp_ids.insert(&cp.id) {
            return Err("duplicate or empty correction checkpoint id".into());
        }
        if cp.queries.is_empty() || cp.queries.len() > MAX_MEMT_QUERIES_PER_CP {
            return Err("correction checkpoint query count out of range".into());
        }
        for ev in &cp.events {
            match ev {
                VisibleCorrectionEvent::Assert { id, supersedes, .. } => {
                    for s in supersedes {
                        if !defined.contains(s.as_str()) {
                            return Err(format!("assert {id} supersedes unknown {s}"));
                        }
                    }
                    if !defined.insert(id.as_str()) {
                        return Err(format!("duplicate assertion id {id}"));
                    }
                }
                VisibleCorrectionEvent::Derive {
                    id,
                    depends_on,
                    supersedes,
                    ..
                } => {
                    if depends_on.is_empty() {
                        return Err(format!("derive {id} needs >=1 dependency"));
                    }
                    for d in depends_on {
                        if !defined.contains(d.as_str()) {
                            return Err(format!("derive {id} depends on unknown {d}"));
                        }
                    }
                    for s in supersedes {
                        if !defined.contains(s.as_str()) {
                            return Err(format!("derive {id} supersedes unknown {s}"));
                        }
                    }
                    if !defined.insert(id.as_str()) {
                        return Err(format!("duplicate derive id {id}"));
                    }
                }
                VisibleCorrectionEvent::RetractWithErratum { id, .. } => {
                    if !defined.contains(id.as_str()) {
                        return Err(format!("retract unknown id {id}"));
                    }
                    if !retracted.insert(id.as_str()) {
                        return Err(format!("duplicate retraction of {id}"));
                    }
                }
            }
        }
    }

    // Validate bitemporal suite referential integrity and monotonic tx_rev / tx_time.
    let mut prev_rev = 0u64;
    let mut prev_time: Option<UtcTimestamp> = None;
    let mut bt_defined = BTreeSet::new();
    let mut bt_cp_ids = BTreeSet::new();
    for cp in &suite.bitemporal.checkpoints {
        if cp.id.is_empty() || !bt_cp_ids.insert(&cp.id) {
            return Err("duplicate or empty bitemporal checkpoint id".into());
        }
        if cp.commit.tx_rev != prev_rev + 1 {
            return Err(format!(
                "bitemporal tx_rev must be sequential (expected {}, got {})",
                prev_rev + 1,
                cp.commit.tx_rev
            ));
        }
        if let Some(pt) = prev_time {
            if cp.commit.tx_time < pt {
                return Err("bitemporal tx_time must be monotonic".into());
            }
        }
        prev_rev = cp.commit.tx_rev;
        prev_time = Some(cp.commit.tx_time);

        if cp.queries.is_empty() || cp.queries.len() > MAX_MEMT_QUERIES_PER_CP {
            return Err("bitemporal checkpoint query count out of range".into());
        }
        for ev in &cp.commit.events {
            match ev {
                VisibleBitemporalEvent::AssertFact {
                    id,
                    valid_interval,
                    supersedes,
                    ..
                } => {
                    validate_valid_interval(valid_interval)?;
                    for s in supersedes {
                        if !bt_defined.contains(s.as_str()) {
                            return Err(format!("bitemporal assert {id} supersedes unknown {s}"));
                        }
                    }
                    if !bt_defined.insert(id.as_str()) {
                        return Err(format!("duplicate bitemporal assertion {id}"));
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
                    if !bt_defined.insert(id.as_str()) {
                        return Err(format!("duplicate bitemporal event id {id}"));
                    }
                    if !bt_defined.contains(target_assertion_id.as_str()) {
                        return Err(format!(
                            "bitemporal event {id} references unknown {target_assertion_id}"
                        ));
                    }
                }
            }
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Report structures
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CorrectionMetrics {
    pub accuracy: Count,
    pub retraction_abstention: Count,
    pub transitive_invalidation: Count,
    pub stale_leakage: Count,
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
    pub future_leakage: Count,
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
    pub key: String,
    pub kind: CorrectionQueryKind,
    pub expected: CorrectionGold,
    pub observed: ArmQueryOutcome,
    pub semantic_correct: bool,
    pub stale_leaked: bool,
    pub provenance_exact: bool,
    pub provenance_unsupported: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitemporalObservation {
    pub checkpoint_id: String,
    pub query_id: String,
    pub entity: String,
    pub predicate: String,
    pub category: BitemporalQueryCategory,
    pub as_of_valid_time: UtcTimestamp,
    pub as_of_tx_time: UtcTimestamp,
    pub as_of_tx_rev: u64,
    pub expected: BitemporalGold,
    pub observed: ArmQueryOutcome,
    pub semantic_correct: bool,
    pub future_leaked: bool,
    pub provenance_exact: bool,
    pub provenance_unsupported: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmReport {
    pub metadata: ArmMetadata,
    pub correction_metrics: CorrectionMetrics,
    pub bitemporal_metrics: BitemporalMetrics,
    pub correction_costs: LatentStateCostMetrics,
    pub bitemporal_costs: LatentStateCostMetrics,
    pub correction_observations: Vec<CorrectionObservation>,
    pub bitemporal_observations: Vec<BitemporalObservation>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeltaEngineVerification {
    pub harness_num_heads: usize,
    pub harness_head_dim: usize,
    pub harness_state_floats: usize,
    pub harness_raw_fp32_bytes: usize,
    pub safetensors_frame_bytes: usize,
    pub max_scalar_f32_diff: f64,
    pub scalar_parity_passed: bool,
    pub safetensors_roundtrip_bit_exact: bool,
    pub commit_false_bit_exact_immutable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NegativeControlResult {
    pub control_id: String,
    pub fault_injected: String,
    pub detected_and_rejected: bool,
    pub observed_detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MemtComparisonReport {
    pub schema: String,
    pub suite_id: String,
    pub default_off_harness: bool,
    pub opt_in_enabled: bool,
    pub physical_telemetry_status: String,
    pub upstream_pin: UpstreamPin,
    pub correction_visible_digest_sha256: String,
    pub bitemporal_visible_digest_sha256: String,
    pub engine_verification: DeltaEngineVerification,
    pub arms: Vec<ArmReport>,
    pub negative_controls: Vec<NegativeControlResult>,
}

// ---------------------------------------------------------------------------
// Scoring helpers (exact denominators, no silent collapsing)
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

fn is_stale_leak(expected: &CorrectionGold, observed: &ArmQueryOutcome) -> bool {
    matches!(expected, CorrectionGold::RetractedAbstain { .. })
        && matches!(
            observed,
            ArmQueryOutcome::Answered(
                SemanticAnswer::Value { .. } | SemanticAnswer::Conflict { .. }
            )
        )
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

fn check_future_leak(
    commits_up_to_current: &[VisibleBitemporalCommit],
    query: &VisibleBitemporalQuery,
    observed: &ArmQueryOutcome,
) -> bool {
    let current_gold = commits_up_to_current.last().map(|last| {
        let mut cur_q = query.clone();
        cur_q.as_of_tx_rev = last.tx_rev;
        cur_q.as_of_tx_time = last.tx_time;
        oracle_bitemporal_answer(commits_up_to_current, &cur_q)
    });
    let Some(cur_gold) = current_gold else {
        return false;
    };
    let hist_gold = oracle_bitemporal_answer(commits_up_to_current, query);
    if hist_gold == cur_gold {
        return false;
    }
    if semantic_matches_bitemporal(&hist_gold, observed) {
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

// ---------------------------------------------------------------------------
// Main evaluator (default-off enforced!)
// ---------------------------------------------------------------------------

pub fn evaluate_memt_latent_state(
    suite: &MemtComparisonSuite,
    config: MemtLatentStateConfig,
) -> Result<MemtComparisonReport, String> {
    if !config.enabled {
        return Err(
            "memt-latent-state comparison is default-off; set MemtLatentStateConfig { enabled: true } to execute"
                .into(),
        );
    }
    validate_suite(suite)?;

    let engine_verification = crate::memt_latent_state_adapters::verify_memt_delta_engine()?;
    let arms = crate::memt_latent_state_adapters::opt_in_arms(config)?;
    let mut arm_reports = Vec::with_capacity(arms.len());

    for mut arm in arms {
        let meta = arm.metadata();
        let mut corr_metrics = CorrectionMetrics::default();
        let mut corr_obs = Vec::new();
        let mut corr_prefix: Vec<VisibleCorrectionEvent> = Vec::new();

        for cp in &suite.correction.checkpoints {
            corr_prefix.extend(cp.events.iter().cloned());
            arm.observe_correction_checkpoint(&cp.events)?;
            for q in &cp.queries {
                let expected = oracle_correction_answer(&corr_prefix, &q.visible.key);
                let observed = arm.query_correction(&q.visible)?;
                let semantic_correct = semantic_matches_correction(&expected, &observed);
                let stale_leaked = is_stale_leak(&expected, &observed);
                let (prov_exact, prov_unsup) = provenance_status_correction(&expected, &observed);

                corr_metrics.accuracy.total += 1;
                corr_metrics.accuracy.hits += usize::from(semantic_correct);

                if matches!(expected, CorrectionGold::RetractedAbstain { .. }) {
                    corr_metrics.retraction_abstention.total += 1;
                    corr_metrics.retraction_abstention.hits += usize::from(semantic_correct);
                    corr_metrics.stale_leakage.total += 1;
                    corr_metrics.stale_leakage.hits += usize::from(stale_leaked);
                }

                if q.kind == CorrectionQueryKind::TransitiveInvalidated {
                    corr_metrics.transitive_invalidation.total += 1;
                    corr_metrics.transitive_invalidation.hits += usize::from(semantic_correct);
                }
                if q.kind == CorrectionQueryKind::PostFixSupersession {
                    corr_metrics.postfix_supersession_refresh.total += 1;
                    corr_metrics.postfix_supersession_refresh.hits += usize::from(semantic_correct);
                }
                if q.kind == CorrectionQueryKind::NeighborControl {
                    corr_metrics.neighbor_preservation.total += 1;
                    corr_metrics.neighbor_preservation.hits += usize::from(semantic_correct);
                }

                if matches!(
                    observed,
                    ArmQueryOutcome::Answered(
                        SemanticAnswer::Value { .. }
                            | SemanticAnswer::RetractedAbstain { .. }
                            | SemanticAnswer::Conflict { .. }
                    )
                ) || (matches!(observed, ArmQueryOutcome::Answered(SemanticAnswer::Unknown))
                    && matches!(expected, CorrectionGold::RetractedAbstain { .. }))
                {
                    corr_metrics.provenance_exact.total += 1;
                    corr_metrics.provenance_exact.hits += usize::from(prov_exact);
                    corr_metrics.provenance_unsupported.total += 1;
                    corr_metrics.provenance_unsupported.hits += usize::from(prov_unsup);
                }

                corr_obs.push(CorrectionObservation {
                    checkpoint_id: cp.id.clone(),
                    query_id: q.visible.id.clone(),
                    key: q.visible.key.clone(),
                    kind: q.kind,
                    expected,
                    observed,
                    semantic_correct,
                    stale_leaked,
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
            arm.observe_bitemporal_commit(&cp.commit)?;
            for q in &cp.queries {
                let expected = oracle_bitemporal_answer(&bt_prefix, &q.visible);
                let observed = arm.query_bitemporal(&q.visible)?;
                let semantic_correct = semantic_matches_bitemporal(&expected, &observed);
                let future_leaked = if q.category == BitemporalQueryCategory::RevisionTimeHistory {
                    check_future_leak(&bt_prefix, &q.visible, &observed)
                } else {
                    false
                };
                let (prov_exact, prov_unsup) = provenance_status_bitemporal(&expected, &observed);

                bt_metrics.overall_accuracy.total += 1;
                bt_metrics.overall_accuracy.hits += usize::from(semantic_correct);

                if matches!(observed, ArmQueryOutcome::UnsupportedHistory { .. }) {
                    bt_metrics.unsupported_queries.total += 1;
                    bt_metrics.unsupported_queries.hits += 1;
                } else {
                    bt_metrics.unsupported_queries.total += 1;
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
                        bt_metrics.future_leakage.total += 1;
                        bt_metrics.future_leakage.hits += usize::from(future_leaked);
                    }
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
                    entity: q.visible.entity.clone(),
                    predicate: q.visible.predicate.clone(),
                    category: q.category,
                    as_of_valid_time: q.visible.as_of_valid_time,
                    as_of_tx_time: q.visible.as_of_tx_time,
                    as_of_tx_rev: q.visible.as_of_tx_rev,
                    expected,
                    observed,
                    semantic_correct,
                    future_leaked,
                    provenance_exact: prov_exact,
                    provenance_unsupported: prov_unsup,
                });
            }
        }

        arm_reports.push(ArmReport {
            metadata: meta,
            correction_metrics: corr_metrics,
            bitemporal_metrics: bt_metrics,
            correction_costs: arm.correction_costs(),
            bitemporal_costs: arm.bitemporal_costs(),
            correction_observations: corr_obs,
            bitemporal_observations: bt_obs,
        });
    }

    let negative_controls =
        crate::memt_latent_state_adapters::run_negative_controls(suite, &arm_reports)?;

    Ok(MemtComparisonReport {
        schema: MEMT_LATENT_REPORT_SCHEMA.into(),
        suite_id: suite.id.clone(),
        default_off_harness: true,
        opt_in_enabled: config.enabled,
        physical_telemetry_status: "unavailable".into(),
        upstream_pin: memt_upstream_pin(),
        correction_visible_digest_sha256: suite.correction.visible_input_digest_sha256(),
        bitemporal_visible_digest_sha256: suite.bitemporal.visible_input_digest_sha256(),
        engine_verification,
        arms: arm_reports,
        negative_controls,
    })
}
