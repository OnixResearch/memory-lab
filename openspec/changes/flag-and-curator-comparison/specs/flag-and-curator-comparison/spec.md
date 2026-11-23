# Flag-and-curator comparison requirements

## ADDED Requirements

### Requirement: Opt-in suite comparing immediate working writers against flag-and-curator updates

The harness SHALL provide an explicit opt-in suite `flag-curator-vs-direct-write-v1` (never part of default `benchmark`, preserving `correction-retraction-v1` unchanged) comparing `direct-write-overwrite`, `direct-write-append`, `flag-and-curator`, and `unavailable-model-curator` on identical authored checkpoints.

#### Scenario: Multi-writer disagreement separates false consensus, store contradictions, and curator cadence latency

- **GIVEN** `flag-curator-vs-direct-write-v1` containing a correction, a retraction, an unaffected fact, a missing fact, and two writers (`writer-alpha`, `writer-beta`) that disagree
- **WHEN** `memory-lab curator-benchmark --out NEW_DIR` runs
- **THEN** `direct-write-overwrite` SHALL exhibit `false_consensus_count > 0`
- **AND** `direct-write-append` SHALL exhibit `contradiction_count > 0`
- **AND** `flag-and-curator` SHALL keep `false_consensus_count == 0`, surface conflicts, resolve verified corrections and retractions at curator cadence, and explicitly report `curator_resolution_latency_checkpoints` and `curator_ops_cost`
- **AND** `unavailable-model-curator` SHALL report `Unavailable` without requiring external accounts or counting as a pass
