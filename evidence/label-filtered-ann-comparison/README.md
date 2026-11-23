# DYLAN Label-Filtered ANN Comparison Evidence (Issue #10)

This directory retains deterministic local verification outputs for the
feasibility-gated `label-filtered-ann-v1` suite (preserving
`correction-retraction-v1` and all prior suites unchanged). It first evaluates
Mneme's 512-chunk exact semantic limit (`NO-GO` without changing Mneme defaults),
and separately runs a labeled synthetic scaling test comparing exact f64 cosine,
exact f32 normalized squared-L2, filtered HNSW, a DYLAN frequency-ordered
label-filtered ANN harness (with bidirectional label maps, churn/tombstone
tracking, and serial-access contention), and an explicitly unavailable upstream
C++ `CUHK-DBGroup/DYLAN` binary arm.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab label-filtered-ann-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
