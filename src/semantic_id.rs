//! Pure deterministic Phoenix residual-quantization semantic-ID retrieval
//! comparison under changing evidence (issue #8).
//!
//! References `xai-org/x-algorithm@30647a85a20cbdd114169beb9973680c4dc4f401`
//! (`sid_codebook.py`, `sid_assign.py`, `mm_encoder.py`) as a bounded
//! residual K-means algorithmic baseline fitted strictly on declared
//! development vectors and frozen before final evaluation.
//!
//! A semantic ID code is strictly an approximate retrieval feature—NEVER a
//! canonical identity, independent corroboration, or truth label.

use std::collections::{BTreeMap, BTreeSet};

use crate::retrieval_reader::{EvalFamily, EvidenceStatus, ReaderAnswer};
use crate::sha256::sha256_hex;
use crate::Count;

pub const SEMANTIC_ID_SUITE_ID: &str = "semantic-id-retrieval-v1";
pub const PHOENIX_REFERENCE_COMMIT: &str = "30647a85a20cbdd114169beb9973680c4dc4f401";
pub const VEC_DIM: usize = 4;

/// Fixed-point 4D vector (milli-units, scaled by 1000) for 100% deterministic
/// cross-platform squared-L2 distance and residual subtraction.
pub type FixedVec = [i64; VEC_DIM];

/// Squared L2 distance in exact `i128` arithmetic (overflow-free, deterministic).
pub fn sq_l2(a: &FixedVec, b: &FixedVec) -> i128 {
    let mut acc: i128 = 0;
    for i in 0..VEC_DIM {
        let d = (a[i] as i128) - (b[i] as i128);
        acc += d * d;
    }
    acc
}

pub fn vec_sub(a: &FixedVec, b: &FixedVec) -> FixedVec {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]]
}

pub fn vec_add(a: &FixedVec, b: &FixedVec) -> FixedVec {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]]
}

/// Hierarchical residual-quantization semantic ID code (one centroid index per stage).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemanticIdCode(pub Vec<u8>);

/// Frozen residual-quantization K-means codebook fitted ONLY on declared
/// development vectors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RqCodebook {
    pub encoder_revision: String,
    pub levels: Vec<Vec<FixedVec>>,
    pub fit_logical_ops: u64,
    pub codebook_digest_sha256: String,
}

impl RqCodebook {
    /// Deterministic residual K-means fitting over `train_vectors` (development
    /// split ONLY). Uses deterministic farthest-first initialization and
    /// fixed iterations with deterministic tie-breaking by lowest centroid index.
    pub fn fit_deterministic(
        encoder_revision: &str,
        train_vectors: &[FixedVec],
        num_levels: usize,
        k_per_level: usize,
        iters: usize,
    ) -> Self {
        let mut residuals: Vec<FixedVec> = train_vectors.to_vec();
        let mut levels: Vec<Vec<FixedVec>> = Vec::with_capacity(num_levels);
        let mut fit_ops: u64 = 0;

        for _level in 0..num_levels {
            let k = k_per_level.min(residuals.len().max(1));
            let mut centroids: Vec<FixedVec> = Vec::with_capacity(k);
            if residuals.is_empty() {
                centroids.push([0; VEC_DIM]);
            } else {
                // Deterministic initialization: first vector, then farthest-first.
                centroids.push(residuals[0]);
                while centroids.len() < k {
                    let mut best_idx = 0usize;
                    let mut best_min_dist: i128 = -1;
                    for (idx, v) in residuals.iter().enumerate() {
                        let min_d = centroids
                            .iter()
                            .map(|c| {
                                fit_ops += 1;
                                sq_l2(v, c)
                            })
                            .min()
                            .unwrap_or(0);
                        if min_d > best_min_dist {
                            best_min_dist = min_d;
                            best_idx = idx;
                        }
                    }
                    centroids.push(residuals[best_idx]);
                }

                // Fixed deterministic Lloyd iterations.
                for _ in 0..iters {
                    let mut sums: Vec<[i128; VEC_DIM]> = vec![[0; VEC_DIM]; centroids.len()];
                    let mut counts: Vec<i128> = vec![0; centroids.len()];
                    for v in &residuals {
                        let mut best_c = 0usize;
                        let mut best_d = i128::MAX;
                        for (ci, c) in centroids.iter().enumerate() {
                            fit_ops += 1;
                            let d = sq_l2(v, c);
                            if d < best_d {
                                best_d = d;
                                best_c = ci;
                            }
                        }
                        counts[best_c] += 1;
                        for (dim, &val) in v.iter().enumerate() {
                            sums[best_c][dim] += val as i128;
                        }
                    }
                    for ci in 0..centroids.len() {
                        if counts[ci] > 0 {
                            for dim in 0..VEC_DIM {
                                centroids[ci][dim] = (sums[ci][dim] / counts[ci]) as i64;
                            }
                        }
                    }
                }

                // Subtract assigned centroid from each training residual for the next level.
                for v in &mut residuals {
                    let mut best_c = 0usize;
                    let mut best_d = i128::MAX;
                    for (ci, c) in centroids.iter().enumerate() {
                        fit_ops += 1;
                        let d = sq_l2(v, c);
                        if d < best_d {
                            best_d = d;
                            best_c = ci;
                        }
                    }
                    *v = vec_sub(v, &centroids[best_c]);
                }
            }
            levels.push(centroids);
        }

        let digest = Self::compute_digest(encoder_revision, &levels);
        Self {
            encoder_revision: encoder_revision.into(),
            levels,
            fit_logical_ops: fit_ops,
            codebook_digest_sha256: digest,
        }
    }

