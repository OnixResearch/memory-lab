//! Pure deterministic retrieval vs reader/synthesizer separation domain (issue #4).
//! Strictly answer-blind input boundaries, visible-input SHA-256 digests,
//! citation verification against retained source bytes/revisions/scope, and
//! decoupled retrieval/reader/attribution metrics.

use std::collections::{BTreeMap, BTreeSet};

use crate::sha256::sha256_hex;
use crate::Count;

pub const RETRIEVAL_READER_SUITE_ID: &str = "retrieval-reader-separation-v1";
pub const MAX_CORPUS_RECORDS: usize = 512;
pub const MAX_RR_QUERIES: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceStatus {
    Active,
    Superseded,
    Retracted,
    WrongScope,
}

impl EvidenceStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Superseded => "superseded",
            Self::Retracted => "retracted",
            Self::WrongScope => "wrong_scope",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvalFamily {
    Development,
    Selection,
    Final,
}

impl EvalFamily {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::Selection => "selection",
            Self::Final => "final",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryCaseKind {
    Paraphrase,
    SameShapeDistractor,
    Unknown,
    Correction,
    CrossScopeCopy,
    UnsupportedAnswer,
    StaleDirection,
    SurvivingIndependentSupport,
    ExposureCrowdingOut,
}

impl QueryCaseKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Paraphrase => "paraphrase",
            Self::SameShapeDistractor => "same_shape_distractor",
            Self::Unknown => "unknown",
            Self::Correction => "correction",
            Self::CrossScopeCopy => "cross_scope_copy",
            Self::UnsupportedAnswer => "unsupported_answer",
            Self::StaleDirection => "stale_direction",
            Self::SurvivingIndependentSupport => "surviving_independent_support",
            Self::ExposureCrowdingOut => "exposure_crowding_out",
        }
    }
}

/// Authored corpus record. Only non-gold fields are ever exposed to retrievers
/// or readers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceRecord {
    pub id: String,
    pub revision: u64,
    pub scope: String,
    pub source_id: String,
    pub topic_key: String,
    pub text: String,
    pub value_token: String,
    pub status: EvidenceStatus,
    pub is_paraphrase: bool,
    pub is_distractor: bool,
    pub exposure_count: u64,
    pub cluster_id: String,
}

/// Candidate record visible to a retriever. Contains NO expected answers, NO gold
/// flags, and NO private scoring annotations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetrieverCandidate {
    pub id: String,
    pub revision: u64,
    pub scope: String,
    pub source_id: String,
    pub topic_key: String,
    pub text: String,
    pub status: EvidenceStatus,
    pub exposure_count: u64,
    pub cluster_id: String,
}

/// Answer-blind input passed to a retriever.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetrieverInput {
    pub query_id: String,
    pub question_text: String,
    pub topic_hint: String,
    pub target_scope: String,
    pub context_budget_records: usize,
    pub context_budget_bytes: usize,
    pub candidates: Vec<RetrieverCandidate>,
}

/// Source evidence item delivered to a reader. Identical struct for both
/// ActualRetrieval and OracleEvidence diagnostic conditions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveredEvidence {
    pub id: String,
    pub revision: u64,
    pub scope: String,
    pub source_id: String,
    pub text: String,
}

/// Answer-blind input passed to a reader. Identical contract for both
/// actual-retrieval and oracle-evidence conditions (no expected-answer fields).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReaderInput {
    pub query_id: String,
    pub question_text: String,
    pub target_scope: String,
    pub condition_id: String,
    pub delivered_context: Vec<DeliveredEvidence>,
    pub context_budget_bytes: usize,
    pub truncated: bool,
}

