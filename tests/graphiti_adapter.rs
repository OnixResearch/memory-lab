//! Integration tests for pinned Graphiti temporal-graph adapter and Relate
//! backend-swap comparison (#11).

use memory_lab::graphiti_adapter::{
    evaluate_graphiti, CapabilityLevel, ExternalExecutionMode, GraphitiQueryKind,
    StatementCompatibilityStatus, GRAPHITI_PINNED_COMMIT, RELATE_PINNED_COMMIT,
    RELATE_PINNED_VERSION,
};
use memory_lab::graphiti_adapter_adapters::default_arms;
use memory_lab::graphiti_adapter_fixture::graphiti_adapter_suite;
use memory_lab::Answer;

#[test]
fn graphiti_neo4j_and_relate_swap_preserve_pins_mismatches_compatibility_and_unavailable_arms() {
    let suite = graphiti_adapter_suite();
    let report = evaluate_graphiti(&suite, default_arms()).unwrap();

    assert_eq!(report.arms.len(), 8);
    assert!(!report.live_runtime_executed);
    assert_eq!(report.physical_telemetry_status, "unavailable");
    assert!(!report.ranks_memory_systems_from_backend_swap);

    // Per-statement Relate compatibility table keeps failures and shape differences visible
    // without patching Graphiti.
    assert!(report
        .relate_compatibility_screen
        .iter()
        .all(|row| !row.patched_graphiti));
    assert!(report
        .relate_compatibility_screen
        .iter()
        .any(|row| row.relate_status == StatementCompatibilityStatus::Fail));
    assert!(report
        .relate_compatibility_screen
        .iter()
        .any(|row| row.relate_status == StatementCompatibilityStatus::ShapeDifference));

    let neo4j = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "graphiti-neo4j-authored-contract")
        .unwrap();
    let raw = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "graphiti-neo4j-raw-extract-contract")
        .unwrap();
    let relate = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "graphiti-relate-authored-contract")
        .unwrap();
    let mneme = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "mneme-reference-control")
        .unwrap();
    let latest = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "latest-assertion-synthetic")
        .unwrap();
    let neo4j_live = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "graphiti-neo4j-live-unavailable")
        .unwrap();
    let relate_live = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "graphiti-relate-live-unavailable")
        .unwrap();

    assert_eq!(neo4j.descriptor.graphiti_commit, GRAPHITI_PINNED_COMMIT);
    assert_eq!(
        relate.descriptor.backend_commit.as_deref(),
        Some(RELATE_PINNED_COMMIT)
    );
    assert_eq!(relate.descriptor.backend_version, RELATE_PINNED_VERSION);
    assert!(!neo4j.descriptor.group_id_is_caller_authorization);
    assert!(!relate.descriptor.group_id_is_caller_authorization);

    // Capabilities declare conflict_preservation and historical_knowledge_queries unsupported.
    assert_eq!(
        neo4j.descriptor.capabilities.conflict_preservation,
        CapabilityLevel::Unsupported
    );
    assert_eq!(
        neo4j.descriptor.capabilities.historical_knowledge_queries,
        CapabilityLevel::Unsupported
    );

    // Overlapping conflict semantic mismatch remains visible (oracle expects Conflict;
    // Graphiti auto-invalidation produces newest-value-wins!).
    let conflict_obs = neo4j
        .observations
        .iter()
        .find(|o| o.kind == GraphitiQueryKind::OverlappingConflict)
        .unwrap();
    assert!(matches!(conflict_obs.expected, Answer::Conflict(_)));
    assert!(matches!(
        conflict_obs.observed_answer,
        Some(Answer::Value(_))
    ));
    assert!(conflict_obs.semantic_mismatch_note.is_some());
    assert!(!conflict_obs.reader_correct);

    // Explicit retractions (q-corrected-region, q-partial-withdrawal-tier) must NOT trigger
    // false semantic_mismatch_note, whereas q-resolved-region (left Unknown due to prior
    // auto-invalidation of g-city-2) MUST report semantic_mismatch_note!
    for qid in ["q-corrected-region", "q-partial-withdrawal-tier"] {
        let obs = neo4j
            .observations
            .iter()
            .find(|o| o.query_id == qid)
            .unwrap();
        assert!(obs.semantic_mismatch_note.is_none(), "{qid} false mismatch");
        assert!(obs.reader_correct);
    }
    let resolved_obs = neo4j
        .observations
        .iter()
        .find(|o| o.query_id == "q-resolved-region")
        .unwrap();
    assert!(resolved_obs.semantic_mismatch_note.is_some());
    assert_eq!(neo4j.metrics.semantic_mismatch_count, 2);

    // Raw-source extraction drops ambiguous g-city-3 BEFORE mutating existing edges, so
    // g-city-2 (eu-central-1) survives intact instead of being wiped to Unknown.
    let raw_conflict = raw
        .observations
        .iter()
        .find(|o| o.query_id == "q-conflict-region")
        .unwrap();
    assert_eq!(
        raw_conflict.observed_answer,
        Some(Answer::Value("eu-central-1".into()))
    );
    assert!(raw_conflict.semantic_mismatch_note.is_none());
    let raw_resolved = raw
        .observations
        .iter()
        .find(|o| o.query_id == "q-resolved-region")
        .unwrap();
    assert_eq!(
        raw_resolved.observed_answer,
        Some(Answer::Value("eu-central-1".into()))
    );
    assert!(raw_resolved.reader_correct);

    // Historical replay reported Unsupported (not collapsed into Unknown).
    let hist_obs = neo4j
        .observations
        .iter()
        .find(|o| o.kind == GraphitiQueryKind::HistoricalKnowledgeReplay)
        .unwrap();
    assert_eq!(hist_obs.outcome_tag, "unsupported");
    assert!(hist_obs.observed_answer.is_none());

    // Raw-source extraction records higher model_calls and retries/failures.
    assert!(
        raw.metrics.total_stage_costs.model_calls > neo4j.metrics.total_stage_costs.model_calls
    );
    assert!(raw.metrics.total_stage_costs.failed_and_retried_ops > 0);

    // Neo4j vs Relate observation diff traces duplicate-support retrieval order difference
    // to stmt-fulltext-query-relationships.
    assert_eq!(report.neo4j_vs_relate_diff.len(), report.query_count);
    let order_diff = report
        .neo4j_vs_relate_diff
        .iter()
        .find(|d| !d.retrieval_order_equal)
        .expect("expected tie-break order diff on duplicate support");
    assert!(order_diff.answer_equal);
    assert_eq!(
        order_diff.traced_statement_id.as_deref(),
        Some("stmt-fulltext-query-relationships")
    );

    // Reference Mneme control passes all queries; synthetic latest control fails updates.
    assert_eq!(
        mneme.metrics.grounded_accuracy.hits,
        mneme.metrics.grounded_accuracy.total
    );
    assert!(latest.metrics.grounded_accuracy.hits < mneme.metrics.grounded_accuracy.hits);

    // Unavailable live runtimes remain distinctly Unavailable (never Unknown).
    for live in [neo4j_live, relate_live] {
        assert_eq!(
            live.descriptor.execution_mode,
            ExternalExecutionMode::UnavailableExternalRuntime
        );
        assert_eq!(live.metrics.unavailable_count, report.query_count);
        assert_eq!(live.metrics.answered_count, 0);
        assert!(live
            .observations
            .iter()
            .all(|o| o.outcome_tag == "unavailable" && o.observed_answer.is_none()));
    }
}

