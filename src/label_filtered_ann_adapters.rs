//! Five arms for DYLAN label-filtered ANN comparison (issue #10):
//! 1. `exact-f64-cosine`
//! 2. `exact-f32-norm-sq-l2`
//! 3. `filtered-hnsw-baseline`
//! 4. `dylan-label-filtered-ann` (bounded deterministic algorithmic harness)
//! 5. `unavailable-upstream-dylan-binary` (explicitly Unavailable C++ binary)

use std::collections::{BTreeMap, BTreeSet};

use crate::label_filtered_ann::{
    f32_norm_sq_l2, f32_normalized, f64_cosine_sim, AnnChunk, AnnIndexStats, AnnQueryVisibleInput,
    AnnSearchOutcome, ChurnMutation, EmptySemantics, LabelFilteredAnnArm, LabelFrequencyMap,
    LabelPredicate, RetrievedChunkHit, ANN_VEC_DIM,
};

fn compute_tombstone_ratio_bp(tombstones: usize, total: usize) -> u32 {
    if total == 0 {
        0
    } else {
        ((tombstones as u64 * 10_000) / (total as u64)) as u32
    }
}

/// Arm 1: Exact f64 cosine scan over live filtered chunks.
#[derive(Default)]
pub struct ExactF64CosineArm {
    chunks: BTreeMap<String, AnnChunk>,
    stats: AnnIndexStats,
}

impl LabelFilteredAnnArm for ExactF64CosineArm {
    fn name(&self) -> &'static str {
        "exact-f64-cosine"
    }
    fn kind(&self) -> &'static str {
        "exact-f64-cosine-oracle-baseline"
    }
    fn is_approximate(&self) -> bool {
        false
    }
    fn build(&mut self, initial_chunks: &[AnnChunk]) {
        self.chunks.clear();
        for c in initial_chunks {
            self.chunks.insert(c.chunk_id.clone(), c.clone());
        }
        self.stats = AnnIndexStats {
            build_ops: initial_chunks.len() as u64,
            update_ops: 0,
            rebuild_ops: 0,
            live_chunks: self.chunks.len(),
            tombstone_count: 0,
            tombstone_ratio_bp: 0,
            estimated_memory_bytes: self.chunks.len() * (ANN_VEC_DIM * 8 + 48),
            serial_query_access_only: false,
            label_map: LabelFrequencyMap::build_frequency_ordered(initial_chunks),
        };
    }
    fn apply_churn(&mut self, mutations: &[ChurnMutation]) {
        for m in mutations {
            self.stats.update_ops += 1;
            match m {
                ChurnMutation::DeleteChunk { chunk_id } => {
                    self.chunks.remove(chunk_id);
                }
                ChurnMutation::InsertChunk(c) => {
                    for l in &c.labels {
                        self.stats.label_map.register_post_build_label(l);
                    }
                    self.chunks.insert(c.chunk_id.clone(), c.clone());
                }
            }
        }
        self.stats.live_chunks = self.chunks.len();
        self.stats.estimated_memory_bytes = self.chunks.len() * (ANN_VEC_DIM * 8 + 48);
    }
    fn search(&mut self, query: &AnnQueryVisibleInput) -> AnnSearchOutcome {
        let mut ops = 0u64;
        let mut scored: Vec<(f64, &AnnChunk)> = Vec::new();
        for c in self.chunks.values() {
            ops += 1;
            if c.scope == query.target_scope && query.predicate.matches(&c.labels) {
                let sim = f64_cosine_sim(&query.query_vector, &c.vector);
                scored.push((sim, c));
            }
        }
        scored.sort_by(|a, b| {
            b.0.total_cmp(&a.0)
                .then_with(|| a.1.chunk_id.cmp(&b.1.chunk_id))
        });
        let hits: Vec<RetrievedChunkHit> = scored
            .into_iter()
            .take(query.top_k)
            .map(|(sim, c)| RetrievedChunkHit {
                chunk_id: c.chunk_id.clone(),
                doc_id: c.doc_id.clone(),
                score_micro: (sim * 1_000_000.0).round() as i64,
            })
            .collect();
        let empty_semantics = if hits.is_empty() {
            EmptySemantics::ExactExhaustiveEmpty
        } else {
            EmptySemantics::NonEmpty
        };
        AnnSearchOutcome::Results {
            chunks: hits,
            empty_semantics,
            distance_eval_ops: ops,
        }
    }
    fn stats(&self) -> AnnIndexStats {
        self.stats.clone()
    }
}

