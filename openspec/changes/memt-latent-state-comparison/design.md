# Design: MemT-1.0 latent FP32 delta-rule state vs explicit retractable memory (#19)

## Architecture

### Pure Functional Core (`src/memt_latent_state.rs`, `src/memt_latent_state_fixture.rs`, `src/memt_latent_state_adapters.rs`)

Strictly `#![forbid(unsafe_code)]`, zero external dependencies, zero filesystem/clock/env/network I/O, zero global mutable state, zero float `.max()`/`.min()` calls (all floats guarded with `ensure_finite`, all divisors guarded against zero returning `Option<f64>`).

1. **Default-Off Guard (`MemtLatentStateConfig`):**
   - `MemtLatentStateConfig::default().enabled == false`.
   - `evaluate_memt_latent_state` and `opt_in_arms` fail closed unless `config.enabled == true`.

2. **Pinned MemT-1.0 Contract & Pure-Rust FP32 Gated DeltaNet-2 Engine:**
   - Pinned metadata: `MemTensor/MemT-1.0-Pro@046a1626642f804033cd05330dced47955acdf58` (`modeling_memt.py:67-198`, `arXiv:2610.26825`, `OpenMDW-1.1`).
   - Constant-size FP32 associative state `S` of shape `[4, 32, 32]` (`4,096` `f32` elements = `16,384` raw FP32 bytes).
   - `commit=True` turn-boundary write applies the gated delta-rule update per head:
     `pred = S_h * k_h`, `err = v_h - alpha * pred`, `S_h = alpha * S_h + beta * err * k_h^T`.
   - `commit=False` read-only snapshot query enforces bit-exact state immutability (`sha256(state_before) == sha256(state_after)`).
   - `.safetensors` persistence (`save_state` / `create_session_from_safetensors`) encodes a valid standard `.safetensors` binary frame (8-byte LE header length + canonical JSON tensor metadata `{"memt_state":{"dtype":"F32","shape":[4,32,32],"data_offsets":[0,16384]}}` + padded header + LE FP32 bytes) and strictly validates header bounds, dtype, shape, and payload length on load.
   - Independent scalar `f32` reference verifies delta-rule step parity within `<= 1e-6` and `.safetensors` round-trip bit-exactness (`0` ULPs).

3. **Six Comparison Arms (5 `bounded_contract_harness` + 1 `unavailable_external_runtime`):**
   - `memt_latent_inplace_no_rollback`: FP32 Gated DeltaNet-2 state with `commit=True` turn-boundary writes and `commit=False` reads, without `.safetensors` rollback or lineage graph. Exposes withdrawn-claim leakage, transitive derived-verdict leakage, valid-time overwrite & historical `as_of_tx_time` future leakage, policy-erasure non-scrubbing, and `ProvenanceCitation::Unsupported`.
   - `memt_latent_snapshot_rollback_replay`: FP32 Gated DeltaNet-2 state with `.safetensors` `save_state` snapshots per revision, `create_session(state=...)` + `commit=False` read-only queries, rollback-to-pre-retraction snapshot + surviving-turn re-encode replay (filtering retracted roots & transitive dependents), and snapshot scrubbing on `EraseFact`. Eliminates stale and future leakage while explicitly accounting for `snapshot_storage_bytes`, `replay_rollbacks`, `replay_turns_reencoded`, `replay_tokens_reencoded`, and `replay_delta_ops`, and preserving `ProvenanceCitation::Unsupported`.
   - `hybrid_memt_snapshot_plus_lineage`: Pairs MemT FP32 latent state (`commit=False`/`commit=True` + `.safetensors` snapshots) with an explicit retractable lineage and bitemporal metadata index, avoiding per-retraction full replay while restoring `ProvenanceCitation::Supported` and exact conflict/bitemporal support.
   - `active_records`: Explicit retractable baseline maintaining active assertions and current-revision valid-time bounds (`ProvenanceCitation::Supported`), but lacking transitive `depends_on` lineage propagation and historical `as_of_tx_time` indexing (`UnsupportedHistory` for `as_of_tx_time < current_tx`).
   - `lineage_retraction_supersession`: Full explicit provenance-tracked retractable + bitemporal memory (`Mneme` / `Memory IR` style) with incremental transitive `depends_on` invalidation, `supersedes`, half-open `[valid_from, valid_to)`, `as_of_tx_time` history, policy erasure without revival, conflict preservation, and `ProvenanceCitation::Supported`, at zero `.safetensors` snapshot or delta-replay cost.
   - `memt_1_0_nano_gpu_unavailable`: Explicit `unavailable_external_runtime` slot for live `MemT-1.0-Pro` / `MemT-1.0-Nano` GPU execution (with analytical reference scale `10M * 4 = 40,000,000` FP32 bytes per snapshot cleanly marked non-physical).

4. **Gold-Label Blindness, Exact Denominators, and Seven Executable Negative Controls:**
   - Adapters receive only `MemtVisibleCorrectionEvent` / `MemtVisibleBitemporalCommit` and `MemtVisibleQuery`; hidden category tags and expected answers live solely in the evaluator and independent replay oracles.
   - Zero denominators render as `null` / `n/a (0 eligible)`, never `100%`.
   - Seven executable negative controls (`nc_01_default_off_guard`, `nc_02_commit_false_mutation_rejected`, `nc_03_inplace_overwrite_leakage_exposed`, `nc_04_unscrubbed_snapshot_erasure_revival_caught`, `nc_05_fabricated_latent_provenance_rejected`, `nc_06_corrupt_safetensors_header_or_shape_rejected`, `nc_07_gold_label_blindness_verified`).

### Imperative Shell (`src/render_memt_latent_state.rs`, `src/main.rs`)

- CLI subcommand: `memory-lab memt-latent-state-benchmark --out NEW_DIRECTORY`.
- Writes deterministic `inputs.json`, `results.json`, `summary.md`, and empty 0-byte `COMPLETE` marker last; refuses to overwrite existing directories; emits zero host-local paths.
