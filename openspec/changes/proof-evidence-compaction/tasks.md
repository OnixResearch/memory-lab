# Tasks: Deterministic proof-evidence compaction (#7)

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/proof-evidence-compaction/`.
- [x] Implement pure domain, independent fixture oracle, dependency/environment retraction, declarative typed selector, and authoritative checker gate in `src/proof_evidence.rs`.
- [x] Implement `proof-evidence-compaction-v1` fixture in `src/proof_evidence_fixture.rs`.
- [x] Implement 6 compaction arms in `src/proof_evidence_adapters.rs`.
- [x] Wire `proof-evidence-benchmark --out NEW_DIR` CLI subcommand and JSON/Markdown renderers.
- [x] Add tests for stale diagnostics, lemma dependency invalidation, branch isolation, untrusted-summary refusal, mandatory overflow, typed-selector negative controls, and CLI 2-run determinism.
- [x] Run full validation and retain verified evidence under `evidence/proof-evidence-compaction/`.
