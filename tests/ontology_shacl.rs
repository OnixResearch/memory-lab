//! Integration tests for OnixResearch/memory-lab#23:
//! Closed-loop ontology construction + SHACL/OWL validation (`arXiv:2604.20795`)
//! vs. unconstrained graph memory and lineage baselines under changing evidence.

use memory_lab::ontology_shacl::{
    evaluate_ontology_shacl, oracle_bitemporal_answer, oracle_correction_answer,
    oracle_expected_violations_bitemporal, oracle_expected_violations_correction, ArmQueryOutcome,
    BitemporalGold, CorrectionGold, ExecutionBoundary, OntologyShaclConfig, SemanticAnswer,
    ONTOLOGY_SHACL_PAPER_ID, ONTOLOGY_SHACL_REPORT_SCHEMA, ONTOLOGY_SHACL_SUITE_ID,
};
use memory_lab::ontology_shacl_adapters::opt_in_arms;
use memory_lab::ontology_shacl_fixture::default_ontology_shacl_suite;

#[test]
fn default_off_config_fails_closed() {
    let suite = default_ontology_shacl_suite();
    let cfg = OntologyShaclConfig::default();
    assert!(!cfg.enabled);
    assert!(evaluate_ontology_shacl(&suite, cfg).is_err());
    assert!(opt_in_arms(&suite.schema, cfg).is_err());
}

#[test]
fn full_comparison_evaluates_all_seven_arms_constraints_and_negative_controls() {
    let suite = default_ontology_shacl_suite();
    let cfg = OntologyShaclConfig {
        enabled: true,
        ..OntologyShaclConfig::default()
    };
    let r1 = evaluate_ontology_shacl(&suite, cfg).expect("ontology-shacl report");
    let r2 = evaluate_ontology_shacl(&suite, cfg).expect("deterministic repeat");
    assert_eq!(r1, r2);

    assert_eq!(r1.schema, ONTOLOGY_SHACL_REPORT_SCHEMA);
    assert_eq!(r1.suite_id, ONTOLOGY_SHACL_SUITE_ID);
    assert!(r1.default_off_harness);
    assert!(r1.opt_in_enabled);
    assert_eq!(r1.physical_telemetry_status, "unavailable");
    assert_eq!(r1.upstream_reference.paper_id, ONTOLOGY_SHACL_PAPER_ID);
    assert_eq!(r1.upstream_reference.claim_status, "unverified_non_gating");
    assert!(r1.upstream_reference.non_gating_upstream_claims);
    assert_eq!(r1.arms.len(), 7);

    let find = |name: &str| {
        r1.arms
            .iter()
            .find(|a| a.metadata.name == name)
            .expect("arm present")
    };

    let closed_loop = find("ontology_shacl_closed_loop_validated");
    let no_retract = find("ontology_shacl_no_retraction_propagation");
    let single_pass = find("ontology_shacl_single_pass_no_repair");
    let unconstrained = find("unconstrained_graph_memory");
    let active = find("active_records_baseline");
    let lineage = find("lineage_retraction_supersession_baseline");
    let unavail = find("external_llm_ontology_builder_unavailable");

    // Execution boundaries
    assert_eq!(
        closed_loop.metadata.execution_boundary,
        ExecutionBoundary::BoundedContractHarness
    );
    assert_eq!(
        unavail.metadata.execution_boundary,
        ExecutionBoundary::UnavailableExternalRuntime
    );
    assert!(unavail.correction_observations.iter().all(|o| matches!(
        o.observed,
        ArmQueryOutcome::UnavailableExternalRuntime { .. }
    )));
    assert!(unavail.bitemporal_observations.iter().all(|o| matches!(
        o.observed,
        ArmQueryOutcome::UnavailableExternalRuntime { .. }
    )));

    // 1. Closed-loop SHACL/OWL validated arm: 100% accuracy, 0 leakage, 0 missed violations
    assert_eq!(
        closed_loop.correction_metrics.accuracy.hits,
        closed_loop.correction_metrics.accuracy.total
    );
    assert_eq!(
        closed_loop
            .correction_metrics
            .contradiction_or_stale_leakage
            .hits,
        0
    );
    assert_eq!(
        closed_loop.correction_metrics.schema_repair_recovery.hits,
        closed_loop.correction_metrics.schema_repair_recovery.total
    );
    assert_eq!(
        closed_loop.correction_metrics.hallucination_rejection.hits,
        closed_loop.correction_metrics.hallucination_rejection.total
    );
    assert_eq!(
        closed_loop
            .correction_metrics
            .disjointness_conflict_detection
            .hits,
        closed_loop
            .correction_metrics
            .disjointness_conflict_detection
            .total
    );
    assert_eq!(
        closed_loop
            .correction_metrics
            .cardinality_conflict_detection
            .hits,
        closed_loop
            .correction_metrics
            .cardinality_conflict_detection
            .total
    );
    assert_eq!(
        closed_loop.bitemporal_metrics.overall_accuracy.hits,
        closed_loop.bitemporal_metrics.overall_accuracy.total
    );
    assert_eq!(
        closed_loop
            .bitemporal_metrics
            .contradiction_or_future_leakage
            .hits,
        0
    );
    assert_eq!(closed_loop.correction_validation.violations_missed_total, 0);
    assert_eq!(closed_loop.bitemporal_validation.violations_missed_total, 0);
    assert_eq!(closed_loop.correction_validation.spurious_violations, 0);
    assert_eq!(closed_loop.bitemporal_validation.spurious_violations, 0);
    assert!(closed_loop.correction_validation.shacl_validation_passes > 0);
    assert!(
        closed_loop
            .correction_validation
            .closed_loop_repair_iterations
            > 0
    );
    assert!(closed_loop.correction_validation.repairs_succeeded > 0);
    assert!(closed_loop.correction_validation.repairs_quarantined > 0);
    assert!(
        closed_loop
            .correction_validation
            .revalidation_passes_on_retraction
            > 0
    );

    // 2. No-retraction-propagation negative control leaks stale derived/disjoint state
    assert!(
        no_retract
            .correction_metrics
            .contradiction_or_stale_leakage
            .hits
            > 0
    );
    assert!(
        no_retract
            .bitemporal_metrics
            .contradiction_or_future_leakage
            .hits
            > 0
    );
    assert_eq!(
        no_retract
            .correction_validation
            .revalidation_passes_on_retraction,
        0
    );

    // 3. Single-pass no-repair catches violations but drops recoverable facts
    assert_eq!(single_pass.correction_validation.violations_missed_total, 0);
    assert_eq!(single_pass.correction_validation.repairs_succeeded, 0);
    assert_eq!(
        single_pass.correction_metrics.schema_repair_recovery.hits,
        0
    );

    // 4. Unconstrained graph misses all SHACL/OWL violations and leaks contradictions/hallucinations
    assert_eq!(
        unconstrained.correction_validation.shacl_validation_passes,
        0
    );
    assert_eq!(
        unconstrained.correction_validation.violations_caught_total,
        0
    );
    assert!(unconstrained.correction_validation.violations_missed_total > 0);
    assert!(
        unconstrained
            .correction_metrics
            .contradiction_or_stale_leakage
            .hits
            > 0
    );
    assert_eq!(
        unconstrained
            .correction_metrics
            .cardinality_conflict_detection
            .hits,
        0
    );
    assert_eq!(
        unconstrained
            .correction_metrics
            .hallucination_rejection
            .hits,
        0
    );

    // 5. Active records handles direct retraction & current valid-time, fails transitive/disjoint/tx_rev
    assert_eq!(active.correction_metrics.transitive_invalidation.hits, 0);
    assert!(active.bitemporal_metrics.unsupported_queries.hits > 0);

    // 6. Lineage retraction-supersession handles transitive retraction & bitemporal history,
    //    but lacks SHACL/OWL validation & cross-predicate disjointness detection
    assert_eq!(
        lineage.correction_metrics.transitive_invalidation.hits,
        lineage.correction_metrics.transitive_invalidation.total
    );
    assert_eq!(
        lineage.bitemporal_metrics.policy_erasure_compliance.hits,
        lineage.bitemporal_metrics.policy_erasure_compliance.total
    );
    assert_eq!(lineage.correction_validation.violations_caught_total, 0);

    // 7. All 8 negative controls pass
    assert_eq!(r1.negative_controls.len(), 8);
    assert!(r1
        .negative_controls
        .iter()
        .all(|nc| nc.detected_and_rejected));
}

