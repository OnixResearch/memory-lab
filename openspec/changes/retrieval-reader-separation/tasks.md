# Tasks: Retrieval and reader separation

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/retrieval-reader-separation/`.
- [x] Implement pure retrieval/reader separation domain, citation verifier, visible-input SHA-256 digests, and decoupled metrics in `src/retrieval_reader.rs`.
- [x] Implement canonical `retrieval-reader-separation-v1` fixture in `src/retrieval_reader_fixture.rs`.
- [x] Implement decoupled retrievers, readers, oracle-evidence arm, exposure/diversity controls, and unavailable/budget-exhausted arms in `src/retrieval_reader_adapters.rs`.
- [x] Wire `retrieval-reader-benchmark --out NEW_DIR` CLI subcommand and JSON/Markdown renderers.
- [x] Add tests for gold-label invariance, oracle contract parity, fabricated/stale/wrong-scope citation rejection, fixed-answer reader detection, candidate-isolated scoring permutation invariance, and CLI 2-run determinism.
- [x] Run full validation and retain verified evidence under `evidence/retrieval-reader-separation/`.
