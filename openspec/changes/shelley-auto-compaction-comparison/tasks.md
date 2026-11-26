# Tasks: Shelley-style automatic compaction comparison (#21)

1. [x] Author OpenSpec proposal, design, tasks, and scenario-based requirements under `openspec/changes/shelley-auto-compaction-comparison/` and register in `openspec/README.md`.
2. [x] Implement pure dependency-free Rust domain module `src/shelley_compaction.rs` (`ShelleyCompactionConfig` default-off, `ShelleyBudget`, independent replay oracle, decoupled fixed reader, token/byte/cost accounting).
3. [x] Implement canonical and deterministic seeded multi-horizon fixtures in `src/shelley_compaction_fixture.rs`.
4. [x] Implement 7 comparison arms, 6 executable negative controls, and opt-in `#15` bridge in `src/shelley_compaction_adapters.rs`.
5. [x] Implement deterministic JSON/Markdown renderer (`src/render_shelley_compaction.rs`) and wire `shelley-compaction-benchmark --out NEW_DIR` in `src/main.rs` and `src/lib.rs`.
6. [x] Add comprehensive integration, multi-seed, and CLI determinism tests (`tests/shelley_compaction.rs`, `tests/cli.rs`).
7. [x] Run `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --all-targets`, `cargo test --locked --doc`, and `nix flake check path:. --no-update-lock-file --option builders ''` on `spark-e442`.
8. [x] Generate retained 2-run byte-identical evidence under `evidence/shelley-auto-compaction-comparison/` with SHA-256 `manifest.json` and 0-byte `COMPLETE`, leaving all prior `evidence/` and lockfiles untouched.
9. [ ] Ping `@memlab-21-verifier` for pre-push audit before committing/pushing.
