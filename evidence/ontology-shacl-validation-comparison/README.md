# Closed-Loop Ontology Construction + SHACL/OWL Validation Evidence (Issue #23)

This directory retains deterministic local verification outputs for the default-off `ontology-shacl-validation-comparison-v1` suite (preserving all prior suites, lockfiles, and retained evidence bundles untouched).

- Related work reference: `arXiv:2604.20795` (`https://arxiv.org/abs/2604.20795`), logged strictly as **`unverified_non_gating`** (no upstream code copied, no upstream commit SHA fabricated, and no author claims promoted as gating targets).
- Honest execution boundary:
  - `default_off_harness = true` (`OntologyShaclConfig::default().enabled == false`, `max_repair_iterations = 3`)
  - `physical_telemetry_status = "unavailable"`
  - Offline runs execute pure-Rust `bounded_contract_harness` arms modeling `owl:disjointWith` class disjointness, `rdfs:domain`/`rdfs:range` typing, `sh:maxCount 1` functional cardinality, bounded closed-loop validation-feedback-repair iterations, and transitive/bitemporal retraction re-validation across 6 active arms (`ontology_shacl_closed_loop_validated`, `ontology_shacl_no_retraction_propagation`, `ontology_shacl_single_pass_no_repair`, `unconstrained_graph_memory`, `active_records_baseline`, and `lineage_retraction_supersession_baseline`) plus 8 executable negative controls.
  - Live external LLM ontology construction and external RDF/SHACL runtimes remain explicitly separated as `unavailable_external_runtime` (`external_llm_ontology_builder_unavailable`).

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of `memory-lab ontology-shacl-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every retained artifact, exact toolchain versions, check commands, exit codes, and 2-run byte-identical determinism results.
- `COMPLETE`: empty 0-byte completion marker written last.
