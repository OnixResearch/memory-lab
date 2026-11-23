# Tasks: Pinned Cognee Postgres/pgvector adapter (#17)

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/cognee-adapter-comparison/`.
- [x] Implement pure domain, capability matrix, runtime-dependency disclosure, upstream-claim isolation, independent lab oracle, and stage cost accounting in `src/cognee_adapter.rs`.
- [x] Implement company-ontology changing-evidence fixture in `src/cognee_adapter_fixture.rs`.
- [x] Implement primary no-ontology Cognee contract arm, RDF-ontology contract arm, synthetic controls, and unavailable live Postgres/pgvector runtime arm in `src/cognee_adapter_adapters.rs`.
- [x] Wire `cognee-adapter-benchmark --out NEW_DIR` CLI subcommand and deterministic JSON/Markdown renderers.
- [x] Add tests verifying capability honesty, lab-oracle authority vs upstream BEAM/LoCoMo claims, non-Postgres/hosted-model dependency flags, retries/failed work accounting, gold-label blindness, unavailable vs unknown separation, and CLI 2-run determinism.
- [x] Run full validation and retain verified evidence under `evidence/cognee-adapter-comparison/`.
