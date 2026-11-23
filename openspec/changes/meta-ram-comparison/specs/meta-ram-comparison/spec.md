# Meta RAM Self-Improving Memory evaluation requirements (#14)

## ADDED Requirements

### Requirement: Factorized separation of optimized harness gain from distilled-model gain on disjoint splits

The harness SHALL evaluate Meta RAM (*discover, demonstrate, distill*) on correction and retraction tasks using disjoint development, selection, and final splits, factorizing `base-model-unoptimized-harness`, `ram-discovered-harness-base-reader`, `ram-distilled-model-unoptimized-harness`, and `ram-combined-harness-plus-distilled-contract` so harness gain, distilled-model gain, and interaction delta are reported separately alongside discovery/distillation phase costs and an explicitly `Unavailable` live distilled-weights arm.

#### Scenario: Factorized RAM attribution and unavailable live runtime execute deterministically

- **GIVEN** `meta-ram-comparison-v1` with disjoint development, selection, and final correction/retraction/conflict/unaffected/unknown episodes
- **WHEN** `memory-lab meta-ram-benchmark --out NEW_DIR` runs
- **THEN** the report SHALL decompose `harness_only_delta_hits`, `distilled_only_delta_hits`, `combined_delta_hits`, and `interaction_delta_hits` separately on the final split and overall
- **AND** discovery search costs and failed candidate harness attempts SHALL be accounted separately from demonstration/reader inference
- **AND** `ram-live-distilled-weights-unavailable` SHALL report `Unavailable` distinctly from semantic `Unknown`
- **AND** perturbing evaluator-only expected labels SHALL leave visible-input SHA-256 digests and outputs identical
