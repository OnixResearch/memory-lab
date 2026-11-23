# Tasks and acceptance evidence

Check an item only after the referenced implementation or verification command
has been executed and observed. Local verification evidence and SHA-256
manifests are retained in
[`evidence/rsi-parity-erratum-retraction`](../../../evidence/rsi-parity-erratum-retraction/README.md).

## Implementation

- [x] Implement pure deterministic RSI parity-bug erratum domain, validator, and
      canonical 14-run fixture (`rsi-parity-erratum-v1`) in the Rust library core
      (`src/erratum.rs`, `src/erratum_fixture.rs`).
- [x] Implement independent prefix-replay erratum oracle with transitive lineage
      retraction and supersession semantics (`src/erratum_oracle.rs`).
- [x] Implement synthetic baselines (`naive-append-recency`,
      `direct-retraction-only`, `lineage-retraction-supersession`) and exact
      metric/qualification evaluators (`src/erratum_adapters.rs`, `src/erratum.rs`).
- [x] Implement `memory-lab.adapter-transcript.v1` domain contract and bounded
      dependency-free JSON parser (`src/transcript.rs`, `src/json_codec.rs`)
      rejecting duplicate keys, unknown fields, excessive depth/size, and
      crossed/missing/duplicate query IDs.
- [x] Wire `rsi-erratum-benchmark --out NEW_DIR` and
      `validate-adapter-transcript --input FILE --out NEW_DIR` in the CLI shell
      (`src/main.rs`, `src/render.rs`) while preserving `benchmark --out NEW_DIR`
      byte-identically.
- [x] Add qualification unit and integration tests (`tests/rsi_erratum.rs`,
      `tests/cli.rs`, `src/main.rs`) covering transitive retraction, erratum
      citation, abstention, supersession, resurrection, unknown vs
      execution-failure separation, and parser abuse cases.

## Verification

- [x] `cargo fmt --all -- --check` exits 0 (Rust 1.85.1 via `nix develop`).
- [x] `cargo clippy --offline --locked --all-targets -- -D warnings` exits 0.
- [x] `cargo test --offline --locked --all-targets` (19 passed, 0 failed) and
      `--doc` exit 0.
- [x] `nix flake check --no-update-lock-file --option builders ''` exits 0
      (all 3 flake checks: `package-and-tests`, `rust-quality`, and package build).
- [x] Existing `benchmark --out NEW_DIR` matches `evidence/bootstrap/` SHA-256
      byte-identically across 2 fresh runs.
- [x] 2-run byte-identical determinism verified for `rsi-erratum-benchmark` and
      `validate-adapter-transcript` (passing, failing, and unavailable controls)
      with empty `COMPLETE` written last.
- [x] Retained SHA-256 verified evidence under
      `evidence/rsi-parity-erratum-retraction/` with `manifest.json` and empty
      `COMPLETE` written last and zero `/home/` path leaks.
