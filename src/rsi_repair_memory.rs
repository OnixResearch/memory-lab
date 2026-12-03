//! Pure deterministic RSI failure-pattern memory store, typed control-arm
//! retrieval (`Active`, `PlaceboShuffled`, `None`), and paired A/B lift receipt
//! evaluator for `noble-ssa/0` multi-agent repair swarms.
//!
//! Strictly pure functional core: zero filesystem, clock, env, network, stdout,
//! or JSON serialization side effects. All collections are explicitly bounded,
//! all dispatches use exhaustive typed enums, and zero `unwrap()`/`panic!()`
//! paths exist in production code.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::sha256::sha256_hex;

pub const RSI_REPAIR_MEMORY_SUITE_ID: &str = "rsi-repair-pattern-memory-ab-v1";
pub const REPAIR_PATTERN_STORE_SCHEMA: &str = "memory-lab.rsi-repair-pattern-store.v1";
pub const REPAIR_MEMORY_RETRIEVAL_REQUEST_SCHEMA: &str =
    "memory-lab.rsi-repair-retrieval-request.v1";
pub const REPAIR_MEMORY_RETRIEVAL_REPORT_SCHEMA: &str = "memory-lab.rsi-repair-retrieval-report.v1";
pub const REPAIR_MEMORY_AB_INPUT_SCHEMA: &str = "memory-lab.rsi-repair-ab-input.v1";
pub const REPAIR_MEMORY_AB_RECEIPT_SCHEMA: &str = "memory-lab.rsi-repair-ab-receipt.v1";
pub const REPAIR_MEMORY_BENCHMARK_INPUTS_SCHEMA: &str =
    "memory-lab.rsi-repair-memory-benchmark-inputs.v1";
pub const REPAIR_MEMORY_BENCHMARK_REPORT_SCHEMA: &str =
    "memory-lab.rsi-repair-memory-benchmark-report.v1";

pub const MAX_STORE_ENTRIES: usize = 512;
pub const MAX_EXCLUDED_FINGERPRINTS: usize = 2_048;
pub const MAX_EXCLUDED_TASK_IDS: usize = 2_048;
pub const MAX_EXCLUDED_FAMILIES: usize = 512;
pub const MAX_RETRIEVAL_TOP_K: usize = 16;
pub const MAX_BATCH_QUERIES: usize = 512;
pub const MAX_EVAL_TASKS: usize = 512;
pub const MAX_FIELD_BYTES: usize = 512;
pub const MAX_BUG_SIGNATURE_TOKENS: usize = 64;

const HIDDEN_LEAKAGE_MARKERS: [&str; 9] = [
    "hidden_expected",
    "hidden_vectors",
    "hidden_oracle",
    "hidden_checks",
    "hidden_test",
    "hidden_passed",
    "hidden_ok",
    "reference_fixed_sha256",
    "private_expected",
];

const HYGIENE_FORBIDDEN_MARKERS: [&str; 9] = [
    "/home/",
    "/Users/",
    "/root/",
    "/nix/store/",
    "<think>",
    "</think>",
    "BEGIN PRIVATE KEY",
    "ghp_",
    "sk-",
];

// ---------------------------------------------------------------------------
// Exhaustive Typed Enums & Validated Domain Newtypes
// ---------------------------------------------------------------------------

/// Exhaustive control-arm selector for RSI repair-pattern memory experiments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MemoryArm {
    /// Content-aligned top-k retrieval from verified DEV self-recoveries.
    Active,
    /// Deterministic matched-k shuffled placebo drawn from the same store,
    /// maximally disjoint from Active hits to isolate semantic lift from
    /// prompt-length or formatting effects.
    PlaceboShuffled,
    /// Memory disabled (always retrieves 0 entries, 0 context bytes).
    None,
}

impl MemoryArm {
    pub const ALL: [Self; 3] = [Self::Active, Self::PlaceboShuffled, Self::None];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::PlaceboShuffled => "placebo_shuffled",
            Self::None => "none",
        }
    }

    pub fn parse_wire(raw: &str) -> Result<Self, RepairMemoryError> {
        let norm = raw.trim().to_ascii_lowercase();
        match norm.as_str() {
            "active" => Ok(Self::Active),
            "placebo_shuffled" => Ok(Self::PlaceboShuffled),
            "none" => Ok(Self::None),
            _ => Err(RepairMemoryError::InvalidMemoryArm {
                raw: raw.to_string(),
            }),
        }
    }
}

/// Exhaustive split taxonomy enforcing 0% DEV -> EVAL/VAL/ANCHOR/LOCKBOX overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PatternSplit {
    DevBootstrap,
    DevSelfRecovery,
    DevMined,
    EvalSwarm,
    EvalEdit,
    Val,
    Anchor,
    Lockbox,
}

impl PatternSplit {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DevBootstrap => "DEV_BOOTSTRAP",
            Self::DevSelfRecovery => "DEV_SELF_RECOVERY",
            Self::DevMined => "DEV_MINED",
            Self::EvalSwarm => "EVAL_SWARM",
            Self::EvalEdit => "EVAL_EDIT",
            Self::Val => "VAL",
            Self::Anchor => "ANCHOR",
            Self::Lockbox => "LOCKBOX",
        }
    }

    /// Only verified DEV splits may ever enter `RepairPatternStore`.
    #[must_use]
    pub const fn is_dev_allowed(self) -> bool {
        match self {
            Self::DevBootstrap | Self::DevSelfRecovery | Self::DevMined => true,
            Self::EvalSwarm | Self::EvalEdit | Self::Val | Self::Anchor | Self::Lockbox => false,
        }
    }

    /// Held-out splits eligible for paired A/B lift evaluation.
    #[must_use]
    pub const fn is_held_out_eval(self) -> bool {
        !self.is_dev_allowed()
    }

    pub fn parse_wire(raw: &str) -> Result<Self, RepairMemoryError> {
        let norm = raw.trim().to_ascii_uppercase();
        match norm.as_str() {
            "DEV_BOOTSTRAP" => Ok(Self::DevBootstrap),
            "DEV_SELF_RECOVERY" | "DEV" => Ok(Self::DevSelfRecovery),
            "DEV_MINED" => Ok(Self::DevMined),
            "EVAL_SWARM" | "EVAL" => Ok(Self::EvalSwarm),
            "EVAL_EDIT" => Ok(Self::EvalEdit),
            "VAL" => Ok(Self::Val),
            "ANCHOR" => Ok(Self::Anchor),
            "LOCKBOX" => Ok(Self::Lockbox),
            _ => Err(RepairMemoryError::InvalidSplitTag {
                raw: raw.to_string(),
            }),
        }
    }
}

/// Exhaustive `noble-ssa/0` verifier error-code taxonomy matching `rsi-lab`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RepairErrorCode {
    SsaParse,
    SsaRedef,
    SsaUndefVar,
    SsaBadOp,
    SsaMissingRet,
    SsaPublicFail,
    SsaHiddenFail,
}

impl RepairErrorCode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SsaParse => "E_SSA_PARSE",
            Self::SsaRedef => "E_SSA_REDEF",
            Self::SsaUndefVar => "E_SSA_UNDEF_VAR",
            Self::SsaBadOp => "E_SSA_BAD_OP",
            Self::SsaMissingRet => "E_SSA_MISSING_RET",
            Self::SsaPublicFail => "E_SSA_PUBLIC_FAIL",
            Self::SsaHiddenFail => "E_SSA_HIDDEN_FAIL",
        }
    }

    pub fn parse_wire(raw: &str) -> Result<Self, RepairMemoryError> {
        match raw.trim() {
            "E_SSA_PARSE" => Ok(Self::SsaParse),
            "E_SSA_REDEF" => Ok(Self::SsaRedef),
            "E_SSA_UNDEF_VAR" => Ok(Self::SsaUndefVar),
            "E_SSA_BAD_OP" => Ok(Self::SsaBadOp),
            "E_SSA_MISSING_RET" => Ok(Self::SsaMissingRet),
            "E_SSA_PUBLIC_FAIL" => Ok(Self::SsaPublicFail),
            "E_SSA_HIDDEN_FAIL" => Ok(Self::SsaHiddenFail),
            _ => Err(RepairMemoryError::InvalidErrorCode {
                raw: raw.to_string(),
            }),
        }
    }
}

