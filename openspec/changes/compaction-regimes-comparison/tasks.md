# Tasks: Compaction regimes comparison

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/compaction-regimes-comparison/`.
- [x] Implement pure compaction comparison domain, independent oracle, fixed reader separation, and budget/overhead accounting in `src/compaction.rs`.
- [x] Implement canonical `compaction-regimes-v1` fixture in `src/compaction_fixture.rs`.
- [x] Implement 5 compaction arms in `src/compaction_adapters.rs`.
- [x] Wire `compaction-benchmark --out NEW_DIR` CLI subcommand and JSON/Markdown renderers.
- [x] Add unit, negative-control, budget-overflow, retraction-fidelity, decoupled retrieval/reader, and CLI 2-run determinism tests.
- [x] Run full validation and retain verified evidence under `evidence/compaction-regimes-comparison/`.