#[test]
fn independent_oracles_handle_disjoint_lifecycle_and_gold_blindness() {
    let suite = default_ontology_shacl_suite();
    let expected_corr = oracle_expected_violations_correction(&suite.schema, &suite.correction);
    let expected_bt = oracle_expected_violations_bitemporal(&suite.schema, &suite.bitemporal);
    assert!(!expected_corr.is_empty());
    assert!(!expected_bt.is_empty());

    // Direct oracle check: in corr_cp2 svc.alpha has owl:disjointWith conflict, cleared in corr_cp3.
    let mut prefix = Vec::new();
    prefix.extend(suite.correction.checkpoints[0].events.clone());
    prefix.extend(suite.correction.checkpoints[1].events.clone());
    let cp2_alpha = oracle_correction_answer(&suite.schema, &prefix, "svc.alpha", "rdf:type");
    assert!(matches!(cp2_alpha, CorrectionGold::Conflict { .. }));

    prefix.extend(suite.correction.checkpoints[2].events.clone());
    let cp3_alpha = oracle_correction_answer(&suite.schema, &prefix, "svc.alpha", "rdf:type");
    assert!(matches!(
        cp3_alpha,
        CorrectionGold::Value { ref value, .. } if value == "ActiveDeployment"
    ));

    // Direct bitemporal oracle check: non-overlapping lifecycle transition on svc.alpha is clean.
    let bt_prefix: Vec<_> = suite
        .bitemporal
        .checkpoints
        .iter()
        .take(2)
        .map(|c| c.commit.clone())
        .collect();
    let q_decomm = &suite.bitemporal.checkpoints[1].queries[0].visible;
    let ans = oracle_bitemporal_answer(&suite.schema, &bt_prefix, q_decomm);
    assert!(matches!(
        ans,
        BitemporalGold::Value { ref value, .. } if value == "DecommissionedDeployment"
    ));

    // Verify closed-loop arm provenance is Supported everywhere it answers.
    let cfg = OntologyShaclConfig {
        enabled: true,
        ..OntologyShaclConfig::default()
    };
    let report = evaluate_ontology_shacl(&suite, cfg).expect("report");
    let closed_loop = report
        .arms
        .iter()
        .find(|a| a.metadata.name == "ontology_shacl_closed_loop_validated")
        .unwrap();
    for obs in &closed_loop.correction_observations {
        if let ArmQueryOutcome::Answered(SemanticAnswer::Value { provenance, .. }) = &obs.observed {
            assert!(provenance.is_supported());
        }
    }
}
