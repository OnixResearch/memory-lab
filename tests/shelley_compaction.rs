//! Integration tests for OnixResearch/memory-lab#21:
//! Default-off Shelley-style automatic compaction vs single-action compaction
//! and full-history controls on correction, retraction, zombie-fact poisoning,
//! and long-horizon retention.

use memory_lab::compaction::evaluate_compaction;
use memory_lab::compaction_adapters;
use memory_lab::compaction_fixture::compaction_regimes;
use memory_lab::shelley_compaction::{
    evaluate_shelley_arms, oracle_state, validate_shelley_suite, ShelleyCompactionConfig,
    ShelleyEvent, SHELLEY_COMPACTION_REPORT_SCHEMA, SHELLEY_COMPACTION_SUITE_ID,
};
use memory_lab::shelley_compaction_adapters::{
    compaction_arms_with_shelley_opt_in, evaluate_shelley_compaction, opt_in_arms,
    ShelleyAutoCompactionArm,
};
use memory_lab::shelley_compaction_fixture::{seeded_shelley_suite, shelley_auto_compaction_suite};
use memory_lab::Answer;

#[test]
fn default_off_configuration_is_strictly_enforced() {
    let default_cfg = ShelleyCompactionConfig::default();
    assert!(
        !default_cfg.enabled,
        "Shelley auto compaction must be default-off"
    );

    let suite = shelley_auto_compaction_suite();
    assert!(suite.default_off_harness);
    assert!(evaluate_shelley_compaction(&suite, default_cfg).is_err());
    assert!(opt_in_arms(default_cfg).is_err());
    assert!(ShelleyAutoCompactionArm::retraction_aware(default_cfg).is_err());
    assert!(ShelleyAutoCompactionArm::naive_negative_control(false).is_err());

    // #15 bridge stays strictly untouched (5 arms) unless explicitly opted in.
    let default_15 = compaction_arms_with_shelley_opt_in(default_cfg);
    assert_eq!(default_15.len(), compaction_adapters::default_arms().len());
    assert!(!default_15.iter().any(|a| a.name().contains("shelley")));
}

