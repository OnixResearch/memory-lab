//! Pure deterministic run-binding verifier, offline metric recomputation,
//! stage-separated cost accounting, and comparison compatibility domain (issue #5).
//! Contains no filesystem, clock, env, network, stdout, or JSON side effects.

use std::collections::{BTreeMap, BTreeSet};

use crate::sha256::sha256_hex;
use crate::Count;

pub const RUN_MANIFEST_SCHEMA: &str = "memory-lab.run-manifest.v1";
pub const RUN_BINDING_SUITE_ID: &str = "run-binding-cost-accounting-v1";
pub const MAX_BOUND_ARTIFACTS: usize = 64;
pub const MAX_BOUND_OBSERVATIONS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceRevisionStatus {
    CleanPinned,
    DirtyWorktree,
    Unknown,
}

impl SourceRevisionStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::CleanPinned => "clean_pinned",
            Self::DirtyWorktree => "dirty_worktree",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceRevisionBinding {
    pub commit: Option<String>,
    pub dirty_worktree: Option<bool>,
    pub status: SourceRevisionStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityStatus {
    Pinned,
    Unknown,
}

impl IdentityStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Pinned => "pinned",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentIdentity {
    pub name: String,
    pub revision: Option<String>,
    pub status: IdentityStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreparationState {
    Cold,
    Warm,
}

impl PreparationState {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Cold => "cold",
            Self::Warm => "warm",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionStatus {
    Complete,
    Partial,
    Failed,
    Unavailable,
    TimedOut,
}

impl ExecutionStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Partial => "partial",
            Self::Failed => "failed",
            Self::Unavailable => "unavailable",
            Self::TimedOut => "timed_out",
        }
    }
}

