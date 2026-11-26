# Compare RWKV-based retrievability/decay predictor against deterministic recency and FSRS-style baselines (#22, default-off)

## Why

Memory eviction and compaction policies often rely on simple recency (LRU) or raw access frequency (LFU), or on two-parameter Markovian spaced-repetition stability–difficulty curves (FSRS). However, agent memory traces frequently exhibit **non-Markovian, bursty, and multi-lapse histories**: massed cramming bursts inflate short-term recency and raw frequency without producing durable consolidation, while repeated lapses create post-lapse fragility that depends on the sequence of intervals and outcomes rather than only the most recent timestamp or scalar count.

An experimental Anki scheduler (`PantsuThief` X post `2026-11-19`) proposed using a small RWKV recurrent model to predict item retrievability directly from review history. Keeping those unverified author claims strictly non-gating and separating any external checkpoint as `unavailable_external_runtime`, this change implements Memory Lab issue `#22`: a **default-off** pure-Rust RWKV-style recurrent state decay/retrievability predictor (`rwkv_retrievability_predictor`) benchmarked against deterministic **recency/LRU**, **LFU/frequency**, and **FSRS-style power-law stability–difficulty–retrievability** baselines under strict matched retention-capacity budgets (`max_retained_items` / `max_retained_bytes`), non-Markovian/bursty/multi-lapse histories, calibration scoring (Brier, log-loss, ECE), and correction/retraction safety.

## Honest Execution Boundary

- Offline runs execute pure dependency-free Rust **bounded contract harnesses** (`execution_boundary = "bounded_contract_harness"`) with deterministic compute-op and per-item state-byte accounting (`per_item_state_bytes`, `eviction_ops_per_decision_milli`, `peak_state_bytes`).
- Calibration weights for `rwkv_retrievability_predictor` are fitted deterministically on a strictly **disjoint** synthetic training split (`disjoint_training_split`) with zero seed, ID, or key overlap against evaluation suites.
- Any external Anki RWKV model checkpoint remains explicitly separated as `unavailable_external_runtime` (`rwkv_external_anki_checkpoint_unavailable`), and physical wall-clock/VRAM/energy telemetry stays explicitly `unavailable`.
- `RwkvRetrievabilityConfig::default()` sets `enabled = false`. All existing suites (`#1`–`#18`, `#21`, `#25`), `Cargo.toml`, `Cargo.lock`, `flake.nix`, `flake.lock`, and all prior `evidence/` directories remain completely untouched.

## What changes

- Log the experimental Anki RWKV scheduler (`PantsuThief`, `2026-11-19`) as non-gating related work in `docs/source-review.md`.
- Add pure deterministic domain, default-off configuration guard, independent event-replay oracle, decoupled fixed reader, calibration metrics (Brier, log-loss, ECE), and eviction cost/state accounting in `src/rwkv_retrievability.rs`.
- Add disjoint training split generator, independent ground-truth non-Markovian simulator, canonical suite `rwkv-retrievability-decay-v1`, and seeded multi-horizon generators in `src/rwkv_retrievability_fixture.rs`.
- Add pure-Rust RWKV WKV recurrent cell, disjoint-split deterministic calibration, 7 comparison arms (including `rwkv_retrievability_no_retraction_guard` and `rwkv_retrievability_untrained` negative controls plus `rwkv_external_anki_checkpoint_unavailable`), and 6 executable negative controls in `src/rwkv_retrievability_adapters.rs`.
- Add deterministic JSON/Markdown renderer (`src/render_rwkv_retrievability.rs`) and wire `memory-lab rwkv-retrievability-benchmark --out NEW_DIR` in `src/main.rs` and `src/lib.rs`.
- Add integration, multi-seed, calibration, and CLI repeatability tests (`tests/rwkv_retrievability.rs`, `tests/cli.rs`), update `README.md`, and retain deterministic evidence under `evidence/rwkv-retrievability-decay-comparison/`.
