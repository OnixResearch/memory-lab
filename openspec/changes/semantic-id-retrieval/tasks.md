# Tasks: Phoenix semantic-ID retrieval comparison (#8)

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/semantic-id-retrieval/`.
- [x] Implement deterministic RQ K-means codebook, assignment, collision-safe indexing, eligibility rechecks, decoupled retrieval/reader scoring, and full cost/storage accounting in `src/semantic_id.rs`.
- [x] Implement `semantic-id-retrieval-v1` fixture in `src/semantic_id_fixture.rs`.
- [x] Implement 5 retrieval arms + oracle-evidence diagnostic in `src/semantic_id_adapters.rs`.
- [x] Wire `semantic-id-benchmark --out NEW_DIR` CLI subcommand and JSON/Markdown renderers.
- [x] Add tests for residual/stage-order/collision mechanics, gold-label blindness, withdrawn/wrong-scope rejection, codebook invalidation, storage breakdown, and CLI 2-run determinism.
- [x] Run full validation and retain verified evidence under `evidence/semantic-id-retrieval/`.