/// Arm 2: Exact f32 normalized squared-L2 scan (isolates precision conversion from ANN).
#[derive(Default)]
pub struct ExactF32NormSqL2Arm {
    chunks: BTreeMap<String, (AnnChunk, [f32; ANN_VEC_DIM])>,
    stats: AnnIndexStats,
}

impl LabelFilteredAnnArm for ExactF32NormSqL2Arm {
    fn name(&self) -> &'static str {
        "exact-f32-norm-sq-l2"
    }
    fn kind(&self) -> &'static str {
        "exact-f32-precision-conversion-control"
    }
    fn is_approximate(&self) -> bool {
        false
    }
    fn build(&mut self, initial_chunks: &[AnnChunk]) {
        self.chunks.clear();
        for c in initial_chunks {
            let norm = f32_normalized(&c.vector);
            self.chunks.insert(c.chunk_id.clone(), (c.clone(), norm));
        }
        self.stats = AnnIndexStats {
            build_ops: (initial_chunks.len() * 2) as u64,
            update_ops: 0,
            rebuild_ops: 0,
            live_chunks: self.chunks.len(),
            tombstone_count: 0,
            tombstone_ratio_bp: 0,
            estimated_memory_bytes: self.chunks.len() * (ANN_VEC_DIM * 4 + 48),
            serial_query_access_only: false,
            label_map: LabelFrequencyMap::build_frequency_ordered(initial_chunks),
        };
    }
    fn apply_churn(&mut self, mutations: &[ChurnMutation]) {
        for m in mutations {
            self.stats.update_ops += 2;
            match m {
                ChurnMutation::DeleteChunk { chunk_id } => {
                    self.chunks.remove(chunk_id);
                }
                ChurnMutation::InsertChunk(c) => {
                    for l in &c.labels {
                        self.stats.label_map.register_post_build_label(l);
                    }
                    let norm = f32_normalized(&c.vector);
                    self.chunks.insert(c.chunk_id.clone(), (c.clone(), norm));
                }
            }
        }
        self.stats.live_chunks = self.chunks.len();
        self.stats.estimated_memory_bytes = self.chunks.len() * (ANN_VEC_DIM * 4 + 48);
    }
    fn search(&mut self, query: &AnnQueryVisibleInput) -> AnnSearchOutcome {
        let qf = f32_normalized(&query.query_vector);
        let mut ops = 0u64;
        let mut scored: Vec<(f32, &AnnChunk)> = Vec::new();
        for (c, v32) in self.chunks.values() {
            ops += 1;
            if c.scope == query.target_scope && query.predicate.matches(&c.labels) {
                let d = f32_norm_sq_l2(&qf, v32);
                scored.push((d, c));
            }
        }
        scored.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then_with(|| a.1.chunk_id.cmp(&b.1.chunk_id))
        });
        let hits: Vec<RetrievedChunkHit> = scored
            .into_iter()
            .take(query.top_k)
            .map(|(dist, c)| {
                // Convert normalized sq-L2 back to cosine = 1 - d/2 for uniform score_micro.
                let cos = 1.0f64 - f64::from(dist) / 2.0;
                RetrievedChunkHit {
                    chunk_id: c.chunk_id.clone(),
                    doc_id: c.doc_id.clone(),
                    score_micro: (cos * 1_000_000.0).round() as i64,
                }
            })
            .collect();
        let empty_semantics = if hits.is_empty() {
            EmptySemantics::ExactExhaustiveEmpty
        } else {
            EmptySemantics::NonEmpty
        };
        AnnSearchOutcome::Results {
            chunks: hits,
            empty_semantics,
            distance_eval_ops: ops,
        }
    }
    fn stats(&self) -> AnnIndexStats {
        self.stats.clone()
    }
}

/// Arm 3: Bounded deterministic filtered-HNSW baseline (post-filtered candidate
/// expansion capped at `ef_search = 18` hops; exhibits recall drop on selective filters
/// and accumulates tombstones on deletes).
pub struct FilteredHnswBaselineArm {
    ef_search: usize,
    nodes: Vec<(AnnChunk, [f32; ANN_VEC_DIM], bool)>, // (chunk, norm_vec, deleted_tombstone)
    stats: AnnIndexStats,
}

impl FilteredHnswBaselineArm {
    pub fn new(ef_search: usize) -> Self {
        Self {
            ef_search,
            nodes: Vec::new(),
            stats: AnnIndexStats::default(),
        }
    }
}

