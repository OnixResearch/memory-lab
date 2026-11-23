# Pinned Memorilla learned-memory-token adapter comparison (#16)

## Why

Memorilla (`arXiv:2610.21375`, `snap-stanford/memorilla`, `huggingface.co/memorilla/Memorilla-Qwen3-8B`) encodes a document collection into a small bank of learned memory tokens for an 8B model. Memory Lab covers structured, derived-state, temporal-graph, and case-bank adapters (`#1`, `#2`, `#11`, `#13`), but had no learned-memory-token condition. Issue #16 adds a pinned Memorilla adapter condition on changing-evidence histories with **corpus-preparation cost accounted for as in `#9`** (two-phase corpus-only preparation, re-encoding cost on mutations, and amortization break-even).

## Honest Execution Boundary

Upstream references (`snap-stanford/memorilla`, `memorilla/Memorilla-Qwen3-8B`, `arXiv:2610.21375`) are recorded honestly with `upstream_pin_status = "upstream_checkpoint_and_repo_reference"` (no fabricated git SHA). Offline runs execute **bounded contract harnesses** (`execution_mode = "bounded_contract_harness"`) comparing static learned tokens vs re-encode-on-change learned tokens alongside explicit-memory synthetic controls and an explicitly `Unavailable` live `Memorilla-Qwen3-8B` GPU runtime arm (`execution_mode = "unavailable_external_runtime"`).

## What changes

- Add pure deterministic domain, two-phase corpus-only preparation SHA-256 digest (`#9`), re-encoding & amortization break-even accounting, capability matrix, independent replay oracle, and visible-input SHA-256 guards in `src/memorilla_adapter.rs`.
- Add changing-evidence corpus fixture (`memorilla-adapter-comparison-v1`) covering initial encoding, corrections, retractions, duplicate independent support, simultaneous conflict, unaffected fact, unknown fact, and temporal query in `src/memorilla_adapter_fixture.rs`.
- Add `memorilla-static-tokens-contract`, `memorilla-reencode-on-change-contract`, `active-records-synthetic`, `latest-assertion-synthetic`, and `memorilla-qwen3-8b-live-unavailable` in `src/memorilla_adapter_adapters.rs`.
- Wire `memory-lab memorilla-adapter-benchmark --out NEW_DIR` and retain verified deterministic evidence under `evidence/memorilla-adapter-comparison/`.
