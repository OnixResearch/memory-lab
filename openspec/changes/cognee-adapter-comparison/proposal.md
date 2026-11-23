# Pinned Cognee Postgres/pgvector adapter comparison (#17)

## Why

Issue #17 tests the open-source Cognee memory stack (`topoteretes/cognee@1961133d0c68b450fe8e71941a756371e94f7c04`) running on the **Postgres graph backend (`postgres_demo/adapter.py`) + `pgvector` (`PGVectorAdapter.py`) with local open-weight extraction**, evaluating an optional user-supplied RDF ontology (`RDFLibOntologyResolver.py`) as a separately named condition, while explicitly excluding paid Cognee Cloud auto-ontology and rejecting Cognee's native BEAM rubric (`beam_rubric.py`) as a lab oracle.

Upstream inspected pin:
- `topoteretes/cognee@1961133d0c68b450fe8e71941a756371e94f7c04` (`postgres_demo/adapter.py`, `PGVectorAdapter.py`, `RDFLibOntologyResolver.py`, `beam_rubric.py`).
- Upstream unverified claims (recorded ONLY as upstream's own claim, never as lab targets): `tricalt` post (`91% LoCoMo`, `79% BEAM`) and Cognee Nov 19, 2026 announcement.

## Honest Execution Boundary

Offline runs execute pinned **bounded contract harnesses** (`execution_mode = "bounded_contract_harness"`) for Cognee Postgres+pgvector (without ontology and with user-supplied RDF ontology) alongside synthetic controls and an explicitly `Unavailable` live Python + PostgreSQL/pgvector + local LLM runtime arm (`execution_mode = "unavailable_external_runtime"`). Every run explicitly records whether any step required a non-Postgres graph store or a hosted model.

## What changes

- Add pure deterministic domain, capability matrix, runtime-dependency disclosure (`required_non_postgres_graph_store`, `required_hosted_model`), `upstream_unverified_claims` isolation, independent lab replay oracle, answer-blind visible-input SHA-256 guards, and stage cost accounting (including retries and failed work) in `src/cognee_adapter.rs`.
- Add supported changing-evidence fixture (`cognee-adapter-comparison-v1`) covering company-ontology facts, corrections, assertion retraction, overlapping claims, duplicate independent support, unaffected fact, unknown fact, temporal filter, and paid auto-ontology non-goal probe in `src/cognee_adapter_fixture.rs`.
- Add `cognee-postgres-pgvector-no-ontology-contract`, `cognee-postgres-pgvector-rdf-ontology-contract`, synthetic controls (`active-records-synthetic`, `latest-assertion-synthetic`), and `cognee-postgres-pgvector-live-unavailable` in `src/cognee_adapter_adapters.rs`.
- Wire `memory-lab cognee-adapter-benchmark --out NEW_DIR` and retain verified deterministic evidence under `evidence/cognee-adapter-comparison/`.
