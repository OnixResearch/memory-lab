# Design: Shelley-style automatic compaction comparison (#21)

## Architecture

### Pure Functional Core (`src/shelley_compaction.rs`, `src/shelley_compaction_fixture.rs`, `src/shelley_compaction_adapters.rs`)

Strictly `#![forbid(unsafe_code)]`, zero external dependencies, zero I/O, zero clocks/env/global state.

1. **Default-Off Enforcement (`ShelleyCompactionConfig`):**
   - `ShelleyCompactionConfig::default().enabled == false`.
   - `evaluate_shelley_compaction`, `opt_in_arms`, and `ShelleyAutoCompactionArm` constructors fail closed if `enabled == false`.
   - `compaction_arms_with_shelley_opt_in` returns the exact 5 `#15` arms when `enabled == false`.

2. **Seven Comparison Arms Under Matched Budget (`ShelleyBudget`):**
   - Production reference threshold `200_000` tokens documented alongside deterministic scaled test thresholds (`auto_trigger_threshold_tokens = 380`, `max_context_tokens = 680`, `max_context_bytes = 2720`, `min_summary_tokens = 16`, `max_summary_tokens = 84`, `recent_tail_events = 3`).
   - `full_history_control` (`bounded_contract_harness`): Uncompacted log demonstrating quadratic prompt token growth and explicit `BudgetOverflow`.
   - `single_action_semantic_reset` (`bounded_contract_harness`): `#15` per-action reset with tombstones; 100% fidelity at highest compaction frequency/overhead.
   - `single_action_lossy_reset` (`bounded_contract_harness`): `#15` fixed-slot negative control losing early facts, leaking retractions, collapsing conflicts.
   - `periodic_threshold_compaction` (`bounded_contract_harness`): `#15` threshold-buffered structured record map.
   - `shelley_auto_compaction_naive` (`bounded_contract_harness`): Negative control implementing threshold compaction-in-place, tool-output trimming, archival pointers, and linter checks, **without** propagating retractions into already-squished summaries — exposing stale-summary poisoning / zombie facts.
   - `shelley_auto_compaction` (`bounded_contract_harness`): Retraction-aware Shelley-style automatic compaction combining threshold nudges, tool-output trimming, archival pointers, pinned invariants, recent working tail preservation, linter bounds enforcement with retry rounds, and persistent tombstone propagation across compaction generations.
   - `shelley_model_compactor_unavailable` (`unavailable_external_runtime`): Explicit offline unavailable slot for live LLM compaction-in-place.

3. **Independent Replay Oracle & Decoupled Fixed Reader:**
   - `oracle_state` reconstructs expected answers, active assertion IDs, and retracted values directly from raw event history.
   - `fixed_shelley_reader` reads only delivered item values, keeping retrieval coverage and summary poisoning metrics strictly separate from reader logic.

4. **Six Executable Negative Controls:**
   - `nc_01_default_off_guard`
   - `nc_02_naive_summary_zombie_fact_poisoning`
   - `nc_03_unpinned_overcompression_drops_long_horizon_fact`
   - `nc_04_linter_bounds_and_retry_enforcement`
   - `nc_05_invalid_threshold_budget_rejected`
   - `nc_06_full_history_overflow_not_silent`

### Imperative Shell (`src/render_shelley_compaction.rs`, `src/main.rs`)

- CLI subcommand: `memory-lab shelley-compaction-benchmark --out NEW_DIRECTORY`.
- Writes deterministic `inputs.json`, `results.json`, `summary.md`, and empty 0-byte `COMPLETE` marker last; refuses to overwrite existing directories; emits zero host-local paths.
