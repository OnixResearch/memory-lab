# Compaction regimes comparison requirements

## ADDED Requirements

### Requirement: Matched-budget comparison of single-action, periodic, and full-history compaction

The harness SHALL evaluate `full-history-budgeted`, `single-action-lossy-reset`, `single-action-semantic-reset`, `periodic-threshold-compaction`, and `unavailable-model-compactor` on `compaction-regimes-v1` under identical declared memory and compute budgets while keeping retrieval quality separate from reader quality.

#### Scenario: Compaction tradeoffs and failure modes are explicitly separated

- **GIVEN** `compaction-regimes-v1` containing corrected, retracted, early unaffected, missing, and conflicting facts interleaved with action-trace volume
- **WHEN** `memory-lab compaction-benchmark --out NEW_DIR` runs
- **THEN** `single-action-lossy-reset` SHALL show non-zero `stale_fact_retention` and unaffected-fact loss
- **AND** `full-history-budgeted` SHALL explicitly report `budget_overflow_events` when raw history exceeds `max_context_bytes`
- **AND** `single-action-semantic-reset` and `periodic-threshold-compaction` SHALL expose their exact `peak_context_bytes`, `total_compaction_runs`, `compaction_overhead_ops`, `retraction_fidelity`, `retrieval_coverage`, and `reader_accuracy_given_coverage`
- **AND** `unavailable-model-compactor` SHALL report `Unavailable` distinctly from semantic `Unknown`