impl LabelFilteredAnnArm for FilteredHnswBaselineArm {
    fn name(&self) -> &'static str {
        "filtered-hnsw-baseline"
    }
    fn kind(&self) -> &'static str {
        "bounded-filtered-hnsw-ann"
    }
    fn is_approximate(&self) -> bool {
        true
    }
    fn build(&mut self, initial_chunks: &[AnnChunk]) {
        self.nodes = initial_chunks
            .iter()
            .map(|c| (c.clone(), f32_normalized(&c.vector), false))
            .collect();
        self.stats = AnnIndexStats {
            build_ops: (initial_chunks.len() * 6) as u64,
            update_ops: 0,
            rebuild_ops: 0,
            live_chunks: initial_chunks.len(),
            tombstone_count: 0,
            tombstone_ratio_bp: 0,
            // Graph adjacency overhead (~64B per node) + f32 vector
            estimated_memory_bytes: self.nodes.len() * (ANN_VEC_DIM * 4 + 112),
            serial_query_access_only: false,
            label_map: LabelFrequencyMap::build_frequency_ordered(initial_chunks),
        };
    }
    fn apply_churn(&mut self, mutations: &[ChurnMutation]) {
        for m in mutations {
            self.stats.update_ops += 5;
            match m {
                ChurnMutation::DeleteChunk { chunk_id } => {
                    for (c, _, del) in &mut self.nodes {
                        if c.chunk_id == *chunk_id && !*del {
                            *del = true;
                            self.stats.tombstone_count += 1;
                            self.stats.live_chunks = self.stats.live_chunks.saturating_sub(1);
                        }
                    }
                }
                ChurnMutation::InsertChunk(c) => {
                    for l in &c.labels {
                        self.stats.label_map.register_post_build_label(l);
                    }
                    self.nodes
                        .push((c.clone(), f32_normalized(&c.vector), false));
                    self.stats.live_chunks += 1;
                }
            }
        }
        self.stats.tombstone_ratio_bp =
            compute_tombstone_ratio_bp(self.stats.tombstone_count, self.nodes.len());
        self.stats.estimated_memory_bytes = self.nodes.len() * (ANN_VEC_DIM * 4 + 112);
    }
    fn search(&mut self, query: &AnnQueryVisibleInput) -> AnnSearchOutcome {
        // Bounded HNSW exploration: inspects at most `ef_search` closest unfiltered
        // graph nodes in f32 space, then applies label predicate (classic post-filter
        // selectivity degradation on selective predicates!).
        let qf = f32_normalized(&query.query_vector);
        let mut unfiltered: Vec<(f32, &AnnChunk, bool)> = self
            .nodes
            .iter()
            .map(|(c, v32, del)| (f32_norm_sq_l2(&qf, v32), c, *del))
            .collect();
        unfiltered.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then_with(|| a.1.chunk_id.cmp(&b.1.chunk_id))
        });

        let visited = self.ef_search.min(unfiltered.len());
        let mut hits: Vec<RetrievedChunkHit> = Vec::new();
        for (dist, c, del) in unfiltered.into_iter().take(visited) {
            if !del && c.scope == query.target_scope && query.predicate.matches(&c.labels) {
                let cos = 1.0f64 - f64::from(dist) / 2.0;
                hits.push(RetrievedChunkHit {
                    chunk_id: c.chunk_id.clone(),
                    doc_id: c.doc_id.clone(),
                    score_micro: (cos * 1_000_000.0).round() as i64,
                });
                if hits.len() >= query.top_k {
                    break;
                }
            }
        }
        let empty_semantics = if hits.is_empty() {
            EmptySemantics::AnnNonExhaustiveEmpty
        } else {
            EmptySemantics::NonEmpty
        };
        AnnSearchOutcome::Results {
            chunks: hits,
            empty_semantics,
            distance_eval_ops: visited as u64,
        }
    }
    fn stats(&self) -> AnnIndexStats {
        self.stats.clone()
    }
}

/// Arm 4: Bounded deterministic DYLAN-inspired label-frequency-ordered ANN harness.
/// - Reproduces frequency-ordered internal label IDs at initial build.
/// - Routes selective queries through the rarest internal label posting list first.
/// - Tracks out-of-order post-build label assignments, tombstone growth, and
///   marks `serial_query_access_only = true` per upstream DYLAN concurrency model.
pub struct DylanLabelFilteredAnnArm {
    partition_probe_cap: usize,
    nodes: Vec<(AnnChunk, [f32; ANN_VEC_DIM], bool)>,
    inverted_by_internal_label: BTreeMap<u32, Vec<usize>>,
    stats: AnnIndexStats,
}

