//! Pure deterministic DYLAN label-filtered ANN comparison against exact f64
//! cosine, exact f32 normalized squared-L2, and filtered HNSW (issue #10).
//!
//! Reference: arXiv 2611.12539 (`CUHK-DBGroup/DYLAN`).
//! - First gates feasibility at Mneme's current 512-chunk exact semantic limit
//!   (recording `NO-GO` when no crossover is plausible).
//! - Separates larger synthetic scaling tests strictly from Mneme production claims.
//! - Isolates `f64 -> f32` conversion, filtered-HNSW approximation, and
//!   DYLAN label-frequency partitioning + churn/tombstones + serial query contention.
//! - Enforces that ANN empty results NEVER imply exhaustive absence.

use std::collections::{BTreeMap, BTreeSet};

use crate::sha256::sha256_hex;
use crate::Count;

pub const LABEL_FILTERED_ANN_SUITE_ID: &str = "label-filtered-ann-v1";
pub const MNEME_EXACT_CHUNK_LIMIT: usize = 512;
pub const ANN_VEC_DIM: usize = 4;

/// Feasibility gate evaluated BEFORE any production indexing recommendation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeasibilityGateSpec {
    pub mneme_exact_chunk_limit: usize,
    pub predeclared_min_crossover_chunks: usize,
    pub predeclared_min_recall_bp: u32,
    pub predeclared_min_speedup_pct: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionVerdict {
    Go,
    NoGo,
    Inconclusive,
}

impl DecisionVerdict {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Go => "GO",
            Self::NoGo => "NO-GO",
            Self::Inconclusive => "INCONCLUSIVE",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeasibilityGateResult {
    pub mneme_exact_chunk_limit: usize,
    pub predeclared_min_crossover_chunks: usize,
    pub verdict: DecisionVerdict,
    pub rationale: String,
    pub mneme_defaults_changed: bool,
}

pub fn evaluate_mneme_feasibility_gate(spec: &FeasibilityGateSpec) -> FeasibilityGateResult {
    if spec.mneme_exact_chunk_limit < spec.predeclared_min_crossover_chunks {
        FeasibilityGateResult {
            mneme_exact_chunk_limit: spec.mneme_exact_chunk_limit,
            predeclared_min_crossover_chunks: spec.predeclared_min_crossover_chunks,
            verdict: DecisionVerdict::NoGo,
            rationale: format!(
                "mneme_chunk_limit_{}_below_crossover_{}_exact_scan_dominates_index_build_and_maintenance",
                spec.mneme_exact_chunk_limit, spec.predeclared_min_crossover_chunks
            ),
            mneme_defaults_changed: false,
        }
    } else {
        FeasibilityGateResult {
            mneme_exact_chunk_limit: spec.mneme_exact_chunk_limit,
            predeclared_min_crossover_chunks: spec.predeclared_min_crossover_chunks,
            verdict: DecisionVerdict::Inconclusive,
            rationale: "requires_physical_cpu_benchmark_at_target_scale".into(),
            mneme_defaults_changed: false,
        }
    }
}

/// Composable label filter predicates exercised by issue #10.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LabelPredicate {
    ContainsAll(Vec<String>),
    OverlapAny(Vec<String>),
    ExactEq(Vec<String>),
    And(Box<LabelPredicate>, Box<LabelPredicate>),
    Or(Box<LabelPredicate>, Box<LabelPredicate>),
}

impl LabelPredicate {
    pub fn matches(&self, labels: &BTreeSet<String>) -> bool {
        match self {
            Self::ContainsAll(req) => req.iter().all(|l| labels.contains(l)),
            Self::OverlapAny(any) => any.iter().any(|l| labels.contains(l)),
            Self::ExactEq(exact) => {
                let target: BTreeSet<&str> = exact.iter().map(String::as_str).collect();
                labels.len() == target.len() && labels.iter().all(|l| target.contains(l.as_str()))
            }
            Self::And(a, b) => a.matches(labels) && b.matches(labels),
            Self::Or(a, b) => a.matches(labels) || b.matches(labels),
        }
    }

    pub fn canonical_str(&self) -> String {
        match self {
            Self::ContainsAll(v) => format!("ALL({})", v.join(",")),
            Self::OverlapAny(v) => format!("ANY({})", v.join(",")),
            Self::ExactEq(v) => format!("EQ({})", v.join(",")),
            Self::And(a, b) => format!("({} AND {})", a.canonical_str(), b.canonical_str()),
            Self::Or(a, b) => format!("({} OR {})", a.canonical_str(), b.canonical_str()),
        }
    }
}