/// Exhaustive verdict for a paired 3-arm (`Active` vs `PlaceboShuffled` vs `None`) A/B receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MemoryLiftVerdict {
    /// Zero overlap, zero hidden leakage, and `Active` strictly beats both
    /// `None` and `PlaceboShuffled` on paired net gains.
    VerifiedMemoryLift,
    /// Zero overlap and zero hidden leakage; `Active` beats `None` but does
    /// not beat `PlaceboShuffled`, indicating formatting/length confound.
    PlaceboConfounded,
    /// Zero overlap and zero hidden leakage; `Active` shows zero net gain or
    /// regresses relative to `None`.
    NoLiftOrRegression,
    /// Fail-closed: overlap with held-out eval/lockbox or hidden-test leakage
    /// invalidates the experiment.
    FailClosedLeakage,
}

impl MemoryLiftVerdict {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VerifiedMemoryLift => "VERIFIED_MEMORY_LIFT",
            Self::PlaceboConfounded => "PLACEBO_CONFOUNDED",
            Self::NoLiftOrRegression => "NO_LIFT_OR_REGRESSION",
            Self::FailClosedLeakage => "FAIL_CLOSED_LEAKAGE",
        }
    }

    #[must_use]
    pub const fn custody_clean(self) -> bool {
        match self {
            Self::VerifiedMemoryLift | Self::PlaceboConfounded | Self::NoLiftOrRegression => true,
            Self::FailClosedLeakage => false,
        }
    }
}

/// Exhaustive leakage violation categories recorded in fail-closed receipts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LeakageKind {
    NonDevSplitEntry,
    ExcludedFingerprintOverlap,
    ExcludedTaskIdOverlap,
    ExcludedFamilyOverlap,
    EvalTaskFingerprintOverlap,
    EvalTaskIdOverlap,
    HiddenTestLeakage,
    HostPathOrSecretLeak,
    UnknownRetrievedEntry,
    NonEmptyNoneArmRetrieval,
    DevSplitUsedAsEval,
}

impl LeakageKind {
    #[must_use]
    pub const fn error_code(self) -> &'static str {
        match self {
            Self::NonDevSplitEntry => "E_MEM_NON_DEV_SPLIT",
            Self::ExcludedFingerprintOverlap => "E_MEM_OVERLAP_FINGERPRINT",
            Self::ExcludedTaskIdOverlap => "E_MEM_OVERLAP_TASK_ID",
            Self::ExcludedFamilyOverlap => "E_MEM_OVERLAP_FAMILY",
            Self::EvalTaskFingerprintOverlap => "E_MEM_EVAL_FINGERPRINT_LEAK",
            Self::EvalTaskIdOverlap => "E_MEM_EVAL_TASK_ID_LEAK",
            Self::HiddenTestLeakage => "E_MEM_HIDDEN_LEAKAGE",
            Self::HostPathOrSecretLeak => "E_MEM_HYGIENE_LEAK",
            Self::UnknownRetrievedEntry => "E_MEM_UNKNOWN_RETRIEVED_ID",
            Self::NonEmptyNoneArmRetrieval => "E_MEM_NONE_ARM_NONEMPTY",
            Self::DevSplitUsedAsEval => "E_MEM_DEV_USED_AS_EVAL",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeakageViolation {
    pub kind: LeakageKind,
    pub subject_id: String,
    pub detail: String,
}

/// Typed, exhaustive error enum for all store, retrieval, and receipt invariants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RepairMemoryError {
    NonDevSplitRejected {
        entry_id: String,
        split: PatternSplit,
    },
    ExcludedFingerprintOverlap {
        entry_id: String,
        fingerprint: String,
    },
    ExcludedTaskIdOverlap {
        entry_id: String,
        task_id: String,
    },
    ExcludedFamilyOverlap {
        entry_id: String,
        family: String,
    },
    HiddenLeakageDetected {
        field: &'static str,
        marker: &'static str,
    },
    HostPathOrSecretLeak {
        field: &'static str,
        marker: &'static str,
    },
    StoreCapacityExceeded {
        max_entries: usize,
    },
    InvalidStoreCapacity {
        requested: usize,
        max_entries: usize,
    },
    ExclusionCapacityExceeded {
        kind: &'static str,
        max_items: usize,
    },
    DuplicateEntryId {
        entry_id: String,
    },
    DuplicateEvalTaskId {
        task_id: String,
    },
    EmptyField {
        field: &'static str,
    },
    FieldTooLong {
        field: &'static str,
        max_bytes: usize,
    },
    InvalidFingerprint {
        field: &'static str,
    },
    InvalidSplitTag {
        raw: String,
    },
    InvalidErrorCode {
        raw: String,
    },
    InvalidMemoryArm {
        raw: String,
    },
    InvalidTopK {
        requested: usize,
        max_top_k: usize,
    },
    UnverifiedEntryRejected {
        entry_id: String,
    },
    EmptyEvalTasks,
    EvalCapacityExceeded {
        max_tasks: usize,
    },
    BatchQueryCapacityExceeded {
        max_queries: usize,
    },
}

impl RepairMemoryError {
    #[must_use]
    pub const fn error_code(&self) -> &'static str {
        match self {
            Self::NonDevSplitRejected { .. } => "E_MEM_NON_DEV_SPLIT",
            Self::ExcludedFingerprintOverlap { .. } => "E_MEM_OVERLAP_FINGERPRINT",
            Self::ExcludedTaskIdOverlap { .. } => "E_MEM_OVERLAP_TASK_ID",
            Self::ExcludedFamilyOverlap { .. } => "E_MEM_OVERLAP_FAMILY",
            Self::HiddenLeakageDetected { .. } => "E_MEM_HIDDEN_LEAKAGE",
            Self::HostPathOrSecretLeak { .. } => "E_MEM_HYGIENE_LEAK",
            Self::StoreCapacityExceeded { .. } => "E_MEM_CAPACITY_EXCEEDED",
            Self::InvalidStoreCapacity { .. } => "E_MEM_INVALID_CAPACITY",
            Self::ExclusionCapacityExceeded { .. } => "E_MEM_EXCLUSION_CAPACITY",
            Self::DuplicateEntryId { .. } => "E_MEM_DUPLICATE_ID",
            Self::DuplicateEvalTaskId { .. } => "E_MEM_DUPLICATE_EVAL_TASK",
            Self::EmptyField { .. } => "E_MEM_EMPTY_FIELD",
            Self::FieldTooLong { .. } => "E_MEM_FIELD_TOO_LONG",
            Self::InvalidFingerprint { .. } => "E_MEM_INVALID_FINGERPRINT",
            Self::InvalidSplitTag { .. } => "E_MEM_INVALID_SPLIT",
            Self::InvalidErrorCode { .. } => "E_MEM_INVALID_ERROR_CODE",
            Self::InvalidMemoryArm { .. } => "E_MEM_INVALID_ARM",
            Self::InvalidTopK { .. } => "E_MEM_INVALID_TOP_K",
            Self::UnverifiedEntryRejected { .. } => "E_MEM_UNVERIFIED_ENTRY",
            Self::EmptyEvalTasks => "E_MEM_EMPTY_EVAL_TASKS",
            Self::EvalCapacityExceeded { .. } => "E_MEM_EVAL_CAPACITY",
            Self::BatchQueryCapacityExceeded { .. } => "E_MEM_BATCH_QUERY_CAPACITY",
        }
    }
}

