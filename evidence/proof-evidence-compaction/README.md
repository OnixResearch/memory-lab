# Deterministic Proof-Evidence Compaction Evidence (Issue #7)

This directory retains deterministic local verification outputs for the Stage-1
model-free `proof-evidence-compaction-v1` suite (preserving
`correction-retraction-v1` and all prior suites unchanged). It compares
full-history, deterministic tail truncation, pairwise 512-byte generated-summary
prose (UniiChat/OptMem profile), deterministic structured tool-evidence
compaction, declarative typed programmable-context selection (ModHarness-RL
profile), and an explicitly unavailable Stage-2 closed-loop model arm.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab proof-evidence-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