/// Exact integer-scaled vector input (converted identically to f64 or f32 by each arm).
pub type RawVec = [i32; ANN_VEC_DIM];

pub fn f64_cosine_sim(a: &RawVec, b: &RawVec) -> f64 {
    let mut dot = 0.0f64;
    let mut na = 0.0f64;
    let mut nb = 0.0f64;
    for i in 0..ANN_VEC_DIM {
        let av = f64::from(a[i]);
        let bv = f64::from(b[i]);
        dot += av * bv;
        na += av * av;
        nb += bv * bv;
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom == 0.0 {
        0.0
    } else {
        dot / denom
    }
}

pub fn f32_normalized(v: &RawVec) -> [f32; ANN_VEC_DIM] {
    let mut norm_sq = 0.0f32;
    let mut raw = [0.0f32; ANN_VEC_DIM];
    for i in 0..ANN_VEC_DIM {
        raw[i] = v[i] as f32;
        norm_sq += raw[i] * raw[i];
    }
    let norm = norm_sq.sqrt();
    if norm == 0.0 {
        [0.0; ANN_VEC_DIM]
    } else {
        [raw[0] / norm, raw[1] / norm, raw[2] / norm, raw[3] / norm]
    }
}

pub fn f32_norm_sq_l2(a: &[f32; ANN_VEC_DIM], b: &[f32; ANN_VEC_DIM]) -> f32 {
    let mut acc = 0.0f32;
    for i in 0..ANN_VEC_DIM {
        let d = a[i] - b[i];
        acc += d * d;
    }
    acc
}

/// Chunk record in the authorized corpus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnChunk {
    pub chunk_id: String,
    pub doc_id: String,
    pub scope: String,
    pub labels: BTreeSet<String>,
    pub vector: RawVec,
    pub citation_relevant: bool,
}

/// Explicit bidirectional external <-> internal label frequency map.
/// Distinguishes frequency-ordered initial build from out-of-order new labels
/// inserted during churn!
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LabelFrequencyMap {
    pub external_to_internal: BTreeMap<String, u32>,
    pub internal_to_external: Vec<String>,
    pub initial_frequency_ordered_count: usize,
    pub post_build_random_assigned_count: usize,
}

impl LabelFrequencyMap {
    pub fn build_frequency_ordered(chunks: &[AnnChunk]) -> Self {
        let mut freq: BTreeMap<String, usize> = BTreeMap::new();
        for c in chunks {
            for l in &c.labels {
                *freq.entry(l.clone()).or_insert(0) += 1;
            }
        }
        // Sort descending by frequency, deterministic lexical tie-break.
        let mut pairs: Vec<(String, usize)> = freq.into_iter().collect();
        pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let mut ext_to_int = BTreeMap::new();
        let mut int_to_ext = Vec::with_capacity(pairs.len());
        for (idx, (label, _)) in pairs.into_iter().enumerate() {
            ext_to_int.insert(label.clone(), idx as u32);
            int_to_ext.push(label);
        }
        let init_count = int_to_ext.len();
        Self {
            external_to_internal: ext_to_int,
            internal_to_external: int_to_ext,
            initial_frequency_ordered_count: init_count,
            post_build_random_assigned_count: 0,
        }
    }

    /// Assigns a new post-build label an appended out-of-order internal ID,
    /// explicitly tracking divergence from initial frequency ordering.
    pub fn register_post_build_label(&mut self, label: &str) -> u32 {
        if let Some(&id) = self.external_to_internal.get(label) {
            return id;
        }
        let next = self.internal_to_external.len() as u32;
        self.external_to_internal.insert(label.to_string(), next);
        self.internal_to_external.push(label.to_string());
        self.post_build_random_assigned_count += 1;
        next
    }
}

/// Churn mutations simulating fixed-live-size turnover (deletes creating
/// tombstones + new-label insertions).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChurnMutation {
    DeleteChunk { chunk_id: String },
    InsertChunk(AnnChunk),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterRegimeKind {
    SelectiveContainment,
    OverlapAny,
    ExactEquality,
    NestedAndOr,
    AbsentLabel,
    FewerThanK,
    EmptyEligibleSet,
    SkewedOverlapping,
    PostChurnNewLabel,
}

