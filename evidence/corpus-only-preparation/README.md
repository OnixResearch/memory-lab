# Corpus-Only Preparation Comparison Evidence (Issue #9)

This directory retains deterministic local verification outputs for the strict
two-phase `corpus-prep-v1` suite (preserving `correction-retraction-v1` and all
prior suites unchanged). Phase-1 preparation receives only the frozen repository
snapshot and common instructions, hashes its study artifact with SHA-256 before
Phase-2 queries are exposed, charges exploration, generation, failed-prep,
loading, and query costs, and reports accuracy-vs-cost curves, preregistered
weighted expertise, amortized cost curves, break-even query counts, and separate
executable-check vs rubric-judge verification.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab corpus-prep-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
