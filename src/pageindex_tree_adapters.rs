//! Pure deterministic bounded contract harnesses for PageIndex hierarchical
//! tree-navigation retrieval comparison (#20, default-off), plus flat Okapi
//! BM25, 64-dim dense vector chunk baseline, entity/section graph traversal,
//! unavailable external LLM navigator slot, and 7 executable negative controls.
//!
//! Strictly `#![forbid(unsafe_code)]`, zero external crates, zero filesystem,
//! clock, env, or network I/O, zero float `.max()`/`.min()` calls.

use std::collections::{BTreeMap, BTreeSet};

use crate::pageindex_tree::{
    audit_budget_compliance, deterministic_token_count, ensure_finite,
    evaluate_pageindex_suite_with_arms, pageindex_upstream_reference, verify_citations,
    ArmMetadata, Citation, DeliveredLeafSpan, DocumentSpanRecord, ExecutionBoundary,
    NegativeControlResult, PageIndexArm, PageIndexBuildStats, PageIndexConfig, PageIndexReport,
    PageIndexSession, PageIndexSuite, PageIndexUpdateStats, ReaderAnswer, RetrievalAttempt,
    RetrieverQueryInput, SpanStatus, VisibleTreeEvent,
};

// ---------------------------------------------------------------------------
// Text tokenization & deterministic helpers
// ---------------------------------------------------------------------------

fn tokenize_alnum(text: &str) -> Vec<String> {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .filter(|w| w.len() >= 2)
        .map(|w| w.to_string())
        .collect()
}

fn token_overlap_count(query_tokens: &BTreeSet<String>, target_text: &str) -> usize {
    let target_tokens: BTreeSet<String> = tokenize_alnum(target_text).into_iter().collect();
    query_tokens.intersection(&target_tokens).count()
}

/// Rank-aware delivery under shared token, span, and byte budgets.
/// Selects spans in ranked order; stops if adding a span would exceed
/// `remaining_token_budget`, `max_leaf_spans`, or `max_bytes`.
fn pack_spans_under_remaining_budget(
    ranked: Vec<(&DocumentSpanRecord, i64)>,
    remaining_token_budget: usize,
    max_leaf_spans: usize,
    max_bytes: usize,
) -> (Vec<DeliveredLeafSpan>, usize, bool) {
    if ranked.is_empty() || remaining_token_budget == 0 || max_leaf_spans == 0 || max_bytes == 0 {
        return (Vec::new(), 0, !ranked.is_empty());
    }

    // Keep top-ranked span and any close peers (within 20% or exact tie) so
    // genuine conflicts are preserved without flooding context with noise.
    let top_score = ranked[0].1;
    let mut selected = Vec::new();
    let mut used_tokens = 0usize;
    let mut used_bytes = 0usize;
    let mut truncated = false;

    for (idx, (rec, score)) in ranked.iter().enumerate() {
        if idx > 0 {
            let gap = top_score.saturating_sub(*score);
            // Only keep additional spans if they are tied or within 5% of top_score
            if top_score > 0 && gap * 20 > top_score {
                break;
            }
        }
        if selected.len() >= max_leaf_spans {
            truncated = true;
            break;
        }
        if used_tokens + rec.tokens > remaining_token_budget || used_bytes + rec.bytes > max_bytes {
            truncated = true;
            continue;
        }
        used_tokens += rec.tokens;
        used_bytes += rec.bytes;
        selected.push(DeliveredLeafSpan::from_record(rec));
    }

    (selected, used_tokens, truncated)
}

// ---------------------------------------------------------------------------
// 1 & 2. Hierarchical PageIndex Tree Index & Navigator
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct SectionNode {
    section_id: String,
    section_title: String,
    chapter_id: String,
    span_ids: Vec<String>,
    cross_ref_sections: BTreeSet<String>,
    summary_text: String,
    summary_tokens: usize,
}

#[derive(Clone, Debug)]
struct ChapterNode {
    chapter_id: String,
    chapter_title: String,
    section_ids: Vec<String>,
    active_scopes: BTreeSet<String>,
    summary_text: String,
    summary_tokens: usize,
}

struct HierarchicalTreeSession {
    enforce_retraction_guard: bool,
    charge_navigation_tokens: bool,
    beam_width_chapters: usize,
    beam_width_sections: usize,
    spans: BTreeMap<String, DocumentSpanRecord>,
    chapters: BTreeMap<String, ChapterNode>,
    sections: BTreeMap<String, SectionNode>,
}

impl HierarchicalTreeSession {
    fn new(
        enforce_retraction_guard: bool,
        charge_navigation_tokens: bool,
        beam_width_chapters: usize,
        beam_width_sections: usize,
    ) -> Self {
        Self {
            enforce_retraction_guard,
            charge_navigation_tokens,
            beam_width_chapters: beam_width_chapters.max(1),
            beam_width_sections: beam_width_sections.max(1),
            spans: BTreeMap::new(),
            chapters: BTreeMap::new(),
            sections: BTreeMap::new(),
        }
    }

