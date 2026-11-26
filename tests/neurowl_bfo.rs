//! Integration tests for OnixResearch/memory-lab#24:
//! NeurOWL-style ontology abduction (`arXiv:2607.15776`) + BFO SNAP/SPAN
//! continuant/occurrent separation on delayed-evidence revision (`#12`).

use memory_lab::bitemporal::{UtcTimestamp, ValidBound, ValidInterval};
use memory_lab::neurowl_bfo::{
    evaluate_neurowl_bfo, oracle_abduction_correction_answer, oracle_bfo_bitemporal_answer,
    AbductionGold, ArmQueryOutcome, BfoBitemporalGold, BfoCategory, ExecutionBoundary,
    NeurowlBfoConfig, SemanticAnswer, VisibleAbductionEvent, VisibleAbductionQuery,
    VisibleBfoBitemporalQuery, BFO_FRAMEWORK_LABEL, NEUROWL_BFO_REPORT_SCHEMA,
    NEUROWL_BFO_SUITE_ID, NEUROWL_PAPER_ID,
};
use memory_lab::neurowl_bfo_adapters::opt_in_arms;
use memory_lab::neurowl_bfo_fixture::default_neurowl_bfo_suite;

#[test]
fn default_off_config_fails_closed() {
    let suite = default_neurowl_bfo_suite();
    let cfg = NeurowlBfoConfig::default();
    assert!(!cfg.enabled);
    assert!(evaluate_neurowl_bfo(&suite, cfg).is_err());
    assert!(opt_in_arms(&suite.ontology, cfg).is_err());
}

