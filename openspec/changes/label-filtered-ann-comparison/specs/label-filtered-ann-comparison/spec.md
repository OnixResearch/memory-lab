# DYLAN label-filtered ANN comparison requirements

## ADDED Requirements

### Requirement: Feasibility-gated label-filtered ANN comparison isolates precision, ANN, churn, and concurrency effects

The harness SHALL gate feasibility at Mneme's 512-chunk exact limit (`NO-GO` when below crossover), compare `exact-f64-cosine`, `exact-f32-norm-sq-l2`, `filtered-hnsw-baseline`, `dylan-label-filtered-ann`, and `unavailable-upstream-dylan-binary` on identical frozen vectors and label filters, preserve exact filtered and document-level aggregation oracles, and enforce non-exhaustive ANN empty semantics and gold-label blindness.

#### Scenario: Feasibility gate, filter selectivity, churn, and non-exhaustive absence are verified

- **GIVEN** `label-filtered-ann-v1` containing a 512-chunk feasibility gate plus a synthetic scaling workload with containment, overlap, equality, nested AND/OR, absent-label, fewer-than-k, empty-set, churn/tombstone, and concurrent-query regimes
- **WHEN** `memory-lab label-filtered-ann-benchmark --out NEW_DIR` runs
- **THEN** the Mneme 512-chunk feasibility gate SHALL record `NO-GO` without modifying Mneme defaults
- **AND** `exact-f32-norm-sq-l2`, `filtered-hnsw-baseline`, and `dylan-label-filtered-ann` SHALL report chunk Recall@k, document Recall@k, citation relevance, logical p50/p95/p99 query ops, tombstone growth, label-map ordering, and serial-access contention
- **AND** empty ANN results SHALL be tagged `ann_non_exhaustive_empty` and SHALL NEVER claim exhaustive absence
- **AND** `unavailable-upstream-dylan-binary` SHALL report `Unavailable` distinctly from empty results
