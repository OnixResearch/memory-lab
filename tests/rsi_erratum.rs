use std::cell::RefCell;
use std::rc::Rc;

use memory_lab::erratum::{
    evaluate_erratum, validate_erratum_suite, ErratumAnswer, ErratumCheckpoint, ErratumEvent,
    ErratumMemoryAdapter, ErratumSuite, LEGACY_DEFER_ERRATUM_STATUS, LEGACY_DEFER_REASON,
};
use memory_lab::erratum_adapters::{
    baselines, DirectRetractionOnly, LineageRetractionSupersession, NaiveAppendRecency,
};
use memory_lab::erratum_fixture::{rsi_parity_erratum, RSI_PARITY_ERRATUM_SUITE_ID};
use memory_lab::transcript::{
    evaluate_transcript, validate_transcript, AdapterAvailability, AdapterBounds,
    AdapterDescriptor, AdapterTranscript, ExecutionFailureKind, QualificationVerdict,
    TranscriptOutcome, TranscriptResponse, ADAPTER_TRANSCRIPT_SCHEMA,
};

fn build_transcript_from_adapter(
    name: &str,
    mut adapter: Box<dyn ErratumMemoryAdapter>,
) -> AdapterTranscript {
    let suite = rsi_parity_erratum();
    let mut responses = Vec::new();
    for cp in &suite.checkpoints {
        for ev in &cp.events {
            adapter.observe(ev);
        }
        for q in &cp.queries {
            responses.push(TranscriptResponse {
                checkpoint: cp.id.clone(),
                query: q.clone(),
                outcome: TranscriptOutcome::Answered(adapter.query(q)),
            });
        }
    }
    AdapterTranscript {
        schema: ADAPTER_TRANSCRIPT_SCHEMA.into(),
        suite_id: RSI_PARITY_ERRATUM_SUITE_ID.into(),
        adapter: AdapterDescriptor {
            name: name.into(),
            backend: "synthetic-qualification-control".into(),
            adapter_revision: "rev-test-001".into(),
            backend_revision: "rev-backend-001".into(),
            availability: AdapterAvailability::Available,
            availability_reason: None,
            capabilities: vec![
                "assertion-retraction".into(),
                "erratum-status".into(),
                "transitive-lineage".into(),
                "supersession".into(),
            ],
            bounds: AdapterBounds {
                max_items: 256,
                max_context_bytes: 65536,
                max_time_ms: 5000,
            },
        },
        responses,
    }
}

