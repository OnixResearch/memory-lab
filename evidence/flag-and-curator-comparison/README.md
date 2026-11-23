# Flag-and-Curator vs Direct Working-Agent Writes Evidence (Issue #18)

This directory retains deterministic local verification outputs for the opt-in,
model-free `flag-curator-vs-direct-write-v1` suite (never part of default
`benchmark`; `correction-retraction-v1` stays unchanged). External blog claims
are not restated as general lab findings, and no LangSmith, Notion, Slack, or
paid model accounts are required.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab curator-benchmark --out <dir>` comparing `direct-write-overwrite`,
  `direct-write-append`, `flag-and-curator`, and `unavailable-model-curator`
  across corrections, retractions, unaffected facts, missing facts, and
  multi-writer disagreements (`writer-alpha` vs `writer-beta`).
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
