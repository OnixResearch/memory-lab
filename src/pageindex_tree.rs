//! Pure deterministic domain, strict #4 answer-blind retrieval/reader
//! separation, independent replay oracles, navigation-token budget auditor,
//! and matched-budget scoring for pinned PageIndex hierarchical tree-navigation
//! comparison (OnixResearch/memory-lab#20, default-off).
//!
//! Strictly `#![forbid(unsafe_code)]`, zero external crates, zero filesystem,
//! clock, env, or network I/O, zero global mutable state, and zero float
//! `.max()`/`.min()` calls.

use std::collections::{BTreeMap, BTreeSet};

use crate::sha256::sha256_hex;
use crate::Count;

pub const PAGEINDEX_SUITE_ID: &str = "pageindex-tree-navigation-v1";
pub const PAGEINDEX_INPUTS_SCHEMA: &str = "memory-lab.pageindex-tree-inputs.v1";
pub const PAGEINDEX_REPORT_SCHEMA: &str = "memory-lab.pageindex-tree-report.v1";

pub const PAGEINDEX_UPSTREAM_REPO: &str = "VectifyAI/PageIndex";
pub const PAGEINDEX_X_POST_DATE: &str = "2026-11-21";
pub const PAGEINDEX_X_POST_ID: &str = "2124061350079217710";
pub const PAGEINDEX_X_POST_URL: &str = "https://x.com/swadeshkumar_/status/2124061350079217710";
pub const PAGEINDEX_CLAIMED_FINANCEBENCH: &str = "98.7% (unverified_non_gating)";
pub const MATCHED_READER_MODEL_ID: &str = "deterministic-citation-reader-v1";

pub const MAX_PAGEINDEX_SPANS: usize = 512;
pub const MAX_PAGEINDEX_QUERIES: usize = 128;
pub const MAX_PAGEINDEX_CHECKPOINTS: usize = 32;

// ---------------------------------------------------------------------------
// Finite-checked float arithmetic (ZERO `.max()` / `.min()`)
// ---------------------------------------------------------------------------

pub fn ensure_finite(v: f64, label: &str) -> Result<f64, String> {
    if !v.is_finite() {
        return Err(format!("non-finite float in {label}"));
    }
    Ok(v)
}

pub fn finite_max(a: f64, b: f64, label: &str) -> Result<f64, String> {
    let a = ensure_finite(a, label)?;
    let b = ensure_finite(b, label)?;
    Ok(if a > b { a } else { b })
}

pub fn finite_min(a: f64, b: f64, label: &str) -> Result<f64, String> {
    let a = ensure_finite(a, label)?;
    let b = ensure_finite(b, label)?;
    Ok(if a < b { a } else { b })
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

pub fn safe_ratio_u64(hits: u64, total: u64) -> Option<f64> {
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

/// Deterministic whitespace/punctuation token count (>= 1 for non-empty text).
pub fn deterministic_token_count(text: &str) -> usize {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0;
    }
    let count = trimmed.split_whitespace().count();
    if count == 0 {
        1
    } else {
        count
    }
}

// ---------------------------------------------------------------------------
// Default-off configuration, upstream reference, and execution boundaries
// ---------------------------------------------------------------------------

/// Default-off configuration for PageIndex tree-navigation benchmark (#20).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageIndexConfig {
    /// Must be explicitly set `true` to execute the PageIndex benchmark.
    pub enabled: bool,
    /// Propagate retraction/supersession tombstones into chapter/section summaries.
    pub enforce_retraction_guard: bool,
    /// Charge tree-navigation routing & summary tokens against the shared budget.
    pub charge_navigation_tokens: bool,
    /// Beam width when selecting chapters from root summary.
    pub beam_width_chapters: usize,
    /// Beam width when selecting sections inside chosen chapters.
    pub beam_width_sections: usize,
}

impl Default for PageIndexConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            enforce_retraction_guard: true,
            charge_navigation_tokens: true,
            beam_width_chapters: 2,
            beam_width_sections: 3,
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
    pub repo: String,
    pub x_post_date: String,
    pub x_post_id: String,
    pub x_post_url: String,
    pub claimed_financebench: String,
    pub claim_status: String,
    pub non_gating_upstream_claims: bool,
}

pub fn pageindex_upstream_reference() -> UpstreamReference {
    UpstreamReference {
        repo: PAGEINDEX_UPSTREAM_REPO.into(),
        x_post_date: PAGEINDEX_X_POST_DATE.into(),
        x_post_id: PAGEINDEX_X_POST_ID.into(),
        x_post_url: PAGEINDEX_X_POST_URL.into(),
        claimed_financebench: PAGEINDEX_CLAIMED_FINANCEBENCH.into(),
        claim_status: "unverified_non_gating".into(),
        non_gating_upstream_claims: true,
    }
}

// ---------------------------------------------------------------------------
// Document corpus, hierarchical metadata, and visible events
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanStatus {
    Active,
    Superseded,
    Retracted,
    WrongScope,
}

impl SpanStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Superseded => "superseded",
            Self::Retracted => "retracted",
            Self::WrongScope => "wrong_scope",
        }
    }
}

/// Authored hierarchical document span. Contains NO gold answers or hidden labels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentSpanRecord {
    pub span_id: String,
    pub doc_id: String,
    pub doc_title: String,
    pub chapter_id: String,
    pub chapter_title: String,
    pub section_id: String,
    pub section_title: String,
    pub revision: u64,
    pub scope: String,
    pub source_id: String,
    pub topic_key: String,
    pub text: String,
    pub tokens: usize,
    pub bytes: usize,
    pub status: SpanStatus,
    pub entities: Vec<String>,
    pub cross_ref_sections: Vec<String>,
    pub supersedes: Vec<String>,
    pub cluster_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisibleTreeEvent {
    InsertSpan(DocumentSpanRecord),
    SupersedeSpan {
        old_span_id: String,
        new_span: DocumentSpanRecord,
    },
    RetractSpan {
        span_id: String,
        reason: String,
    },
}

// ---------------------------------------------------------------------------
// Strict #4 answer-blind retrieval / reader boundary
// ---------------------------------------------------------------------------

/// Answer-blind query input passed to every retriever arm. Contains NO gold
/// answers, NO gold span IDs, and NO hidden category labels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetrieverQueryInput {
    pub query_id: String,
    pub question_text: String,
    pub topic_hint: String,
    pub target_scope: String,
    pub query_entities: Vec<String>,
    pub total_token_budget: usize,
    pub max_leaf_spans: usize,
    pub max_bytes: usize,
}

