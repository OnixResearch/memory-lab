# Compaction Regimes Comparison Evidence (Issue #15)

This directory retains deterministic local verification outputs for the authored,
model-free `compaction-regimes-v1` suite (preserving `correction-retraction-v1`
unchanged). External paper claims (arXiv 2611.05306) are treated strictly as
hypotheses under test, not lab findings. This fixture qualifies matched-budget
comparison of full-history, single-action semantic reset, lossy single-action
reset negative control, periodic threshold compaction, and unavailable model
compactor regimes while keeping retrieval coverage separate from reader accuracy.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab compaction-benchmark --out <dir>` evaluating 5 compaction regimes
  across 5 multi-action checkpoints under matched memory and compute budgets.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