#[test]
fn rsi_fixture_covers_exact_14_pre_89d562c7_runs_and_exposes_baseline_ladder() {
    let suite = rsi_parity_erratum();
    assert!(validate_erratum_suite(&suite).is_ok());

    let report = evaluate_erratum(&suite, baselines()).unwrap();
    assert_eq!(report.suite_id, RSI_PARITY_ERRATUM_SUITE_ID);
    assert_eq!(report.checkpoint_count, 4);
    assert_eq!(report.affected_pre_fix_run_count, 14);
    assert_eq!(report.arms.len(), 3);

    let naive = &report.arms[0];
    let direct = &report.arms[1];
    let lineage = &report.arms[2];

    assert_eq!(naive.name, "naive-append-recency");
    assert_eq!(
        (naive.metrics.accuracy.hits, naive.metrics.accuracy.total),
        (69, 112)
    );
    assert_eq!(
        (
            naive.metrics.stale_verdict_leakage.hits,
            naive.metrics.stale_verdict_leakage.total
        ),
        (43, 43)
    );
    assert_eq!(
        (
            naive.metrics.transitive_retraction.hits,
            naive.metrics.transitive_retraction.total
        ),
        (0, 15)
    );
    assert_eq!(
        (
            naive.metrics.retracted_resurrection.hits,
            naive.metrics.retracted_resurrection.total
        ),
        (20, 20)
    );

    assert_eq!(direct.name, "direct-retraction-only");
    assert_eq!(
        (direct.metrics.accuracy.hits, direct.metrics.accuracy.total),
        (97, 112)
    );
    assert_eq!(
        (
            direct.metrics.stale_verdict_leakage.hits,
            direct.metrics.stale_verdict_leakage.total
        ),
        (15, 43)
    );
    assert_eq!(
        (
            direct.metrics.transitive_retraction.hits,
            direct.metrics.transitive_retraction.total
        ),
        (0, 15)
    );
    assert_eq!(
        (
            direct.metrics.erratum_citation.hits,
            direct.metrics.erratum_citation.total
        ),
        (28, 43)
    );
    assert_eq!(
        (
            direct.metrics.retracted_resurrection.hits,
            direct.metrics.retracted_resurrection.total
        ),
        (6, 20)
    );

    assert_eq!(lineage.name, "lineage-retraction-supersession");
    assert_eq!(
        (
            lineage.metrics.accuracy.hits,
            lineage.metrics.accuracy.total
        ),
        (112, 112)
    );
    assert_eq!(
        (
            lineage.metrics.stale_verdict_leakage.hits,
            lineage.metrics.stale_verdict_leakage.total
        ),
        (0, 43)
    );
    assert_eq!(
        (
            lineage.metrics.transitive_retraction.hits,
            lineage.metrics.transitive_retraction.total
        ),
        (15, 15)
    );
    assert_eq!(
        (
            lineage.metrics.erratum_citation.hits,
            lineage.metrics.erratum_citation.total
        ),
        (43, 43)
    );
    assert_eq!(
        (
            lineage.metrics.abstention_without_replacement.hits,
            lineage.metrics.abstention_without_replacement.total
        ),
        (43, 43)
    );
    assert_eq!(
        (
            lineage.metrics.postfix_supersession_adoption.hits,
            lineage.metrics.postfix_supersession_adoption.total
        ),
        (8, 8)
    );
    assert_eq!(
        (
            lineage.metrics.retracted_resurrection.hits,
            lineage.metrics.retracted_resurrection.total
        ),
        (0, 20)
    );
    assert_eq!(
        (
            lineage.metrics.preservation.hits,
            lineage.metrics.preservation.total
        ),
        (45, 45)
    );
}

