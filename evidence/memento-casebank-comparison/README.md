# Pinned Memento Case-Bank Comparison Evidence (Issue #13)

This directory retains deterministic local verification outputs for the opt-in
default-off `memento-casebank-comparison-v1` suite (preserving all prior suites
unchanged).

- Pinned `Agent-on-the-Fly/Memento` commit:
  `42fbbcac63dd58ed6856c0761357345a58e4f032` (`memory/np_memory.py#L65`)
- Execution boundary: offline runs execute the non-parametric case-bank
  `bounded_contract_harness` (explicitly exposing withdrawn-claim resurfacing
  after post-write corrections and unsupported temporal queries), an explicitly
  deferred parametric Q-function arm (`Unsupported`), synthetic controls, and an
  `unavailable_external_runtime` live Python arm without fabricating live
  execution or importing upstream GAIA/DeepResearcher paper scores.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab memento-casebank-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
