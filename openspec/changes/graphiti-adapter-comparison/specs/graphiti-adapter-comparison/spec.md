# Pinned Graphiti temporal-graph adapter requirements (#11)

## ADDED Requirements

### Requirement: Pinned Graphiti-on-Neo4j and Graphiti-on-Relate contract comparison with honest capability and runtime separation

The harness SHALL pin `getzep/graphiti@869c1b279e01a2767a464581e1cb657ce0e39271` and `relatedb/relate@9de05355381878cfe01b64802342a64b942baf7b` (v1.1.1), declare all 8 capability dimensions separately without fabricating missing Graphiti behavior, screen Graphiti's statements against Relate before fixture execution, separate `bounded_contract_harness` from `unavailable_external_runtime`, keep `group_id` distinct from caller authorization, and report complete stage costs separately from physical telemetry.

#### Scenario: Graphiti-on-Neo4j, raw extraction, Graphiti-on-Relate, controls, and unavailable live arms run deterministically

- **GIVEN** `graphiti-adapter-comparison-v1` covering correction, overlapping conflicting claims, duplicate independent support, removal of one support, final support withdrawal, unaffected fact, unknown fact, episode deletion, and historical-knowledge queries
- **WHEN** `memory-lab graphiti-adapter-benchmark --out NEW_DIR` runs
- **THEN** Graphiti's automatic edge invalidation mismatch on overlapping claims SHALL remain visible instead of silently changing the suite oracle
- **AND** the per-statement Relate compatibility table SHALL record pass, shape difference, and failure outcomes without patching Graphiti
- **AND** the side-by-side Neo4j-vs-Relate observation diff SHALL trace every difference to a screened statement or mark it `unexplained`
- **AND** `graphiti-neo4j-live-unavailable` and `graphiti-relate-live-unavailable` SHALL report `Unavailable` distinctly from semantic `Unknown`
- **AND** perturbing evaluator-only expected labels or future events SHALL leave visible-input SHA-256 digests and adapter outputs identical
