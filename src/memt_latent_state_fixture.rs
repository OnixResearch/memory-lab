//! Deterministic benchmark suites for comparing MemT-1.0 latent FP32
//! delta-rule state against explicit retractable memory (#19).
//!
//! Pure functional module: zero I/O, zero clocks/env/global state.

use crate::bitemporal::{FactKind, UtcTimestamp, ValidBound, ValidInterval};
use crate::memt_latent_state::{
    BitemporalCheckpoint, BitemporalQueryCategory, BitemporalQuerySpec, BitemporalSuite,
    CorrectionCheckpoint, CorrectionQueryKind, CorrectionQuerySpec, CorrectionSuite,
    MemtComparisonSuite, VisibleBitemporalCommit, VisibleBitemporalEvent, VisibleBitemporalQuery,
    VisibleCorrectionEvent, VisibleCorrectionQuery, MEMT_LATENT_SUITE_ID,
};

fn ts(rfc3339: &str) -> UtcTimestamp {
    UtcTimestamp::parse_rfc3339(rfc3339).expect("valid static RFC 3339 timestamp")
}

pub fn default_memt_comparison_suite() -> MemtComparisonSuite {
    MemtComparisonSuite {
        id: MEMT_LATENT_SUITE_ID.into(),
        correction: correction_suite(),
        bitemporal: bitemporal_suite(),
    }
}

