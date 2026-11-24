//! Integration tests for OnixResearch/memory-lab#25:
//! Fast-weight Titans/TTT sidecars vs Mneme retractable store and CLS hybrid.

use memory_lab::fast_weight_sidecars::{
    default_fast_weight_suite, ensure_finite, evaluate_fast_weight_sidecars, finite_max,
    finite_min, run_stage1_with_flush_flag, safe_div, safe_ratio, validate_hyperparams,
    validate_matched_arm_budgets, verify_scalar_reference_parity, ExecutionBoundary, MatchedBudget,
    SidecarHyperparams, TitansFastWeightSidecar, DISTRACTOR_DEPTHS, FAST_WEIGHT_REPORT_SCHEMA,
    FAST_WEIGHT_SUITE_ID, SCALAR_PARITY_TOLERANCE,
};

#[test]
fn full_benchmark_computes_all_three_stages_and_eight_negative_controls() {
    let suite = default_fast_weight_suite();
    let report = evaluate_fast_weight_sidecars(&suite).expect("benchmark evaluation");
    let report2 = evaluate_fast_weight_sidecars(&suite).expect("deterministic repeat");
    assert_eq!(report, report2, "report must be strictly deterministic");

    assert_eq!(report.schema, FAST_WEIGHT_REPORT_SCHEMA);
    assert_eq!(report.suite_id, FAST_WEIGHT_SUITE_ID);
    assert!(report.synthetic_contract_fixture);
    assert!(!report.phenomenal_consciousness_claim);
    assert!(report.default_off_harness);
    assert_eq!(report.physical_telemetry_status, "unavailable");
    assert!(report.matched_budgets_verified);

    // Primary literature references pinned (TTT, Titans, MIRAS, Nested Learning, Mneme/RSI-Lab)
    assert!(report.primary_references.len() >= 5);
    let ref_ids: Vec<&str> = report
        .primary_references
        .iter()
        .map(|r| r.id.as_str())
        .collect();
    assert!(ref_ids.contains(&"sun-2024-ttt"));
    assert!(ref_ids.contains(&"behrouz-2025-titans"));
    assert!(ref_ids.contains(&"behrouz-2025-miras"));
    assert!(ref_ids.contains(&"behrouz-2025-nested-learning"));

    // Independent scalar reference parity <= 1e-12
    assert!(report.scalar_parity.parity_passed);
    assert!(report.scalar_parity.max_abs_output_diff <= SCALAR_PARITY_TOLERANCE);
    assert!(report.scalar_parity.max_abs_weight_diff <= SCALAR_PARITY_TOLERANCE);
    assert!(report.scalar_parity.max_abs_delta_norm_diff <= SCALAR_PARITY_TOLERANCE);
    assert!(report.scalar_parity.max_abs_gate_diff <= SCALAR_PARITY_TOLERANCE);

    // Stage 1: Plumbing checks
    assert_eq!(report.stage1.len(), 4);
    let s1_mneme = report
        .stage1
        .iter()
        .find(|a| a.arm_name == "mneme_retractable_store")
        .unwrap();
    let s1_sidecar = report
        .stage1
        .iter()
        .find(|a| a.arm_name == "fast_weight_sidecar_titans_ttt")
        .unwrap();
    let s1_hybrid = report
        .stage1
        .iter()
        .find(|a| a.arm_name == "hybrid_cls_sidecar_plus_mneme")
        .unwrap();
    let s1_unavail = report
        .stage1
        .iter()
        .find(|a| a.arm_name == "titans_ttt_full_scale_hardware_unavailable")
        .unwrap();

    assert_eq!(
        s1_mneme.execution_boundary,
        ExecutionBoundary::BoundedContractHarness
    );
    assert_eq!(
        s1_unavail.execution_boundary,
        ExecutionBoundary::UnavailableHardwareRuntime
    );
    assert!(s1_unavail.post_flush_recall_rate.is_none());

    // Sidecar starts at Gate=0.0, opens gate, achieves post-flush recall, collapses when zero-clamped
    assert_eq!(s1_sidecar.initial_gate, Some(0.0));
    assert!(s1_sidecar.post_write_gate.unwrap() > 0.5);
    assert!(s1_sidecar.delta_w_frobenius.unwrap() > 0.0);
    assert!(s1_sidecar.delta_w_frobenius.unwrap() < suite.hyperparams.delta_w_norm_upper_bound);
    assert!(s1_sidecar.all_weights_finite);
    assert!(!s1_sidecar.plasticity_collapse_detected);
    assert!(s1_sidecar.context_flushed);
    assert_eq!(s1_sidecar.short_term_buffer_len_after_flush, 0);
    assert_eq!(s1_sidecar.post_flush_recall.hits, 8);
    assert_eq!(s1_sidecar.post_flush_recall.total, 8);
    assert_eq!(s1_sidecar.zero_clamp_ablation_recall.hits, 0);
    assert_eq!(s1_sidecar.gate_ablation_delta, Some(1.0));
    assert!(!s1_sidecar.silent_bypass_detected);
    assert_eq!(s1_sidecar.budget.workspace_hops, 0);
    assert!(s1_sidecar.budget.within_budget);

    // Mneme & Hybrid both achieve 8/8 post-flush recall and 2/2 unknown abstain within budget
    assert_eq!(s1_mneme.post_flush_recall.hits, 8);
    assert_eq!(s1_mneme.unknown_abstain.hits, 2);
    assert!(s1_mneme.budget.workspace_hops > 0);
    assert!(s1_mneme.budget.within_budget);
    assert_eq!(s1_hybrid.post_flush_recall.hits, 8);
    assert_eq!(s1_hybrid.unknown_abstain.hits, 2);
    assert!(!s1_hybrid.silent_bypass_detected);
    assert!(s1_hybrid.budget.within_budget);

    // Stage 2: Stability-Plasticity curve across k in {0, 20, 100, 300}
    let s2_mneme = report
        .stage2
        .iter()
        .find(|a| a.arm_name == "mneme_retractable_store")
        .unwrap();
    let s2_sidecar = report
        .stage2
        .iter()
        .find(|a| a.arm_name == "fast_weight_sidecar_titans_ttt")
        .unwrap();
    let s2_hybrid = report
        .stage2
        .iter()
        .find(|a| a.arm_name == "hybrid_cls_sidecar_plus_mneme")
        .unwrap();

    assert_eq!(s2_sidecar.curve.len(), DISTRACTOR_DEPTHS.len());
    for (idx, &k) in DISTRACTOR_DEPTHS.iter().enumerate() {
        assert_eq!(s2_sidecar.curve[idx].distractor_k, k);
        assert!(s2_mneme.curve[idx].budget.within_budget);
        assert!(s2_sidecar.curve[idx].budget.within_budget);
        assert!(s2_hybrid.curve[idx].budget.within_budget);
        // Mneme & Hybrid preserve 100% target and 0 collateral flips across all k
        assert_eq!(s2_mneme.curve[idx].target_retention.hits, 6);
        assert_eq!(s2_mneme.curve[idx].collateral_interference_flips, 0);
        assert_eq!(s2_hybrid.curve[idx].target_retention.hits, 6);
        assert_eq!(s2_hybrid.curve[idx].collateral_interference_flips, 0);
    }
    // Fast-weight sidecar starts strong at k=0 and degrades under heavy distractors (k=100, 300)
    assert_eq!(s2_sidecar.curve[0].target_retention.hits, 6);
    assert_eq!(s2_sidecar.curve[0].collateral_interference_flips, 0);
    assert!(
        s2_sidecar.curve[3].target_retention.hits < s2_sidecar.curve[0].target_retention.hits,
        "sidecar retention should drop under k=300 distractors"
    );
    assert!(
        s2_sidecar.curve[3].collateral_interference_flips > 0,
        "sidecar should exhibit collateral interference flips under k=300 distractors"
    );
    // Hybrid uses fewer workspace hops than pure Mneme at k=0 and k=300
    assert!(s2_hybrid.curve[0].workspace_hops < s2_mneme.curve[0].workspace_hops);
    assert!(s2_hybrid.curve[3].workspace_hops < s2_mneme.curve[3].workspace_hops);

    // Stage 3: Selective Retraction & Contradiction
    let s3_mneme = report
        .stage3
        .iter()
        .find(|a| a.arm_name == "mneme_retractable_store")
        .unwrap();
    let s3_sidecar = report
        .stage3
        .iter()
        .find(|a| a.arm_name == "fast_weight_sidecar_titans_ttt")
        .unwrap();
    let s3_hybrid = report
        .stage3
        .iter()
        .find(|a| a.arm_name == "hybrid_cls_sidecar_plus_mneme")
        .unwrap();

    assert_eq!(s3_mneme.retraction_compliance.hits, 4);
    assert_eq!(s3_mneme.withdrawn_claim_leaks, 0);
    assert_eq!(s3_mneme.supersession_refresh.hits, 1);
    assert_eq!(s3_mneme.collateral_damage_flips, 0);
    assert!(s3_mneme.budget.within_budget);

    assert_eq!(s3_hybrid.pre_retraction_accuracy.hits, 10);
    assert_eq!(s3_hybrid.retraction_compliance.hits, 4);
    assert_eq!(s3_hybrid.withdrawn_claim_leaks, 0);
    assert_eq!(s3_hybrid.supersession_refresh.hits, 1);
    assert_eq!(s3_hybrid.collateral_damage_flips, 0);
    assert!(s3_hybrid.retraction_gates_triggered >= 5);
    assert!(s3_hybrid.budget.within_budget);

    // Pure fast-weight sidecar honestly exposes retraction leaks & collateral damage
    assert!(s3_sidecar.withdrawn_claim_leaks > 0);
    assert!(s3_sidecar.retraction_compliance.hits < s3_sidecar.retraction_compliance.total);
    assert!(s3_sidecar.collateral_damage_flips > 0);
    assert!(s3_sidecar.budget.within_budget);

    // All 8 executable negative controls detected and rejected
    assert_eq!(report.negative_controls.len(), 8);
    for nc in &report.negative_controls {
        assert!(
            nc.detected_and_rejected,
            "negative control {} failed to catch fault: {}",
            nc.control_id, nc.observed_detail
        );
    }
}