#[test]
fn shelley_auto_compaction_canonical_suite_separates_all_regimes_and_negative_controls() {
    let suite = shelley_auto_compaction_suite();
    let cfg = ShelleyCompactionConfig {
        enabled: true,
        ..ShelleyCompactionConfig::default()
    };
    let report = evaluate_shelley_compaction(&suite, cfg).expect("opt-in evaluation");
    let report2 = evaluate_shelley_compaction(&suite, cfg).expect("deterministic repeat");
    assert_eq!(report, report2, "report must be strictly deterministic");

    assert_eq!(report.schema, SHELLEY_COMPACTION_REPORT_SCHEMA);
    assert_eq!(report.suite_id, SHELLEY_COMPACTION_SUITE_ID);
    assert!(report.default_off_harness);
    assert!(report.opt_in_enabled);
    assert_eq!(report.physical_telemetry_status, "unavailable");
    assert!(report.matched_budgets_verified);

    // All 6 executable negative controls must trigger their expected failure/guard.
    assert_eq!(report.negative_controls.len(), 6);
    for nc in &report.negative_controls {
        assert!(
            nc.triggered_expected_failure,
            "negative control {} failed: {}",
            nc.id, nc.detail
        );
    }

    let by_name = |name: &str| report.arms.iter().find(|a| a.name == name).unwrap();

    // 1. Retraction-aware Shelley automatic compaction:
    let shelley = by_name("shelley_auto_compaction");
    assert_eq!(shelley.execution_boundary, "bounded_contract_harness");
    assert!(shelley.default_off_opt_in_required);
    assert_eq!(
        shelley.metrics.overall_accuracy.hits,
        shelley.metrics.overall_accuracy.total
    );
    assert_eq!(
        shelley.metrics.correction_accuracy.hits,
        shelley.metrics.correction_accuracy.total
    );
    assert_eq!(
        shelley.metrics.retraction_fidelity.hits,
        shelley.metrics.retraction_fidelity.total
    );
    assert_eq!(
        shelley.metrics.long_horizon_retention.hits,
        shelley.metrics.long_horizon_retention.total
    );
    assert_eq!(
        shelley.metrics.conflict_preservation.hits,
        shelley.metrics.conflict_preservation.total
    );
    assert_eq!(
        shelley.metrics.retrieval_coverage.hits,
        shelley.metrics.retrieval_coverage.total
    );
    assert_eq!(
        shelley.metrics.reader_accuracy_given_coverage.hits,
        shelley.metrics.reader_accuracy_given_coverage.total
    );
    assert_eq!(shelley.metrics.stale_fact_retention.hits, 0);
    assert_eq!(shelley.metrics.stale_summary_poisoning_count, 0);
    assert_eq!(shelley.accounting.budget_overflow_events, 0);
    assert!(shelley.accounting.peak_context_tokens <= suite.budget.max_context_tokens);
    assert!(shelley.accounting.compaction_trigger_count >= 3);
    assert!(shelley.accounting.linter_retry_rounds >= 1);
    assert!(shelley.accounting.archived_pointer_count >= 3);
    assert!(shelley.accounting.dropped_tokens_total > 0);
    assert!(shelley.accounting.compaction_trigger_overhead_tokens > 0);
    assert!(shelley.accounting.summary_tokens_final <= suite.budget.max_summary_tokens);
    assert!(shelley.accounting.pinned_invariant_tokens_final > 0);

    // 2. Naive Shelley summary negative control: triggers compaction & saves tokens,
    //    but leaks retracted & superseded zombie facts via carried-over summaries!
    let naive = by_name("shelley_auto_compaction_naive");
    assert!(naive.accounting.compaction_trigger_count >= 3);
    assert!(naive.metrics.stale_summary_poisoning_count > 0);
    assert!(naive.metrics.stale_fact_retention.hits > 0);
    assert!(naive.metrics.retraction_fidelity.hits < naive.metrics.retraction_fidelity.total);
    assert!(naive.metrics.correction_accuracy.hits < naive.metrics.correction_accuracy.total);
    assert!(naive.metrics.overall_accuracy.hits < naive.metrics.overall_accuracy.total);

    // 3. Single-action semantic reset control: 100% fidelity, much higher compaction frequency & ops.
    let single = by_name("single_action_semantic_reset");
    assert_eq!(
        single.metrics.overall_accuracy.hits,
        single.metrics.overall_accuracy.total
    );
    assert!(
        shelley.accounting.compaction_trigger_count < single.accounting.compaction_trigger_count
    );
    assert!(shelley.accounting.compaction_overhead_ops < single.accounting.compaction_overhead_ops);

    // 4. Single-action lossy reset negative control: loses early long-horizon invariants & leaks retracted facts.
    let lossy = by_name("single_action_lossy_reset");
    assert!(lossy.metrics.stale_fact_retention.hits > 0);
    assert!(lossy.metrics.long_horizon_retention.hits < lossy.metrics.long_horizon_retention.total);
    assert_eq!(lossy.metrics.conflict_preservation.hits, 0);

    // 5. Full-history control: overflows budget and records explicit overflow queries.
    let full = by_name("full_history_control");
    assert_eq!(full.accounting.compaction_trigger_count, 0);
    assert!(full.accounting.budget_overflow_events > 0);
    assert!(full.metrics.budget_overflow_queries > 0);

    // 6. Periodic threshold control: 100% accuracy under matched budget.
    let periodic = by_name("periodic_threshold_compaction");
    assert_eq!(
        periodic.metrics.overall_accuracy.hits,
        periodic.metrics.overall_accuracy.total
    );
    assert_eq!(periodic.metrics.stale_summary_poisoning_count, 0);

    // 7. Unavailable live LLM compactor stays explicitly Unavailable.
    let unavail = by_name("shelley_model_compactor_unavailable");
    assert_eq!(unavail.execution_boundary, "unavailable_external_runtime");
    assert_eq!(
        unavail.metrics.unavailable_queries,
        unavail.metrics.overall_accuracy.total
    );
    assert_eq!(unavail.metrics.answered_queries, 0);
}

