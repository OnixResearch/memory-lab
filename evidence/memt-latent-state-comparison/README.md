# Pinned MemT-1.0 Latent FP32 Delta-Rule State vs Explicit Retractable Memory Evidence (Issue #19)

This directory retains deterministic local verification outputs for the
default-off `memt-latent-state-comparison-v1` suite (preserving all prior
suites, lockfiles, and retained evidence bundles untouched).

- Upstream pin: `MemTensor/MemT-1.0-Pro@046a1626642f804033cd05330dced47955acdf58`
  (`modeling_memt.py:67-198`, `arXiv:2610.26825`, `OpenMDW-1.1`; model family
  includes 36B `MemT-1.0-Nano` with 10M dynamic FP32 state). Upstream benchmark
  rankings are unverified author claims and strictly **non-gating**;
  `modeling_memt.py` was not copied into Memory Lab.
- Honest execution boundary:
  - `default_off_harness = true` (`MemtLatentStateConfig::default().enabled == false`)
  - `physical_telemetry_status = "unavailable"`
  - Offline runs execute `bounded_contract_harness` arms with pure-Rust `[4, 32, 32]`
    FP32 Gated DeltaNet-2 associative state (`16,384` raw FP32 bytes, `16,472`-byte
    `.safetensors` `save_state` / `create_session(state=...)` frames, `commit=False`
    bit-exact read-only queries, `commit=True` turn-boundary updates, and `0.0`
    max diff against an independent scalar `f32` reference), comparing
    `memt_latent_inplace_no_rollback`, `memt_latent_snapshot_rollback_replay`,
    `hybrid_memt_snapshot_plus_lineage`, `active_records`, and
    `lineage_retraction_supersession` across correction-retraction (with 1-hop and
    2-hop transitive derived-verdict invalidation) and bitemporal
    (`as_of_valid_time` vs `as_of_tx_time`, delayed corrections, retroactive
    truncations, and policy erasure) suites, alongside 7 executable negative
    controls.
  - Live `MemT-1.0-Pro` / `MemT-1.0-Nano` GPU execution remains explicitly
    separated as `unavailable_external_runtime` (`memt_1_0_nano_gpu_unavailable`).

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab memt-latent-state-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty 0-byte completion marker written last.