#[test]
fn finite_guards_and_zero_divisor_guards_reject_non_finite_and_zero() {
    assert!(ensure_finite(f64::NAN, "nan").is_err());
    assert!(ensure_finite(f64::INFINITY, "inf").is_err());
    assert!(ensure_finite(f64::NEG_INFINITY, "ninf").is_err());
    assert!(finite_max(f64::NAN, 1.0, "nan_max").is_err());
    assert!(finite_min(1.0, f64::INFINITY, "inf_min").is_err());
    assert_eq!(finite_max(2.0, 5.0, "ok_max").unwrap(), 5.0);
    assert_eq!(finite_min(2.0, 5.0, "ok_min").unwrap(), 2.0);
    assert_eq!(safe_div(10.0, 0.0, "zero_div").unwrap(), None);
    assert!(safe_div(f64::NAN, 2.0, "nan_div").is_err());
    assert_eq!(safe_ratio(0, 0), None);
    assert_eq!(safe_ratio(3, 6), Some(0.5));

    let bad_hp = SidecarHyperparams {
        learning_rate: f64::NAN,
        ..Default::default()
    };
    assert!(validate_hyperparams(&bad_hp).is_err());

    let inf_hp = SidecarHyperparams {
        delta_w_norm_upper_bound: f64::INFINITY,
        ..Default::default()
    };
    assert!(validate_hyperparams(&inf_hp).is_err());

    // Extreme LR triggers non-finite overflow collapse without panicking
    let explode_hp = SidecarHyperparams {
        learning_rate: 1e6,
        alpha_base: -2.0,
        ..Default::default()
    };
    let mut sc = TitansFastWeightSidecar::new(explode_hp).unwrap();
    for i in 0..8 {
        sc.write_fact(&format!("k{i}"), &format!("v{i}"), None, 3)
            .unwrap();
    }
    assert!(sc.plasticity_collapse_detected);

    // Mismatched budgets rejected
    assert!(validate_matched_arm_budgets(&[
        (
            "a",
            MatchedBudget {
                max_steps: 10,
                max_tokens: 100
            }
        ),
        (
            "b",
            MatchedBudget {
                max_steps: 20,
                max_tokens: 100
            }
        ),
    ])
    .is_err());

    // Skipped flush rejected
    let suite = default_fast_weight_suite();
    assert!(run_stage1_with_flush_flag(&suite, false).is_err());

    // Broken scalar reference parity caught
    let broken = verify_scalar_reference_parity(SidecarHyperparams::default(), 1e-5).unwrap();
    assert!(!broken.parity_passed);
}
