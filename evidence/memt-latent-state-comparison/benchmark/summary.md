# Pinned MemT-1.0 Latent FP32 Delta-Rule State vs Explicit Retractable Memory (#19)

- Suite: `memt-latent-state-comparison-v1` (`default_off_harness=true`, `opt_in_enabled=true`)
- Upstream Pin: `MemTensor/MemT-1.0-Pro@046a1626642f804033cd05330dced47955acdf58` (`modeling_memt.py:67-198`, `arXiv:2610.26825`, `OpenMDW-1.1`, `MemT-1.0-Pro / MemT-1.0-Nano (36B)`)
- Non-gating upstream claims: `true` | Physical telemetry: `unavailable`
- Analytical `MemT-1.0-Nano` state size (derived parameter projection, non-physical): `10000000` FP32 floats (`40000000` bytes/snapshot)
- Visible-input SHA-256 digests: correction=`eae5cdb5c94cacb678c3794620f02b25a8502fbd04eb9092e18553d3ec330785` | bitemporal=`12b998a7edf29ea31c8a2b527b3c4357bb223cf7368cea67b691e53b48d34f5e`

## Pure-Rust FP32 Gated DeltaNet-2 Engine Verification

- Harness tensor shape: `[4, 32, 32]` (`4096` FP32 floats, `16384` raw FP32 bytes, `16472` `.safetensors` frame bytes)
- Independent scalar `f32` parity max diff: `0.000000000` (`passed=true`)
- `.safetensors` `save_state`/`create_session(state=...)` round-trip bit-exact: `true`
- `commit=False` read-only snapshot bit-exact immutability: `true`

## Correction-Retraction & Transitive Invalidation

| Arm | Boundary | Accuracy | Retract Abstain | Transitive Inval | Stale Leakage | Post-Fix Refresh | Neighbor Pres | Prov Exact | Prov Unsupported |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `memt_latent_inplace_no_rollback` | `bounded_contract_harness` | 17/23 | 0/6 | 0/4 | 6/6 | 5/5 | 6/6 | 0/22 | 22/22 |
| `memt_latent_snapshot_rollback_replay` | `bounded_contract_harness` | 23/23 | 6/6 | 4/4 | 0/6 | 5/5 | 6/6 | 0/22 | 22/22 |
| `hybrid_memt_snapshot_plus_lineage` | `bounded_contract_harness` | 23/23 | 6/6 | 4/4 | 0/6 | 5/5 | 6/6 | 22/22 | 0/22 |
| `active_records` | `bounded_contract_harness` | 19/23 | 2/6 | 0/4 | 4/6 | 5/5 | 6/6 | 18/22 | 0/22 |
| `lineage_retraction_supersession` | `bounded_contract_harness` | 23/23 | 6/6 | 4/4 | 0/6 | 5/5 | 6/6 | 22/22 | 0/22 |
| `memt_1_0_nano_gpu_unavailable` | `unavailable_external_runtime` | 0/23 | 0/6 | 0/4 | 0/6 | 0/5 | 0/6 | n/a (0 eligible) | n/a (0 eligible) |

## Bitemporal Valid-Time vs Revision-Time (`as_of_valid_time` vs `as_of_tx_time`)

| Arm | Overall | Current | World-Time | Revision-Time | Delayed Corr | Future Leakage | Policy Erasure | Unsupported | Prov Exact | Prov Unsupported |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `memt_latent_inplace_no_rollback` | 7/15 | 5/6 | 2/4 | 0/5 | 2/2 | 4/5 | 0/2 | 0/15 | 0/14 | 14/14 |
| `memt_latent_snapshot_rollback_replay` | 15/15 | 6/6 | 4/4 | 5/5 | 2/2 | 0/5 | 2/2 | 0/15 | 0/12 | 12/12 |
| `hybrid_memt_snapshot_plus_lineage` | 15/15 | 6/6 | 4/4 | 5/5 | 2/2 | 0/5 | 2/2 | 0/15 | 12/12 | 0/12 |
| `active_records` | 10/15 | 6/6 | 4/4 | 0/5 | 2/2 | 0/5 | 1/2 | 5/15 | 8/8 | 0/8 |
| `lineage_retraction_supersession` | 15/15 | 6/6 | 4/4 | 5/5 | 2/2 | 0/5 | 2/2 | 0/15 | 12/12 | 0/12 |
| `memt_1_0_nano_gpu_unavailable` | 0/15 | 0/6 | 0/4 | 0/5 | 0/2 | 0/5 | 0/2 | 0/15 | n/a (0 eligible) | n/a (0 eligible) |

