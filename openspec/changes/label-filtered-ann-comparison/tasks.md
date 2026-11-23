# Tasks: DYLAN label-filtered ANN comparison (#10)

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/label-filtered-ann-comparison/`.
- [x] Implement feasibility gate, exact f64/f32 oracles, independent doc aggregation, label frequency maps, churn/tombstone tracking, concurrency contention, and non-exhaustive ANN semantics in `src/label_filtered_ann.rs`.
- [x] Implement `label-filtered-ann-v1` fixture in `src/label_filtered_ann_fixture.rs`.
- [x] Implement 5 arms in `src/label_filtered_ann_adapters.rs`.
- [x] Wire `label-filtered-ann-benchmark --out NEW_DIR` CLI subcommand and JSON/Markdown renderers.
- [x] Add tests for feasibility `NO-GO`, precision isolation, doc aggregation, all filter predicates & edge cases, label map & churn tombstones, gold blindness, ANN non-exhaustive absence, and CLI 2-run determinism.
- [x] Run full validation and retain verified evidence under `evidence/label-filtered-ann-comparison/`.
