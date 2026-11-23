# Tasks: Pinned Memento case-bank adapter (#13)

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/memento-casebank-comparison/`.
- [x] Implement pure domain, default-off descriptor, capability matrix, withdrawn-claim resurfacing metric, independent oracle, and stage accounting in `src/memento_casebank.rs`.
- [x] Implement authored case-bank changing-evidence fixture in `src/memento_casebank_fixture.rs`.
- [x] Implement non-parametric Memento contract arm, deferred parametric Q arm, synthetic controls, and unavailable live Python runtime arm in `src/memento_casebank_adapters.rs`.
- [x] Wire `memento-casebank-benchmark --out NEW_DIR` CLI subcommand and deterministic JSON/Markdown renderers.
- [x] Add tests verifying default-off flag, withdrawn-claim resurfacing detection, capability matrix honesty, gold-label blindness, unavailable vs unknown separation, and CLI 2-run determinism.
- [x] Run full validation and retain verified evidence under `evidence/memento-casebank-comparison/`.
