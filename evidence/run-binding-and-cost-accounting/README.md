# Run Binding and Observed Cost-Accounting Evidence (Issue #5)

This directory retains deterministic local verification outputs for the authored,
model-free `run-binding-cost-accounting-v1` suite (`memory-lab.run-manifest.v1`).
No live Mneme, Memory IR, model, or physical hardware energy/RSS execution is
claimed here; this fixture qualifies tamper-evident SHA-256 run verification,
offline metric recomputation, dirty/unpinned disclosure, hygiene rejection,
zero-vs-unavailable telemetry separation, and comparison compatibility gates.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab run-binding-benchmark --out <dir>` verifying 10 tamper/pinning/hygiene
  controls and 4 cold/warm & boundary comparison compatibility controls.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
