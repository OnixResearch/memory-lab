# Closed-loop ontology construction + SHACL/OWL validation requirements (#23)

## ADDED Requirements

### Requirement: Default-off bounded contract harness referencing arXiv:2604.20795

`OntologyShaclConfig::default().enabled` SHALL be `false`, and evaluation/arm builders SHALL fail closed unless explicitly opted in (`enabled == true`). Related work `arXiv:2604.20795` SHALL be recorded with `claim_status = "unverified_non_gating"`. Pure-Rust `bounded_contract_harness` arms SHALL execute without external LLM calls or copied upstream code, keeping live external execution separated as `unavailable_external_runtime` and leaving all prior suites, lockfiles, and evidence directories untouched.

#### Scenario: Default-off guard fails closed

- **GIVEN** `OntologyShaclConfig::default()` (`enabled == false`)
- **WHEN** `evaluate_ontology_shacl` or `opt_in_arms` is called
- **THEN** execution SHALL fail closed with an explicit opt-in error

### Requirement: Formal SHACL/OWL validation, closed-loop repair, and retraction/bitemporal propagation

The benchmark SHALL model `owl:disjointWith` class disjointness, `rdfs:domain`/`rdfs:range` typing, `sh:maxCount 1` functional cardinality, bounded closed-loop validation-feedback-repair iterations, and bitemporal/retraction re-validation across 7 arms (`ontology_shacl_closed_loop_validated`, `ontology_shacl_no_retraction_propagation`, `ontology_shacl_single_pass_no_repair`, `unconstrained_graph_memory`, `active_records_baseline`, `lineage_retraction_supersession_baseline`, and `external_llm_ontology_builder_unavailable`).

#### Scenario: Closed-loop SHACL/OWL validation repairs schema mismatches, quarantines hallucinations, detects contradictions, and clears resolved clashes on retraction

- **GIVEN** repairable domain/range candidates, unrepairable out-of-domain hallucinations, cross-predicate `owl:disjointWith` overlaps, `sh:maxCount 1` clashes, transitive `DeriveTriple` dependencies, and bitemporal valid-time/tx-time commits including `TruncateValidTime`, `WithdrawFact`, and `EraseFact`
- **WHEN** `ontology-shacl-benchmark --out NEW_DIR` evaluates all arms
- **THEN** `ontology_shacl_closed_loop_validated` SHALL achieve exact semantic accuracy on both suites with zero contradiction/stale leakage and zero missed SHACL/OWL violations
- **AND** `unconstrained_graph_memory` SHALL miss all violations and leak hallucinations, overwritten cardinality clashes, and disjointness contradictions
- **AND** `ontology_shacl_no_retraction_propagation` SHALL fail post-retraction re-validation and leak stale derived/disjoint state
- **AND** `ontology_shacl_single_pass_no_repair` SHALL drop repairable schema candidates
- **AND** all 8 executable negative controls SHALL detect and reject/flag injected faults