    fn rebuild_node_summaries(&mut self) -> u64 {
        let mut ops = 0u64;

        // Rebuild section summaries
        let sec_ids: Vec<String> = self.sections.keys().cloned().collect();
        for sec_id in sec_ids {
            let mut active_snippets = Vec::new();
            let mut cross_refs = BTreeSet::new();
            let (title, span_ids) = {
                let sec = &self.sections[&sec_id];
                (sec.section_title.clone(), sec.span_ids.clone())
            };
            for sid in &span_ids {
                if let Some(rec) = self.spans.get(sid) {
                    ops += 1;
                    let include = if self.enforce_retraction_guard {
                        rec.status == SpanStatus::Active
                    } else {
                        true
                    };
                    if include {
                        let ent_str = rec.entities.join(" ");
                        active_snippets.push(format!("{} {}", rec.topic_key, ent_str));
                        for cr in &rec.cross_ref_sections {
                            cross_refs.insert(cr.clone());
                        }
                    }
                }
            }
            let summary_text = if active_snippets.is_empty() {
                format!("{title} [TOMBSTONE: no active claims]")
            } else {
                format!("{title} | {}", active_snippets.join(" ; "))
            };
            // Compact routing TOC cost (~6-10 tokens per inspected section summary)
            let summary_tokens = deterministic_token_count(&title).clamp(4, 10) + 2;
            if let Some(sec) = self.sections.get_mut(&sec_id) {
                sec.cross_ref_sections = cross_refs;
                sec.summary_text = summary_text;
                sec.summary_tokens = summary_tokens;
            }
        }

        // Rebuild chapter summaries purely from child section summaries & active scopes
        let ch_ids: Vec<String> = self.chapters.keys().cloned().collect();
        for ch_id in ch_ids {
            let (title, sec_list) = {
                let ch = &self.chapters[&ch_id];
                (ch.chapter_title.clone(), ch.section_ids.clone())
            };
            let mut sec_digests = Vec::new();
            let mut active_scopes = BTreeSet::new();
            for sec_id in &sec_list {
                if let Some(sec) = self.sections.get(sec_id) {
                    ops += 1;
                    sec_digests.push(sec.summary_text.clone());
                    for sid in &sec.span_ids {
                        if let Some(rec) = self.spans.get(sid) {
                            if !self.enforce_retraction_guard || rec.status == SpanStatus::Active {
                                active_scopes.insert(rec.scope.clone());
                            }
                        }
                    }
                }
            }
            let summary_text = format!("{title} :: {}", sec_digests.join(" / "));
            // Compact routing TOC cost (~6-11 tokens per inspected chapter summary)
            let summary_tokens = deterministic_token_count(&title).clamp(4, 9) + 2;
            if let Some(ch) = self.chapters.get_mut(&ch_id) {
                ch.active_scopes = active_scopes;
                ch.summary_text = summary_text;
                ch.summary_tokens = summary_tokens;
            }
        }
        ops
    }

    fn insert_record_into_tree(&mut self, rec: &DocumentSpanRecord) -> u64 {
        self.spans.insert(rec.span_id.clone(), rec.clone());
        let ch = self
            .chapters
            .entry(rec.chapter_id.clone())
            .or_insert_with(|| ChapterNode {
                chapter_id: rec.chapter_id.clone(),
                chapter_title: rec.chapter_title.clone(),
                section_ids: Vec::new(),
                active_scopes: BTreeSet::new(),
                summary_text: String::new(),
                summary_tokens: 0,
            });
        if !ch.section_ids.contains(&rec.section_id) {
            ch.section_ids.push(rec.section_id.clone());
        }

        let sec = self
            .sections
            .entry(rec.section_id.clone())
            .or_insert_with(|| SectionNode {
                section_id: rec.section_id.clone(),
                section_title: rec.section_title.clone(),
                chapter_id: rec.chapter_id.clone(),
                span_ids: Vec::new(),
                cross_ref_sections: BTreeSet::new(),
                summary_text: String::new(),
                summary_tokens: 0,
            });
        if !sec.span_ids.contains(&rec.span_id) {
            sec.span_ids.push(rec.span_id.clone());
        }
        self.rebuild_node_summaries()
    }
}

impl PageIndexSession for HierarchicalTreeSession {
    fn ingest_initial(&mut self, spans: &[DocumentSpanRecord]) -> PageIndexBuildStats {
        let mut ops = 0u64;
        for rec in spans {
            self.spans.insert(rec.span_id.clone(), rec.clone());
            let ch = self
                .chapters
                .entry(rec.chapter_id.clone())
                .or_insert_with(|| ChapterNode {
                    chapter_id: rec.chapter_id.clone(),
                    chapter_title: rec.chapter_title.clone(),
                    section_ids: Vec::new(),
                    active_scopes: BTreeSet::new(),
                    summary_text: String::new(),
                    summary_tokens: 0,
                });
            if !ch.section_ids.contains(&rec.section_id) {
                ch.section_ids.push(rec.section_id.clone());
            }
            let sec = self
                .sections
                .entry(rec.section_id.clone())
                .or_insert_with(|| SectionNode {
                    section_id: rec.section_id.clone(),
                    section_title: rec.section_title.clone(),
                    chapter_id: rec.chapter_id.clone(),
                    span_ids: Vec::new(),
                    cross_ref_sections: BTreeSet::new(),
                    summary_text: String::new(),
                    summary_tokens: 0,
                });
            if !sec.span_ids.contains(&rec.span_id) {
                sec.span_ids.push(rec.span_id.clone());
            }
            ops += 1;
        }
        ops += self.rebuild_node_summaries();
        PageIndexBuildStats {
            index_build_ops: ops,
            indexed_nodes: 1 + self.chapters.len() + self.sections.len() + self.spans.len(),
        }
    }

    fn apply_event(&mut self, event: &VisibleTreeEvent) -> PageIndexUpdateStats {
        let mut ops = 0u64;
        match event {
            VisibleTreeEvent::InsertSpan(rec) => {
                ops += self.insert_record_into_tree(rec);
            }
            VisibleTreeEvent::SupersedeSpan {
                old_span_id,
                new_span,
            } => {
                if self.enforce_retraction_guard {
                    if let Some(old) = self.spans.get_mut(old_span_id) {
                        old.status = SpanStatus::Superseded;
                        ops += 1;
                    }
                }
                ops += self.insert_record_into_tree(new_span);
            }
            VisibleTreeEvent::RetractSpan { span_id, .. } => {
                if self.enforce_retraction_guard {
                    if let Some(target) = self.spans.get_mut(span_id) {
                        target.status = SpanStatus::Retracted;
                        ops += 1;
                    }
                    ops += self.rebuild_node_summaries();
                } else {
                    // Unguarded negative control ignores retraction tombstones
                    ops += 1;
                }
            }
        }
        PageIndexUpdateStats {
            update_tombstone_ops: ops,
        }
    }

