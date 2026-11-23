# DYLAN Label-Filtered ANN Comparison Report (#10)

Suite: `label-filtered-ann-v1` (synthetic scaling test: `true`).
Mneme 512-chunk Feasibility Gate: **NO-GO** (`mneme_chunk_limit_512_below_crossover_2048_exact_scan_dominates_index_build_and_maintenance`; Mneme defaults changed: `false`).
Synthetic Scaling Verdict: **INCONCLUSIVE**.
Physical CPU latency & RSS: `unavailable_in_deterministic_offline_harness_upstream_cpp_binary_not_executed`.
Concurrent readers modeled: `4`.

| Arm | Chunk Recall@k | Doc Recall@k | Pre-Churn | Post-Churn | p50/p95/p99 Ops | Concurrent Ops | Tombstones | Serial Only | Unavailable |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| exact-f64-cosine | 27/27 | 21/21 | 19/19 | 8/8 | 48/48/48 | 480 | 0 (0bp) | false | 0 |
| exact-f32-norm-sq-l2 | 27/27 | 21/21 | 19/19 | 8/8 | 48/48/48 | 480 | 0 (0bp) | false | 0 |
| filtered-hnsw-baseline | 18/27 | 16/21 | 15/19 | 3/8 | 18/18/18 | 180 | 8 (1428bp) | false | 0 |
| dylan-label-filtered-ann | 26/27 | 21/21 | 18/19 | 8/8 | 8/28/28 | 436 | 8 (1428bp) | true | 0 |
| unavailable-upstream-dylan-binary | 0/27 | 0/21 | 0/19 | 0/8 | 0/0/0 | 0 | 0 (0bp) | true | 10 |

ANN empty results are always tagged `ann_non_exhaustive_empty` and never imply exhaustive absence. Mneme defaults remain unchanged.
