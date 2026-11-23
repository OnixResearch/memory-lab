# Tasks: Bitemporal valid-time and knowledge-revision evaluation

- [x] Author OpenSpec proposal, design, scenario requirements, and task checklist under `openspec/changes/bitemporal-valid-time-revision/` and link from `openspec/README.md`.
- [x] Implement pure functional bitemporal domain, RFC 3339 UTC timestamp normalizer, validator, and evaluator in `src/bitemporal.rs`.
- [x] Implement independent stateless history-prefix replay oracle in `src/bitemporal_oracle.rs`.
- [x] Implement canonical `bitemporal-valid-time-revision-v1` fixture in `src/bitemporal_fixture.rs`.
- [x] Implement five distinct evaluation arms (`single-timestamp-recency`, `overwrite-in-place-valid-time`, `valid-time-unsupported-history`, `fresh-prefix-replay-control`, `bitemporal-valid-and-revision`) in `src/bitemporal_adapters.rs`.
- [x] Wire `bitemporal-benchmark --out NEW_DIR` and deterministic JSON/Markdown renderers in `src/main.rs` and `src/render.rs`.
- [x] Add unit, adversarial, hidden-label-isolation, independent-event-reordering, execution-outcome-distinction, and CLI 2-run byte-identical tests in `tests/bitemporal.rs` and `tests/cli.rs`.
- [x] Update `README.md` to document `bitemporal-benchmark` and `bitemporal-valid-time-revision-v1` accurately.
- [x] Run `cargo fmt --all -- --check`, `cargo clippy --offline --locked --all-targets -- -D warnings`, `cargo test --offline --locked --all-targets`, `cargo test --offline --locked --doc`, and `nix flake check --no-update-lock-file --option builders ''`.
- [x] Generate and retain deterministic evidence under `evidence/bitemporal-valid-time-revision/` with 2-run byte-identical checks, prior-suite preservation verification, SHA-256 `manifest.json`, and empty `COMPLETE` markers last.