impl DylanLabelFilteredAnnArm {
    pub fn new(partition_probe_cap: usize) -> Self {
        Self {
            partition_probe_cap,
            nodes: Vec::new(),
            inverted_by_internal_label: BTreeMap::new(),
            stats: AnnIndexStats::default(),
        }
    }

    fn extract_anchor_labels(pred: &LabelPredicate) -> Vec<String> {
        match pred {
            LabelPredicate::ContainsAll(v) | LabelPredicate::ExactEq(v) => v.clone(),
            LabelPredicate::OverlapAny(v) => v.clone(),
            LabelPredicate::And(a, b) => {
                let mut out = Self::extract_anchor_labels(a);
                out.extend(Self::extract_anchor_labels(b));
                out
            }
            LabelPredicate::Or(a, b) => {
                let mut out = Self::extract_anchor_labels(a);
                out.extend(Self::extract_anchor_labels(b));
                out
            }
        }
    }
}

impl LabelFilteredAnnArm for DylanLabelFilteredAnnArm {
    fn name(&self) -> &'static str {
        "dylan-label-filtered-ann"
    }
    fn kind(&self) -> &'static str {
        "dylan-frequency-ordered-label-ann-harness"
    }
    fn is_approximate(&self) -> bool {
        true
    }
    fn build(&mut self, initial_chunks: &[AnnChunk]) {
        let lmap = LabelFrequencyMap::build_frequency_ordered(initial_chunks);
        self.nodes.clear();
        self.inverted_by_internal_label.clear();
        let mut build_ops = (initial_chunks.len() * 8) as u64;
        for (idx, c) in initial_chunks.iter().enumerate() {
            self.nodes
                .push((c.clone(), f32_normalized(&c.vector), false));
            for l in &c.labels {
                if let Some(&int_id) = lmap.external_to_internal.get(l) {
                    self.inverted_by_internal_label
                        .entry(int_id)
                        .or_default()
                        .push(idx);
                    build_ops += 1;
                }
            }
        }
        let posting_bytes: usize = self
            .inverted_by_internal_label
            .values()
            .map(|v| v.len() * 8 + 16)
            .sum();
        self.stats = AnnIndexStats {
            build_ops,
            update_ops: 0,
            rebuild_ops: 0,
            live_chunks: initial_chunks.len(),
            tombstone_count: 0,
            tombstone_ratio_bp: 0,
            estimated_memory_bytes: self.nodes.len() * (ANN_VEC_DIM * 4 + 128) + posting_bytes,
            serial_query_access_only: true,
            label_map: lmap,
        };
    }
    fn apply_churn(&mut self, mutations: &[ChurnMutation]) {
        for m in mutations {
            self.stats.update_ops += 6;
            match m {
                ChurnMutation::DeleteChunk { chunk_id } => {
                    for (c, _, del) in &mut self.nodes {
                        if c.chunk_id == *chunk_id && !*del {
                            *del = true;
                            self.stats.tombstone_count += 1;
                            self.stats.live_chunks = self.stats.live_chunks.saturating_sub(1);
                        }
                    }
                }
                ChurnMutation::InsertChunk(c) => {
                    let idx = self.nodes.len();
                    self.nodes
                        .push((c.clone(), f32_normalized(&c.vector), false));
                    self.stats.live_chunks += 1;
                    for l in &c.labels {
                        let int_id = self.stats.label_map.register_post_build_label(l);
                        self.inverted_by_internal_label
                            .entry(int_id)
                            .or_default()
                            .push(idx);
                    }
                }
            }
        }
        self.stats.tombstone_ratio_bp =
            compute_tombstone_ratio_bp(self.stats.tombstone_count, self.nodes.len());
        let posting_bytes: usize = self
            .inverted_by_internal_label
            .values()
            .map(|v| v.len() * 8 + 16)
            .sum();
        self.stats.estimated_memory_bytes =
            self.nodes.len() * (ANN_VEC_DIM * 4 + 128) + posting_bytes;
    }
    fn search(&mut self, query: &AnnQueryVisibleInput) -> AnnSearchOutcome {
        let qf = f32_normalized(&query.query_vector);
        let anchors = Self::extract_anchor_labels(&query.predicate);
        let mut candidate_indices: BTreeSet<usize> = BTreeSet::new();

        match &query.predicate {
            LabelPredicate::ContainsAll(req) | LabelPredicate::ExactEq(req) => {
                // Frequency-ordered planning: choose highest internal ID (= rarest initial label)!
                let mut rarest: Option<u32> = None;
                for l in req {
                    let Some(&int_id) = self.stats.label_map.external_to_internal.get(l) else {
                        // Label absent from label map: still tagged AnnNonExhaustiveEmpty!
                        return AnnSearchOutcome::Results {
                            chunks: Vec::new(),
                            empty_semantics: EmptySemantics::AnnNonExhaustiveEmpty,
                            distance_eval_ops: 1,
                        };
                    };
                    rarest = Some(rarest.map_or(int_id, |cur| cur.max(int_id)));
                }
                if let Some(rid) = rarest {
                    if let Some(list) = self.inverted_by_internal_label.get(&rid) {
                        for &idx in list {
                            candidate_indices.insert(idx);
                        }
                    }
                }
            }
            _ => {
                // Union of anchor posting lists for OverlapAny / nested AND-OR.
                for l in &anchors {
                    if let Some(&int_id) = self.stats.label_map.external_to_internal.get(l) {
                        if let Some(list) = self.inverted_by_internal_label.get(&int_id) {
                            for &idx in list {
                                candidate_indices.insert(idx);
                            }
                        }
                    }
                }
            }
        }

        let mut ops = 0u64;
        let mut scored: Vec<(f32, &AnnChunk)> = Vec::new();
        for idx in candidate_indices.into_iter().take(self.partition_probe_cap) {
            ops += 1;
            let (c, v32, del) = &self.nodes[idx];
            if !*del && c.scope == query.target_scope && query.predicate.matches(&c.labels) {
                let d = f32_norm_sq_l2(&qf, v32);
                scored.push((d, c));
            }
        }
        scored.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then_with(|| a.1.chunk_id.cmp(&b.1.chunk_id))
        });

        let hits: Vec<RetrievedChunkHit> = scored
            .into_iter()
            .take(query.top_k)
            .map(|(dist, c)| {
                let cos = 1.0f64 - f64::from(dist) / 2.0;
                RetrievedChunkHit {
                    chunk_id: c.chunk_id.clone(),
                    doc_id: c.doc_id.clone(),
                    score_micro: (cos * 1_000_000.0).round() as i64,
                }
            })
            .collect();
        let empty_semantics = if hits.is_empty() {
            EmptySemantics::AnnNonExhaustiveEmpty
        } else {
            EmptySemantics::NonEmpty
        };
        AnnSearchOutcome::Results {
            chunks: hits,
            empty_semantics,
            distance_eval_ops: ops.max(1),
        }
    }
    fn stats(&self) -> AnnIndexStats {
        self.stats.clone()
    }
}

