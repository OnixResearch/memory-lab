# Shelley-style automatic compaction comparison requirements (#21)

## ADDED Requirements

### Requirement: Default-off Shelley-style automatic compaction arm and matched-budget evaluation

The harness SHALL provide a default-off Shelley-style automatic compaction arm (`shelley_auto_compaction`, disabled by default via `ShelleyCompactionConfig::default().enabled == false`) alongside `#15` single-action compaction, periodic-threshold compaction, full-history control, a naive summary carry-over negative control (`shelley_auto_compaction_naive`), and an explicit `unavailable_external_runtime` arm without altering existing default benchmarks or `#15` outputs.

#### Scenario: Default-off configuration blocks unintended activation and leaves existing suites unchanged

- **GIVEN** `ShelleyCompactionConfig::default()` (`enabled == false`)
- **WHEN** `evaluate_shelley_compaction`, `opt_in_arms`, or `compaction_arms_with_shelley_opt_in` is called without explicit opt-in
- **THEN** `evaluate_shelley_compaction` and `opt_in_arms` SHALL return an explicit default-off error
- **AND** `compaction_arms_with_shelley_opt_in` SHALL return only the exact 5 `#15` default arms

#### Scenario: Retraction-aware Shelley auto-compaction resists stale-summary poisoning while bounding tokens and trigger overhead

- **GIVEN** `shelley-auto-compaction-v1` (and deterministic seeded variants) with multiple threshold crossings, bulky tool outputs, pinned long-horizon invariants, post-compaction retractions, multi-hop post-compaction corrections, and unresolved conflicts
- **WHEN** `memory-lab shelley-compaction-benchmark --out NEW_DIR` runs with explicit opt-in
- **THEN** `shelley_auto_compaction` SHALL achieve 100% correction, retraction, long-horizon invariant, conflict, and retrieval-coverage accuracy with `stale_summary_poisoning_count == 0`, fewer compaction triggers and lower compaction overhead ops than `single_action_semantic_reset`, nonzero linter retry accounting when drafts exceed `max_summary_tokens`, and zero budget overflows
- **AND** `shelley_auto_compaction_naive` SHALL expose nonzero `stale_summary_poisoning_count` from retracted/superseded facts persisting across carried-over summaries
- **AND** `full_history_control` SHALL surface explicit `budget_overflow_events` and `budget_overflow_queries`
- **AND** `shelley_model_compactor_unavailable` SHALL report `Unavailable` distinctly from semantic `Unknown`

#### Scenario: Six executable negative controls detect failure modes and invalid bounds

- **GIVEN** the six negative controls (`nc_01` through `nc_06`)
- **WHEN** the suite evaluates
- **THEN** every negative control SHALL trigger its expected guard or failure detection (`triggered_expected_failure == true`)