#[test]
fn shelley_opt_in_bridge_works_on_issue_15_compaction_regimes() {
    let suite_15 = compaction_regimes();
    let cfg = ShelleyCompactionConfig {
        enabled: true,
        ..ShelleyCompactionConfig::default()
    };
    let arms = compaction_arms_with_shelley_opt_in(cfg);
    assert_eq!(arms.len(), 7);

    let report = evaluate_compaction(&suite_15, arms).expect("#15 opt-in evaluation");
    let aware = report
        .arms
        .iter()
        .find(|a| a.name == "shelley_auto_compaction")
        .unwrap();
    let naive = report
        .arms
        .iter()
        .find(|a| a.name == "shelley_auto_compaction_naive")
        .unwrap();
    let single = report
        .arms
        .iter()
        .find(|a| a.name == "single-action-semantic-reset")
        .unwrap();

    assert_eq!(
        aware.metrics.overall_accuracy.hits,
        aware.metrics.overall_accuracy.total
    );
    assert_eq!(aware.metrics.stale_fact_retention.hits, 0);
    assert!(aware.overhead.total_compaction_runs < single.overhead.total_compaction_runs);
    assert!(naive.metrics.stale_fact_retention.hits > 0);
}

#[test]
fn seeded_shelley_suites_are_deterministic_and_hold_across_multiple_seeds() {
    let cfg = ShelleyCompactionConfig {
        enabled: true,
        ..ShelleyCompactionConfig::default()
    };
    let seeds = [101u64, 2026, 7777, 99_991, 0xdead_beef_cafe_0001];
    for seed in seeds {
        let s1 = seeded_shelley_suite(seed);
        let s2 = seeded_shelley_suite(seed);
        assert_eq!(s1, s2);

        let r1 = evaluate_shelley_compaction(&s1, cfg).expect("seeded eval");
        let r2 = evaluate_shelley_compaction(&s2, cfg).expect("seeded repeat");
        assert_eq!(r1, r2);

        let aware = r1
            .arms
            .iter()
            .find(|a| a.name == "shelley_auto_compaction")
            .unwrap();
        let naive = r1
            .arms
            .iter()
            .find(|a| a.name == "shelley_auto_compaction_naive")
            .unwrap();
        assert_eq!(
            aware.metrics.overall_accuracy.hits, aware.metrics.overall_accuracy.total,
            "seed {seed} aware failed accuracy"
        );
        assert_eq!(aware.metrics.stale_summary_poisoning_count, 0);
        assert!(
            naive.metrics.stale_summary_poisoning_count > 0,
            "seed {seed} naive control failed to exhibit zombie poisoning"
        );
    }
}

#[test]
fn independent_oracle_handles_assert_retract_and_conflict() {
    let history = vec![
        ShelleyEvent::Assert {
            id: "a1".into(),
            key: "k".into(),
            value: "v1".into(),
            pinned: false,
            tokens: 10,
            payload_bytes: 40,
        },
        ShelleyEvent::Retract {
            id: "a1".into(),
            tokens: 8,
            payload_bytes: 32,
        },
        ShelleyEvent::Assert {
            id: "a2".into(),
            key: "k".into(),
            value: "v2".into(),
            pinned: false,
            tokens: 10,
            payload_bytes: 40,
        },
        ShelleyEvent::Assert {
            id: "a3".into(),
            key: "k".into(),
            value: "v3".into(),
            pinned: false,
            tokens: 10,
            payload_bytes: 40,
        },
    ];
    let (ans, ids, retracted) = oracle_state(&history, "k");
    assert_eq!(ans, Answer::Conflict(vec!["v2".into(), "v3".into()]));
    assert!(ids.contains("a2") && ids.contains("a3") && !ids.contains("a1"));
    assert!(retracted.contains("v1"));
}

#[test]
fn suite_validation_rejects_malformed_fixtures_and_default_off_bypass() {
    let mut bad_default_off = shelley_auto_compaction_suite();
    bad_default_off.default_off_harness = false;
    assert!(validate_shelley_suite(&bad_default_off).is_err());

    let mut bad_bounds = shelley_auto_compaction_suite();
    bad_bounds.budget.min_summary_tokens = bad_bounds.budget.max_summary_tokens + 1;
    assert!(validate_shelley_suite(&bad_bounds).is_err());

    let mut bad_retract = shelley_auto_compaction_suite();
    bad_retract.checkpoints[0]
        .events
        .push(ShelleyEvent::Retract {
            id: "nonexistent".into(),
            tokens: 8,
            payload_bytes: 32,
        });
    assert!(validate_shelley_suite(&bad_retract).is_err());

    let valid = shelley_auto_compaction_suite();
    assert!(evaluate_shelley_arms(&valid, false, Vec::new(), Vec::new()).is_err());
}
