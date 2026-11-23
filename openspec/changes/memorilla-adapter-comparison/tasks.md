# Tasks: Pinned Memorilla learned-memory-token adapter (#16)

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/memorilla-adapter-comparison/`.
- [x] Implement pure domain, corpus-only prep SHA-256 boundary, re-encoding/amortization accounting, capability matrix, and independent oracle in `src/memorilla_adapter.rs`.
- [x] Implement changing-evidence corpus fixture in `src/memorilla_adapter_fixture.rs`.
- [x] Implement static-tokens, reencode-on-change, synthetic controls, and unavailable live `Memorilla-Qwen3-8B` arms in `src/memorilla_adapter_adapters.rs`.
- [x] Wire `memorilla-adapter-benchmark --out NEW_DIR` CLI subcommand and deterministic JSON/Markdown renderers.
- [x] Add tests verifying corpus-only prep blindness, static-vs-reencode staleness/cost tradeoff, capability honesty, gold-label blindness, unavailable vs unknown separation, and CLI 2-run determinism.
- [x] Run full validation and retain verified evidence under `evidence/memorilla-adapter-comparison/`.
