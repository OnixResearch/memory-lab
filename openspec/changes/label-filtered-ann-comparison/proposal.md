# DYLAN label-filtered ANN comparison against exact cosine and filtered HNSW (#10)

## Why

DYLAN (arXiv 2611.12539, `CUHK-DBGroup/DYLAN`) proposes a CPU label-filtered ANN index using frequency-ordered label partitioning. Before adopting any ANN index for persistent memory, Memory Lab must:
1. Gate feasibility at Mneme's current 512-chunk exact semantic limit with a predeclared crossover threshold—recording `NO-GO` when exact scan already dominates, and explicitly separating larger synthetic scaling tests from production claims.
2. Isolate precision conversion (`exact-f64-cosine` vs `exact-f32-norm-sq-l2`), graph ANN approximation (`filtered-hnsw-baseline`), and label-frequency-ordered ANN (`dylan-label-filtered-ann`) on identical frozen vectors and label filters.
3. Exercise selective containment, overlap, equality, nested AND/OR predicates, absent labels, fewer-than-k, empty eligible sets, skewed/overlapping label distributions, high churn / fixed-live-size turnover with tombstone tracking, external<->internal label maps, random new-label insertion vs frequency-ordered initial build, and serial query access contention.
4. Enforce that ANN NEVER implies exhaustive absence, preserve unsupported/unavailable arms (`unavailable-upstream-dylan-binary`), keep gold labels strictly outside retrievers, and publish `GO`/`NO-GO`/`INCONCLUSIVE` without altering Mneme defaults.

This change implements Memory Lab issue #10 (`label-filtered-ann-v1`).

## What changes

- Add pure deterministic label-filtered ANN comparison domain, Mneme 512-chunk feasibility gate, exact f64 cosine oracle, independent document-level aggregation reference, precision/ANN/filter-planning/churn/concurrency accounting, and ANN non-exhaustive absence tagging (`src/label_filtered_ann.rs`), deterministic multi-regime fixture (`src/label_filtered_ann_fixture.rs`), and 5 arms (`src/label_filtered_ann_adapters.rs`).
- Add CLI subcommand `memory-lab label-filtered-ann-benchmark --out NEW_DIR` writing deterministic `inputs.json`, `results.json`, `summary.md`, and empty `COMPLETE` last.
- Add tests for Mneme 512-chunk `NO-GO` feasibility gate, exact f64 vs f32 isolation, independent doc aggregation, all filter predicates & edge cases, label frequency map & churn tombstones, serial query contention, gold-label blindness, ANN non-exhaustive absence, and CLI 2-run determinism.
- Retain deterministic evidence under `evidence/label-filtered-ann-comparison/`.
