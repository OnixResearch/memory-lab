# Tasks: Run binding and observed cost accounting

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/run-binding-and-cost-accounting/`.
- [x] Implement pure dependency-free FIPS 180-4 SHA-256 in `src/sha256.rs` with NIST vector tests.
- [x] Implement pure run-binding verifier, offline metric recomputation, stage cost accounting, hygiene checks, and comparison-compatibility gates in `src/run_binding.rs`.
- [x] Wire `run-binding-benchmark` and `verify-run-binding` CLI subcommands and JSON/Markdown renderers.
- [x] Add unit, tamper-detection, pinning, hygiene, telemetry-distinction, compatibility, and CLI 2-run determinism tests.
- [x] Run full validation (`fmt`, `clippy`, `test`, `doc`, `nix flake check`) and retain verified evidence under `evidence/run-binding-and-cost-accounting/`.
