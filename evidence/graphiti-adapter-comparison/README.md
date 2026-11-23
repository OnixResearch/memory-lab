# Pinned Graphiti Temporal-Graph & Relate Swap Evidence (Issue #11)

This directory retains deterministic local verification outputs for
`graphiti-adapter-comparison-v1` (preserving `correction-retraction-v1` and all
13 prior retained suites unchanged).

- Pinned `getzep/graphiti` commit: `869c1b279e01a2767a464581e1cb657ce0e39271`
- Pinned `relatedb/relate` commit: `9de05355381878cfe01b64802342a64b942baf7b` (v1.1.1)
- Execution boundary: offline runs execute `bounded_contract_harness` adapters
  for Graphiti-on-Neo4j (authored and raw-source extraction) and
  Graphiti-on-Relate (unpatched), alongside Mneme/synthetic controls and
  explicitly `unavailable_external_runtime` live Neo4j and Relate arms without
  fabricating live external execution or physical telemetry.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab graphiti-adapter-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
