# Design: Pinned Graphiti temporal-graph adapter and Relate backend swap (#11)

## Architecture

- **`src/graphiti_adapter.rs` (pure functional core):**
  - `GraphitiCapabilityMatrix`: declares separate support status (`Supported | PartiallySupported | Unsupported | Unavailable`) for `authored_ingestion`, `model_extraction`, `episode_deletion`, `assertion_retraction`, `conflict_preservation`, `temporal_filtering`, `provenance`, and `historical_knowledge_queries`.
  - `GraphitiBackendConfig`: pins `graphiti_commit` (`869c1b279e01a2767a464581e1cb657ce0e39271`), `backend_engine` (`neo4j` or `relate`), `backend_version` / `backend_commit` (`9de05355381878cfe01b64802342a64b942baf7b` for Relate v1.1.1), `store_mode`, `server_flags`, `bolt_uri_template`, `namespace_group_id` (explicitly marked `group_id_is_caller_authorization = false`), `model_id`, `prompt_revision`, `query_policy`, and `execution_mode`.
  - `RelateStatementCompatibility`: screens Graphiti's index creation and query templates (`CREATE FULLTEXT INDEX ... IF NOT EXISTS`, entity/edge `MERGE`/`SET`, `db.index.fulltext.queryNodes`, `db.index.fulltext.queryRelationships`, vector queries) before fixture execution, recording `Pass`, `ShapeDifference`, or `Fail` without patching Graphiti.
  - `BackendObservationDiff`: compares per-query observations between `graphiti-neo4j-authored-contract` and `graphiti-relate-authored-contract` on the supported subset, tracing any difference to a screened statement ID or marking `unexplained`.
  - `GraphitiVisibleQuery`: strictly answer-blind query input (zero expected labels or future events) hashed with FIPS 180-4 SHA-256 (`visible_input_digest_sha256()`).
  - `GraphitiOutcome`: `Answered`, `Unsupported`, `Unavailable`, `Failed`, `TimedOut`, `Incomplete` — never collapsed to semantic `Unknown`.
  - Independent replay oracle: computes ground truth, active provenance, evidence coverage, citation validity, reader correctness, update transitions, and per-stage logical op costs (`ingestion_ops`, `maintenance_ops`, `retrieval_ops`, `translation_ops`, `reader_ops`, `model_calls`, `failed_and_retried_ops`; physical latency/tokens explicitly `unavailable`).
- **`src/graphiti_adapter_adapters.rs`:**
  - Preserves semantic mismatches honestly: Graphiti's automatic edge invalidation produces newest-value-wins on overlapping conflicting claims rather than simultaneous `Conflict`, and UUID-keyed edge mutation (`edge_db_queries.py`) means immutable historical-knowledge replay is reported `Unsupported` rather than fabricated.
  - Fresh isolated state per arm; no backend-swap ranking of memory systems.
- **Imperative CLI shell:** `graphiti-adapter-benchmark --out NEW_DIR`.