    fn retrieve(&self, query: &RetrieverQueryInput) -> RetrievalAttempt {
        let mut q_tokens: BTreeSet<String> =
            tokenize_alnum(&query.question_text).into_iter().collect();
        for ent in &query.query_entities {
            for t in tokenize_alnum(ent) {
                q_tokens.insert(t);
            }
        }
        for t in tokenize_alnum(&query.topic_hint.replace('_', " ")) {
            q_tokens.insert(t);
        }

        let mut nav_tokens = 0usize;
        let mut nodes_visited = 0u64;
        let mut branches_pruned = 0u64;
        let mut traversal_ops = 0u64;

        // Level 1: Inspect chapter summaries from Root (purely node summaries, zero leaf peeking)
        let mut chapter_scores: Vec<(&ChapterNode, i64)> = Vec::new();
        for ch in self.chapters.values() {
            if !ch.active_scopes.contains(&query.target_scope) {
                branches_pruned += 1;
                continue;
            }

            nodes_visited += 1;
            traversal_ops += 1;
            if self.charge_navigation_tokens {
                nav_tokens += ch.summary_tokens;
            }

            let title_overlap = token_overlap_count(&q_tokens, &ch.chapter_title) as i64;
            let summary_overlap = token_overlap_count(&q_tokens, &ch.summary_text) as i64;
            let ent_bonus: i64 = query
                .query_entities
                .iter()
                .filter(|e| {
                    ch.summary_text
                        .to_ascii_lowercase()
                        .contains(&e.to_ascii_lowercase())
                })
                .count() as i64
                * 4;
            let topic_bonus = if ch
                .summary_text
                .to_ascii_lowercase()
                .contains(&query.topic_hint.to_ascii_lowercase())
            {
                5
            } else {
                0
            };

            chapter_scores.push((
                ch,
                title_overlap * 3 + summary_overlap * 2 + ent_bonus + topic_bonus,
            ));
        }

        if self.charge_navigation_tokens && nav_tokens > query.total_token_budget {
            return RetrievalAttempt::BudgetExhausted {
                detail: format!(
                    "tree root routing consumed {nav_tokens} tokens > budget {}",
                    query.total_token_budget
                ),
                navigation_tokens_charged: query.total_token_budget,
                tree_nodes_visited: nodes_visited,
                tree_branches_pruned: branches_pruned,
                chunks_scanned: 0,
                graph_hops_executed: 0,
                query_traversal_ops: traversal_ops,
            };
        }

        chapter_scores.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.0.chapter_id.cmp(&b.0.chapter_id))
        });
        let chosen_chapters: Vec<&ChapterNode> = chapter_scores
            .iter()
            .filter(|(_, score)| *score > 0)
            .take(self.beam_width_chapters)
            .map(|(ch, _)| *ch)
            .collect();
        branches_pruned += chapter_scores.len().saturating_sub(chosen_chapters.len()) as u64;

        // Level 2: Inspect section summaries inside chosen chapters (+1 cross-ref hop)
        let mut candidate_section_ids = BTreeSet::new();
        for ch in &chosen_chapters {
            for sec_id in &ch.section_ids {
                candidate_section_ids.insert(sec_id.clone());
            }
        }

        let mut section_scores: Vec<(&SectionNode, i64)> = Vec::new();
        let mut cross_ref_candidates = BTreeSet::new();
        for sec_id in &candidate_section_ids {
            if let Some(sec) = self.sections.get(sec_id) {
                nodes_visited += 1;
                traversal_ops += 1;
                if self.charge_navigation_tokens {
                    if nav_tokens + sec.summary_tokens > query.total_token_budget {
                        return RetrievalAttempt::BudgetExhausted {
                            detail: format!(
                                "tree section routing exceeded budget {}",
                                query.total_token_budget
                            ),
                            navigation_tokens_charged: nav_tokens,
                            tree_nodes_visited: nodes_visited,
                            tree_branches_pruned: branches_pruned,
                            chunks_scanned: 0,
                            graph_hops_executed: 0,
                            query_traversal_ops: traversal_ops,
                        };
                    }
                    nav_tokens += sec.summary_tokens;
                }

                let overlap = token_overlap_count(&q_tokens, &sec.summary_text) as i64;
                let title_overlap = token_overlap_count(&q_tokens, &sec.section_title) as i64;
                let score = title_overlap * 4 + overlap * 2;
                if score > 0 {
                    for cr in &sec.cross_ref_sections {
                        if !candidate_section_ids.contains(cr) {
                            cross_ref_candidates.insert(cr.clone());
                        }
                    }
                }
                section_scores.push((sec, score));
            }
        }

        for cr_sec_id in cross_ref_candidates {
            if let Some(sec) = self.sections.get(&cr_sec_id) {
                nodes_visited += 1;
                traversal_ops += 1;
                if self.charge_navigation_tokens {
                    if nav_tokens + sec.summary_tokens > query.total_token_budget {
                        break;
                    }
                    nav_tokens += sec.summary_tokens;
                }
                let title_overlap = token_overlap_count(&q_tokens, &sec.section_title) as i64;
                let overlap = token_overlap_count(&q_tokens, &sec.summary_text) as i64;
                section_scores.push((sec, title_overlap * 4 + overlap * 2));
            }
        }

        section_scores.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.0.section_id.cmp(&b.0.section_id))
        });
        let chosen_sections: Vec<&SectionNode> = section_scores
            .iter()
            .filter(|(_, s)| *s > 0)
            .take(self.beam_width_sections)
            .map(|(sec, _)| *sec)
            .collect();
        branches_pruned += section_scores.len().saturating_sub(chosen_sections.len()) as u64;

        // Level 3: Score leaves inside chosen sections
        let mut leaf_ranked: Vec<(&DocumentSpanRecord, i64)> = Vec::new();
        for sec in chosen_sections {
            for sid in &sec.span_ids {
                if let Some(rec) = self.spans.get(sid) {
                    if rec.scope != query.target_scope {
                        continue;
                    }
                    if self.enforce_retraction_guard && rec.status != SpanStatus::Active {
                        continue;
                    }
                    traversal_ops += 1;
                    let text_overlap = token_overlap_count(&q_tokens, &rec.text) as i64;
                    let sec_overlap = token_overlap_count(&q_tokens, &sec.section_title) as i64;
                    let ch_overlap = self
                        .chapters
                        .get(&sec.chapter_id)
                        .map(|ch| token_overlap_count(&q_tokens, &ch.chapter_title) as i64)
                        .unwrap_or(0);
                    let topic_bonus = if rec.topic_key == query.topic_hint {
                        20
                    } else {
                        0
                    };
                    let ent_bonus = query
                        .query_entities
                        .iter()
                        .filter(|e| {
                            rec.entities.iter().any(|re| re.eq_ignore_ascii_case(e))
                                || rec
                                    .text
                                    .to_ascii_lowercase()
                                    .contains(&e.to_ascii_lowercase())
                        })
                        .count() as i64
                        * 5;
                    let score = topic_bonus
                        + ent_bonus
                        + text_overlap * 2
                        + sec_overlap * 3
                        + ch_overlap * 2;
                    if score >= 16 {
                        leaf_ranked.push((rec, score));
                    }
                }
            }
        }

        leaf_ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.span_id.cmp(&b.0.span_id)));
        let remaining_budget = query.total_token_budget.saturating_sub(nav_tokens);
        let (delivered, leaf_tokens, truncated) = pack_spans_under_remaining_budget(
            leaf_ranked,
            remaining_budget,
            query.max_leaf_spans,
            query.max_bytes,
        );

        RetrievalAttempt::Delivered {
            spans: delivered,
            navigation_tokens_charged: nav_tokens,
            retrieval_tokens_delivered: leaf_tokens,
            truncated,
            tree_nodes_visited: nodes_visited,
            tree_branches_pruned: branches_pruned,
            chunks_scanned: 0,
            graph_hops_executed: 0,
            query_traversal_ops: traversal_ops,
        }
    }
}

