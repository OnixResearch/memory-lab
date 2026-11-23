# Tasks: Action-outcome verification

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/action-outcome-verification/`.
- [x] Implement pure persistent-world domain, world-state lifecycle verifier, resume-context export, and decoupled attribution metrics in `src/action_outcome.rs`.
- [x] Implement canonical `action-outcome-v1` fixture in `src/action_outcome_fixture.rs`.
- [x] Implement 5 isolated arms (`no-persistent-memory`, `trust-memory-without-verify`, `naive-history-blind-retry`, `verify-then-act-memory`, `unavailable-runtime-arm`) in `src/action_outcome_adapters.rs`.
- [x] Wire `action-outcome-benchmark --out NEW_DIR` CLI subcommand and JSON/Markdown renderers.
- [x] Add unit, mismatch-detection, duplicate-effect, episode-isolation, zero-mutation resume-export, private-oracle-blindness, and CLI 2-run determinism tests.
- [x] Run full validation and retain verified evidence under `evidence/action-outcome-verification/`.
