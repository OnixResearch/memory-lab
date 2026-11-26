# Design: PageIndex hierarchical tree-navigation comparison (#20)

## Architecture

### Pure Functional Core (`src/pageindex_tree.rs`, `src/pageindex_tree_fixture.rs`, `src/pageindex_tree_adapters.rs`)

Strictly `#![forbid(unsafe_code)]`, zero external crates, zero filesystem/clock/env/network I/O, zero global mutable state, zero float `.max()`/`.min()` calls (all floats guarded by `ensure_finite`, all ratios guarded against zero denominators returning `Option<f64>`).

1. **Default-Off Guard (`PageIndexConfig`):**
   - `PageIndexConfig::default()` sets `enabled = false`, `enforce_retraction_guard = true`, `charge_navigation_tokens = true`, `beam_width_chapters = 2`, `beam_width_sections = 3`.
   - `evaluate_pageindex_tree` and `opt_in_arms` fail closed (`Err`) unless `config.enabled == true`.

2. **Strict `#4` Answer-Blind Retrieval / Reader Separation:**
   - `DocumentSpanRecord` and `VisibleTreeEvent` carry ONLY document structure (`doc_id`, `chapter_id`, `chapter_title`, `section_id`, `section_title`), `revision`, `scope`, `source_id`, `topic_key`, `text`, `tokens`, `bytes`, `status`, `entities`, `cross_ref_sections`, `supersedes`, and `cluster_id`.
   - `RetrieverQueryInput` contains ONLY `query_id`, `question_text`, `topic_hint`, `target_scope`, `query_entities`, `total_token_budget`, `max_leaf_spans`, `max_bytes`.
   - `DeliveredLeafSpan` delivered to `MatchedEvidenceReader` omits internal `status` and evaluator gold fields so the reader faithfully reflects stale/retracted or wrong-scope spans if a retriever erroneously delivers them.
   - `RetrieverQueryInput::visible_input_digest_sha256()` and `ReaderInput::visible_input_digest_sha256()` hash ONLY adapter/reader-visible fields; mutating evaluator gold answers or `hidden_gold_label` never changes any visible digest or arm output.
   - Independently authored replay oracles (`oracle_frozen_answer`, `oracle_changing_answer`) compute gold answers directly from the corpus/event stream without calling any retriever or reader implementation.

3. **Matched Total Token Budget (`navigation_tokens_charged + retrieval_tokens_delivered <= total_token_budget`):**
   - Every arm shares the exact per-query `total_token_budget`, `max_leaf_spans`, `max_bytes`, and `MatchedEvidenceReader` (`deterministic-citation-reader-v1`).
   - Tree navigation explicitly charges `navigation_tokens_charged` for every chapter/section summary and routing prompt inspected during top-down beam traversal, leaving `total_token_budget - navigation_tokens_charged` for delivered leaf spans.
   - Graph traversal explicitly charges `navigation_tokens_charged` for traversed graph edge-header metadata tokens.
   - Flat lexical BM25 and dense vector chunk baselines charge `0` navigation tokens, allocating the full `total_token_budget` to delivered leaf spans.
   - The budget auditor verifies `navigation_tokens_charged + retrieval_tokens_delivered <= total_token_budget` and rejects uncharged tree traversal (`tree_nodes_visited > 0 && navigation_tokens_charged == 0`).

4. **Seven Comparison Arms (6 `bounded_contract_harness` + 1 `unavailable_external_runtime`):**
   - `pageindex_tree_navigation`: Hierarchical `Root -> Chapter -> Section -> LeafSpan` index with retraction-aware node tombstones (updating section/chapter summaries on `SupersedeSpan` / `RetractSpan`) and deterministic top-down beam traversal with explicit navigation-token accounting.
   - `pageindex_tree_no_retraction_guard`: Negative control using the same tree traversal without retraction-tombstone updates on node summaries or leaf filtering, exposing stale-summary poisoning and retracted-leaf leakage.
   - `lexical_bm25_baseline`: Flat Okapi BM25 (`k1=1.2`, `b=0.75`) over leaf span texts without tree hierarchy or retraction tombstones (`0` navigation tokens).
   - `lexical_bm25_active_filtered`: Flat Okapi BM25 (`k1=1.2`, `b=0.75`) filtering to `Active` in-scope leaf spans (`0` navigation tokens), isolating the structural tree-context vs flat-text tradeoff from retraction filtering.
   - `dense_vector_chunk_baseline`: Flat 64-dimensional normalized `f64` semantic+trigram chunk embeddings ranked by cosine similarity without tree hierarchy or retraction tombstones (`0` navigation tokens).
   - `graph_traversal_baseline`: Deterministic entity-and-section graph with typed `IN_SECTION`, `MENTIONS`, `CROSS_REF`, and `SUPERSEDES` edges, active-edge retraction filtering, and 2-hop graph expansion with explicit edge-metadata token accounting.
   - `pageindex_external_llm_navigator_unavailable`: Explicit `unavailable_external_runtime` boundary marker for live external LLM tree-navigation APIs.

5. **Seven Executable Negative Controls:**
   - `nc_01_default_off_guard_enforced`
   - `nc_02_hidden_navigation_token_cheating_rejected`
   - `nc_03_budget_overflow_rejected`
   - `nc_04_stale_tree_summary_leakage_detected`
   - `nc_05_gold_label_blindness_verified`
   - `nc_06_unverified_upstream_claim_non_gating`
   - `nc_07_retracted_or_wrong_scope_citation_rejected`

### Imperative Shell (`src/render_pageindex_tree.rs`, `src/main.rs`)

- CLI subcommand: `memory-lab pageindex-tree-benchmark --out NEW_DIRECTORY`.
- Writes deterministic `inputs.json`, `results.json`, `summary.md`, and empty 0-byte `COMPLETE` marker last; refuses to overwrite existing directories; emits zero host-local paths.
