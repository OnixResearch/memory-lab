# Compare pinned PageIndex hierarchical tree-navigation adapter against lexical, vector, and graph baselines under matched budgets (#20, default-off)

## Why

Vectorless hierarchical tree-navigation RAG — exemplified by `VectifyAI/PageIndex` (logged via X post `2026-11-21` `2124061350079217710` by `@swadeshkumar_`) — builds a chunkless document-section tree index (`root -> chapters -> sections -> leaf spans`) with structural metadata and node summaries, navigating parent-to-child branches rather than performing flat top-k similarity search over chunks.

Evaluating this pattern honestly in Memory Lab requires two controls missing from informal benchmarks:
1. **Strict matched total token budgets (`navigation_tokens_charged + retrieval_tokens_delivered <= total_token_budget`)**: tree-navigation routing prompts and internal node summaries consume tokens out of the same shared budget as retrieved leaf spans; hiding navigation tokens would inflate effective context compared to zero-navigation-token lexical/vector baselines.
2. **Changing evidence (correction + retraction) under `#4` answer-blind retrieval/reader separation**: when assertions in long documents are corrected or retracted, internal chapter/section summaries must propagate retraction tombstones or they poison tree routing with stale claims (`pageindex_tree_no_retraction_guard`), while retrievers and the matched reader must never see gold answers, expected labels, or future checkpoints.

Upstream claims for `VectifyAI/PageIndex` (including the cited `98.7%` FinanceBench figure) remain strictly `unverified_non_gating`. Issue `#20` adds a **default-off** (`PageIndexConfig::default().enabled == false`), deterministic, pure-Rust bounded contract harness comparing hierarchical tree navigation against flat Okapi BM25, dense vector chunk retrieval, and entity/section graph traversal across both frozen long-document multi-section retrieval and changing-evidence suites.

## Honest Execution Boundary

- Offline runs execute pure dependency-free Rust **bounded contract harnesses** (`execution_boundary = "bounded_contract_harness"`) feeding all retrieved leaf spans into a single shared answer-blind `MatchedEvidenceReader` (`deterministic-citation-reader-v1`) under identical total token budgets.
- Live external LLM tree-navigation execution (`pageindex_external_llm_navigator_unavailable`) remains explicitly separated as `unavailable_external_runtime`, and physical wall-clock/VRAM/API-cost telemetry stays explicitly `unavailable`.
- No upstream `VectifyAI/PageIndex` source code is copied into this repository, no upstream commit SHA is fabricated, and its `98.7%` FinanceBench claim is strictly `unverified_non_gating`.
- `PageIndexConfig::default()` sets `enabled = false`. All prior suites, `Cargo.toml`, `Cargo.lock`, `flake.nix`, `flake.lock`, and all prior `evidence/` directories remain completely untouched.

## What changes

- Log `VectifyAI/PageIndex` (X post `2026-11-21` `2124061350079217710`) in `docs/source-review.md` as related work with its `98.7%` FinanceBench claim tagged strictly `unverified_non_gating`.
- Add pure deterministic domain, default-off configuration guard, strict `#4` answer-blind `RetrieverQueryInput` / `ReaderInput` with visible-input SHA-256 digests, independent frozen & changing-evidence replay oracles, shared `MatchedEvidenceReader`, citation verifier, explicit navigation-token budget auditor, and 7 executable negative controls in `src/pageindex_tree.rs`.
- Add deterministic multi-seed fixture generator (`pageindex_tree_suite_for_seed(seed)` and `default_pageindex_tree_suite()`) covering frozen long-document multi-section retrieval (`SectionContextDisambiguation`, `ParaphraseCrossChapter`, `ExactIdentifierLookup`, `MultiHopEntitySection`, `TightBudgetTradeoff`, `MissingUnanswered`, `WrongScopeDistractor`) and multi-checkpoint changing-evidence (`CorrectedFact`, `RetractedFact`, `UnaffectedFact`, `MissingFact`, `ConflictFact`, `CrossSectionCorrection`) in `src/pageindex_tree_fixture.rs`.
- Add 7 comparison arms (`pageindex_tree_navigation`, `pageindex_tree_no_retraction_guard`, `lexical_bm25_baseline`, `lexical_bm25_active_filtered`, `dense_vector_chunk_baseline`, `graph_traversal_baseline`, `pageindex_external_llm_navigator_unavailable`) and executable negative controls in `src/pageindex_tree_adapters.rs`.
- Add deterministic JSON/Markdown renderer in `src/render_pageindex_tree.rs` and wire `memory-lab pageindex-tree-benchmark --out NEW_DIR` in `src/main.rs` and `src/lib.rs`.
- Add unit, multi-seed, negative-control, and CLI repeatability tests (`tests/pageindex_tree.rs`, `tests/cli.rs`), update `README.md` and `openspec/README.md`, and retain 2-run byte-identical evidence under `evidence/pageindex-tree-navigation-comparison/`.
