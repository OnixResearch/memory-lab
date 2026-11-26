# Tasks: MemT-1.0 latent FP32 delta-rule state vs explicit retractable memory (#19)

1. [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/memt-latent-state-comparison/` and register in `openspec/README.md`.
2. [x] Implement `src/memt_latent_state.rs` (default-off `MemtLatentStateConfig`, upstream `MemTensor/MemT-1.0-Pro@046a1626642f804033cd05330dced47955acdf58` pin metadata, independent correction-retraction & bitemporal replay oracles, visible-input SHA-256 digests, explicit storage/replay cost accounting, exact `Count` metrics, and 7 executable negative controls).
3. [x] Implement `src/memt_latent_state_fixture.rs` (deterministic correction-retraction suite with 1-hop/2-hop transitive derived verdicts and correlated neighbors, plus bitemporal valid-time vs tx-time suite with truncation, delayed correction, and policy erasure).
4. [x] Implement `src/memt_latent_state_adapters.rs` (pure-Rust FP32 Gated DeltaNet-2 associative state engine, independent scalar `f32` reference, strict `.safetensors` serializer/validator, `commit=False` immutability guard, and 6 arms).
5. [x] Implement `src/render_memt_latent_state.rs` and wire `memt-latent-state-benchmark --out NEW_DIR` in `src/main.rs` and `src/lib.rs`.
6. [x] Add `tests/memt_latent_state.rs` and CLI determinism/hygiene tests in `tests/cli.rs`; update `docs/source-review.md` and `README.md`.
7. [x] Verify on `spark-6d1b` (`cargo fmt --check`, `cargo clippy`, `cargo test`, `--doc`, 2-run byte-identical CLI output, `nix flake check`), retain evidence under `evidence/memt-latent-state-comparison/`, and request audit from `@memlab-19-verifier`.
