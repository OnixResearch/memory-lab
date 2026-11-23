# Pinned Graphiti temporal-graph adapter and Relate backend swap (#11)

## Why

Memory Lab's seed (`correction-retraction-v1`) runs synthetic baselines only, and `#1`/`#2`/`#3` establish Mneme and Memory IR contracts. Issue #11 adds a pinned Graphiti temporal-graph adapter condition (motivating paper: Zep `arXiv:2501.13956`, unverified here) and its follow-up comment adds a second named condition swapping Neo4j for Relate (`relatedb/relate`, an embedded Rust Bolt/Cypher property-graph engine) so Graphiti-on-Neo4j and Graphiti-on-Relate are separated cleanly.

Upstream inspected pins:
- `getzep/graphiti@869c1b279e01a2767a464581e1cb657ce0e39271` (`graphiti_core/edges.py`, `graphiti_core/models/edges/edge_db_queries.py`, `graphiti_core/driver/neo4j_driver.py`, `graphiti_core/graph_queries.py`).
- `relatedb/relate@9de05355381878cfe01b64802342a64b942baf7b` (v1.1.1; `README.md`, `docs/limitations.md`, `docs/adr/0578-fulltext-fuzzy-and-boost.md`).

## Honest Execution Boundary

Memory Lab is a pure deterministic zero-dependency Rust core. Offline runs execute pinned **bounded contract harnesses** (`execution_mode = "bounded_contract_harness"`) alongside explicitly `Unavailable` live external runtime arms (`execution_mode = "unavailable_external_runtime"` for live Graphiti+Neo4j and live Graphiti+Relate Bolt runtimes). Execution/capability states (`Unsupported`, `Unavailable`, `Failed`, `TimedOut`, `Incomplete`) are never collapsed into semantic `Answer::Unknown` or `0`.

## What changes

- Add pure deterministic domain, capability matrix, Relate per-statement compatibility screening table, Neo4j-vs-Relate side-by-side observation diff, independent replay oracle, visible-input SHA-256 guards, and stage cost accounting in `src/graphiti_adapter.rs`.
- Add authored changing-evidence fixture (`graphiti-adapter-comparison-v1`) covering correction, overlapping/conflicting claims, duplicate independent support, partial withdrawal, final withdrawal, unaffected fact, unknown fact, episode deletion, and historical-knowledge query in `src/graphiti_adapter_fixture.rs`.
- Add pinned contract harnesses (`graphiti-neo4j-authored-contract`, `graphiti-neo4j-raw-extract-contract`, `graphiti-relate-authored-contract`), reference/synthetic controls (`mneme-reference-control`, `active-records-synthetic`, `latest-assertion-synthetic`), and unavailable live runtime arms (`graphiti-neo4j-live-unavailable`, `graphiti-relate-live-unavailable`) in `src/graphiti_adapter_adapters.rs`.
- Wire `memory-lab graphiti-adapter-benchmark --out NEW_DIR` in the imperative CLI shell and retain verified deterministic evidence under `evidence/graphiti-adapter-comparison/`.
