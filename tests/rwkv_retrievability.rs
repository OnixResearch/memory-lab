//! Integration tests for OnixResearch/memory-lab#22:
//! Default-off RWKV-style retrievability/decay predictor vs deterministic
//! recency/LRU, frequency/LFU, and FSRS-style power-law baselines on
//! non-Markovian/bursty/multi-lapse calibration, retained-memory recall,
//! matched capacity budgets, and retraction-resurrection safety.

use std::collections::BTreeSet;

use memory_lab::rwkv_retrievability::{
    evaluate_rwkv_arms, oracle_state, validate_rwkv_suite, ReviewOutcome, RwkvEvent,
    RwkvRetrievabilityConfig, RWKV_RETRIEVABILITY_REPORT_SCHEMA, RWKV_RETRIEVABILITY_SUITE_ID,
};
use memory_lab::rwkv_retrievability_adapters::{
    default_calibrated_rwkv_weights, evaluate_rwkv_retrievability, opt_in_arms,
    RwkvRetrievabilityArm,
};
use memory_lab::rwkv_retrievability_fixture::{
    disjoint_training_split, rwkv_retrievability_suite, seeded_rwkv_suite, DEFAULT_TRAINING_SEED,
};
use memory_lab::Answer;

#[test]
fn default_off_configuration_is_strictly_enforced() {
    let default_cfg = RwkvRetrievabilityConfig::default();
    assert!(
        !default_cfg.enabled,
        "RWKV retrievability predictor must be default-off"
    );

    let suite = rwkv_retrievability_suite();
    assert!(suite.default_off_harness);
    assert!(evaluate_rwkv_retrievability(&suite, default_cfg).is_err());
    assert!(opt_in_arms(default_cfg).is_err());
    assert!(RwkvRetrievabilityArm::new(default_cfg).is_err());
    assert!(evaluate_rwkv_arms(&suite, false, Vec::new(), Vec::new()).is_err());
}

#[test]
fn disjoint_training_calibration_is_deterministic_and_improves_over_untrained() {
    let fit1 = default_calibrated_rwkv_weights().expect("calibrated fit 1");
    let fit2 = default_calibrated_rwkv_weights().expect("calibrated fit 2");
    assert_eq!(fit1, fit2, "calibration must be deterministic");
    assert!(
        fit1.calibrated_brier < fit1.untrained_brier,
        "calibrated Brier {} should improve over untrained {}",
        fit1.calibrated_brier,
        fit1.untrained_brier
    );
    assert!(
        fit1.calibrated_log_loss < fit1.untrained_log_loss,
        "calibrated log-loss {} should improve over untrained {}",
        fit1.calibrated_log_loss,
        fit1.untrained_log_loss
    );

    let split = disjoint_training_split(DEFAULT_TRAINING_SEED).expect("training split");
    let suite = rwkv_retrievability_suite();
    assert_ne!(split.training_seed, suite.seed);
    let train_ids: BTreeSet<&str> = split.sequences.iter().map(|s| s.item_id.as_str()).collect();
    for cp in &suite.checkpoints {
        for ev in &cp.events {
            if let RwkvEvent::Assert { id, .. } = ev {
                assert!(
                    !train_ids.contains(id.as_str()),
                    "evaluation ID {id} leaked into training split"
                );
            }
        }
    }
}

