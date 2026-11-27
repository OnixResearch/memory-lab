# Adversarial intake grounding and probabilistic provenance bridge requirements

## ADDED Requirements

### Requirement: Default-off bounded contract harness for adversarial intake grounding

`AdversarialGroundingConfig::default().enabled` SHALL be `false`, and benchmark/arm entry points SHALL fail closed unless explicitly opted in (`enabled == true`). External neural grounders and probabilistic Datalog runtimes SHALL be reported strictly as `unavailable_external_runtime` with external references tagged `unverified_non_gating`, leaving all prior suites, lockfiles, and evidence directories untouched.

#### Scenario: Default-off configuration fails closed

- **GIVEN** `AdversarialGroundingConfig::default()` (`enabled == false`)
- **WHEN** `evaluate_adversarial_grounding` or `opt_in_arms` is invoked
- **THEN** execution SHALL fail closed with an explicit opt-in error

### Requirement: Entity-split retraction defense, silent schema-drift quarantine, and provenance-semiring retraction

The guarded intake arm (`guarded_canonical_provenance_intake`) SHALL resolve coreferent aliases prior to SHACL/BFO commitment so retracting or erasing any alias leaves zero surviving assertions across all coreferent forms, SHALL quarantine type-valid payloads exhibiting silent schema/unit drift, and SHALL maintain fixed-point provenance tags (`root_lineage` + calibrated basis-point confidence) that preserve independent corroboration while leaving zero leaked lineage upon source retraction.

#### Scenario: Guarded intake prevents entity-split leaks, silent drift commits, and premature binary collapse

- **GIVEN** adversarial fixtures containing coreferent entity splits followed by retraction/erasure, type-valid silent schema-drift payloads, and conflicting continuous-confidence observations from independent and shared roots
- **WHEN** `memory-lab adversarial-grounding-benchmark --out NEW_DIR` runs across all arms
- **THEN** `guarded_canonical_provenance_intake` SHALL achieve zero entity-split retraction leaks, catch all silent schema-drift injections, deduplicate shared-root provenance, and preserve exact corroboration upon partial source retraction
- **AND** `naive_surface_id_intake` SHALL demonstrably leak retracted facts across split aliases
- **AND** `no_schema_drift_guard_intake` SHALL admit drifted payloads
- **AND** `binary_threshold_only_intake` SHALL exhibit premature binary discretization loss on conflicting continuous evidence
- **AND** two independent CLI runs SHALL produce byte-identical JSON and Markdown artifacts
