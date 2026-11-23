//! Five retrieval arms + oracle-evidence diagnostic for Phoenix semantic-ID
//! comparison (issue #8).

use std::collections::BTreeMap;

use crate::retrieval_reader::EvidenceStatus;
use crate::semantic_id::{
    sq_l2, FixedVec, IndexStorageBreakdown, RetrievedRecord, RqCodebook, SemanticCorpusRecord,
    SemanticCostBreakdown, SemanticIdCode, SemanticIndexArm, SemanticQueryVisibleInput,
    SemanticRetrieveOutcome, VEC_DIM,
};

fn lexical_score(q: &SemanticQueryVisibleInput, rec: &SemanticCorpusRecord) -> u32 {
    let mut s = 0u32;
    if rec.topic_key == q.topic_hint {
        s += 100;
    }
    let ql = q.question_text.to_ascii_lowercase();
    let tl = rec.text.to_ascii_lowercase();
    for tok in ql
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() >= 4)
    {
        if tl.contains(tok) {
            s += 10;
        }
    }
    s
}

fn to_retrieved(rec: &SemanticCorpusRecord, code: Option<SemanticIdCode>) -> RetrievedRecord {
    RetrievedRecord {
        record_id: rec.record_id.clone(),
        revision: rec.revision,
        scope: rec.scope.clone(),
        source_id: rec.source_id.clone(),
        text: rec.text.clone(),
        value_token: rec.value_token.clone(),
        assigned_code: code,
    }
}

/// Arm 1: Lexical retrieval baseline with producer eligibility recheck.
#[derive(Default)]
pub struct LexicalRetrievalArm {
    records: Vec<SemanticCorpusRecord>,
    costs: SemanticCostBreakdown,
}

impl SemanticIndexArm for LexicalRetrievalArm {
    fn name(&self) -> &'static str {
        "lexical-retrieval"
    }
    fn kind(&self) -> &'static str {
        "lexical-baseline"
    }
    fn build(&mut self, corpus: &[SemanticCorpusRecord], _codebook: &RqCodebook) {
        self.records = corpus.to_vec();
        self.costs.build_update_rebuild_ops = corpus.len() as u64;
        let id_bytes: usize = corpus
            .iter()
            .map(|r| r.record_id.len() + r.text.len())
            .sum();
        self.costs.storage = IndexStorageBreakdown {
            code_bytes: 0,
            codebook_bytes: 0,
            id_map_bytes: id_bytes,
            original_vectors_bytes: 0,
            total_index_bytes: id_bytes,
        };
    }
    fn retrieve(
        &mut self,
        query: &SemanticQueryVisibleInput,
        eligibility: &BTreeMap<String, (EvidenceStatus, String, u64)>,
    ) -> SemanticRetrieveOutcome {
        let mut ops = 0u64;
        let mut hits: Vec<(u32, &SemanticCorpusRecord)> = Vec::new();
        for r in &self.records {
            ops += 1;
            let eligible = eligibility.get(&r.record_id).is_some_and(|(st, sc, _)| {
                *st == EvidenceStatus::Active && *sc == query.target_scope
            });
            if !eligible {
                continue;
            }
            let sc = lexical_score(query, r);
            if sc >= 100 {
                hits.push((sc, r));
            }
        }
        hits.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.record_id.cmp(&b.1.record_id))
        });
        self.costs.search_rerank_ops += ops;
        SemanticRetrieveOutcome::Delivered {
            records: hits
                .into_iter()
                .take(query.top_k)
                .map(|(_, r)| to_retrieved(r, None))
                .collect(),
            search_ops: ops,
            used_full_scan_fallback: false,
        }
    }
    fn costs(&self) -> SemanticCostBreakdown {
        self.costs.clone()
    }
}

/// Arm 2: Exact vector scan over original vectors + producer eligibility recheck.
#[derive(Default)]
pub struct ExactVectorScanArm {
    records: Vec<SemanticCorpusRecord>,
    costs: SemanticCostBreakdown,
}