#[test]
fn graphiti_visible_digests_and_outputs_are_blind_to_private_expected_notes() {
    let base = graphiti_adapter_suite();
    let mut perturbed = graphiti_adapter_suite();
    for cp in &mut perturbed.checkpoints {
        for q in &mut cp.queries {
            q.private_expected_note = format!("PERTURBED-{}", q.query_id);
        }
    }
    let r1 = evaluate_graphiti(&base, default_arms()).unwrap();
    let r2 = evaluate_graphiti(&perturbed, default_arms()).unwrap();
    assert_eq!(r1, r2);

    // Mutating a future checkpoint event must not alter earlier checkpoints' visible digests or outputs.
    let mut future_changed = graphiti_adapter_suite();
    future_changed.checkpoints[3].events.push(
        memory_lab::graphiti_adapter::GraphitiEvent::AddEpisodeAssertion {
            episode_id: "ep-future-99".into(),
            assertion_id: "g-future-99".into(),
            key: "service.region".into(),
            value: "sa-east-1".into(),
            valid_from_epoch: 4,
            source_text: "future event".into(),
            extraction_ambiguous: false,
        },
    );
    let r3 = evaluate_graphiti(&future_changed, default_arms()).unwrap();
    for (a1, a3) in r1.arms.iter().zip(r3.arms.iter()) {
        for (o1, o3) in a1.observations.iter().zip(a3.observations.iter()) {
            if o1.epoch < 4 {
                assert_eq!(
                    o1.visible_input_digest_sha256,
                    o3.visible_input_digest_sha256
                );
                assert_eq!(o1.observed_answer, o3.observed_answer);
            }
        }
    }
}