impl fmt::Display for RepairMemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonDevSplitRejected { entry_id, split } => write!(
                f,
                "{}: entry '{}' has non-DEV split '{}' (0% eval/lockbox overlap rule)",
                self.error_code(),
                entry_id,
                split.as_str()
            ),
            Self::ExcludedFingerprintOverlap {
                entry_id,
                fingerprint,
            } => write!(
                f,
                "{}: entry '{}' collides with excluded held-out fingerprint '{}'",
                self.error_code(),
                entry_id,
                fingerprint
            ),
            Self::ExcludedTaskIdOverlap { entry_id, task_id } => write!(
                f,
                "{}: entry '{}' collides with excluded held-out task_id '{}'",
                self.error_code(),
                entry_id,
                task_id
            ),
            Self::ExcludedFamilyOverlap { entry_id, family } => write!(
                f,
                "{}: entry '{}' collides with excluded held-out family '{}'",
                self.error_code(),
                entry_id,
                family
            ),
            Self::HiddenLeakageDetected { field, marker } => write!(
                f,
                "{}: forbidden hidden-test marker '{}' detected in field '{}'",
                self.error_code(),
                marker,
                field
            ),
            Self::HostPathOrSecretLeak { field, marker } => write!(
                f,
                "{}: forbidden host-path/secret marker '{}' detected in field '{}'",
                self.error_code(),
                marker,
                field
            ),
            Self::StoreCapacityExceeded { max_entries } => write!(
                f,
                "{}: repair pattern store reached max capacity ({max_entries})",
                self.error_code()
            ),
            Self::InvalidStoreCapacity {
                requested,
                max_entries,
            } => write!(
                f,
                "{}: requested store capacity {requested} outside 1..={max_entries}",
                self.error_code()
            ),
            Self::ExclusionCapacityExceeded { kind, max_items } => write!(
                f,
                "{}: exclusion set '{kind}' exceeds max capacity ({max_items})",
                self.error_code()
            ),
            Self::DuplicateEntryId { entry_id } => write!(
                f,
                "{}: duplicate repair pattern entry_id '{}'",
                self.error_code(),
                entry_id
            ),
            Self::DuplicateEvalTaskId { task_id } => write!(
                f,
                "{}: duplicate eval task_id '{}'",
                self.error_code(),
                task_id
            ),
            Self::EmptyField { field } => {
                write!(
                    f,
                    "{}: field '{field}' must be non-empty",
                    self.error_code()
                )
            }
            Self::FieldTooLong { field, max_bytes } => write!(
                f,
                "{}: field '{field}' exceeds {max_bytes}-byte limit",
                self.error_code()
            ),
            Self::InvalidFingerprint { field } => write!(
                f,
                "{}: field '{field}' must be a 64-character lowercase hex SHA-256",
                self.error_code()
            ),
            Self::InvalidSplitTag { raw } => {
                write!(f, "{}: unrecognized split tag '{}'", self.error_code(), raw)
            }
            Self::InvalidErrorCode { raw } => {
                write!(
                    f,
                    "{}: unrecognized noble-ssa/0 error_code '{}'",
                    self.error_code(),
                    raw
                )
            }
            Self::InvalidMemoryArm { raw } => {
                write!(
                    f,
                    "{}: unrecognized memory arm '{}'",
                    self.error_code(),
                    raw
                )
            }
            Self::InvalidTopK {
                requested,
                max_top_k,
            } => write!(
                f,
                "{}: top_k {requested} outside 1..={max_top_k}",
                self.error_code()
            ),
            Self::UnverifiedEntryRejected { entry_id } => write!(
                f,
                "{}: entry '{}' is not verified (public + hidden BV64 pass required)",
                self.error_code(),
                entry_id
            ),
            Self::EmptyEvalTasks => write!(
                f,
                "{}: paired A/B evaluation requires at least 1 eval task",
                self.error_code()
            ),
            Self::EvalCapacityExceeded { max_tasks } => write!(
                f,
                "{}: paired A/B evaluation exceeds {max_tasks} tasks",
                self.error_code()
            ),
            Self::BatchQueryCapacityExceeded { max_queries } => write!(
                f,
                "{}: batch retrieval exceeds {max_queries} queries",
                self.error_code()
            ),
        }
    }
}

/// Validated 64-character lowercase hex SHA-256 fingerprint.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FingerprintSha256(String);

impl FingerprintSha256 {
    pub fn parse(raw: &str, field: &'static str) -> Result<Self, RepairMemoryError> {
        let trimmed = raw.trim();
        if trimmed.len() != 64
            || !trimmed
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            return Err(RepairMemoryError::InvalidFingerprint { field });
        }
        Ok(Self(trimmed.to_string()))
    }

    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self(sha256_hex(bytes))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

// ---------------------------------------------------------------------------
// Hygiene & Leakage Guards
// ---------------------------------------------------------------------------

fn validate_nonempty_bounded(value: &str, field: &'static str) -> Result<(), RepairMemoryError> {
    if value.trim().is_empty() {
        return Err(RepairMemoryError::EmptyField { field });
    }
    if value.len() > MAX_FIELD_BYTES {
        return Err(RepairMemoryError::FieldTooLong {
            field,
            max_bytes: MAX_FIELD_BYTES,
        });
    }
    check_no_hidden_or_hygiene_leak(value, field)
}