/// Arm 5: Explicitly unavailable upstream C++ `CUHK-DBGroup/DYLAN` binary arm.
#[derive(Default)]
pub struct UnavailableUpstreamDylanBinaryArm {
    stats: AnnIndexStats,
}

impl LabelFilteredAnnArm for UnavailableUpstreamDylanBinaryArm {
    fn name(&self) -> &'static str {
        "unavailable-upstream-dylan-binary"
    }
    fn kind(&self) -> &'static str {
        "upstream-cpp-dylan-binary-unavailable-offline"
    }
    fn is_approximate(&self) -> bool {
        true
    }
    fn build(&mut self, initial_chunks: &[AnnChunk]) {
        self.stats.serial_query_access_only = true;
        self.stats.label_map = LabelFrequencyMap::build_frequency_ordered(initial_chunks);
    }
    fn apply_churn(&mut self, _mutations: &[ChurnMutation]) {}
    fn search(&mut self, _query: &AnnQueryVisibleInput) -> AnnSearchOutcome {
        AnnSearchOutcome::Unavailable {
            reason: "upstream_cpp_cuhk_dylan_binary_not_present_in_offline_rust_seed".into(),
        }
    }
    fn stats(&self) -> AnnIndexStats {
        self.stats.clone()
    }
}

pub fn default_arms() -> Vec<Box<dyn LabelFilteredAnnArm>> {
    vec![
        Box::<ExactF64CosineArm>::default(),
        Box::<ExactF32NormSqL2Arm>::default(),
        Box::new(FilteredHnswBaselineArm::new(18)),
        Box::new(DylanLabelFilteredAnnArm::new(28)),
        Box::<UnavailableUpstreamDylanBinaryArm>::default(),
    ]
}