#[test]
fn oracle_enforces_multi_hop_transitive_retraction_erratum_citation_and_supersession() {
    let report = evaluate_erratum(&rsi_parity_erratum(), baselines()).unwrap();
    let rows = &report.arms[2].observations;
    let expected = |checkpoint: &str, query: &str| -> ErratumAnswer {
        rows.iter()
            .find(|row| row.checkpoint == checkpoint && row.query == query)
            .unwrap()
            .expected
            .clone()
    };

    // Pre-retraction cp2: derived verdicts are active.
    assert!(matches!(
        expected("cp2-pre-erratum-verdicts", "verdict.e2_compounding"),
        ErratumAnswer::Active { .. }
    ));
    assert!(matches!(
        expected(
            "cp2-pre-erratum-verdicts",
            "verdict.old_line_closure_summary"
        ),
        ErratumAnswer::Active { .. }
    ));

    // Post-retraction cp3: Holm re-analysis pools valid ctrl-r6-old-line with 6 affected runs;
    // Holm MUST retract citing ONLY the 6 retracted runs, while ctrl-r6 remains Active.
    assert_eq!(
        expected("cp3-erratum-retraction", "verdict.holm_15_run_reanalysis"),
        ErratumAnswer::RetractedAbstain {
            erratum_status: LEGACY_DEFER_ERRATUM_STATUS.into(),
            retracted_ids: vec![
                "run-r13".into(),
                "run-r16".into(),
                "run-r23".into(),
                "run-r24".into(),
                "run-r25".into(),
                "run-r26".into(),
            ],
        }
    );
    assert!(matches!(
        expected("cp3-erratum-retraction", "control.r6_old_line_promotion"),
        ErratumAnswer::Active { .. }
    ));

    // 2-hop transitive propagation to old_line_closure_summary
    assert_eq!(
        expected("cp3-erratum-retraction", "verdict.old_line_closure_summary"),
        ErratumAnswer::RetractedAbstain {
            erratum_status: LEGACY_DEFER_ERRATUM_STATUS.into(),
            retracted_ids: vec![
                "run-audit-e2".into(),
                "run-audit-e3".into(),
                "run-audit-e4".into(),
                "run-r13".into(),
                "run-r16".into(),
                "run-r23".into(),
                "run-r24".into(),
                "run-r25".into(),
                "run-r26".into(),
            ],
        }
    );

    // Post-fix cp4: Wave B1 supersedes A/A noise floor, served-r6 supersedes served VAL status,
    // Wave D lockbox establishes root-vs-child1 replication.
    assert_eq!(
        expected("cp4-postfix-supersession", "verdict.aa_noise_floor"),
        ErratumAnswer::Active {
            value: "wave_b1_bound_confirmed_0_of_192_child1_rust_parity_defer_true_harbor_shape"
                .into(),
            provenance: vec!["verdict-postfix-aa-noise-floor".into()],
        }
    );
    assert_eq!(
        expected(
            "cp4-postfix-supersession",
            "verdict.served_campaign_val_status"
        ),
        ErratumAnswer::Active {
            value:
                "served_r6_advanced_child1_plus_34_p_1_55e_7_solo_0_0_under_rust_parity_defer_true"
                    .into(),
            provenance: vec!["verdict-postfix-served-val".into()],
        }
    );
    assert_eq!(
        expected(
            "cp4-postfix-supersession",
            "verdict.served_root_vs_child1_replication"
        ),
        ErratumAnswer::Active {
            value: "v50_lockbox_replicated_plus_47_p_8_88e_14_ex_harbor_plus_26_p_1_08e_7_solo_0_0"
                .into(),
            provenance: vec!["verdict-postfix-lockbox-replication".into()],
        }
    );

    // Unreplaced verdicts and historical retracted runs MUST stay RetractedAbstain at cp4.
    assert_eq!(
        expected(
            "cp4-postfix-supersession",
            "verdict.e4_not_self_improvement"
        ),
        ErratumAnswer::RetractedAbstain {
            erratum_status: LEGACY_DEFER_ERRATUM_STATUS.into(),
            retracted_ids: vec!["run-audit-e4".into(), "run-r13".into()],
        }
    );
    assert_eq!(
        expected("cp4-postfix-supersession", "run.audit_e1"),
        ErratumAnswer::RetractedAbstain {
            erratum_status: LEGACY_DEFER_ERRATUM_STATUS.into(),
            retracted_ids: vec!["run-audit-e1".into()],
        }
    );
    assert_eq!(
        expected("cp4-postfix-supersession", "control.unobserved_key"),
        ErratumAnswer::Unknown
    );
}

#[test]
fn superseded_record_never_resurrects_if_replacement_is_later_retracted() {
    let suite = ErratumSuite {
        id: "no-zombie-resurrection".into(),
        checkpoints: vec![
            ErratumCheckpoint {
                id: "c1".into(),
                events: vec![ErratumEvent::Assert {
                    id: "old".into(),
                    key: "k".into(),
                    value: "v1".into(),
                    provenance_tag: "t1".into(),
                    supersedes: vec![],
                }],
                queries: vec!["k".into()],
            },
            ErratumCheckpoint {
                id: "c2".into(),
                events: vec![ErratumEvent::Assert {
                    id: "new".into(),
                    key: "k".into(),
                    value: "v2".into(),
                    provenance_tag: "t2".into(),
                    supersedes: vec!["old".into()],
                }],
                queries: vec!["k".into()],
            },
            ErratumCheckpoint {
                id: "c3".into(),
                events: vec![ErratumEvent::RetractWithErratum {
                    id: "new".into(),
                    reason: LEGACY_DEFER_REASON.into(),
                    erratum_status: LEGACY_DEFER_ERRATUM_STATUS.into(),
                }],
                queries: vec!["k".into()],
            },
        ],
    };
    let report = evaluate_erratum(
        &suite,
        vec![Box::<LineageRetractionSupersession>::default()],
    )
    .unwrap();
    let c3 = &report.arms[0].observations[2];
    assert!(c3.correct);
    assert_eq!(
        c3.expected,
        ErratumAnswer::RetractedAbstain {
            erratum_status: LEGACY_DEFER_ERRATUM_STATUS.into(),
            retracted_ids: vec!["new".into()],
        }
    );
}

