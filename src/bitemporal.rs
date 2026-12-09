//! Deterministic bitemporal valid-time and knowledge-revision domain (issue #12).
//! Pure functional core: no filesystem, clock, env, network, stdout, or JSON.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::{bitemporal_oracle, Count};

pub const BITEMPORAL_ORACLE_VERSION: &str = "bitemporal-replay-oracle.v1";
pub const MAX_BITEMPORAL_CHECKPOINTS: usize = 32;
pub const MAX_BITEMPORAL_QUERIES_PER_CHECKPOINT: usize = 64;
pub const MAX_BITEMPORAL_EVENTS: usize = 512;
pub const MAX_BITEMPORAL_LINKS: usize = 32;
pub const MAX_BITEMPORAL_STR_LEN: usize = 256;

/// Canonical UTC timestamp represented as seconds since the Unix epoch
/// (`1970-01-01T00:00:00Z`). Supports strict RFC 3339 parsing with `Z` or
/// `±HH:MM` offsets normalized to UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UtcTimestamp(i64);

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Howard Hinnant's exact civil-to-days algorithm (days since 1970-01-01).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400; // [0, 399]
    let m = i64::from(month);
    let d = i64::from(day);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146_097 + doe - 719_468
}

/// Howard Hinnant's exact days-to-civil algorithm (inverse of `days_from_civil`).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = mp + if mp < 10 { 3 } else { -9 }; // [1, 12]
    let year = y + i64::from(m <= 2);
    (year, m as u32, d as u32)
}

fn parse_ascii_digits(bytes: &[u8], label: &str) -> Result<u32, String> {
    let mut val = 0u32;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return Err(format!("invalid digit in RFC 3339 {label}"));
        }
        val = val * 10 + u32::from(b - b'0');
    }
    Ok(val)
}

impl UtcTimestamp {
    pub const fn from_epoch_seconds(secs: i64) -> Self {
        Self(secs)
    }

    pub const fn epoch_seconds(&self) -> i64 {
        self.0
    }

    /// Parse a strict RFC 3339 timestamp (`YYYY-MM-DDTHH:MM:SSZ` or
    /// `YYYY-MM-DDTHH:MM:SS±HH:MM`) and normalize it to UTC epoch seconds.
    pub fn parse_rfc3339(input: &str) -> Result<Self, String> {
        let bytes = input.as_bytes();
        if bytes.len() != 20 && bytes.len() != 25 {
            return Err(format!(
                "RFC 3339 timestamp must be 20 or 25 bytes (got {}): {input}",
                bytes.len()
            ));
        }
        if bytes[4] != b'-'
            || bytes[7] != b'-'
            || bytes[10] != b'T'
            || bytes[13] != b':'
            || bytes[16] != b':'
        {
            return Err(format!("malformed RFC 3339 separators: {input}"));
        }
        let year = i64::from(parse_ascii_digits(&bytes[0..4], "year")?);
        let month = parse_ascii_digits(&bytes[5..7], "month")?;
        let day = parse_ascii_digits(&bytes[8..10], "day")?;
        let hour = parse_ascii_digits(&bytes[11..13], "hour")?;
        let minute = parse_ascii_digits(&bytes[14..16], "minute")?;
        let second = parse_ascii_digits(&bytes[17..19], "second")?;

        if !(1..=9999).contains(&year) {
            return Err(format!("year out of range: {year}"));
        }
        if !(1..=12).contains(&month) {
            return Err(format!("month out of range: {month}"));
        }
        let max_day = days_in_month(year, month);
        if day < 1 || day > max_day {
            return Err(format!("day {day} out of range for {year:04}-{month:02}"));
        }
        if hour > 23 || minute > 59 || second > 59 {
            return Err(format!(
                "time out of range: {hour:02}:{minute:02}:{second:02}"
            ));
        }

        let offset_secs: i64 = if bytes.len() == 20 {
            if bytes[19] != b'Z' {
                return Err(format!("expected trailing 'Z' in {input}"));
            }
            0
        } else {
            let sign: i64 = match bytes[19] {
                b'+' => 1,
                b'-' => -1,
                _ => return Err(format!("expected '+' or '-' offset in {input}")),
            };
            if bytes[22] != b':' {
                return Err(format!("expected ':' in timezone offset in {input}"));
            }
            let off_hour = parse_ascii_digits(&bytes[20..22], "offset_hour")?;
            let off_min = parse_ascii_digits(&bytes[23..25], "offset_minute")?;
            if off_hour > 23 || off_min > 59 {
                return Err(format!(
                    "timezone offset out of range: {off_hour:02}:{off_min:02}"
                ));
            }
            sign * (i64::from(off_hour) * 3600 + i64::from(off_min) * 60)
        };

        let days = days_from_civil(year, month, day);
        let local_secs =
            days * 86_400 + i64::from(hour) * 3600 + i64::from(minute) * 60 + i64::from(second);
        Ok(Self(local_secs - offset_secs))
    }