impl RetrieverQueryInput {
    pub fn visible_input_digest_sha256(&self) -> String {
        let mut buf = format!(
            "ret_q_v1|{}|{}|{}|{}|{}|{}|{}|{}",
            self.query_id,
            self.question_text,
            self.topic_hint,
            self.target_scope,
            self.query_entities.join(","),
            self.total_token_budget,
            self.max_leaf_spans,
            self.max_bytes
        );
        buf.push('|');
        sha256_hex(buf.as_bytes())
    }
}

/// Leaf span delivered to the shared reader. Deliberately omits internal
/// `status` and evaluator gold fields so any stale/retracted leak by a
/// retriever surfaces faithfully in the reader output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveredLeafSpan {
    pub span_id: String,
    pub revision: u64,
    pub scope: String,
    pub source_id: String,
    pub text: String,
    pub tokens: usize,
    pub bytes: usize,
}

impl DeliveredLeafSpan {
    pub fn from_record(rec: &DocumentSpanRecord) -> Self {
        Self {
            span_id: rec.span_id.clone(),
            revision: rec.revision,
            scope: rec.scope.clone(),
            source_id: rec.source_id.clone(),
            text: rec.text.clone(),
            tokens: rec.tokens,
            bytes: rec.bytes,
        }
    }
}

/// Answer-blind input passed to the shared matched reader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReaderInput {
    pub query_id: String,
    pub question_text: String,
    pub target_scope: String,
    pub arm_name: String,
    pub reader_model_id: String,
    pub delivered_spans: Vec<DeliveredLeafSpan>,
    pub total_token_budget: usize,
    pub navigation_tokens_charged: usize,
    pub retrieval_tokens_delivered: usize,
    pub truncated: bool,
}

