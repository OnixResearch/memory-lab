# Tasks: RWKV-style retrievability/decay predictor comparison (#22)

1. [x] Log the experimental Anki RWKV retrievability scheduler (`PantsuThief` X post `2026-11-19`) in `docs/source-review.md` as non-gating related work.
2. [x] Author OpenSpec proposal, design, tasks, and scenario-based requirements under `openspec/changes/rwkv-retrievability-decay-comparison/` and register in `openspec/README.md`.
3. [x] Implement pure dependency-free Rust domain module `src/rwkv_retrievability.rs` (`RwkvRetrievabilityConfig` default-off, `RetentionBudget`, independent replay oracle, calibration metrics, compute/state-byte accounting).
4. [x] Implement disjoint training split, independent ground-truth non-Markovian simulator, canonical suite `rwkv-retrievability-decay-v1`, and seeded generators in `src/rwkv_retrievability_fixture.rs`.
5. [x] Implement pure-Rust RWKV WKV recurrent cell, disjoint calibration, 7 comparison arms, and 6 executable negative controls in `src/rwkv_retrievability_adapters.rs`.
6. [x] Implement deterministic JSON/Markdown renderer (`src/render_rwkv_retrievability.rs`) and wire `rwkv-retrievability-benchmark --out NEW_DIR` in `src/main.rs` and `src/lib.rs`.
7. [x] Add integration, multi-seed, calibration, and CLI repeatability tests (`tests/rwkv_retrievability.rs`, `tests/cli.rs`) and update `README.md`.
8. [x] Run `cargo fmt --all -- --check`, `cargo clippy --offline --locked --all-targets -- -D warnings`, `cargo test --offline --locked --all-targets`, `cargo test --locked --doc`, and `nix flake check path:. --no-update-lock-file --option builders ''` on `spark-e442`.
9. [x] Generate retained 2-run byte-identical evidence under `evidence/rwkv-retrievability-decay-comparison/` with SHA-256 `manifest.json` and 0-byte `COMPLETE`, leaving all prior `evidence/` and lockfiles untouched.
10. [ ] Ping `@memlab-22-verifier` for pre-push audit before committing/pushing.