impl FilterRegimeKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::SelectiveContainment => "selective_containment",
            Self::OverlapAny => "overlap_any",
            Self::ExactEquality => "exact_equality",
            Self::NestedAndOr => "nested_and_or",
            Self::AbsentLabel => "absent_label",
            Self::FewerThanK => "fewer_than_k",
            Self::EmptyEligibleSet => "empty_eligible_set",
            Self::SkewedOverlapping => "skewed_overlapping",
            Self::PostChurnNewLabel => "post_churn_new_label",
        }
    }
}

/// Answer-blind query visible to ANN / exact retrievers (zero gold labels!).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnQueryVisibleInput {
    pub query_id: String,
    pub target_scope: String,
    pub predicate: LabelPredicate,
    pub query_vector: RawVec,
    pub top_k: usize,
    pub doc_top_k: usize,
    pub phase_is_post_churn: bool,
}

impl AnnQueryVisibleInput {
    pub fn visible_digest_sha256(&self) -> String {
        let s = format!(
            "ann-vis-v1|{}|{}|{}|[{},{},{},{}]|{}|{}|{}",
            self.query_id,
            self.target_scope,
            self.predicate.canonical_str(),
            self.query_vector[0],
            self.query_vector[1],
            self.query_vector[2],
            self.query_vector[3],
            self.top_k,
            self.doc_top_k,
            self.phase_is_post_churn
        );
        sha256_hex(s.as_bytes())
    }
}

/// Evaluator-owned query specification (gold labels stay outside retrievers).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnQuerySpec {
    pub query_id: String,
    pub regime: FilterRegimeKind,
    pub target_scope: String,
    pub predicate: LabelPredicate,
    pub query_vector: RawVec,
    pub phase_is_post_churn: bool,
    pub hidden_gold_note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelFilteredAnnSuite {
    pub id: String,
    pub feasibility_spec: FeasibilityGateSpec,
    pub is_synthetic_scaling_test: bool,
    pub top_k: usize,
    pub doc_top_k: usize,
    pub concurrent_readers: u64,
    pub initial_chunks: Vec<AnnChunk>,
    pub churn_mutations: Vec<ChurnMutation>,
    pub queries: Vec<AnnQuerySpec>,
}

/// Explicit absence semantics: ANN NEVER claims exhaustive absence!
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmptySemantics {
    NonEmpty,
    ExactExhaustiveEmpty,
    AnnNonExhaustiveEmpty,
}