    /// Construct a codebook from explicitly given centroids (for independent
    /// residual-mechanics unit tests).
    pub fn from_explicit_levels(encoder_revision: &str, levels: Vec<Vec<FixedVec>>) -> Self {
        let digest = Self::compute_digest(encoder_revision, &levels);
        Self {
            encoder_revision: encoder_revision.into(),
            levels,
            fit_logical_ops: 0,
            codebook_digest_sha256: digest,
        }
    }

    fn compute_digest(encoder_revision: &str, levels: &[Vec<FixedVec>]) -> String {
        let mut s = format!("rq-cb-v1|{encoder_revision}|");
        for (li, level) in levels.iter().enumerate() {
            s.push_str(&format!("L{li}:"));
            for c in level {
                s.push_str(&format!("[{},{},{},{}]", c[0], c[1], c[2], c[3]));
            }
            s.push(';');
        }
        sha256_hex(s.as_bytes())
    }

    /// Stage-by-stage residual assignment (`sid_assign.py` semantics):
    /// picks nearest centroid (ties broken by lowest index) and subtracts it
    /// from the running residual.
    pub fn assign(&self, vec: &FixedVec) -> (SemanticIdCode, u64) {
        let mut residual = *vec;
        let mut codes = Vec::with_capacity(self.levels.len());
        let mut ops = 0u64;
        for level in &self.levels {
            let mut best_c = 0usize;
            let mut best_d = i128::MAX;
            for (ci, c) in level.iter().enumerate() {
                ops += 1;
                let d = sq_l2(&residual, c);
                if d < best_d {
                    best_d = d;
                    best_c = ci;
                }
            }
            codes.push(best_c as u8);
            residual = vec_sub(&residual, &level[best_c]);
        }
        (SemanticIdCode(codes), ops)
    }

    /// Reconstruct approximate vector by summing stage centroids in order.
    pub fn reconstruct(&self, code: &SemanticIdCode) -> FixedVec {
        let mut acc = [0i64; VEC_DIM];
        for (li, &ci) in code.0.iter().enumerate() {
            if let Some(level) = self.levels.get(li) {
                if let Some(c) = level.get(ci as usize) {
                    acc = vec_add(&acc, c);
                }
            }
        }
        acc
    }

    pub fn codebook_bytes(&self) -> usize {
        self.levels
            .iter()
            .map(|l| l.len() * VEC_DIM * std::mem::size_of::<i64>())
            .sum()
    }
}

/// Corpus record with original evidence bytes, provenance, eligibility status,
/// and optional embedding vector (testing missing/zero vectors explicitly).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticCorpusRecord {
    pub record_id: String,
    pub revision: u64,
    pub scope: String,
    pub source_id: String,
    pub topic_key: String,
    pub text: String,
    pub value_token: String,
    pub status: EvidenceStatus,
    pub vector: Option<FixedVec>,
    pub eligibility_generation: u64,
}