#[test]
fn rwkv_canonical_suite_separates_all_arms_and_negative_controls() {
    let suite = rwkv_retrievability_suite();
    let cfg = RwkvRetrievabilityConfig {
        enabled: true,
        ..RwkvRetrievabilityConfig::default()
    };
    let r1 = evaluate_rwkv_retrievability(&suite, cfg).expect("opt-in eval 1");
    let r2 = evaluate_rwkv_retrievability(&suite, cfg).expect("opt-in eval 2");
    assert_eq!(r1, r2, "report must be strictly deterministic");

    assert_eq!(r1.schema, RWKV_RETRIEVABILITY_REPORT_SCHEMA);
    assert_eq!(r1.suite_id, RWKV_RETRIEVABILITY_SUITE_ID);
    assert!(r1.default_off_harness);
    assert!(r1.opt_in_enabled);
    assert_eq!(r1.physical_telemetry_status, "unavailable");
    assert!(r1.matched_budgets_verified);

    // All 6 executable negative controls must trigger.
    assert_eq!(r1.negative_controls.len(), 6);
    for nc in &r1.negative_controls {
        assert!(
            nc.triggered_expected_failure,
            "negative control {} failed: {}",
            nc.id, nc.detail
        );
    }

    let by_name = |name: &str| r1.arms.iter().find(|a| a.name == name).unwrap();

    let rwkv = by_name("rwkv_retrievability_predictor");
    let fsrs = by_name("fsrs_power_law");
    let lru = by_name("recency_lru");
    let lfu = by_name("frequency_lfu");
    let untrained = by_name("rwkv_retrievability_untrained");
    let no_guard = by_name("rwkv_retrievability_no_retraction_guard");
    let unavail = by_name("rwkv_external_anki_checkpoint_unavailable");

    // 1. RWKV predictor obeys matched capacity budgets and achieves strong recall & retraction safety.
    assert_eq!(rwkv.execution_boundary, "bounded_contract_harness");
    assert!(rwkv.default_off_opt_in_required);
    assert!(rwkv.accounting.peak_retained_items <= suite.budget.max_retained_items);
    assert!(rwkv.accounting.peak_retained_bytes <= suite.budget.max_retained_bytes);
    assert_eq!(rwkv.accounting.budget_overflow_events, 0);
    assert_eq!(rwkv.recall.retraction_resurrection_count, 0);
    assert_eq!(
        rwkv.recall.retraction_fidelity.hits,
        rwkv.recall.retraction_fidelity.total
    );
    assert_eq!(
        rwkv.recall.spaced_long_horizon_retention.hits,
        rwkv.recall.spaced_long_horizon_retention.total
    );
    assert_eq!(
        rwkv.recall.overall_accuracy.hits,
        rwkv.recall.overall_accuracy.total
    );

    // 2. Calibration: RWKV outperforms LRU, LFU, and untrained RWKV, and is competitive with or better than FSRS.
    let rwkv_brier = rwkv.calibration.brier_score.unwrap();
    let fsrs_brier = fsrs.calibration.brier_score.unwrap();
    let lru_brier = lru.calibration.brier_score.unwrap();
    let lfu_brier = lfu.calibration.brier_score.unwrap();
    let untrained_brier = untrained.calibration.brier_score.unwrap();
    assert!(
        rwkv_brier < lru_brier && rwkv_brier < lfu_brier && rwkv_brier < untrained_brier,
        "expected rwkv brier {rwkv_brier} < lru {lru_brier}, lfu {lfu_brier}, untrained {untrained_brier}"
    );
    assert!(
        rwkv_brier <= fsrs_brier,
        "expected rwkv brier {rwkv_brier} <= fsrs {fsrs_brier}"
    );
    assert!(
        rwkv.calibration.log_loss.unwrap() <= fsrs.calibration.log_loss.unwrap(),
        "expected rwkv log_loss <= fsrs log_loss"
    );

    // 3. Retained recall: bursty distractors cause LRU and LFU to evict spaced invariants!
    assert!(
        rwkv.recall.spaced_long_horizon_retention.hits
            > lru.recall.spaced_long_horizon_retention.hits,
        "rwkv should retain more spaced invariants than recency_lru"
    );
    assert!(
        rwkv.recall.spaced_long_horizon_retention.hits
            > lfu.recall.spaced_long_horizon_retention.hits,
        "rwkv should retain more spaced invariants than frequency_lfu"
    );
    assert_eq!(lru.recall.retraction_resurrection_count, 0);
    assert_eq!(lfu.recall.retraction_resurrection_count, 0);
    assert_eq!(fsrs.recall.retraction_resurrection_count, 0);

    // 4. Honest compute/state accounting: RWKV uses more per-item state bytes and ops/decision.
    assert!(rwkv.accounting.per_item_state_bytes > fsrs.accounting.per_item_state_bytes);
    assert!(rwkv.accounting.per_item_state_bytes > lru.accounting.per_item_state_bytes);
    assert!(
        rwkv.accounting.eviction_ops_per_decision_milli
            > lru.accounting.eviction_ops_per_decision_milli
    );

    // 5. Negative control: bypassing retraction guard resurrects retracted high-retrievability items!
    assert!(
        no_guard.recall.retraction_resurrection_count > 0,
        "no_guard negative control must exhibit zombie retraction resurrection"
    );
    assert!(no_guard.recall.retraction_fidelity.hits < no_guard.recall.retraction_fidelity.total);

    // 6. Unavailable external Anki RWKV arm stays strictly Unavailable.
    assert_eq!(unavail.execution_boundary, "unavailable_external_runtime");
    assert_eq!(unavail.calibration.probe_count, 0);
    assert_eq!(
        unavail.recall.unavailable_queries,
        unavail.recall.overall_accuracy.total
    );
    assert_eq!(unavail.recall.answered_queries, 0);
}