    /// Format as canonical UTC RFC 3339 (`YYYY-MM-DDTHH:MM:SSZ`).
    pub fn to_rfc3339_utc(&self) -> String {
        let days = self.0.div_euclid(86_400);
        let sod = self.0.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        let hour = sod / 3600;
        let minute = (sod % 3600) / 60;
        let second = sod % 60;
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
    }
}

impl fmt::Display for UtcTimestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_rfc3339_utc())
    }
}

/// Valid-time interval endpoint. Explicitly distinguishes a known UTC
/// timestamp, an unbounded open endpoint (`-∞` / `+∞`), and an unknown date
/// that MUST NOT be coerced to ingestion/commit time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValidBound {
    At(UtcTimestamp),
    Unbounded,
    Unknown,
}

impl ValidBound {
    pub fn label(self) -> String {
        match self {
            Self::At(ts) => ts.to_rfc3339_utc(),
            Self::Unbounded => "unbounded".into(),
            Self::Unknown => "unknown".into(),
        }
    }
}

/// Half-open valid-time interval `[valid_from, valid_to)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidInterval {
    pub valid_from: ValidBound,
    pub valid_to: ValidBound,
}

impl ValidInterval {
    /// True iff `t` is definitely covered by half-open `[valid_from, valid_to)`.
    /// Any `Unknown` bound prevents establishing definite coverage at `t`.
    pub fn covers(&self, t: UtcTimestamp) -> bool {
        let start_ok = match self.valid_from {
            ValidBound::At(s) => t >= s,
            ValidBound::Unbounded => true,
            ValidBound::Unknown => false,
        };
        let end_ok = match self.valid_to {
            ValidBound::At(e) => t < e,
            ValidBound::Unbounded => true,
            ValidBound::Unknown => false,
        };
        start_ok && end_ok
    }
}

/// Distinguishes observed world facts from planned events whose occurrence has
/// not yet been observed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactKind {
    Observed,
    Planned,
}

impl FactKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Observed => "observed",
            Self::Planned => "planned",
        }
    }
}

/// Events committed inside a knowledge revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BitemporalEvent {
    AssertFact {
        id: String,
        source_id: String,
        entity: String,
        predicate: String,
        value: String,
        kind: FactKind,
        valid_interval: ValidInterval,
        supersedes: Vec<String>,
        independent_group: Option<String>,
    },
    /// Retroactively tightens `valid_to` for `target_assertion_id` starting at
    /// this revision without altering earlier revision views.
    TruncateValidTime {
        id: String,
        source_id: String,
        target_assertion_id: String,
        new_valid_to: ValidBound,
        reason: String,
    },
    /// Epistemic withdrawal of one assertion ID starting at this revision
    /// without altering earlier revision views or removing other independent
    /// supports.
    WithdrawFact {
        id: String,
        source_id: String,
        target_assertion_id: String,
        reason: String,
    },
    /// Retention/access-control erasure. Once erased in the current store,
    /// historical queries at earlier revisions MUST NOT revive the erased fact.
    EraseFact {
        id: String,
        source_id: String,
        target_assertion_id: String,
        reason: String,
    },
}

