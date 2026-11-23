//! Integration tests for pinned Memorilla learned-memory-token adapter and
//! StudyBench-style corpus-preparation cost accounting (#16, #9).

use memory_lab::graphiti_adapter::{CapabilityLevel, ExternalExecutionMode};
use memory_lab::memorilla_adapter::evaluate_memorilla;
use memory_lab::memorilla_adapter_adapters::default_arms;
use memory_lab::memorilla_adapter_fixture::memorilla_adapter_suite;

#[test]
fn memorilla_separates_static_vs_reencode_staleness_prep_costs_and_unavailable_gpu_arm() {
    let suite = memorilla_adapter_suite();
    let report = evaluate_memorilla(&suite, default_arms(suite.memory_token_slots)).unwrap();

    assert_eq!(report.arms.len(), 5);
    assert!(!report.corpus_prep_saw_downstream_questions);
    assert!(!report.live_runtime_executed);
    assert_eq!(report.physical_telemetry_status, "unavailable");

    let static_arm = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "memorilla-static-tokens-contract")
        .unwrap();
    let reencode_arm = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "memorilla-reencode-on-change-contract")
        .unwrap();
    let active = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "active-records-synthetic")
        .unwrap();
    let live_gpu = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "memorilla-qwen3-8b-live-unavailable")
        .unwrap();

    // Static tokens incur 0 re-encode ops but suffer stale answers after mutations!
    assert_eq!(static_arm.metrics.total_stage_costs.reencode_prep_ops, 0);
    assert_eq!(static_arm.metrics.total_stage_costs.reencode_passes, 1);
    assert!(static_arm.metrics.stale.hits > 0);

    // Re-encode-on-change refreshes mutated answers and reports full re-encode + failed prep costs.
    assert!(reencode_arm.metrics.total_stage_costs.reencode_prep_ops > 0);
    assert!(reencode_arm.metrics.total_stage_costs.failed_prep_ops > 0);
    assert_eq!(reencode_arm.metrics.total_stage_costs.reencode_passes, 3);
    assert_eq!(reencode_arm.metrics.stale.hits, 0);
    assert!(reencode_arm.metrics.reader_accuracy.hits > static_arm.metrics.reader_accuracy.hits);
    assert!(reencode_arm
        .metrics
        .break_even_queries_vs_explicit_scan
        .is_some());

    // Capability matrix honestly declares exact provenance citations & temporal queries unsupported.
    assert_eq!(
        reencode_arm
            .descriptor
            .capabilities
            .exact_span_provenance_citations,
        CapabilityLevel::Unsupported
    );
    assert_eq!(
        reencode_arm
            .descriptor
            .capabilities
            .temporal_bitemporal_query,
        CapabilityLevel::Unsupported
    );
    assert_eq!(reencode_arm.metrics.unsupported_count, 1);

    // Explicit active-records control achieves full grounded accuracy with exact citations.
    assert_eq!(
        active.metrics.grounded_accuracy.hits,
        active.metrics.grounded_accuracy.total
    );

    // Live Memorilla-Qwen3-8B GPU runtime stays distinctly Unavailable.
    assert_eq!(
        live_gpu.descriptor.execution_mode,
        ExternalExecutionMode::UnavailableExternalRuntime
    );
    assert_eq!(live_gpu.metrics.unavailable_count, report.query_count);
    assert_eq!(live_gpu.metrics.answered_count, 0);
}

#[test]
fn memorilla_corpus_prep_digest_is_blind_to_downstream_questions_and_private_notes() {
    let base = memorilla_adapter_suite();
    let mut perturbed = memorilla_adapter_suite();
    for cp in &mut perturbed.checkpoints {
        for q in &mut cp.queries {
            q.private_expected_note = format!("PERTURBED-{}", q.query_id);
        }
    }
    let r1 = evaluate_memorilla(&base, default_arms(base.memory_token_slots)).unwrap();
    let r2 = evaluate_memorilla(&perturbed, default_arms(perturbed.memory_token_slots)).unwrap();
    assert_eq!(r1, r2);

    // Even changing downstream query text/key must not alter Phase 1 corpus_prep_digest_sha256!
    let mut different_questions = memorilla_adapter_suite();
    different_questions.checkpoints[0].queries[0].key = "cluster.other_question".into();
    let r3 = evaluate_memorilla(
        &different_questions,
        default_arms(different_questions.memory_token_slots),
    )
    .unwrap();
    assert_eq!(
        r1.arms[0].observations[0].corpus_prep_digest_sha256,
        r3.arms[0].observations[0].corpus_prep_digest_sha256
    );
}

#[test]
fn memorilla_validator_and_break_even_guard_reject_bad_suites_and_zero_savings() {
    use memory_lab::memorilla_adapter::{
        validate_memorilla_suite, CorpusPrepSnapshot, MemorillaAdapter, MemorillaCapabilityMatrix,
        MemorillaConditionDescriptor, MemorillaOutcome, MemorillaStageCosts, MemorillaVisibleQuery,
    };
    use memory_lab::Answer;

    let mut non_mono = memorilla_adapter_suite();
    non_mono.checkpoints[2].epoch = 1;
    assert!(validate_memorilla_suite(&non_mono).is_err());

    let mut dup_q = memorilla_adapter_suite();
    dup_q.checkpoints[0].queries[1].query_id = dup_q.checkpoints[0].queries[0].query_id.clone();
    assert!(validate_memorilla_suite(&dup_q).is_err());

    // An arm with upfront prep cost that spends >= 6 read ops/query saves nothing vs explicit scan -> break_even = None.
    struct ExpensiveReadArm;
    impl MemorillaAdapter for ExpensiveReadArm {
        fn descriptor(&self) -> MemorillaConditionDescriptor {
            MemorillaConditionDescriptor {
                arm_name: "expensive-read-control".into(),
                execution_mode: ExternalExecutionMode::BoundedContractHarness,
                upstream_repo: "local".into(),
                checkpoint_ref: "local".into(),
                upstream_pin_status: "local".into(),
                memory_token_slots: 16,
                reencode_policy: "static".into(),
                adapter_revision: "v1".into(),
                capabilities: MemorillaCapabilityMatrix {
                    corpus_token_encoding: CapabilityLevel::Supported,
                    fixed_budget_query_read: CapabilityLevel::Supported,
                    incremental_assertion_retraction: CapabilityLevel::Unsupported,
                    simultaneous_conflict_preservation: CapabilityLevel::Unsupported,
                    exact_span_provenance_citations: CapabilityLevel::Unsupported,
                    temporal_bitemporal_query: CapabilityLevel::Unsupported,
                },
            }
        }
        fn prepare_corpus(&mut self, _snapshot: &CorpusPrepSnapshot) -> MemorillaStageCosts {
            MemorillaStageCosts {
                initial_corpus_prep_ops: 100,
                ..MemorillaStageCosts::default()
            }
        }
        fn query(&mut self, _query: &MemorillaVisibleQuery) -> MemorillaOutcome {
            MemorillaOutcome::Answered {
                answer: Answer::Unknown,
                cited_assertion_ids: Vec::new(),
                bank_corpus_digest_sha256: "d".into(),
                bank_epoch: 1,
                stage_costs: MemorillaStageCosts {
                    query_read_ops: 6,
                    reader_inference_ops: 1,
                    ..MemorillaStageCosts::default()
                },
            }
        }
    }

    let suite = memorilla_adapter_suite();
    let rep = evaluate_memorilla(&suite, vec![Box::new(ExpensiveReadArm)]).unwrap();
    assert_eq!(
        rep.arms[0].metrics.break_even_queries_vs_explicit_scan,
        None
    );
}