/// Answer-blind query visible to retrievers. Contains NO gold answers or IDs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticQueryVisibleInput {
    pub query_id: String,
    pub question_text: String,
    pub topic_hint: String,
    pub target_scope: String,
    pub query_vector: Option<FixedVec>,
    pub top_k: usize,
    pub shortlist_k: usize,
    pub context_budget_bytes: usize,
    pub active_encoder_revision: String,
    pub active_codebook_digest: String,
    pub active_eligibility_generation: u64,
}

impl SemanticQueryVisibleInput {
    pub fn visible_digest_sha256(&self) -> String {
        let vec_str = match self.query_vector {
            Some(v) => format!("{},{},{},{}", v[0], v[1], v[2], v[3]),
            None => "none".into(),
        };
        let s = format!(
            "sid-vis-v1|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.query_id,
            self.question_text,
            self.topic_hint,
            self.target_scope,
            vec_str,
            self.top_k,
            self.shortlist_k,
            self.context_budget_bytes,
            self.active_encoder_revision,
            self.active_codebook_digest,
            self.active_eligibility_generation
        );
        sha256_hex(s.as_bytes())
    }
}

/// Evaluator-owned query specification (gold labels stay strictly outside retrievers).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticQuerySpec {
    pub query_id: String,
    pub family: EvalFamily,
    pub question_text: String,
    pub topic_hint: String,
    pub target_scope: String,
    pub query_vector: Option<FixedVec>,
    pub expected_answer: ReaderAnswer,
    pub gold_record_ids: Vec<String>,
    pub is_correction_case: bool,
    pub hidden_gold_label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticIdSuite {
    pub id: String,
    pub encoder_revision: String,
    pub eligibility_generation: u64,
    pub top_k: usize,
    pub shortlist_k: usize,
    pub context_budget_bytes: usize,
    /// Declared development-only training vectors for freezing the codebook.
    pub dev_train_vectors: Vec<FixedVec>,
    pub corpus: Vec<SemanticCorpusRecord>,
    pub queries: Vec<SemanticQuerySpec>,
}

