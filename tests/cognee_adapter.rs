//! Integration tests for pinned Cognee Postgres/pgvector adapter comparison (#17).

use memory_lab::cognee_adapter::{
    evaluate_cognee, validate_cognee_suite, COGNEE_PINNED_COMMIT, COGNEE_POSTGRES_GRAPH_SURFACE,
    COGNEE_RDF_ONTOLOGY_SURFACE,
};
use memory_lab::cognee_adapter_adapters::default_arms;
use memory_lab::cognee_adapter_fixture::cognee_adapter_suite;
use memory_lab::graphiti_adapter::{CapabilityLevel, ExternalExecutionMode};

#[test]
fn cognee_postgres_pgvector_separates_rdf_ontology_lab_oracle_dependencies_and_unavailable_runtime()
{
    let suite = cognee_adapter_suite();
    let report = evaluate_cognee(&suite, default_arms(&suite.rdf_ontology_aliases)).unwrap();

    assert_eq!(report.arms.len(), 5);
    assert_eq!(
        report.oracle_authority,
        "memory_lab_independent_replay_oracle"
    );
    assert!(!report.live_runtime_executed);
    assert!(!report.any_step_required_non_postgres_graph_store);
    assert!(!report.any_step_required_hosted_model);
    assert_eq!(report.physical_telemetry_status, "unavailable");

    // Upstream BEAM and LoCoMo scores are recorded strictly as unverified upstream claims.
    assert_eq!(report.upstream_unverified_claims.len(), 2);
    assert!(report
        .upstream_unverified_claims
        .iter()
        .all(|c| !c.used_as_lab_oracle && !c.verified_by_lab));

    let no_ont = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "cognee-postgres-pgvector-no-ontology-contract")
        .unwrap();
    let rdf_ont = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "cognee-postgres-pgvector-rdf-ontology-contract")
        .unwrap();
    let active = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "active-records-synthetic")
        .unwrap();
    let live_unavail = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "cognee-postgres-pgvector-live-unavailable")
        .unwrap();

    assert_eq!(no_ont.descriptor.pinned_commit, COGNEE_PINNED_COMMIT);
    assert_eq!(no_ont.descriptor.graph_store, COGNEE_POSTGRES_GRAPH_SURFACE);
    assert!(!no_ont.descriptor.used_rdf_ontology);
    assert!(rdf_ont.descriptor.used_rdf_ontology);
    assert_eq!(
        rdf_ont.descriptor.ontology_mode,
        COGNEE_RDF_ONTOLOGY_SURFACE
    );

    // User-supplied RDF ontology improves ontology-aliased recall over no-ontology condition!
    assert!(rdf_ont.metrics.reader_accuracy.hits > no_ont.metrics.reader_accuracy.hits);

    // Both Cognee arms report retries/failed extraction work and keep unsupported features visible.
    for arm in [no_ont, rdf_ont] {
        assert!(!arm.descriptor.required_non_postgres_graph_store);
        assert!(!arm.descriptor.required_hosted_model);
        assert_eq!(
            arm.descriptor.capabilities.assertion_retraction,
            CapabilityLevel::Unsupported
        );
        assert_eq!(
            arm.descriptor.capabilities.temporal_filtering,
            CapabilityLevel::Unsupported
        );
        assert_eq!(
            arm.descriptor.capabilities.paid_auto_ontology,
            CapabilityLevel::Unsupported
        );
        assert!(arm.metrics.total_stage_costs.retries_and_failed_ops > 0);
        // Temporal query + paid auto-ontology probe both reported Unsupported (never Unknown).
        assert_eq!(arm.metrics.unsupported_count, 2);
    }

    // Active-records synthetic baseline succeeds across all non-paid-auto-ontology queries.
    assert_eq!(
        active.metrics.grounded_accuracy.hits,
        active.metrics.grounded_accuracy.total - 1
    );

    // Live Cognee runtime remains distinctly Unavailable.
    assert_eq!(
        live_unavail.descriptor.execution_mode,
        ExternalExecutionMode::UnavailableExternalRuntime
    );
    assert_eq!(live_unavail.metrics.unavailable_count, report.query_count);
    assert_eq!(live_unavail.metrics.answered_count, 0);
}

#[test]
fn cognee_rejects_upstream_beam_rubric_as_lab_oracle_and_is_blind_to_private_notes() {
    use memory_lab::cognee_adapter::CogneeEvent;

    let mut bad = cognee_adapter_suite();
    bad.upstream_unverified_claims[0].used_as_lab_oracle = true;
    assert!(validate_cognee_suite(&bad).is_err());

    let mut non_mono = cognee_adapter_suite();
    non_mono.checkpoints[2].epoch = 1;
    assert!(validate_cognee_suite(&non_mono).is_err());

    let mut dup_q = cognee_adapter_suite();
    dup_q.checkpoints[0].queries[1].query_id = dup_q.checkpoints[0].queries[0].query_id.clone();
    assert!(validate_cognee_suite(&dup_q).is_err());

    // cdoc-03 (holding cg-3) is deleted in cp-2; retracting cg-3 afterwards must fail validation.
    let mut retract_deleted = cognee_adapter_suite();
    retract_deleted.checkpoints[2]
        .events
        .push(CogneeEvent::RetractAssertion {
            assertion_id: "cg-3".into(),
            epoch: 3,
        });
    assert!(validate_cognee_suite(&retract_deleted).is_err());

    let base = cognee_adapter_suite();
    let mut perturbed = cognee_adapter_suite();
    for cp in &mut perturbed.checkpoints {
        for q in &mut cp.queries {
            q.private_expected_note = format!("PERTURBED-{}", q.query_id);
        }
    }
    let r1 = evaluate_cognee(&base, default_arms(&base.rdf_ontology_aliases)).unwrap();
    let r2 = evaluate_cognee(&perturbed, default_arms(&perturbed.rdf_ontology_aliases)).unwrap();
    assert_eq!(r1, r2);
}
