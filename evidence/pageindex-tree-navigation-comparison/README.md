# Pinned PageIndex Hierarchical Tree-Navigation Comparison Evidence (Issue #20)

This directory retains deterministic local verification outputs for the
default-off `pageindex-tree-navigation-v1` suite (preserving all prior suites,
lockfiles, and retained evidence bundles untouched).

- Related work reference: `VectifyAI/PageIndex`, X post `2026-11-21`
  `2124061350079217710` (`https://x.com/swadeshkumar_/status/2124061350079217710`).
  The upstream `98.7%` FinanceBench claim is logged strictly as
  `unverified_non_gating`; no upstream source code was copied into Memory Lab
  and no upstream commit SHA was fabricated.
- Honest execution boundary:
  - `default_off_harness = true` (`PageIndexConfig::default().enabled == false`)
  - `physical_telemetry_status = "unavailable"`
  - Strict `#4` answer-blind retrieval/reader separation (`MatchedEvidenceReader`,
    `deterministic-citation-reader-v1`, visible-input SHA-256 digests) and
    matched total token budgets (`navigation_tokens_charged + retrieval_tokens_delivered <= total_token_budget`).
  - Offline runs execute 6 `bounded_contract_harness` arms
    (`pageindex_tree_navigation`, `pageindex_tree_no_retraction_guard`,
    `lexical_bm25_baseline`, `lexical_bm25_active_filtered`,
    `dense_vector_chunk_baseline`, `graph_traversal_baseline`) across both
    `frozen_long_doc` and `changing_evidence` suites, alongside 7 executable
    negative controls.
  - Live external LLM tree navigation remains explicitly separated as
    `unavailable_external_runtime`
    (`pageindex_external_llm_navigator_unavailable`).

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab pageindex-tree-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty 0-byte completion marker written last.