/// One atomic knowledge revision commit with explicit revision ID `k` and
/// normalized UTC commit time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevisionCommit {
    pub revision: u64,
    pub committed_at: UtcTimestamp,
    pub events: Vec<BitemporalEvent>,
}

/// The ONLY query structure visible to candidate adapters. Contains no hidden
/// labels, no category tags, and no oracle answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterQuery {
    pub entity: String,
    pub predicate: String,
    pub as_of_valid_time: UtcTimestamp,
    pub as_of_revision: u64,
}

/// Evaluator-owned query dimension classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryCategory {
    /// `as_of_revision == current_revision` and `as_of_valid_time == current_world_time`.
    CurrentState,
    /// `as_of_revision == current_revision` and `as_of_valid_time < current_world_time`.
    WorldTimeHistory,
    /// `as_of_revision < current_revision`.
    HistoricalKnowledge,
}

impl QueryCategory {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::CurrentState => "current_state",
            Self::WorldTimeHistory => "world_time_history",
            Self::HistoricalKnowledge => "historical_knowledge",
        }
    }
}

/// Full evaluator-owned query specification. Only `.query` is passed to adapters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitemporalQuerySpec {
    pub id: String,
    pub query: AdapterQuery,
    pub category: QueryCategory,
    pub is_delayed_correction: bool,
    pub is_boundary_or_unknown: bool,
    pub is_policy_erasure_check: bool,
    pub hidden_label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitemporalCheckpoint {
    pub id: String,
    pub commit: RevisionCommit,
    pub current_world_time: UtcTimestamp,
    pub queries: Vec<BitemporalQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitemporalSuite {
    pub id: String,
    pub checkpoints: Vec<BitemporalCheckpoint>,
}

/// Semantic answer vocabulary for bitemporal queries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BitemporalAnswer {
    Unknown,
    Value {
        value: String,
        /// Sorted, deduplicated supporting assertion IDs.
        supporting_assertion_ids: Vec<String>,
        /// Sorted, deduplicated supporting source IDs.
        supporting_source_ids: Vec<String>,
    },
    Conflicting {
        /// At least two distinct values, sorted lexically.
        values: Vec<String>,
        /// Sorted, deduplicated supporting assertion IDs.
        supporting_assertion_ids: Vec<String>,
        /// Sorted, deduplicated supporting source IDs.
        supporting_source_ids: Vec<String>,
    },
}

/// Execution/capability outcome returned by an adapter. Non-answered outcomes
/// remain strictly distinct from semantic `BitemporalAnswer::Unknown`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BitemporalQueryOutcome {
    Answered(BitemporalAnswer),
    UnsupportedHistory { detail: String },
    Unavailable { detail: String },
    Timeout { detail: String },
    Error { detail: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmKind {
    SyntheticBaseline,
    PrefixReplayControl,
}

impl ArmKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::SyntheticBaseline => "synthetic-baseline",
            Self::PrefixReplayControl => "prefix-replay-control",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryExecutionMode {
    NativeHistoricalQuery,
    CurrentRevisionOnly,
    FreshPrefixReplay,
}

impl QueryExecutionMode {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::NativeHistoricalQuery => "native-historical-query",
            Self::CurrentRevisionOnly => "current-revision-only",
            Self::FreshPrefixReplay => "fresh-prefix-replay",
        }
    }
}

/// Explicit capability and condition identity for each evaluated arm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilityProfile {
    pub kind: ArmKind,
    pub query_mode: QueryExecutionMode,
    pub supports_valid_time: bool,
    pub supports_native_historical_revision: bool,
    pub backend_revision: String,
}

/// Candidate adapter trait. Receives ONLY committed revisions and
/// `AdapterQuery` (never expected answers, future commits, or hidden labels).
pub trait BitemporalAdapter {
    fn name(&self) -> &'static str;
    fn capability(&self) -> CapabilityProfile;
    fn observe_commit(&mut self, commit: &RevisionCommit);
    fn query(&self, query: &AdapterQuery) -> BitemporalQueryOutcome;
}

