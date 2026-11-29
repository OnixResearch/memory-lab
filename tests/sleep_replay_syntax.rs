use memory_lab::erratum::ErratumAnswer;
use memory_lab::sleep_replay_syntax::{
    count_replay_parens, default_sleep_replay_syntax_suite, eval_replay_program,
    evaluate_sleep_replay_syntax, parse_replay_program, serialize_replay_program, ReplaySyntaxMode,
    SleepReplaySyntaxConfig,
};

#[test]
fn sleep_replay_syntax_benchmark_is_strictly_default_off() {
    let suite = default_sleep_replay_syntax_suite();
    let cfg = SleepReplaySyntaxConfig::default();
    assert!(!cfg.enabled);
    let err = evaluate_sleep_replay_syntax(&suite, cfg).expect_err("must fail when disabled");
    assert!(err.contains("default-off"));
}

#[test]
fn precedence_aware_natural_replay_preserves_100pct_semantics_with_lower_distortion() {
    let suite = default_sleep_replay_syntax_suite();
    let report = evaluate_sleep_replay_syntax(&suite, SleepReplaySyntaxConfig { enabled: true })
        .expect("enabled evaluation succeeds");
    assert_eq!(
        report.overall_verdict,
        "pass_natural_syntax_and_zero_bleed_cls"
    );
    assert_eq!(report.physical_telemetry_status, "unavailable");

    let nat = report
        .syntax_arms
        .iter()
        .find(|a| a.mode == ReplaySyntaxMode::PrecedenceAwareNatural)
        .unwrap();
    let full = report
        .syntax_arms
        .iter()
        .find(|a| a.mode == ReplaySyntaxMode::FullyParenthesizedAst)
        .unwrap();
    let stripped = report
        .syntax_arms
        .iter()
        .find(|a| a.mode == ReplaySyntaxMode::NaiveParenStripperControl)
        .unwrap();

    assert_eq!(nat.cases_preserved, nat.cases_total);
    assert_eq!(nat.vectors_passed, nat.vectors_total);
    assert_eq!(full.cases_preserved, full.cases_total);
    assert!(
        nat.total_parens < full.total_parens,
        "natural syntax must strictly reduce parens ({} vs {})",
        nat.total_parens,
        full.total_parens
    );
    assert!(
        nat.total_tokens < full.total_tokens,
        "natural syntax must strictly reduce lexical tokens ({} vs {})",
        nat.total_tokens,
        full.total_tokens
    );
    assert!(
        nat.total_bytes < full.total_bytes,
        "natural syntax must strictly reduce byte length ({} vs {})",
        nat.total_bytes,
        full.total_bytes
    );
    assert!(
        stripped.cases_preserved < stripped.cases_total,
        "naive paren stripper negative control must fail precedence/associativity traps"
    );
}

#[test]
fn precedence_aware_serializer_handles_integer_division_and_subtraction_traps() {
    let cases = [
        ("return a - (b - c)", vec!["a", "b", "c"], vec![10, 7, 2], 5),
        ("return a - b - c", vec!["a", "b", "c"], vec![10, 7, 2], 1),
        ("return (a + b) * c", vec!["a", "b", "c"], vec![3, 4, 5], 35),
        (
            "return a * (b / c)",
            vec!["a", "b", "c"],
            vec![15, 7, 10],
            0,
        ),
        ("return a * b / c", vec!["a", "b", "c"], vec![15, 7, 10], 10),
        (
            "return a / (b * c)",
            vec!["a", "b", "c"],
            vec![100, 5, 4],
            5,
        ),
    ];
    for (src, params, args, want) in cases {
        let p: Vec<String> = params.iter().map(|s| (*s).to_string()).collect();
        let ast = parse_replay_program(src).unwrap();
        let nat = serialize_replay_program(&ast, ReplaySyntaxMode::PrecedenceAwareNatural);
        let full = serialize_replay_program(&ast, ReplaySyntaxMode::FullyParenthesizedAst);
        assert!(count_replay_parens(&nat) < count_replay_parens(&full));
        let reparsed = parse_replay_program(&nat).unwrap();
        assert_eq!(eval_replay_program(&reparsed, &p, &args).unwrap(), want);
    }
}

