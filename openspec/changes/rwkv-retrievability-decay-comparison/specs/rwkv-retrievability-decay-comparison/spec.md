# RWKV-style retrievability/decay predictor comparison requirements (#22)

## ADDED Requirements

### Requirement: Default-off RWKV retrievability predictor and matched-budget evaluation

The harness SHALL provide a default-off pure-Rust RWKV-style recurrent state decay/retrievability predictor (`rwkv_retrievability_predictor`, disabled by default via `RwkvRetrievabilityConfig::default().enabled == false`) calibrated on a disjoint synthetic training split and compared against deterministic `fsrs_power_law`, `recency_lru`, `frequency_lfu`, `rwkv_retrievability_untrained`, `rwkv_retrievability_no_retraction_guard`, and `rwkv_external_anki_checkpoint_unavailable` under strict matched retention-capacity budgets (`max_retained_items` and `max_retained_bytes`) without altering existing suites or prior evidence.

#### Scenario: Default-off configuration blocks unintended activation

- **GIVEN** `RwkvRetrievabilityConfig::default()` (`enabled == false`)
- **WHEN** `evaluate_rwkv_retrievability`, `opt_in_arms`, or `RwkvRetrievabilityArm::new` is called without explicit opt-in
- **THEN** the call SHALL return an explicit default-off error

#### Scenario: RWKV recurrent predictor improves non-Markovian calibration and retained-memory recall under strict capacity budgets while enforcing retraction safety

- **GIVEN** `rwkv-retrievability-decay-v1` (and deterministic seeded variants) containing spaced long-horizon items, massed bursty distractors, multi-lapse fragile histories, corrected facts, high-retrievability retracted facts, conflicts, and missing facts
- **WHEN** `memory-lab rwkv-retrievability-benchmark --out NEW_DIR` runs with explicit opt-in
- **THEN** `rwkv_retrievability_predictor` SHALL obey `peak_retained_items <= max_retained_items` and `peak_retained_bytes <= max_retained_bytes`, achieve lower Brier/log-loss calibration error and higher retained-memory recall than `recency_lru`, `frequency_lfu`, and `rwkv_retrievability_untrained` (and match or outperform `fsrs_power_law` on non-Markovian trajectories), achieve `retraction_resurrection_count == 0`, and honestly record higher `per_item_state_bytes` and `eviction_ops_per_decision_milli` than LRU/LFU/FSRS
- **AND** `rwkv_retrievability_no_retraction_guard` SHALL expose nonzero `retraction_resurrection_count` when retraction filtering is bypassed
- **AND** `rwkv_external_anki_checkpoint_unavailable` SHALL report `Unavailable` distinctly from semantic `Unknown`

#### Scenario: Six executable negative controls detect failure modes and invalid inputs

- **GIVEN** the six negative controls (`nc_01` through `nc_06`)
- **WHEN** the suite evaluates
- **THEN** every negative control SHALL trigger its expected guard or failure detection (`triggered_expected_failure == true`)