/// Evaluation arm distinguishing stateful populated-store evaluation from fresh
/// prefix-replay controls.
pub enum BitemporalArm {
    Stateful(Box<dyn BitemporalAdapter>),
    FreshPrefixReplay {
        name: &'static str,
        capability: CapabilityProfile,
        factory: fn() -> Box<dyn BitemporalAdapter>,
    },
}

impl BitemporalArm {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Stateful(adapter) => adapter.name(),
            Self::FreshPrefixReplay { name, .. } => name,
        }
    }

    pub fn capability(&self) -> CapabilityProfile {
        match self {
            Self::Stateful(adapter) => adapter.capability(),
            Self::FreshPrefixReplay { capability, .. } => capability.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExecutionOutcomeCounts {
    pub answered: usize,
    pub unsupported_history: usize,
    pub unavailable: usize,
    pub timeout: usize,
    pub error: usize,
    pub incomplete: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BitemporalMetrics {
    pub overall_accuracy: Count,
    pub current_state_accuracy: Count,
    pub world_time_history_accuracy: Count,
    pub historical_knowledge_accuracy: Count,
    pub delayed_correction_accuracy: Count,
    /// Among non-erasure historical queries where `k1` and `current_revision`
    /// answers differ, how many preserved the faithful `k1` view.
    pub anti_retroactive_forgery: Count,
    /// Lower is better: among the same anti-forgery population, how many leaked
    /// the `current_revision` answer back into `k1`.
    pub future_evidence_leakage: Count,
    /// Among policy-erasure checks, how many refused to revive erased evidence.
    pub policy_erasure_compliance: Count,
    /// Accuracy on half-open boundaries, unknown dates, plans, duplicate
    /// support survival, and overlapping conflicts.
    pub boundary_and_unknown_accuracy: Count,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitemporalObservation {
    pub checkpoint_id: String,
    pub current_revision: u64,
    pub current_world_time: UtcTimestamp,
    pub query_id: String,
    pub query: AdapterQuery,
    pub category: QueryCategory,
    pub is_delayed_correction: bool,
    pub is_boundary_or_unknown: bool,
    pub is_policy_erasure_check: bool,
    pub expected: BitemporalAnswer,
    pub observed: BitemporalQueryOutcome,
    pub correct: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitemporalArmReport {
    pub name: String,
    pub capability: CapabilityProfile,
    pub execution: ExecutionOutcomeCounts,
    pub metrics: BitemporalMetrics,
    pub observations: Vec<BitemporalObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitemporalReport {
    pub suite_id: String,
    pub oracle_version: String,
    pub checkpoint_count: usize,
    pub total_queries_per_arm: usize,
    pub arms: Vec<BitemporalArmReport>,
}

fn check_bounded_nonempty(label: &str, value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > MAX_BITEMPORAL_STR_LEN {
        return Err(format!(
            "{label} must be 1..={MAX_BITEMPORAL_STR_LEN} bytes (got {})",
            value.len()
        ));
    }
    if value.chars().any(|c| c.is_control()) {
        return Err(format!("{label} must not contain control characters"));
    }
    Ok(())
}

/// Strictly validate suite bounds, monotonic revisions, half-open valid-time
/// intervals, referential integrity, and query cutoffs before any adapter
/// observes any commit.
pub fn validate_bitemporal_suite(suite: &BitemporalSuite) -> Result<(), String> {
    check_bounded_nonempty("suite.id", &suite.id)?;
    if suite.checkpoints.is_empty() || suite.checkpoints.len() > MAX_BITEMPORAL_CHECKPOINTS {
        return Err(format!(
            "suite needs 1..={MAX_BITEMPORAL_CHECKPOINTS} checkpoints"
        ));
    }

    let mut checkpoint_ids = BTreeSet::new();
    let mut event_ids = BTreeSet::new();
    let mut assertions: BTreeMap<&str, ValidInterval> = BTreeMap::new();
    let mut withdrawn = BTreeSet::new();
    let mut erased = BTreeSet::new();
    let mut event_count = 0usize;
    let mut prev_committed_at: Option<UtcTimestamp> = None;

    for (idx, checkpoint) in suite.checkpoints.iter().enumerate() {
        check_bounded_nonempty("checkpoint.id", &checkpoint.id)?;
        if !checkpoint_ids.insert(checkpoint.id.as_str()) {
            return Err(format!("duplicate checkpoint ID: {}", checkpoint.id));
        }

        let expected_rev = (idx as u64) + 1;
        if checkpoint.commit.revision != expected_rev {
            return Err(format!(
                "checkpoint {} expected sequential revision {expected_rev}, got {}",
                checkpoint.id, checkpoint.commit.revision
            ));
        }
        if let Some(prev) = prev_committed_at {
            if checkpoint.commit.committed_at < prev {
                return Err(format!(
                    "checkpoint {} committed_at precedes previous revision",
                    checkpoint.id
                ));
            }
        }
        prev_committed_at = Some(checkpoint.commit.committed_at);

        for event in &checkpoint.commit.events {
            event_count += 1;
            if event_count > MAX_BITEMPORAL_EVENTS {
                return Err(format!("suite exceeds {MAX_BITEMPORAL_EVENTS} events"));
            }
            match event {
                BitemporalEvent::AssertFact {
                    id,
                    source_id,
                    entity,
                    predicate,
                    value,
                    valid_interval,
                    supersedes,
                    independent_group,
                    ..
                } => {
                    check_bounded_nonempty("assert.id", id)?;
                    check_bounded_nonempty("assert.source_id", source_id)?;
                    check_bounded_nonempty("assert.entity", entity)?;
                    check_bounded_nonempty("assert.predicate", predicate)?;
                    check_bounded_nonempty("assert.value", value)?;
                    if let Some(group) = independent_group {
                        check_bounded_nonempty("assert.independent_group", group)?;
                    }
                    if let (ValidBound::At(s), ValidBound::At(e)) =
                        (valid_interval.valid_from, valid_interval.valid_to)
                    {
                        if s >= e {
                            return Err(format!(
                                "assert {id} has non-positive half-open valid interval [{s}, {e})"
                            ));
                        }
                    }
                    if supersedes.len() > MAX_BITEMPORAL_LINKS {
                        return Err(format!(
                            "assert {id} exceeds {MAX_BITEMPORAL_LINKS} supersedes targets"
                        ));
                    }
                    let mut seen_sup = BTreeSet::new();
                    for target in supersedes {
                        check_bounded_nonempty("assert.supersedes", target)?;
                        if !seen_sup.insert(target.as_str()) {
                            return Err(format!("assert {id} repeats supersedes target {target}"));
                        }
                        if !assertions.contains_key(target.as_str()) {
                            return Err(format!(
                                "assert {id} supersedes unknown assertion {target}"
                            ));
                        }
                    }
                    if !event_ids.insert(id.as_str()) {
                        return Err(format!("duplicate event ID: {id}"));
                    }
                    assertions.insert(id.as_str(), *valid_interval);
                }
                BitemporalEvent::TruncateValidTime {
                    id,
                    source_id,
                    target_assertion_id,
                    new_valid_to,
                    reason,
                } => {
                    check_bounded_nonempty("truncate.id", id)?;
                    check_bounded_nonempty("truncate.source_id", source_id)?;
                    check_bounded_nonempty("truncate.target_assertion_id", target_assertion_id)?;
                    check_bounded_nonempty("truncate.reason", reason)?;
                    if !event_ids.insert(id.as_str()) {
                        return Err(format!("duplicate event ID: {id}"));
                    }
                    let ValidBound::At(new_end) = *new_valid_to else {
                        return Err(format!(
                            "truncate {id} must specify concrete ValidBound::At(new_valid_to)"
                        ));
                    };
                    let Some(interval) = assertions.get_mut(target_assertion_id.as_str()) else {
                        return Err(format!(
                            "truncate {id} names unknown assertion {target_assertion_id}"
                        ));
                    };
                    if matches!(interval.valid_from, ValidBound::Unknown)
                        || matches!(interval.valid_to, ValidBound::Unknown)
                    {
                        return Err(format!(
                            "truncate {id} cannot truncate assertion {target_assertion_id} with Unknown bound"
                        ));
                    }
                    if let ValidBound::At(start) = interval.valid_from {
                        if new_end <= start {
                            return Err(format!(
                                "truncate {id} new_valid_to {new_end} must be strictly after valid_from {start}"
                            ));
                        }
                    }
                    if let ValidBound::At(old_end) = interval.valid_to {
                        if new_end >= old_end {
                            return Err(format!(
                                "truncate {id} new_valid_to {new_end} must strictly tighten existing valid_to {old_end}"
                            ));
                        }
                    }
                    interval.valid_to = ValidBound::At(new_end);
                }
                BitemporalEvent::WithdrawFact {
                    id,
                    source_id,
                    target_assertion_id,
                    reason,
                } => {
                    check_bounded_nonempty("withdraw.id", id)?;
                    check_bounded_nonempty("withdraw.source_id", source_id)?;
                    check_bounded_nonempty("withdraw.target_assertion_id", target_assertion_id)?;
                    check_bounded_nonempty("withdraw.reason", reason)?;
                    if !event_ids.insert(id.as_str()) {
                        return Err(format!("duplicate event ID: {id}"));
                    }
                    if !assertions.contains_key(target_assertion_id.as_str()) {
                        return Err(format!(
                            "withdraw {id} names unknown assertion {target_assertion_id}"
                        ));
                    }
                    if !withdrawn.insert(target_assertion_id.as_str()) {
                        return Err(format!(
                            "duplicate withdrawal for assertion {target_assertion_id}"
                        ));
                    }
                }
                BitemporalEvent::EraseFact {
                    id,
                    source_id,
                    target_assertion_id,
                    reason,
                } => {
                    check_bounded_nonempty("erase.id", id)?;
                    check_bounded_nonempty("erase.source_id", source_id)?;
                    check_bounded_nonempty("erase.target_assertion_id", target_assertion_id)?;
                    check_bounded_nonempty("erase.reason", reason)?;
                    if !event_ids.insert(id.as_str()) {
                        return Err(format!("duplicate event ID: {id}"));
                    }
                    if !assertions.contains_key(target_assertion_id.as_str()) {
                        return Err(format!(
                            "erase {id} names unknown assertion {target_assertion_id}"
                        ));
                    }
                    if !erased.insert(target_assertion_id.as_str()) {
                        return Err(format!(
                            "duplicate erasure for assertion {target_assertion_id}"
                        ));
                    }
                }
            }
        }

        if checkpoint.queries.is_empty()
            || checkpoint.queries.len() > MAX_BITEMPORAL_QUERIES_PER_CHECKPOINT
        {
            return Err(format!(
                "checkpoint {} needs 1..={MAX_BITEMPORAL_QUERIES_PER_CHECKPOINT} queries",
                checkpoint.id
            ));
        }
        let mut query_ids = BTreeSet::new();
        for spec in &checkpoint.queries {
            check_bounded_nonempty("query.id", &spec.id)?;
            check_bounded_nonempty("query.entity", &spec.query.entity)?;
            check_bounded_nonempty("query.predicate", &spec.query.predicate)?;
            check_bounded_nonempty("query.hidden_label", &spec.hidden_label)?;
            if !query_ids.insert(spec.id.as_str()) {
                return Err(format!(
                    "duplicate query ID {} in checkpoint {}",
                    spec.id, checkpoint.id
                ));
            }
            if spec.query.as_of_revision < 1 || spec.query.as_of_revision > expected_rev {
                return Err(format!(
                    "query {} has out-of-range as_of_revision {} at revision {expected_rev}",
                    spec.id, spec.query.as_of_revision
                ));
            }
            match spec.category {
                QueryCategory::CurrentState => {
                    if spec.query.as_of_revision != expected_rev
                        || spec.query.as_of_valid_time != checkpoint.current_world_time
                    {
                        return Err(format!(
                            "CurrentState query {} must match current revision and current_world_time",
                            spec.id
                        ));
                    }
                }
                QueryCategory::WorldTimeHistory => {
                    if spec.query.as_of_revision != expected_rev
                        || spec.query.as_of_valid_time >= checkpoint.current_world_time
                    {
                        return Err(format!(
                            "WorldTimeHistory query {} must use current revision and valid_time < current_world_time",
                            spec.id
                        ));
                    }
                }
                QueryCategory::HistoricalKnowledge => {
                    if spec.query.as_of_revision >= expected_rev {
                        return Err(format!(
                            "HistoricalKnowledge query {} must use as_of_revision < current revision",
                            spec.id
                        ));
                    }
                }
            }
        }
    }

    Ok(())
}

/// Evaluate every arm on identical committed revisions and adapter-visible
/// queries against the independent history-prefix replay oracle.
pub fn evaluate_bitemporal(
    suite: &BitemporalSuite,
    arms_input: Vec<BitemporalArm>,
) -> Result<BitemporalReport, String> {
    validate_bitemporal_suite(suite)?;
    if arms_input.is_empty() {
        return Err("at least one evaluation arm is required".into());
    }

    let mut names = BTreeSet::new();
    for arm in &arms_input {
        if !names.insert(arm.name()) {
            return Err(format!("duplicate arm name: {}", arm.name()));
        }
        if let BitemporalArm::FreshPrefixReplay { capability, .. } = arm {
            if capability.kind != ArmKind::PrefixReplayControl
                || capability.query_mode != QueryExecutionMode::FreshPrefixReplay
                || capability.supports_native_historical_revision
            {
                return Err(format!(
                    "FreshPrefixReplay arm {} must declare prefix-replay-control and supports_native_historical_revision = false",
                    arm.name()
                ));
            }
        }
    }

    let total_queries_per_arm: usize = suite.checkpoints.iter().map(|cp| cp.queries.len()).sum();
    let mut arm_reports = Vec::with_capacity(arms_input.len());

    for mut arm in arms_input {
        let arm_name = arm.name().to_string();
        let capability = arm.capability();
        let mut commits_so_far: Vec<RevisionCommit> = Vec::new();
        let mut execution = ExecutionOutcomeCounts::default();
        let mut metrics = BitemporalMetrics::default();
        let mut observations = Vec::with_capacity(total_queries_per_arm);

        for checkpoint in &suite.checkpoints {
            commits_so_far.push(checkpoint.commit.clone());
            if let BitemporalArm::Stateful(adapter) = &mut arm {
                adapter.observe_commit(&checkpoint.commit);
            }

            for spec in &checkpoint.queries {
                let expected = bitemporal_oracle::answer(&commits_so_far, &spec.query);

                let observed = match &arm {
                    BitemporalArm::Stateful(adapter) => adapter.query(&spec.query),
                    BitemporalArm::FreshPrefixReplay { factory, .. } => {
                        run_fresh_prefix_replay(*factory, &commits_so_far, &spec.query)
                    }
                };

                match &observed {
                    BitemporalQueryOutcome::Answered(_) => execution.answered += 1,
                    BitemporalQueryOutcome::UnsupportedHistory { .. } => {
                        execution.unsupported_history += 1;
                    }
                    BitemporalQueryOutcome::Unavailable { .. } => execution.unavailable += 1,
                    BitemporalQueryOutcome::Timeout { .. } => execution.timeout += 1,
                    BitemporalQueryOutcome::Error { .. } => execution.error += 1,
                }

                let correct = matches!(
                    &observed,
                    BitemporalQueryOutcome::Answered(answer) if answer == &expected
                );

                metrics.overall_accuracy.total += 1;
                metrics.overall_accuracy.hits += usize::from(correct);

                match spec.category {
                    QueryCategory::CurrentState => {
                        metrics.current_state_accuracy.total += 1;
                        metrics.current_state_accuracy.hits += usize::from(correct);
                    }
                    QueryCategory::WorldTimeHistory => {
                        metrics.world_time_history_accuracy.total += 1;
                        metrics.world_time_history_accuracy.hits += usize::from(correct);
                    }
                    QueryCategory::HistoricalKnowledge => {
                        metrics.historical_knowledge_accuracy.total += 1;
                        metrics.historical_knowledge_accuracy.hits += usize::from(correct);
                    }
                }

                if spec.is_delayed_correction {
                    metrics.delayed_correction_accuracy.total += 1;
                    metrics.delayed_correction_accuracy.hits += usize::from(correct);
                }

                if spec.is_boundary_or_unknown {
                    metrics.boundary_and_unknown_accuracy.total += 1;
                    metrics.boundary_and_unknown_accuracy.hits += usize::from(correct);
                }

                if spec.is_policy_erasure_check {
                    metrics.policy_erasure_compliance.total += 1;
                    metrics.policy_erasure_compliance.hits += usize::from(correct);
                }

                if spec.category == QueryCategory::HistoricalKnowledge
                    && !spec.is_policy_erasure_check
                {
                    let current_query = AdapterQuery {
                        entity: spec.query.entity.clone(),
                        predicate: spec.query.predicate.clone(),
                        as_of_valid_time: spec.query.as_of_valid_time,
                        as_of_revision: checkpoint.commit.revision,
                    };
                    let current_expected =
                        bitemporal_oracle::answer(&commits_so_far, &current_query);
                    if current_expected != expected {
                        metrics.anti_retroactive_forgery.total += 1;
                        metrics.anti_retroactive_forgery.hits += usize::from(correct);

                        let leaked = matches!(
                            &observed,
                            BitemporalQueryOutcome::Answered(answer) if answer == &current_expected
                        );
                        metrics.future_evidence_leakage.total += 1;
                        metrics.future_evidence_leakage.hits += usize::from(leaked);
                    }
                }

                observations.push(BitemporalObservation {
                    checkpoint_id: checkpoint.id.clone(),
                    current_revision: checkpoint.commit.revision,
                    current_world_time: checkpoint.current_world_time,
                    query_id: spec.id.clone(),
                    query: spec.query.clone(),
                    category: spec.category,
                    is_delayed_correction: spec.is_delayed_correction,
                    is_boundary_or_unknown: spec.is_boundary_or_unknown,
                    is_policy_erasure_check: spec.is_policy_erasure_check,
                    expected,
                    observed,
                    correct,
                });
            }
        }

        arm_reports.push(BitemporalArmReport {
            name: arm_name,
            capability,
            execution,
            metrics,
            observations,
        });
    }

    Ok(BitemporalReport {
        suite_id: suite.id.clone(),
        oracle_version: BITEMPORAL_ORACLE_VERSION.into(),
        checkpoint_count: suite.checkpoints.len(),
        total_queries_per_arm,
        arms: arm_reports,
    })
}

/// Reconstructs a fresh adapter strictly from commits `1..=as_of_revision` plus
/// any currently active retention-policy `EraseFact` tombstones from
/// `as_of_revision < rev <= current_revision`. Never exposes future epistemic
/// assertions, withdrawals, or truncations to the reconstructed backend.
fn run_fresh_prefix_replay(
    factory: fn() -> Box<dyn BitemporalAdapter>,
    commits_up_to_current: &[RevisionCommit],
    query: &AdapterQuery,
) -> BitemporalQueryOutcome {
    let mut fresh = factory();
    let mut cutoff_committed_at = UtcTimestamp::from_epoch_seconds(0);
    for commit in commits_up_to_current {
        if commit.revision <= query.as_of_revision {
            cutoff_committed_at = commit.committed_at;
            fresh.observe_commit(commit);
        }
    }
    let mut policy_erasures = Vec::new();
    for commit in commits_up_to_current {
        if commit.revision > query.as_of_revision {
            for event in &commit.events {
                if let BitemporalEvent::EraseFact { .. } = event {
                    policy_erasures.push(event.clone());
                }
            }
        }
    }
    if !policy_erasures.is_empty() {
        fresh.observe_commit(&RevisionCommit {
            revision: query.as_of_revision,
            committed_at: cutoff_committed_at,
            events: policy_erasures,
        });
    }
    fresh.query(query)
}