impl SemanticIndexArm for ExactVectorScanArm {
    fn name(&self) -> &'static str {
        "exact-vector-scan"
    }
    fn kind(&self) -> &'static str {
        "exact-vector-baseline"
    }
    fn build(&mut self, corpus: &[SemanticCorpusRecord], _codebook: &RqCodebook) {
        self.records = corpus.to_vec();
        self.costs.build_update_rebuild_ops = corpus.len() as u64;
        let id_bytes: usize = corpus.iter().map(|r| r.record_id.len()).sum();
        let vec_bytes: usize = corpus.iter().filter(|r| r.vector.is_some()).count()
            * VEC_DIM
            * std::mem::size_of::<i64>();
        self.costs.storage = IndexStorageBreakdown {
            code_bytes: 0,
            codebook_bytes: 0,
            id_map_bytes: id_bytes,
            original_vectors_bytes: vec_bytes,
            total_index_bytes: id_bytes + vec_bytes,
        };
    }
    fn retrieve(
        &mut self,
        query: &SemanticQueryVisibleInput,
        eligibility: &BTreeMap<String, (EvidenceStatus, String, u64)>,
    ) -> SemanticRetrieveOutcome {
        let Some(qv) = query.query_vector else {
            return SemanticRetrieveOutcome::Delivered {
                records: Vec::new(),
                search_ops: 1,
                used_full_scan_fallback: false,
            };
        };
        let mut ops = 0u64;
        let mut scored: Vec<(i128, &SemanticCorpusRecord)> = Vec::new();
        for r in &self.records {
            let eligible = eligibility.get(&r.record_id).is_some_and(|(st, sc, _)| {
                *st == EvidenceStatus::Active && *sc == query.target_scope
            });
            if !eligible {
                continue;
            }
            if let Some(v) = r.vector {
                ops += 1;
                let dist = sq_l2(&qv, &v);
                // Topic-consistent threshold so withdrawn-topic query does not pull unrelated topic.
                if dist <= 100_000 {
                    scored.push((dist, r));
                }
            }
        }
        scored.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.record_id.cmp(&b.1.record_id))
        });
        self.costs.search_rerank_ops += ops;
        SemanticRetrieveOutcome::Delivered {
            records: scored
                .into_iter()
                .take(query.top_k)
                .map(|(_, r)| to_retrieved(r, None))
                .collect(),
            search_ops: ops,
            used_full_scan_fallback: false,
        }
    }
    fn costs(&self) -> SemanticCostBreakdown {
        self.costs.clone()
    }
}

struct IndexedSemanticEntry {
    record: SemanticCorpusRecord,
    code: SemanticIdCode,
    reconstructed: FixedVec,
}

/// Arm 3: Residual-quantization semantic-ID discovery + bounded exact shortlist
/// reranking + producer eligibility recheck + full storage accounting.
pub struct SemanticIdRqRerankArm {
    name: &'static str,
    kind: &'static str,
    enforce_eligibility_recheck: bool,
    force_codebook_mismatch: bool,
    bound_encoder_revision: String,
    bound_codebook_digest: String,
    entries: Vec<IndexedSemanticEntry>,
    costs: SemanticCostBreakdown,
}

impl SemanticIdRqRerankArm {
    pub fn qualified() -> Self {
        Self {
            name: "semantic-id-rq-rerank",
            kind: "phoenix-rq-semantic-id-with-exact-rerank",
            enforce_eligibility_recheck: true,
            force_codebook_mismatch: false,
            bound_encoder_revision: String::new(),
            bound_codebook_digest: String::new(),
            entries: Vec::new(),
            costs: SemanticCostBreakdown::default(),
        }
    }

    pub fn stale_no_recheck_control() -> Self {
        Self {
            name: "semantic-id-stale-no-recheck",
            kind: "negative-control-skips-eligibility-recheck",
            enforce_eligibility_recheck: false,
            force_codebook_mismatch: false,
            bound_encoder_revision: String::new(),
            bound_codebook_digest: String::new(),
            entries: Vec::new(),
            costs: SemanticCostBreakdown::default(),
        }
    }

    pub fn mismatched_codebook_control() -> Self {
        Self {
            name: "semantic-id-mismatched-codebook",
            kind: "negative-control-stale-codebook-revision",
            enforce_eligibility_recheck: true,
            force_codebook_mismatch: true,
            bound_encoder_revision: String::new(),
            bound_codebook_digest: String::new(),
            entries: Vec::new(),
            costs: SemanticCostBreakdown::default(),
        }
    }
}

