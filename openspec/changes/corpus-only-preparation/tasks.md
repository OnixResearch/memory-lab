# Tasks: Corpus-only preparation comparison (#9)

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/corpus-only-preparation/`.
- [x] Implement two-phase corpus-only preparation domain, SHA-256 artifact binding, preregistered budget grid, executable-vs-rubric verification, and amortization/break-even engine in `src/corpus_prep.rs`.
- [x] Implement frozen mini-repository snapshot and disjoint cohorts in `src/corpus_prep_fixture.rs`.
- [x] Implement 5 preparation arms in `src/corpus_prep_adapters.rs`.
- [x] Wire `corpus-prep-benchmark --out NEW_DIR` CLI subcommand and JSON/Markdown renderers.
- [x] Add tests for Phase-1 blindness to questions/gold, failed-prep cost charging, break-even amortization math, executable-vs-rubric separation, and CLI 2-run determinism.
- [x] Run full validation and retain verified evidence under `evidence/corpus-only-preparation/`.
