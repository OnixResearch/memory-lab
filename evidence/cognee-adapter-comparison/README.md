# Pinned Cognee Postgres/pgvector Comparison Evidence (Issue #17)

This directory retains deterministic local verification outputs for
`cognee-adapter-comparison-v1` (preserving all prior suites unchanged).

- Pinned `topoteretes/cognee` commit: `1961133d0c68b450fe8e71941a756371e94f7c04`
  (`postgres_demo/adapter.py`, `PGVectorAdapter.py`,
  `RDFLibOntologyResolver.py`, `beam_rubric.py`).
- Execution boundary: offline runs execute `bounded_contract_harness` arms for
  open-source Cognee on Postgres (`postgres_demo`) + `pgvector` + local
  open-weight extraction (no-ontology primary condition and user-supplied RDF
  ontology condition), alongside synthetic controls and an explicitly
  `unavailable_external_runtime` live runtime arm. All scoring comes exclusively
  from the Memory Lab oracle; upstream LoCoMo/BEAM figures are recorded strictly
  as unverified upstream claims.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab cognee-adapter-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