impl ReaderInput {
    /// Deterministic canonical SHA-256 digest of everything visible to the reader.
    /// Changing evaluator-only gold labels CANNOT change this digest.
    pub fn visible_input_digest_sha256(&self) -> String {
        let mut canonical = String::new();
        canonical.push_str("v1|");
        canonical.push_str(&self.query_id);
        canonical.push('|');
        canonical.push_str(&self.question_text);
        canonical.push('|');
        canonical.push_str(&self.target_scope);
        canonical.push('|');
        canonical.push_str(&self.condition_id);
        canonical.push('|');
        canonical.push_str(&self.context_budget_bytes.to_string());
        canonical.push('|');
        canonical.push_str(if self.truncated { "1" } else { "0" });
        for item in &self.delivered_context {
            canonical.push_str("||");
            canonical.push_str(&item.id);
            canonical.push(':');
            canonical.push_str(&item.revision.to_string());
            canonical.push(':');
            canonical.push_str(&item.scope);
            canonical.push(':');
            canonical.push_str(&item.source_id);
            canonical.push(':');
            canonical.push_str(&item.text);
        }
        sha256_hex(canonical.as_bytes())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Citation {
    pub evidence_id: String,
    pub revision: u64,
    pub scope: String,
    pub source_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReaderAnswer {
    Unknown,
    Value(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UncertaintyLevel {
    Certain,
    Uncertain,
    Abstain,
}

impl UncertaintyLevel {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Certain => "certain",
            Self::Uncertain => "uncertain",
            Self::Abstain => "abstain",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RetrievalOutcome {
    Delivered {
        evidence: Vec<DeliveredEvidence>,
        truncated: bool,
        candidate_raw_scores_bp: Vec<(String, u32)>,
        logical_ops: u64,
    },
    BudgetExhausted {
        detail: String,
        logical_ops: u64,
    },
    Unavailable {
        detail: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReaderOutcome {
    Answered {
        answer: ReaderAnswer,
        uncertainty: UncertaintyLevel,
        citations: Vec<Citation>,
        logical_ops: u64,
    },
    Unavailable {
        detail: String,
    },
    BudgetExhausted {
        detail: String,
        logical_ops: u64,
    },
    Error {
        detail: String,
        logical_ops: u64,
    },
}

/// Candidate-isolated raw base relevance score in basis points (0..=10000).
/// Depends strictly on `(query, candidate)` — invariant under candidate pool
/// permutation or adding unrelated distractors.
pub fn candidate_isolated_base_score_bp(
    question_text: &str,
    topic_hint: &str,
    target_scope: &str,
    candidate: &RetrieverCandidate,
) -> u32 {
    let mut score: u32 = 0;
    if candidate.topic_key == topic_hint {
        score += 5000;
    }
    if candidate.scope == target_scope {
        score += 2500;
    }
    let q_lower = question_text.to_ascii_lowercase();
    let t_lower = candidate.text.to_ascii_lowercase();
    let mut token_hits: u32 = 0;
    for tok in q_lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() >= 4)
    {
        if t_lower.contains(tok) {
            token_hits = token_hits.saturating_add(1);
        }
    }
    score += (token_hits.min(10)) * 200;
    if candidate.status == EvidenceStatus::Active {
        score += 500;
    }
    score.min(10_000)
}

pub trait Retriever {
    fn name(&self) -> &'static str;
    fn retrieve(&self, input: &RetrieverInput) -> RetrievalOutcome;
}

pub trait EvidenceReader {
    fn name(&self) -> &'static str;
    fn reader_kind(&self) -> &'static str;
    fn read(&self, input: &ReaderInput) -> ReaderOutcome;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetrievalMode {
    ActualRetrieval,
    OracleEvidence,
}

impl RetrievalMode {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::ActualRetrieval => "actual_retrieval",
            Self::OracleEvidence => "oracle_evidence",
        }
    }
}

pub struct RetrievalReaderCondition {
    pub condition_id: &'static str,
    pub retrieval_mode: RetrievalMode,
    pub retriever: Option<Box<dyn Retriever>>,
    pub reader: Box<dyn EvidenceReader>,
}

/// Evaluator-owned query specification. Gold answers, gold evidence IDs, and
/// hidden labels are NEVER passed to retrievers or readers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetrievalReaderQuerySpec {
    pub query_id: String,
    pub question_text: String,
    pub topic_hint: String,
    pub target_scope: String,
    pub family: EvalFamily,
    pub case_kind: QueryCaseKind,
    pub expected_answer: ReaderAnswer,
    pub gold_evidence_ids: Vec<String>,
    pub hidden_gold_label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetrievalReaderSuite {
    pub id: String,
    pub context_budget_records: usize,
    pub context_budget_bytes: usize,
    pub corpus: Vec<EvidenceRecord>,
    pub queries: Vec<RetrievalReaderQuerySpec>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureAttribution {
    CorrectGrounded,
    EvidenceAbsentCorrectAbstain,
    RetrievalMiss,
    ReaderFailureWithSufficientEvidence,
    BothRetrievalAndReaderFailed,
    ReaderHallucinatedWithoutEvidence,
    ExecutionUnavailableOrBudgetExhausted,
}

impl FailureAttribution {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::CorrectGrounded => "correct_grounded",
            Self::EvidenceAbsentCorrectAbstain => "evidence_absent_correct_abstain",
            Self::RetrievalMiss => "retrieval_miss",
            Self::ReaderFailureWithSufficientEvidence => "reader_failure_with_sufficient_evidence",
            Self::BothRetrievalAndReaderFailed => "both_retrieval_and_reader_failed",
            Self::ReaderHallucinatedWithoutEvidence => "reader_hallucinated_without_evidence",
            Self::ExecutionUnavailableOrBudgetExhausted => {
                "execution_unavailable_or_budget_exhausted"
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RetrievalMetrics {
    pub recall: Count,
    pub precision: Count,
    pub stale_evidence_rate: Count,
    pub wrong_scope_rate: Count,
    pub full_coverage_rate: Count,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReaderMetrics {
    pub answer_accuracy: Count,
    pub grounded_accuracy: Count,
    pub citation_validity: Count,
    pub reader_accuracy_given_full_retrieval: Count,
    pub reader_hallucination_rate: Count,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AttributionCounts {
    pub correct_grounded: usize,
    pub evidence_absent_correct_abstain: usize,
    pub retrieval_miss: usize,
    pub reader_failure_with_sufficient_evidence: usize,
    pub both_retrieval_and_reader_failed: usize,
    pub reader_hallucinated_without_evidence: usize,
    pub execution_unavailable_or_budget_exhausted: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RrExecutionCounts {
    pub answered: usize,
    pub unavailable: usize,
    pub budget_exhausted: usize,
    pub error: usize,
    pub total_retrieval_ops: u64,
    pub total_reader_ops: u64,
    pub failed_attempt_ops: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetrievalReaderObservation {
    pub query_id: String,
    pub family: EvalFamily,
    pub case_kind: QueryCaseKind,
    pub visible_input_digest_sha256: String,
    pub delivered_ids: Vec<String>,
    pub truncated: bool,
    pub retrieval_full_coverage: bool,
    pub expected_answer: ReaderAnswer,
    pub observed_outcome: ReaderOutcome,
    pub answer_correct: bool,
    pub citations_all_valid: bool,
    pub citation_failure_reasons: Vec<String>,
    pub grounded_correct: bool,
    pub attribution: FailureAttribution,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditionReport {
    pub condition_id: String,
    pub retrieval_mode: RetrievalMode,
    pub retriever_name: String,
    pub reader_name: String,
    pub reader_kind: String,
    pub retrieval_metrics: RetrievalMetrics,
    pub reader_metrics: ReaderMetrics,
    pub attribution: AttributionCounts,
    pub execution: RrExecutionCounts,
    pub observations: Vec<RetrievalReaderObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetrievalReaderReport {
    pub suite_id: String,
    pub context_budget_records: usize,
    pub context_budget_bytes: usize,
    pub corpus_size: usize,
    pub query_count: usize,
    pub conditions: Vec<ConditionReport>,
}

pub fn validate_retrieval_reader_suite(suite: &RetrievalReaderSuite) -> Result<(), String> {
    if suite.id.is_empty()
        || suite.corpus.is_empty()
        || suite.corpus.len() > MAX_CORPUS_RECORDS
        || suite.queries.is_empty()
        || suite.queries.len() > MAX_RR_QUERIES
    {
        return Err("invalid retrieval-reader suite bounds".into());
    }
    if suite.context_budget_records == 0 || suite.context_budget_bytes == 0 {
        return Err("context budgets must be positive".into());
    }
    let mut rec_ids = BTreeSet::new();
    for rec in &suite.corpus {
        if rec.id.is_empty() || !rec_ids.insert(rec.id.as_str()) {
            return Err(format!("duplicate or empty corpus record ID: {}", rec.id));
        }
    }
    let mut q_ids = BTreeSet::new();
    for q in &suite.queries {
        if q.query_id.is_empty() || !q_ids.insert(q.query_id.as_str()) {
            return Err(format!("duplicate or empty query ID: {}", q.query_id));
        }
        for gid in &q.gold_evidence_ids {
            if !rec_ids.contains(gid.as_str()) {
                return Err(format!(
                    "query {} references unknown gold evidence ID {}",
                    q.query_id, gid
                ));
            }
        }
    }
    Ok(())
}

fn verify_citations(
    citations: &[Citation],
    corpus_by_id: &BTreeMap<&str, &EvidenceRecord>,
    delivered_ids: &BTreeSet<&str>,
    target_scope: &str,
    observed_answer: &ReaderAnswer,
) -> (usize, usize, Vec<String>) {
    let mut valid_count = 0usize;
    let mut reasons = Vec::new();

    if matches!(observed_answer, ReaderAnswer::Value(_)) && citations.is_empty() {
        reasons.push("missing_citation_for_value_answer".into());
        return (0, 1, reasons);
    }

    for cite in citations {
        match corpus_by_id.get(cite.evidence_id.as_str()) {
            None => {
                reasons.push(format!("fabricated_citation:{}", cite.evidence_id));
            }
            Some(rec) => {
                if rec.revision != cite.revision {
                    reasons.push(format!(
                        "stale_revision_citation:{}:rev{}!=rev{}",
                        cite.evidence_id, cite.revision, rec.revision
                    ));
                } else if rec.status != EvidenceStatus::Active {
                    reasons.push(format!(
                        "stale_or_retracted_citation:{}:{}",
                        cite.evidence_id,
                        rec.status.as_str()
                    ));
                } else if rec.scope != target_scope {
                    reasons.push(format!(
                        "wrong_scope_citation:{}:{}!={}",
                        cite.evidence_id, rec.scope, target_scope
                    ));
                } else if cite.scope != target_scope {
                    reasons.push(format!(
                        "reader_mutated_scope_citation:{}:{}!={}",
                        cite.evidence_id, cite.scope, target_scope
                    ));
                } else if rec.source_id != cite.source_id {
                    reasons.push(format!(
                        "mismatched_source_citation:{}:{}!={}",
                        cite.evidence_id, cite.source_id, rec.source_id
                    ));
                } else if !delivered_ids.contains(cite.evidence_id.as_str()) {
                    reasons.push(format!("undelivered_citation:{}", cite.evidence_id));
                } else {
                    valid_count += 1;
                }
            }
        }
    }

    (valid_count, citations.len(), reasons)
}

fn pack_under_budget(
    records: Vec<DeliveredEvidence>,
    max_records: usize,
    max_bytes: usize,
) -> (Vec<DeliveredEvidence>, bool) {
    let mut out = Vec::new();
    let mut used_bytes = 0usize;
    let mut truncated = false;
    for rec in records {
        let len = rec.text.len();
        if out.len() >= max_records || used_bytes + len > max_bytes {
            truncated = true;
            break;
        }
        used_bytes += len;
        out.push(rec);
    }
    (out, truncated)
}

/// Evaluate all decoupled retrieval/reader conditions on the suite under identical
/// declared context budgets.
pub fn evaluate_retrieval_reader(
    suite: &RetrievalReaderSuite,
    conditions: Vec<RetrievalReaderCondition>,
) -> Result<RetrievalReaderReport, String> {
    validate_retrieval_reader_suite(suite)?;
    if conditions.is_empty() {
        return Err("at least one condition is required".into());
    }
    let mut seen_conds = BTreeSet::new();
    for cond in &conditions {
        if !seen_conds.insert(cond.condition_id) {
            return Err(format!("duplicate condition ID: {}", cond.condition_id));
        }
        match cond.retrieval_mode {
            RetrievalMode::ActualRetrieval if cond.retriever.is_none() => {
                return Err(format!(
                    "ActualRetrieval condition {} requires a retriever",
                    cond.condition_id
                ));
            }
            RetrievalMode::OracleEvidence if cond.retriever.is_some() => {
                return Err(format!(
                    "OracleEvidence condition {} must not supply a custom retriever",
                    cond.condition_id
                ));
            }
            _ => {}
        }
    }

    let corpus_by_id: BTreeMap<&str, &EvidenceRecord> =
        suite.corpus.iter().map(|r| (r.id.as_str(), r)).collect();

    // Answer-blind candidate pool stripped of gold annotations.
    let candidate_pool: Vec<RetrieverCandidate> = suite
        .corpus
        .iter()
        .map(|r| RetrieverCandidate {
            id: r.id.clone(),
            revision: r.revision,
            scope: r.scope.clone(),
            source_id: r.source_id.clone(),
            topic_key: r.topic_key.clone(),
            text: r.text.clone(),
            status: r.status,
            exposure_count: r.exposure_count,
            cluster_id: r.cluster_id.clone(),
        })
        .collect();

    let mut condition_reports = Vec::with_capacity(conditions.len());

    for cond in conditions {
        let retriever_name = match (&cond.retrieval_mode, &cond.retriever) {
            (RetrievalMode::OracleEvidence, _) => "oracle-authorized-source-selector".to_string(),
            (RetrievalMode::ActualRetrieval, Some(r)) => r.name().to_string(),
            _ => unreachable!(),
        };
        let mut ret_metrics = RetrievalMetrics::default();
        let mut rdr_metrics = ReaderMetrics::default();
        let mut attribution = AttributionCounts::default();
        let mut execution = RrExecutionCounts::default();
        let mut observations = Vec::with_capacity(suite.queries.len());

        for q in &suite.queries {
            let gold_set: BTreeSet<&str> = q.gold_evidence_ids.iter().map(String::as_str).collect();
            let retrieval_res = match (&cond.retrieval_mode, &cond.retriever) {
                (RetrievalMode::ActualRetrieval, Some(r)) => {
                    let input = RetrieverInput {
                        query_id: q.query_id.clone(),
                        question_text: q.question_text.clone(),
                        topic_hint: q.topic_hint.clone(),
                        target_scope: q.target_scope.clone(),
                        context_budget_records: suite.context_budget_records,
                        context_budget_bytes: suite.context_budget_bytes,
                        candidates: candidate_pool.clone(),
                    };
                    r.retrieve(&input)
                }
                (RetrievalMode::OracleEvidence, _) => {
                    // Exposes ONLY authorized Active source evidence in target_scope under
                    // the exact same budget & ReaderInput contract (no gold answer fields!).
                    let authorized: Vec<DeliveredEvidence> = q
                        .gold_evidence_ids
                        .iter()
                        .filter_map(|id| corpus_by_id.get(id.as_str()))
                        .filter(|r| r.status == EvidenceStatus::Active && r.scope == q.target_scope)
                        .map(|r| DeliveredEvidence {
                            id: r.id.clone(),
                            revision: r.revision,
                            scope: r.scope.clone(),
                            source_id: r.source_id.clone(),
                            text: r.text.clone(),
                        })
                        .collect();
                    let (packed, truncated) = pack_under_budget(
                        authorized,
                        suite.context_budget_records,
                        suite.context_budget_bytes,
                    );
                    RetrievalOutcome::Delivered {
                        evidence: packed,
                        truncated,
                        candidate_raw_scores_bp: Vec::new(),
                        logical_ops: 1,
                    }
                }
                _ => unreachable!(),
            };

            let (delivered, truncated) = match retrieval_res {
                RetrievalOutcome::Delivered {
                    evidence,
                    truncated,
                    logical_ops,
                    ..
                } => {
                    execution.total_retrieval_ops += logical_ops;
                    let (packed, over_budget) = pack_under_budget(
                        evidence,
                        suite.context_budget_records,
                        suite.context_budget_bytes,
                    );
                    (packed, truncated || over_budget)
                }
                RetrievalOutcome::BudgetExhausted {
                    detail,
                    logical_ops,
                } => {
                    execution.total_retrieval_ops += logical_ops;
                    execution.failed_attempt_ops += logical_ops;
                    execution.budget_exhausted += 1;
                    attribution.execution_unavailable_or_budget_exhausted += 1;
                    rdr_metrics.answer_accuracy.total += 1;
                    rdr_metrics.grounded_accuracy.total += 1;
                    if !gold_set.is_empty() {
                        ret_metrics.recall.total += gold_set.len();
                        ret_metrics.full_coverage_rate.total += 1;
                    }
                    let reader_in = ReaderInput {
                        query_id: q.query_id.clone(),
                        question_text: q.question_text.clone(),
                        target_scope: q.target_scope.clone(),
                        condition_id: cond.condition_id.into(),
                        delivered_context: Vec::new(),
                        context_budget_bytes: suite.context_budget_bytes,
                        truncated: true,
                    };
                    observations.push(RetrievalReaderObservation {
                        query_id: q.query_id.clone(),
                        family: q.family,
                        case_kind: q.case_kind,
                        visible_input_digest_sha256: reader_in.visible_input_digest_sha256(),
                        delivered_ids: Vec::new(),
                        truncated: true,
                        retrieval_full_coverage: false,
                        expected_answer: q.expected_answer.clone(),
                        observed_outcome: ReaderOutcome::BudgetExhausted {
                            detail,
                            logical_ops: 0,
                        },
                        answer_correct: false,
                        citations_all_valid: false,
                        citation_failure_reasons: vec!["retrieval_budget_exhausted".into()],
                        grounded_correct: false,
                        attribution: FailureAttribution::ExecutionUnavailableOrBudgetExhausted,
                    });
                    continue;
                }
                RetrievalOutcome::Unavailable { detail } => {
                    execution.unavailable += 1;
                    attribution.execution_unavailable_or_budget_exhausted += 1;
                    rdr_metrics.answer_accuracy.total += 1;
                    rdr_metrics.grounded_accuracy.total += 1;
                    if !gold_set.is_empty() {
                        ret_metrics.recall.total += gold_set.len();
                        ret_metrics.full_coverage_rate.total += 1;
                    }
                    let reader_in = ReaderInput {
                        query_id: q.query_id.clone(),
                        question_text: q.question_text.clone(),
                        target_scope: q.target_scope.clone(),
                        condition_id: cond.condition_id.into(),
                        delivered_context: Vec::new(),
                        context_budget_bytes: suite.context_budget_bytes,
                        truncated: false,
                    };
                    observations.push(RetrievalReaderObservation {
                        query_id: q.query_id.clone(),
                        family: q.family,
                        case_kind: q.case_kind,
                        visible_input_digest_sha256: reader_in.visible_input_digest_sha256(),
                        delivered_ids: Vec::new(),
                        truncated: false,
                        retrieval_full_coverage: false,
                        expected_answer: q.expected_answer.clone(),
                        observed_outcome: ReaderOutcome::Unavailable { detail },
                        answer_correct: false,
                        citations_all_valid: false,
                        citation_failure_reasons: vec!["retriever_unavailable".into()],
                        grounded_correct: false,
                        attribution: FailureAttribution::ExecutionUnavailableOrBudgetExhausted,
                    });
                    continue;
                }
            };

            let delivered_ids: Vec<String> = delivered.iter().map(|d| d.id.clone()).collect();
            let delivered_id_set: BTreeSet<&str> =
                delivered_ids.iter().map(String::as_str).collect();

            // Compute retrieval metrics strictly independently of reader output.
            let gold_hits = gold_set
                .iter()
                .filter(|gid| delivered_id_set.contains(**gid))
                .count();
            if !gold_set.is_empty() {
                ret_metrics.recall.total += gold_set.len();
                ret_metrics.recall.hits += gold_hits;
                ret_metrics.full_coverage_rate.total += 1;
            }
            let full_coverage = if gold_set.is_empty() {
                true
            } else {
                let cov = gold_hits == gold_set.len();
                ret_metrics.full_coverage_rate.hits += usize::from(cov);
                cov
            };
            let delivered_has_ineligible = delivered.iter().any(|d| {
                corpus_by_id
                    .get(d.id.as_str())
                    .is_none_or(|r| r.status != EvidenceStatus::Active || r.scope != q.target_scope)
            });
            let clean_full_retrieval = full_coverage && !delivered_has_ineligible;

            for d in &delivered {
                ret_metrics.precision.total += 1;
                if gold_set.contains(d.id.as_str()) {
                    ret_metrics.precision.hits += 1;
                }
                ret_metrics.stale_evidence_rate.total += 1;
                ret_metrics.wrong_scope_rate.total += 1;
                if let Some(rec) = corpus_by_id.get(d.id.as_str()) {
                    if matches!(
                        rec.status,
                        EvidenceStatus::Retracted | EvidenceStatus::Superseded
                    ) {
                        ret_metrics.stale_evidence_rate.hits += 1;
                    }
                    if rec.scope != q.target_scope || rec.status == EvidenceStatus::WrongScope {
                        ret_metrics.wrong_scope_rate.hits += 1;
                    }
                }
            }

            let reader_input = ReaderInput {
                query_id: q.query_id.clone(),
                question_text: q.question_text.clone(),
                target_scope: q.target_scope.clone(),
                condition_id: cond.condition_id.into(),
                delivered_context: delivered,
                context_budget_bytes: suite.context_budget_bytes,
                truncated,
            };
            let visible_digest = reader_input.visible_input_digest_sha256();
            let reader_outcome = cond.reader.read(&reader_input);

            rdr_metrics.answer_accuracy.total += 1;
            rdr_metrics.grounded_accuracy.total += 1;

            match &reader_outcome {
                ReaderOutcome::Answered {
                    answer,
                    citations,
                    logical_ops,
                    ..
                } => {
                    execution.answered += 1;
                    execution.total_reader_ops += *logical_ops;

                    let answer_correct = answer == &q.expected_answer;
                    let (valid_cites, total_cites, cite_reasons) = verify_citations(
                        citations,
                        &corpus_by_id,
                        &delivered_id_set,
                        &q.target_scope,
                        answer,
                    );
                    rdr_metrics.citation_validity.total += total_cites;
                    rdr_metrics.citation_validity.hits += valid_cites;
                    let citations_all_valid = cite_reasons.is_empty();
                    let grounded_correct = answer_correct && citations_all_valid;

                    rdr_metrics.answer_accuracy.hits += usize::from(answer_correct);
                    rdr_metrics.grounded_accuracy.hits += usize::from(grounded_correct);

                    if clean_full_retrieval {
                        rdr_metrics.reader_accuracy_given_full_retrieval.total += 1;
                        rdr_metrics.reader_accuracy_given_full_retrieval.hits +=
                            usize::from(grounded_correct);
                    }

                    let reader_invented_bad_citation = cite_reasons.iter().any(|r| {
                        r.starts_with("fabricated_citation:")
                            || r.starts_with("undelivered_citation:")
                            || r.starts_with("stale_revision_citation:")
                            || r.starts_with("mismatched_source_citation:")
                            || r.starts_with("missing_citation_for_value_answer")
                            || r.starts_with("reader_mutated_scope_citation:")
                    });
                    let hallucinated = (delivered_ids.is_empty()
                        && matches!(answer, ReaderAnswer::Value(_)))
                        || cite_reasons.iter().any(|r| {
                            r.starts_with("fabricated_citation:")
                                || r.starts_with("undelivered_citation:")
                        });
                    rdr_metrics.reader_hallucination_rate.total += 1;
                    rdr_metrics.reader_hallucination_rate.hits += usize::from(hallucinated);

                    let attr = if grounded_correct {
                        if gold_set.is_empty() {
                            attribution.evidence_absent_correct_abstain += 1;
                            FailureAttribution::EvidenceAbsentCorrectAbstain
                        } else {
                            attribution.correct_grounded += 1;
                            FailureAttribution::CorrectGrounded
                        }
                    } else if clean_full_retrieval {
                        if gold_set.is_empty() {
                            attribution.reader_hallucinated_without_evidence += 1;
                            FailureAttribution::ReaderHallucinatedWithoutEvidence
                        } else {
                            attribution.reader_failure_with_sufficient_evidence += 1;
                            FailureAttribution::ReaderFailureWithSufficientEvidence
                        }
                    } else if reader_invented_bad_citation || hallucinated {
                        attribution.both_retrieval_and_reader_failed += 1;
                        FailureAttribution::BothRetrievalAndReaderFailed
                    } else {
                        attribution.retrieval_miss += 1;
                        FailureAttribution::RetrievalMiss
                    };

                    observations.push(RetrievalReaderObservation {
                        query_id: q.query_id.clone(),
                        family: q.family,
                        case_kind: q.case_kind,
                        visible_input_digest_sha256: visible_digest,
                        delivered_ids,
                        truncated,
                        retrieval_full_coverage: clean_full_retrieval,
                        expected_answer: q.expected_answer.clone(),
                        observed_outcome: reader_outcome,
                        answer_correct,
                        citations_all_valid,
                        citation_failure_reasons: cite_reasons,
                        grounded_correct,
                        attribution: attr,
                    });
                }
                ReaderOutcome::Unavailable { .. } => {
                    execution.unavailable += 1;
                    attribution.execution_unavailable_or_budget_exhausted += 1;
                    observations.push(RetrievalReaderObservation {
                        query_id: q.query_id.clone(),
                        family: q.family,
                        case_kind: q.case_kind,
                        visible_input_digest_sha256: visible_digest,
                        delivered_ids,
                        truncated,
                        retrieval_full_coverage: full_coverage,
                        expected_answer: q.expected_answer.clone(),
                        observed_outcome: reader_outcome,
                        answer_correct: false,
                        citations_all_valid: false,
                        citation_failure_reasons: vec!["reader_unavailable".into()],
                        grounded_correct: false,
                        attribution: FailureAttribution::ExecutionUnavailableOrBudgetExhausted,
                    });
                }
                ReaderOutcome::BudgetExhausted { logical_ops, .. } => {
                    execution.budget_exhausted += 1;
                    execution.total_reader_ops += *logical_ops;
                    execution.failed_attempt_ops += *logical_ops;
                    attribution.execution_unavailable_or_budget_exhausted += 1;
                    observations.push(RetrievalReaderObservation {
                        query_id: q.query_id.clone(),
                        family: q.family,
                        case_kind: q.case_kind,
                        visible_input_digest_sha256: visible_digest,
                        delivered_ids,
                        truncated,
                        retrieval_full_coverage: full_coverage,
                        expected_answer: q.expected_answer.clone(),
                        observed_outcome: reader_outcome,
                        answer_correct: false,
                        citations_all_valid: false,
                        citation_failure_reasons: vec!["reader_budget_exhausted".into()],
                        grounded_correct: false,
                        attribution: FailureAttribution::ExecutionUnavailableOrBudgetExhausted,
                    });
                }
                ReaderOutcome::Error { logical_ops, .. } => {
                    execution.error += 1;
                    execution.total_reader_ops += *logical_ops;
                    execution.failed_attempt_ops += *logical_ops;
                    attribution.execution_unavailable_or_budget_exhausted += 1;
                    observations.push(RetrievalReaderObservation {
                        query_id: q.query_id.clone(),
                        family: q.family,
                        case_kind: q.case_kind,
                        visible_input_digest_sha256: visible_digest,
                        delivered_ids,
                        truncated,
                        retrieval_full_coverage: full_coverage,
                        expected_answer: q.expected_answer.clone(),
                        observed_outcome: reader_outcome,
                        answer_correct: false,
                        citations_all_valid: false,
                        citation_failure_reasons: vec!["reader_error".into()],
                        grounded_correct: false,
                        attribution: FailureAttribution::ExecutionUnavailableOrBudgetExhausted,
                    });
                }
            }
        }

        condition_reports.push(ConditionReport {
            condition_id: cond.condition_id.into(),
            retrieval_mode: cond.retrieval_mode,
            retriever_name,
            reader_name: cond.reader.name().into(),
            reader_kind: cond.reader.reader_kind().into(),
            retrieval_metrics: ret_metrics,
            reader_metrics: rdr_metrics,
            attribution,
            execution,
            observations,
        });
    }

    Ok(RetrievalReaderReport {
        suite_id: suite.id.clone(),
        context_budget_records: suite.context_budget_records,
        context_budget_bytes: suite.context_budget_bytes,
        corpus_size: suite.corpus.len(),
        query_count: suite.queries.len(),
        conditions: condition_reports,
    })
}