#[test]
fn full_comparison_evaluates_all_six_arms_and_eight_negative_controls() {
    let suite = default_neurowl_bfo_suite();
    let cfg = NeurowlBfoConfig {
        enabled: true,
        ..NeurowlBfoConfig::default()
    };
    let r1 = evaluate_neurowl_bfo(&suite, cfg).expect("neurowl-bfo report");
    let r2 = evaluate_neurowl_bfo(&suite, cfg).expect("deterministic repeat");
    assert_eq!(r1, r2);

    assert_eq!(r1.schema, NEUROWL_BFO_REPORT_SCHEMA);
    assert_eq!(r1.suite_id, NEUROWL_BFO_SUITE_ID);
    assert!(r1.default_off_harness);
    assert!(r1.opt_in_enabled);
    assert_eq!(r1.physical_telemetry_status, "unavailable");
    assert_eq!(r1.upstream_reference.paper_id, NEUROWL_PAPER_ID);
    assert_eq!(r1.upstream_reference.bfo_framework, BFO_FRAMEWORK_LABEL);
    assert_eq!(r1.upstream_reference.claim_status, "unverified_non_gating");
    assert!(r1.upstream_reference.non_gating_upstream_claims);
    assert_eq!(r1.arms.len(), 6);

    let find = |name: &str| {
        r1.arms
            .iter()
            .find(|a| a.metadata.name == name)
            .expect("arm present")
    };

    let tracked = find("neurowl_bfo_premise_tracked");
    let sticky = find("neurowl_abduction_untracked_sticky");
    let flat = find("flat_no_bfo_separation");
    let strict = find("strict_deductive_no_abduction");
    let active = find("active_records_baseline");
    let unavail = find("external_neurowl_llm_abducer_unavailable");

    // 1. Primary arm: BFO SNAP/SPAN + premise-tracked abduction
    assert_eq!(
        tracked.metadata.execution_boundary,
        ExecutionBoundary::BoundedContractHarness
    );
    assert_eq!(
        tracked.correction_metrics.accuracy.hits,
        tracked.correction_metrics.accuracy.total
    );
    assert_eq!(
        tracked.correction_metrics.abducted_bridge_precision.hits,
        tracked.correction_metrics.abducted_bridge_precision.total
    );
    assert!(tracked.correction_metrics.abducted_bridge_recall.total > 0);
    assert_eq!(
        tracked.correction_metrics.abducted_bridge_recall.hits,
        tracked.correction_metrics.abducted_bridge_recall.total
    );
    assert!(
        tracked
            .correction_metrics
            .clean_abduction_retraction_rate
            .total
            > 0
    );
    assert_eq!(
        tracked
            .correction_metrics
            .clean_abduction_retraction_rate
            .hits,
        tracked
            .correction_metrics
            .clean_abduction_retraction_rate
            .total
    );
    assert_eq!(
        tracked.correction_metrics.zombie_abducted_axiom_leaks.hits,
        0
    );
    assert_eq!(
        tracked
            .correction_metrics
            .occurrent_immutability_violations
            .hits,
        0
    );
    assert_eq!(
        tracked.correction_metrics.unsound_abduction_rejection.hits,
        tracked.correction_metrics.unsound_abduction_rejection.total
    );
    assert_eq!(
        tracked
            .correction_metrics
            .provenance_supported_on_correct
            .hits,
        tracked
            .correction_metrics
            .provenance_supported_on_correct
            .total
    );
    assert!(tracked.correction_accounting.bridge_axioms_abduced > 0);
    assert!(
        tracked
            .correction_accounting
            .bridge_axioms_retracted_on_premise_change
            > 0
    );
    assert!(
        tracked
            .correction_accounting
            .occurrent_overwrite_attempts_blocked
            > 0
    );
    assert!(
        tracked
            .correction_accounting
            .occurrent_audit_annotations_recorded
            > 0
    );

    assert_eq!(
        tracked.bitemporal_metrics.overall_accuracy.hits,
        tracked.bitemporal_metrics.overall_accuracy.total
    );
    assert_eq!(
        tracked
            .bitemporal_metrics
            .delayed_evidence_revision_accuracy
            .hits,
        tracked
            .bitemporal_metrics
            .delayed_evidence_revision_accuracy
            .total
    );
    assert_eq!(
        tracked
            .bitemporal_metrics
            .clean_abduction_retraction_rate
            .hits,
        tracked
            .bitemporal_metrics
            .clean_abduction_retraction_rate
            .total
    );
    assert_eq!(
        tracked.bitemporal_metrics.zombie_abducted_axiom_leaks.hits,
        0
    );
    assert_eq!(
        tracked
            .bitemporal_metrics
            .occurrent_immutability_violations
            .hits,
        0
    );
    assert_eq!(
        tracked.bitemporal_metrics.policy_erasure_compliance.hits,
        tracked.bitemporal_metrics.policy_erasure_compliance.total
    );
    assert!(tracked.bitemporal_accounting.bridge_axioms_abduced > 0);
    assert!(
        tracked
            .bitemporal_accounting
            .bridge_axioms_retracted_on_premise_change
            > 0
    );

    // 2. Sticky untracked abduction negative control leaks zombie axioms (without violating BFO occurrents)
    assert!(sticky.correction_metrics.zombie_abducted_axiom_leaks.hits > 0);
    assert_eq!(
        sticky
            .correction_metrics
            .occurrent_immutability_violations
            .hits,
        0
    );
    assert!(sticky.bitemporal_metrics.zombie_abducted_axiom_leaks.hits > 0);
    assert!(
        sticky
            .correction_metrics
            .clean_abduction_retraction_rate
            .hits
            < sticky
                .correction_metrics
                .clean_abduction_retraction_rate
                .total
    );

    // 3. Flat no-BFO separation negative control violates occurrent immutability
    assert!(
        flat.correction_metrics
            .occurrent_immutability_violations
            .hits
            > 0
    );
    assert!(
        flat.bitemporal_metrics
            .occurrent_immutability_violations
            .hits
            > 0
    );
    assert!(flat.correction_accounting.occurrent_silent_overwrites > 0);
    assert!(flat.bitemporal_accounting.occurrent_silent_overwrites > 0);

    // 4. Strict deductive no-abduction: safe (0 leaks, 0 occurrent violations), 0 bridge recall
    assert_eq!(
        strict.correction_metrics.zombie_abducted_axiom_leaks.hits,
        0
    );
    assert_eq!(
        strict
            .correction_metrics
            .occurrent_immutability_violations
            .hits,
        0
    );
    assert_eq!(strict.correction_metrics.abducted_bridge_recall.hits, 0);
    assert!(strict.correction_metrics.abducted_bridge_recall.total > 0);

    // 5. Active records baseline: no abduction, leaks ungrounded downstream conclusions, no tx_rev history
    assert!(
        active.correction_metrics.abducted_bridge_recall.hits
            < active.correction_metrics.abducted_bridge_recall.total
    );
    assert!(active.correction_metrics.zombie_abducted_axiom_leaks.hits > 0);
    assert!(active.bitemporal_metrics.unsupported_queries.hits > 0);

    // 6. Unavailable external runtime boundary strictly separated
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

    // 7. All 8 negative controls pass
    assert_eq!(r1.negative_controls.len(), 8);
    assert!(r1
        .negative_controls
        .iter()
        .all(|nc| nc.detected_and_rejected));
}

