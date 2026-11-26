# Compare Shelley-style automatic compaction against single-action compaction and full-history controls (#21, default-off)

## Why

Production long-running coding agents such as Shelley (`https://blog.exe.dev/compaction`, Philip Zeyliger & Maisem Ali, 2026-10-27) mitigate the quadratic $O(N^2)$ agent prompt-resend cost curve using **automatic context-threshold compaction-in-place**: at a configurable context budget (~200k tokens in production), the harness nudges the model to trim bulky tool outputs and squish older conversation segments into rewritten summary notes with pointers to archived originals, guarded by a summary-size linter.

While threshold-triggered compaction avoids the per-action overhead of single-action resets (`#15`) and the context overflows of uncompacted full history, carrying rewritten summaries forward across multiple compaction cycles introduces a critical persistent-memory failure mode: **stale-summary poisoning ("zombie facts")**. If an assertion was already squished into a prior summary and is later retracted or corrected, a naive summary carry-over continues asserting the withdrawn claim or surfaces a spurious conflict. Conversely, overly aggressive summary compression without pinned invariants can silently drop early long-horizon facts.

This change implements Memory Lab issue `#21`: a **default-off** deterministic benchmark (`shelley-auto-compaction-v1`) plus an opt-in bridge onto `#15`'s `compaction-regimes-v1` comparing retraction-aware Shelley-style automatic compaction (`shelley_auto_compaction`) against a naive summary carry-over negative control (`shelley_auto_compaction_naive`), `#15` single-action and periodic-threshold controls, full-history uncompacted control, and an explicit unavailable live LLM compactor arm.

## Honest Execution Boundary

- Offline runs execute pure dependency-free Rust **bounded contract harnesses** (`execution_boundary = "bounded_contract_harness"`) with deterministic token/byte/cost accounting (quadratic prompt-token resend accumulation, compaction trigger overhead, linter retry rounds, summary vs pinned vs dropped tokens, archival pointers, and logical latency units).
- Live frontier-LLM compaction-in-place and SQLite conversation introspection remain explicitly separated as `unavailable_external_runtime` (`shelley_model_compactor_unavailable`), and physical wall-clock/USD/VRAM telemetry stays explicitly `unavailable`.
- `ShelleyCompactionConfig::default()` sets `enabled = false`. All existing suites (`#1`–`#18`, `#25`), `compaction_adapters::default_arms()`, `Cargo.toml`, `Cargo.lock`, `flake.nix`, `flake.lock`, and all prior `evidence/` directories remain completely untouched.

## What changes

- Add pure deterministic domain, default-off configuration guard, independent replay oracle, and token/byte/cost accounting in `src/shelley_compaction.rs`.
- Add canonical and seeded multi-cycle fixtures in `src/shelley_compaction_fixture.rs`.
- Add 7 comparison arms, 6 executable negative controls, and an opt-in `#15` bridge in `src/shelley_compaction_adapters.rs`.
- Add deterministic JSON/Markdown renderer (`src/render_shelley_compaction.rs`) and wire `memory-lab shelley-compaction-benchmark --out NEW_DIR` in `src/main.rs` and `src/lib.rs`.
- Add integration and CLI tests (`tests/shelley_compaction.rs`, `tests/cli.rs`) and retain deterministic evidence under `evidence/shelley-auto-compaction-comparison/`.
