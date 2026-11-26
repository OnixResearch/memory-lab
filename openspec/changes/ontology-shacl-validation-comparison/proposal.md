# Evaluate closed-loop ontology construction + SHACL/OWL validation against unconstrained graph memory under changing evidence (#23, default-off)

## Why

Graph-based external memory adapters without formal schema constraints (e.g., unconstrained Graphiti / Cognee adapters `#11`, `#17`) admit ill-typed triples, overlapping disjoint states, and silent cardinality clashes when facts change or arrive from competing sources. `arXiv:2604.20795` proposes coupling LLM ontology construction with an explicit RDF/OWL knowledge-graph layer validated by SHACL/OWL constraints in a closed-loop generation-verification-correction cycle.

Issue `#23` evaluates whether formal ontological constraints (**class disjointness** `owl:disjointWith`, **domain/range typing** `rdfs:domain`/`rdfs:range`, and **functional cardinality** `sh:maxCount 1`) paired with **bounded closed-loop validation-feedback-repair** and **retraction/bitemporal re-validation** improve correction, retraction, and contradiction handling over unconstrained graph memory and existing baselines on `memory-lab`'s correction-retraction and bitemporal suites (`#12`, `#19`).

## Honest Execution Boundary

- Offline runs execute pure dependency-free Rust **bounded contract harnesses** (`execution_boundary = "bounded_contract_harness"`) implementing formal `owl:disjointWith`, `rdfs:domain`/`rdfs:range`, and `sh:maxCount 1` validation, bounded closed-loop repair iterations, and transitive/bitemporal retraction re-validation.
- `arXiv:2604.20795` is logged strictly as related work with `claim_status = "unverified_non_gating"`. No upstream code was copied and no external LLM API or external RDF/SHACL engine (`pySHACL`, `RDFLib`, hosted model) is executed offline (`external_llm_ontology_builder_unavailable`, `unavailable_external_runtime`).
- Physical timing, memory, token cost, and hardware telemetry stay explicitly `unavailable`.
- `OntologyShaclConfig::default()` sets `enabled = false`. All prior suites, `Cargo.toml`, `Cargo.lock`, `flake.nix`, `flake.lock`, and all prior `evidence/` directories remain completely untouched.

## What changes

- Log `arXiv:2604.20795` in `docs/source-review.md` strictly as `unverified_non_gating` related work.
- Add pure deterministic domain, RDF/OWL + SHACL schema & violation vocabulary, default-off `OntologyShaclConfig`, independent correction-retraction and bitemporal replay oracles, visible-input SHA-256 digests, and validation/repair accounting in `src/ontology_shacl.rs`.
- Add deterministic correction-retraction (domain/range repair, unrepairable hallucination rejection, `owl:disjointWith` cross-predicate conflict & post-retraction clearance, `sh:maxCount 1` clash & supersession, 1-hop/2-hop transitive invalidation) and bitemporal (non-overlapping lifecycle transition, overlapping disjointness, backdated supersession, retroactive truncation, transitive withdrawal, policy erasure) suites in `src/ontology_shacl_fixture.rs`.
- Add pure-Rust SHACL/OWL validator, bounded closed-loop repair engine, 7 comparison arms (`ontology_shacl_closed_loop_validated`, `ontology_shacl_no_retraction_propagation`, `ontology_shacl_single_pass_no_repair`, `unconstrained_graph_memory`, `active_records_baseline`, `lineage_retraction_supersession_baseline`, `external_llm_ontology_builder_unavailable`), and 8 executable negative controls in `src/ontology_shacl_adapters.rs`.
- Add deterministic JSON/Markdown renderer in `src/render_ontology_shacl.rs` and wire `memory-lab ontology-shacl-benchmark --out NEW_DIR` in `src/main.rs` and `src/lib.rs`.
- Add integration & CLI determinism tests (`tests/ontology_shacl.rs`, `tests/cli.rs`), update `README.md` and `openspec/README.md`, and retain 2-run byte-identical evidence under `evidence/ontology-shacl-validation-comparison/`.