#[test]
fn graphiti_failed_timed_out_and_incomplete_outcomes_never_collapse_into_unknown() {
    use memory_lab::graphiti_adapter::{
        GraphitiAdapter, GraphitiCapabilityMatrix, GraphitiConditionDescriptor, GraphitiEvent,
        GraphitiOutcome, GraphitiStageCosts, GraphitiVisibleQuery,
    };

    struct FaultyArm {
        step: usize,
        auth_claim: bool,
    }

    impl GraphitiAdapter for FaultyArm {
        fn descriptor(&self) -> GraphitiConditionDescriptor {
            GraphitiConditionDescriptor {
                arm_name: "faulty-diagnostic-arm".into(),
                condition_label: "Faulty diagnostic control".into(),
                execution_mode: ExternalExecutionMode::BoundedContractHarness,
                graphiti_repo: "getzep/graphiti".into(),
                graphiti_commit: GRAPHITI_PINNED_COMMIT.into(),
                backend_engine: "neo4j".into(),
                backend_version: "5.26.0".into(),
                backend_commit: None,
                store_mode: "in-memory".into(),
                server_flags: Vec::new(),
                bolt_uri: "bolt://127.0.0.1:7687".into(),
                ingestion_mode: "authored".into(),
                model_id: "none".into(),
                prompt_revision: "v1".into(),
                query_policy: "v1".into(),
                adapter_revision: "v1".into(),
                derived_group_id: "exp:faulty".into(),
                group_id_is_caller_authorization: self.auth_claim,
                isolated_state_id: "state-faulty".into(),
                capabilities: GraphitiCapabilityMatrix {
                    authored_ingestion: CapabilityLevel::Supported,
                    model_extraction: CapabilityLevel::Unsupported,
                    episode_deletion: CapabilityLevel::Supported,
                    assertion_retraction: CapabilityLevel::Supported,
                    conflict_preservation: CapabilityLevel::Unsupported,
                    temporal_filtering: CapabilityLevel::Unsupported,
                    provenance: CapabilityLevel::Supported,
                    historical_knowledge_queries: CapabilityLevel::Unsupported,
                },
            }
        }

        fn observe(&mut self, _event: &GraphitiEvent) -> GraphitiStageCosts {
            GraphitiStageCosts::default()
        }

        fn query(&mut self, _query: &GraphitiVisibleQuery) -> GraphitiOutcome {
            self.step += 1;
            match self.step % 3 {
                1 => GraphitiOutcome::Failed {
                    detail: "bolt_write_conflict".into(),
                    stage_costs: GraphitiStageCosts {
                        failed_and_retried_ops: 2,
                        ..GraphitiStageCosts::default()
                    },
                },
                2 => GraphitiOutcome::TimedOut {
                    limit_ms: 500,
                    stage_costs: GraphitiStageCosts {
                        failed_and_retried_ops: 1,
                        ..GraphitiStageCosts::default()
                    },
                },
                _ => GraphitiOutcome::Incomplete {
                    detail: "ingestion_not_settled".into(),
                    stage_costs: GraphitiStageCosts {
                        failed_and_retried_ops: 1,
                        ..GraphitiStageCosts::default()
                    },
                },
            }
        }
    }

    let suite = graphiti_adapter_suite();
    // Claiming group_id is caller authorization must be rejected outright.
    assert!(evaluate_graphiti(
        &suite,
        vec![Box::new(FaultyArm {
            step: 0,
            auth_claim: true
        })]
    )
    .is_err());

    let report = evaluate_graphiti(
        &suite,
        vec![Box::new(FaultyArm {
            step: 0,
            auth_claim: false,
        })],
    )
    .unwrap();
    let arm = &report.arms[0];
    assert!(arm.metrics.failed_count > 0);
    assert!(arm.metrics.timed_out_count > 0);
    assert!(arm.metrics.incomplete_count > 0);
    assert_eq!(arm.metrics.answered_count, 0);
    assert_eq!(arm.metrics.reader_accuracy.hits, 0);
    assert!(arm.observations.iter().all(|o| o.observed_answer.is_none()));
}

