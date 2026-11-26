# Design: RWKV-style retrievability/decay predictor comparison (#22)

## Architecture

### Pure Functional Core (`src/rwkv_retrievability.rs`, `src/rwkv_retrievability_fixture.rs`, `src/rwkv_retrievability_adapters.rs`)

Strictly `#![forbid(unsafe_code)]`, zero external crates, zero filesystem/clock/env/network I/O, zero global mutable state, zero float `.max()`/`.min()` calls (explicit finite guards and zero-divisor guards everywhere).

1. **Default-Off Enforcement (`RwkvRetrievabilityConfig`):**
   - `RwkvRetrievabilityConfig::default().enabled == false`.
   - `evaluate_rwkv_retrievability`, `opt_in_arms`, and `RwkvRetrievabilityArm::new` fail closed if `enabled == false`.

2. **Disjoint Training vs Evaluation Split (No Inverse Crime):**
   - The fixture generates probe targets `target_recalled: bool` via a private, deterministic non-Markovian dual-trace cognitive model (fast synaptic tag + spacing-gated protein consolidation + multi-lapse scar + interference), hidden from all arms.
   - `RwkvWeights` for `rwkv_retrievability_predictor` are calibrated deterministically on `disjoint_training_split` (separate seed/IDs/keys, verified non-overlapping via SHA-256 digest and ID/key disjointness test).

3. **Seven Comparison Arms Under Matched `RetentionBudget` (`max_retained_items = 6`, `max_retained_bytes = 512`, `compaction_horizon_ticks = 8`):**
   - `rwkv_retrievability_predictor` (`bounded_contract_harness`, `default_off_opt_in_required = true`): 4-channel numerically-stabilized RWKV WKV recurrent state `(a, b, p, h)` with state-dependent decay `w_t` modulated by slow consolidation and lapse-volatility channels, calibrated on the disjoint training split, with strict retraction-tombstone enforcement.
   - `fsrs_power_law` (`bounded_contract_harness`): Deterministic FSRS-style power-law forgetting curve $R(t, S) = (1 + \frac{19}{81} \frac{\Delta t}{S})^{-0.5}$ with difficulty/stability updates and retraction tombstones.
   - `recency_lru` (`bounded_contract_harness`): Deterministic recency/LRU eviction with exponential recency heuristic and retraction tombstones.
   - `frequency_lfu` (`bounded_contract_harness`): Deterministic access-frequency/LFU eviction with saturating frequency heuristic and retraction tombstones.
   - `rwkv_retrievability_untrained` (`bounded_contract_harness`): Zero-weight / zero-history RWKV negative control emitting uncalibrated flat `0.5` scores.
   - `rwkv_retrievability_no_retraction_guard` (`bounded_contract_harness`): Negative control disabling tombstone filtering (`enforce_retraction_guard = false`), exposing retracted-item zombie resurrection when predicted retrievability is high.
   - `rwkv_external_anki_checkpoint_unavailable` (`unavailable_external_runtime`): Explicit offline unavailable slot for the unverified upstream Anki RWKV scheduler (`PantsuThief`, `2026-11-19`).

4. **Independent Replay Oracle, Decoupled Reader, and Calibration/Cost Accounting:**
   - `oracle_state` reconstructs expected active answers, active IDs, and retracted values directly from raw event history.
   - `fixed_decay_reader` reads only delivered retained item values.
   - Calibration metrics: `brier_score` (`brier_bps`), `log_loss` (`log_loss_milli`), and equal-width 5-bin `ece` (`ece_bps`).
   - Cost/overhead accounting: `per_item_state_bytes`, `peak_state_bytes`, `total_eviction_decisions`, `total_eviction_ops`, `eviction_ops_per_decision_milli`, `total_compute_ops`, `evictions_performed`, `budget_overflow_events`.

5. **Six Executable Negative Controls:**
   - `nc_01_default_off_guard`
   - `nc_02_retraction_resurrection_without_guard`
   - `nc_03_untrained_zero_history_rwkv`
   - `nc_04_matched_capacity_overflow_rejection`
   - `nc_05_non_monotonic_tick_or_unknown_retract_rejected`
   - `nc_06_disjoint_split_zero_overlap`

### Imperative Shell (`src/render_rwkv_retrievability.rs`, `src/main.rs`)

- CLI subcommand: `memory-lab rwkv-retrievability-benchmark --out NEW_DIRECTORY`.
- Writes deterministic `inputs.json`, `results.json`, `summary.md`, and empty 0-byte `COMPLETE` marker last; refuses to overwrite existing directories; emits zero host-local paths.
