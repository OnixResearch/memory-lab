# Pinned Cognee Postgres/pgvector adapter requirements (#17)

## ADDED Requirements

### Requirement: Pinned Cognee Postgres/pgvector contract with lab-oracle authority and explicit dependency/capability disclosure

The harness SHALL pin `topoteretes/cognee@1961133d0c68b450fe8e71941a756371e94f7c04` (`postgres_demo/adapter.py`, `PGVectorAdapter.py`, `RDFLibOntologyResolver.py`), evaluate primary no-ontology and optional user-supplied RDF-ontology conditions alongside synthetic controls and an unavailable live runtime arm, list every unsupported or partially supported capability explicitly, score exclusively with the Memory Lab oracle while recording BEAM/LoCoMo scores only as unverified upstream claims, report ingestion/extraction/retrieval/reader/retry-and-failed costs separately, and record whether any step required a non-Postgres graph store or hosted model.

#### Scenario: Primary no-ontology, RDF-ontology, synthetic controls, and unavailable live runtime execute deterministically

- **GIVEN** `cognee-adapter-comparison-v1` covering company-ontology facts, corrections, assertion retraction, overlapping claims, independent support, unaffected fact, unknown fact, temporal filter, and auto-ontology non-goal probe
- **WHEN** `memory-lab cognee-adapter-benchmark --out NEW_DIR` runs
- **THEN** both Cognee contract arms SHALL report `required_non_postgres_graph_store = false` and `required_hosted_model = false` while keeping unsupported assertion retraction, temporal filtering, and paid auto-ontology visible
- **AND** `cognee-postgres-pgvector-rdf-ontology-contract` SHALL resolve user-supplied RDF entity aliases distinctly from the no-ontology arm
- **AND** upstream BEAM/LoCoMo figures SHALL appear only in `upstream_unverified_claims` with `used_as_lab_oracle = false`
- **AND** `cognee-postgres-pgvector-live-unavailable` SHALL report `Unavailable` distinctly from semantic `Unknown`
- **AND** perturbing evaluator-only expected labels SHALL leave visible-input SHA-256 digests and outputs identical