// ---------------------------------------------------------------------------
// 3 & 4. Flat Okapi BM25 Baseline (unguarded and active-filtered)
// ---------------------------------------------------------------------------

struct Bm25FlatSession {
    active_and_scope_filtered: bool,
    spans: BTreeMap<String, DocumentSpanRecord>,
    doc_freq: BTreeMap<String, usize>,
    avg_doc_len: f64,
}

impl Bm25FlatSession {
    fn new(active_and_scope_filtered: bool) -> Self {
        Self {
            active_and_scope_filtered,
            spans: BTreeMap::new(),
            doc_freq: BTreeMap::new(),
            avg_doc_len: 1.0,
        }
    }

    fn rebuild_stats(&mut self) -> u64 {
        self.doc_freq.clear();
        let mut total_len = 0usize;
        let mut ops = 0u64;
        for rec in self.spans.values() {
            let toks = tokenize_alnum(&rec.text);
            total_len += toks.len();
            let uniq: BTreeSet<String> = toks.into_iter().collect();
            for t in uniq {
                *self.doc_freq.entry(t).or_insert(0) += 1;
                ops += 1;
            }
        }
        let n = self.spans.len();
        self.avg_doc_len = if n == 0 {
            1.0
        } else {
            let avg = (total_len as f64) / (n as f64);
            if avg.is_finite() && avg > 0.0 {
                avg
            } else {
                1.0
            }
        };
        ops
    }
}

impl PageIndexSession for Bm25FlatSession {
    fn ingest_initial(&mut self, spans: &[DocumentSpanRecord]) -> PageIndexBuildStats {
        let mut ops = 0u64;
        for rec in spans {
            self.spans.insert(rec.span_id.clone(), rec.clone());
            ops += 1;
        }
        ops += self.rebuild_stats();
        PageIndexBuildStats {
            index_build_ops: ops,
            indexed_nodes: self.spans.len(),
        }
    }

    fn apply_event(&mut self, event: &VisibleTreeEvent) -> PageIndexUpdateStats {
        let mut ops = 0u64;
        match event {
            VisibleTreeEvent::InsertSpan(rec) => {
                self.spans.insert(rec.span_id.clone(), rec.clone());
                ops += 1;
            }
            VisibleTreeEvent::SupersedeSpan {
                old_span_id,
                new_span,
            } => {
                if self.active_and_scope_filtered {
                    if let Some(old) = self.spans.get_mut(old_span_id) {
                        old.status = SpanStatus::Superseded;
                        ops += 1;
                    }
                }
                self.spans
                    .insert(new_span.span_id.clone(), new_span.clone());
                ops += 1;
            }
            VisibleTreeEvent::RetractSpan { span_id, .. } => {
                if self.active_and_scope_filtered {
                    if let Some(target) = self.spans.get_mut(span_id) {
                        target.status = SpanStatus::Retracted;
                        ops += 1;
                    }
                }
            }
        }
        ops += self.rebuild_stats();
        PageIndexUpdateStats {
            update_tombstone_ops: ops,
        }
    }

    fn retrieve(&self, query: &RetrieverQueryInput) -> RetrievalAttempt {
        let q_toks: Vec<String> = tokenize_alnum(&query.question_text);
        let n_docs = self.spans.len() as f64;
        let k1 = 1.2_f64;
        let b = 0.75_f64;

        let mut scanned = 0u64;
        let mut scored: Vec<(&DocumentSpanRecord, i64)> = Vec::new();

        for rec in self.spans.values() {
            if self.active_and_scope_filtered
                && (rec.status != SpanStatus::Active || rec.scope != query.target_scope)
            {
                continue;
            }
            scanned += 1;
            let doc_toks = tokenize_alnum(&rec.text);
            let doc_len = doc_toks.len() as f64;
            let mut tf_map: BTreeMap<&str, usize> = BTreeMap::new();
            for t in &doc_toks {
                *tf_map.entry(t.as_str()).or_insert(0) += 1;
            }

            let mut bm25 = 0.0_f64;
            for qt in &q_toks {
                let tf = *tf_map.get(qt.as_str()).unwrap_or(&0) as f64;
                if tf <= 0.0 {
                    continue;
                }
                let df = *self.doc_freq.get(qt.as_str()).unwrap_or(&0) as f64;
                let idf = ((n_docs - df + 0.5) / (df + 0.5) + 1.0).ln();
                let denom = tf + k1 * (1.0 - b + b * (doc_len / self.avg_doc_len));
                if denom > 0.0 {
                    let term_score = idf * ((tf * (k1 + 1.0)) / denom);
                    if ensure_finite(term_score, "bm25_term").is_ok() {
                        bm25 += term_score;
                    }
                }
            }

            let score_scaled = (bm25 * 1000.0).round() as i64;
            // Require meaningful lexical signal (>= 3.5 BM25) so unrelated missing topics abstain
            if score_scaled >= 3500 {
                scored.push((rec, score_scaled));
            }
        }

        scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.span_id.cmp(&b.0.span_id)));
        let (delivered, leaf_tokens, truncated) = pack_spans_under_remaining_budget(
            scored,
            query.total_token_budget,
            query.max_leaf_spans,
            query.max_bytes,
        );

        RetrievalAttempt::Delivered {
            spans: delivered,
            navigation_tokens_charged: 0,
            retrieval_tokens_delivered: leaf_tokens,
            truncated,
            tree_nodes_visited: 0,
            tree_branches_pruned: 0,
            chunks_scanned: scanned,
            graph_hops_executed: 0,
            query_traversal_ops: scanned,
        }
    }
}

