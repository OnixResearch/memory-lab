# MemT-1.0 latent FP32 delta-rule state vs explicit retractable memory requirements (#19)

## ADDED Requirements

### Requirement: Default-off bounded contract harness pinning MemTensor/MemT-1.0-Pro

`MemtLatentStateConfig::default().enabled` SHALL be `false`, and evaluation/arm builders SHALL fail closed unless explicitly opted in (`enabled == true`). The harness SHALL pin `MemTensor/MemT-1.0-Pro@046a1626642f804033cd05330dced47955acdf58` (`modeling_memt.py:67-198`, `arXiv:2610.26825`, `OpenMDW-1.1`), execute pure-Rust `bounded_contract_harness` arms without copying `modeling_memt.py`, keep live `MemT-1.0-Nano` GPU execution separated as `unavailable_external_runtime`, treat upstream benchmark claims as non-gating, and leave all prior suites, lockfiles, and evidence directories untouched.

#### Scenario: Default-off guard fails closed

- **GIVEN** `MemtLatentStateConfig::default()` (`enabled == false`)
- **WHEN** `evaluate_memt_latent_state` or `opt_in_arms` is called
- **THEN** execution SHALL fail closed with an explicit opt-in error without returning benchmark results

#### Scenario: Dense FP32 Gated DeltaNet-2 state, .safetensors persistence, and commit=False immutability

- **GIVEN** the pure-Rust FP32 associative state `[4, 32, 32]` (`16,384` raw FP32 bytes)
- **WHEN** `commit=True` turn-boundary updates run, `.safetensors` `save_state` / `create_session(state=...)` round-trips run, and `commit=False` read-only queries execute
- **THEN** FP32 updates SHALL match the independent scalar reference within `<= 1e-6`, `.safetensors` round-trips SHALL be bit-exact (`0` ULPs), and `commit=False` queries SHALL leave state bytes bit-for-bit identical

### Requirement: Correction-retraction and bitemporal valid-time vs revision-time comparison

The benchmark SHALL evaluate `memt_latent_inplace_no_rollback`, `memt_latent_snapshot_rollback_replay`, `hybrid_memt_snapshot_plus_lineage`, `active_records`, and `lineage_retraction_supersession` (plus `memt_1_0_nano_gpu_unavailable`) on both correction-retraction (including transitive derived-verdict invalidation and supersession) and bitemporal queries (`as_of_valid_time` vs `as_of_tx_time`, retroactive truncation, delayed correction, and policy erasure).

#### Scenario: In-place overwrite exposes stale/transitive/future leakage while snapshot-rollback replay pays explicit storage and replay cost

- **GIVEN** base assertions, transitive `Derive` verdicts, erratum retractions, post-fix supersessions, and bitemporal valid-time/tx-time commits
- **WHEN** `memt-latent-state-benchmark --out NEW_DIR` evaluates all arms
- **THEN** `memt_latent_inplace_no_rollback` SHALL honestly expose stale/transitive leakage and historical future leakage
- **AND** `memt_latent_snapshot_rollback_replay` SHALL eliminate stale and future leakage via `.safetensors` rollback-replay while explicitly accounting for `snapshot_storage_bytes`, `replay_rollbacks`, `replay_turns_reencoded`, `replay_tokens_reencoded`, and `replay_delta_ops`
- **AND** `lineage_retraction_supersession` SHALL achieve exact compliance on both suites with zero dense snapshot storage and zero replay delta ops

#### Scenario: Provenance honesty, gold-label blindness, and negative controls

- **GIVEN** dense latent state queries and explicit retractable store queries
- **WHEN** citations are evaluated and negative controls execute
- **THEN** dense latent arms (`memt_latent_inplace_no_rollback`, `memt_latent_snapshot_rollback_replay`) SHALL return `ProvenanceCitation::Unsupported` (never fabricated assertion IDs)
- **AND** mutating hidden evaluator labels SHALL leave `visible_input_digest_sha256` and all adapter outputs unchanged
- **AND** all 7 executable negative controls SHALL detect and reject/flag injected faults without panicking
