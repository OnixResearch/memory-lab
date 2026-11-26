# Design: Closed-loop ontology construction + SHACL/OWL validation comparison (#23)

## Architecture

### Pure Functional Core (`src/ontology_shacl.rs`, `src/ontology_shacl_fixture.rs`, `src/ontology_shacl_adapters.rs`)

Strictly `#![forbid(unsafe_code)]`, zero external dependencies, zero filesystem/clock/env/network I/O, zero global mutable state, zero float `.max()`/`.min()` calls.

1. **Default-Off Guard (`OntologyShaclConfig`):**
   - `OntologyShaclConfig::default().enabled == false`, `max_repair_iterations = 3`.
   - `evaluate_ontology_shacl` and `opt_in_arms` fail closed unless `config.enabled == true`.

2. **Formal RDF/OWL + SHACL Constraint Model:**
   - **Class Disjointness (`owl:disjointWith`):** Symmetric pairs `(ActiveDeployment, DecommissionedDeployment)` and `(VerifiedPass, RetractedErratum)` evaluated across explicit `rdf:type` triples and `rdfs:domain`-entailed class memberships on active triples (at overlapping valid-time in bitemporal).
   - **Domain & Range Typing (`rdfs:domain` / `rdfs:range`):** Every predicate shape declares expected subject class and object type/datatype (`ServiceNode` -> `RegionLiteral`, `ActiveDeployment` -> `EndpointLiteral`, `DecommissionedDeployment` -> `ReasonLiteral`, `EvidenceRecord` -> `ScoreLiteral`, `DerivedVerdict` -> `GateStatus`).
   - **Functional Cardinality (`sh:maxCount 1`):** Functional predicates admit at most 1 distinct active value per `(subject, predicate)` (at overlapping valid-time). Explicit `supersedes` deactivates superseded assertions; independent un-superseded clashes produce `Conflict` rather than silent overwrite.
   - **Bounded Closed-Loop Repair:** When `rdfs:domain`/`rdfs:range` fails on candidate insertion, the closed-loop engine emits a violation and iterates up to `max_repair_iterations`, normalizing repairable visible candidate fields and re-validating; unrepairable out-of-domain hallucinations terminate cleanly at the iteration cap and are quarantined (`Unknown`).
   - **Retraction & Bitemporal Re-Validation:** Every `RetractWithErratum`, `TruncateValidTime`, `WithdrawFact`, and `EraseFact` propagates transitively across `depends_on` and triggers a full active-graph SHACL/OWL re-validation pass, clearing resolved disjointness conflicts while preserving policy erasure across historical `as_of_tx_rev` queries.

3. **Seven Comparison Arms (6 `bounded_contract_harness` + 1 `unavailable_external_runtime`):**
   - `ontology_shacl_closed_loop_validated`: Full SHACL/OWL constraints + bounded closed-loop repair + retraction/bitemporal re-validation.
   - `ontology_shacl_no_retraction_propagation`: Negative control arm that runs initial SHACL/OWL validation + closed-loop repair, but omits transitive retraction propagation and post-retraction SHACL re-validation.
   - `ontology_shacl_single_pass_no_repair`: Ablation arm running single-pass SHACL/OWL validation (`max_repair_iterations = 0`), catching violations while dropping repairable candidate facts.
   - `unconstrained_graph_memory`: Unvalidated graph memory admitting ill-typed candidates, out-of-domain hallucinations, silent `sh:maxCount 1` overwrites, ignored `owl:disjointWith` clashes, and naive current-state bitemporal reads.
   - `active_records_baseline`: Direct-retraction active-record store with current-revision valid-time filtering, lacking SHACL/OWL checks, transitive lineage, and `as_of_tx_rev` history (`UnsupportedHistory`).
   - `lineage_retraction_supersession_baseline`: Full explicit provenance-tracked retractable & bitemporal lineage store (`Mneme` / `Memory IR` style) with transitive invalidation, supersession, and policy erasure, but without SHACL/OWL schema repair or cross-predicate `owl:disjointWith` reasoning.
   - `external_llm_ontology_builder_unavailable`: Explicit `unavailable_external_runtime` slot for live external LLM ontology construction + external SHACL/OWL runtime (`arXiv:2604.20795`).

4. **Gold-Label Blindness, Exact Accounting, and Eight Executable Negative Controls:**
   - Adapters receive only visible events/queries; mutating `hidden_label` leaves visible SHA-256 digests and arm outputs bit-identical.
   - Explicit accounting for `shacl_validation_passes`, `closed_loop_repair_iterations`, `repairs_succeeded`, `repairs_quarantined`, `revalidation_passes_on_retraction`, `violations_caught_*`, `violations_missed_*`, and `spurious_violations`.
   - Eight negative controls (`nc_01`..`nc_08`) verify default-off, gold-label blindness, unconstrained leakage, no-retraction stale leakage, single-pass repair drop, bounded iteration cap, erasure non-resurrection + zero missed violations, and unavailable external runtime non-fabrication.

### Imperative Shell (`src/render_ontology_shacl.rs`, `src/main.rs`)

- CLI subcommand: `memory-lab ontology-shacl-benchmark --out NEW_DIRECTORY`.
- Writes deterministic `inputs.json`, `results.json`, `summary.md`, and empty 0-byte `COMPLETE` marker last; refuses to overwrite existing directories; emits zero host-local paths.
