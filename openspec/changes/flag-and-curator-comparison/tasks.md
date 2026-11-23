# Tasks: Flag-and-curator comparison

- [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/flag-and-curator-comparison/`.
- [x] Implement pure flag-and-curator domain, independent oracle, contradiction/false-consensus/latency metrics in `src/curator.rs`.
- [x] Implement canonical `flag-curator-vs-direct-write-v1` fixture in `src/curator_fixture.rs`.
- [x] Implement 4 evaluation arms (`direct-write-overwrite`, `direct-write-append`, `flag-and-curator`, `unavailable-model-curator`) in `src/curator_adapters.rs`.
- [x] Wire opt-in `curator-benchmark --out NEW_DIR` CLI subcommand and JSON/Markdown renderers.
- [x] Add unit, false-consensus, contradiction, cadence-latency, unavailable-model-curator, and CLI 2-run determinism tests.
- [x] Run full validation and retain verified evidence under `evidence/flag-and-curator-comparison/`.
