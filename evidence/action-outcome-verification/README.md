# Remembered Actions vs Persistent-World Outcomes Evidence (Issue #6)

This directory retains deterministic local verification outputs for the authored,
model-free `action-outcome-v1` suite. No live RSI Lab model-agent execution is
claimed here; this fixture qualifies independent persistent-world outcome
verification, lifecycle distinction (`intended_only`, `attempted_unverified`,
`completed_effect_verified`), fresh isolated episode clones, zero-mutation
diagnostic resume-context export, and separation of memory quality, runtime
recovery, and policy behavior.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab action-outcome-benchmark --out <dir>` evaluating 5 isolated arms
  across 6 persistent-world episodes.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
