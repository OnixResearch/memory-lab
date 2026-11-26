# Specification: PageIndex hierarchical tree-navigation comparison (#20)

## Requirements

### Requirement: Default-off execution and non-gating upstream claim logging
`PageIndexConfig::default().enabled` MUST be `false`. Calling `evaluate_pageindex_tree` or `opt_in_arms` with default config MUST fail closed with an error. `VectifyAI/PageIndex` (X post `2026-11-21` `2124061350079217710`) MUST be logged in `docs/source-review.md` and report metadata with its `98.7%` FinanceBench claim marked strictly `unverified_non_gating`.

#### Scenario: Default config fails closed
- **WHEN** `evaluate_pageindex_tree(&suite, PageIndexConfig::default())` is called
- **THEN** it returns `Err` without executing comparison arms

### Requirement: Answer-blind retrieval/reader separation and matched total token budgets
Retrievers MUST receive only `RetrieverQueryInput` and visible corpus/tree records without `expected_answer`, `gold_span_ids`, or `hidden_gold_label`. Every local arm MUST pass retrieved `DeliveredLeafSpan` items into the shared `MatchedEvidenceReader` under the identical per-query `total_token_budget`. Tree-navigation arms MUST explicitly charge `navigation_tokens_charged` against `total_token_budget` (`navigation_tokens_charged + retrieval_tokens_delivered <= total_token_budget`).

#### Scenario: Mutating hidden gold labels preserves visible digests and outputs
- **WHEN** `hidden_gold_label` and `expected_answer` fields are mutated in a cloned suite
- **THEN** `RetrieverQueryInput::visible_input_digest_sha256()` and `ReaderInput::visible_input_digest_sha256()` remain identical

#### Scenario: Hidden navigation-token cheating is rejected
- **WHEN** a tree navigator visits tree nodes with `charge_navigation_tokens = false`
- **THEN** the budget auditor detects `tree_nodes_visited > 0 && navigation_tokens_charged == 0` and rejects the run

### Requirement: Multi-arm evaluation across frozen long-doc and changing-evidence suites
`evaluate_pageindex_tree` MUST evaluate all 7 arms (`pageindex_tree_navigation`, `pageindex_tree_no_retraction_guard`, `lexical_bm25_baseline`, `lexical_bm25_active_filtered`, `dense_vector_chunk_baseline`, `graph_traversal_baseline`, and `pageindex_external_llm_navigator_unavailable`) across both `frozen_long_doc` and `changing_evidence` suites, preserving raw observations, explicit denominators (never reporting 0/0 as 100%), and `unavailable_external_runtime` separation.

#### Scenario: Retraction-guarded tree outperforms unguarded tree on changing evidence
- **WHEN** `evaluate_pageindex_tree` runs on `default_pageindex_tree_suite()` with `enabled: true`
- **THEN** `pageindex_tree_navigation` achieves `0` stale leakage and `0` budget violations, while `pageindex_tree_no_retraction_guard` exhibits `stale_leakage.hits > 0`

### Requirement: Deterministic CLI output and byte-identical repeatability
`memory-lab pageindex-tree-benchmark --out NEW_DIR` MUST write `inputs.json`, `results.json`, `summary.md`, and an empty `COMPLETE` marker last, refuse to overwrite an existing directory, emit zero host-local paths, and produce byte-identical outputs across repeated runs.

#### Scenario: Two-run CLI repeatability
- **WHEN** `memory-lab pageindex-tree-benchmark --out <dir1>` and `--out <dir2>` run sequentially
- **THEN** `inputs.json`, `results.json`, `summary.md`, and `COMPLETE` are byte-for-byte identical between `<dir1>` and `<dir2>`