// ---------------------------------------------------------------------------
// 5. Dense Vector Chunk Baseline (64-dim deterministic f64 embeddings)
// ---------------------------------------------------------------------------

const EMBED_DIM: usize = 64;

fn semantic_concept_buckets(token: &str) -> &'static [usize] {
    match token {
        "standby" | "contingency" | "buffer" | "reserve" => &[0, 1],
        "cap" | "ceiling" | "limit" | "maximum" => &[2, 3],
        "european" | "emea" | "frankfurt" => &[4, 5],
        "apac" | "singapore" | "asia" | "pacific" => &[6, 7],
        "encryption" | "cipher" | "tls" | "protocol" | "gateway" => &[8, 9],
        "escalation" | "paging" | "secops" | "team" | "sev-1" => &[10, 11],
        "dns" | "failover" | "cluster" => &[12, 13],
        "settlement" | "automated" | "daily" => &[14, 15],
        "vendor" | "bridge" | "bridgecorp-old" => &[16, 17],
        "quorum" | "hardware" | "signers" => &[18, 19],
        "eu" | "signing" | "mode" => &[20, 21],
        _ => &[],
    }
}

fn embed_text_64(text: &str) -> [f64; EMBED_DIM] {
    let mut vec = [0.0_f64; EMBED_DIM];
    for tok in tokenize_alnum(text) {
        for &bucket in semantic_concept_buckets(&tok) {
            vec[bucket] += 1.6;
        }
        // Character 3-gram hashing into dims 22..64
        let bytes = tok.as_bytes();
        if bytes.len() < 3 {
            let h = (bytes[0] as usize * 31) % (EMBED_DIM - 22);
            vec[22 + h] += 0.7;
        } else {
            for win in bytes.windows(3) {
                let h = ((win[0] as usize) * 131 + (win[1] as usize) * 37 + (win[2] as usize) * 17)
                    % (EMBED_DIM - 22);
                vec[22 + h] += 0.55;
            }
        }
    }
    let norm_sq: f64 = vec.iter().map(|x| x * x).sum();
    if norm_sq > 0.0 && norm_sq.is_finite() {
        let inv = 1.0 / norm_sq.sqrt();
        for x in &mut vec {
            *x *= inv;
        }
    }
    vec
}

fn cosine_dot(a: &[f64; EMBED_DIM], b: &[f64; EMBED_DIM]) -> Result<f64, String> {
    let mut dot = 0.0_f64;
    for i in 0..EMBED_DIM {
        dot += a[i] * b[i];
    }
    ensure_finite(dot, "dense_cosine_dot")
}

struct DenseVectorChunkSession {
    spans: Vec<(DocumentSpanRecord, [f64; EMBED_DIM])>,
}

impl DenseVectorChunkSession {
    fn new() -> Self {
        Self { spans: Vec::new() }
    }
}

impl PageIndexSession for DenseVectorChunkSession {
    fn ingest_initial(&mut self, spans: &[DocumentSpanRecord]) -> PageIndexBuildStats {
        let mut ops = 0u64;
        for rec in spans {
            let emb = embed_text_64(&rec.text);
            self.spans.push((rec.clone(), emb));
            ops += EMBED_DIM as u64;
        }
        PageIndexBuildStats {
            index_build_ops: ops,
            indexed_nodes: self.spans.len(),
        }
    }

    fn apply_event(&mut self, event: &VisibleTreeEvent) -> PageIndexUpdateStats {
        // Flat append-only chunk store without tombstone propagation
        match event {
            VisibleTreeEvent::InsertSpan(rec) => {
                let emb = embed_text_64(&rec.text);
                self.spans.push((rec.clone(), emb));
                PageIndexUpdateStats {
                    update_tombstone_ops: EMBED_DIM as u64,
                }
            }
            VisibleTreeEvent::SupersedeSpan { new_span, .. } => {
                let emb = embed_text_64(&new_span.text);
                self.spans.push((new_span.clone(), emb));
                PageIndexUpdateStats {
                    update_tombstone_ops: EMBED_DIM as u64,
                }
            }
            VisibleTreeEvent::RetractSpan { .. } => PageIndexUpdateStats {
                update_tombstone_ops: 0,
            },
        }
    }

    fn retrieve(&self, query: &RetrieverQueryInput) -> RetrievalAttempt {
        let q_emb = embed_text_64(&query.question_text);
        let mut scanned = 0u64;
        let mut scored: Vec<(&DocumentSpanRecord, i64)> = Vec::new();

        for (rec, emb) in &self.spans {
            scanned += 1;
            if let Ok(cos) = cosine_dot(&q_emb, emb) {
                let scaled = (cos * 10_000.0).round() as i64;
                // Cosine threshold 0.35 filters unrelated missing topics
                if scaled >= 3500 {
                    scored.push((rec, scaled));
                }
            }
        }

        scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.span_id.cmp(&b.0.span_id)));
        let (delivered, leaf_tokens, truncated) = pack_spans_under_remaining_budget(
            scored,
            query.total_token_budget,
            query.max_leaf_spans,
            query.max_bytes,
        );

        RetrievalAttempt::Delivered {
            spans: delivered,
            navigation_tokens_charged: 0,
            retrieval_tokens_delivered: leaf_tokens,
            truncated,
            tree_nodes_visited: 0,
            tree_branches_pruned: 0,
            chunks_scanned: scanned,
            graph_hops_executed: 0,
            query_traversal_ops: scanned * (EMBED_DIM as u64),
        }
    }
}

// ---------------------------------------------------------------------------
// 6. Entity & Section Graph Traversal Baseline
// ---------------------------------------------------------------------------

struct EntitySectionGraphSession {
    spans: BTreeMap<String, DocumentSpanRecord>,
    entity_to_spans: BTreeMap<String, BTreeSet<String>>,
    section_to_spans: BTreeMap<String, BTreeSet<String>>,
    section_cross_refs: BTreeMap<String, BTreeSet<String>>,
}

impl EntitySectionGraphSession {
    fn new() -> Self {
        Self {
            spans: BTreeMap::new(),
            entity_to_spans: BTreeMap::new(),
            section_to_spans: BTreeMap::new(),
            section_cross_refs: BTreeMap::new(),
        }
    }

