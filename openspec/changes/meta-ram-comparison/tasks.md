# Tasks: Meta RAM Self-Improving Memory evaluation (#14)

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/meta-ram-comparison/`.
- [x] Implement pure domain, discover/demonstrate/distill phase accounting, 2x2 harness-vs-distilled attribution decomposition, independent oracle, and visible-input SHA-256 guards in `src/meta_ram.rs`.
- [x] Implement disjoint development/selection/final correction-and-retraction episodes in `src/meta_ram_fixture.rs`.
- [x] Implement factorized 2x2 RAM contract arms, synthetic controls, and unavailable live distilled-weights arm in `src/meta_ram_adapters.rs`.
- [x] Wire `meta-ram-benchmark --out NEW_DIR` CLI subcommand and deterministic JSON/Markdown renderers.
- [x] Add tests verifying harness-vs-distilled attribution decomposition, disjoint split enforcement, RSI Lab ownership boundary, gold-label blindness, unavailable vs unknown separation, and CLI 2-run determinism.
- [x] Run full validation and retain verified evidence under `evidence/meta-ram-comparison/`.
