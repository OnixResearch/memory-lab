# Meta RAM Self-Improving Memory bounded evaluation and attribution decomposition (#14)

## Why

Meta's RAM project (*Self-Improving Memory: discover, demonstrate, distill*; `https://facebookresearch.github.io/RAM/blogs/self_improving_memory`, `https://github.com/facebookresearch/RAM`) describes agents that discover memory-management skills via harness optimization and then distill those skills into model weights. Issue #14 adds it as a comparison condition for correction and retraction tasks, **separating the optimized harness from the distilled model so gains from each are visible**, while respecting ownership boundaries (`OnixResearch/rsi-lab#104` owns training/distillation; Inference Lab owns model execution; Memory Lab owns comparative evaluation).

## Honest Execution Boundary

Upstream `facebookresearch/RAM` is referenced honestly as an unpinned upstream proposal reference (`upstream_pin_status = "unpinned_upstream_proposal_reference"`, no fabricated commit SHA). Offline runs execute **bounded contract harnesses** (`execution_mode = "bounded_contract_harness"`) across a factorized 2x2 harness-vs-distilled design alongside standard synthetic controls and an explicitly `Unavailable` live distilled-weights runtime arm (`execution_mode = "unavailable_external_runtime"`). Author claims are recorded strictly as unverified upstream claims.

## What changes

- Add pure deterministic domain, discover/demonstrate/distill phase accounting, disjoint development/selection/final splits, 2x2 attribution decomposition (`harness_only_delta`, `distilled_only_delta`, `combined_delta`, `interaction_delta`), independent replay oracle, and visible-input SHA-256 guards in `src/meta_ram.rs`.
- Add disjoint development/selection/final correction-and-retraction episodes (`meta-ram-comparison-v1`) in `src/meta_ram_fixture.rs`.
- Add factorized contract arms (`base-model-unoptimized-harness`, `ram-discovered-harness-base-reader`, `ram-distilled-model-unoptimized-harness`, `ram-combined-harness-plus-distilled-contract`), synthetic controls (`active-records-synthetic`, `latest-assertion-synthetic`), and `ram-live-distilled-weights-unavailable` in `src/meta_ram_adapters.rs`.
- Wire `memory-lab meta-ram-benchmark --out NEW_DIR` and retain verified deterministic evidence under `evidence/meta-ram-comparison/`.