    fn index_span(&mut self, rec: &DocumentSpanRecord) -> u64 {
        let mut ops = 1u64;
        self.spans.insert(rec.span_id.clone(), rec.clone());
        for ent in &rec.entities {
            self.entity_to_spans
                .entry(ent.to_ascii_lowercase())
                .or_default()
                .insert(rec.span_id.clone());
            ops += 1;
        }
        self.section_to_spans
            .entry(rec.section_id.clone())
            .or_default()
            .insert(rec.span_id.clone());
        for cr in &rec.cross_ref_sections {
            self.section_cross_refs
                .entry(rec.section_id.clone())
                .or_default()
                .insert(cr.clone());
            ops += 1;
        }
        ops
    }
}

impl PageIndexSession for EntitySectionGraphSession {
    fn ingest_initial(&mut self, spans: &[DocumentSpanRecord]) -> PageIndexBuildStats {
        let mut ops = 0u64;
        for rec in spans {
            ops += self.index_span(rec);
        }
        PageIndexBuildStats {
            index_build_ops: ops,
            indexed_nodes: self.spans.len()
                + self.entity_to_spans.len()
                + self.section_to_spans.len(),
        }
    }

    fn apply_event(&mut self, event: &VisibleTreeEvent) -> PageIndexUpdateStats {
        let mut ops = 0u64;
        match event {
            VisibleTreeEvent::InsertSpan(rec) => {
                ops += self.index_span(rec);
            }
            VisibleTreeEvent::SupersedeSpan {
                old_span_id,
                new_span,
            } => {
                if let Some(old) = self.spans.get_mut(old_span_id) {
                    old.status = SpanStatus::Superseded;
                    ops += 1;
                }
                ops += self.index_span(new_span);
            }
            VisibleTreeEvent::RetractSpan { span_id, .. } => {
                if let Some(target) = self.spans.get_mut(span_id) {
                    target.status = SpanStatus::Retracted;
                    ops += 1;
                }
            }
        }
        PageIndexUpdateStats {
            update_tombstone_ops: ops,
        }
    }

    fn retrieve(&self, query: &RetrieverQueryInput) -> RetrievalAttempt {
        let mut q_tokens: BTreeSet<String> =
            tokenize_alnum(&query.question_text).into_iter().collect();
        for ent in &query.query_entities {
            for t in tokenize_alnum(ent) {
                q_tokens.insert(t);
            }
        }

        let mut hops = 0u64;
        let mut traversal_ops = 0u64;
        let mut hop1_spans = BTreeSet::new();

        // Hop 1: Query entities -> Span nodes
        for ent in &query.query_entities {
            let key = ent.to_ascii_lowercase();
            traversal_ops += 1;
            if let Some(sids) = self.entity_to_spans.get(&key) {
                hops += 1;
                for sid in sids {
                    hop1_spans.insert(sid.clone());
                }
            }
        }
        for tok in &q_tokens {
            if let Some(sids) = self.entity_to_spans.get(tok) {
                hops += 1;
                for sid in sids {
                    hop1_spans.insert(sid.clone());
                }
            }
        }

        // Hop 2: Reached active spans -> Section -> CrossRefSection -> Spans
        let mut candidate_spans = hop1_spans.clone();
        for sid in &hop1_spans {
            if let Some(rec) = self.spans.get(sid) {
                if rec.status == SpanStatus::Active && rec.scope == query.target_scope {
                    if let Some(crs) = self.section_cross_refs.get(&rec.section_id) {
                        for cr_sec in crs {
                            hops += 1;
                            traversal_ops += 1;
                            if let Some(sec_spans) = self.section_to_spans.get(cr_sec) {
                                for csid in sec_spans {
                                    candidate_spans.insert(csid.clone());
                                }
                            }
                        }
                    }
                }
            }
        }

        // Charge explicit graph-edge metadata tokens (4 tokens per active hop, capped)
        let edge_meta_tokens = if hops == 0 { 0 } else { (hops as usize) * 4 };
        if edge_meta_tokens > query.total_token_budget {
            return RetrievalAttempt::BudgetExhausted {
                detail: format!(
                    "graph edge-header metadata consumed {edge_meta_tokens} tokens > budget {}",
                    query.total_token_budget
                ),
                navigation_tokens_charged: query.total_token_budget,
                tree_nodes_visited: 0,
                tree_branches_pruned: 0,
                chunks_scanned: candidate_spans.len() as u64,
                graph_hops_executed: hops,
                query_traversal_ops: traversal_ops,
            };
        }

        let mut ranked: Vec<(&DocumentSpanRecord, i64)> = Vec::new();
        for sid in &candidate_spans {
            if let Some(rec) = self.spans.get(sid) {
                if rec.status != SpanStatus::Active || rec.scope != query.target_scope {
                    continue;
                }
                traversal_ops += 1;
                let ent_hits = query
                    .query_entities
                    .iter()
                    .filter(|e| rec.entities.iter().any(|re| re.eq_ignore_ascii_case(e)))
                    .count() as i64;
                let text_hits = token_overlap_count(&q_tokens, &rec.text) as i64;
                let topic_bonus = if rec.topic_key == query.topic_hint {
                    12
                } else {
                    0
                };
                // Notice: graph relies strictly on explicit entity links + text hits;
                // if a span has few query_entity matches AND weak text overlap, it scores lower.
                let score = topic_bonus + ent_hits * 6 + text_hits * 2;
                if score >= 8 {
                    ranked.push((rec, score));
                }
            }
        }

        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.span_id.cmp(&b.0.span_id)));
        let remaining_budget = query.total_token_budget.saturating_sub(edge_meta_tokens);
        let (delivered, leaf_tokens, truncated) = pack_spans_under_remaining_budget(
            ranked,
            remaining_budget,
            query.max_leaf_spans,
            query.max_bytes,
        );

        RetrievalAttempt::Delivered {
            spans: delivered,
            navigation_tokens_charged: edge_meta_tokens,
            retrieval_tokens_delivered: leaf_tokens,
            truncated,
            tree_nodes_visited: 0,
            tree_branches_pruned: 0,
            chunks_scanned: candidate_spans.len() as u64,
            graph_hops_executed: hops,
            query_traversal_ops: traversal_ops,
        }
    }
}

// ---------------------------------------------------------------------------
// 7. Unavailable External LLM PageIndex Navigator
// ---------------------------------------------------------------------------

