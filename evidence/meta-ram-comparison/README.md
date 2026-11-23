# Meta RAM Self-Improving Memory Attribution Evidence (Issue #14)

This directory retains deterministic local verification outputs for
`meta-ram-comparison-v1` (preserving all prior suites unchanged).

- Upstream proposal reference: `facebookresearch/RAM`
  (`https://facebookresearch.github.io/RAM/blogs/self_improving_memory`,
  unpinned proposal reference; no commit SHA fabricated), paired with
  `OnixResearch/rsi-lab#104`.
- Execution boundary: offline runs execute factorized 2x2
  `bounded_contract_harness` arms on disjoint development, selection, and final
  splits to separate optimized-harness gain from distilled-model gain and
  interaction delta, alongside synthetic controls and an explicitly
  `unavailable_external_runtime` live distilled-weights arm.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab meta-ram-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