fn check_no_hidden_or_hygiene_leak(
    value: &str,
    field: &'static str,
) -> Result<(), RepairMemoryError> {
    let lower = value.to_ascii_lowercase();
    for marker in HIDDEN_LEAKAGE_MARKERS {
        if lower.contains(marker) {
            return Err(RepairMemoryError::HiddenLeakageDetected { field, marker });
        }
    }
    for marker in HYGIENE_FORBIDDEN_MARKERS {
        if value.contains(marker) {
            return Err(RepairMemoryError::HostPathOrSecretLeak { field, marker });
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Exclusion Set & Repair Pattern Store
// ---------------------------------------------------------------------------

/// Held-out EVAL / VAL / ANCHOR / LOCKBOX exclusion boundary enforcing 0% overlap.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExclusionSet {
    fingerprints: BTreeSet<FingerprintSha256>,
    task_ids: BTreeSet<String>,
    families: BTreeSet<String>,
}

impl ExclusionSet {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_fingerprint(&mut self, fp: FingerprintSha256) -> Result<(), RepairMemoryError> {
        if !self.fingerprints.contains(&fp) && self.fingerprints.len() >= MAX_EXCLUDED_FINGERPRINTS
        {
            return Err(RepairMemoryError::ExclusionCapacityExceeded {
                kind: "fingerprints",
                max_items: MAX_EXCLUDED_FINGERPRINTS,
            });
        }
        self.fingerprints.insert(fp);
        Ok(())
    }

    pub fn add_task_id(&mut self, task_id: String) -> Result<(), RepairMemoryError> {
        validate_nonempty_bounded(&task_id, "excluded_task_id")?;
        if !self.task_ids.contains(&task_id) && self.task_ids.len() >= MAX_EXCLUDED_TASK_IDS {
            return Err(RepairMemoryError::ExclusionCapacityExceeded {
                kind: "task_ids",
                max_items: MAX_EXCLUDED_TASK_IDS,
            });
        }
        self.task_ids.insert(task_id);
        Ok(())
    }

    pub fn add_family(&mut self, family: String) -> Result<(), RepairMemoryError> {
        validate_nonempty_bounded(&family, "excluded_family")?;
        if !self.families.contains(&family) && self.families.len() >= MAX_EXCLUDED_FAMILIES {
            return Err(RepairMemoryError::ExclusionCapacityExceeded {
                kind: "families",
                max_items: MAX_EXCLUDED_FAMILIES,
            });
        }
        self.families.insert(family);
        Ok(())
    }

    #[must_use]
    pub fn fingerprints(&self) -> &BTreeSet<FingerprintSha256> {
        &self.fingerprints
    }

    #[must_use]
    pub fn task_ids(&self) -> &BTreeSet<String> {
        &self.task_ids
    }

    #[must_use]
    pub fn families(&self) -> &BTreeSet<String> {
        &self.families
    }

    #[must_use]
    pub fn seal_sha256(&self) -> String {
        let mut buf = String::from("rsi-repair-exclusions-v1");
        buf.push_str("|fps:");
        for fp in &self.fingerprints {
            buf.push_str(fp.as_str());
            buf.push(',');
        }
        buf.push_str("|tasks:");
        for tid in &self.task_ids {
            buf.push_str(tid);
            buf.push(',');
        }
        buf.push_str("|fams:");
        for fam in &self.families {
            buf.push_str(fam);
            buf.push(',');
        }
        sha256_hex(buf.as_bytes())
    }
}

/// Verified failure-to-repair entry harvested strictly from DEV self-recoveries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairPatternEntry {
    pub entry_id: String,
    pub source_task_id: String,
    pub split: PatternSplit,
    pub family: String,
    pub content_fingerprint: FingerprintSha256,
    pub alpha_ssa_fingerprint: Option<FingerprintSha256>,
    pub bug_signature: String,
    pub error_code: RepairErrorCode,
    pub counterexample_pattern: String,
    pub repair_pattern: String,
    pub verified_public_and_hidden: bool,
    pub generation_tag: String,
}

impl RepairPatternEntry {
    pub fn validate(&self) -> Result<(), RepairMemoryError> {
        validate_nonempty_bounded(&self.entry_id, "entry_id")?;
        validate_nonempty_bounded(&self.source_task_id, "source_task_id")?;
        validate_nonempty_bounded(&self.family, "family")?;
        validate_nonempty_bounded(&self.bug_signature, "bug_signature")?;
        validate_nonempty_bounded(&self.counterexample_pattern, "counterexample_pattern")?;
        validate_nonempty_bounded(&self.repair_pattern, "repair_pattern")?;
        validate_nonempty_bounded(&self.generation_tag, "generation_tag")?;

        if !self.split.is_dev_allowed() {
            return Err(RepairMemoryError::NonDevSplitRejected {
                entry_id: self.entry_id.clone(),
                split: self.split,
            });
        }
        if !self.verified_public_and_hidden {
            return Err(RepairMemoryError::UnverifiedEntryRejected {
                entry_id: self.entry_id.clone(),
            });
        }
        Ok(())
    }

    #[must_use]
    pub fn canonical_prompt_bytes(&self) -> usize {
        // Deterministic prompt-snippet length matching wire format rendered to agents.
        let mut len = 0usize;
        len = len.saturating_add(self.entry_id.len());
        len = len.saturating_add(self.error_code.as_str().len());
        len = len.saturating_add(self.bug_signature.len());
        len = len.saturating_add(self.counterexample_pattern.len());
        len = len.saturating_add(self.repair_pattern.len());
        len.saturating_add(48)
    }

    #[must_use]
    pub fn entry_digest_sha256(&self) -> String {
        let mut s = String::from("rsi-repair-entry-v1|");
        s.push_str(&self.entry_id);
        s.push('|');
        s.push_str(&self.source_task_id);
        s.push('|');
        s.push_str(self.split.as_str());
        s.push('|');
        s.push_str(&self.family);
        s.push('|');
        s.push_str(self.content_fingerprint.as_str());
        s.push('|');
        if let Some(alpha) = &self.alpha_ssa_fingerprint {
            s.push_str(alpha.as_str());
        }
        s.push('|');
        s.push_str(&self.bug_signature);
        s.push('|');
        s.push_str(self.error_code.as_str());
        s.push('|');
        s.push_str(&self.counterexample_pattern);
        s.push('|');
        s.push_str(&self.repair_pattern);
        s.push('|');
        s.push_str(&self.generation_tag);
        sha256_hex(s.as_bytes())
    }
}

/// Bounded, overlap-audited persistent store of verified DEV repair patterns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairPatternStore {
    max_entries: usize,
    exclusions: ExclusionSet,
    entries: Vec<RepairPatternEntry>,
    entry_ids: BTreeSet<String>,
}

impl RepairPatternStore {
    pub fn new(max_entries: usize, exclusions: ExclusionSet) -> Result<Self, RepairMemoryError> {
        if max_entries == 0 || max_entries > MAX_STORE_ENTRIES {
            return Err(RepairMemoryError::InvalidStoreCapacity {
                requested: max_entries,
                max_entries: MAX_STORE_ENTRIES,
            });
        }
        Ok(Self {
            max_entries,
            exclusions,
            entries: Vec::new(),
            entry_ids: BTreeSet::new(),
        })
    }

    #[must_use]
    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub fn entries(&self) -> &[RepairPatternEntry] {
        &self.entries
    }

    #[must_use]
    pub fn exclusions(&self) -> &ExclusionSet {
        &self.exclusions
    }

    #[must_use]
    pub fn contains_entry_id(&self, entry_id: &str) -> bool {
        self.entry_ids.contains(entry_id)
    }

    /// Insert a verified DEV repair pattern, failing closed on any split,
    /// overlap, verification, capacity, or hygiene violation.
    pub fn insert(&mut self, entry: RepairPatternEntry) -> Result<(), RepairMemoryError> {
        entry.validate()?;
        if self.entries.len() >= self.max_entries {
            return Err(RepairMemoryError::StoreCapacityExceeded {
                max_entries: self.max_entries,
            });
        }
        if self.entry_ids.contains(&entry.entry_id) {
            return Err(RepairMemoryError::DuplicateEntryId {
                entry_id: entry.entry_id,
            });
        }
        self.check_entry_against_exclusions(&entry)?;
        self.entry_ids.insert(entry.entry_id.clone());
        self.entries.push(entry);
        Ok(())
    }

    /// Register a new excluded held-out fingerprint and fail closed if any
    /// already-stored entry collides with it.
    pub fn register_exclusion_fingerprint(
        &mut self,
        fp: FingerprintSha256,
    ) -> Result<(), RepairMemoryError> {
        for entry in &self.entries {
            if entry.content_fingerprint == fp || entry.alpha_ssa_fingerprint.as_ref() == Some(&fp)
            {
                return Err(RepairMemoryError::ExcludedFingerprintOverlap {
                    entry_id: entry.entry_id.clone(),
                    fingerprint: fp.as_str().to_string(),
                });
            }
        }
        self.exclusions.add_fingerprint(fp)
    }

    /// Register a new excluded held-out task_id and fail closed if any
    /// already-stored entry collides with it.
    pub fn register_exclusion_task_id(&mut self, task_id: String) -> Result<(), RepairMemoryError> {
        validate_nonempty_bounded(&task_id, "excluded_task_id")?;
        for entry in &self.entries {
            if entry.source_task_id == task_id {
                return Err(RepairMemoryError::ExcludedTaskIdOverlap {
                    entry_id: entry.entry_id.clone(),
                    task_id,
                });
            }
        }
        self.exclusions.add_task_id(task_id)
    }

