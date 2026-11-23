# Pinned Cognee Postgres/pgvector Comparison Report (#17)

Suite: `cognee-adapter-comparison-v1`; 3 checkpoints, 8 queries.

Oracle authority: `memory_lab_independent_replay_oracle`.
Live runtime executed: `false`.
Any step required non-Postgres graph store: `false`.
Any step required hosted model: `false`.
Physical telemetry: `unavailable`.

| Arm | Mode | RDF Ontology | Non-PG Graph | Hosted Model | Reader Acc | Grounded Acc | Retries/Fail Ops | Unsupported | Unavailable |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| cognee-postgres-pgvector-no-ontology-contract | bounded_contract_harness | false | false | false | 4/8 | 4/8 | 4 | 2 | 0 |
| cognee-postgres-pgvector-rdf-ontology-contract | bounded_contract_harness | true | false | false | 5/8 | 5/8 | 4 | 2 | 0 |
| active-records-synthetic | synthetic_baseline | false | false | false | 7/8 | 7/8 | 0 | 1 | 0 |
| latest-assertion-synthetic | synthetic_baseline | false | false | false | 4/8 | 3/8 | 0 | 1 | 0 |
| cognee-postgres-pgvector-live-unavailable | unavailable_external_runtime | false | false | false | 0/8 | 0/8 | 0 | 0 | 8 |

## Upstream unverified claims (NOT used as lab oracle)

- **LoCoMo**: 91% (poster claim, unverified) (`upstream_external_claim`, `used_as_lab_oracle=false`, `verified_by_lab=false`)
- **BEAM**: 79% (Cognee-native rubric claim, unverified) (`cognee/eval_framework/beam/eval/metrics/beam_rubric.py`, `used_as_lab_oracle=false`, `verified_by_lab=false`)