#[test]
fn seeded_rwkv_suites_hold_across_multiple_seeds() {
    let cfg = RwkvRetrievabilityConfig {
        enabled: true,
        ..RwkvRetrievabilityConfig::default()
    };
    let seeds = [101u64, 2026, 7777, 99_991, 0xdead_beef_cafe_0022];
    for seed in seeds {
        let s1 = seeded_rwkv_suite(seed);
        let s2 = seeded_rwkv_suite(seed);
        assert_eq!(s1, s2);

        let r1 = evaluate_rwkv_retrievability(&s1, cfg).expect("seeded eval");
        let r2 = evaluate_rwkv_retrievability(&s2, cfg).expect("seeded repeat");
        assert_eq!(r1, r2);

        let rwkv = r1
            .arms
            .iter()
            .find(|a| a.name == "rwkv_retrievability_predictor")
            .unwrap();
        let lru = r1.arms.iter().find(|a| a.name == "recency_lru").unwrap();
        let lfu = r1.arms.iter().find(|a| a.name == "frequency_lfu").unwrap();
        let no_guard = r1
            .arms
            .iter()
            .find(|a| a.name == "rwkv_retrievability_no_retraction_guard")
            .unwrap();

        assert_eq!(rwkv.recall.retraction_resurrection_count, 0);
        assert_eq!(
            rwkv.recall.overall_accuracy.hits, rwkv.recall.overall_accuracy.total,
            "seed {seed} rwkv failed overall recall"
        );
        assert!(
            rwkv.calibration.brier_score.unwrap() < lru.calibration.brier_score.unwrap(),
            "seed {seed} rwkv should beat lru calibration"
        );
        assert!(
            rwkv.calibration.brier_score.unwrap() < lfu.calibration.brier_score.unwrap(),
            "seed {seed} rwkv should beat lfu calibration"
        );
        assert!(
            no_guard.recall.retraction_resurrection_count > 0,
            "seed {seed} no_guard failed to resurrect retracted item"
        );
    }
}

#[test]
fn independent_oracle_and_validation_reject_invalid_fixtures() {
    let history = vec![
        RwkvEvent::Assert {
            tick: 0,
            id: "a1".into(),
            key: "k".into(),
            value: "v1".into(),
            payload_bytes: 32,
        },
        RwkvEvent::Review {
            tick: 4,
            id: "a1".into(),
            outcome: ReviewOutcome::Hit,
        },
        RwkvEvent::Retract {
            tick: 8,
            id: "a1".into(),
        },
        RwkvEvent::Assert {
            tick: 10,
            id: "a2".into(),
            key: "k".into(),
            value: "v2".into(),
            payload_bytes: 32,
        },
        RwkvEvent::Assert {
            tick: 12,
            id: "a3".into(),
            key: "k".into(),
            value: "v3".into(),
            payload_bytes: 32,
        },
    ];
    let (ans, ids, retracted) = oracle_state(&history, "k");
    assert_eq!(ans, Answer::Conflict(vec!["v2".into(), "v3".into()]));
    assert!(ids.contains("a2") && ids.contains("a3") && !ids.contains("a1"));
    assert!(retracted.contains("v1"));

    let mut bad_default_off = rwkv_retrievability_suite();
    bad_default_off.default_off_harness = false;
    assert!(validate_rwkv_suite(&bad_default_off).is_err());

    let mut bad_seed = rwkv_retrievability_suite();
    bad_seed.seed = bad_seed.training_seed;
    assert!(validate_rwkv_suite(&bad_seed).is_err());

    let mut non_monotonic = rwkv_retrievability_suite();
    non_monotonic.checkpoints[1]
        .events
        .push(RwkvEvent::Compact { tick: 0 });
    assert!(validate_rwkv_suite(&non_monotonic).is_err());
}