    fn check_entry_against_exclusions(
        &self,
        entry: &RepairPatternEntry,
    ) -> Result<(), RepairMemoryError> {
        if self
            .exclusions
            .fingerprints
            .contains(&entry.content_fingerprint)
        {
            return Err(RepairMemoryError::ExcludedFingerprintOverlap {
                entry_id: entry.entry_id.clone(),
                fingerprint: entry.content_fingerprint.as_str().to_string(),
            });
        }
        if let Some(alpha) = &entry.alpha_ssa_fingerprint {
            if self.exclusions.fingerprints.contains(alpha) {
                return Err(RepairMemoryError::ExcludedFingerprintOverlap {
                    entry_id: entry.entry_id.clone(),
                    fingerprint: alpha.as_str().to_string(),
                });
            }
        }
        if self.exclusions.task_ids.contains(&entry.source_task_id) {
            return Err(RepairMemoryError::ExcludedTaskIdOverlap {
                entry_id: entry.entry_id.clone(),
                task_id: entry.source_task_id.clone(),
            });
        }
        if self.exclusions.families.contains(&entry.family) {
            return Err(RepairMemoryError::ExcludedFamilyOverlap {
                entry_id: entry.entry_id.clone(),
                family: entry.family.clone(),
            });
        }
        Ok(())
    }

    #[must_use]
    pub fn store_digest_sha256(&self) -> String {
        let mut s = String::from("rsi-repair-store-v1|excl:");
        s.push_str(&self.exclusions.seal_sha256());
        s.push_str("|entries:");
        for entry in &self.entries {
            s.push_str(&entry.entry_digest_sha256());
            s.push(';');
        }
        sha256_hex(s.as_bytes())
    }

    /// Audit the store against an explicit held-out set of task IDs & fingerprints.
    #[must_use]
    pub fn audit_overlap_violations(
        &self,
        eval_task_ids: &BTreeSet<String>,
        eval_fingerprints: &BTreeSet<FingerprintSha256>,
    ) -> Vec<LeakageViolation> {
        let mut violations = Vec::new();
        for entry in &self.entries {
            if !entry.split.is_dev_allowed() {
                violations.push(LeakageViolation {
                    kind: LeakageKind::NonDevSplitEntry,
                    subject_id: entry.entry_id.clone(),
                    detail: format!("split={}", entry.split.as_str()),
                });
            }
            if eval_task_ids.contains(&entry.source_task_id) {
                violations.push(LeakageViolation {
                    kind: LeakageKind::EvalTaskIdOverlap,
                    subject_id: entry.entry_id.clone(),
                    detail: format!("source_task_id={}", entry.source_task_id),
                });
            }
            if eval_fingerprints.contains(&entry.content_fingerprint) {
                violations.push(LeakageViolation {
                    kind: LeakageKind::EvalTaskFingerprintOverlap,
                    subject_id: entry.entry_id.clone(),
                    detail: format!("content_fingerprint={}", entry.content_fingerprint.as_str()),
                });
            }
            if let Some(alpha) = &entry.alpha_ssa_fingerprint {
                if eval_fingerprints.contains(alpha) {
                    violations.push(LeakageViolation {
                        kind: LeakageKind::EvalTaskFingerprintOverlap,
                        subject_id: entry.entry_id.clone(),
                        detail: format!("alpha_ssa_fingerprint={}", alpha.as_str()),
                    });
                }
            }
        }
        violations
    }

    /// Deterministic top-k retrieval under the explicit `MemoryArm` enum.
    pub fn retrieve(
        &self,
        query: &RepairQuery,
        arm: MemoryArm,
        top_k: usize,
        shuffle_seed: u64,
    ) -> Result<RetrievalOutcome, RepairMemoryError> {
        query.validate()?;
        if top_k == 0 || top_k > MAX_RETRIEVAL_TOP_K {
            return Err(RepairMemoryError::InvalidTopK {
                requested: top_k,
                max_top_k: MAX_RETRIEVAL_TOP_K,
            });
        }

        // Belt-and-suspenders: never retrieve an entry matching the query's own task/fingerprint.
        let mut eligible: Vec<&RepairPatternEntry> = Vec::new();
        let mut self_leak_blocked_count: usize = 0;
        for entry in &self.entries {
            let task_match = entry.source_task_id == query.query_task_id;
            let fp_match = query.query_fingerprint.as_ref().is_some_and(|qfp| {
                &entry.content_fingerprint == qfp
                    || entry.alpha_ssa_fingerprint.as_ref() == Some(qfp)
            });
            if task_match || fp_match {
                self_leak_blocked_count = self_leak_blocked_count.saturating_add(1);
            } else {
                eligible.push(entry);
            }
        }

        let query_sig_tokens = tokenize_bounded(&query.bug_signature);
        let query_ce_tokens = tokenize_bounded(&query.counterexample_pattern);

        // Compute deterministic Active ranking (used both by Active and as matched-k reference for PlaceboShuffled).
        let mut scored: Vec<(u32, &RepairPatternEntry)> = eligible
            .iter()
            .copied()
            .map(|entry| {
                let score =
                    score_entry(entry, query.error_code, &query_sig_tokens, &query_ce_tokens);
                (score, entry)
            })
            .collect();
        scored.sort_by(|(sa, ea), (sb, eb)| sb.cmp(sa).then_with(|| ea.entry_id.cmp(&eb.entry_id)));

        let active_candidates: Vec<(u32, &RepairPatternEntry)> = scored
            .iter()
            .copied()
            .filter(|(score, _)| *score > 0)
            .take(top_k)
            .collect();
        let active_ids: BTreeSet<&str> = active_candidates
            .iter()
            .map(|(_, entry)| entry.entry_id.as_str())
            .collect();

        let (hits, placebo_overlap_with_active, placebo_disjoint_from_active) = match arm {
            MemoryArm::None => (Vec::new(), 0usize, true),
            MemoryArm::Active => {
                let active_hits: Vec<RetrievedRepairPattern> = active_candidates
                    .into_iter()
                    .enumerate()
                    .map(|(idx, (score_milli, entry))| {
                        RetrievedRepairPattern::from_entry(entry, idx + 1, score_milli)
                    })
                    .collect();
                let overlap = active_hits.len();
                (active_hits, overlap, false)
            }
            MemoryArm::PlaceboShuffled => {
                let k_eff = active_candidates.len();
                if k_eff == 0 {
                    (Vec::new(), 0usize, true)
                } else {
                    let store_digest = self.store_digest_sha256();
                    let mut keyed: Vec<(bool, String, &RepairPatternEntry)> = eligible
                        .iter()
                        .copied()
                        .map(|entry| {
                            let is_active = active_ids.contains(entry.entry_id.as_str());
                            let perm_key = placebo_permutation_key(
                                shuffle_seed,
                                &query.query_task_id,
                                &store_digest,
                                &entry.entry_id,
                            );
                            (is_active, perm_key, entry)
                        })
                        .collect();
                    // Sort non-active entries first (false < true), then by SHA-256 permutation key, then entry_id.
                    keyed.sort_by(|a, b| {
                        a.0.cmp(&b.0)
                            .then_with(|| a.1.cmp(&b.1))
                            .then_with(|| a.2.entry_id.cmp(&b.2.entry_id))
                    });

                    let mut placebo_hits = Vec::with_capacity(k_eff);
                    let mut overlap = 0usize;
                    for (idx, (is_active, _, entry)) in keyed.into_iter().take(k_eff).enumerate() {
                        if is_active {
                            overlap = overlap.saturating_add(1);
                        }
                        let score_milli = score_entry(
                            entry,
                            query.error_code,
                            &query_sig_tokens,
                            &query_ce_tokens,
                        );
                        placebo_hits.push(RetrievedRepairPattern::from_entry(
                            entry,
                            idx + 1,
                            score_milli,
                        ));
                    }
                    let disjoint = overlap == 0;
                    (placebo_hits, overlap, disjoint)
                }
            }
        };

        let context_bytes = hits.iter().fold(0usize, |acc, h| {
            acc.saturating_add(h.canonical_prompt_bytes)
        });

        Ok(RetrievalOutcome {
            query_task_id: query.query_task_id.clone(),
            arm,
            top_k_requested: top_k,
            matched_active_k: active_ids.len(),
            shuffle_seed,
            self_leak_blocked_count,
            placebo_overlap_with_active,
            placebo_disjoint_from_active,
            context_bytes,
            hits,
        })
    }

