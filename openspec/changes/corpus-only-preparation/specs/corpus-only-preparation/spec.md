# Corpus-only preparation requirements

## ADDED Requirements

### Requirement: Two-phase corpus-only preparation isolates study inputs and reports amortized cost curves

The harness SHALL run corpus-only preparation with zero visibility into downstream questions or gold labels, freeze and SHA-256 hash study artifacts before evaluation, reset transient state between queries, charge all exploration/generation/failed-prep/loading/query costs, and report accuracy-vs-cost curves, weighted expertise, amortized cost across query counts, and separate executable vs rubric-judge verification.

#### Scenario: Study preparation isolation, amortization, and failure accounting are enforced

- **GIVEN** `corpus-prep-v1` with a frozen repository snapshot and separate `studybench_dev_mechanics`, `lineage_disjoint_final`, and `retention_regression` cohorts
- **WHEN** `memory-lab corpus-prep-benchmark --out NEW_DIR` runs
- **THEN** perturbing hidden downstream questions or gold labels SHALL leave Phase-1 preparation inputs and `artifact_digest_sha256` identical
- **AND** `failed-prep-fallback` SHALL charge its failed preparation ops into total amortized cost rather than hiding them
- **AND** `unavailable-frozen-llm-study` SHALL remain explicitly `Unavailable`
- **AND** executable-check outcomes and rubric-judge agreement SHALL be reported separately