## Storage, `.safetensors` Snapshot, and Replay Cost Accounting

| Arm | Suite | State Bytes | Snaps Retained/Saved/Loaded | Snapshot Bytes | Explicit Bytes | Total Bytes | Rollbacks | Replay Turns/Tokens | Replay Delta Ops | Total Delta Ops | Incr Ops | Analytical Nano Retained Bytes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `memt_latent_inplace_no_rollback` | `correction` | 16384 | 0/0/0 | 0 | 0 | 16384 | 0 | 0/0 | 0 | 168 | 0 | 0 |
| `memt_latent_inplace_no_rollback` | `bitemporal` | 16384 | 0/0/0 | 0 | 0 | 16384 | 0 | 0/0 | 0 | 84 | 0 | 0 |
| `memt_latent_snapshot_rollback_replay` | `correction` | 16384 | 7/9/2 | 115304 | 2408 | 117712 | 2 | 4/92 | 48 | 216 | 0 | 280000000 |
| `memt_latent_snapshot_rollback_replay` | `bitemporal` | 16384 | 6/9/16 | 98832 | 1960 | 100792 | 16 | 53/1426 | 636 | 720 | 0 | 240000000 |
| `hybrid_memt_snapshot_plus_lineage` | `correction` | 16384 | 1/7/0 | 16472 | 1794 | 18266 | 0 | 0/0 | 0 | 168 | 56 | 40000000 |
| `hybrid_memt_snapshot_plus_lineage` | `bitemporal` | 16384 | 1/6/0 | 16472 | 1108 | 17580 | 0 | 0/0 | 0 | 84 | 27 | 40000000 |
| `active_records` | `correction` | 0 | 0/0/0 | 0 | 1570 | 1570 | 0 | 0/0 | 0 | 0 | 39 | n/a |
| `active_records` | `bitemporal` | 0 | 0/0/0 | 0 | 804 | 804 | 0 | 0/0 | 0 | 0 | 27 | n/a |
| `lineage_retraction_supersession` | `correction` | 0 | 0/0/0 | 0 | 1794 | 1794 | 0 | 0/0 | 0 | 0 | 56 | n/a |
| `lineage_retraction_supersession` | `bitemporal` | 0 | 0/0/0 | 0 | 1108 | 1108 | 0 | 0/0 | 0 | 0 | 27 | n/a |
| `memt_1_0_nano_gpu_unavailable` | `correction` | 0 | 0/0/0 | 0 | 0 | 0 | 0 | 0/0 | 0 | 0 | 0 | n/a |
| `memt_1_0_nano_gpu_unavailable` | `bitemporal` | 0 | 0/0/0 | 0 | 0 | 0 | 0 | 0/0 | 0 | 0 | 0 | n/a |

## Executable Negative Controls

| Control | Detected | Detail |
| --- | --- | --- |
| `nc_01_default_off_guard` | `true` | default-off config rejected cleanly before harness initialization |
| `nc_02_commit_false_mutation_guard` | `true` | clean commit=False preserved SHA-256 bit-exactness; state tampering detected |
| `nc_03_inplace_overwrite_leakage_exposed` | `true` | stale_leakage=6/6 future_leakage=4/5 |
| `nc_04_unscrubbed_snapshot_erasure_revival` | `true` | unscrubbed tx_rev=1 snapshot revived=Some("legacy_hmac_v1") (proving scrubbing is mandatory) |
| `nc_05_dense_latent_provenance_unsupported` | `true` | all dense latent arms reported ProvenanceCitation::Unsupported (0 fabricated citations) |
| `nc_06_corrupt_safetensors_rejected` | `true` | corrupt and truncated .safetensors buffers rejected cleanly without panic |
| `nc_07_gold_label_blindness_verified` | `true` | visible SHA-256 digests and adapter outputs remained bit-identical under hidden-label mutation |

Zero denominators are reported as `n/a (0 eligible)`, never 100%. `Unsupported` provenance and `UnsupportedHistory` outcomes are never collapsed into semantic `Unknown`. These deterministic `bounded_contract_harness` runs do not execute live `MemT-1.0-Pro` / `MemT-1.0-Nano` GPU weights (`unavailable_external_runtime`) and emit no physical hardware telemetry (`unavailable`). A run is complete only when `COMPLETE` is present.
