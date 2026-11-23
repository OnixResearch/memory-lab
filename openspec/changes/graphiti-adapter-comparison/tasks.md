# Tasks: Pinned Graphiti adapter and Relate swap (#11)

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/graphiti-adapter-comparison/`.
- [x] Implement pure domain, capability matrix, Relate statement compatibility screening, Neo4j-vs-Relate diff, independent oracle, and stage cost accounting in `src/graphiti_adapter.rs`.
- [x] Implement authored changing-evidence fixture and Relate compatibility templates in `src/graphiti_adapter_fixture.rs`.
- [x] Implement pinned Graphiti-on-Neo4j, raw-extraction, Graphiti-on-Relate, synthetic/reference controls, and unavailable live runtime arms in `src/graphiti_adapter_adapters.rs`.
- [x] Wire `graphiti-adapter-benchmark --out NEW_DIR` CLI subcommand and deterministic JSON/Markdown renderers.
- [x] Add tests covering capability matrix, Relate compatibility screening, Neo4j-vs-Relate observation diff, conflict mismatch visibility, gold-label blindness, unavailable vs unknown separation, and CLI 2-run determinism.
- [x] Run full validation and retain verified evidence under `evidence/graphiti-adapter-comparison/`.
