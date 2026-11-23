# Proof-evidence compaction requirements

## ADDED Requirements

### Requirement: Deterministic proof-evidence compaction preserves obligations, scope-checked lemmas, and authoritative verdicts

The harness SHALL compare full-history, tail-truncation, pairwise 512-byte generated-summary prose, deterministic structured tool-evidence compaction, typed programmable-context selection, and an unavailable closed-loop model arm on `proof-evidence-compaction-v1` under identical context budgets and compaction caps.

#### Scenario: Invalidated lemmas, stale diagnostics, branch conflicts, and untrusted summaries are rigorously separated

- **GIVEN** `proof-evidence-compaction-v1` with stale diagnostics, abandoned branches, helper edits invalidating previously checked lemmas, contradictory success/error messages, unresolved goals, and repeated compaction
- **WHEN** `memory-lab proof-evidence-benchmark --out NEW_DIR` runs
- **THEN** `deterministic-tool-evidence-compactor` and `typed-programmable-context` SHALL retract invalidated lemmas on helper edits, exclude stale diagnostics, preserve unresolved obligations and branch isolation, and return explicit `BudgetOverflow` when mandatory content cannot fit
- **AND** `generated-summary-pairwise-512b` SHALL charge reconstruction/zoom cost and SHALL NEVER turn an untrusted "proof complete" summary into an accepted theorem verdict
- **AND** `unavailable-closed-loop-model` SHALL report `Unavailable` distinctly from semantic failure