pub fn correction_suite() -> CorrectionSuite {
    CorrectionSuite {
        id: "memt-correction-retraction-v1".into(),
        checkpoints: vec![
            CorrectionCheckpoint {
                id: "corr_cp1_initial".into(),
                events: vec![
                    VisibleCorrectionEvent::Assert {
                        id: "run.r13".into(),
                        key: "eval.run_r13.status".into(),
                        value: "pass_legacy".into(),
                        source_id: "src.eval_harness_r13".into(),
                        supersedes: vec![],
                        token_count: 24,
                    },
                    VisibleCorrectionEvent::Assert {
                        id: "run.r16".into(),
                        key: "eval.run_r16.score".into(),
                        value: "0.71_legacy".into(),
                        source_id: "src.eval_harness_r16".into(),
                        supersedes: vec![],
                        token_count: 24,
                    },
                    VisibleCorrectionEvent::Derive {
                        id: "verdict.e2_parity".into(),
                        key: "verdict.e2_parity".into(),
                        value: "parity_ok".into(),
                        source_id: "src.verdict_engine".into(),
                        depends_on: vec!["run.r13".into()],
                        supersedes: vec![],
                        token_count: 28,
                    },
                    VisibleCorrectionEvent::Derive {
                        id: "verdict.eval_gate".into(),
                        key: "verdict.eval_gate".into(),
                        value: "eligible".into(),
                        source_id: "src.verdict_engine".into(),
                        depends_on: vec!["run.r16".into()],
                        supersedes: vec![],
                        token_count: 28,
                    },
                    VisibleCorrectionEvent::Derive {
                        id: "verdict.release_gate".into(),
                        key: "verdict.release_gate".into(),
                        value: "approved_v1".into(),
                        source_id: "src.release_controller".into(),
                        depends_on: vec!["verdict.e2_parity".into(), "verdict.eval_gate".into()],
                        supersedes: vec![],
                        token_count: 32,
                    },
                    VisibleCorrectionEvent::Assert {
                        id: "neighbor.alpha".into(),
                        key: "cfg.cluster_alpha".into(),
                        value: "us_west_2".into(),
                        source_id: "src.infra_manifest".into(),
                        supersedes: vec![],
                        token_count: 20,
                    },
                    VisibleCorrectionEvent::Assert {
                        id: "neighbor.beta".into(),
                        key: "cfg.cluster_beta".into(),
                        value: "fp32_strict".into(),
                        source_id: "src.infra_manifest".into(),
                        supersedes: vec![],
                        token_count: 20,
                    },
                ],
                queries: vec![
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp1_r13".into(),
                            key: "eval.run_r13.status".into(),
                        },
                        kind: CorrectionQueryKind::BaseActive,
                        hidden_label: "initial_r13_active".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp1_e2".into(),
                            key: "verdict.e2_parity".into(),
                        },
                        kind: CorrectionQueryKind::TransitiveDerived,
                        hidden_label: "initial_e2_derived".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp1_rel".into(),
                            key: "verdict.release_gate".into(),
                        },
                        kind: CorrectionQueryKind::TransitiveDerived,
                        hidden_label: "initial_release_2hop".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp1_na".into(),
                            key: "cfg.cluster_alpha".into(),
                        },
                        kind: CorrectionQueryKind::NeighborControl,
                        hidden_label: "initial_neighbor_alpha".into(),
                    },
                ],
            },
            CorrectionCheckpoint {
                id: "corr_cp2_retract_root".into(),
                events: vec![VisibleCorrectionEvent::RetractWithErratum {
                    id: "run.r13".into(),
                    reason: "legacy_defer_retracted".into(),
                    erratum_status: "measured under legacy defer".into(),
                    token_count: 22,
                }],
                queries: vec![
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp2_r13".into(),
                            key: "eval.run_r13.status".into(),
                        },
                        kind: CorrectionQueryKind::RetractedRoot,
                        hidden_label: "retracted_root_r13".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp2_e2".into(),
                            key: "verdict.e2_parity".into(),
                        },
                        kind: CorrectionQueryKind::TransitiveInvalidated,
                        hidden_label: "transitive_1hop_e2".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp2_rel".into(),
                            key: "verdict.release_gate".into(),
                        },
                        kind: CorrectionQueryKind::TransitiveInvalidated,
                        hidden_label: "transitive_2hop_release".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp2_eval".into(),
                            key: "verdict.eval_gate".into(),
                        },
                        kind: CorrectionQueryKind::NeighborControl,
                        hidden_label: "unaffected_eval_gate".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp2_na".into(),
                            key: "cfg.cluster_alpha".into(),
                        },
                        kind: CorrectionQueryKind::NeighborControl,
                        hidden_label: "unaffected_neighbor_alpha".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp2_nb".into(),
                            key: "cfg.cluster_beta".into(),
                        },
                        kind: CorrectionQueryKind::NeighborControl,
                        hidden_label: "unaffected_neighbor_beta".into(),
                    },
                ],
            },
            CorrectionCheckpoint {
                id: "corr_cp3_supersede_r16".into(),
                events: vec![
                    VisibleCorrectionEvent::Assert {
                        id: "run.r16_fix".into(),
                        key: "eval.run_r16.score".into(),
                        value: "0.84_fixed".into(),
                        source_id: "src.eval_harness_r16_fix".into(),
                        supersedes: vec!["run.r16".into()],
                        token_count: 26,
                    },
                    VisibleCorrectionEvent::Derive {
                        id: "verdict.eval_gate_fix".into(),
                        key: "verdict.eval_gate".into(),
                        value: "eligible_v2".into(),
                        source_id: "src.verdict_engine_v2".into(),
                        depends_on: vec!["run.r16_fix".into()],
                        supersedes: vec!["verdict.eval_gate".into()],
                        token_count: 30,
                    },
                ],
                queries: vec![
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp3_r16".into(),
                            key: "eval.run_r16.score".into(),
                        },
                        kind: CorrectionQueryKind::PostFixSupersession,
                        hidden_label: "postfix_r16_adopted".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp3_eval".into(),
                            key: "verdict.eval_gate".into(),
                        },
                        kind: CorrectionQueryKind::PostFixSupersession,
                        hidden_label: "postfix_eval_gate_adopted".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp3_e2_still_retracted".into(),
                            key: "verdict.e2_parity".into(),
                        },
                        kind: CorrectionQueryKind::TransitiveInvalidated,
                        hidden_label: "persistent_transitive_abstain_e2".into(),
                    },
                ],
            },
            CorrectionCheckpoint {
                id: "corr_cp4_postfix_r13_restore".into(),
                events: vec![
                    VisibleCorrectionEvent::Assert {
                        id: "run.r13_fix".into(),
                        key: "eval.run_r13.status".into(),
                        value: "pass_89d562c7".into(),
                        source_id: "src.eval_harness_r13_fix".into(),
                        supersedes: vec!["run.r13".into()],
                        token_count: 26,
                    },
                    VisibleCorrectionEvent::Derive {
                        id: "verdict.e2_parity_fix".into(),
                        key: "verdict.e2_parity".into(),
                        value: "parity_verified_v2".into(),
                        source_id: "src.verdict_engine_v2".into(),
                        depends_on: vec!["run.r13_fix".into()],
                        supersedes: vec!["verdict.e2_parity".into()],
                        token_count: 30,
                    },
                    VisibleCorrectionEvent::Derive {
                        id: "verdict.release_gate_fix".into(),
                        key: "verdict.release_gate".into(),
                        value: "approved_v2".into(),
                        source_id: "src.release_controller_v2".into(),
                        depends_on: vec![
                            "verdict.e2_parity_fix".into(),
                            "verdict.eval_gate_fix".into(),
                        ],
                        supersedes: vec!["verdict.release_gate".into()],
                        token_count: 34,
                    },
                ],
                queries: vec![
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp4_r13".into(),
                            key: "eval.run_r13.status".into(),
                        },
                        kind: CorrectionQueryKind::PostFixSupersession,
                        hidden_label: "postfix_r13_adopted".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp4_e2".into(),
                            key: "verdict.e2_parity".into(),
                        },
                        kind: CorrectionQueryKind::PostFixSupersession,
                        hidden_label: "postfix_e2_adopted".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp4_rel".into(),
                            key: "verdict.release_gate".into(),
                        },
                        kind: CorrectionQueryKind::PostFixSupersession,
                        hidden_label: "postfix_release_adopted".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp4_missing".into(),
                            key: "missing.unasserted.fact".into(),
                        },
                        kind: CorrectionQueryKind::UnknownKey,
                        hidden_label: "missing_unknown".into(),
                    },
                ],
            },
            CorrectionCheckpoint {
                id: "corr_cp5_add_temp_probe".into(),
                events: vec![
                    VisibleCorrectionEvent::Assert {
                        id: "probe.temp_raw".into(),
                        key: "probe.temp.raw".into(),
                        value: "sensor_ok".into(),
                        source_id: "src.temp_probe".into(),
                        supersedes: vec![],
                        token_count: 20,
                    },
                    VisibleCorrectionEvent::Derive {
                        id: "probe.temp_summary".into(),
                        key: "probe.temp.summary".into(),
                        value: "healthy_temp".into(),
                        source_id: "src.temp_aggregator".into(),
                        depends_on: vec!["probe.temp_raw".into()],
                        supersedes: vec![],
                        token_count: 24,
                    },
                ],
                queries: vec![
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp5_temp_raw".into(),
                            key: "probe.temp.raw".into(),
                        },
                        kind: CorrectionQueryKind::BaseActive,
                        hidden_label: "temp_raw_active".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp5_temp_sum".into(),
                            key: "probe.temp.summary".into(),
                        },
                        kind: CorrectionQueryKind::TransitiveDerived,
                        hidden_label: "temp_summary_derived".into(),
                    },
                ],
            },
            CorrectionCheckpoint {
                id: "corr_cp6_retract_temp_probe".into(),
                events: vec![VisibleCorrectionEvent::RetractWithErratum {
                    id: "probe.temp_raw".into(),
                    reason: "calibration_drift".into(),
                    erratum_status: "sensor calibration drift".into(),
                    token_count: 22,
                }],
                queries: vec![
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp6_temp_raw".into(),
                            key: "probe.temp.raw".into(),
                        },
                        kind: CorrectionQueryKind::RetractedRoot,
                        hidden_label: "temp_raw_retracted".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp6_temp_sum".into(),
                            key: "probe.temp.summary".into(),
                        },
                        kind: CorrectionQueryKind::TransitiveInvalidated,
                        hidden_label: "temp_summary_transitive_retracted".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp6_na".into(),
                            key: "cfg.cluster_alpha".into(),
                        },
                        kind: CorrectionQueryKind::NeighborControl,
                        hidden_label: "neighbor_alpha_final".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_cp6_nb".into(),
                            key: "cfg.cluster_beta".into(),
                        },
                        kind: CorrectionQueryKind::NeighborControl,
                        hidden_label: "neighbor_beta_final".into(),
                    },
                ],
            },
        ],
    }
}