/// Strictly distinguishes observed zero usage (`Observed { value: 0, .. }`)
/// from unavailable/unmeasured telemetry (`Unavailable`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TelemetryValue {
    Observed {
        value: u64,
        unit: String,
        method: String,
    },
    Unavailable {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageCost {
    pub stage: String,
    pub logical_ops: TelemetryValue,
    pub serialized_bytes: TelemetryValue,
    pub physical_storage_write_bytes: TelemetryValue,
    pub resident_memory_bytes: TelemetryValue,
    pub model_tokens_in: TelemetryValue,
    pub model_tokens_out: TelemetryValue,
    pub energy_millijoules: TelemetryValue,
    pub elapsed_micros: TelemetryValue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CostAccounting {
    pub stages: Vec<StageCost>,
    pub total_attempts: u64,
    pub failed_attempts: u64,
    pub timed_out_attempts: u64,
    pub rejected_attempts: u64,
    pub accepted_outcomes: u64,
    pub total_logical_ops_including_failures: u64,
    pub failed_logical_ops: u64,
    pub total_elapsed_micros_including_failures: TelemetryValue,
}

impl CostAccounting {
    /// Exact integer cost-per-accepted-outcome numerator/denominator pair.
    /// Returns `None` when `accepted_outcomes == 0` so zero denominators stay undefined.
    pub fn logical_ops_per_accepted_outcome(&self) -> Option<(u64, u64)> {
        if self.accepted_outcomes == 0 {
            None
        } else {
            Some((
                self.total_logical_ops_including_failures,
                self.accepted_outcomes,
            ))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactBinding {
    pub relative_path: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolicyConfigBinding {
    pub policy_id: String,
    pub canonical_payload: String,
    pub config_digest_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunBounds {
    pub max_items: u64,
    pub max_context_bytes: u64,
    pub max_time_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmSummaryClaim {
    pub arm_name: String,
    pub accuracy: Count,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetainedObservationRow {
    pub arm_name: String,
    pub checkpoint_id: String,
    pub query_id: String,
    pub correct: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunManifest {
    pub schema: String,
    pub run_id: String,
    pub suite_id: String,
    pub suite_digest_sha256: String,
    pub input_digest_sha256: String,
    pub scorer: ComponentIdentity,
    pub adapter: ComponentIdentity,
    pub backend: ComponentIdentity,
    pub policy_config: PolicyConfigBinding,
    pub source_revision: SourceRevisionBinding,
    pub source_files: BTreeMap<String, String>,
    pub preparation_state: PreparationState,
    pub measurement_boundary: String,
    pub requested_bounds: RunBounds,
    pub execution_status: ExecutionStatus,
    pub expected_observation_count: usize,
    pub claimed_summaries: Vec<ArmSummaryClaim>,
    pub cost_accounting: CostAccounting,
    pub artifacts: Vec<ArtifactBinding>,
}

/// Complete offline bundle passed into the pure verifier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetainedRunInput {
    pub manifest: RunManifest,
    pub complete_marker_present: bool,
    pub complete_marker_bytes: Option<Vec<u8>>,
    pub inputs_bytes: Option<Vec<u8>>,
    pub artifact_bytes: BTreeMap<String, Vec<u8>>,
    pub source_file_bytes: BTreeMap<String, Vec<u8>>,
    pub observations: Vec<RetainedObservationRow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingStatus {
    VerifiedCleanPinned,
    VerifiedUnpinnedOrDirty,
    RejectedIncomplete,
    RejectedTampered,
    RejectedHygiene,
}

impl BindingStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::VerifiedCleanPinned => "verified_clean_pinned",
            Self::VerifiedUnpinnedOrDirty => "verified_unpinned_or_dirty",
            Self::RejectedIncomplete => "rejected_incomplete",
            Self::RejectedTampered => "rejected_tampered",
            Self::RejectedHygiene => "rejected_hygiene",
        }
    }

    pub const fn is_accepted(&self) -> bool {
        matches!(
            self,
            Self::VerifiedCleanPinned | Self::VerifiedUnpinnedOrDirty
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerificationFinding {
    pub code: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunVerificationResult {
    pub run_id: String,
    pub status: BindingStatus,
    pub clean_pinned: bool,
    pub complete_marker_valid: bool,
    pub recomputed_summaries: Vec<ArmSummaryClaim>,
    pub recomputed_observation_count: usize,
    pub verified_artifact_count: usize,
    pub has_unavailable_telemetry: bool,
    pub has_observed_zero_telemetry: bool,
    pub cost_per_accepted_outcome: Option<(u64, u64)>,
    pub findings: Vec<VerificationFinding>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparisonCompatibility {
    pub left_run_id: String,
    pub right_run_id: String,
    pub compatible: bool,
    pub blocking_reasons: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunBindingScenarioOutcome {
    pub scenario_id: String,
    pub expected_status: BindingStatus,
    pub verification: RunVerificationResult,
    pub matched_expectation: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunBindingCompatibilityScenario {
    pub scenario_id: String,
    pub expected_compatible: bool,
    pub result: ComparisonCompatibility,
    pub matched_expectation: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunBindingReport {
    pub suite_id: String,
    pub manifest_schema: String,
    pub scenarios: Vec<RunBindingScenarioOutcome>,
    pub compatibility_checks: Vec<RunBindingCompatibilityScenario>,
    pub verification_accuracy: Count,
    pub compatibility_accuracy: Count,
}

fn contains_hygiene_violation(text: &str) -> Option<&'static str> {
    if text.contains("/home/")
        || text.contains("/Users/")
        || text.contains("/root/")
        || text.contains("/tmp/")
        || text.contains("C:\\")
    {
        return Some("host_path_leak");
    }
    let lower = text.to_ascii_lowercase();
    if lower.contains("bearer ")
        || lower.contains("api_key=")
        || lower.contains("password=")
        || lower.contains("secret_key=")
        || lower.contains("token=")
    {
        return Some("credential_leak");
    }
    None
}

fn check_relative_path(path: &str) -> Result<(), &'static str> {
    if path.is_empty()
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.contains("..")
        || path.contains('\\')
    {
        return Err("invalid_relative_path");
    }
    if let Some(code) = contains_hygiene_violation(path) {
        return Err(code);
    }
    Ok(())
}

fn is_valid_sha256_hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn inspect_telemetry(cost: &CostAccounting) -> (bool, bool) {
    let mut has_unavailable = false;
    let mut has_observed_zero = false;
    let mut check = |tv: &TelemetryValue| match tv {
        TelemetryValue::Unavailable { .. } => has_unavailable = true,
        TelemetryValue::Observed { value: 0, .. } => has_observed_zero = true,
        TelemetryValue::Observed { .. } => {}
    };
    for stage in &cost.stages {
        check(&stage.logical_ops);
        check(&stage.serialized_bytes);
        check(&stage.physical_storage_write_bytes);
        check(&stage.resident_memory_bytes);
        check(&stage.model_tokens_in);
        check(&stage.model_tokens_out);
        check(&stage.energy_millijoules);
        check(&stage.elapsed_micros);
    }
    check(&cost.total_elapsed_micros_including_failures);
    (has_unavailable, has_observed_zero)
}

/// Offline tamper-evident verifier and metric recomputer for a retained run.
pub fn verify_retained_run(input: &RetainedRunInput) -> RunVerificationResult {
    let m = &input.manifest;
    let mut findings = Vec::new();
    let mut hygiene_failed = false;
    let mut incomplete_failed = false;
    let mut tampered_failed = false;
    let mut unpinned_or_dirty = false;

    if m.schema != RUN_MANIFEST_SCHEMA {
        tampered_failed = true;
        findings.push(VerificationFinding {
            code: "invalid_schema".into(),
            detail: format!("expected {}, got {}", RUN_MANIFEST_SCHEMA, m.schema),
        });
    }

    // 1. Hygiene checks: no host paths, no credentials, no path traversal.
    for (field, val) in [
        ("run_id", m.run_id.as_str()),
        ("suite_id", m.suite_id.as_str()),
        (
            "policy_config.policy_id",
            m.policy_config.policy_id.as_str(),
        ),
        (
            "policy_config.canonical_payload",
            m.policy_config.canonical_payload.as_str(),
        ),
        ("measurement_boundary", m.measurement_boundary.as_str()),
        ("scorer.name", m.scorer.name.as_str()),
        ("adapter.name", m.adapter.name.as_str()),
        ("backend.name", m.backend.name.as_str()),
        (
            "scorer.revision",
            m.scorer.revision.as_deref().unwrap_or(""),
        ),
        (
            "adapter.revision",
            m.adapter.revision.as_deref().unwrap_or(""),
        ),
        (
            "backend.revision",
            m.backend.revision.as_deref().unwrap_or(""),
        ),
        (
            "source_revision.commit",
            m.source_revision.commit.as_deref().unwrap_or(""),
        ),
    ] {
        if let Some(code) = contains_hygiene_violation(val) {
            hygiene_failed = true;
            findings.push(VerificationFinding {
                code: code.into(),
                detail: format!("hygiene violation in {field}"),
            });
        }
    }
    for art in &m.artifacts {
        if let Err(code) = check_relative_path(&art.relative_path) {
            hygiene_failed = true;
            findings.push(VerificationFinding {
                code: code.into(),
                detail: format!("invalid artifact path: {}", art.relative_path),
            });
        }
    }
    for rel in m.source_files.keys() {
        if let Err(code) = check_relative_path(rel) {
            hygiene_failed = true;
            findings.push(VerificationFinding {
                code: code.into(),
                detail: format!("invalid source_files path: {rel}"),
            });
        }
    }

    // 2. COMPLETE marker & execution completeness.
    let complete_marker_valid = input.complete_marker_present
        && input
            .complete_marker_bytes
            .as_ref()
            .is_some_and(|b| b.is_empty());
    if !input.complete_marker_present {
        incomplete_failed = true;
        findings.push(VerificationFinding {
            code: "missing_complete_marker".into(),
            detail: "COMPLETE marker is absent; run is incomplete".into(),
        });
    } else if !complete_marker_valid {
        tampered_failed = true;
        findings.push(VerificationFinding {
            code: "non_empty_complete_marker".into(),
            detail: "COMPLETE marker must be empty (0 bytes)".into(),
        });
    }
    if m.execution_status == ExecutionStatus::Partial {
        incomplete_failed = true;
        findings.push(VerificationFinding {
            code: "partial_execution_status".into(),
            detail: "manifest declares partial execution status".into(),
        });
    }

    // 3. Exact policy config SHA-256 verification.
    if !is_valid_sha256_hex(&m.policy_config.config_digest_sha256) {
        tampered_failed = true;
        findings.push(VerificationFinding {
            code: "invalid_config_digest_format".into(),
            detail: "policy_config.config_digest_sha256 is not a 64-hex SHA-256 digest".into(),
        });
    } else {
        let actual_cfg = sha256_hex(m.policy_config.canonical_payload.as_bytes());
        if actual_cfg != m.policy_config.config_digest_sha256 {
            tampered_failed = true;
            findings.push(VerificationFinding {
                code: "config_digest_mismatch".into(),
                detail: format!(
                    "expected {}, computed {actual_cfg}",
                    m.policy_config.config_digest_sha256
                ),
            });
        }
    }

    // 4. Exact inputs.json SHA-256 verification.
    match &input.inputs_bytes {
        None => {
            incomplete_failed = true;
            findings.push(VerificationFinding {
                code: "missing_inputs_bytes".into(),
                detail: "inputs.json bytes are missing".into(),
            });
        }
        Some(bytes) => {
            let actual_inputs = sha256_hex(bytes);
            if actual_inputs != m.input_digest_sha256 {
                tampered_failed = true;
                findings.push(VerificationFinding {
                    code: "input_digest_mismatch".into(),
                    detail: format!(
                        "expected {}, computed {actual_inputs}",
                        m.input_digest_sha256
                    ),
                });
            }
        }
    }

    // 5. Exact source file digests (when present in bundle).
    for (rel, expected_sha) in &m.source_files {
        if !is_valid_sha256_hex(expected_sha) {
            tampered_failed = true;
            findings.push(VerificationFinding {
                code: "invalid_source_digest_format".into(),
                detail: format!("source file {rel} has invalid sha256 format"),
            });
            continue;
        }
        if let Some(bytes) = input.source_file_bytes.get(rel) {
            let actual = sha256_hex(bytes);
            if &actual != expected_sha {
                tampered_failed = true;
                findings.push(VerificationFinding {
                    code: "source_digest_mismatch".into(),
                    detail: format!("source {rel}: expected {expected_sha}, computed {actual}"),
                });
            }
        }
    }

    // 6. Artifact SHA-256 & byte-length verification.
    let mut verified_artifact_count = 0usize;
    let mut seen_artifacts = BTreeSet::new();
    if m.artifacts.len() > MAX_BOUND_ARTIFACTS {
        tampered_failed = true;
        findings.push(VerificationFinding {
            code: "too_many_artifacts".into(),
            detail: format!("artifact count exceeds {MAX_BOUND_ARTIFACTS}"),
        });
    }
    for art in &m.artifacts {
        if !seen_artifacts.insert(art.relative_path.as_str()) {
            tampered_failed = true;
            findings.push(VerificationFinding {
                code: "duplicate_artifact_entry".into(),
                detail: format!("duplicate artifact path {}", art.relative_path),
            });
            continue;
        }
        match input.artifact_bytes.get(&art.relative_path) {
            None => {
                incomplete_failed = true;
                findings.push(VerificationFinding {
                    code: "missing_artifact_file".into(),
                    detail: format!("declared artifact {} is missing", art.relative_path),
                });
            }
            Some(bytes) => {
                let actual_sha = sha256_hex(bytes);
                let actual_len = bytes.len() as u64;
                if actual_sha != art.sha256 || actual_len != art.bytes {
                    tampered_failed = true;
                    findings.push(VerificationFinding {
                        code: "artifact_digest_mismatch".into(),
                        detail: format!(
                            "artifact {}: expected ({}, {}B), computed ({actual_sha}, {actual_len}B)",
                            art.relative_path, art.sha256, art.bytes
                        ),
                    });
                } else {
                    verified_artifact_count += 1;
                }
            }
        }
    }

    // 7. Observation row completeness & offline metric recomputation.
    if input.observations.len() > MAX_BOUND_OBSERVATIONS {
        tampered_failed = true;
        findings.push(VerificationFinding {
            code: "too_many_observations".into(),
            detail: format!("observations exceed {MAX_BOUND_OBSERVATIONS}"),
        });
    }
    if input.observations.len() != m.expected_observation_count {
        tampered_failed = true;
        findings.push(VerificationFinding {
            code: "missing_or_extra_observation_rows".into(),
            detail: format!(
                "expected {} observation rows, found {}",
                m.expected_observation_count,
                input.observations.len()
            ),
        });
    }

    let mut seen_slots = BTreeSet::new();
    let mut recomputed_map: BTreeMap<String, Count> = BTreeMap::new();
    for row in &input.observations {
        let slot = (
            row.arm_name.as_str(),
            row.checkpoint_id.as_str(),
            row.query_id.as_str(),
        );
        if !seen_slots.insert(slot) {
            tampered_failed = true;
            findings.push(VerificationFinding {
                code: "duplicate_observation_slot".into(),
                detail: format!(
                    "duplicate observation ({}, {}, {})",
                    row.arm_name, row.checkpoint_id, row.query_id
                ),
            });
        }
        let entry = recomputed_map.entry(row.arm_name.clone()).or_default();
        entry.total += 1;
        entry.hits += usize::from(row.correct);
    }

    let recomputed_summaries: Vec<ArmSummaryClaim> = recomputed_map
        .iter()
        .map(|(arm_name, accuracy)| ArmSummaryClaim {
            arm_name: arm_name.clone(),
            accuracy: accuracy.clone(),
        })
        .collect();

    let mut claimed_map: BTreeMap<String, Count> = BTreeMap::new();
    for claim in &m.claimed_summaries {
        if claimed_map
            .insert(claim.arm_name.clone(), claim.accuracy.clone())
            .is_some()
        {
            tampered_failed = true;
            findings.push(VerificationFinding {
                code: "duplicate_claimed_summary".into(),
                detail: format!("duplicate claimed arm summary for {}", claim.arm_name),
            });
        }
    }
    if claimed_map != recomputed_map {
        tampered_failed = true;
        findings.push(VerificationFinding {
            code: "recomputed_summary_mismatch".into(),
            detail: format!(
                "claimed arm summaries ({}) do not match offline recomputed counts ({})",
                claimed_map.len(),
                recomputed_map.len()
            ),
        });
    }

    // 8. Source & backend pinning cleanliness (dirty / unknown cannot masquerade as clean pinned).
    match m.source_revision.status {
        SourceRevisionStatus::CleanPinned => {
            if m.source_revision
                .commit
                .as_deref()
                .is_none_or(|c| c.len() < 7)
                || m.source_revision.dirty_worktree != Some(false)
            {
                unpinned_or_dirty = true;
                findings.push(VerificationFinding {
                    code: "inconsistent_clean_pin_declaration".into(),
                    detail: "clean_pinned requires a commit revision and dirty_worktree=false"
                        .into(),
                });
            }
        }
        SourceRevisionStatus::DirtyWorktree => {
            unpinned_or_dirty = true;
            findings.push(VerificationFinding {
                code: "dirty_worktree_unpinned".into(),
                detail:
                    "source_revision declares dirty_worktree; cannot masquerade as clean pinned"
                        .into(),
            });
        }
        SourceRevisionStatus::Unknown => {
            unpinned_or_dirty = true;
            findings.push(VerificationFinding {
                code: "unknown_source_revision".into(),
                detail: "source_revision is unknown; cannot masquerade as clean pinned".into(),
            });
        }
    }

    if m.backend.status == IdentityStatus::Unknown || m.backend.revision.is_none() {
        unpinned_or_dirty = true;
        findings.push(VerificationFinding {
            code: "unknown_backend_identity".into(),
            detail: "backend identity or revision is unknown".into(),
        });
    }
    if m.adapter.status == IdentityStatus::Unknown || m.adapter.revision.is_none() {
        unpinned_or_dirty = true;
        findings.push(VerificationFinding {
            code: "unknown_adapter_identity".into(),
            detail: "adapter identity or revision is unknown".into(),
        });
    }

    let status = if hygiene_failed {
        BindingStatus::RejectedHygiene
    } else if tampered_failed {
        BindingStatus::RejectedTampered
    } else if incomplete_failed {
        BindingStatus::RejectedIncomplete
    } else if unpinned_or_dirty {
        BindingStatus::VerifiedUnpinnedOrDirty
    } else {
        BindingStatus::VerifiedCleanPinned
    };

    let (has_unavailable_telemetry, has_observed_zero_telemetry) =
        inspect_telemetry(&m.cost_accounting);

    RunVerificationResult {
        run_id: m.run_id.clone(),
        status,
        clean_pinned: status == BindingStatus::VerifiedCleanPinned,
        complete_marker_valid,
        recomputed_summaries,
        recomputed_observation_count: input.observations.len(),
        verified_artifact_count,
        has_unavailable_telemetry,
        has_observed_zero_telemetry,
        cost_per_accepted_outcome: m.cost_accounting.logical_ops_per_accepted_outcome(),
        findings,
    }
}

/// Gate comparative claims between two retained runs based on actual task,
/// input, scorer, preparation state, and measurement boundary alignment.
pub fn check_comparison_compatibility(
    left: &RetainedRunInput,
    left_verdict: &RunVerificationResult,
    right: &RetainedRunInput,
    right_verdict: &RunVerificationResult,
) -> ComparisonCompatibility {
    let mut blocking_reasons = Vec::new();
    let mut warnings = Vec::new();

    if !left_verdict.status.is_accepted() {
        blocking_reasons.push(format!(
            "left run {} failed verification ({})",
            left.manifest.run_id,
            left_verdict.status.as_str()
        ));
    }
    if !right_verdict.status.is_accepted() {
        blocking_reasons.push(format!(
            "right run {} failed verification ({})",
            right.manifest.run_id,
            right_verdict.status.as_str()
        ));
    }
    if left.manifest.suite_id != right.manifest.suite_id {
        blocking_reasons.push(format!(
            "suite_id mismatch: {} vs {}",
            left.manifest.suite_id, right.manifest.suite_id
        ));
    }
    if left.manifest.input_digest_sha256 != right.manifest.input_digest_sha256 {
        blocking_reasons.push("input_digest_sha256 mismatch across compared runs".into());
    }
    if left.manifest.scorer != right.manifest.scorer {
        blocking_reasons.push("scorer identity mismatch across compared runs".into());
    }
    if left.manifest.preparation_state != right.manifest.preparation_state {
        blocking_reasons.push(format!(
            "preparation_state mismatch: {} vs {}",
            left.manifest.preparation_state.as_str(),
            right.manifest.preparation_state.as_str()
        ));
    }
    if left.manifest.measurement_boundary != right.manifest.measurement_boundary {
        blocking_reasons.push(format!(
            "measurement_boundary mismatch: {} vs {}",
            left.manifest.measurement_boundary, right.manifest.measurement_boundary
        ));
    }
    if !left_verdict.clean_pinned || !right_verdict.clean_pinned {
        warnings.push(
            "at least one compared run is unpinned or from a dirty worktree; cannot publish as clean pinned comparison".into(),
        );
    }

    ComparisonCompatibility {
        left_run_id: left.manifest.run_id.clone(),
        right_run_id: right.manifest.run_id.clone(),
        compatible: blocking_reasons.is_empty(),
        blocking_reasons,
        warnings,
    }
}

/// Helper constructing a clean, self-consistent synthetic retained run for testing
/// and canonical qualification controls.
pub fn build_clean_reference_run(
    run_id: &str,
    preparation_state: PreparationState,
    measurement_boundary: &str,
) -> RetainedRunInput {
    let inputs_bytes =
        br#"{"schema":"memory-lab.inputs.v1","suite_id":"correction-retraction-v1","queries":4}"#
            .to_vec();
    let results_bytes = br#"{"schema":"memory-lab.report.v1","rows":4,"hits":3}"#.to_vec();
    let summary_bytes = b"# Synthetic summary\n\nAccuracy: 3/4\n".to_vec();
    let source_bytes = b"// pinned reference core source\n".to_vec();
    let policy_payload = format!(
        "policy=active-records;budget_bytes=4096;prep={}",
        preparation_state.as_str()
    );

    let input_digest = sha256_hex(&inputs_bytes);
    let config_digest = sha256_hex(policy_payload.as_bytes());
    let suite_digest = sha256_hex(b"correction-retraction-v1:canonical-spec");
    let source_digest = sha256_hex(&source_bytes);

    let mut source_files = BTreeMap::new();
    source_files.insert("src/lib.rs".into(), source_digest);
    let mut source_file_bytes = BTreeMap::new();
    source_file_bytes.insert("src/lib.rs".into(), source_bytes);

    let artifacts = vec![
        ArtifactBinding {
            relative_path: "inputs.json".into(),
            sha256: input_digest.clone(),
            bytes: inputs_bytes.len() as u64,
        },
        ArtifactBinding {
            relative_path: "results.json".into(),
            sha256: sha256_hex(&results_bytes),
            bytes: results_bytes.len() as u64,
        },
        ArtifactBinding {
            relative_path: "summary.md".into(),
            sha256: sha256_hex(&summary_bytes),
            bytes: summary_bytes.len() as u64,
        },
        ArtifactBinding {
            relative_path: "COMPLETE".into(),
            sha256: sha256_hex(b""),
            bytes: 0,
        },
    ];

    let mut artifact_bytes = BTreeMap::new();
    artifact_bytes.insert("inputs.json".into(), inputs_bytes.clone());
    artifact_bytes.insert("results.json".into(), results_bytes);
    artifact_bytes.insert("summary.md".into(), summary_bytes);
    artifact_bytes.insert("COMPLETE".into(), Vec::new());

    let observations = vec![
        RetainedObservationRow {
            arm_name: "active-records".into(),
            checkpoint_id: "cp-1".into(),
            query_id: "city".into(),
            correct: true,
        },
        RetainedObservationRow {
            arm_name: "active-records".into(),
            checkpoint_id: "cp-1".into(),
            query_id: "color".into(),
            correct: true,
        },
        RetainedObservationRow {
            arm_name: "active-records".into(),
            checkpoint_id: "cp-2".into(),
            query_id: "city".into(),
            correct: true,
        },
        RetainedObservationRow {
            arm_name: "active-records".into(),
            checkpoint_id: "cp-2".into(),
            query_id: "missing".into(),
            correct: false,
        },
    ];

    let stages = vec![
        StageCost {
            stage: "ingestion".into(),
            logical_ops: TelemetryValue::Observed {
                value: 12,
                unit: "ops".into(),
                method: "deterministic_counter".into(),
            },
            serialized_bytes: TelemetryValue::Observed {
                value: 512,
                unit: "bytes".into(),
                method: "exact_payload_len".into(),
            },
            physical_storage_write_bytes: TelemetryValue::Unavailable {
                reason: "in_memory_synthetic_run".into(),
            },
            resident_memory_bytes: TelemetryValue::Unavailable {
                reason: "no_rss_sampler_attached".into(),
            },
            model_tokens_in: TelemetryValue::Observed {
                value: 0,
                unit: "tokens".into(),
                method: "model_free_deterministic".into(),
            },
            model_tokens_out: TelemetryValue::Observed {
                value: 0,
                unit: "tokens".into(),
                method: "model_free_deterministic".into(),
            },
            energy_millijoules: TelemetryValue::Unavailable {
                reason: "no_hardware_power_meter".into(),
            },
            elapsed_micros: TelemetryValue::Unavailable {
                reason: "deterministic_wallclock_disabled".into(),
            },
        },
        StageCost {
            stage: "retrieval".into(),
            logical_ops: TelemetryValue::Observed {
                value: 6,
                unit: "ops".into(),
                method: "deterministic_counter".into(),
            },
            serialized_bytes: TelemetryValue::Observed {
                value: 256,
                unit: "bytes".into(),
                method: "exact_payload_len".into(),
            },
            physical_storage_write_bytes: TelemetryValue::Observed {
                value: 0,
                unit: "bytes".into(),
                method: "read_only_stage".into(),
            },
            resident_memory_bytes: TelemetryValue::Unavailable {
                reason: "no_rss_sampler_attached".into(),
            },
            model_tokens_in: TelemetryValue::Observed {
                value: 0,
                unit: "tokens".into(),
                method: "model_free_deterministic".into(),
            },
            model_tokens_out: TelemetryValue::Observed {
                value: 0,
                unit: "tokens".into(),
                method: "model_free_deterministic".into(),
            },
            energy_millijoules: TelemetryValue::Unavailable {
                reason: "no_hardware_power_meter".into(),
            },
            elapsed_micros: TelemetryValue::Unavailable {
                reason: "deterministic_wallclock_disabled".into(),
            },
        },
        StageCost {
            stage: "reader_inference".into(),
            logical_ops: TelemetryValue::Observed {
                value: 4,
                unit: "ops".into(),
                method: "deterministic_counter".into(),
            },
            serialized_bytes: TelemetryValue::Observed {
                value: 192,
                unit: "bytes".into(),
                method: "exact_payload_len".into(),
            },
            physical_storage_write_bytes: TelemetryValue::Observed {
                value: 0,
                unit: "bytes".into(),
                method: "read_only_stage".into(),
            },
            resident_memory_bytes: TelemetryValue::Unavailable {
                reason: "no_rss_sampler_attached".into(),
            },
            model_tokens_in: TelemetryValue::Observed {
                value: 0,
                unit: "tokens".into(),
                method: "model_free_deterministic".into(),
            },
            model_tokens_out: TelemetryValue::Observed {
                value: 0,
                unit: "tokens".into(),
                method: "model_free_deterministic".into(),
            },
            energy_millijoules: TelemetryValue::Unavailable {
                reason: "no_hardware_power_meter".into(),
            },
            elapsed_micros: TelemetryValue::Unavailable {
                reason: "deterministic_wallclock_disabled".into(),
            },
        },
    ];

    RetainedRunInput {
        manifest: RunManifest {
            schema: RUN_MANIFEST_SCHEMA.into(),
            run_id: run_id.into(),
            suite_id: "correction-retraction-v1".into(),
            suite_digest_sha256: suite_digest,
            input_digest_sha256: input_digest,
            scorer: ComponentIdentity {
                name: "memory-lab-replay-oracle".into(),
                revision: Some("v1".into()),
                status: IdentityStatus::Pinned,
            },
            adapter: ComponentIdentity {
                name: "active-records".into(),
                revision: Some("synthetic-v1".into()),
                status: IdentityStatus::Pinned,
            },
            backend: ComponentIdentity {
                name: "synthetic-in-memory".into(),
                revision: Some("synthetic-v1".into()),
                status: IdentityStatus::Pinned,
            },
            policy_config: PolicyConfigBinding {
                policy_id: "active-records-default".into(),
                canonical_payload: policy_payload,
                config_digest_sha256: config_digest,
            },
            source_revision: SourceRevisionBinding {
                commit: Some("f36844ac0000".into()),
                dirty_worktree: Some(false),
                status: SourceRevisionStatus::CleanPinned,
            },
            source_files,
            preparation_state,
            measurement_boundary: measurement_boundary.into(),
            requested_bounds: RunBounds {
                max_items: 256,
                max_context_bytes: 4096,
                max_time_ms: 5000,
            },
            execution_status: ExecutionStatus::Complete,
            expected_observation_count: observations.len(),
            claimed_summaries: vec![ArmSummaryClaim {
                arm_name: "active-records".into(),
                accuracy: Count { hits: 3, total: 4 },
            }],
            cost_accounting: CostAccounting {
                stages,
                total_attempts: 5,
                failed_attempts: 1,
                timed_out_attempts: 0,
                rejected_attempts: 0,
                accepted_outcomes: 3,
                total_logical_ops_including_failures: 27,
                failed_logical_ops: 5,
                total_elapsed_micros_including_failures: TelemetryValue::Unavailable {
                    reason: "deterministic_wallclock_disabled".into(),
                },
            },
            artifacts,
        },
        complete_marker_present: true,
        complete_marker_bytes: Some(Vec::new()),
        inputs_bytes: Some(inputs_bytes),
        artifact_bytes,
        source_file_bytes,
        observations,
    }
}

/// Evaluate the deterministic canonical run-binding & cost-accounting qualification suite.
pub fn evaluate_run_binding_suite() -> RunBindingReport {
    let clean_cold = build_clean_reference_run(
        "run-clean-pinned-cold",
        PreparationState::Cold,
        "logical-e2e-v1",
    );
    let clean_cold_peer = build_clean_reference_run(
        "run-clean-pinned-cold-peer",
        PreparationState::Cold,
        "logical-e2e-v1",
    );
    let clean_warm = build_clean_reference_run(
        "run-clean-pinned-warm",
        PreparationState::Warm,
        "logical-e2e-v1",
    );
    let clean_diff_boundary = build_clean_reference_run(
        "run-clean-diff-boundary",
        PreparationState::Cold,
        "retrieval-only-v1",
    );

    let mut dirty_worktree = build_clean_reference_run(
        "run-dirty-worktree",
        PreparationState::Cold,
        "logical-e2e-v1",
    );
    dirty_worktree.manifest.source_revision = SourceRevisionBinding {
        commit: Some("f36844ac0000".into()),
        dirty_worktree: Some(true),
        status: SourceRevisionStatus::DirtyWorktree,
    };

    let mut unknown_backend = build_clean_reference_run(
        "run-unknown-backend",
        PreparationState::Cold,
        "logical-e2e-v1",
    );
    unknown_backend.manifest.backend = ComponentIdentity {
        name: "unidentified-backend".into(),
        revision: None,
        status: IdentityStatus::Unknown,
    };

    let mut modified_inputs = build_clean_reference_run(
        "run-tampered-inputs",
        PreparationState::Cold,
        "logical-e2e-v1",
    );
    modified_inputs.inputs_bytes = Some(b"{\"tampered\":true}".to_vec());

    let mut missing_row = build_clean_reference_run(
        "run-missing-observation-row",
        PreparationState::Cold,
        "logical-e2e-v1",
    );
    missing_row.observations.pop();

    let mut tampered_summary = build_clean_reference_run(
        "run-tampered-summary-metric",
        PreparationState::Cold,
        "logical-e2e-v1",
    );
    tampered_summary.manifest.claimed_summaries[0].accuracy = Count { hits: 4, total: 4 };

    let mut tampered_artifact = build_clean_reference_run(
        "run-tampered-artifact-hash",
        PreparationState::Cold,
        "logical-e2e-v1",
    );
    tampered_artifact
        .artifact_bytes
        .insert("summary.md".into(), b"# Altered summary\n".to_vec());

    let mut tampered_config = build_clean_reference_run(
        "run-tampered-policy-config",
        PreparationState::Cold,
        "logical-e2e-v1",
    );
    tampered_config.manifest.policy_config.canonical_payload =
        "policy=latest-assertion;budget_bytes=999999".into();

    let mut missing_complete = build_clean_reference_run(
        "run-missing-complete-marker",
        PreparationState::Cold,
        "logical-e2e-v1",
    );
    missing_complete.complete_marker_present = false;
    missing_complete.complete_marker_bytes = None;

    let mut host_path_leak = build_clean_reference_run(
        "run-host-path-leak",
        PreparationState::Cold,
        "logical-e2e-v1",
    );
    host_path_leak.manifest.policy_config.canonical_payload =
        "cache=/home/private/user/cache".into();

    let scenario_defs = [
        (
            "clean-pinned-pass",
            BindingStatus::VerifiedCleanPinned,
            &clean_cold,
        ),
        (
            "dirty-worktree-flagged-unpinned",
            BindingStatus::VerifiedUnpinnedOrDirty,
            &dirty_worktree,
        ),
        (
            "unknown-backend-flagged-unpinned",
            BindingStatus::VerifiedUnpinnedOrDirty,
            &unknown_backend,
        ),
        (
            "modified-inputs-rejected",
            BindingStatus::RejectedTampered,
            &modified_inputs,
        ),
        (
            "missing-observation-row-rejected",
            BindingStatus::RejectedTampered,
            &missing_row,
        ),
        (
            "tampered-summary-metric-rejected",
            BindingStatus::RejectedTampered,
            &tampered_summary,
        ),
        (
            "mismatched-artifact-sha256-rejected",
            BindingStatus::RejectedTampered,
            &tampered_artifact,
        ),
        (
            "tampered-policy-config-rejected",
            BindingStatus::RejectedTampered,
            &tampered_config,
        ),
        (
            "missing-complete-marker-rejected",
            BindingStatus::RejectedIncomplete,
            &missing_complete,
        ),
        (
            "host-path-hygiene-violation-rejected",
            BindingStatus::RejectedHygiene,
            &host_path_leak,
        ),
    ];

    let mut scenarios = Vec::with_capacity(scenario_defs.len());
    let mut verification_accuracy = Count::default();
    for (scenario_id, expected_status, run) in scenario_defs {
        let verification = verify_retained_run(run);
        let matched = verification.status == expected_status;
        verification_accuracy.total += 1;
        verification_accuracy.hits += usize::from(matched);
        scenarios.push(RunBindingScenarioOutcome {
            scenario_id: scenario_id.into(),
            expected_status,
            verification,
            matched_expectation: matched,
        });
    }

    let v_cold = verify_retained_run(&clean_cold);
    let v_cold_peer = verify_retained_run(&clean_cold_peer);
    let v_warm = verify_retained_run(&clean_warm);
    let v_diff_boundary = verify_retained_run(&clean_diff_boundary);
    let v_tampered = verify_retained_run(&tampered_summary);

    let compat_defs = [
        (
            "matched-cold-same-boundary-allowed",
            true,
            check_comparison_compatibility(&clean_cold, &v_cold, &clean_cold_peer, &v_cold_peer),
        ),
        (
            "cold-vs-warm-blocked",
            false,
            check_comparison_compatibility(&clean_cold, &v_cold, &clean_warm, &v_warm),
        ),
        (
            "different-measurement-boundary-blocked",
            false,
            check_comparison_compatibility(
                &clean_cold,
                &v_cold,
                &clean_diff_boundary,
                &v_diff_boundary,
            ),
        ),
        (
            "tampered-run-comparison-blocked",
            false,
            check_comparison_compatibility(&clean_cold, &v_cold, &tampered_summary, &v_tampered),
        ),
    ];

    let mut compatibility_checks = Vec::with_capacity(compat_defs.len());
    let mut compatibility_accuracy = Count::default();
    for (scenario_id, expected_compatible, result) in compat_defs {
        let matched = result.compatible == expected_compatible;
        compatibility_accuracy.total += 1;
        compatibility_accuracy.hits += usize::from(matched);
        compatibility_checks.push(RunBindingCompatibilityScenario {
            scenario_id: scenario_id.into(),
            expected_compatible,
            result,
            matched_expectation: matched,
        });
    }

    RunBindingReport {
        suite_id: RUN_BINDING_SUITE_ID.into(),
        manifest_schema: RUN_MANIFEST_SCHEMA.into(),
        scenarios,
        compatibility_checks,
        verification_accuracy,
        compatibility_accuracy,
    }
}
