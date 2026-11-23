# Pinned Memorilla Learned-Memory-Token Comparison Evidence (Issue #16)

This directory retains deterministic local verification outputs for
`memorilla-adapter-comparison-v1` (preserving all prior suites unchanged).

- Upstream references: `snap-stanford/memorilla`,
  `huggingface.co/memorilla/Memorilla-Qwen3-8B`, and `arXiv:2610.21375`
  (recorded as upstream repo/checkpoint references; no commit SHA fabricated).
- Execution boundary: offline runs execute `bounded_contract_harness` arms
  comparing static learned memory tokens against re-encode-on-change learned
  tokens under strict `#9` two-phase question-blind corpus-only preparation with
  full re-encode, failed-prep, and break-even accounting, alongside synthetic
  controls and an explicitly `unavailable_external_runtime` live
  `Memorilla-Qwen3-8B` GPU arm.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab memorilla-adapter-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
