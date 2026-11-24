# Tasks: Fast-weight Titans/TTT sidecars vs Mneme-backed retractable memory (#25)

1. [x] Author OpenSpec proposal, design, tasks, and scenario-based requirements under `openspec/changes/fast-weight-sidecar-vs-mneme-retraction/` and register in `openspec/README.md`.
2. [x] Implement pure dependency-free Rust domain module `src/fast_weight_sidecars.rs` (`#![forbid(unsafe_code)]`, finite float checks, zero-divisor guards) with:
   - `mneme_retractable_store`, `fast_weight_sidecar_titans_ttt`, `hybrid_cls_sidecar_plus_mneme`, and `titans_ttt_full_scale_hardware_unavailable`.
   - Independent scalar reference verified to `<= 1e-12` parity.
   - Stage 1 plumbing checks, Stage 2 stability–plasticity curve (`k ∈ {0, 20, 100, 300}`), Stage 3 selective retraction & contradiction.
   - 8 executable negative controls.
3. [x] Implement deterministic JSON/Markdown renderer (`src/render_fast_weight.rs`) and wire `benchmark-fast-weight-sidecars --out NEW_DIRECTORY` in `src/main.rs` and `src/lib.rs`.
4. [x] Add integration tests (`tests/fast_weight_sidecars.rs`) and CLI determinism/hygiene tests (`tests/cli.rs`).
5. [x] Run `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked --all-targets`, `cargo test --locked --doc`, and `nix flake check --no-update-lock-file --option builders ''`.
6. [x] Generate retained 2-run byte-identical evidence under `evidence/fast-weight-vs-retractable/` with SHA-256 `manifest.json`, valid JSON, and 0-byte `COMPLETE` written last, verifying all prior `evidence/` bundles and lock/build files remain untouched.
7. [ ] Request verification from `@memlab-25-verifier` before any commit/push.
