# Fast-weight Titans/TTT sidecars vs Mneme-backed retractable memory (#25)

## Why

Test-time plasticity architectures—TTT (Sun et al., `arXiv:2407.04620`), Titans (Behrouz, Zhong, & Mirrokni, `arXiv:2501.00663`), MIRAS (`arXiv:2504.13173`), and Nested Learning (Behrouz et al., NeurIPS)—augment frozen backbones with online-updated neural memory modules driven by momentum-based surprise gradients and adaptive forgetting. While fast weights can retain novel information after short-term context flush with zero external retrieval hops, unconstrained online plasticity in dense weights introduces collateral interference on previously known facts (observed in `OnixResearch/rsi-lab#163` Wave H zero-alpha diagnostics) and lacks explicit selective retraction or causal lineage invalidation.

By contrast, an external durable store following `OnixResearch/mneme` (`b274a31eb0776e5415e9aebb52a237c236a577d6`, consuming `OnixResearch/mneme-core@f3b2653be721c1fe182ff957a9d39dad73e7928c`) semantics supports source-attributed, time-scoped claims and exact selective retraction cascades without collateral weight corruption, at the cost of explicit workspace/retrieval hops. A Complementary Learning Systems (CLS) hybrid pairs a fast-weight sidecar for transient working state with a slow authoritative retractable store.

Issue #25 adds a default-off, purely engineering-grounded, deterministic benchmark comparing these three architectures under matched step/token budgets on measurable memory properties only (`synthetic_contract_fixture: true`, `phenomenal_consciousness_claim: false`).

## Honest Execution Boundary

- Offline runs execute pure dependency-free Rust **bounded contract harnesses** (`execution_mode = "bounded_contract_harness"`) with real linear/MLP fast-weight algebra, real momentum-surprise updates, real adaptive forgetting, real `||ΔW||_F` tracking, and an independently authored scalar reference verified to `<= 1e-12` parity.
- Full-scale GPU/TPU LLM + neural-memory checkpoint execution and physical latency/VRAM/energy measurements remain explicitly separated as `unavailable_hardware_runtime` (never collapsed into semantic `Unknown` or fabricated telemetry).
- Existing suites (`#1`–`#18`, `correction-retraction-v1`, `rsi-parity-erratum-v1`, `bitemporal-valid-time-revision-v1`), `Cargo.toml`, `Cargo.lock`, `flake.nix`, `flake.lock`, and all prior `evidence/` directories remain completely untouched.

## What changes

- Add pure deterministic domain, miniature Titans/TTT residual fast-weight sidecar, independent scalar reference, Mneme retractable claim/lineage store, hybrid CLS arm, 3 diagnostic stages, and 8 executable negative controls in `src/fast_weight_sidecars.rs`.
- Add deterministic JSON and Markdown renderer in `src/render_fast_weight.rs`.
- Wire `memory-lab benchmark-fast-weight-sidecars --out NEW_DIR` in `src/main.rs` and export `pub mod fast_weight_sidecars;` in `src/lib.rs`.
- Add comprehensive integration and CLI tests (`tests/fast_weight_sidecars.rs`, `tests/cli.rs`) and retain 2-run byte-identical evidence under `evidence/fast-weight-vs-retractable/`.