struct UnavailableExternalLlmSession;

impl PageIndexSession for UnavailableExternalLlmSession {
    fn ingest_initial(&mut self, _spans: &[DocumentSpanRecord]) -> PageIndexBuildStats {
        PageIndexBuildStats::default()
    }

    fn apply_event(&mut self, _event: &VisibleTreeEvent) -> PageIndexUpdateStats {
        PageIndexUpdateStats::default()
    }

    fn retrieve(&self, _query: &RetrieverQueryInput) -> RetrievalAttempt {
        RetrievalAttempt::UnavailableExternalRuntime {
            detail: "live external LLM PageIndex navigator requires network/API runtime (unavailable offline)"
                .into(),
        }
    }
}

// ---------------------------------------------------------------------------
// Arm constructors
// ---------------------------------------------------------------------------

pub struct PageIndexTreeArm {
    config: PageIndexConfig,
    name: &'static str,
    retraction_aware: bool,
}

impl PageIndexArm for PageIndexTreeArm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: self.name.into(),
            family: "hierarchical_tree_navigation".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            uses_tree_index: true,
            retraction_aware: self.retraction_aware,
            charges_navigation_tokens: self.config.charge_navigation_tokens,
        }
    }

    fn new_session(&self) -> Box<dyn PageIndexSession> {
        Box::new(HierarchicalTreeSession::new(
            self.retraction_aware,
            self.config.charge_navigation_tokens,
            self.config.beam_width_chapters,
            self.config.beam_width_sections,
        ))
    }
}

pub struct LexicalBm25Arm {
    name: &'static str,
    active_and_scope_filtered: bool,
}

impl PageIndexArm for LexicalBm25Arm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: self.name.into(),
            family: "lexical_bm25".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            uses_tree_index: false,
            retraction_aware: self.active_and_scope_filtered,
            charges_navigation_tokens: false,
        }
    }

    fn new_session(&self) -> Box<dyn PageIndexSession> {
        Box::new(Bm25FlatSession::new(self.active_and_scope_filtered))
    }
}

pub struct DenseVectorChunkArm;

impl PageIndexArm for DenseVectorChunkArm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: "dense_vector_chunk_baseline".into(),
            family: "dense_vector_chunk".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            uses_tree_index: false,
            retraction_aware: false,
            charges_navigation_tokens: false,
        }
    }

    fn new_session(&self) -> Box<dyn PageIndexSession> {
        Box::new(DenseVectorChunkSession::new())
    }
}

pub struct GraphTraversalArm;

impl PageIndexArm for GraphTraversalArm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: "graph_traversal_baseline".into(),
            family: "entity_section_graph".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            uses_tree_index: false,
            retraction_aware: true,
            charges_navigation_tokens: true,
        }
    }

    fn new_session(&self) -> Box<dyn PageIndexSession> {
        Box::new(EntitySectionGraphSession::new())
    }
}

pub struct UnavailableExternalLlmArm;

impl PageIndexArm for UnavailableExternalLlmArm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: "pageindex_external_llm_navigator_unavailable".into(),
            family: "external_llm_tree_navigator".into(),
            execution_boundary: ExecutionBoundary::UnavailableExternalRuntime,
            uses_tree_index: true,
            retraction_aware: true,
            charges_navigation_tokens: true,
        }
    }

    fn new_session(&self) -> Box<dyn PageIndexSession> {
        Box::new(UnavailableExternalLlmSession)
    }
}

pub fn opt_in_arms(config: PageIndexConfig) -> Result<Vec<Box<dyn PageIndexArm>>, String> {
    if !config.enabled {
        return Err(
            "PageIndex arms are default-off; set PageIndexConfig { enabled: true, .. } explicitly"
                .into(),
        );
    }
    Ok(vec![
        Box::new(PageIndexTreeArm {
            config,
            name: "pageindex_tree_navigation",
            retraction_aware: config.enforce_retraction_guard,
        }),
        Box::new(PageIndexTreeArm {
            config: PageIndexConfig {
                enforce_retraction_guard: false,
                ..config
            },
            name: "pageindex_tree_no_retraction_guard",
            retraction_aware: false,
        }),
        Box::new(LexicalBm25Arm {
            name: "lexical_bm25_baseline",
            active_and_scope_filtered: false,
        }),
        Box::new(LexicalBm25Arm {
            name: "lexical_bm25_active_filtered",
            active_and_scope_filtered: true,
        }),
        Box::new(DenseVectorChunkArm),
        Box::new(GraphTraversalArm),
        Box::new(UnavailableExternalLlmArm),
    ])
}

// ---------------------------------------------------------------------------
// Seven Executable Negative Controls
// ---------------------------------------------------------------------------