    pub fn evaluate_batch_retrieval(
        &self,
        request: &BatchRetrievalRequest,
    ) -> Result<BatchRetrievalReport, RepairMemoryError> {
        if request.queries.len() > MAX_BATCH_QUERIES {
            return Err(RepairMemoryError::BatchQueryCapacityExceeded {
                max_queries: MAX_BATCH_QUERIES,
            });
        }
        let mut outcomes = Vec::with_capacity(request.queries.len());
        let mut total_hits: usize = 0;
        let mut total_context_bytes: usize = 0;
        let mut total_self_leak_blocked: usize = 0;
        for query in &request.queries {
            let outcome = self.retrieve(query, request.arm, request.top_k, request.shuffle_seed)?;
            total_hits = total_hits.saturating_add(outcome.hits.len());
            total_context_bytes = total_context_bytes.saturating_add(outcome.context_bytes);
            total_self_leak_blocked =
                total_self_leak_blocked.saturating_add(outcome.self_leak_blocked_count);
            outcomes.push(outcome);
        }
        Ok(BatchRetrievalReport {
            arm: request.arm,
            top_k: request.top_k,
            shuffle_seed: request.shuffle_seed,
            store_entry_count: self.entries.len(),
            store_digest_sha256: self.store_digest_sha256(),
            exclusions_digest_sha256: self.exclusions.seal_sha256(),
            query_count: outcomes.len(),
            total_hits,
            total_context_bytes,
            total_self_leak_blocked,
            outcomes,
        })
    }

    /// Evaluate a paired 3-arm (`Active` vs `PlaceboShuffled` vs `None`) A/B
    /// lift receipt with strict 0% overlap and zero hidden-test leakage checks.
    pub fn evaluate_paired_ab_lift(
        &self,
        input: &PairedAbEvaluationInput,
    ) -> Result<MemoryAbLiftReceipt, RepairMemoryError> {
        validate_nonempty_bounded(&input.experiment_id, "experiment_id")?;
        validate_nonempty_bounded(&input.generation_tag, "generation_tag")?;
        if input.records.is_empty() {
            return Err(RepairMemoryError::EmptyEvalTasks);
        }
        if input.records.len() > MAX_EVAL_TASKS {
            return Err(RepairMemoryError::EvalCapacityExceeded {
                max_tasks: MAX_EVAL_TASKS,
            });
        }

        let mut seen_task_ids = BTreeSet::new();
        let mut eval_fingerprints = BTreeSet::new();
        for rec in &input.records {
            validate_nonempty_bounded(&rec.task_id, "task_id")?;
            if !seen_task_ids.insert(rec.task_id.clone()) {
                return Err(RepairMemoryError::DuplicateEvalTaskId {
                    task_id: rec.task_id.clone(),
                });
            }
            eval_fingerprints.insert(rec.task_fingerprint.clone());
        }

        let mut violations = self.audit_overlap_violations(&seen_task_ids, &eval_fingerprints);

        if !input.eval_split.is_held_out_eval() {
            violations.push(LeakageViolation {
                kind: LeakageKind::DevSplitUsedAsEval,
                subject_id: input.experiment_id.clone(),
                detail: format!("eval_split={}", input.eval_split.as_str()),
            });
        }

        // Audit every arm outcome for hidden-test leakage, valid retrieved IDs, and None-arm emptiness.
        for rec in &input.records {
            let arm_outcomes = [
                (MemoryArm::Active, &rec.active),
                (MemoryArm::PlaceboShuffled, &rec.placebo_shuffled),
                (MemoryArm::None, &rec.none),
            ];
            for (arm, outcome) in arm_outcomes {
                if outcome.hidden_leak_detected {
                    violations.push(LeakageViolation {
                        kind: LeakageKind::HiddenTestLeakage,
                        subject_id: rec.task_id.clone(),
                        detail: format!("arm={} reported hidden_leak_detected=true", arm.as_str()),
                    });
                }
                match arm {
                    MemoryArm::None => {
                        if !outcome.retrieved_entry_ids.is_empty()
                            || outcome.memory_context_bytes > 0
                        {
                            violations.push(LeakageViolation {
                                kind: LeakageKind::NonEmptyNoneArmRetrieval,
                                subject_id: rec.task_id.clone(),
                                detail: format!(
                                    "none arm retrieved {} entries ({} bytes)",
                                    outcome.retrieved_entry_ids.len(),
                                    outcome.memory_context_bytes
                                ),
                            });
                        }
                    }
                    MemoryArm::Active | MemoryArm::PlaceboShuffled => {
                        for eid in &outcome.retrieved_entry_ids {
                            if !self.contains_entry_id(eid) {
                                violations.push(LeakageViolation {
                                    kind: LeakageKind::UnknownRetrievedEntry,
                                    subject_id: rec.task_id.clone(),
                                    detail: format!(
                                        "arm={} referenced unknown entry_id '{}'",
                                        arm.as_str(),
                                        eid
                                    ),
                                });
                            }
                        }
                    }
                }
            }
        }

        let active_summary = summarize_arm(MemoryArm::Active, &input.records);
        let placebo_summary = summarize_arm(MemoryArm::PlaceboShuffled, &input.records);
        let none_summary = summarize_arm(MemoryArm::None, &input.records);

        let active_vs_none = compare_paired_arms(
            MemoryArm::Active,
            MemoryArm::None,
            &input.records,
            |r| r.active.passed,
            |r| r.none.passed,
        );
        let active_vs_placebo = compare_paired_arms(
            MemoryArm::Active,
            MemoryArm::PlaceboShuffled,
            &input.records,
            |r| r.active.passed,
            |r| r.placebo_shuffled.passed,
        );
        let placebo_vs_none = compare_paired_arms(
            MemoryArm::PlaceboShuffled,
            MemoryArm::None,
            &input.records,
            |r| r.placebo_shuffled.passed,
            |r| r.none.passed,
        );

        let zero_overlap_verified = !violations.iter().any(|v| {
            matches!(
                v.kind,
                LeakageKind::NonDevSplitEntry
                    | LeakageKind::ExcludedFingerprintOverlap
                    | LeakageKind::ExcludedTaskIdOverlap
                    | LeakageKind::ExcludedFamilyOverlap
                    | LeakageKind::EvalTaskFingerprintOverlap
                    | LeakageKind::EvalTaskIdOverlap
                    | LeakageKind::DevSplitUsedAsEval
            )
        });
        let zero_hidden_leak_verified = !violations
            .iter()
            .any(|v| matches!(v.kind, LeakageKind::HiddenTestLeakage));

        let verdict = if !violations.is_empty() {
            MemoryLiftVerdict::FailClosedLeakage
        } else if active_vs_none.net_gain > 0 && active_vs_placebo.net_gain > 0 {
            MemoryLiftVerdict::VerifiedMemoryLift
        } else if active_vs_none.net_gain > 0 && active_vs_placebo.net_gain <= 0 {
            MemoryLiftVerdict::PlaceboConfounded
        } else {
            MemoryLiftVerdict::NoLiftOrRegression
        };

        Ok(MemoryAbLiftReceipt {
            experiment_id: input.experiment_id.clone(),
            generation_tag: input.generation_tag.clone(),
            eval_split: input.eval_split,
            store_entry_count: self.entries.len(),
            store_digest_sha256: self.store_digest_sha256(),
            exclusions_digest_sha256: self.exclusions.seal_sha256(),
            eval_task_count: input.records.len(),
            zero_overlap_verified,
            zero_hidden_leak_verified,
            verdict,
            active_summary,
            placebo_summary,
            none_summary,
            active_vs_none,
            active_vs_placebo,
            placebo_vs_none,
            leakage_violations: violations,
        })
    }
}

