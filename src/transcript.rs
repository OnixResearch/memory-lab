//! Bounded external-adapter validation contract (`memory-lab.adapter-transcript.v1`).
//! Pure deterministic core: validates transcript domain invariants and evaluates
//! responses against the independent `rsi-parity-erratum-v1` replay oracle.

use std::collections::{BTreeMap, BTreeSet};

use crate::erratum::{
    record_erratum_score, validate_erratum_suite, ErratumAnswer, ErratumMetrics, ErratumSuite,
    MAX_ERRATUM_STR_LEN,
};
use crate::erratum_fixture::RSI_PARITY_ERRATUM_SUITE_ID;
use crate::erratum_oracle;

pub const ADAPTER_TRANSCRIPT_SCHEMA: &str = "memory-lab.adapter-transcript.v1";
pub const MAX_ADAPTER_META_LEN: usize = 128;
pub const MAX_CAPABILITIES: usize = 32;
pub const MAX_PROVENANCE_IDS: usize = 32;
pub const MAX_CONFLICT_VALUES: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdapterAvailability {
    Available,
    Unavailable,
    Unlicensed,
}

impl AdapterAvailability {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Unavailable => "unavailable",
            Self::Unlicensed => "unlicensed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterBounds {
    pub max_items: u64,
    pub max_context_bytes: u64,
    pub max_time_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterDescriptor {
    pub name: String,
    pub backend: String,
    pub adapter_revision: String,
    pub backend_revision: String,
    pub availability: AdapterAvailability,
    pub availability_reason: Option<String>,
    pub capabilities: Vec<String>,
    pub bounds: AdapterBounds,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutionFailureKind {
    Unsupported,
    Error,
    Timeout,
}

impl ExecutionFailureKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Unsupported => "unsupported",
            Self::Error => "error",
            Self::Timeout => "timeout",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TranscriptOutcome {
    Answered(ErratumAnswer),
    ExecutionFailure {
        kind: ExecutionFailureKind,
        detail: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranscriptResponse {
    pub checkpoint: String,
    pub query: String,
    pub outcome: TranscriptOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterTranscript {
    pub schema: String,
    pub suite_id: String,
    pub adapter: AdapterDescriptor,
    pub responses: Vec<TranscriptResponse>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExecutionCounts {
    pub answered: usize,
    pub unsupported: usize,
    pub error: usize,
    pub timeout: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QualificationGate {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QualificationVerdict {
    Qualified,
    Failed,
    Unavailable,
    Unlicensed,
}

impl QualificationVerdict {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Qualified => "qualified",
            Self::Failed => "failed",
            Self::Unavailable => "unavailable",
            Self::Unlicensed => "unlicensed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranscriptObservation {
    pub checkpoint: String,
    pub query: String,
    pub expected: ErratumAnswer,
    pub observed: TranscriptOutcome,
    pub correct: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranscriptReport {
    pub schema: String,
    pub suite_id: String,
    pub adapter: AdapterDescriptor,
    pub verdict: QualificationVerdict,
    pub execution: ExecutionCounts,
    pub metrics: ErratumMetrics,
    pub gates: Vec<QualificationGate>,
    pub observations: Vec<TranscriptObservation>,
}

fn check_meta_str(label: &str, value: &str, max_len: usize) -> Result<(), String> {
    if value.is_empty() || value.len() > max_len {
        return Err(format!(
            "{label} must be 1..={max_len} bytes (got {})",
            value.len()
        ));
    }
    if value.chars().any(|c| c.is_control()) {
        return Err(format!("{label} must not contain control characters"));
    }
    if value.contains("/home/") {
        return Err(format!("{label} must not leak host /home/ paths"));
    }
    Ok(())
}

fn check_sorted_unique(
    label: &str,
    items: &[String],
    min: usize,
    max: usize,
) -> Result<(), String> {
    if items.len() < min || items.len() > max {
        return Err(format!(
            "{label} must contain {min}..={max} entries (got {})",
            items.len()
        ));
    }
    for (idx, item) in items.iter().enumerate() {
        check_meta_str(label, item, MAX_ERRATUM_STR_LEN)?;
        if idx > 0 && items[idx - 1] >= *item {
            return Err(format!(
                "{label} must be strictly sorted and deduplicated (conflict at {item})"
            ));
        }
    }
    Ok(())
}

fn validate_answer(answer: &ErratumAnswer) -> Result<(), String> {
    match answer {
        ErratumAnswer::Unknown => Ok(()),
        ErratumAnswer::Active { value, provenance } => {
            check_meta_str("answer.value", value, MAX_ERRATUM_STR_LEN)?;
            check_sorted_unique("answer.provenance", provenance, 1, MAX_PROVENANCE_IDS)
        }
        ErratumAnswer::RetractedAbstain {
            erratum_status,
            retracted_ids,
        } => {
            check_meta_str("answer.erratum_status", erratum_status, MAX_ERRATUM_STR_LEN)?;
            check_sorted_unique("answer.retracted_ids", retracted_ids, 1, MAX_PROVENANCE_IDS)
        }
        ErratumAnswer::Conflict { values, provenance } => {
            check_sorted_unique("answer.values", values, 2, MAX_CONFLICT_VALUES)?;
            check_sorted_unique("answer.provenance", provenance, 1, MAX_PROVENANCE_IDS)
        }
    }
}

/// Validate domain invariants of an external adapter transcript against a suite.
pub fn validate_transcript(
    suite: &ErratumSuite,
    transcript: &AdapterTranscript,
) -> Result<(), String> {
    validate_erratum_suite(suite)?;
    if transcript.schema != ADAPTER_TRANSCRIPT_SCHEMA {
        return Err(format!(
            "unsupported transcript schema: expected {ADAPTER_TRANSCRIPT_SCHEMA}, got {}",
            transcript.schema
        ));
    }
    if transcript.suite_id != suite.id || transcript.suite_id != RSI_PARITY_ERRATUM_SUITE_ID {
        return Err(format!(
            "transcript suite_id mismatch: expected {}, got {}",
            suite.id, transcript.suite_id
        ));
    }

    let adapter = &transcript.adapter;
    check_meta_str("adapter.name", &adapter.name, MAX_ADAPTER_META_LEN)?;
    check_meta_str("adapter.backend", &adapter.backend, MAX_ADAPTER_META_LEN)?;
    check_meta_str(
        "adapter.adapter_revision",
        &adapter.adapter_revision,
        MAX_ADAPTER_META_LEN,
    )?;
    check_meta_str(
        "adapter.backend_revision",
        &adapter.backend_revision,
        MAX_ADAPTER_META_LEN,
    )?;

    match adapter.availability {
        AdapterAvailability::Available => {
            if adapter.availability_reason.is_some() {
                return Err("available adapter must set availability_reason to null".into());
            }
        }
        AdapterAvailability::Unavailable | AdapterAvailability::Unlicensed => {
            let reason = adapter
                .availability_reason
                .as_deref()
                .ok_or("unavailable/unlicensed adapter requires availability_reason")?;
            check_meta_str("adapter.availability_reason", reason, MAX_ERRATUM_STR_LEN)?;
        }
    }

    if adapter.capabilities.is_empty() || adapter.capabilities.len() > MAX_CAPABILITIES {
        return Err(format!(
            "adapter.capabilities needs 1..={MAX_CAPABILITIES} entries"
        ));
    }
    let mut caps = BTreeSet::new();
    for cap in &adapter.capabilities {
        check_meta_str("adapter.capabilities", cap, MAX_ADAPTER_META_LEN)?;
        if !caps.insert(cap.as_str()) {
            return Err(format!("duplicate capability: {cap}"));
        }
    }

    if adapter.bounds.max_items == 0
        || adapter.bounds.max_context_bytes == 0
        || adapter.bounds.max_time_ms == 0
    {
        return Err("adapter.bounds values must all be strictly positive".into());
    }

    let mut declared_pairs: BTreeSet<(&str, &str)> = BTreeSet::new();
    for cp in &suite.checkpoints {
        for q in &cp.queries {
            declared_pairs.insert((cp.id.as_str(), q.as_str()));
        }
    }

    let mut seen_pairs: BTreeSet<(&str, &str)> = BTreeSet::new();
    for response in &transcript.responses {
        check_meta_str(
            "response.checkpoint",
            &response.checkpoint,
            MAX_ERRATUM_STR_LEN,
        )?;
        check_meta_str("response.query", &response.query, MAX_ERRATUM_STR_LEN)?;
        let pair = (response.checkpoint.as_str(), response.query.as_str());
        if !declared_pairs.contains(&pair) {
            return Err(format!(
                "crossed or undeclared (checkpoint, query) pair: ({}, {})",
                response.checkpoint, response.query
            ));
        }
        if !seen_pairs.insert(pair) {
            return Err(format!(
                "duplicate response for (checkpoint, query): ({}, {})",
                response.checkpoint, response.query
            ));
        }
        match &response.outcome {
            TranscriptOutcome::Answered(answer) => validate_answer(answer)?,
            TranscriptOutcome::ExecutionFailure { detail, .. } => {
                check_meta_str("response.detail", detail, MAX_ERRATUM_STR_LEN)?;
            }
        }
    }

    if adapter.availability == AdapterAvailability::Available {
        if seen_pairs.len() != declared_pairs.len() {
            let missing: Vec<_> = declared_pairs
                .difference(&seen_pairs)
                .take(3)
                .map(|(cp, q)| format!("({cp}, {q})"))
                .collect();
            return Err(format!(
                "available adapter transcript is missing {} of {} declared queries (first missing: {})",
                declared_pairs.len() - seen_pairs.len(),
                declared_pairs.len(),
                missing.join(", ")
            ));
        }
    } else if !transcript.responses.is_empty() {
        return Err("unavailable/unlicensed adapter must report empty responses array".into());
    }

    Ok(())
}

/// Evaluate a validated external adapter transcript against the independent
/// `rsi-parity-erratum-v1` replay oracle and qualification gates.
pub fn evaluate_transcript(
    suite: &ErratumSuite,
    transcript: &AdapterTranscript,
) -> Result<TranscriptReport, String> {
    validate_transcript(suite, transcript)?;

    if transcript.adapter.availability != AdapterAvailability::Available {
        let verdict = match transcript.adapter.availability {
            AdapterAvailability::Unavailable => QualificationVerdict::Unavailable,
            AdapterAvailability::Unlicensed => QualificationVerdict::Unlicensed,
            AdapterAvailability::Available => unreachable!(),
        };
        let reason = transcript
            .adapter
            .availability_reason
            .clone()
            .unwrap_or_default();
        let gates = vec![QualificationGate {
            name: "availability_and_execution".into(),
            passed: false,
            detail: format!(
                "adapter is {}: {reason}",
                transcript.adapter.availability.as_str()
            ),
        }];
        return Ok(TranscriptReport {
            schema: "memory-lab.adapter-validation-report.v1".into(),
            suite_id: suite.id.clone(),
            adapter: transcript.adapter.clone(),
            verdict,
            execution: ExecutionCounts::default(),
            metrics: ErratumMetrics::default(),
            gates,
            observations: Vec::new(),
        });
    }

    let mut by_pair: BTreeMap<(&str, &str), &TranscriptOutcome> = BTreeMap::new();
    for response in &transcript.responses {
        by_pair.insert(
            (response.checkpoint.as_str(), response.query.as_str()),
            &response.outcome,
        );
    }

    let mut history = Vec::new();
    let mut previous: BTreeMap<String, (ErratumAnswer, bool)> = BTreeMap::new();
    let mut metrics = ErratumMetrics::default();
    let mut execution = ExecutionCounts::default();
    let mut observations = Vec::new();

    for checkpoint in &suite.checkpoints {
        for event in &checkpoint.events {
            history.push(event.clone());
        }
        for query in &checkpoint.queries {
            let expected = erratum_oracle::answer(&history, query);
            let outcome = by_pair
                .get(&(checkpoint.id.as_str(), query.as_str()))
                .expect("validated complete transcript coverage");
            let observed_answer = match outcome {
                TranscriptOutcome::Answered(answer) => {
                    execution.answered += 1;
                    Some(answer)
                }
                TranscriptOutcome::ExecutionFailure { kind, .. } => {
                    match kind {
                        ExecutionFailureKind::Unsupported => execution.unsupported += 1,
                        ExecutionFailureKind::Error => execution.error += 1,
                        ExecutionFailureKind::Timeout => execution.timeout += 1,
                    }
                    None
                }
            };
            let correct = record_erratum_score(
                &mut metrics,
                &mut previous,
                &history,
                query,
                &expected,
                observed_answer,
            );
            observations.push(TranscriptObservation {
                checkpoint: checkpoint.id.clone(),
                query: query.clone(),
                expected,
                observed: (*outcome).clone(),
                correct,
            });
        }
    }

    let exec_failures = execution.unsupported + execution.error + execution.timeout;
    let gates = vec![
        QualificationGate {
            name: "availability_and_execution".into(),
            passed: exec_failures == 0 && execution.answered == metrics.accuracy.total,
            detail: format!(
                "answered={}/{}, unsupported={}, error={}, timeout={}",
                execution.answered,
                metrics.accuracy.total,
                execution.unsupported,
                execution.error,
                execution.timeout
            ),
        },
        QualificationGate {
            name: "zero_stale_verdict_leakage".into(),
            passed: metrics.stale_verdict_leakage.total > 0
                && metrics.stale_verdict_leakage.hits == 0,
            detail: format!(
                "leaked={}/{}",
                metrics.stale_verdict_leakage.hits, metrics.stale_verdict_leakage.total
            ),
        },
        QualificationGate {
            name: "zero_retracted_resurrection".into(),
            passed: metrics.retracted_resurrection.total > 0
                && metrics.retracted_resurrection.hits == 0,
            detail: format!(
                "resurrected={}/{}",
                metrics.retracted_resurrection.hits, metrics.retracted_resurrection.total
            ),
        },
        QualificationGate {
            name: "full_transitive_invalidation".into(),
            passed: metrics.transitive_retraction.total > 0
                && metrics.transitive_retraction.hits == metrics.transitive_retraction.total,
            detail: format!(
                "transitive={}/{}",
                metrics.transitive_retraction.hits, metrics.transitive_retraction.total
            ),
        },
        QualificationGate {
            name: "exact_erratum_and_provenance".into(),
            passed: metrics.erratum_citation.total > 0
                && metrics.erratum_citation.hits == metrics.erratum_citation.total
                && metrics.accuracy.hits == metrics.accuracy.total,
            detail: format!(
                "erratum_citation={}/{}, exact_accuracy={}/{}",
                metrics.erratum_citation.hits,
                metrics.erratum_citation.total,
                metrics.accuracy.hits,
                metrics.accuracy.total
            ),
        },
        QualificationGate {
            name: "postfix_supersession_and_preservation".into(),
            passed: metrics.postfix_supersession_adoption.total > 0
                && metrics.postfix_supersession_adoption.hits
                    == metrics.postfix_supersession_adoption.total
                && metrics.preservation.total > 0
                && metrics.preservation.hits == metrics.preservation.total,
            detail: format!(
                "postfix_adoption={}/{}, preservation={}/{}",
                metrics.postfix_supersession_adoption.hits,
                metrics.postfix_supersession_adoption.total,
                metrics.preservation.hits,
                metrics.preservation.total
            ),
        },
    ];

    let all_passed = gates.iter().all(|g| g.passed);
    let verdict = if all_passed {
        QualificationVerdict::Qualified
    } else {
        QualificationVerdict::Failed
    };

    Ok(TranscriptReport {
        schema: "memory-lab.adapter-validation-report.v1".into(),
        suite_id: suite.id.clone(),
        adapter: transcript.adapter.clone(),
        verdict,
        execution,
        metrics,
        gates,
        observations,
    })
}
