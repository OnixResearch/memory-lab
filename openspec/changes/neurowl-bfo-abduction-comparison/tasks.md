# Tasks: NeurOWL ontology abduction + BFO SNAP/SPAN separation (#24)

1. [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/neurowl-bfo-abduction-comparison/` and register in `openspec/README.md`.
2. [x] Log `arXiv:2607.15776` and BFO SNAP/SPAN in `docs/source-review.md` strictly as `unverified_non_gating` related work beside `#12`.
3. [x] Implement `src/neurowl_bfo.rs` (default-off `NeurowlBfoConfig`, BFO SNAP/SPAN categories, `DeductiveRule` + `CandidateBridgeAxiom`, independent correction-abduction and bitemporal replay oracles, visible-input SHA-256 digests, and accounting).
4. [x] Implement `src/neurowl_bfo_fixture.rs` (correction-abduction and `#12` delayed-evidence bitemporal suites covering premise supersession, conjunctive single-premise denial, fresh-premise re-abduction, unsound/disjoint abduction rejection, silent occurrent overwrite blocking, audit-lineage annotation, valid-time truncation, withdrawal, and policy erasure).
5. [x] Implement `src/neurowl_bfo_adapters.rs` (6 comparison arms + 8 executable negative controls).
6. [x] Implement `src/render_neurowl_bfo.rs` and wire `neurowl-bfo-abduction-benchmark --out NEW_DIR` in `src/main.rs` and `src/lib.rs`.
7. [x] Add `tests/neurowl_bfo.rs` and CLI determinism/hygiene tests in `tests/cli.rs`; update `README.md`.
8. [x] Verify on `spark-6d1b` (`cargo fmt --check`, `cargo clippy`, `cargo test`, `--doc`, 2-run byte-identical CLI output, `nix flake check`), retain evidence under `evidence/neurowl-bfo-abduction-comparison/`, and request audit from `@memlab-24-verifier`.