// ---------------------------------------------------------------------------
// Query, Retrieval, and Paired A/B Structs
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairQuery {
    pub query_task_id: String,
    pub query_fingerprint: Option<FingerprintSha256>,
    pub bug_signature: String,
    pub error_code: RepairErrorCode,
    pub counterexample_pattern: String,
    pub family_hint: Option<String>,
}

impl RepairQuery {
    pub fn validate(&self) -> Result<(), RepairMemoryError> {
        validate_nonempty_bounded(&self.query_task_id, "query_task_id")?;
        validate_nonempty_bounded(&self.bug_signature, "bug_signature")?;
        validate_nonempty_bounded(&self.counterexample_pattern, "counterexample_pattern")?;
        if let Some(fam) = &self.family_hint {
            validate_nonempty_bounded(fam, "family_hint")?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetrievedRepairPattern {
    pub rank: usize,
    pub entry_id: String,
    pub source_task_id: String,
    pub family: String,
    pub bug_signature: String,
    pub error_code: RepairErrorCode,
    pub counterexample_pattern: String,
    pub repair_pattern: String,
    pub score_milli: u32,
    pub canonical_prompt_bytes: usize,
}

impl RetrievedRepairPattern {
    fn from_entry(entry: &RepairPatternEntry, rank: usize, score_milli: u32) -> Self {
        Self {
            rank,
            entry_id: entry.entry_id.clone(),
            source_task_id: entry.source_task_id.clone(),
            family: entry.family.clone(),
            bug_signature: entry.bug_signature.clone(),
            error_code: entry.error_code,
            counterexample_pattern: entry.counterexample_pattern.clone(),
            repair_pattern: entry.repair_pattern.clone(),
            score_milli,
            canonical_prompt_bytes: entry.canonical_prompt_bytes(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetrievalOutcome {
    pub query_task_id: String,
    pub arm: MemoryArm,
    pub top_k_requested: usize,
    pub matched_active_k: usize,
    pub shuffle_seed: u64,
    pub self_leak_blocked_count: usize,
    pub placebo_overlap_with_active: usize,
    pub placebo_disjoint_from_active: bool,
    pub context_bytes: usize,
    pub hits: Vec<RetrievedRepairPattern>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchRetrievalRequest {
    pub arm: MemoryArm,
    pub top_k: usize,
    pub shuffle_seed: u64,
    pub queries: Vec<RepairQuery>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchRetrievalReport {
    pub arm: MemoryArm,
    pub top_k: usize,
    pub shuffle_seed: u64,
    pub store_entry_count: usize,
    pub store_digest_sha256: String,
    pub exclusions_digest_sha256: String,
    pub query_count: usize,
    pub total_hits: usize,
    pub total_context_bytes: usize,
    pub total_self_leak_blocked: usize,
    pub outcomes: Vec<RetrievalOutcome>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmTaskOutcome {
    pub passed: bool,
    pub public_passed: bool,
    pub hidden_passed: bool,
    pub retrieved_entry_ids: Vec<String>,
    pub memory_context_bytes: usize,
    pub hidden_leak_detected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairedTaskArmOutcomes {
    pub task_id: String,
    pub task_fingerprint: FingerprintSha256,
    pub active: ArmTaskOutcome,
    pub placebo_shuffled: ArmTaskOutcome,
    pub none: ArmTaskOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairedAbEvaluationInput {
    pub experiment_id: String,
    pub generation_tag: String,
    pub eval_split: PatternSplit,
    pub records: Vec<PairedTaskArmOutcomes>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmSummary {
    pub arm: MemoryArm,
    pub passed: usize,
    pub total: usize,
    pub public_passed: usize,
    pub hidden_passed: usize,
    pub pass_rate_bps: u32,
    pub total_retrieved_entries: usize,
    pub total_memory_context_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairedComparison {
    pub arm_a: MemoryArm,
    pub arm_b: MemoryArm,
    pub total_pairs: usize,
    pub arm_a_wins: usize,
    pub arm_b_wins: usize,
    pub both_pass: usize,
    pub both_fail: usize,
    pub net_gain: i64,
    pub delta_bps: i32,
    /// Exact one-sided McNemar binomial p-value Pr[Bin(wins+losses, 0.5) >= arm_a_wins]
    /// scaled to integer millionths in `[0, 1_000_000]`.
    pub p_one_sided_millionths: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryAbLiftReceipt {
    pub experiment_id: String,
    pub generation_tag: String,
    pub eval_split: PatternSplit,
    pub store_entry_count: usize,
    pub store_digest_sha256: String,
    pub exclusions_digest_sha256: String,
    pub eval_task_count: usize,
    pub zero_overlap_verified: bool,
    pub zero_hidden_leak_verified: bool,
    pub verdict: MemoryLiftVerdict,
    pub active_summary: ArmSummary,
    pub placebo_summary: ArmSummary,
    pub none_summary: ArmSummary,
    pub active_vs_none: PairedComparison,
    pub active_vs_placebo: PairedComparison,
    pub placebo_vs_none: PairedComparison,
    pub leakage_violations: Vec<LeakageViolation>,
}

// ---------------------------------------------------------------------------
// Pure Deterministic Scoring, Permutation & Exact Integer Statistics
// ---------------------------------------------------------------------------

fn tokenize_bounded(text: &str) -> BTreeSet<String> {
    let mut tokens = BTreeSet::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' {
            current.push(ch.to_ascii_lowercase());
        } else if !current.is_empty() {
            if tokens.len() < MAX_BUG_SIGNATURE_TOKENS {
                tokens.insert(std::mem::take(&mut current));
            } else {
                current.clear();
                break;
            }
        }
    }
    if !current.is_empty() && tokens.len() < MAX_BUG_SIGNATURE_TOKENS {
        tokens.insert(current);
    }
    tokens
}

fn jaccard_scaled(a: &BTreeSet<String>, b: &BTreeSet<String>, scale: u32) -> u32 {
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    let inter = a.intersection(b).count();
    let union = a.len().saturating_add(b.len()).saturating_sub(inter);
    if union == 0 {
        return 0;
    }
    let num = (u64::from(scale)).saturating_mul(inter as u64);
    let den = union as u64;
    let val = num / den;
    u32::try_from(val).unwrap_or(scale)
}

fn score_entry(
    entry: &RepairPatternEntry,
    query_error_code: RepairErrorCode,
    query_sig_tokens: &BTreeSet<String>,
    query_ce_tokens: &BTreeSet<String>,
) -> u32 {
    let err_score: u32 = if entry.error_code == query_error_code {
        300
    } else {
        0
    };
    let entry_sig_tokens = tokenize_bounded(&entry.bug_signature);
    let entry_ce_tokens = tokenize_bounded(&entry.counterexample_pattern);
    let sig_score = jaccard_scaled(query_sig_tokens, &entry_sig_tokens, 500);
    let ce_score = jaccard_scaled(query_ce_tokens, &entry_ce_tokens, 200);
    err_score.saturating_add(sig_score).saturating_add(ce_score)
}

fn placebo_permutation_key(
    shuffle_seed: u64,
    query_task_id: &str,
    store_digest: &str,
    entry_id: &str,
) -> String {
    let mut payload = String::from("rsi-repair-placebo-v1|");
    payload.push_str(&shuffle_seed.to_string());
    payload.push('|');
    payload.push_str(query_task_id);
    payload.push('|');
    payload.push_str(store_digest);
    payload.push('|');
    payload.push_str(entry_id);
    sha256_hex(payload.as_bytes())
}

fn rate_bps(hits: usize, total: usize) -> u32 {
    if total == 0 {
        return 0;
    }
    let num = (hits as u64).saturating_mul(10_000);
    let val = num / (total as u64);
    u32::try_from(val).unwrap_or(10_000)
}

fn summarize_arm(arm: MemoryArm, records: &[PairedTaskArmOutcomes]) -> ArmSummary {
    let mut passed = 0usize;
    let mut public_passed = 0usize;
    let mut hidden_passed = 0usize;
    let mut total_retrieved_entries = 0usize;
    let mut total_memory_context_bytes = 0usize;

    for rec in records {
        let outcome = match arm {
            MemoryArm::Active => &rec.active,
            MemoryArm::PlaceboShuffled => &rec.placebo_shuffled,
            MemoryArm::None => &rec.none,
        };
        if outcome.passed {
            passed = passed.saturating_add(1);
        }
        if outcome.public_passed {
            public_passed = public_passed.saturating_add(1);
        }
        if outcome.hidden_passed {
            hidden_passed = hidden_passed.saturating_add(1);
        }
        total_retrieved_entries =
            total_retrieved_entries.saturating_add(outcome.retrieved_entry_ids.len());
        total_memory_context_bytes =
            total_memory_context_bytes.saturating_add(outcome.memory_context_bytes);
    }

    let total = records.len();
    ArmSummary {
        arm,
        passed,
        total,
        public_passed,
        hidden_passed,
        pass_rate_bps: rate_bps(passed, total),
        total_retrieved_entries,
        total_memory_context_bytes,
    }
}

fn compare_paired_arms<FA, FB>(
    arm_a: MemoryArm,
    arm_b: MemoryArm,
    records: &[PairedTaskArmOutcomes],
    get_a: FA,
    get_b: FB,
) -> PairedComparison
where
    FA: Fn(&PairedTaskArmOutcomes) -> bool,
    FB: Fn(&PairedTaskArmOutcomes) -> bool,
{
    let mut arm_a_wins = 0usize;
    let mut arm_b_wins = 0usize;
    let mut both_pass = 0usize;
    let mut both_fail = 0usize;
    let mut a_pass = 0usize;
    let mut b_pass = 0usize;

    for rec in records {
        let a = get_a(rec);
        let b = get_b(rec);
        if a {
            a_pass = a_pass.saturating_add(1);
        }
        if b {
            b_pass = b_pass.saturating_add(1);
        }
        match (a, b) {
            (true, false) => arm_a_wins = arm_a_wins.saturating_add(1),
            (false, true) => arm_b_wins = arm_b_wins.saturating_add(1),
            (true, true) => both_pass = both_pass.saturating_add(1),
            (false, false) => both_fail = both_fail.saturating_add(1),
        }
    }

    let total_pairs = records.len();
    let net_gain = (arm_a_wins as i64).saturating_sub(arm_b_wins as i64);
    let a_bps = i32::try_from(rate_bps(a_pass, total_pairs)).unwrap_or(10_000);
    let b_bps = i32::try_from(rate_bps(b_pass, total_pairs)).unwrap_or(10_000);
    let delta_bps = a_bps.saturating_sub(b_bps);
    let p_one_sided_millionths = exact_mcnemar_one_sided_millionths(arm_a_wins, arm_b_wins);

    PairedComparison {
        arm_a,
        arm_b,
        total_pairs,
        arm_a_wins,
        arm_b_wins,
        both_pass,
        both_fail,
        net_gain,
        delta_bps,
        p_one_sided_millionths,
    }
}

/// Fixed-width 640-bit unsigned integer (10 little-endian `u64` limbs) for exact
/// zero-float binomial tail probabilities up to `d = 512` discordant pairs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BigUint640([u64; 10]);

impl BigUint640 {
    const fn zero() -> Self {
        Self([0u64; 10])
    }

    const fn one() -> Self {
        let mut limbs = [0u64; 10];
        limbs[0] = 1;
        Self(limbs)
    }

    fn set_bit(bit: usize) -> Self {
        let mut out = Self::zero();
        let limb_idx = bit / 64;
        let bit_idx = bit % 64;
        if let Some(slot) = out.0.get_mut(limb_idx) {
            *slot = 1u64 << bit_idx;
        }
        out
    }

    fn add_assign(&mut self, rhs: &Self) {
        let mut carry: u128 = 0;
        for (dst, src) in self.0.iter_mut().zip(rhs.0.iter()) {
            let sum = u128::from(*dst) + u128::from(*src) + carry;
            *dst = sum as u64;
            carry = sum >> 64;
        }
    }

    fn mul_u64_assign(&mut self, factor: u64) {
        let mut carry: u128 = 0;
        let f = u128::from(factor);
        for dst in &mut self.0 {
            let prod = u128::from(*dst) * f + carry;
            *dst = prod as u64;
            carry = prod >> 64;
        }
    }

    fn div_u64_assign(&mut self, divisor: u64) {
        if divisor == 0 {
            return;
        }
        let mut rem: u128 = 0;
        let d = u128::from(divisor);
        for dst in self.0.iter_mut().rev() {
            let cur = (rem << 64) | u128::from(*dst);
            *dst = (cur / d) as u64;
            rem = cur % d;
        }
    }

    fn shr_bits(&self, shift: usize) -> Self {
        let mut out = Self::zero();
        let word_shift = shift / 64;
        let bit_shift = shift % 64;
        for i in 0..10 {
            let src_idx = i + word_shift;
            if src_idx >= 10 {
                break;
            }
            let mut val = self.0[src_idx] >> bit_shift;
            if bit_shift > 0 && src_idx + 1 < 10 {
                val |= self.0[src_idx + 1] << (64 - bit_shift);
            }
            out.0[i] = val;
        }
        out
    }
}

/// Exact integer one-sided McNemar binomial p-value:
/// `round(1_000_000 * Pr[Bin(wins + losses, 0.5) >= wins])` in `[0, 1_000_000]`.
#[must_use]
pub fn exact_mcnemar_one_sided_millionths(wins: usize, losses: usize) -> u32 {
    let d = wins.saturating_add(losses);
    if d == 0 || wins == 0 {
        return 1_000_000;
    }
    if d > MAX_EVAL_TASKS {
        // Bound guard: caller enforces records <= MAX_EVAL_TASKS, so d <= 512.
        return 1_000_000;
    }

    let mut term = BigUint640::one();
    let mut tail_sum = BigUint640::zero();
    for k in 0..=d {
        if k > 0 {
            let num = (d - k + 1) as u64;
            term.mul_u64_assign(num);
            term.div_u64_assign(k as u64);
        }
        if k >= wins {
            tail_sum.add_assign(&term);
        }
    }

    tail_sum.mul_u64_assign(1_000_000);
    // Round half-up: add 2^(d - 1) before shifting right by d.
    let half = BigUint640::set_bit(d - 1);
    tail_sum.add_assign(&half);
    let rounded = tail_sum.shr_bits(d);
    u32::try_from(rounded.0[0])
        .unwrap_or(1_000_000)
        .min(1_000_000)
}

/// Helper for computing per-arm summary map keyed by `MemoryArm` (exhaustive).
#[must_use]
pub fn arm_summary_map(receipt: &MemoryAbLiftReceipt) -> BTreeMap<MemoryArm, &ArmSummary> {
    let mut map = BTreeMap::new();
    map.insert(MemoryArm::Active, &receipt.active_summary);
    map.insert(MemoryArm::PlaceboShuffled, &receipt.placebo_summary);
    map.insert(MemoryArm::None, &receipt.none_summary);
    map
}