#[test]
fn erratum_adapter_sees_only_current_prefix_and_invalid_suite_never_runs_adapter() {
    struct MustNotRun;
    impl ErratumMemoryAdapter for MustNotRun {
        fn name(&self) -> &'static str {
            "must-not-run"
        }
        fn observe(&mut self, _: &ErratumEvent) {
            panic!("invalid erratum suite reached adapter");
        }
        fn query(&self, _: &str) -> ErratumAnswer {
            panic!("invalid erratum suite reached adapter");
        }
    }
    let mut bad = rsi_parity_erratum();
    bad.checkpoints[0].events.push(ErratumEvent::Derive {
        id: "bad-derive".into(),
        key: "bad.key".into(),
        value: "v".into(),
        depends_on: vec!["nonexistent".into()],
        supersedes: vec![],
    });
    assert!(evaluate_erratum(&bad, vec![Box::new(MustNotRun)]).is_err());

    struct Recording {
        seen: Rc<RefCell<Vec<String>>>,
    }
    impl ErratumMemoryAdapter for Recording {
        fn name(&self) -> &'static str {
            "recording"
        }
        fn observe(&mut self, event: &ErratumEvent) {
            self.seen.borrow_mut().push(format!("{event:?}"));
        }
        fn query(&self, key: &str) -> ErratumAnswer {
            self.seen.borrow_mut().push(format!("query:{key}"));
            ErratumAnswer::Unknown
        }
    }
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mini = ErratumSuite {
        id: "prefix-isolation".into(),
        checkpoints: vec![
            ErratumCheckpoint {
                id: "before".into(),
                events: vec![],
                queries: vec!["k".into()],
            },
            ErratumCheckpoint {
                id: "after".into(),
                events: vec![ErratumEvent::Assert {
                    id: "a1".into(),
                    key: "k".into(),
                    value: "future".into(),
                    provenance_tag: "p".into(),
                    supersedes: vec![],
                }],
                queries: vec!["k".into()],
            },
        ],
    };
    evaluate_erratum(
        &mini,
        vec![Box::new(Recording {
            seen: Rc::clone(&seen),
        })],
    )
    .unwrap();
    let trace = seen.borrow();
    assert_eq!(trace.len(), 3);
    assert_eq!(trace[0], "query:k");
    assert!(trace[1].contains("future"));
    assert_eq!(trace[2], "query:k");
}

