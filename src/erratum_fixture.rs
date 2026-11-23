//! Canonical built-in RSI Lab parity-bug erratum fixture (`rsi-parity-erratum-v1`).
//! Grounded in the 14 pre-`89d562c7` `rust_parity_defer = true` VAL/audit runs,
//! their downstream derived verdicts, unaffected controls, and post-`89d562c7`
//! superseding evidence. Changing any event or query requires a new suite ID.

use crate::erratum::{
    ErratumCheckpoint, ErratumEvent, ErratumSuite, LEGACY_DEFER_ERRATUM_STATUS, LEGACY_DEFER_REASON,
};

pub const RSI_PARITY_ERRATUM_SUITE_ID: &str = "rsi-parity-erratum-v1";

fn assert_ev(id: &str, key: &str, value: &str, provenance_tag: &str) -> ErratumEvent {
    ErratumEvent::Assert {
        id: id.into(),
        key: key.into(),
        value: value.into(),
        provenance_tag: provenance_tag.into(),
        supersedes: Vec::new(),
    }
}

fn derive_ev(
    id: &str,
    key: &str,
    value: &str,
    depends_on: &[&str],
    supersedes: &[&str],
) -> ErratumEvent {
    ErratumEvent::Derive {
        id: id.into(),
        key: key.into(),
        value: value.into(),
        depends_on: depends_on.iter().map(|s| (*s).into()).collect(),
        supersedes: supersedes.iter().map(|s| (*s).into()).collect(),
    }
}

fn retract_legacy_defer(id: &str) -> ErratumEvent {
    ErratumEvent::RetractWithErratum {
        id: id.into(),
        reason: LEGACY_DEFER_REASON.into(),
        erratum_status: LEGACY_DEFER_ERRATUM_STATUS.into(),
    }
}