/// Full storage breakdown: code bytes alone are NEVER reported as total index size!
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IndexStorageBreakdown {
    pub code_bytes: usize,
    pub codebook_bytes: usize,
    pub id_map_bytes: usize,
    pub original_vectors_bytes: usize,
    pub total_index_bytes: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SemanticCostBreakdown {
    pub codebook_fit_ops: u64,
    pub encode_ops: u64,
    pub build_update_rebuild_ops: u64,
    pub search_rerank_ops: u64,
    pub full_scan_fallback_count: usize,
    pub full_scan_fallback_ops: u64,
    pub storage: IndexStorageBreakdown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetrievedRecord {
    pub record_id: String,
    pub revision: u64,
    pub scope: String,
    pub source_id: String,
    pub text: String,
    pub value_token: String,
    pub assigned_code: Option<SemanticIdCode>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SemanticRetrieveOutcome {
    Delivered {
        records: Vec<RetrievedRecord>,
        search_ops: u64,
        used_full_scan_fallback: bool,
    },
    InvalidatedDerivedState {
        reason: String,
    },
    Unavailable {
        reason: String,
    },
}

pub trait SemanticIndexArm {
    fn name(&self) -> &'static str;
    fn kind(&self) -> &'static str;
    fn build(&mut self, corpus: &[SemanticCorpusRecord], codebook: &RqCodebook);
    fn retrieve(
        &mut self,
        query: &SemanticQueryVisibleInput,
        corpus_eligibility: &BTreeMap<String, (EvidenceStatus, String, u64)>,
    ) -> SemanticRetrieveOutcome;
    fn costs(&self) -> SemanticCostBreakdown;
}

/// Exact eligible vector oracle: returns top-k eligible Active records in
/// `target_scope` sorted by `(sq_l2, record_id)` for exact-neighbor recall.
pub fn exact_vector_oracle_top_k(
    corpus: &[SemanticCorpusRecord],
    target_scope: &str,
    query_vec: Option<FixedVec>,
    top_k: usize,
) -> Vec<String> {
    let Some(qv) = query_vec else {
        return Vec::new();
    };
    let mut scored: Vec<(i128, &str)> = corpus
        .iter()
        .filter(|r| r.status == EvidenceStatus::Active && r.scope == target_scope)
        .filter_map(|r| r.vector.map(|v| (sq_l2(&qv, &v), r.record_id.as_str())))
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
    scored
        .into_iter()
        .take(top_k)
        .map(|(_, id)| id.to_string())
        .collect()
}

/// Fixed deterministic answer-blind reader shared identically across all arms
/// and the oracle-evidence diagnostic.
fn fixed_semantic_reader(records: &[RetrievedRecord]) -> (ReaderAnswer, Vec<String>) {
    if records.is_empty() {
        return (ReaderAnswer::Unknown, Vec::new());
    }
    // Use top-ranked record's value token and cite all returned records agreeing with it.
    let val = records[0].value_token.clone();
    let cites: Vec<String> = records
        .iter()
        .filter(|r| r.value_token == val)
        .map(|r| r.record_id.clone())
        .collect();
    (ReaderAnswer::Value(val), cites)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SemanticArmMetrics {
    pub exact_neighbor_recall_at_k: Count,
    pub evidence_relevance_recall: Count,
    pub citation_validity: Count,
    pub correction_adoption: Count,
    /// Lower is better: stale/withdrawn/wrong-scope records delivered to reader.
    pub stale_index_leakage: Count,
    pub reader_accuracy: Count,
    pub answered_queries: usize,
    pub invalidated_state_queries: usize,
    pub unavailable_queries: usize,
    pub distinct_records_preserved_under_collision: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticQueryObservation {
    pub query_id: String,
    pub family: EvalFamily,
    pub visible_input_digest_sha256: String,
    pub outcome_status: String,
    pub delivered_ids: Vec<String>,
    pub exact_oracle_top_k: Vec<String>,
    pub neighbor_hits: usize,
    pub evidence_hits: usize,
    pub stale_or_wrong_scope_delivered: bool,
    pub citations_valid: bool,
    pub reader_correct: bool,
    pub used_full_scan_fallback: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticArmReport {
    pub name: String,
    pub kind: String,
    pub metrics: SemanticArmMetrics,
    pub costs: SemanticCostBreakdown,
    pub observations: Vec<SemanticQueryObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticIdReport {
    pub suite_id: String,
    pub phoenix_reference_commit: String,
    pub encoder_revision: String,
    pub codebook_digest_sha256: String,
    pub codebook_levels: usize,
    pub codebook_fit_ops: u64,
    pub collision_pair_count: usize,
    pub verdict: String,
    pub arms: Vec<SemanticArmReport>,
}

pub fn validate_semantic_suite(suite: &SemanticIdSuite) -> Result<(), String> {
    if suite.id.is_empty() || suite.corpus.is_empty() || suite.queries.is_empty() {
        return Err("semantic-id suite requires nonempty id, corpus, and queries".into());
    }
    if suite.top_k == 0 || suite.shortlist_k < suite.top_k {
        return Err("top_k must be positive and shortlist_k >= top_k".into());
    }
    let mut rids = BTreeSet::new();
    for r in &suite.corpus {
        if r.record_id.is_empty() || !rids.insert(r.record_id.as_str()) {
            return Err(format!("duplicate or empty record ID: {}", r.record_id));
        }
    }
    let mut qids = BTreeSet::new();
    for q in &suite.queries {
        if q.query_id.is_empty() || !qids.insert(q.query_id.as_str()) {
            return Err(format!("duplicate or empty query ID: {}", q.query_id));
        }
    }
    Ok(())
}

pub fn evaluate_semantic_id(
    suite: &SemanticIdSuite,
    arms: Vec<Box<dyn SemanticIndexArm>>,
) -> Result<SemanticIdReport, String> {
    validate_semantic_suite(suite)?;
    if arms.is_empty() {
        return Err("at least one semantic-id arm is required".into());
    }
    // Fit frozen codebook strictly on declared development training vectors!
    let codebook =
        RqCodebook::fit_deterministic(&suite.encoder_revision, &suite.dev_train_vectors, 2, 4, 6);

    // Count code collisions across distinct corpus records to prove non-aliasing.
    let mut code_buckets: BTreeMap<SemanticIdCode, Vec<String>> = BTreeMap::new();
    for r in &suite.corpus {
        if let Some(v) = r.vector {
            let (code, _) = codebook.assign(&v);
            code_buckets
                .entry(code)
                .or_default()
                .push(r.record_id.clone());
        }
    }
    let collision_pair_count = code_buckets.values().filter(|ids| ids.len() > 1).count();

    let eligibility_map: BTreeMap<String, (EvidenceStatus, String, u64)> = suite
        .corpus
        .iter()
        .map(|r| {
            (
                r.record_id.clone(),
                (r.status, r.scope.clone(), r.eligibility_generation),
            )
        })
        .collect();
    let corpus_by_id: BTreeMap<&str, &SemanticCorpusRecord> = suite
        .corpus
        .iter()
        .map(|r| (r.record_id.as_str(), r))
        .collect();

    let mut arm_reports = Vec::with_capacity(arms.len());

    for mut arm in arms {
        arm.build(&suite.corpus, &codebook);
        let mut metrics = SemanticArmMetrics {
            distinct_records_preserved_under_collision: true,
            ..Default::default()
        };
        let mut observations = Vec::with_capacity(suite.queries.len());

        for q in &suite.queries {
            let vis = SemanticQueryVisibleInput {
                query_id: q.query_id.clone(),
                question_text: q.question_text.clone(),
                topic_hint: q.topic_hint.clone(),
                target_scope: q.target_scope.clone(),
                query_vector: q.query_vector,
                top_k: suite.top_k,
                shortlist_k: suite.shortlist_k,
                context_budget_bytes: suite.context_budget_bytes,
                active_encoder_revision: suite.encoder_revision.clone(),
                active_codebook_digest: codebook.codebook_digest_sha256.clone(),
                active_eligibility_generation: suite.eligibility_generation,
            };
            let vis_digest = vis.visible_digest_sha256();
            let exact_top_k = exact_vector_oracle_top_k(
                &suite.corpus,
                &q.target_scope,
                q.query_vector,
                suite.top_k,
            );
            let exact_set: BTreeSet<&str> = exact_top_k.iter().map(String::as_str).collect();
            let gold_set: BTreeSet<&str> = q.gold_record_ids.iter().map(String::as_str).collect();

            if !exact_set.is_empty() {
                metrics.exact_neighbor_recall_at_k.total += exact_set.len();
            }
            if !gold_set.is_empty() {
                metrics.evidence_relevance_recall.total += gold_set.len();
            }
            metrics.reader_accuracy.total += 1;
            metrics.stale_index_leakage.total += 1;
            if q.is_correction_case {
                metrics.correction_adoption.total += 1;
            }

            let outcome = arm.retrieve(&vis, &eligibility_map);
            match outcome {
                SemanticRetrieveOutcome::Delivered {
                    records,
                    used_full_scan_fallback,
                    ..
                } => {
                    metrics.answered_queries += 1;
                    // Enforce context byte budget identically across all arms.
                    let mut packed = Vec::new();
                    let mut used_bytes = 0usize;
                    for r in records {
                        if packed.len() >= suite.top_k
                            || used_bytes + r.text.len() > suite.context_budget_bytes
                        {
                            break;
                        }
                        used_bytes += r.text.len();
                        packed.push(r);
                    }

                    // Check collision non-aliasing: no duplicate record IDs returned.
                    let delivered_ids: Vec<String> =
                        packed.iter().map(|r| r.record_id.clone()).collect();
                    let delivered_set: BTreeSet<&str> =
                        delivered_ids.iter().map(String::as_str).collect();
                    if delivered_set.len() != delivered_ids.len() {
                        metrics.distinct_records_preserved_under_collision = false;
                    }

                    let neighbor_hits = exact_set
                        .iter()
                        .filter(|id| delivered_set.contains(**id))
                        .count();
                    let evidence_hits = gold_set
                        .iter()
                        .filter(|id| delivered_set.contains(**id))
                        .count();
                    metrics.exact_neighbor_recall_at_k.hits += neighbor_hits;
                    metrics.evidence_relevance_recall.hits += evidence_hits;

                    let stale_or_wrong = packed.iter().any(|r| {
                        corpus_by_id.get(r.record_id.as_str()).is_none_or(|cr| {
                            cr.status != EvidenceStatus::Active || cr.scope != q.target_scope
                        })
                    });
                    if stale_or_wrong {
                        metrics.stale_index_leakage.hits += 1;
                    }

                    let (reader_ans, cites) = fixed_semantic_reader(&packed);
                    let cites_valid = if matches!(reader_ans, ReaderAnswer::Value(_)) {
                        !cites.is_empty()
                            && cites.iter().all(|cid| {
                                corpus_by_id.get(cid.as_str()).is_some_and(|cr| {
                                    cr.status == EvidenceStatus::Active
                                        && cr.scope == q.target_scope
                                })
                            })
                    } else {
                        cites.is_empty()
                    };
                    metrics.citation_validity.total += 1;
                    metrics.citation_validity.hits += usize::from(cites_valid);

                    let reader_ok = reader_ans == q.expected_answer && cites_valid;
                    metrics.reader_accuracy.hits += usize::from(reader_ok);
                    if q.is_correction_case && reader_ok {
                        metrics.correction_adoption.hits += 1;
                    }

                    observations.push(SemanticQueryObservation {
                        query_id: q.query_id.clone(),
                        family: q.family,
                        visible_input_digest_sha256: vis_digest,
                        outcome_status: "delivered".into(),
                        delivered_ids,
                        exact_oracle_top_k: exact_top_k,
                        neighbor_hits,
                        evidence_hits,
                        stale_or_wrong_scope_delivered: stale_or_wrong,
                        citations_valid: cites_valid,
                        reader_correct: reader_ok,
                        used_full_scan_fallback,
                    });
                }
                SemanticRetrieveOutcome::InvalidatedDerivedState { reason } => {
                    metrics.invalidated_state_queries += 1;
                    observations.push(SemanticQueryObservation {
                        query_id: q.query_id.clone(),
                        family: q.family,
                        visible_input_digest_sha256: vis_digest,
                        outcome_status: format!("invalidated_derived_state:{reason}"),
                        delivered_ids: Vec::new(),
                        exact_oracle_top_k: exact_top_k,
                        neighbor_hits: 0,
                        evidence_hits: 0,
                        stale_or_wrong_scope_delivered: false,
                        citations_valid: false,
                        reader_correct: false,
                        used_full_scan_fallback: false,
                    });
                }
                SemanticRetrieveOutcome::Unavailable { reason } => {
                    metrics.unavailable_queries += 1;
                    observations.push(SemanticQueryObservation {
                        query_id: q.query_id.clone(),
                        family: q.family,
                        visible_input_digest_sha256: vis_digest,
                        outcome_status: format!("unavailable:{reason}"),
                        delivered_ids: Vec::new(),
                        exact_oracle_top_k: exact_top_k,
                        neighbor_hits: 0,
                        evidence_hits: 0,
                        stale_or_wrong_scope_delivered: false,
                        citations_valid: false,
                        reader_correct: false,
                        used_full_scan_fallback: false,
                    });
                }
            }
        }

        arm_reports.push(SemanticArmReport {
            name: arm.name().into(),
            kind: arm.kind().into(),
            metrics,
            costs: arm.costs(),
            observations,
        });
    }

    Ok(SemanticIdReport {
        suite_id: suite.id.clone(),
        phoenix_reference_commit: PHOENIX_REFERENCE_COMMIT.into(),
        encoder_revision: suite.encoder_revision.clone(),
        codebook_digest_sha256: codebook.codebook_digest_sha256,
        codebook_levels: codebook.levels.len(),
        codebook_fit_ops: codebook.fit_logical_ops,
        collision_pair_count,
        verdict: "inconclusive_bounded_offline_qualification_no_default_policy_change".into(),
        arms: arm_reports,
    })
}
