# Shelley-Style Automatic Compaction Comparison Evidence (Issue #21)

This directory retains deterministic local verification outputs for the
default-off `shelley-auto-compaction-v1` suite (preserving all prior suites,
`#15` `compaction-regimes-v1`, lockfiles, and retained evidence bundles
untouched).

- Primary external reference: `blog.exe.dev/compaction` (Philip Zeyliger &
  Maisem Ali, 2026-10-27) describing automatic context-threshold
  compaction-in-place (~200k tokens in production), bulky tool-output trimming,
  squished summary segments with archival pointers, and summary-size linter
  bounds.
- Honest execution boundary:
  - `default_off_harness = true` (`ShelleyCompactionConfig::default().enabled == false`)
  - `physical_telemetry_status = "unavailable"`
  - Offline runs execute `bounded_contract_harness` arms comparing
    retraction-aware `shelley_auto_compaction` against the naive summary
    carry-over negative control (`shelley_auto_compaction_naive`, exposing
    stale-summary poisoning / zombie facts), `#15` `single_action_semantic_reset`,
    `single_action_lossy_reset`, `periodic_threshold_compaction`, uncompacted
    `full_history_control`, and 6 executable negative controls.
  - Live frontier-LLM compaction-in-place and SQLite conversation introspection
    remain explicitly separated as `unavailable_external_runtime`
    (`shelley_model_compactor_unavailable`).

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab shelley-compaction-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty 0-byte completion marker written last.
