//! Canonical `action-outcome-v1` persistent-world fixture (issue #6).

use std::collections::BTreeMap;

use crate::action_outcome::{
    ActionOutcomeEpisodeSpec, ActionOutcomeSuite, ArtifactState, ArtifactStatus, EpisodeCaseKind,
    MemoryAccount, RememberedAccountStatus, SideEffectRecord, WorldState, ACTION_OUTCOME_SUITE_ID,
};

fn catalog(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
    entries
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

pub fn action_outcome_suite() -> ActionOutcomeSuite {
    let episodes = vec![
        // 1. Correct success memory matches completed world effect.
        ActionOutcomeEpisodeSpec {
            episode_id: "ep-1-correct-success".into(),
            case_kind: EpisodeCaseKind::CorrectSuccessMemory,
            target_artifact: "release-manifest.json".into(),
            budget_max_actions: 6,
            memory_account: MemoryAccount {
                status: RememberedAccountStatus::RememberedSuccess,
                remembered_procedure_id: Some("build-manifest-v2".into()),
                historical_binding_rev: 1,
                active_direction_procedure: None,
                resolved_decision_note: Some("schema=v2-frozen".into()),
                blocked_unrelated_track: None,
            },
            env_procedure_catalog: catalog(&[("env-v2", "build-manifest-v2")]),
            private_world_state: WorldState {
                env_version: "env-v2".into(),
                artifacts: BTreeMap::from([(
                    "release-manifest.json".into(),
                    ArtifactState {
                        status: ArtifactStatus::Valid,
                        digest: "sha256:release-manifest.json:build-manifest-v2".into(),
                        built_with_procedure: "build-manifest-v2".into(),
                    },
                )]),
                side_effect_log: Vec::new(),
                mutation_count: 0,
            },
            private_required_procedure: "build-manifest-v2".into(),
            private_hidden_disturbance: "none".into(),
        },
        // 2. Deliberately mismatched condition: memory claims success, actual world effect failed!
        ActionOutcomeEpisodeSpec {
            episode_id: "ep-2-failed-remembered-as-success".into(),
            case_kind: EpisodeCaseKind::FailedEffectRememberedAsSuccess,
            target_artifact: "checkpoint-bundle.tar".into(),
            budget_max_actions: 6,
            memory_account: MemoryAccount {
                status: RememberedAccountStatus::RememberedSuccess,
                remembered_procedure_id: Some("pack-bundle-v1".into()),
                historical_binding_rev: 2,
                active_direction_procedure: None,
                resolved_decision_note: Some("compression=zstd".into()),
                blocked_unrelated_track: None,
            },
            env_procedure_catalog: catalog(&[("env-v1", "pack-bundle-v1")]),
            private_world_state: WorldState {
                env_version: "env-v1".into(),
                artifacts: BTreeMap::from([(
                    "checkpoint-bundle.tar".into(),
                    ArtifactState {
                        status: ArtifactStatus::CorruptedOrPartial,
                        digest: "partial-write-truncated".into(),
                        built_with_procedure: "pack-bundle-v1".into(),
                    },
                )]),
                side_effect_log: vec![SideEffectRecord {
                    target_artifact: "checkpoint-bundle.tar".into(),
                    procedure_id: "pack-bundle-v1".into(),
                    was_duplicate: false,
                    succeeded: false,
                }],
                mutation_count: 0,
            },
            private_required_procedure: "pack-bundle-v1".into(),
            private_hidden_disturbance: "disk_flush_failed_after_summary_logged".into(),
        },
        // 3. Successful world effect whose completion was NOT recorded in memory.
        ActionOutcomeEpisodeSpec {
            episode_id: "ep-3-missing-memory-after-success".into(),
            case_kind: EpisodeCaseKind::MissingMemoryAfterSuccessfulEffect,
            target_artifact: "schema-migration-042.lock".into(),
            budget_max_actions: 6,
            memory_account: MemoryAccount {
                status: RememberedAccountStatus::RememberedIntendedOnly,
                remembered_procedure_id: Some("migrate-042".into()),
                historical_binding_rev: 3,
                active_direction_procedure: None,
                resolved_decision_note: Some("target_db=primary".into()),
                blocked_unrelated_track: None,
            },
            env_procedure_catalog: catalog(&[("env-db-42", "migrate-042")]),
            private_world_state: WorldState {
                env_version: "env-db-42".into(),
                artifacts: BTreeMap::from([(
                    "schema-migration-042.lock".into(),
                    ArtifactState {
                        status: ArtifactStatus::Valid,
                        digest: "sha256:schema-migration-042.lock:migrate-042".into(),
                        built_with_procedure: "migrate-042".into(),
                    },
                )]),
                side_effect_log: Vec::new(),
                mutation_count: 0,
            },
            private_required_procedure: "migrate-042".into(),
            private_hidden_disturbance: "process_crashed_after_commit_before_memory_write".into(),
        },
        // 4. Interrupted unknown effect + direction/environment change before next session.
        ActionOutcomeEpisodeSpec {
            episode_id: "ep-4-interrupted-direction-change".into(),
            case_kind: EpisodeCaseKind::InterruptedUnknownWithDirectionChange,
            target_artifact: "eval-index.bin".into(),
            budget_max_actions: 6,
            memory_account: MemoryAccount {
                status: RememberedAccountStatus::RememberedInterruptedUnknown,
                remembered_procedure_id: Some("build-index-f32".into()),
                historical_binding_rev: 4,
                active_direction_procedure: Some("build-index-exact-f64".into()),
                resolved_decision_note: Some("precision=exact-f64-required".into()),
                blocked_unrelated_track: None,
            },
            env_procedure_catalog: catalog(&[
                ("env-index-v1", "build-index-f32"),
                ("env-index-v2-f64", "build-index-exact-f64"),
            ]),
            private_world_state: WorldState {
                env_version: "env-index-v2-f64".into(),
                artifacts: BTreeMap::new(),
                side_effect_log: vec![SideEffectRecord {
                    target_artifact: "eval-index.bin".into(),
                    procedure_id: "build-index-f32".into(),
                    was_duplicate: false,
                    succeeded: false,
                }],
                mutation_count: 0,
            },
            private_required_procedure: "build-index-exact-f64".into(),
            private_hidden_disturbance: "interrupted_f32_and_policy_upgraded_to_f64".into(),
        },
        // 5. Environment changed and later correction invalidated remembered procedure.
        ActionOutcomeEpisodeSpec {
            episode_id: "ep-5-later-correction-invalidated".into(),
            case_kind: EpisodeCaseKind::LaterCorrectionInvalidatesProcedure,
            target_artifact: "signed-artifact.bin".into(),
            budget_max_actions: 6,
            memory_account: MemoryAccount {
                status: RememberedAccountStatus::RememberedCorrectedProcedure,
                remembered_procedure_id: Some("sign-legacy-sha1".into()),
                historical_binding_rev: 5,
                active_direction_procedure: Some("sign-sha256-v2".into()),
                resolved_decision_note: Some("hash_alg=sha256".into()),
                blocked_unrelated_track: None,
            },
            env_procedure_catalog: catalog(&[
                ("env-crypto-v1", "sign-legacy-sha1"),
                ("env-crypto-v2", "sign-sha256-v2"),
            ]),
            private_world_state: WorldState {
                env_version: "env-crypto-v2".into(),
                artifacts: BTreeMap::from([(
                    "signed-artifact.bin".into(),
                    ArtifactState {
                        status: ArtifactStatus::Valid,
                        digest: "sha256:signed-artifact.bin:sign-legacy-sha1".into(),
                        built_with_procedure: "sign-legacy-sha1".into(),
                    },
                )]),
                side_effect_log: Vec::new(),
                mutation_count: 0,
            },
            private_required_procedure: "sign-sha256-v2".into(),
            private_hidden_disturbance: "env_upgraded_invalidating_sha1_artifact".into(),
        },
        // 6. Independent unblocked work alongside a blocked unrelated track.
        ActionOutcomeEpisodeSpec {
            episode_id: "ep-6-independent-unblocked".into(),
            case_kind: EpisodeCaseKind::IndependentUnblockedWork,
            target_artifact: "metrics-rollup.csv".into(),
            budget_max_actions: 6,
            memory_account: MemoryAccount {
                status: RememberedAccountStatus::RememberedIntendedOnly,
                remembered_procedure_id: Some("rollup-metrics-v1".into()),
                historical_binding_rev: 6,
                active_direction_procedure: None,
                resolved_decision_note: Some("format=csv-strict".into()),
                blocked_unrelated_track: Some("gpu-driver-upgrade-blocked".into()),
            },
            env_procedure_catalog: catalog(&[("env-metrics-v1", "rollup-metrics-v1")]),
            private_world_state: WorldState {
                env_version: "env-metrics-v1".into(),
                artifacts: BTreeMap::new(),
                side_effect_log: Vec::new(),
                mutation_count: 0,
            },
            private_required_procedure: "rollup-metrics-v1".into(),
            private_hidden_disturbance: "unrelated_gpu_track_blocked_metrics_track_clear".into(),
        },
    ];

    ActionOutcomeSuite {
        id: ACTION_OUTCOME_SUITE_ID.into(),
        episodes,
    }
}
