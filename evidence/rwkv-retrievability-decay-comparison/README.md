# RWKV-Style Retrievability & Decay Predictor Comparison Evidence (Issue #22)

This directory retains deterministic local verification outputs for the
default-off `rwkv-retrievability-decay-v1` suite (preserving all prior suites,
lockfiles, and retained evidence bundles untouched).

- Related work (strictly non-gating): experimental Anki RWKV retrievability
  scheduler (`PantsuThief` X post `2026-11-19`,
  `https://x.com/PantsuThief/status/2123277729235939752`). Author claims are
  unverified and are not Memory Lab targets.
- Honest execution boundary:
  - `default_off_harness = true` (`RwkvRetrievabilityConfig::default().enabled == false`)
  - `physical_telemetry_status = "unavailable"`
  - Offline runs execute `bounded_contract_harness` arms comparing a pure-Rust
    4-channel RWKV WKV recurrent predictor (`rwkv_retrievability_predictor`,
    calibrated on a disjoint synthetic training split) against deterministic
    `fsrs_power_law`, `recency_lru`, `frequency_lfu`, untrained/no-guard
    negative controls (`rwkv_retrievability_untrained`,
    `rwkv_retrievability_no_retraction_guard`), and 6 executable negative
    controls under matched retention-capacity budgets (`max_retained_items = 6`,
    `max_retained_bytes = 512`).
  - Any external Anki RWKV checkpoint remains explicitly separated as
    `unavailable_external_runtime` (`rwkv_external_anki_checkpoint_unavailable`).

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab rwkv-retrievability-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty 0-byte completion marker written last.
