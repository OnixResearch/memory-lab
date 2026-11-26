# Compare pinned MemT-1.0 latent FP32 delta-rule state against explicit retractable memory (#19, default-off)

## Why

Persistent-memory architectures based on constant-size latent associative state — exemplified by `MemTensor/MemT-1.0-Pro` (pinned commit `046a1626642f804033cd05330dced47955acdf58`, `modeling_memt.py:67-198`, `arXiv:2610.26825`, `OpenMDW-1.1`; family includes 36B `MemT-1.0-Nano` with 10M dynamic FP32 state) — maintain a fixed-shape FP32 Gated DeltaNet-2 associative state tensor persisted as `.safetensors` checkpoints (`save_state` / `create_session(state=...)`), distinguishing read-only frozen queries (`commit=False`) from turn-boundary writes (`commit=True`).

Unlike explicit provenance-tracked retractable memory (`mneme`, `memory-ir`), dense FP32 delta-rule state provides no per-assertion provenance citations and cannot selectively retract a superseded or withdrawn assertion — or transitively invalidate derived verdicts — without rolling back to an earlier `.safetensors` snapshot and re-encoding surviving turns. Similarly, bitemporal valid-time (`as_of_valid_time`) vs. revision/transaction-time (`as_of_tx_time`) queries and policy erasure expose a structural tradeoff between in-place overwrite leakage, `.safetensors` snapshot storage + replay token/op overhead, and explicit lineage/bitemporal indexing.

Upstream benchmark rankings in `arXiv:2610.26825` are unverified author claims and remain strictly **non-gating**. Issue `#19` adds a **default-off** (`MemtLatentStateConfig::default().enabled == false`), deterministic, pure-Rust bounded contract harness comparing MemT-style latent FP32 delta-rule state (with and without `.safetensors` snapshot-rollback replay) against a hybrid snapshot+lineage guard and explicit retractable memory (`active-records` and `lineage-retraction-supersession`).

## Honest Execution Boundary

- Offline runs execute pure dependency-free Rust **bounded contract harnesses** (`execution_boundary = "bounded_contract_harness"`) with real FP32 Gated DeltaNet-2 associative state updates (`4 x 32 x 32` FP32 state = `4,096` floats / `16,384` raw FP32 bytes), bit-exact `.safetensors` serialization/deserialization (`save_state` / `create_session(state=...)`), `commit=False` zero-mutation enforcement, and an independently authored scalar reference.
- Live GPU/Python execution of `MemTensor/MemT-1.0-Pro` / `MemT-1.0-Nano` (36B, 10M dynamic FP32 state = `40,000,000` raw FP32 bytes analytically) remains explicitly separated as `unavailable_external_runtime` (`memt_1_0_nano_gpu_unavailable`), and physical wall-clock/VRAM/energy telemetry stays explicitly `unavailable`.
- `modeling_memt.py` is **not** copied into this repository; author benchmark claims are **not** promoted as Memory Lab acceptance criteria.
- `MemtLatentStateConfig::default()` sets `enabled = false`. All prior suites (`#1`–`#18`, `#21`, `#22`, `#25`), `Cargo.toml`, `Cargo.lock`, `flake.nix`, `flake.lock`, and all prior `evidence/` directories remain completely untouched.

## What changes

- Pin `MemTensor/MemT-1.0-Pro@046a1626642f804033cd05330dced47955acdf58` (`modeling_memt.py:67-198`, `arXiv:2610.26825`, `OpenMDW-1.1`) in `docs/source-review.md` as a bounded contract reference with non-gating upstream claims.
- Add pure deterministic domain, default-off configuration guard, independent correction-retraction & bitemporal replay oracles, visible-input SHA-256 digests, explicit `.safetensors` snapshot storage & replay cost accounting, and 7 executable negative controls in `src/memt_latent_state.rs`.
- Add deterministic correction-retraction (with 1-hop & 2-hop transitive derived-verdict invalidation, supersession, and correlated neighbor preservation) and bitemporal (`as_of_valid_time` vs `as_of_tx_time`, retroactive valid-time truncation, delayed corrections, and policy erasure) fixtures in `src/memt_latent_state_fixture.rs`.
- Add pure-Rust FP32 Gated DeltaNet-2 engine, independent scalar reference, `.safetensors` serializer/validator, and 6 comparison arms (`memt_latent_inplace_no_rollback`, `memt_latent_snapshot_rollback_replay`, `hybrid_memt_snapshot_plus_lineage`, `active_records`, `lineage_retraction_supersession`, and `memt_1_0_nano_gpu_unavailable`) in `src/memt_latent_state_adapters.rs`.
- Add deterministic JSON/Markdown renderer in `src/render_memt_latent_state.rs` and wire `memory-lab memt-latent-state-benchmark --out NEW_DIR` in `src/main.rs` and `src/lib.rs`.
- Add comprehensive unit, integration, and CLI repeatability tests (`tests/memt_latent_state.rs`, `tests/cli.rs`), update `README.md` and `openspec/README.md`, and retain 2-run byte-identical evidence under `evidence/memt-latent-state-comparison/`.
