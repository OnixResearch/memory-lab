# Pinned PageIndex Tree-Navigation vs Lexical, Vector & Graph Baselines (#20)

- Suite: `pageindex-tree-navigation-v1` (seed `20`; `default_off_harness=true`, `opt_in_enabled=true`)
- Related work: `VectifyAI/PageIndex` (X post `2026-11-21` `2124061350079217710`; claimed FinanceBench `98.7% (unverified_non_gating)` — `unverified_non_gating`)
- Matched reader: `deterministic-citation-reader-v1` | Physical telemetry: `unavailable`
- Visible-input SHA-256 digests: frozen=`3f2ad1c307e2d10acb786f0af4f4d183294cd61b1ee4dbccdb67e8699c0a83de` | changing=`515abedc6bd092ecb8f3e374572d535da1a8092a306dc85d7a925bbfe4ea8592`

## Frozen Long-Document Multi-Section Retrieval

| Arm | Boundary | Grounded Acc | Answer Acc | Recall | Section Disambig | Cite Valid | Nav Tokens | Leaf Tokens | Total / Budget | Violations |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `pageindex_tree_navigation` | `bounded_contract_harness` | 7/8 | 7/8 | 5/6 | 2/2 | 5/5 | 601 | 65 | 666/1558 | 0 |
| `pageindex_tree_no_retraction_guard` | `bounded_contract_harness` | 7/8 | 7/8 | 5/6 | 2/2 | 5/5 | 601 | 65 | 666/1558 | 0 |
| `lexical_bm25_baseline` | `bounded_contract_harness` | 4/8 | 4/8 | 4/6 | 1/2 | 7/8 | 0 | 108 | 108/1558 | 0 |
| `lexical_bm25_active_filtered` | `bounded_contract_harness` | 5/8 | 5/8 | 4/6 | 1/2 | 7/7 | 0 | 97 | 97/1558 | 0 |
| `dense_vector_chunk_baseline` | `bounded_contract_harness` | 4/8 | 4/8 | 3/6 | 0/2 | 4/5 | 0 | 144 | 144/1558 | 0 |
| `graph_traversal_baseline` | `bounded_contract_harness` | 7/8 | 7/8 | 5/6 | 2/2 | 5/5 | 128 | 62 | 190/1558 | 0 |
| `pageindex_external_llm_navigator_unavailable` | `unavailable_external_runtime` | 0/8 | 0/8 | n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) | 0 | 0 | 0/1558 | 0 |

## Changing-Evidence (Correction + Retraction) Suite

| Arm | Grounded Acc | Answer Acc | Corr Refresh | Retract Abstain | Stale Leakage | Preservation | Cite Valid | Nav Tokens | Leaf Tokens | Total / Budget |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `pageindex_tree_navigation` | 15/15 | 15/15 | 3/3 | 3/3 | 0/6 | 7/7 | 12/12 | 571 | 116 | 687/3300 |
| `pageindex_tree_no_retraction_guard` | 9/15 | 9/15 | 0/3 | 0/3 | 6/6 | 7/7 | 10/17 | 690 | 163 | 853/3300 |
| `lexical_bm25_baseline` | 9/15 | 9/15 | 0/3 | 0/3 | 6/6 | 7/7 | 10/16 | 0 | 153 | 153/3300 |
| `lexical_bm25_active_filtered` | 13/15 | 13/15 | 1/3 | 3/3 | 0/6 | 7/7 | 10/10 | 0 | 97 | 97/3300 |
| `dense_vector_chunk_baseline` | 8/15 | 8/15 | 0/3 | 0/3 | 6/6 | 7/7 | 10/16 | 0 | 153 | 153/3300 |
| `graph_traversal_baseline` | 15/15 | 15/15 | 3/3 | 3/3 | 0/6 | 7/7 | 12/12 | 264 | 116 | 380/3300 |
| `pageindex_external_llm_navigator_unavailable` | 0/15 | 0/15 | n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) | 0 | 0 | 0/3300 |

## Traversal & Index Accounting

| Arm | Suite | Tree Nodes Visited | Branches Pruned | Chunks Scanned | Graph Hops | Build Ops | Update/Tombstone Ops | Traversal Ops |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `pageindex_tree_navigation` | `frozen` | 66 | 40 | 0 | 0 | 35 | 0 | 83 |
| `pageindex_tree_navigation` | `changing` | 71 | 47 | 0 | 0 | 0 | 134 | 87 |
| `pageindex_tree_no_retraction_guard` | `frozen` | 66 | 40 | 0 | 0 | 35 | 0 | 83 |
| `pageindex_tree_no_retraction_guard` | `changing` | 87 | 46 | 0 | 0 | 0 | 104 | 115 |
| `lexical_bm25_baseline` | `frozen` | 0 | 0 | 96 | 0 | 161 | 0 | 96 |
| `lexical_bm25_baseline` | `changing` | 0 | 0 | 115 | 0 | 0 | 625 | 115 |
| `lexical_bm25_active_filtered` | `frozen` | 0 | 0 | 88 | 0 | 161 | 0 | 88 |
| `lexical_bm25_active_filtered` | `changing` | 0 | 0 | 75 | 0 | 0 | 630 | 75 |
| `dense_vector_chunk_baseline` | `frozen` | 0 | 0 | 96 | 0 | 768 | 0 | 6144 |
| `dense_vector_chunk_baseline` | `changing` | 0 | 0 | 115 | 0 | 0 | 640 | 7360 |
| `graph_traversal_baseline` | `frozen` | 0 | 0 | 17 | 32 | 43 | 0 | 37 |
| `graph_traversal_baseline` | `changing` | 0 | 0 | 24 | 66 | 0 | 43 | 48 |
| `pageindex_external_llm_navigator_unavailable` | `frozen` | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `pageindex_external_llm_navigator_unavailable` | `changing` | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

## Executable Negative Controls

| Control | Detected | Detail |
| --- | --- | --- |
| `nc_01_default_off_guard_enforced` | `true` | opt_in_arms failed closed on default config |
| `nc_02_hidden_navigation_token_cheating_rejected` | `true` | hidden navigation-token cheating detected: tree_nodes_visited > 0 with navigation_tokens_charged == 0 |
| `nc_03_budget_overflow_rejected` | `true` | total token budget exceeded: nav(30) + leaf(14) = 44 > 20 |
| `nc_04_stale_tree_summary_leakage_detected` | `true` | unguarded tree delivered retracted span in changing-evidence suite |
| `nc_05_gold_label_blindness_verified` | `true` | visible SHA-256 digests and retriever outputs stayed bit-identical |
| `nc_06_unverified_upstream_claim_non_gating` | `true` | claim_status=unverified_non_gating, non_gating=true |
| `nc_07_retracted_or_wrong_scope_citation_rejected` | `true` | fabricated_citation:fabricated_span_999; stale_or_retracted_citation:f_wrong_scope:wrong_scope |

Zero denominators are reported as `n/a (0 eligible)`, never 100%. Navigation tokens are explicitly charged against the shared per-query `total_token_budget` (`navigation_tokens_charged + retrieval_tokens_delivered <= total_token_budget`). `VectifyAI/PageIndex`'s `98.7%` FinanceBench figure is strictly `unverified_non_gating`. Live external LLM tree navigation remains explicitly separated as `unavailable_external_runtime` and emits no physical hardware/API telemetry (`unavailable`). A run is complete only when `COMPLETE` is present.