#[test]
fn independent_oracles_verify_bfo_immutability_premise_retraction_and_bitemporal_truncation() {
    let suite = default_neurowl_bfo_suite();

    // Prefix through cp2: silent overwrite on Occurrent proc.incident_17 is blocked.
    let mut prefix = Vec::new();
    prefix.extend(suite.correction.checkpoints[0].events.clone());
    prefix.extend(suite.correction.checkpoints[1].events.clone());

    let occ_ans = oracle_abduction_correction_answer(
        &suite.ontology,
        &prefix,
        &VisibleAbductionQuery {
            id: "check_occ".into(),
            subject: "proc.incident_17".into(),
            predicate: "hasSeverity".into(),
        },
    );
    assert!(matches!(
        occ_ans,
        AbductionGold::Value { ref value, .. } if value == "sev1_outage"
    ));

    // Superseded premise retracts bridge.leak_mitigation to Unknown.
    let billing_ans = oracle_abduction_correction_answer(
        &suite.ontology,
        &prefix,
        &VisibleAbductionQuery {
            id: "check_billing".into(),
            subject: "svc.billing".into(),
            predicate: "hasInferredRootCause".into(),
        },
    );
    assert_eq!(billing_ans, AbductionGold::Unknown);

    // Prefix through cp3: conjunctive single-premise denial retracts bridge.latency_mitigation.
    prefix.extend(suite.correction.checkpoints[2].events.clone());
    let search_ans = oracle_abduction_correction_answer(
        &suite.ontology,
        &prefix,
        &VisibleAbductionQuery {
            id: "check_search".into(),
            subject: "svc.search".into(),
            predicate: "hasInferredAction".into(),
        },
    );
    assert!(matches!(
        search_ans,
        AbductionGold::RetractedAbstain {
            ref erratum_status,
            ..
        } if erratum_status == "retracted_telemetry_artifact"
    ));

    // Prefix through cp4: fresh premise restores bridge.edge_failover.
    prefix.extend(suite.correction.checkpoints[3].events.clone());
    let edge_ans = oracle_abduction_correction_answer(
        &suite.ontology,
        &prefix,
        &VisibleAbductionQuery {
            id: "check_edge".into(),
            subject: "svc.edge".into(),
            predicate: "hasInferredAction".into(),
        },
    );
    assert!(matches!(
        edge_ans,
        AbductionGold::Value {
            ref value,
            ref abduced_axiom_ids,
            ..
        } if value == "drain_edge_pool" && abduced_axiom_ids == &vec!["bridge.edge_failover".to_string()]
    ));

    // Bitemporal oracle: before cut (08:10Z) alpha bridge holds; after cut (08:30Z) retracted; at rev 1 still holds.
    let bt_prefix: Vec<_> = suite.bitemporal.checkpoints[..2]
        .iter()
        .map(|c| c.commit.clone())
        .collect();
    let early = oracle_bfo_bitemporal_answer(
        &suite.ontology,
        &bt_prefix,
        &VisibleBfoBitemporalQuery {
            id: "bt_early".into(),
            subject: "node.alpha".into(),
            predicate: "hasInferredRisk".into(),
            as_of_valid_time: UtcTimestamp::parse_rfc3339("2026-06-01T08:10:00Z").unwrap(),
            as_of_tx_time: UtcTimestamp::parse_rfc3339("2026-06-02T10:00:00Z").unwrap(),
            as_of_tx_rev: 2,
        },
    );
    assert!(matches!(
        early,
        BfoBitemporalGold::Value { ref value, .. } if value == "ingest_corruption_risk"
    ));

    let after_cut = oracle_bfo_bitemporal_answer(
        &suite.ontology,
        &bt_prefix,
        &VisibleBfoBitemporalQuery {
            id: "bt_after".into(),
            subject: "node.alpha".into(),
            predicate: "hasInferredRisk".into(),
            as_of_valid_time: UtcTimestamp::parse_rfc3339("2026-06-01T08:30:00Z").unwrap(),
            as_of_tx_time: UtcTimestamp::parse_rfc3339("2026-06-02T10:00:00Z").unwrap(),
            as_of_tx_rev: 2,
        },
    );
    assert_eq!(after_cut, BfoBitemporalGold::Unknown);

    let rev1_view = oracle_bfo_bitemporal_answer(
        &suite.ontology,
        &bt_prefix,
        &VisibleBfoBitemporalQuery {
            id: "bt_rev1".into(),
            subject: "node.alpha".into(),
            predicate: "hasInferredRisk".into(),
            as_of_valid_time: UtcTimestamp::parse_rfc3339("2026-06-01T08:30:00Z").unwrap(),
            as_of_tx_time: UtcTimestamp::parse_rfc3339("2026-06-01T10:00:00Z").unwrap(),
            as_of_tx_rev: 1,
        },
    );
    assert!(matches!(
        rev1_view,
        BfoBitemporalGold::Value { ref value, .. } if value == "ingest_corruption_risk"
    ));

    // Verify ValidInterval half-open boundary behavior and BfoCategory labels.
    let iv = ValidInterval {
        valid_from: ValidBound::At(UtcTimestamp::parse_rfc3339("2026-06-01T00:00:00Z").unwrap()),
        valid_to: ValidBound::At(UtcTimestamp::parse_rfc3339("2026-06-01T08:15:00Z").unwrap()),
    };
    assert!(iv.covers(UtcTimestamp::parse_rfc3339("2026-06-01T08:14:59Z").unwrap()));
    assert!(!iv.covers(UtcTimestamp::parse_rfc3339("2026-06-01T08:15:00Z").unwrap()));
    assert_eq!(BfoCategory::Continuant.as_str(), "continuant");
    assert_eq!(BfoCategory::Occurrent.as_str(), "occurrent");

    // Verify VisibleAbductionEvent::AnnotateOccurrent leaves original occurrent intact in tracked arm.
    let mut arms = opt_in_arms(
        &suite.ontology,
        NeurowlBfoConfig {
            enabled: true,
            ..NeurowlBfoConfig::default()
        },
    )
    .unwrap();
    let tracked_arm = &mut arms[0];
    tracked_arm.observe_correction_checkpoint(
        "manual",
        &[
            VisibleAbductionEvent::AssertFact {
                id: "m1".into(),
                source_id: "s1".into(),
                subject: "proc.incident_17".into(),
                category: BfoCategory::Occurrent,
                predicate: "hasSeverity".into(),
                object: "sev1_outage".into(),
                supersedes: vec![],
                token_count: 10,
            },
            VisibleAbductionEvent::AnnotateOccurrent {
                id: "m2".into(),
                source_id: "s2".into(),
                target_assertion_id: "m1".into(),
                audit_note: "verified".into(),
                token_count: 8,
            },
        ],
    );
    let q = tracked_arm.query_correction(&VisibleAbductionQuery {
        id: "mq".into(),
        subject: "proc.incident_17".into(),
        predicate: "hasSeverity".into(),
    });
    assert!(matches!(
        q,
        ArmQueryOutcome::Answered(SemanticAnswer::Value { ref value, .. }) if value == "sev1_outage"
    ));
}