impl EmptySemantics {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::NonEmpty => "non_empty",
            Self::ExactExhaustiveEmpty => "exact_exhaustive_empty",
            Self::AnnNonExhaustiveEmpty => "ann_non_exhaustive_empty",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetrievedChunkHit {
    pub chunk_id: String,
    pub doc_id: String,
    /// Scaled similarity score in integer micro-units for deterministic doc aggregation.
    pub score_micro: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnnSearchOutcome {
    Results {
        chunks: Vec<RetrievedChunkHit>,
        empty_semantics: EmptySemantics,
        distance_eval_ops: u64,
    },
    Unavailable {
        reason: String,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnnIndexStats {
    pub build_ops: u64,
    pub update_ops: u64,
    pub rebuild_ops: u64,
    pub live_chunks: usize,
    pub tombstone_count: usize,
    pub tombstone_ratio_bp: u32,
    pub estimated_memory_bytes: usize,
    pub serial_query_access_only: bool,
    pub label_map: LabelFrequencyMap,
}

pub trait LabelFilteredAnnArm {
    fn name(&self) -> &'static str;
    fn kind(&self) -> &'static str;
    fn is_approximate(&self) -> bool;
    fn build(&mut self, initial_chunks: &[AnnChunk]);
    fn apply_churn(&mut self, mutations: &[ChurnMutation]);
    fn search(&mut self, query: &AnnQueryVisibleInput) -> AnnSearchOutcome;
    fn stats(&self) -> AnnIndexStats;
}

/// Independent exact f64 cosine filtered oracle + independent document-level
/// aggregation (`max-chunk-score` per `doc_id`, tie-broken by `doc_id`).
pub fn exact_f64_oracle(
    live_chunks: &[AnnChunk],
    query: &AnnQueryVisibleInput,
) -> (Vec<String>, Vec<String>, usize) {
    let mut scored: Vec<(f64, &str, &str)> = live_chunks
        .iter()
        .filter(|c| c.scope == query.target_scope && query.predicate.matches(&c.labels))
        .map(|c| {
            (
                f64_cosine_sim(&query.query_vector, &c.vector),
                c.chunk_id.as_str(),
                c.doc_id.as_str(),
            )
        })
        .collect();
    let eligible_count = scored.len();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    let top_chunks: Vec<String> = scored
        .iter()
        .take(query.top_k)
        .map(|(_, cid, _)| (*cid).to_string())
        .collect();

    // Independent document-level aggregation across all eligible chunks.
    let mut doc_best: BTreeMap<&str, f64> = BTreeMap::new();
    for (score, _, did) in &scored {
        doc_best
            .entry(*did)
            .and_modify(|cur| {
                if *score > *cur {
                    *cur = *score;
                }
            })
            .or_insert(*score);
    }
    let mut docs: Vec<(f64, &str)> = doc_best.into_iter().map(|(d, s)| (s, d)).collect();
    docs.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    let top_docs: Vec<String> = docs
        .into_iter()
        .take(query.doc_top_k)
        .map(|(_, did)| did.to_string())
        .collect();

    (top_chunks, top_docs, eligible_count)
}

/// Independent document-level aggregation from an arm's returned chunk hits.
pub fn aggregate_docs_from_hits(hits: &[RetrievedChunkHit], doc_top_k: usize) -> Vec<String> {
    let mut best: BTreeMap<&str, i64> = BTreeMap::new();
    for h in hits {
        best.entry(h.doc_id.as_str())
            .and_modify(|cur| *cur = (*cur).max(h.score_micro))
            .or_insert(h.score_micro);
    }
    let mut docs: Vec<(i64, &str)> = best.into_iter().map(|(d, s)| (s, d)).collect();
    docs.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    docs.into_iter()
        .take(doc_top_k)
        .map(|(_, d)| d.to_string())
        .collect()
}

fn percentile_u64(sorted: &[u64], pct: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) * pct) / 100;
    sorted[idx]
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnnArmMetrics {
    pub chunk_recall_at_k: Count,
    pub doc_recall_at_k: Count,
    pub citation_relevance: Count,
    pub pre_churn_chunk_recall: Count,
    pub post_churn_chunk_recall: Count,
    pub answered_queries: usize,
    pub unavailable_queries: usize,
    pub non_exhaustive_empty_count: usize,
    pub ann_exhaustive_claim_violations: usize,
    pub logical_ops_p50: u64,
    pub logical_ops_p95: u64,
    pub logical_ops_p99: u64,
    pub total_query_ops: u64,
    /// Effective concurrent query cost accounting for serial-only access contention.
    pub concurrent_effective_query_ops: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnQueryObservation {
    pub query_id: String,
    pub regime: FilterRegimeKind,
    pub phase_is_post_churn: bool,
    pub eligible_chunk_count: usize,
    pub visible_input_digest_sha256: String,
    pub outcome_status: String,
    pub empty_semantics: EmptySemantics,
    pub returned_chunk_ids: Vec<String>,
    pub returned_doc_ids: Vec<String>,
    pub oracle_chunk_ids: Vec<String>,
    pub oracle_doc_ids: Vec<String>,
    pub chunk_hits: usize,
    pub doc_hits: usize,
    pub distance_eval_ops: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnArmReport {
    pub name: String,
    pub kind: String,
    pub is_approximate: bool,
    pub metrics: AnnArmMetrics,
    pub stats: AnnIndexStats,
    pub observations: Vec<AnnQueryObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelFilteredAnnReport {
    pub suite_id: String,
    pub is_synthetic_scaling_test: bool,
    pub corpus_manifest_digest_sha256: String,
    pub concurrent_readers: u64,
    pub feasibility_gate: FeasibilityGateResult,
    pub scaling_verdict: DecisionVerdict,
    pub physical_latency_and_rss_status: String,
    pub arms: Vec<AnnArmReport>,
}

pub fn validate_ann_suite(suite: &LabelFilteredAnnSuite) -> Result<(), String> {
    if suite.id.is_empty() || suite.initial_chunks.is_empty() || suite.queries.is_empty() {
        return Err("label-filtered-ann suite requires nonempty id, chunks, and queries".into());
    }
    if suite.top_k == 0 || suite.doc_top_k == 0 || suite.concurrent_readers == 0 {
        return Err("top_k, doc_top_k, and concurrent_readers must be positive".into());
    }
    let mut cids = BTreeSet::new();
    for c in &suite.initial_chunks {
        if c.chunk_id.is_empty() || !cids.insert(c.chunk_id.as_str()) {
            return Err(format!("duplicate or empty chunk ID: {}", c.chunk_id));
        }
    }
    Ok(())
}

pub fn evaluate_label_filtered_ann(
    suite: &LabelFilteredAnnSuite,
    arms: Vec<Box<dyn LabelFilteredAnnArm>>,
) -> Result<LabelFilteredAnnReport, String> {
    validate_ann_suite(suite)?;
    if arms.is_empty() {
        return Err("at least one label-filtered-ann arm is required".into());
    }

    let feasibility_gate = evaluate_mneme_feasibility_gate(&suite.feasibility_spec);

    // Compute pinned corpus manifest digest.
    let mut manifest = format!(
        "ann-corpus-v1|{}|k={}|dk={}|",
        suite.id, suite.top_k, suite.doc_top_k
    );
    for c in &suite.initial_chunks {
        manifest.push_str(&format!("{}:{}:", c.chunk_id, c.doc_id));
    }
    let corpus_digest = sha256_hex(manifest.as_bytes());

    // Compute exact post-churn live chunk set independently for the oracle.
    let mut post_churn_map: BTreeMap<String, AnnChunk> = suite
        .initial_chunks
        .iter()
        .map(|c| (c.chunk_id.clone(), c.clone()))
        .collect();
    for m in &suite.churn_mutations {
        match m {
            ChurnMutation::DeleteChunk { chunk_id } => {
                post_churn_map.remove(chunk_id);
            }
            ChurnMutation::InsertChunk(c) => {
                post_churn_map.insert(c.chunk_id.clone(), c.clone());
            }
        }
    }
    let post_churn_live: Vec<AnnChunk> = post_churn_map.values().cloned().collect();

    let initial_relevance: BTreeMap<&str, bool> = suite
        .initial_chunks
        .iter()
        .map(|c| (c.chunk_id.as_str(), c.citation_relevant))
        .collect();
    let post_relevance: BTreeMap<&str, bool> = post_churn_live
        .iter()
        .map(|c| (c.chunk_id.as_str(), c.citation_relevant))
        .collect();

    let mut arm_reports = Vec::with_capacity(arms.len());

    for mut arm in arms {
        arm.build(&suite.initial_chunks);
        let mut churn_applied = false;
        let mut metrics = AnnArmMetrics::default();
        let mut query_ops_samples: Vec<u64> = Vec::new();
        let mut observations = Vec::with_capacity(suite.queries.len());

        for q in &suite.queries {
            if q.phase_is_post_churn && !churn_applied {
                arm.apply_churn(&suite.churn_mutations);
                churn_applied = true;
            }
            let live_ref: &[AnnChunk] = if q.phase_is_post_churn {
                &post_churn_live
            } else {
                &suite.initial_chunks
            };
            let rel_map = if q.phase_is_post_churn {
                &post_relevance
            } else {
                &initial_relevance
            };

            let vis = AnnQueryVisibleInput {
                query_id: q.query_id.clone(),
                target_scope: q.target_scope.clone(),
                predicate: q.predicate.clone(),
                query_vector: q.query_vector,
                top_k: suite.top_k,
                doc_top_k: suite.doc_top_k,
                phase_is_post_churn: q.phase_is_post_churn,
            };
            let vis_digest = vis.visible_digest_sha256();
            let (oracle_chunks, oracle_docs, eligible_count) = exact_f64_oracle(live_ref, &vis);
            let oracle_chunk_set: BTreeSet<&str> =
                oracle_chunks.iter().map(String::as_str).collect();
            let oracle_doc_set: BTreeSet<&str> = oracle_docs.iter().map(String::as_str).collect();

            if !oracle_chunk_set.is_empty() {
                metrics.chunk_recall_at_k.total += oracle_chunk_set.len();
                if q.phase_is_post_churn {
                    metrics.post_churn_chunk_recall.total += oracle_chunk_set.len();
                } else {
                    metrics.pre_churn_chunk_recall.total += oracle_chunk_set.len();
                }
            }
            if !oracle_doc_set.is_empty() {
                metrics.doc_recall_at_k.total += oracle_doc_set.len();
            }

            match arm.search(&vis) {
                AnnSearchOutcome::Results {
                    chunks,
                    empty_semantics,
                    distance_eval_ops,
                } => {
                    metrics.answered_queries += 1;
                    metrics.total_query_ops += distance_eval_ops;
                    query_ops_samples.push(distance_eval_ops);

                    if chunks.is_empty() {
                        if empty_semantics == EmptySemantics::AnnNonExhaustiveEmpty {
                            metrics.non_exhaustive_empty_count += 1;
                        }
                        if arm.is_approximate()
                            && empty_semantics == EmptySemantics::ExactExhaustiveEmpty
                        {
                            metrics.ann_exhaustive_claim_violations += 1;
                        }
                    }

                    let ret_chunk_ids: Vec<String> =
                        chunks.iter().map(|h| h.chunk_id.clone()).collect();
                    let ret_doc_ids = aggregate_docs_from_hits(&chunks, suite.doc_top_k);
                    let ret_chunk_set: BTreeSet<&str> =
                        ret_chunk_ids.iter().map(String::as_str).collect();
                    let ret_doc_set: BTreeSet<&str> =
                        ret_doc_ids.iter().map(String::as_str).collect();

                    let chunk_hits = oracle_chunk_set
                        .iter()
                        .filter(|id| ret_chunk_set.contains(**id))
                        .count();
                    let doc_hits = oracle_doc_set
                        .iter()
                        .filter(|id| ret_doc_set.contains(**id))
                        .count();
                    metrics.chunk_recall_at_k.hits += chunk_hits;
                    metrics.doc_recall_at_k.hits += doc_hits;
                    if q.phase_is_post_churn {
                        metrics.post_churn_chunk_recall.hits += chunk_hits;
                    } else {
                        metrics.pre_churn_chunk_recall.hits += chunk_hits;
                    }

                    for cid in &ret_chunk_ids {
                        metrics.citation_relevance.total += 1;
                        if rel_map.get(cid.as_str()).copied().unwrap_or(false) {
                            metrics.citation_relevance.hits += 1;
                        }
                    }

                    observations.push(AnnQueryObservation {
                        query_id: q.query_id.clone(),
                        regime: q.regime,
                        phase_is_post_churn: q.phase_is_post_churn,
                        eligible_chunk_count: eligible_count,
                        visible_input_digest_sha256: vis_digest,
                        outcome_status: "results".into(),
                        empty_semantics,
                        returned_chunk_ids: ret_chunk_ids,
                        returned_doc_ids: ret_doc_ids,
                        oracle_chunk_ids: oracle_chunks,
                        oracle_doc_ids: oracle_docs,
                        chunk_hits,
                        doc_hits,
                        distance_eval_ops,
                    });
                }
                AnnSearchOutcome::Unavailable { reason } => {
                    metrics.unavailable_queries += 1;
                    observations.push(AnnQueryObservation {
                        query_id: q.query_id.clone(),
                        regime: q.regime,
                        phase_is_post_churn: q.phase_is_post_churn,
                        eligible_chunk_count: eligible_count,
                        visible_input_digest_sha256: vis_digest,
                        outcome_status: format!("unavailable:{reason}"),
                        empty_semantics: EmptySemantics::NonEmpty,
                        returned_chunk_ids: Vec::new(),
                        returned_doc_ids: Vec::new(),
                        oracle_chunk_ids: oracle_chunks,
                        oracle_doc_ids: oracle_docs,
                        chunk_hits: 0,
                        doc_hits: 0,
                        distance_eval_ops: 0,
                    });
                }
            }
        }

        if !churn_applied {
            arm.apply_churn(&suite.churn_mutations);
        }
        let stats = arm.stats();
        query_ops_samples.sort_unstable();
        metrics.logical_ops_p50 = percentile_u64(&query_ops_samples, 50);
        metrics.logical_ops_p95 = percentile_u64(&query_ops_samples, 95);
        metrics.logical_ops_p99 = percentile_u64(&query_ops_samples, 99);
        // Account for serial query access contention in upstream DYLAN:
        // under C concurrent readers, serial-access index pays C * total_query_ops
        // wall-queue work vs 1x per reader for parallel-safe exact/graph reads.
        metrics.concurrent_effective_query_ops = if stats.serial_query_access_only {
            metrics.total_query_ops * suite.concurrent_readers
        } else {
            metrics.total_query_ops
        };

        arm_reports.push(AnnArmReport {
            name: arm.name().into(),
            kind: arm.kind().into(),
            is_approximate: arm.is_approximate(),
            metrics,
            stats,
            observations,
        });
    }

    Ok(LabelFilteredAnnReport {
        suite_id: suite.id.clone(),
        is_synthetic_scaling_test: suite.is_synthetic_scaling_test,
        corpus_manifest_digest_sha256: corpus_digest,
        concurrent_readers: suite.concurrent_readers,
        feasibility_gate,
        scaling_verdict: DecisionVerdict::Inconclusive,
        physical_latency_and_rss_status:
            "unavailable_in_deterministic_offline_harness_upstream_cpp_binary_not_executed".into(),
        arms: arm_reports,
    })
}
