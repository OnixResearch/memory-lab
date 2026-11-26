# Tasks: PageIndex hierarchical tree-navigation comparison (#20)

1. [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/pageindex-tree-navigation-comparison/` and register in `openspec/README.md`.
2. [x] Update `docs/source-review.md` with `VectifyAI/PageIndex` (X post `2026-11-21` `2124061350079217710`) keeping its `98.7%` FinanceBench claim strictly `unverified_non_gating`.
3. [x] Implement `src/pageindex_tree.rs` (default-off `PageIndexConfig`, `#4` answer-blind `RetrieverQueryInput` & `ReaderInput` with SHA-256 visible digests, independent frozen & changing-evidence replay oracles, shared `MatchedEvidenceReader`, citation verifier, navigation-token budget auditor, and metrics).
4. [x] Implement `src/pageindex_tree_fixture.rs` (`pageindex_tree_suite_for_seed(seed)` and `default_pageindex_tree_suite()` covering frozen long-document multi-section retrieval and multi-checkpoint changing evidence).
5. [x] Implement `src/pageindex_tree_adapters.rs` (hierarchical tree index with retraction-aware node tombstones & explicit nav-token accounting, unguarded negative control tree, flat Okapi BM25 baseline + active-filtered BM25, 64-dim dense vector chunk baseline, entity/section graph traversal baseline, `unavailable_external_runtime` arm, and 7 executable negative controls).
6. [x] Implement `src/render_pageindex_tree.rs` and wire `pageindex-tree-benchmark --out NEW_DIR` in `src/main.rs` and `src/lib.rs`.
7. [x] Add `tests/pageindex_tree.rs` (including multi-seed, negative controls, and answer-blindness tests) and CLI tests in `tests/cli.rs`; update `README.md`.
8. [x] Verify on `spark-6d1b` (`cargo fmt --check`, `cargo clippy`, `cargo test --all-targets`, `--doc`, 2-run byte-identical CLI output, `nix flake check`), retain evidence under `evidence/pageindex-tree-navigation-comparison/`, and ping `@memlab-20-verifier`.
