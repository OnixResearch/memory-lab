# Pinned Mneme & Memory IR Comparison Evidence (Issues #1, #2, #3)

This directory retains deterministic local verification outputs for the pinned
`mneme-memory-ir-comparison-v1` development pilot (preserving
`correction-retraction-v1` and all prior suites unchanged).

- Pinned `OnixResearch/mneme` commit: `f689b71623809f65f255727e4cf2557fda043a17`
- Pinned `OnixResearch/memory-ir` commit: `5c1ee96c47aa574a4375af07ce91d59aa7d8b70c`
- Execution boundary: offline runs execute `bounded_contract_harness` adapters
  alongside an explicitly `unavailable_dependency` live native binary arm
  (`executed_native_binary`), keeping Memory IR maintenance policies (`rebuild`,
  `withhold`, `unplanned`) distinct and qualifying the Mneme #20 decision-impact
  consumer slice without fabricating live native execution or physical telemetry.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab mneme-memory-ir-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
