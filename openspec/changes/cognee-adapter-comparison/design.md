# Design: Pinned Cognee Postgres/pgvector adapter (#17)

## Architecture

- **`src/cognee_adapter.rs` (pure functional core):**
  - `CogneeCapabilityMatrix`: declares separate support status (`Supported | PartiallySupported | Unsupported | Unavailable`) for `ingestion`, `local_model_extraction`, `document_deletion`, `assertion_retraction`, `conflict_preservation`, `temporal_filtering`, `provenance`, and `paid_auto_ontology` (explicit non-goal / `Unsupported`).
  - `CogneeConditionDescriptor`: pins `topoteretes/cognee@1961133d0c68b450fe8e71941a756371e94f7c04`, `graph_store = "postgres_demo/adapter.py"`, `vector_store = "PGVectorAdapter.py"`, `ontology_resolver` (`None` vs `RDFLibOntologyResolver.py`), `local_extraction_model_id`, `prompt_revision`, `query_policy`, `required_non_postgres_graph_store: bool`, `required_hosted_model: bool`, and `execution_mode`.
  - `UpstreamUnverifiedClaim`: explicitly stores Cognee/poster BEAM (79%) and LoCoMo (91%) claims with `used_as_lab_oracle = false` and `verified_by_lab = false`, enforcing `oracle_authority = "memory_lab_independent_replay_oracle"`.
  - Stage cost accounting (`#5`): `ingestion_ops`, `extraction_ops`, `retrieval_ops`, `reader_ops`, and `retries_and_failed_ops`; physical latency/tokens/cost explicitly `unavailable`.
  - Answer-blind `CogneeVisibleQuery` with SHA-256 `visible_input_digest_sha256()`.
- **`src/cognee_adapter_adapters.rs`:**
  - `cognee-postgres-pgvector-no-ontology-contract`: primary condition (Postgres graph + pgvector + local open-weight extraction, no RDF ontology; `required_non_postgres_graph_store = false`, `required_hosted_model = false`). Exposes extraction alias misses on ontology-typed entities, unsupported assertion retraction, unsupported temporal filtering, and unsupported paid auto-ontology.
  - `cognee-postgres-pgvector-rdf-ontology-contract`: separately named condition with user-supplied RDF ontology via `RDFLibOntologyResolver.py`; resolves ontology-typed entity aliases while still keeping assertion retraction, temporal filtering, and paid auto-ontology explicitly `Unsupported` (never manufactured!).
  - `active-records-synthetic` & `latest-assertion-synthetic`: synthetic controls rerun alongside on the identical fixture.
  - `cognee-postgres-pgvector-live-unavailable`: `unavailable_external_runtime` reporting `Unavailable` distinctly from `Unknown`.
- **Imperative CLI shell:** `cognee-adapter-benchmark --out NEW_DIR`.
