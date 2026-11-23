# Retrieval vs Reader/Synthesizer Separation Evidence (Issue #4)

This directory retains deterministic local verification outputs for the authored,
model-free `retrieval-reader-separation-v1` suite. No live Mneme or Inference Lab
model execution is claimed here; this fixture qualifies answer-blind input
separation, visible-input SHA-256 digests, oracle-evidence diagnosis under the
identical `ReaderInput` contract, strict citation verification, fixed-answer and
hallucinating-citation negative controls, exposure-bias vs diversity-MMR
selectors, and explicit unavailable / budget-exhausted outcomes.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab retrieval-reader-benchmark --out <dir>` evaluating 9 decoupled
  conditions across 15 corpus records and 9 queries spanning development,
  selection, and final families.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