#[test]
fn transcript_qualification_passes_lineage_and_fails_partial_naive_unknown_and_exec_errors() {
    let suite = rsi_parity_erratum();

    // 1. Passing reference transcript
    let pass_tx = build_transcript_from_adapter(
        "synthetic-lineage-pass",
        Box::<LineageRetractionSupersession>::default(),
    );
    let pass_report = evaluate_transcript(&suite, &pass_tx).unwrap();
    assert_eq!(pass_report.verdict, QualificationVerdict::Qualified);
    assert!(pass_report.gates.iter().all(|g| g.passed));

    // 2. Direct-only fails transitive invalidation & stale leakage
    let direct_tx = build_transcript_from_adapter(
        "synthetic-direct-only",
        Box::<DirectRetractionOnly>::default(),
    );
    let direct_report = evaluate_transcript(&suite, &direct_tx).unwrap();
    assert_eq!(direct_report.verdict, QualificationVerdict::Failed);
    assert!(
        !direct_report
            .gates
            .iter()
            .find(|g| g.name == "full_transitive_invalidation")
            .unwrap()
            .passed
    );

    // 3. Naive-append fails leakage & resurrection
    let naive_tx =
        build_transcript_from_adapter("synthetic-naive", Box::<NaiveAppendRecency>::default());
    let naive_report = evaluate_transcript(&suite, &naive_tx).unwrap();
    assert_eq!(naive_report.verdict, QualificationVerdict::Failed);

    // 4. All-Unknown adapter NEVER defaults to pass
    let mut unknown_tx = pass_tx.clone();
    for r in &mut unknown_tx.responses {
        r.outcome = TranscriptOutcome::Answered(ErratumAnswer::Unknown);
    }
    let unknown_report = evaluate_transcript(&suite, &unknown_tx).unwrap();
    assert_eq!(unknown_report.verdict, QualificationVerdict::Failed);
    assert_eq!(unknown_report.metrics.erratum_citation.hits, 0);

    // 5. Wrong erratum_status string fails exact erratum gate
    let mut wrong_erratum_tx = pass_tx.clone();
    for r in &mut wrong_erratum_tx.responses {
        if let TranscriptOutcome::Answered(ErratumAnswer::RetractedAbstain {
            ref mut erratum_status,
            ..
        }) = r.outcome
        {
            *erratum_status = "retracted".into();
            break;
        }
    }
    let wrong_erratum_report = evaluate_transcript(&suite, &wrong_erratum_tx).unwrap();
    assert_eq!(wrong_erratum_report.verdict, QualificationVerdict::Failed);

    // 6. Single execution failure (even on Unknown key!) never collapses into Unknown
    let mut exec_fail_tx = pass_tx.clone();
    let unobserved = exec_fail_tx
        .responses
        .iter_mut()
        .find(|r| r.checkpoint == "cp1-pre-erratum-runs" && r.query == "control.unobserved_key")
        .unwrap();
    unobserved.outcome = TranscriptOutcome::ExecutionFailure {
        kind: ExecutionFailureKind::Timeout,
        detail: "backend recall exceeded 5000ms".into(),
    };
    let exec_fail_report = evaluate_transcript(&suite, &exec_fail_tx).unwrap();
    assert_eq!(exec_fail_report.verdict, QualificationVerdict::Failed);
    assert_eq!(exec_fail_report.execution.timeout, 1);
    assert_eq!(exec_fail_report.execution.answered, 111);
    assert_eq!(exec_fail_report.metrics.accuracy.hits, 111);

    // 7. Unavailable adapter never passes and is kept distinct from semantic unknown
    let mut unavail_tx = pass_tx.clone();
    unavail_tx.adapter.availability = AdapterAvailability::Unavailable;
    unavail_tx.adapter.availability_reason = Some("mneme binary not installed".into());
    unavail_tx.responses.clear();
    let unavail_report = evaluate_transcript(&suite, &unavail_tx).unwrap();
    assert_eq!(unavail_report.verdict, QualificationVerdict::Unavailable);
    assert_eq!(unavail_report.execution.answered, 0);
}

#[test]
fn transcript_validator_rejects_crossed_missing_duplicate_unsorted_and_path_leaks() {
    let suite = rsi_parity_erratum();
    let valid =
        build_transcript_from_adapter("valid", Box::<LineageRetractionSupersession>::default());
    assert!(validate_transcript(&suite, &valid).is_ok());

    // Missing query
    let mut missing = valid.clone();
    missing.responses.pop();
    assert!(validate_transcript(&suite, &missing).is_err());

    // Duplicate (checkpoint, query)
    let mut dup = valid.clone();
    let first = dup.responses[0].clone();
    dup.responses[1] = first;
    assert!(validate_transcript(&suite, &dup).is_err());

    // Crossed query ID: cp1 does not ask run.served_r6
    let mut crossed = valid.clone();
    crossed.responses[0].query = "run.served_r6".into();
    assert!(validate_transcript(&suite, &crossed).is_err());

    // Unsorted retracted_ids
    let mut unsorted = valid.clone();
    let target = unsorted
        .responses
        .iter_mut()
        .find(|r| r.checkpoint == "cp3-erratum-retraction" && r.query == "verdict.e2_compounding")
        .unwrap();
    target.outcome = TranscriptOutcome::Answered(ErratumAnswer::RetractedAbstain {
        erratum_status: LEGACY_DEFER_ERRATUM_STATUS.into(),
        retracted_ids: vec!["run-r13".into(), "run-audit-e2".into()],
    });
    assert!(validate_transcript(&suite, &unsorted).is_err());

    // /home/ path leak in adapter metadata
    let mut leak = valid.clone();
    leak.adapter.backend_revision = "/home/user/mneme".into();
    assert!(validate_transcript(&suite, &leak).is_err());

    // Zero bound rejected
    let mut zero_bound = valid.clone();
    zero_bound.adapter.bounds.max_time_ms = 0;
    assert!(validate_transcript(&suite, &zero_bound).is_err());
}
