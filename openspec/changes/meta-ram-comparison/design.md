# Design: Meta RAM Self-Improving Memory evaluation (#14)

## Architecture

- **`src/meta_ram.rs` (pure functional core):**
  - `RamPhaseAccounting`: separates `discovery_search_ops`, `failed_candidate_harness_ops`, `distillation_training_ops` (explicitly marked owned by `OnixResearch/rsi-lab#104`), `demonstration_retrieval_ops`, and `reader_inference_ops`; physical GPU/wall-clock telemetry explicitly `unavailable`.
  - `RamConditionDescriptor`: records `harness_optimized: bool`, `weights_distilled: bool`, `upstream_repo = "facebookresearch/RAM"`, `upstream_pin_status = "unpinned_upstream_proposal_reference"`, `rsi_lab_pairing = "OnixResearch/rsi-lab#104"`, `execution_mode`, and capability matrix.
  - `AttributionDecomposition`: computes exact final-split and overall hit deltas across the 2x2 factorized arms:
    - `harness_only_delta_hits = discovered_harness_hits - base_hits`
    - `distilled_only_delta_hits = distilled_only_hits - base_hits`
    - `combined_delta_hits = combined_hits - base_hits`
    - `interaction_delta_hits = combined_delta_hits - harness_only_delta_hits - distilled_only_delta_hits`
  - Disjoint split enforcement (`EvalFamily::Development` for harness discovery, `EvalFamily::Selection` for candidate validation, `EvalFamily::Final` for held-out unseen episodes) with per-split accuracy, refresh, preservation, stale, and citation validity metrics.
  - Strictly answer-blind `RamVisibleQuery` with SHA-256 `visible_input_digest_sha256()`.
- **`src/meta_ram_adapters.rs`:**
  - `base-model-unoptimized-harness`: naive overwrite + recency heuristic without retraction/conflict verification.
  - `ram-discovered-harness-base-reader`: discovered structured retraction-and-conflict verification skill paired with the unchanged base reader (isolates harness-only gain).
  - `ram-distilled-model-unoptimized-harness`: distilled policy operating under the unoptimized harness (captures simple correction patterns seen in discovery, but still misses unseen conflict preservation and exact provenance checks without the harness — exposing distilled-only vs harness-only separation).
  - `ram-combined-harness-plus-distilled-contract`: discovered harness + distilled policy combined.
  - `active-records-synthetic`, `latest-assertion-synthetic`, and `ram-live-distilled-weights-unavailable` (`Unavailable` offline).
- **Imperative CLI shell:** `meta-ram-benchmark --out NEW_DIR`.