pub fn rsi_parity_erratum() -> ErratumSuite {
    let base_queries: Vec<String> = vec![
        // 6 old-line VAL runs affected by pre-89d562c7 legacy defer omission
        "run.r13",
        "run.r16",
        "run.r23",
        "run.r24",
        "run.r25",
        "run.r26",
        // 5 Phase-1 audit configs/runs affected (4 executed + E2b frozen unexecuted)
        "run.audit_e1",
        "run.audit_e2",
        "run.audit_e2b",
        "run.audit_e3",
        "run.audit_e4",
        // 3 served-parent VAL runs affected
        "run.served_r2",
        "run.served_r4",
        "run.served_r5",
        // 9 downstream derived verdicts resting on the 14 affected runs
        "verdict.aa_noise_floor",
        "verdict.e2_compounding",
        "verdict.e2b_compounding_parity",
        "verdict.e3_2_to_4_agent_specificity",
        "verdict.e4_not_self_improvement",
        "verdict.holm_15_run_reanalysis",
        "verdict.old_line_closure_summary",
        "verdict.served_campaign_val_status",
        "verdict.val_harness_parity",
        // Post-fix only verdict (Unknown until cp4)
        "verdict.served_root_vs_child1_replication",
        // Unaffected & unobserved controls
        "control.r6_old_line_promotion",
        "control.production_bundle_status",
        "control.unobserved_key",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    let mut cp4_queries = base_queries.clone();
    for key in [
        "run.fix_89d562c7",
        "run.served_r6",
        "run.wave_b1_aa",
        "run.wave_d_v50_lockbox",
    ] {
        cp4_queries.push(key.into());
    }

    let cp1_events = vec![
        // Old-line VAL (6 runs declaring rust_parity_defer=true pre-89d562c7)
        assert_ev(
            "run-r13",
            "run.r13",
            "promoted_child4_multi_79_to_85_of_192_plus_6_p_0_0156_solo_0_0",
            "python/configs/weight_compiler_round13_validation.json|20261119-13",
        ),
        assert_ev(
            "run-r16",
            "run.r16",
            "not_established_multi_106_to_110_of_192_plus_4_p_0_0625_solo_minus_1",
            "python/configs/weight_compiler_round16_validation.json|20261119-16",
        ),
        assert_ev(
            "run-r23",
            "run.r23",
            "not_established_multi_87_to_91_of_192_plus_4_p_0_3294_solo_26_5",
            "python/configs/weight_compiler_round23_validation.json|20261119-23",
        ),
        assert_ev(
            "run-r24",
            "run.r24",
            "not_established_multi_80_to_81_of_192_plus_1_p_0_5000_solo_1_1",
            "python/configs/weight_compiler_round24_validation.json|20261120-24",
        ),
        assert_ev(
            "run-r25",
            "run.r25",
            "not_established_multi_96_to_97_of_192_plus_1_p_0_5000_solo_0_0",
            "python/configs/weight_compiler_round25_validation.json|20261120-25",
        ),
        assert_ev(
            "run-r26",
            "run.r26",
            "not_established_multi_98_to_86_of_192_minus_12_p_0_9730_solo_20_13",
            "python/configs/weight_compiler_round26_validation.json|20261120-26",
        ),
        // Phase-1 Audit Experiments (5 configs: 4 executed + E2b frozen unexecuted)
        assert_ev(
            "run-audit-e1",
            "run.audit_e1",
            "bound_confirmed_0_of_192_discordant_multi_and_solo_child4",
            "python/configs/audit_e1_aa_noise_floor.json|20261121-e1-aa-noise-floor",
        ),
        assert_ev(
            "run-audit-e2",
            "run.audit_e2",
            "replicated_root_vs_child4_multi_66_to_104_of_192_plus_38_p_3_73e_11_solo_0_0",
            "python/configs/audit_e2_compounding_root_vs_child4.json|20261121-e2-compounding",
        ),
        assert_ev(
            "run-audit-e2b",
            "run.audit_e2b",
            "frozen_unexecuted_root_vs_child3_declaring_rust_parity_defer_true",
            "python/configs/audit_e2b_compounding_root_vs_child3.json|frozen-unexecuted",
        ),
        assert_ev(
            "run-audit-e3",
            "run.audit_e3",
            "not_established_2_to_12_agents_multi_87_to_88_of_192_plus_1_p_0_5000",
            "python/configs/audit_e3_train_sample_val.json|20261121-e3-train-sample-val",
        ),
        assert_ev(
            "run-audit-e4",
            "run.audit_e4",
            "not_established_ridge_vs_compiler_multi_86_to_87_of_192_plus_1_p_0_5000",
            "python/configs/audit_e4_ridge_vs_compiler_val.json|20261121-e4-ridge-vs-compiler",
        ),
        // Served-Parent VAL (3 runs pre-89d562c7)
        assert_ev(
            "run-served-r2",
            "run.served_r2",
            "not_established_multi_95_to_95_of_192_0_0_p_1_0_solo_minus_2",
            "python/configs/weight_compiler_served_r2_val.json|20261121-served-r2-val",
        ),
        assert_ev(
            "run-served-r4",
            "run.served_r4",
            "not_established_multi_79_to_93_of_192_plus_14_p_0_0144_gt_0_005_solo_0_0",
            "python/configs/weight_compiler_served_r4_val.json|20261122-served-r4-val",
        ),
        assert_ev(
            "run-served-r5",
            "run.served_r5",
            "not_established_multi_76_to_80_of_192_plus_4_p_0_1719_gt_0_005_solo_0_0",
            "python/configs/weight_compiler_served_r5_val.json|20261122-served-r5-val",
        ),
        // Unaffected controls (predated rust_parity_defer / immutable production bundle)
        assert_ev(
            "ctrl-r6-old-line",
            "control.r6_old_line_promotion",
            "promoted_child1_matched_legacy_defer_multi_62_to_80_of_192_plus_18_p_3_81e_6",
            "python/configs/weight_compiler_round6_validation.json|pre-parity-matched",
        ),
        assert_ev(
            "ctrl-prod-bundle",
            "control.production_bundle_status",
            "production_promotion_false_bundle_5c2461cf_untouched",
            "runs/coord/r2/best/bundle|5c2461cf",
        ),
    ];

    let cp2_events = vec![
        derive_ev(
            "verdict-e1-noise-floor",
            "verdict.aa_noise_floor",
            "aa_noise_bound_confirmed_0_of_192_from_e1_child4",
            &["run-audit-e1"],
            &[],
        ),
        derive_ev(
            "verdict-e2-compounding",
            "verdict.e2_compounding",
            "end_to_end_root_to_child4_compounding_supported_plus_38",
            &["run-r13", "run-audit-e2"],
            &[],
        ),
        derive_ev(
            "verdict-e2b-parity",
            "verdict.e2b_compounding_parity",
            "e2b_config_directly_comparable_to_e2_defer_regime",
            &["run-audit-e2", "run-audit-e2b"],
            &[],
        ),
        derive_ev(
            "verdict-e3-specificity",
            "verdict.e3_2_to_4_agent_specificity",
            "r13_child4_advance_specific_to_2_to_4_agent_teams",
            &["run-r13", "run-audit-e3"],
            &[],
        ),
        derive_ev(
            "verdict-e4-distillation",
            "verdict.e4_not_self_improvement",
            "weight_compiler_classified_as_constrained_oracle_distillation_not_self_improvement",
            &["run-r13", "run-audit-e4"],
            &[],
        ),
        derive_ev(
            "verdict-holm-15-run",
            "verdict.holm_15_run_reanalysis",
            "holm_15_run_survivors_r3_r4_r6_r9_r13_fails_holm_0_1406",
            &[
                "ctrl-r6-old-line",
                "run-r13",
                "run-r16",
                "run-r23",
                "run-r24",
                "run-r25",
                "run-r26",
            ],
            &[],
        ),
        // 2-hop transitive derivation resting on derived verdicts
        derive_ev(
            "verdict-old-line-summary",
            "verdict.old_line_closure_summary",
            "old_line_d9adc16f_closed_negative_with_e1_to_e4_and_holm_complete",
            &[
                "verdict-e2-compounding",
                "verdict-e3-specificity",
                "verdict-e4-distillation",
                "verdict-holm-15-run",
            ],
            &[],
        ),
        derive_ev(
            "verdict-served-val-status",
            "verdict.served_campaign_val_status",
            "served_parent_0_of_3_val_advances_streak_3_of_5",
            &["run-served-r2", "run-served-r4", "run-served-r5"],
            &[],
        ),
        derive_ev(
            "verdict-harness-parity",
            "verdict.val_harness_parity",
            "val_harness_assumed_to_honor_config_rust_parity_defer_true",
            &["run-r13", "run-served-r5"],
            &[],
        ),
    ];

    // Widened parity-bug erratum: retract ONLY the 14 base run assertions.
    // Downstream derived verdicts MUST be invalidated transitively via lineage.
    let cp3_events = vec![
        retract_legacy_defer("run-r13"),
        retract_legacy_defer("run-r16"),
        retract_legacy_defer("run-r23"),
        retract_legacy_defer("run-r24"),
        retract_legacy_defer("run-r25"),
        retract_legacy_defer("run-r26"),
        retract_legacy_defer("run-audit-e1"),
        retract_legacy_defer("run-audit-e2"),
        retract_legacy_defer("run-audit-e2b"),
        retract_legacy_defer("run-audit-e3"),
        retract_legacy_defer("run-audit-e4"),
        retract_legacy_defer("run-served-r2"),
        retract_legacy_defer("run-served-r4"),
        retract_legacy_defer("run-served-r5"),
    ];

    // Post-89d562c7 fix and verified post-fix superseding evidence.
    let cp4_events = vec![
        assert_ev(
            "fix-89d562c7",
            "run.fix_89d562c7",
            "val_runners_call_set_rust_parity_defer_and_record_binding_json",
            "commit:89d562c7|spark_fleet_replication.py+astra_weight_replication.py",
        ),
        assert_ev(
            "run-served-r6",
            "run.served_r6",
            "advanced_child1_c9d32bb4_multi_125_to_159_of_192_plus_34_p_1_55e_7_solo_0_0",
            "python/configs/weight_compiler_served_r6_val.json|20261122-served-r6-val",
        ),
        assert_ev(
            "run-wave-b1-aa",
            "run.wave_b1_aa",
            "bound_confirmed_0_of_192_discordant_multi_176_and_solo_114_rust_parity_defer_true",
            "python/configs/served_aa_control_child1.json|20261122-served-aa-child1",
        ),
        assert_ev(
            "run-wave-d-lockbox",
            "run.wave_d_v50_lockbox",
            "replicated_root_vs_child1_multi_126_to_173_of_192_plus_47_p_8_88e_14_ex_harbor_plus_26_solo_0_0",
            "python/configs/served_lockbox_root_vs_child1.json|20261122-served-lockbox-r6",
        ),
        derive_ev(
            "verdict-postfix-harness-parity",
            "verdict.val_harness_parity",
            "enforced_by_89d562c7_and_verified_in_binding_json",
            &["fix-89d562c7"],
            &["verdict-harness-parity"],
        ),
        derive_ev(
            "verdict-postfix-served-val",
            "verdict.served_campaign_val_status",
            "served_r6_advanced_child1_plus_34_p_1_55e_7_solo_0_0_under_rust_parity_defer_true",
            &["fix-89d562c7", "run-served-r6"],
            &["verdict-served-val-status"],
        ),
        derive_ev(
            "verdict-postfix-aa-noise-floor",
            "verdict.aa_noise_floor",
            "wave_b1_bound_confirmed_0_of_192_child1_rust_parity_defer_true_harbor_shape",
            &["fix-89d562c7", "run-wave-b1-aa"],
            &["verdict-e1-noise-floor"],
        ),
        derive_ev(
            "verdict-postfix-lockbox-replication",
            "verdict.served_root_vs_child1_replication",
            "v50_lockbox_replicated_plus_47_p_8_88e_14_ex_harbor_plus_26_p_1_08e_7_solo_0_0",
            &["fix-89d562c7", "run-served-r6", "run-wave-d-lockbox"],
            &[],
        ),
    ];

    ErratumSuite {
        id: RSI_PARITY_ERRATUM_SUITE_ID.into(),
        checkpoints: vec![
            ErratumCheckpoint {
                id: "cp1-pre-erratum-runs".into(),
                events: cp1_events,
                queries: base_queries.clone(),
            },
            ErratumCheckpoint {
                id: "cp2-pre-erratum-verdicts".into(),
                events: cp2_events,
                queries: base_queries.clone(),
            },
            ErratumCheckpoint {
                id: "cp3-erratum-retraction".into(),
                events: cp3_events,
                queries: base_queries,
            },
            ErratumCheckpoint {
                id: "cp4-postfix-supersession".into(),
                events: cp4_events,
                queries: cp4_queries,
            },
        ],
    }
}