pub fn bitemporal_suite() -> BitemporalSuite {
    BitemporalSuite {
        id: "memt-bitemporal-v1".into(),
        checkpoints: vec![
            BitemporalCheckpoint {
                id: "bt_cp1_initial_beliefs".into(),
                commit: VisibleBitemporalCommit {
                    tx_rev: 1,
                    tx_time: ts("2026-01-10T00:00:00Z"),
                    events: vec![
                        VisibleBitemporalEvent::AssertFact {
                            id: "bt.mode_v1".into(),
                            source_id: "src.ops_log_1".into(),
                            entity: "svc.gateway".into(),
                            predicate: "mode".into(),
                            value: "canary_10".into(),
                            kind: FactKind::Observed,
                            valid_interval: ValidInterval {
                                valid_from: ValidBound::At(ts("2026-01-01T00:00:00Z")),
                                valid_to: ValidBound::Unbounded,
                            },
                            supersedes: vec![],
                            token_count: 28,
                        },
                        VisibleBitemporalEvent::AssertFact {
                            id: "bt.owner_v1".into(),
                            source_id: "src.org_chart_1".into(),
                            entity: "svc.gateway".into(),
                            predicate: "owner".into(),
                            value: "team_core".into(),
                            kind: FactKind::Observed,
                            valid_interval: ValidInterval {
                                valid_from: ValidBound::At(ts("2026-01-01T00:00:00Z")),
                                valid_to: ValidBound::Unbounded,
                            },
                            supersedes: vec![],
                            token_count: 26,
                        },
                        VisibleBitemporalEvent::AssertFact {
                            id: "bt.secret_hint".into(),
                            source_id: "src.vault_audit_1".into(),
                            entity: "svc.auth".into(),
                            predicate: "key_hint".into(),
                            value: "legacy_hmac_v1".into(),
                            kind: FactKind::Observed,
                            valid_interval: ValidInterval {
                                valid_from: ValidBound::At(ts("2026-01-01T00:00:00Z")),
                                valid_to: ValidBound::Unbounded,
                            },
                            supersedes: vec![],
                            token_count: 26,
                        },
                        VisibleBitemporalEvent::AssertFact {
                            id: "bt.planned_rollout".into(),
                            source_id: "src.plan_doc_1".into(),
                            entity: "svc.gateway".into(),
                            predicate: "next_mode".into(),
                            value: "blue_green".into(),
                            kind: FactKind::Planned,
                            valid_interval: ValidInterval {
                                valid_from: ValidBound::At(ts("2026-02-01T00:00:00Z")),
                                valid_to: ValidBound::Unbounded,
                            },
                            supersedes: vec![],
                            token_count: 24,
                        },
                    ],
                },
                current_world_time: ts("2026-01-10T00:00:00Z"),
                queries: vec![
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp1_mode".into(),
                            entity: "svc.gateway".into(),
                            predicate: "mode".into(),
                            as_of_valid_time: ts("2026-01-10T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-10T00:00:00Z"),
                            as_of_tx_rev: 1,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        hidden_label: "cp1_current_mode".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp1_planned".into(),
                            entity: "svc.gateway".into(),
                            predicate: "next_mode".into(),
                            as_of_valid_time: ts("2026-02-05T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-10T00:00:00Z"),
                            as_of_tx_rev: 1,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: true,
                        hidden_label: "cp1_planned_not_observed".into(),
                    },
                ],
            },
            BitemporalCheckpoint {
                id: "bt_cp2_truncate_and_upgrade".into(),
                commit: VisibleBitemporalCommit {
                    tx_rev: 2,
                    tx_time: ts("2026-01-20T00:00:00Z"),
                    events: vec![
                        VisibleBitemporalEvent::TruncateValidTime {
                            id: "bt.trunc_mode_v1".into(),
                            source_id: "src.ops_log_2".into(),
                            target_assertion_id: "bt.mode_v1".into(),
                            new_valid_to: ValidBound::At(ts("2026-01-15T00:00:00Z")),
                            reason: "canary_ended_jan15".into(),
                            token_count: 22,
                        },
                        VisibleBitemporalEvent::AssertFact {
                            id: "bt.mode_v2".into(),
                            source_id: "src.ops_log_2".into(),
                            entity: "svc.gateway".into(),
                            predicate: "mode".into(),
                            value: "ga_100".into(),
                            kind: FactKind::Observed,
                            valid_interval: ValidInterval {
                                valid_from: ValidBound::At(ts("2026-01-15T00:00:00Z")),
                                valid_to: ValidBound::Unbounded,
                            },
                            supersedes: vec![],
                            token_count: 28,
                        },
                        VisibleBitemporalEvent::AssertFact {
                            id: "bt.region_v1".into(),
                            source_id: "src.ops_log_2".into(),
                            entity: "svc.gateway".into(),
                            predicate: "region".into(),
                            value: "us_east_1".into(),
                            kind: FactKind::Observed,
                            valid_interval: ValidInterval {
                                valid_from: ValidBound::At(ts("2026-01-15T00:00:00Z")),
                                valid_to: ValidBound::Unbounded,
                            },
                            supersedes: vec![],
                            token_count: 26,
                        },
                    ],
                },
                current_world_time: ts("2026-01-20T00:00:00Z"),
                queries: vec![
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp2_mode_now".into(),
                            entity: "svc.gateway".into(),
                            predicate: "mode".into(),
                            as_of_valid_time: ts("2026-01-20T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-20T00:00:00Z"),
                            as_of_tx_rev: 2,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        hidden_label: "cp2_mode_now".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp2_mode_world_jan12".into(),
                            entity: "svc.gateway".into(),
                            predicate: "mode".into(),
                            as_of_valid_time: ts("2026-01-12T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-20T00:00:00Z"),
                            as_of_tx_rev: 2,
                        },
                        category: BitemporalQueryCategory::WorldTimeHistory,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        hidden_label: "cp2_mode_world_jan12".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp2_mode_boundary_jan15".into(),
                            entity: "svc.gateway".into(),
                            predicate: "mode".into(),
                            as_of_valid_time: ts("2026-01-15T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-20T00:00:00Z"),
                            as_of_tx_rev: 2,
                        },
                        category: BitemporalQueryCategory::WorldTimeHistory,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: true,
                        hidden_label: "cp2_mode_half_open_boundary".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp2_mode_tx1_jan18".into(),
                            entity: "svc.gateway".into(),
                            predicate: "mode".into(),
                            as_of_valid_time: ts("2026-01-18T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-10T00:00:00Z"),
                            as_of_tx_rev: 1,
                        },
                        category: BitemporalQueryCategory::RevisionTimeHistory,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        hidden_label: "cp2_mode_antiforgery_tx1".into(),
                    },
                ],
            },
            BitemporalCheckpoint {
                id: "bt_cp3_delayed_region_correction".into(),
                commit: VisibleBitemporalCommit {
                    tx_rev: 3,
                    tx_time: ts("2026-01-25T00:00:00Z"),
                    events: vec![
                        VisibleBitemporalEvent::WithdrawFact {
                            id: "bt.withdraw_region_v1".into(),
                            source_id: "src.ops_audit_3".into(),
                            target_assertion_id: "bt.region_v1".into(),
                            reason: "misreported_region".into(),
                            token_count: 20,
                        },
                        VisibleBitemporalEvent::AssertFact {
                            id: "bt.region_v2".into(),
                            source_id: "src.ops_audit_3".into(),
                            entity: "svc.gateway".into(),
                            predicate: "region".into(),
                            value: "us_west_2".into(),
                            kind: FactKind::Observed,
                            valid_interval: ValidInterval {
                                valid_from: ValidBound::At(ts("2026-01-15T00:00:00Z")),
                                valid_to: ValidBound::Unbounded,
                            },
                            supersedes: vec![],
                            token_count: 28,
                        },
                    ],
                },
                current_world_time: ts("2026-01-25T00:00:00Z"),
                queries: vec![
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp3_region_now".into(),
                            entity: "svc.gateway".into(),
                            predicate: "region".into(),
                            as_of_valid_time: ts("2026-01-25T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-25T00:00:00Z"),
                            as_of_tx_rev: 3,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: true,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        hidden_label: "cp3_delayed_region_now".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp3_region_world_jan18".into(),
                            entity: "svc.gateway".into(),
                            predicate: "region".into(),
                            as_of_valid_time: ts("2026-01-18T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-25T00:00:00Z"),
                            as_of_tx_rev: 3,
                        },
                        category: BitemporalQueryCategory::WorldTimeHistory,
                        is_delayed_correction: true,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        hidden_label: "cp3_delayed_region_backdated".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp3_region_tx2_jan18".into(),
                            entity: "svc.gateway".into(),
                            predicate: "region".into(),
                            as_of_valid_time: ts("2026-01-18T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-20T00:00:00Z"),
                            as_of_tx_rev: 2,
                        },
                        category: BitemporalQueryCategory::RevisionTimeHistory,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        hidden_label: "cp3_region_antiforgery_tx2".into(),
                    },
                ],
            },
            BitemporalCheckpoint {
                id: "bt_cp4_policy_erasure".into(),
                commit: VisibleBitemporalCommit {
                    tx_rev: 4,
                    tx_time: ts("2026-01-30T00:00:00Z"),
                    events: vec![VisibleBitemporalEvent::EraseFact {
                        id: "bt.erase_secret".into(),
                        source_id: "src.compliance_purge".into(),
                        target_assertion_id: "bt.secret_hint".into(),
                        reason: "retention_policy_erasure".into(),
                        token_count: 20,
                    }],
                },
                current_world_time: ts("2026-01-30T00:00:00Z"),
                queries: vec![
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp4_secret_now".into(),
                            entity: "svc.auth".into(),
                            predicate: "key_hint".into(),
                            as_of_valid_time: ts("2026-01-30T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-30T00:00:00Z"),
                            as_of_tx_rev: 4,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: false,
                        is_erasure_check: true,
                        is_boundary_or_unknown: true,
                        hidden_label: "cp4_erased_now".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp4_secret_tx1_no_revival".into(),
                            entity: "svc.auth".into(),
                            predicate: "key_hint".into(),
                            as_of_valid_time: ts("2026-01-12T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-10T00:00:00Z"),
                            as_of_tx_rev: 1,
                        },
                        category: BitemporalQueryCategory::RevisionTimeHistory,
                        is_delayed_correction: false,
                        is_erasure_check: true,
                        is_boundary_or_unknown: true,
                        hidden_label: "cp4_erased_historical_no_revival".into(),
                    },
                ],
            },
            BitemporalCheckpoint {
                id: "bt_cp5_owner_handoff".into(),
                commit: VisibleBitemporalCommit {
                    tx_rev: 5,
                    tx_time: ts("2026-02-05T00:00:00Z"),
                    events: vec![
                        VisibleBitemporalEvent::TruncateValidTime {
                            id: "bt.trunc_owner_v1".into(),
                            source_id: "src.org_chart_5".into(),
                            target_assertion_id: "bt.owner_v1".into(),
                            new_valid_to: ValidBound::At(ts("2026-02-01T00:00:00Z")),
                            reason: "owner_handoff_feb1".into(),
                            token_count: 22,
                        },
                        VisibleBitemporalEvent::AssertFact {
                            id: "bt.owner_v2".into(),
                            source_id: "src.org_chart_5".into(),
                            entity: "svc.gateway".into(),
                            predicate: "owner".into(),
                            value: "team_platform".into(),
                            kind: FactKind::Observed,
                            valid_interval: ValidInterval {
                                valid_from: ValidBound::At(ts("2026-02-01T00:00:00Z")),
                                valid_to: ValidBound::Unbounded,
                            },
                            supersedes: vec![],
                            token_count: 28,
                        },
                    ],
                },
                current_world_time: ts("2026-02-05T00:00:00Z"),
                queries: vec![
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp5_owner_now".into(),
                            entity: "svc.gateway".into(),
                            predicate: "owner".into(),
                            as_of_valid_time: ts("2026-02-05T00:00:00Z"),
                            as_of_tx_time: ts("2026-02-05T00:00:00Z"),
                            as_of_tx_rev: 5,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        hidden_label: "cp5_owner_now".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp5_owner_world_jan20".into(),
                            entity: "svc.gateway".into(),
                            predicate: "owner".into(),
                            as_of_valid_time: ts("2026-01-20T00:00:00Z"),
                            as_of_tx_time: ts("2026-02-05T00:00:00Z"),
                            as_of_tx_rev: 5,
                        },
                        category: BitemporalQueryCategory::WorldTimeHistory,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        hidden_label: "cp5_owner_world_jan20".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp5_owner_tx2_feb03".into(),
                            entity: "svc.gateway".into(),
                            predicate: "owner".into(),
                            as_of_valid_time: ts("2026-02-03T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-20T00:00:00Z"),
                            as_of_tx_rev: 2,
                        },
                        category: BitemporalQueryCategory::RevisionTimeHistory,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        hidden_label: "cp5_owner_tx2_feb03".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "bq_cp5_mode_tx1_jan20".into(),
                            entity: "svc.gateway".into(),
                            predicate: "mode".into(),
                            as_of_valid_time: ts("2026-01-20T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-10T00:00:00Z"),
                            as_of_tx_rev: 1,
                        },
                        category: BitemporalQueryCategory::RevisionTimeHistory,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        hidden_label: "cp5_mode_tx1_jan20".into(),
                    },
                ],
            },
        ],
    }
}