#[test]
fn rsi_vault_00_40_cls_fixtures_verify_transitive_retraction_and_zero_collateral_bleed() {
    let suite = default_sleep_replay_syntax_suite();
    let report = evaluate_sleep_replay_syntax(&suite, SleepReplaySyntaxConfig { enabled: true })
        .expect("enabled evaluation succeeds");

    let lineage_arm = report
        .vault_cls_report
        .arms
        .iter()
        .find(|a| a.name == "lineage-retraction-supersession")
        .unwrap();
    assert_eq!(
        lineage_arm.metrics.accuracy.hits, lineage_arm.metrics.accuracy.total,
        "lineage-retraction-supersession must score 100% on real rsi-lab Vault 00..40 CLS suite"
    );

    let lineage_sum = report
        .cls_collateral_summaries
        .iter()
        .find(|s| s.arm_name == "lineage-retraction-supersession")
        .unwrap();
    assert_eq!(lineage_sum.collateral_bleed_count, 0);
    assert_eq!(lineage_sum.stale_verdict_leakage_hits, 0);
    assert_eq!(lineage_sum.retracted_resurrection_hits, 0);
    assert!(lineage_sum.transitive_retraction_total > 0);
    assert_eq!(
        lineage_sum.transitive_retraction_hits,
        lineage_sum.transitive_retraction_total
    );
    assert!(lineage_sum.supersession_adoption_total > 0);
    assert_eq!(
        lineage_sum.supersession_adoption_hits,
        lineage_sum.supersession_adoption_total
    );

    // Check specific empirical retractions & supersessions in lineage-retraction-supersession observations.
    let find_obs = |cp: &str, q: &str| {
        lineage_arm
            .observations
            .iter()
            .find(|o| o.checkpoint == cp && o.query == q)
            .unwrap()
    };

    // Wave Z7 transitively retracts derived.z6_latent_beats_all_text at CP2.
    assert!(matches!(
        find_obs(
            "cp2-wave-z7-x5-retractions",
            "derived.z6_latent_beats_all_text"
        )
        .observed,
        ErratumAnswer::RetractedAbstain { .. }
    ));
    // Wave X5 transitively retracts 2-hop derived.single_family_dual_syntax_safe_to_promote at CP2.
    assert!(matches!(
        find_obs(
            "cp2-wave-z7-x5-retractions",
            "derived.single_family_dual_syntax_safe_to_promote"
        )
        .observed,
        ErratumAnswer::RetractedAbstain { .. }
    ));
    // Wave Y6-v3 cleanly supersedes Y6 norm/gate drift at CP3.
    assert!(matches!(
        find_obs(
            "cp3-wave-y6v3-z8-x6-supersessions",
            "claim.y6_modular_mixing_loses_specialist_a"
        )
        .observed,
        ErratumAnswer::Active { ref value, .. } if value.contains("superseded_by_wave_y6v3")
    ));
    // Wave E1 records formal Egglog blind zero-check ADVANCE_BLIND_LOCKBOX at CP4.
    assert!(matches!(
        find_obs(
            "cp4-wave-e1-egglog-formal-advance",
            "claim.e1_egglog_formal_blind_advance"
        )
        .observed,
        ErratumAnswer::Active { ref value, .. } if value.contains("24_of_24_proofs_0_fc")
    ));

    // Negative controls must catch naive-append-recency and direct-retraction-only failures.
    for ctrl in &report.negative_controls {
        assert!(
            ctrl.triggered_as_expected,
            "control `{}` did not trigger as expected: {}",
            ctrl.name, ctrl.detail
        );
    }
}