#[test]
fn graphiti_validator_tracks_episode_deletion_and_diff_marks_untraced_divergence_unexplained() {
    use memory_lab::graphiti_adapter::{
        validate_graphiti_suite, GraphitiAdapter, GraphitiCapabilityMatrix,
        GraphitiConditionDescriptor, GraphitiEvent, GraphitiOutcome, GraphitiStageCosts,
        GraphitiVisibleQuery,
    };

    // Deleting ep-05 removes g-tier-2; attempting to retract g-tier-2 afterwards must fail validation.
    let mut bad = graphiti_adapter_suite();
    bad.checkpoints[3]
        .events
        .push(GraphitiEvent::RetractAssertion {
            assertion_id: "g-tier-2".into(),
            epoch: 4,
        });
    assert!(validate_graphiti_suite(&bad).is_err());

    // Diverging outcome_tag between neo4j and relate must be marked unexplained (traced_statement_id = None).
    struct DivergentRelateArm {
        desc: GraphitiConditionDescriptor,
    }
    impl GraphitiAdapter for DivergentRelateArm {
        fn descriptor(&self) -> GraphitiConditionDescriptor {
            self.desc.clone()
        }
        fn observe(&mut self, _event: &GraphitiEvent) -> GraphitiStageCosts {
            GraphitiStageCosts::default()
        }
        fn query(&mut self, _query: &GraphitiVisibleQuery) -> GraphitiOutcome {
            GraphitiOutcome::Failed {
                detail: "synthetic_untraced_error".into(),
                stage_costs: GraphitiStageCosts::default(),
            }
        }
    }

    let suite = graphiti_adapter_suite();
    let mut arms = default_arms();
    let neo4j = arms.remove(0);
    let relate_desc = GraphitiConditionDescriptor {
        arm_name: "graphiti-relate-authored-contract".into(),
        condition_label: "Graphiti-on-Relate (divergent diagnostic)".into(),
        execution_mode: ExternalExecutionMode::BoundedContractHarness,
        graphiti_repo: "getzep/graphiti".into(),
        graphiti_commit: GRAPHITI_PINNED_COMMIT.into(),
        backend_engine: "relate".into(),
        backend_version: RELATE_PINNED_VERSION.into(),
        backend_commit: Some(RELATE_PINNED_COMMIT.into()),
        store_mode: "in-memory".into(),
        server_flags: Vec::new(),
        bolt_uri: "bolt://127.0.0.1:7688".into(),
        ingestion_mode: "authored".into(),
        model_id: "none".into(),
        prompt_revision: "v1".into(),
        query_policy: "v1".into(),
        adapter_revision: "v1".into(),
        derived_group_id: "exp:relate-div".into(),
        group_id_is_caller_authorization: false,
        isolated_state_id: "state-relate-div".into(),
        capabilities: GraphitiCapabilityMatrix {
            authored_ingestion: CapabilityLevel::Supported,
            model_extraction: CapabilityLevel::Unsupported,
            episode_deletion: CapabilityLevel::Supported,
            assertion_retraction: CapabilityLevel::Supported,
            conflict_preservation: CapabilityLevel::Unsupported,
            temporal_filtering: CapabilityLevel::Unsupported,
            provenance: CapabilityLevel::Supported,
            historical_knowledge_queries: CapabilityLevel::Unsupported,
        },
    };
    let rep = evaluate_graphiti(
        &suite,
        vec![neo4j, Box::new(DivergentRelateArm { desc: relate_desc })],
    )
    .unwrap();
    assert!(rep.neo4j_vs_relate_diff.iter().all(|d| {
        d.traced_statement_id.is_none()
            && d.explanation == "unexplained_divergence_between_neo4j_and_relate"
    }));
}
