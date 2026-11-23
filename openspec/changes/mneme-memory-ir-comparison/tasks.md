# Tasks: Pinned Mneme & Memory IR comparison (#1, #2, #3)

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/mneme-memory-ir-comparison/`.
- [x] Implement pure domain, independent replay oracle, leakage guards, and decision-impact qualification in `src/mneme_memory_ir.rs`.
- [x] Implement frozen common semantic fragment corpus in `src/mneme_memory_ir_fixture.rs`.
- [x] Implement pinned Mneme/Memory IR contract harnesses, baselines, negative controls, and unavailable native-binary arm in `src/mneme_memory_ir_adapters.rs`.
- [x] Wire `mneme-memory-ir-benchmark --out NEW_DIR` CLI subcommand and deterministic JSON/Markdown renderers.
- [x] Add tests for independent support, citation enforcement, gold-label blindness, reorder invariance, stale-epoch/stale-wrapper detection, workspace isolation, decision-impact rules, and CLI 2-run determinism.
- [x] Run full validation and retain verified evidence under `evidence/mneme-memory-ir-comparison/`.