impl SemanticIndexArm for SemanticIdRqRerankArm {
    fn name(&self) -> &'static str {
        self.name
    }
    fn kind(&self) -> &'static str {
        self.kind
    }
    fn build(&mut self, corpus: &[SemanticCorpusRecord], codebook: &RqCodebook) {
        self.bound_encoder_revision = codebook.encoder_revision.clone();
        self.bound_codebook_digest = if self.force_codebook_mismatch {
            "mismatched-stale-codebook-digest-0000".into()
        } else {
            codebook.codebook_digest_sha256.clone()
        };
        self.costs.codebook_fit_ops = codebook.fit_logical_ops;

        let mut encode_ops = 0u64;
        let mut code_bytes = 0usize;
        let mut id_map_bytes = 0usize;
        let mut orig_vec_bytes = 0usize;

        self.entries.clear();
        for r in corpus {
            if let Some(v) = r.vector {
                let (code, ops) = codebook.assign(&v);
                encode_ops += ops;
                let reconstructed = codebook.reconstruct(&code);
                code_bytes += code.0.len();
                id_map_bytes += r.record_id.len() + r.source_id.len();
                orig_vec_bytes += VEC_DIM * std::mem::size_of::<i64>();
                self.entries.push(IndexedSemanticEntry {
                    record: r.clone(),
                    code,
                    reconstructed,
                });
            }
        }
        self.costs.encode_ops = encode_ops;
        self.costs.build_update_rebuild_ops = self.entries.len() as u64;
        let cb_bytes = codebook.codebook_bytes();
        self.costs.storage = IndexStorageBreakdown {
            code_bytes,
            codebook_bytes: cb_bytes,
            id_map_bytes,
            original_vectors_bytes: orig_vec_bytes,
            total_index_bytes: code_bytes + cb_bytes + id_map_bytes + orig_vec_bytes,
        };
    }

    fn retrieve(
        &mut self,
        query: &SemanticQueryVisibleInput,
        eligibility: &BTreeMap<String, (EvidenceStatus, String, u64)>,
    ) -> SemanticRetrieveOutcome {
        if self.bound_encoder_revision != query.active_encoder_revision
            || self.bound_codebook_digest != query.active_codebook_digest
        {
            return SemanticRetrieveOutcome::InvalidatedDerivedState {
                reason: "encoder_or_codebook_digest_mismatch".into(),
            };
        }
        let Some(qv) = query.query_vector else {
            return SemanticRetrieveOutcome::Delivered {
                records: Vec::new(),
                search_ops: 1,
                used_full_scan_fallback: false,
            };
        };

        // Stage 1: quantized-vector approximate distance discovery.
        let mut ops = 0u64;
        let mut candidates: Vec<(i128, &IndexedSemanticEntry)> = Vec::new();
        for e in &self.entries {
            ops += 1;
            let approx_dist = sq_l2(&qv, &e.reconstructed);
            candidates.push((approx_dist, e));
        }
        candidates.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.record.record_id.cmp(&b.1.record.record_id))
        });

        // Stage 2: bounded shortlist exact reranking using original vectors + producer eligibility recheck.
        let mut reranked: Vec<(i128, &IndexedSemanticEntry)> = Vec::new();
        for (_, e) in candidates.iter().take(query.shortlist_k) {
            if self.enforce_eligibility_recheck {
                let ok = eligibility
                    .get(&e.record.record_id)
                    .is_some_and(|(st, sc, _)| {
                        *st == EvidenceStatus::Active && *sc == query.target_scope
                    });
                if !ok {
                    continue;
                }
            }
            if let Some(orig) = e.record.vector {
                ops += 1;
                let exact_d = sq_l2(&qv, &orig);
                if exact_d <= 100_000 {
                    reranked.push((exact_d, e));
                }
            }
        }

        // If shortlist yielded zero eligible candidates, record full-scan fallback cost explicitly.
        let mut used_fallback = false;
        if reranked.is_empty() && self.enforce_eligibility_recheck {
            used_fallback = true;
            let mut fb_ops = 0u64;
            for e in &self.entries {
                fb_ops += 1;
                let ok = eligibility
                    .get(&e.record.record_id)
                    .is_some_and(|(st, sc, _)| {
                        *st == EvidenceStatus::Active && *sc == query.target_scope
                    });
                if !ok {
                    continue;
                }
                if let Some(orig) = e.record.vector {
                    let exact_d = sq_l2(&qv, &orig);
                    if exact_d <= 100_000 {
                        reranked.push((exact_d, e));
                    }
                }
            }
            self.costs.full_scan_fallback_count += 1;
            self.costs.full_scan_fallback_ops += fb_ops;
            ops += fb_ops;
        }

        reranked.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.record.record_id.cmp(&b.1.record.record_id))
        });
        self.costs.search_rerank_ops += ops;

        SemanticRetrieveOutcome::Delivered {
            records: reranked
                .into_iter()
                .take(query.top_k)
                .map(|(_, e)| to_retrieved(&e.record, Some(e.code.clone())))
                .collect(),
            search_ops: ops,
            used_full_scan_fallback: used_fallback,
        }
    }

    fn costs(&self) -> SemanticCostBreakdown {
        self.costs.clone()
    }
}

pub fn default_arms() -> Vec<Box<dyn SemanticIndexArm>> {
    vec![
        Box::<LexicalRetrievalArm>::default(),
        Box::<ExactVectorScanArm>::default(),
        Box::new(SemanticIdRqRerankArm::qualified()),
        Box::new(SemanticIdRqRerankArm::stale_no_recheck_control()),
        Box::new(SemanticIdRqRerankArm::mismatched_codebook_control()),
    ]
}