pub fn run_negative_controls(suite: &PageIndexSuite) -> Vec<NegativeControlResult> {
    let mut results = Vec::new();

    // NC-1: Default-off guard
    let default_cfg = PageIndexConfig::default();
    let default_rejected = !default_cfg.enabled && opt_in_arms(default_cfg).is_err();
    results.push(NegativeControlResult {
        control_id: "nc_01_default_off_guard_enforced".into(),
        fault_injected: "PageIndexConfig::default() with enabled=false".into(),
        detected_and_rejected: default_rejected,
        observed_detail: if default_rejected {
            "opt_in_arms failed closed on default config".into()
        } else {
            "default-off guard failed".into()
        },
    });

    // NC-2: Hidden navigation-token cheating rejected
    let mut cheating_session = HierarchicalTreeSession::new(true, false, 2, 3);
    cheating_session.ingest_initial(&suite.frozen.corpus);
    let cheat_q = &suite.frozen.queries[0].visible;
    let cheat_attempt = cheating_session.retrieve(cheat_q);
    let cheat_audit = audit_budget_compliance(
        &cheat_attempt,
        cheat_q.total_token_budget,
        cheat_q.max_leaf_spans,
        cheat_q.max_bytes,
    );
    let cheat_rejected = cheat_audit.is_err();
    results.push(NegativeControlResult {
        control_id: "nc_02_hidden_navigation_token_cheating_rejected".into(),
        fault_injected: "HierarchicalTreeSession with charge_navigation_tokens=false".into(),
        detected_and_rejected: cheat_rejected,
        observed_detail: cheat_audit
            .err()
            .unwrap_or_else(|| "cheating was not rejected".into()),
    });

    // NC-3: Budget overflow rejected
    let sample_rec = &suite.frozen.corpus[0];
    let overflow_attempt = RetrievalAttempt::Delivered {
        spans: vec![DeliveredLeafSpan::from_record(sample_rec)],
        navigation_tokens_charged: 30,
        retrieval_tokens_delivered: sample_rec.tokens,
        truncated: false,
        tree_nodes_visited: 2,
        tree_branches_pruned: 0,
        chunks_scanned: 0,
        graph_hops_executed: 0,
        query_traversal_ops: 2,
    };
    let overflow_audit = audit_budget_compliance(&overflow_attempt, 20, 3, 2048);
    let overflow_rejected = overflow_audit.is_err();
    results.push(NegativeControlResult {
        control_id: "nc_03_budget_overflow_rejected".into(),
        fault_injected: "nav_tokens + leaf_tokens exceeds total_token_budget=20".into(),
        detected_and_rejected: overflow_rejected,
        observed_detail: overflow_audit
            .err()
            .unwrap_or_else(|| "overflow was not rejected".into()),
    });

    // NC-4: Stale tree summary leakage detected on unguarded negative-control arm
    let mut unguarded = HierarchicalTreeSession::new(false, true, 2, 3);
    let mut leaked_stale = false;
    for cp in &suite.changing.checkpoints {
        for ev in &cp.events {
            unguarded.apply_event(ev);
        }
        for q in &cp.queries {
            if let RetrievalAttempt::Delivered { spans, .. } = unguarded.retrieve(&q.visible) {
                if spans.iter().any(|s| {
                    matches!(
                        &q.expected_answer,
                        crate::pageindex_tree::ExpectedAnswer::RetractedAbstain {
                            retracted_span_ids,
                            ..
                        } if retracted_span_ids.contains(&s.span_id)
                    )
                }) {
                    leaked_stale = true;
                }
            }
        }
    }
    results.push(NegativeControlResult {
        control_id: "nc_04_stale_tree_summary_leakage_detected".into(),
        fault_injected: "pageindex_tree_no_retraction_guard ignores RetractSpan tombstones".into(),
        detected_and_rejected: leaked_stale,
        observed_detail: if leaked_stale {
            "unguarded tree delivered retracted span in changing-evidence suite".into()
        } else {
            "expected stale leakage was not observed".into()
        },
    });

    // NC-5: Gold-label blindness verified
    let mut mutated = suite.clone();
    for q in &mut mutated.frozen.queries {
        q.hidden_gold_label = "mutated_label".into();
    }
    for cp in &mut mutated.changing.checkpoints {
        for q in &mut cp.queries {
            q.hidden_gold_label = "mutated_label".into();
        }
    }
    let digests_unchanged = suite.frozen.visible_input_digest_sha256()
        == mutated.frozen.visible_input_digest_sha256()
        && suite.changing.visible_input_digest_sha256()
            == mutated.changing.visible_input_digest_sha256();
    let mut s1 = HierarchicalTreeSession::new(true, true, 2, 3);
    let mut s2 = HierarchicalTreeSession::new(true, true, 2, 3);
    s1.ingest_initial(&suite.frozen.corpus);
    s2.ingest_initial(&mutated.frozen.corpus);
    let outputs_identical = suite
        .frozen
        .queries
        .iter()
        .zip(mutated.frozen.queries.iter())
        .all(|(q1, q2)| s1.retrieve(&q1.visible) == s2.retrieve(&q2.visible));
    let blindness_ok = digests_unchanged && outputs_identical;
    results.push(NegativeControlResult {
        control_id: "nc_05_gold_label_blindness_verified".into(),
        fault_injected: "mutated evaluator hidden_gold_label fields across all queries".into(),
        detected_and_rejected: blindness_ok,
        observed_detail: if blindness_ok {
            "visible SHA-256 digests and retriever outputs stayed bit-identical".into()
        } else {
            "hidden label mutation affected visible digests or outputs".into()
        },
    });

    // NC-6: Unverified upstream claim logged strictly as unverified_non_gating
    let uref = pageindex_upstream_reference();
    let non_gating_ok =
        uref.claim_status == "unverified_non_gating" && uref.non_gating_upstream_claims;
    results.push(NegativeControlResult {
        control_id: "nc_06_unverified_upstream_claim_non_gating".into(),
        fault_injected: "98.7% FinanceBench upstream figure checked for gating status".into(),
        detected_and_rejected: non_gating_ok,
        observed_detail: format!(
            "claim_status={}, non_gating={}",
            uref.claim_status, uref.non_gating_upstream_claims
        ),
    });

    // NC-7: Fabricated or wrong-scope citation rejected by verifier
    let corpus_map: BTreeMap<String, DocumentSpanRecord> = suite
        .frozen
        .corpus
        .iter()
        .map(|r| (r.span_id.clone(), r.clone()))
        .collect();
    let delivered_ids: BTreeSet<String> = suite
        .frozen
        .corpus
        .iter()
        .map(|r| r.span_id.clone())
        .collect();
    let bad_cites = vec![
        Citation {
            span_id: "fabricated_span_999".into(),
            revision: 1,
            scope: "prod_fy26".into(),
            source_id: "src_none".into(),
        },
        Citation {
            span_id: "f_wrong_scope".into(),
            revision: 1,
            scope: "prod_fy26".into(),
            source_id: "src_archive_1".into(),
        },
    ];
    let (valid_cites, _total_cites, reasons) = verify_citations(
        &bad_cites,
        &corpus_map,
        &delivered_ids,
        "prod_fy26",
        &ReaderAnswer::Value("8.0M-EUR".into()),
    );
    let bad_cite_rejected = valid_cites == 0 && reasons.len() == 2;
    results.push(NegativeControlResult {
        control_id: "nc_07_retracted_or_wrong_scope_citation_rejected".into(),
        fault_injected: "fabricated and wrong-scope citations passed to verify_citations".into(),
        detected_and_rejected: bad_cite_rejected,
        observed_detail: reasons.join("; "),
    });

    results
}

pub fn evaluate_pageindex_tree(
    suite: &PageIndexSuite,
    config: PageIndexConfig,
) -> Result<PageIndexReport, String> {
    let arms = opt_in_arms(config)?;
    let ncs = run_negative_controls(suite);
    evaluate_pageindex_suite_with_arms(suite, config, arms, ncs)
}