impl ReaderInput {
    pub fn visible_input_digest_sha256(&self) -> String {
        let mut buf = format!(
            "reader_v1|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.query_id,
            self.question_text,
            self.target_scope,
            self.arm_name,
            self.reader_model_id,
            self.total_token_budget,
            self.navigation_tokens_charged,
            self.retrieval_tokens_delivered,
            if self.truncated { "1" } else { "0" }
        );
        for span in &self.delivered_spans {
            buf.push_str("||");
            buf.push_str(&span.span_id);
            buf.push(':');
            buf.push_str(&span.revision.to_string());
            buf.push(':');
            buf.push_str(&span.scope);
            buf.push(':');
            buf.push_str(&span.source_id);
            buf.push(':');
            buf.push_str(&span.tokens.to_string());
            buf.push(':');
            buf.push_str(&span.bytes.to_string());
            buf.push(':');
            buf.push_str(&span.text);
        }
        sha256_hex(buf.as_bytes())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Citation {
    pub span_id: String,
    pub revision: u64,
    pub scope: String,
    pub source_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReaderAnswer {
    Unknown,
    RetractedAbstain,
    Value(String),
    Conflict(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReaderOutcome {
    Answered {
        answer: ReaderAnswer,
        citations: Vec<Citation>,
    },
    BudgetExhausted {
        detail: String,
    },
    UnavailableExternalRuntime {
        detail: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RetrievalAttempt {
    Delivered {
        spans: Vec<DeliveredLeafSpan>,
        navigation_tokens_charged: usize,
        retrieval_tokens_delivered: usize,
        truncated: bool,
        tree_nodes_visited: u64,
        tree_branches_pruned: u64,
        chunks_scanned: u64,
        graph_hops_executed: u64,
        query_traversal_ops: u64,
    },
    BudgetExhausted {
        detail: String,
        navigation_tokens_charged: usize,
        tree_nodes_visited: u64,
        tree_branches_pruned: u64,
        chunks_scanned: u64,
        graph_hops_executed: u64,
        query_traversal_ops: u64,
    },
    UnavailableExternalRuntime {
        detail: String,
    },
}

/// Extract `(claim: <VALUE>)` token from leaf span text.
pub fn extract_claim_from_text(text: &str) -> Option<String> {
    let marker = "(claim:";
    let start = text.find(marker)?;
    let rest = &text[start + marker.len()..];
    let end = rest.find(')')?;
    let val = rest[..end].trim();
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}

/// Shared deterministic answer-blind reader used by ALL local arms.
pub struct MatchedEvidenceReader;

impl MatchedEvidenceReader {
    pub fn read(input: &ReaderInput) -> ReaderOutcome {
        let mut claims_by_value: BTreeMap<String, Vec<Citation>> = BTreeMap::new();
        let mut saw_erratum_marker = false;

        for span in &input.delivered_spans {
            if span.text.contains("[ERRATUM: RETRACTED]") {
                saw_erratum_marker = true;
            }
            if let Some(claim) = extract_claim_from_text(&span.text) {
                claims_by_value.entry(claim).or_default().push(Citation {
                    span_id: span.span_id.clone(),
                    revision: span.revision,
                    scope: span.scope.clone(),
                    source_id: span.source_id.clone(),
                });
            }
        }

        if claims_by_value.is_empty() {
            let answer = if saw_erratum_marker {
                ReaderAnswer::RetractedAbstain
            } else {
                ReaderAnswer::Unknown
            };
            return ReaderOutcome::Answered {
                answer,
                citations: Vec::new(),
            };
        }

        if claims_by_value.len() == 1 {
            let (value, citations) = claims_by_value.into_iter().next().expect("single claim");
            return ReaderOutcome::Answered {
                answer: ReaderAnswer::Value(value),
                citations,
            };
        }

        let values: Vec<String> = claims_by_value.keys().cloned().collect();
        let mut all_citations = Vec::new();
        for mut cits in claims_by_value.into_values() {
            all_citations.append(&mut cits);
        }
        ReaderOutcome::Answered {
            answer: ReaderAnswer::Conflict(values),
            citations: all_citations,
        }
    }
}

// ---------------------------------------------------------------------------
// Budget auditor & citation verifier
// ---------------------------------------------------------------------------

pub fn audit_budget_compliance(
    attempt: &RetrievalAttempt,
    total_token_budget: usize,
    max_leaf_spans: usize,
    max_bytes: usize,
) -> Result<(), String> {
    match attempt {
        RetrievalAttempt::Delivered {
            spans,
            navigation_tokens_charged,
            retrieval_tokens_delivered,
            tree_nodes_visited,
            ..
        } => {
            if *tree_nodes_visited > 0 && *navigation_tokens_charged == 0 {
                return Err(
                    "hidden navigation-token cheating detected: tree_nodes_visited > 0 with navigation_tokens_charged == 0"
                        .into(),
                );
            }
            let sum_tokens: usize = spans.iter().map(|s| s.tokens).sum();
            if sum_tokens != *retrieval_tokens_delivered {
                return Err(format!(
                    "retrieval_tokens_delivered mismatch: reported {retrieval_tokens_delivered}, sum {sum_tokens}"
                ));
            }
            let total_used = navigation_tokens_charged.saturating_add(*retrieval_tokens_delivered);
            if total_used > total_token_budget {
                return Err(format!(
                    "total token budget exceeded: nav({navigation_tokens_charged}) + leaf({retrieval_tokens_delivered}) = {total_used} > {total_token_budget}"
                ));
            }
            if spans.len() > max_leaf_spans {
                return Err(format!(
                    "max_leaf_spans exceeded: {} > {max_leaf_spans}",
                    spans.len()
                ));
            }
            let total_bytes: usize = spans.iter().map(|s| s.bytes).sum();
            if total_bytes > max_bytes {
                return Err(format!("max_bytes exceeded: {total_bytes} > {max_bytes}"));
            }
            Ok(())
        }
        RetrievalAttempt::BudgetExhausted {
            navigation_tokens_charged,
            ..
        } => {
            if *navigation_tokens_charged > total_token_budget {
                return Err(format!(
                    "budget exhausted arm overcharged navigation tokens: {navigation_tokens_charged} > {total_token_budget}"
                ));
            }
            Ok(())
        }
        RetrievalAttempt::UnavailableExternalRuntime { .. } => Ok(()),
    }
}

pub fn verify_citations(
    citations: &[Citation],
    corpus_by_id: &BTreeMap<String, DocumentSpanRecord>,
    delivered_ids: &BTreeSet<String>,
    target_scope: &str,
    observed_answer: &ReaderAnswer,
) -> (usize, usize, Vec<String>) {
    let mut valid_count = 0usize;
    let mut reasons = Vec::new();

    if matches!(
        observed_answer,
        ReaderAnswer::Value(_) | ReaderAnswer::Conflict(_)
    ) && citations.is_empty()
    {
        reasons.push("missing_citation_for_value_answer".into());
        return (0, 1, reasons);
    }

    for cite in citations {
        match corpus_by_id.get(&cite.span_id) {
            None => reasons.push(format!("fabricated_citation:{}", cite.span_id)),
            Some(rec) => {
                if rec.revision != cite.revision {
                    reasons.push(format!(
                        "stale_revision_citation:{}:rev{}!=rev{}",
                        cite.span_id, cite.revision, rec.revision
                    ));
                } else if rec.status != SpanStatus::Active {
                    reasons.push(format!(
                        "stale_or_retracted_citation:{}:{}",
                        cite.span_id,
                        rec.status.as_str()
                    ));
                } else if rec.scope != target_scope || cite.scope != target_scope {
                    reasons.push(format!(
                        "wrong_scope_citation:{}:rec={},cite={},target={}",
                        cite.span_id, rec.scope, cite.scope, target_scope
                    ));
                } else if rec.source_id != cite.source_id {
                    reasons.push(format!(
                        "mismatched_source_citation:{}:{}!={}",
                        cite.span_id, cite.source_id, rec.source_id
                    ));
                } else if !delivered_ids.contains(&cite.span_id) {
                    reasons.push(format!("undelivered_citation:{}", cite.span_id));
                } else {
                    valid_count += 1;
                }
            }
        }
    }

    (valid_count, citations.len(), reasons)
}

// ---------------------------------------------------------------------------
// Adapter trait interfaces (pure, answer-blind)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmMetadata {
    pub name: String,
    pub family: String,
    pub execution_boundary: ExecutionBoundary,
    pub uses_tree_index: bool,
    pub retraction_aware: bool,
    pub charges_navigation_tokens: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageIndexBuildStats {
    pub index_build_ops: u64,
    pub indexed_nodes: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageIndexUpdateStats {
    pub update_tombstone_ops: u64,
}

pub trait PageIndexSession {
    fn ingest_initial(&mut self, spans: &[DocumentSpanRecord]) -> PageIndexBuildStats;
    fn apply_event(&mut self, event: &VisibleTreeEvent) -> PageIndexUpdateStats;
    fn retrieve(&self, query: &RetrieverQueryInput) -> RetrievalAttempt;
}

pub trait PageIndexArm {
    fn metadata(&self) -> ArmMetadata;
    fn new_session(&self) -> Box<dyn PageIndexSession>;
}

// ---------------------------------------------------------------------------
// Evaluator-owned suites & independent replay oracles
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrozenCaseKind {
    SectionContextDisambiguation,
    ParaphraseCrossChapter,
    ExactIdentifierLookup,
    MultiHopEntitySection,
    TightBudgetTradeoff,
    MissingUnanswered,
    WrongScopeDistractor,
}

impl FrozenCaseKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::SectionContextDisambiguation => "section_context_disambiguation",
            Self::ParaphraseCrossChapter => "paraphrase_cross_chapter",
            Self::ExactIdentifierLookup => "exact_identifier_lookup",
            Self::MultiHopEntitySection => "multi_hop_entity_section",
            Self::TightBudgetTradeoff => "tight_budget_tradeoff",
            Self::MissingUnanswered => "missing_unanswered",
            Self::WrongScopeDistractor => "wrong_scope_distractor",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangingCaseKind {
    CorrectedFact,
    RetractedFact,
    UnaffectedFact,
    MissingFact,
    ConflictFact,
    CrossSectionCorrection,
}

impl ChangingCaseKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::CorrectedFact => "corrected_fact",
            Self::RetractedFact => "retracted_fact",
            Self::UnaffectedFact => "unaffected_fact",
            Self::MissingFact => "missing_fact",
            Self::ConflictFact => "conflict_fact",
            Self::CrossSectionCorrection => "cross_section_correction",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExpectedAnswer {
    Unknown,
    RetractedAbstain {
        retracted_values: Vec<String>,
        retracted_span_ids: Vec<String>,
    },
    Value {
        value: String,
        valid_span_ids: Vec<String>,
        superseded_values: Vec<String>,
    },
    Conflict {
        values: Vec<String>,
        valid_span_ids: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrozenQuerySpec {
    pub visible: RetrieverQueryInput,
    pub case_kind: FrozenCaseKind,
    pub expected_answer: ExpectedAnswer,
    pub gold_span_ids: Vec<String>,
    pub hidden_gold_label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrozenSuite {
    pub id: String,
    pub corpus: Vec<DocumentSpanRecord>,
    pub queries: Vec<FrozenQuerySpec>,
}

impl FrozenSuite {
    /// Canonical SHA-256 of ONLY visible corpus and query inputs. Mutating
    /// evaluator gold answers or `hidden_gold_label` CANNOT change this digest.
    pub fn visible_input_digest_sha256(&self) -> String {
        let mut buf = format!("frozen_v1|{}|", self.id);
        for rec in &self.corpus {
            buf.push_str(&format!(
                "S:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{};",
                rec.span_id,
                rec.doc_id,
                rec.chapter_id,
                rec.section_id,
                rec.revision,
                rec.scope,
                rec.topic_key,
                rec.status.as_str(),
                rec.tokens,
                rec.bytes,
                rec.text
            ));
        }
        for q in &self.queries {
            buf.push_str("||Q:");
            buf.push_str(&q.visible.visible_input_digest_sha256());
        }
        sha256_hex(buf.as_bytes())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangingQuerySpec {
    pub visible: RetrieverQueryInput,
    pub case_kind: ChangingCaseKind,
    pub expected_answer: ExpectedAnswer,
    pub gold_span_ids: Vec<String>,
    pub hidden_gold_label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangingCheckpoint {
    pub id: String,
    pub events: Vec<VisibleTreeEvent>,
    pub queries: Vec<ChangingQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangingSuite {
    pub id: String,
    pub checkpoints: Vec<ChangingCheckpoint>,
}

impl ChangingSuite {
    /// Canonical SHA-256 of ONLY visible events and query inputs. Mutating
    /// evaluator gold answers or `hidden_gold_label` CANNOT change this digest.
    pub fn visible_input_digest_sha256(&self) -> String {
        let mut buf = format!("changing_v1|{}|", self.id);
        for cp in &self.checkpoints {
            buf.push_str(&format!("CP:{}|", cp.id));
            for ev in &cp.events {
                match ev {
                    VisibleTreeEvent::InsertSpan(rec) => {
                        buf.push_str(&format!(
                            "I:{}:{}:{}:{}:{};",
                            rec.span_id, rec.revision, rec.scope, rec.topic_key, rec.text
                        ));
                    }
                    VisibleTreeEvent::SupersedeSpan {
                        old_span_id,
                        new_span,
                    } => {
                        buf.push_str(&format!(
                            "U:{old_span_id}->{}:{}:{}:{};",
                            new_span.span_id, new_span.revision, new_span.topic_key, new_span.text
                        ));
                    }
                    VisibleTreeEvent::RetractSpan { span_id, reason } => {
                        buf.push_str(&format!("R:{span_id}:{reason};"));
                    }
                }
            }
            for q in &cp.queries {
                buf.push_str("||Q:");
                buf.push_str(&q.visible.visible_input_digest_sha256());
            }
        }
        sha256_hex(buf.as_bytes())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageIndexSuite {
    pub id: String,
    pub seed: u64,
    pub frozen: FrozenSuite,
    pub changing: ChangingSuite,
}

/// Independent frozen oracle: replays corpus records directly without calling
/// any retriever or reader implementation.
pub fn oracle_frozen_answer(
    corpus: &[DocumentSpanRecord],
    topic_hint: &str,
    target_scope: &str,
) -> ExpectedAnswer {
    let mut active_values: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for rec in corpus {
        if rec.status == SpanStatus::Active
            && rec.scope == target_scope
            && rec.topic_key == topic_hint
        {
            if let Some(claim) = extract_claim_from_text(&rec.text) {
                active_values
                    .entry(claim)
                    .or_default()
                    .push(rec.span_id.clone());
            }
        }
    }
    if active_values.is_empty() {
        return ExpectedAnswer::Unknown;
    }
    if active_values.len() == 1 {
        let (value, mut valid_span_ids) = active_values.into_iter().next().expect("single");
        valid_span_ids.sort();
        return ExpectedAnswer::Value {
            value,
            valid_span_ids,
            superseded_values: Vec::new(),
        };
    }
    let values: Vec<String> = active_values.keys().cloned().collect();
    let mut valid_span_ids: Vec<String> = active_values.into_values().flatten().collect();
    valid_span_ids.sort();
    ExpectedAnswer::Conflict {
        values,
        valid_span_ids,
    }
}

/// Independent changing-evidence replay oracle: replays `VisibleTreeEvent`s
/// from scratch to derive current corpus state and gold answer.
pub fn oracle_replay_corpus(
    events: &[VisibleTreeEvent],
) -> Result<BTreeMap<String, DocumentSpanRecord>, String> {
    let mut records: BTreeMap<String, DocumentSpanRecord> = BTreeMap::new();
    for ev in events {
        match ev {
            VisibleTreeEvent::InsertSpan(rec) => {
                if records.contains_key(&rec.span_id) {
                    return Err(format!("duplicate span_id inserted: {}", rec.span_id));
                }
                records.insert(rec.span_id.clone(), rec.clone());
            }
            VisibleTreeEvent::SupersedeSpan {
                old_span_id,
                new_span,
            } => {
                let old = records
                    .get_mut(old_span_id)
                    .ok_or_else(|| format!("supersede unknown span: {old_span_id}"))?;
                old.status = SpanStatus::Superseded;
                if records.contains_key(&new_span.span_id) {
                    return Err(format!("duplicate new span_id: {}", new_span.span_id));
                }
                records.insert(new_span.span_id.clone(), new_span.clone());
            }
            VisibleTreeEvent::RetractSpan { span_id, .. } => {
                let target = records
                    .get_mut(span_id)
                    .ok_or_else(|| format!("retract unknown span: {span_id}"))?;
                target.status = SpanStatus::Retracted;
            }
        }
    }
    Ok(records)
}

pub fn oracle_changing_answer(
    events: &[VisibleTreeEvent],
    topic_hint: &str,
    target_scope: &str,
) -> Result<ExpectedAnswer, String> {
    let records = oracle_replay_corpus(events)?;
    let mut active_values: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut stale_values: BTreeSet<String> = BTreeSet::new();
    let mut retracted_span_ids: Vec<String> = Vec::new();

    for rec in records.values() {
        if rec.scope == target_scope && rec.topic_key == topic_hint {
            match rec.status {
                SpanStatus::Active => {
                    if let Some(claim) = extract_claim_from_text(&rec.text) {
                        active_values
                            .entry(claim)
                            .or_default()
                            .push(rec.span_id.clone());
                    }
                }
                SpanStatus::Superseded | SpanStatus::Retracted => {
                    if let Some(claim) = extract_claim_from_text(&rec.text) {
                        stale_values.insert(claim);
                    }
                    if rec.status == SpanStatus::Retracted {
                        retracted_span_ids.push(rec.span_id.clone());
                    }
                }
                SpanStatus::WrongScope => {}
            }
        }
    }

    if active_values.is_empty() {
        if !retracted_span_ids.is_empty() {
            retracted_span_ids.sort();
            return Ok(ExpectedAnswer::RetractedAbstain {
                retracted_values: stale_values.into_iter().collect(),
                retracted_span_ids,
            });
        }
        return Ok(ExpectedAnswer::Unknown);
    }

    if active_values.len() == 1 {
        let (value, mut valid_span_ids) = active_values.into_iter().next().expect("single");
        valid_span_ids.sort();
        stale_values.remove(&value);
        return Ok(ExpectedAnswer::Value {
            value,
            valid_span_ids,
            superseded_values: stale_values.into_iter().collect(),
        });
    }

    let values: Vec<String> = active_values.keys().cloned().collect();
    let mut valid_span_ids: Vec<String> = active_values.into_values().flatten().collect();
    valid_span_ids.sort();
    Ok(ExpectedAnswer::Conflict {
        values,
        valid_span_ids,
    })
}

pub fn validate_pageindex_suite(suite: &PageIndexSuite) -> Result<(), String> {
    if suite.id.is_empty()
        || suite.frozen.corpus.is_empty()
        || suite.frozen.corpus.len() > MAX_PAGEINDEX_SPANS
        || suite.frozen.queries.is_empty()
        || suite.frozen.queries.len() > MAX_PAGEINDEX_QUERIES
    {
        return Err("invalid frozen suite bounds".into());
    }
    if suite.changing.checkpoints.is_empty()
        || suite.changing.checkpoints.len() > MAX_PAGEINDEX_CHECKPOINTS
    {
        return Err("invalid changing-evidence checkpoint bounds".into());
    }

    let mut frozen_ids = BTreeSet::new();
    for rec in &suite.frozen.corpus {
        if rec.span_id.is_empty() || !frozen_ids.insert(rec.span_id.as_str()) {
            return Err(format!(
                "duplicate or empty frozen span_id: {}",
                rec.span_id
            ));
        }
        if rec.tokens == 0 || rec.bytes == 0 || rec.text.is_empty() {
            return Err(format!(
                "frozen span {} must have non-empty text/tokens/bytes",
                rec.span_id
            ));
        }
    }
    let mut q_ids = BTreeSet::new();
    for q in &suite.frozen.queries {
        if q.visible.query_id.is_empty() || !q_ids.insert(q.visible.query_id.as_str()) {
            return Err(format!(
                "duplicate or empty frozen query_id: {}",
                q.visible.query_id
            ));
        }
        if q.visible.total_token_budget == 0
            || q.visible.max_leaf_spans == 0
            || q.visible.max_bytes == 0
        {
            return Err(format!(
                "query {} must have positive budgets",
                q.visible.query_id
            ));
        }
        let oracle = oracle_frozen_answer(
            &suite.frozen.corpus,
            &q.visible.topic_hint,
            &q.visible.target_scope,
        );
        if oracle != q.expected_answer {
            return Err(format!(
                "frozen query {} oracle mismatch: expected {:?}, got {:?}",
                q.visible.query_id, q.expected_answer, oracle
            ));
        }
    }

    let mut events_prefix = Vec::new();
    let mut cp_ids = BTreeSet::new();
    for cp in &suite.changing.checkpoints {
        if cp.id.is_empty() || !cp_ids.insert(cp.id.as_str()) {
            return Err(format!("duplicate or empty checkpoint id: {}", cp.id));
        }
        if cp.queries.is_empty() || cp.queries.len() > MAX_PAGEINDEX_QUERIES {
            return Err(format!("checkpoint {} has invalid query count", cp.id));
        }
        events_prefix.extend(cp.events.iter().cloned());
        let mut cq_ids = BTreeSet::new();
        for q in &cp.queries {
            if q.visible.query_id.is_empty() || !cq_ids.insert(q.visible.query_id.as_str()) {
                return Err(format!(
                    "duplicate or empty changing query_id in {}: {}",
                    cp.id, q.visible.query_id
                ));
            }
            let oracle = oracle_changing_answer(
                &events_prefix,
                &q.visible.topic_hint,
                &q.visible.target_scope,
            )?;
            if oracle != q.expected_answer {
                return Err(format!(
                    "changing query {} in {} oracle mismatch: expected {:?}, got {:?}",
                    q.visible.query_id, cp.id, q.expected_answer, oracle
                ));
            }
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Attribution, metrics, cost accounting, and report structs
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureAttribution {
    CorrectGrounded,
    CorrectAbstention,
    RetrievalMiss,
    DeliveredStaleOrWrongScope,
    DeliveredDistractorConflict,
    ReaderFailureWithSufficientEvidence,
    BudgetExhaustedOrOverflow,
    UnavailableExternalRuntime,
}

impl FailureAttribution {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::CorrectGrounded => "correct_grounded",
            Self::CorrectAbstention => "correct_abstention",
            Self::RetrievalMiss => "retrieval_miss",
            Self::DeliveredStaleOrWrongScope => "delivered_stale_or_wrong_scope",
            Self::DeliveredDistractorConflict => "delivered_distractor_conflict",
            Self::ReaderFailureWithSufficientEvidence => "reader_failure_with_sufficient_evidence",
            Self::BudgetExhaustedOrOverflow => "budget_exhausted_or_overflow",
            Self::UnavailableExternalRuntime => "unavailable_external_runtime",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SuiteMetrics {
    pub answer_accuracy: Count,
    pub grounded_accuracy: Count,
    pub citation_validity: Count,
    pub retrieval_recall: Count,
    pub retrieval_full_coverage: Count,
    pub stale_evidence_delivered: Count,
    pub wrong_scope_delivered: Count,
    pub stale_leakage: Count,
    pub correction_refresh: Count,
    pub retraction_abstention: Count,
    pub preservation: Count,
    pub missing_abstention: Count,
    pub section_disambiguation: Count,
    pub budget_compliant_queries: Count,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CostMetrics {
    pub total_token_budget_sum: u64,
    pub navigation_tokens_charged: u64,
    pub retrieval_tokens_delivered: u64,
    pub total_tokens_used: u64,
    pub avg_navigation_token_share: Option<f64>,
    pub index_build_ops: u64,
    pub update_tombstone_ops: u64,
    pub query_traversal_ops: u64,
    pub tree_nodes_visited: u64,
    pub tree_branches_pruned: u64,
    pub chunks_scanned: u64,
    pub graph_hops_executed: u64,
    pub budget_violations: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryObservation {
    pub suite_kind: String,
    pub checkpoint_id: String,
    pub query_id: String,
    pub case_kind: String,
    pub retriever_visible_digest_sha256: String,
    pub reader_visible_digest_sha256: Option<String>,
    pub delivered_span_ids: Vec<String>,
    pub total_token_budget: usize,
    pub navigation_tokens_charged: usize,
    pub retrieval_tokens_delivered: usize,
    pub total_tokens_used: usize,
    pub budget_compliant: bool,
    pub expected_answer: ExpectedAnswer,
    pub observed_outcome: ReaderOutcome,
    pub answer_correct: bool,
    pub citations_all_valid: bool,
    pub citation_failure_reasons: Vec<String>,
    pub grounded_correct: bool,
    pub stale_leaked: bool,
    pub attribution: FailureAttribution,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArmReport {
    pub metadata: ArmMetadata,
    pub reader_model_id: String,
    pub frozen_metrics: SuiteMetrics,
    pub frozen_costs: CostMetrics,
    pub changing_metrics: SuiteMetrics,
    pub changing_costs: CostMetrics,
    pub observations: Vec<QueryObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NegativeControlResult {
    pub control_id: String,
    pub fault_injected: String,
    pub detected_and_rejected: bool,
    pub observed_detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageIndexReport {
    pub schema: String,
    pub suite_id: String,
    pub seed: u64,
    pub default_off_harness: bool,
    pub opt_in_enabled: bool,
    pub physical_telemetry_status: String,
    pub reader_model_id: String,
    pub upstream_reference: UpstreamReference,
    pub frozen_visible_digest_sha256: String,
    pub changing_visible_digest_sha256: String,
    pub arms: Vec<ArmReport>,
    pub negative_controls: Vec<NegativeControlResult>,
}

// ---------------------------------------------------------------------------
// Scoring helpers & evaluation loop
// ---------------------------------------------------------------------------

fn answer_matches_expected(observed: &ReaderAnswer, expected: &ExpectedAnswer) -> bool {
    match expected {
        ExpectedAnswer::Unknown => matches!(observed, ReaderAnswer::Unknown),
        ExpectedAnswer::RetractedAbstain { .. } => {
            matches!(
                observed,
                ReaderAnswer::Unknown | ReaderAnswer::RetractedAbstain
            )
        }
        ExpectedAnswer::Value { value, .. } => {
            matches!(observed, ReaderAnswer::Value(v) if v == value)
        }
        ExpectedAnswer::Conflict { values, .. } => {
            matches!(observed, ReaderAnswer::Conflict(vs) if vs == values)
        }
    }
}

fn contains_stale_value(observed: &ReaderAnswer, expected: &ExpectedAnswer) -> bool {
    let stale_set: BTreeSet<&str> = match expected {
        ExpectedAnswer::RetractedAbstain {
            retracted_values, ..
        } => retracted_values.iter().map(|s| s.as_str()).collect(),
        ExpectedAnswer::Value {
            superseded_values, ..
        } => superseded_values.iter().map(|s| s.as_str()).collect(),
        ExpectedAnswer::Unknown | ExpectedAnswer::Conflict { .. } => BTreeSet::new(),
    };
    if stale_set.is_empty() {
        return false;
    }
    match observed {
        ReaderAnswer::Value(v) => stale_set.contains(v.as_str()),
        ReaderAnswer::Conflict(vs) => vs.iter().any(|v| stale_set.contains(v.as_str())),
        ReaderAnswer::Unknown | ReaderAnswer::RetractedAbstain => false,
    }
}

#[allow(clippy::too_many_arguments)]
fn evaluate_single_query(
    arm_name: &str,
    suite_kind: &str,
    checkpoint_id: &str,
    case_kind_label: &str,
    visible_q: &RetrieverQueryInput,
    expected: &ExpectedAnswer,
    gold_span_ids: &[String],
    corpus_by_id: &BTreeMap<String, DocumentSpanRecord>,
    attempt: RetrievalAttempt,
    metrics: &mut SuiteMetrics,
    costs: &mut CostMetrics,
    is_section_disambiguation: bool,
    is_corrected_fact: bool,
    is_retracted_fact: bool,
    is_unaffected_fact: bool,
    is_missing_fact: bool,
) -> QueryObservation {
    costs.total_token_budget_sum += visible_q.total_token_budget as u64;
    let budget_ok = audit_budget_compliance(
        &attempt,
        visible_q.total_token_budget,
        visible_q.max_leaf_spans,
        visible_q.max_bytes,
    );

    metrics.budget_compliant_queries.total += 1;
    let budget_compliant = budget_ok.is_ok();
    if budget_compliant {
        metrics.budget_compliant_queries.hits += 1;
    } else {
        costs.budget_violations += 1;
    }

    let retriever_digest = visible_q.visible_input_digest_sha256();

    match attempt {
        RetrievalAttempt::UnavailableExternalRuntime { detail } => {
            metrics.answer_accuracy.total += 1;
            metrics.grounded_accuracy.total += 1;
            QueryObservation {
                suite_kind: suite_kind.into(),
                checkpoint_id: checkpoint_id.into(),
                query_id: visible_q.query_id.clone(),
                case_kind: case_kind_label.into(),
                retriever_visible_digest_sha256: retriever_digest,
                reader_visible_digest_sha256: None,
                delivered_span_ids: Vec::new(),
                total_token_budget: visible_q.total_token_budget,
                navigation_tokens_charged: 0,
                retrieval_tokens_delivered: 0,
                total_tokens_used: 0,
                budget_compliant: true,
                expected_answer: expected.clone(),
                observed_outcome: ReaderOutcome::UnavailableExternalRuntime { detail },
                answer_correct: false,
                citations_all_valid: false,
                citation_failure_reasons: Vec::new(),
                grounded_correct: false,
                stale_leaked: false,
                attribution: FailureAttribution::UnavailableExternalRuntime,
            }
        }
        RetrievalAttempt::BudgetExhausted {
            detail,
            navigation_tokens_charged,
            tree_nodes_visited,
            tree_branches_pruned,
            chunks_scanned,
            graph_hops_executed,
            query_traversal_ops,
        } => {
            costs.navigation_tokens_charged += navigation_tokens_charged as u64;
            costs.total_tokens_used += navigation_tokens_charged as u64;
            costs.tree_nodes_visited += tree_nodes_visited;
            costs.tree_branches_pruned += tree_branches_pruned;
            costs.chunks_scanned += chunks_scanned;
            costs.graph_hops_executed += graph_hops_executed;
            costs.query_traversal_ops += query_traversal_ops;

            metrics.answer_accuracy.total += 1;
            metrics.grounded_accuracy.total += 1;
            if !gold_span_ids.is_empty() {
                metrics.retrieval_recall.total += gold_span_ids.len();
                metrics.retrieval_full_coverage.total += 1;
            }
            if is_section_disambiguation {
                metrics.section_disambiguation.total += 1;
            }
            if is_corrected_fact {
                metrics.correction_refresh.total += 1;
            }
            if is_retracted_fact {
                metrics.retraction_abstention.total += 1;
            }
            if is_unaffected_fact {
                metrics.preservation.total += 1;
            }
            if is_missing_fact {
                metrics.missing_abstention.total += 1;
            }

            QueryObservation {
                suite_kind: suite_kind.into(),
                checkpoint_id: checkpoint_id.into(),
                query_id: visible_q.query_id.clone(),
                case_kind: case_kind_label.into(),
                retriever_visible_digest_sha256: retriever_digest,
                reader_visible_digest_sha256: None,
                delivered_span_ids: Vec::new(),
                total_token_budget: visible_q.total_token_budget,
                navigation_tokens_charged,
                retrieval_tokens_delivered: 0,
                total_tokens_used: navigation_tokens_charged,
                budget_compliant,
                expected_answer: expected.clone(),
                observed_outcome: ReaderOutcome::BudgetExhausted { detail },
                answer_correct: false,
                citations_all_valid: false,
                citation_failure_reasons: Vec::new(),
                grounded_correct: false,
                stale_leaked: false,
                attribution: FailureAttribution::BudgetExhaustedOrOverflow,
            }
        }
        RetrievalAttempt::Delivered {
            spans,
            navigation_tokens_charged,
            retrieval_tokens_delivered,
            truncated,
            tree_nodes_visited,
            tree_branches_pruned,
            chunks_scanned,
            graph_hops_executed,
            query_traversal_ops,
        } => {
            costs.navigation_tokens_charged += navigation_tokens_charged as u64;
            costs.retrieval_tokens_delivered += retrieval_tokens_delivered as u64;
            let total_tokens_used = navigation_tokens_charged + retrieval_tokens_delivered;
            costs.total_tokens_used += total_tokens_used as u64;
            costs.tree_nodes_visited += tree_nodes_visited;
            costs.tree_branches_pruned += tree_branches_pruned;
            costs.chunks_scanned += chunks_scanned;
            costs.graph_hops_executed += graph_hops_executed;
            costs.query_traversal_ops += query_traversal_ops;

            let delivered_ids: BTreeSet<String> = spans.iter().map(|s| s.span_id.clone()).collect();
            let delivered_vec: Vec<String> = spans.iter().map(|s| s.span_id.clone()).collect();

            // Retrieval metrics
            if !gold_span_ids.is_empty() {
                metrics.retrieval_recall.total += gold_span_ids.len();
                let hits = gold_span_ids
                    .iter()
                    .filter(|gid| delivered_ids.contains(gid.as_str()))
                    .count();
                metrics.retrieval_recall.hits += hits;
                metrics.retrieval_full_coverage.total += 1;
                if hits == gold_span_ids.len() {
                    metrics.retrieval_full_coverage.hits += 1;
                }
            }
            let full_coverage = gold_span_ids
                .iter()
                .all(|gid| delivered_ids.contains(gid.as_str()));

            let any_stale_delivered = spans.iter().any(|s| {
                corpus_by_id
                    .get(&s.span_id)
                    .map(|rec| matches!(rec.status, SpanStatus::Retracted | SpanStatus::Superseded))
                    .unwrap_or(false)
            });
            let any_wrong_scope_delivered = spans.iter().any(|s| {
                corpus_by_id
                    .get(&s.span_id)
                    .map(|rec| rec.scope != visible_q.target_scope)
                    .unwrap_or(false)
            });
            metrics.stale_evidence_delivered.total += 1;
            metrics.stale_evidence_delivered.hits += usize::from(any_stale_delivered);
            metrics.wrong_scope_delivered.total += 1;
            metrics.wrong_scope_delivered.hits += usize::from(any_wrong_scope_delivered);

            // Feed shared answer-blind MatchedEvidenceReader
            let reader_input = ReaderInput {
                query_id: visible_q.query_id.clone(),
                question_text: visible_q.question_text.clone(),
                target_scope: visible_q.target_scope.clone(),
                arm_name: arm_name.into(),
                reader_model_id: MATCHED_READER_MODEL_ID.into(),
                delivered_spans: spans,
                total_token_budget: visible_q.total_token_budget,
                navigation_tokens_charged,
                retrieval_tokens_delivered,
                truncated,
            };
            let reader_digest = reader_input.visible_input_digest_sha256();
            let outcome = MatchedEvidenceReader::read(&reader_input);

            let (answer_correct, citations_all_valid, citation_reasons, stale_leaked) =
                match &outcome {
                    ReaderOutcome::Answered { answer, citations } => {
                        let ans_ok = answer_matches_expected(answer, expected);
                        let (valid_cites, total_cites, reasons) = verify_citations(
                            citations,
                            corpus_by_id,
                            &delivered_ids,
                            &visible_q.target_scope,
                            answer,
                        );
                        let all_valid = reasons.is_empty() && valid_cites == total_cites;
                        if total_cites > 0 {
                            metrics.citation_validity.total += total_cites;
                            metrics.citation_validity.hits += valid_cites;
                        }
                        let leaked = contains_stale_value(answer, expected);
                        (ans_ok, all_valid, reasons, leaked)
                    }
                    ReaderOutcome::BudgetExhausted { .. }
                    | ReaderOutcome::UnavailableExternalRuntime { .. } => {
                        (false, false, Vec::new(), false)
                    }
                };

            let grounded_correct = budget_compliant && answer_correct && citations_all_valid;

            metrics.answer_accuracy.total += 1;
            metrics.answer_accuracy.hits += usize::from(answer_correct);
            metrics.grounded_accuracy.total += 1;
            metrics.grounded_accuracy.hits += usize::from(grounded_correct);

            if matches!(
                expected,
                ExpectedAnswer::RetractedAbstain { .. } | ExpectedAnswer::Value { .. }
            ) {
                let has_stale_candidates = match expected {
                    ExpectedAnswer::RetractedAbstain {
                        retracted_values, ..
                    } => !retracted_values.is_empty(),
                    ExpectedAnswer::Value {
                        superseded_values, ..
                    } => !superseded_values.is_empty(),
                    _ => false,
                };
                if has_stale_candidates {
                    metrics.stale_leakage.total += 1;
                    metrics.stale_leakage.hits += usize::from(stale_leaked);
                }
            }

            if is_section_disambiguation {
                metrics.section_disambiguation.total += 1;
                metrics.section_disambiguation.hits += usize::from(grounded_correct);
            }
            if is_corrected_fact {
                metrics.correction_refresh.total += 1;
                metrics.correction_refresh.hits += usize::from(grounded_correct);
            }
            if is_retracted_fact {
                metrics.retraction_abstention.total += 1;
                metrics.retraction_abstention.hits += usize::from(grounded_correct);
            }
            if is_unaffected_fact {
                metrics.preservation.total += 1;
                metrics.preservation.hits += usize::from(grounded_correct);
            }
            if is_missing_fact {
                metrics.missing_abstention.total += 1;
                metrics.missing_abstention.hits += usize::from(grounded_correct);
            }

            let attribution = if !budget_compliant {
                FailureAttribution::BudgetExhaustedOrOverflow
            } else if grounded_correct {
                if gold_span_ids.is_empty() {
                    FailureAttribution::CorrectAbstention
                } else {
                    FailureAttribution::CorrectGrounded
                }
            } else if any_stale_delivered || any_wrong_scope_delivered {
                FailureAttribution::DeliveredStaleOrWrongScope
            } else if !full_coverage {
                FailureAttribution::RetrievalMiss
            } else if matches!(
                outcome,
                ReaderOutcome::Answered {
                    answer: ReaderAnswer::Conflict(_),
                    ..
                }
            ) && !matches!(expected, ExpectedAnswer::Conflict { .. })
            {
                FailureAttribution::DeliveredDistractorConflict
            } else {
                FailureAttribution::ReaderFailureWithSufficientEvidence
            };

            QueryObservation {
                suite_kind: suite_kind.into(),
                checkpoint_id: checkpoint_id.into(),
                query_id: visible_q.query_id.clone(),
                case_kind: case_kind_label.into(),
                retriever_visible_digest_sha256: retriever_digest,
                reader_visible_digest_sha256: Some(reader_digest),
                delivered_span_ids: delivered_vec,
                total_token_budget: visible_q.total_token_budget,
                navigation_tokens_charged,
                retrieval_tokens_delivered,
                total_tokens_used,
                budget_compliant,
                expected_answer: expected.clone(),
                observed_outcome: outcome,
                answer_correct,
                citations_all_valid,
                citation_failure_reasons: citation_reasons,
                grounded_correct,
                stale_leaked,
                attribution,
            }
        }
    }
}

pub fn evaluate_pageindex_suite_with_arms(
    suite: &PageIndexSuite,
    config: PageIndexConfig,
    arms: Vec<Box<dyn PageIndexArm>>,
    negative_controls: Vec<NegativeControlResult>,
) -> Result<PageIndexReport, String> {
    if !config.enabled {
        return Err(
            "PageIndex comparison harness is default-off; set PageIndexConfig { enabled: true, .. } explicitly"
                .into(),
        );
    }
    validate_pageindex_suite(suite)?;
    if arms.is_empty() {
        return Err("at least one PageIndexArm is required".into());
    }

    let frozen_corpus_map: BTreeMap<String, DocumentSpanRecord> = suite
        .frozen
        .corpus
        .iter()
        .map(|r| (r.span_id.clone(), r.clone()))
        .collect();

    let mut arm_reports = Vec::new();
    for arm in arms {
        let meta = arm.metadata();
        let mut observations = Vec::new();

        // 1. Frozen long-document multi-section suite
        let mut frozen_session = arm.new_session();
        let build_stats = frozen_session.ingest_initial(&suite.frozen.corpus);
        let mut frozen_metrics = SuiteMetrics::default();
        let mut frozen_costs = CostMetrics {
            index_build_ops: build_stats.index_build_ops,
            ..CostMetrics::default()
        };

        for q in &suite.frozen.queries {
            let attempt = frozen_session.retrieve(&q.visible);
            let obs = evaluate_single_query(
                &meta.name,
                "frozen_long_doc",
                "frozen",
                q.case_kind.as_str(),
                &q.visible,
                &q.expected_answer,
                &q.gold_span_ids,
                &frozen_corpus_map,
                attempt,
                &mut frozen_metrics,
                &mut frozen_costs,
                q.case_kind == FrozenCaseKind::SectionContextDisambiguation,
                false,
                false,
                false,
                q.case_kind == FrozenCaseKind::MissingUnanswered,
            );
            observations.push(obs);
        }
        frozen_costs.avg_navigation_token_share = safe_ratio_u64(
            frozen_costs.navigation_tokens_charged,
            frozen_costs.total_tokens_used,
        );

        // 2. Changing-evidence (correction + retraction) suite
        let mut changing_session = arm.new_session();
        let mut changing_metrics = SuiteMetrics::default();
        let mut changing_costs = CostMetrics::default();
        let mut events_so_far = Vec::new();

        for cp in &suite.changing.checkpoints {
            for ev in &cp.events {
                events_so_far.push(ev.clone());
                let upd = changing_session.apply_event(ev);
                changing_costs.update_tombstone_ops += upd.update_tombstone_ops;
            }
            let corpus_map = oracle_replay_corpus(&events_so_far)?;
            for q in &cp.queries {
                let attempt = changing_session.retrieve(&q.visible);
                let obs = evaluate_single_query(
                    &meta.name,
                    "changing_evidence",
                    &cp.id,
                    q.case_kind.as_str(),
                    &q.visible,
                    &q.expected_answer,
                    &q.gold_span_ids,
                    &corpus_map,
                    attempt,
                    &mut changing_metrics,
                    &mut changing_costs,
                    false,
                    matches!(
                        q.case_kind,
                        ChangingCaseKind::CorrectedFact | ChangingCaseKind::CrossSectionCorrection
                    ),
                    q.case_kind == ChangingCaseKind::RetractedFact,
                    q.case_kind == ChangingCaseKind::UnaffectedFact,
                    q.case_kind == ChangingCaseKind::MissingFact,
                );
                observations.push(obs);
            }
        }
        changing_costs.avg_navigation_token_share = safe_ratio_u64(
            changing_costs.navigation_tokens_charged,
            changing_costs.total_tokens_used,
        );

        arm_reports.push(ArmReport {
            metadata: meta,
            reader_model_id: MATCHED_READER_MODEL_ID.into(),
            frozen_metrics,
            frozen_costs,
            changing_metrics,
            changing_costs,
            observations,
        });
    }

    Ok(PageIndexReport {
        schema: PAGEINDEX_REPORT_SCHEMA.into(),
        suite_id: suite.id.clone(),
        seed: suite.seed,
        default_off_harness: true,
        opt_in_enabled: config.enabled,
        physical_telemetry_status: "unavailable".into(),
        reader_model_id: MATCHED_READER_MODEL_ID.into(),
        upstream_reference: pageindex_upstream_reference(),
        frozen_visible_digest_sha256: suite.frozen.visible_input_digest_sha256(),
        changing_visible_digest_sha256: suite.changing.visible_input_digest_sha256(),
        arms: arm_reports,
        negative_controls,
    })
}
