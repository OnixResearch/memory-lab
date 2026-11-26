//! Integration tests for OnixResearch/memory-lab#19:
//! Pinned MemT-1.0 latent FP32 delta-rule state vs explicit retractable memory.

use memory_lab::memt_latent_state::{
    evaluate_memt_latent_state, oracle_bitemporal_answer, oracle_correction_answer, safe_ratio,
    ArmQueryOutcome, BitemporalGold, CorrectionGold, ExecutionBoundary, MemtLatentStateConfig,
    ProvenanceCitation, SemanticAnswer, MEMT_HARNESS_HEAD_DIM, MEMT_HARNESS_NUM_HEADS,
    MEMT_HARNESS_RAW_FP32_BYTES, MEMT_HARNESS_STATE_FLOATS, MEMT_LATENT_REPORT_SCHEMA,
    MEMT_LATENT_SUITE_ID, MEMT_NANO_DYNAMIC_STATE_BYTES, MEMT_NANO_DYNAMIC_STATE_FLOATS,
    MEMT_PINNED_COMMIT, MEMT_SCALAR_PARITY_TOLERANCE, MEMT_UPSTREAM_REPO,
};
use memory_lab::memt_latent_state_adapters::{
    opt_in_arms, verify_memt_delta_engine, MemtAssociativeState,
};
use memory_lab::memt_latent_state_fixture::default_memt_comparison_suite;

#[test]
fn default_off_config_fails_closed() {
    let suite = default_memt_comparison_suite();
    let cfg = MemtLatentStateConfig::default();
    assert!(!cfg.enabled);
    assert!(evaluate_memt_latent_state(&suite, cfg).is_err());
    assert!(opt_in_arms(cfg).is_err());
}

#[test]
fn fp32_delta_engine_safetensors_and_commit_false_contract() {
    let ver = verify_memt_delta_engine().expect("engine verification");
    assert_eq!(ver.harness_num_heads, MEMT_HARNESS_NUM_HEADS);
    assert_eq!(ver.harness_head_dim, MEMT_HARNESS_HEAD_DIM);
    assert_eq!(ver.harness_state_floats, MEMT_HARNESS_STATE_FLOATS);
    assert_eq!(ver.harness_raw_fp32_bytes, MEMT_HARNESS_RAW_FP32_BYTES);
    assert!(ver.safetensors_frame_bytes > MEMT_HARNESS_RAW_FP32_BYTES);
    assert!(ver.scalar_parity_passed);
    assert!(ver.max_scalar_f32_diff <= MEMT_SCALAR_PARITY_TOLERANCE);
    assert!(ver.safetensors_roundtrip_bit_exact);
    assert!(ver.commit_false_bit_exact_immutable);

    // Corrupt header / truncated safetensors rejected cleanly.
    let s = MemtAssociativeState::default();
    let bytes = s.save_state_safetensors().expect("save_state");
    let mut bad = bytes.clone();
    bad[12] = b'!';
    assert!(MemtAssociativeState::create_session_from_safetensors(&bad).is_err());
    assert!(MemtAssociativeState::create_session_from_safetensors(&bytes[..32]).is_err());
}

#[test]
fn full_comparison_evaluates_all_arms_metrics_costs_and_negative_controls() {
    let suite = default_memt_comparison_suite();
    let cfg = MemtLatentStateConfig { enabled: true };
    let r1 = evaluate_memt_latent_state(&suite, cfg).expect("memt report");
    let r2 = evaluate_memt_latent_state(&suite, cfg).expect("deterministic repeat");
    assert_eq!(r1, r2);

    assert_eq!(r1.schema, MEMT_LATENT_REPORT_SCHEMA);
    assert_eq!(r1.suite_id, MEMT_LATENT_SUITE_ID);
    assert!(r1.default_off_harness);
    assert!(r1.opt_in_enabled);
    assert_eq!(r1.physical_telemetry_status, "unavailable");
    assert_eq!(r1.upstream_pin.repo, MEMT_UPSTREAM_REPO);
    assert_eq!(r1.upstream_pin.commit, MEMT_PINNED_COMMIT);
    assert_eq!(
        r1.upstream_pin.analytical_nano_state_floats,
        MEMT_NANO_DYNAMIC_STATE_FLOATS
    );
    assert_eq!(
        r1.upstream_pin.analytical_nano_state_bytes,
        MEMT_NANO_DYNAMIC_STATE_BYTES
    );
    assert!(r1.upstream_pin.non_gating_upstream_claims);
    assert_eq!(r1.arms.len(), 6);

    let find = |name: &str| {
        r1.arms
            .iter()
            .find(|a| a.metadata.name == name)
            .expect("arm present")
    };

    let inplace = find("memt_latent_inplace_no_rollback");
    let rollback = find("memt_latent_snapshot_rollback_replay");
    let hybrid = find("hybrid_memt_snapshot_plus_lineage");
    let active = find("active_records");
    let lineage = find("lineage_retraction_supersession");
    let unavail = find("memt_1_0_nano_gpu_unavailable");

    // Execution boundaries
    assert_eq!(
        inplace.metadata.execution_boundary,
        ExecutionBoundary::BoundedContractHarness
    );
    assert_eq!(
        rollback.metadata.execution_boundary,
        ExecutionBoundary::BoundedContractHarness
    );
    assert_eq!(
        unavail.metadata.execution_boundary,
        ExecutionBoundary::UnavailableExternalRuntime
    );
    assert!(unavail.correction_observations.iter().all(|o| matches!(
        o.observed,
        ArmQueryOutcome::UnavailableExternalRuntime { .. }
    )));

    // 1. In-place overwrite without rollback leaks retractions, transitive verdicts, and future revisions
    assert!(inplace.correction_metrics.stale_leakage.hits > 0);
    assert_eq!(inplace.correction_metrics.transitive_invalidation.hits, 0);
    assert!(inplace.bitemporal_metrics.future_leakage.hits > 0);
    assert!(inplace.correction_metrics.provenance_unsupported.hits > 0);
    assert_eq!(inplace.correction_metrics.provenance_exact.hits, 0);
    assert_eq!(inplace.correction_costs.safetensors_snapshots_saved, 0);
    assert_eq!(inplace.correction_costs.replay_rollbacks, 0);

    // 2. Snapshot-rollback replay eliminates stale/transitive/future leakage and handles erasure,
    //    at explicit .safetensors snapshot storage + replay token/delta-op cost, with Unsupported provenance
    assert_eq!(
        rollback.correction_metrics.accuracy.hits,
        rollback.correction_metrics.accuracy.total
    );
    assert_eq!(rollback.correction_metrics.stale_leakage.hits, 0);
    assert_eq!(
        rollback.correction_metrics.transitive_invalidation.hits,
        rollback.correction_metrics.transitive_invalidation.total
    );
    assert_eq!(
        rollback.bitemporal_metrics.overall_accuracy.hits,
        rollback.bitemporal_metrics.overall_accuracy.total
    );
    assert_eq!(rollback.bitemporal_metrics.future_leakage.hits, 0);
    assert_eq!(
        rollback.bitemporal_metrics.policy_erasure_compliance.hits,
        rollback.bitemporal_metrics.policy_erasure_compliance.total
    );
    assert!(rollback.correction_metrics.provenance_unsupported.hits > 0);
    assert_eq!(rollback.correction_metrics.provenance_exact.hits, 0);
    assert!(rollback.correction_costs.snapshot_storage_bytes > 0);
    assert!(rollback.correction_costs.replay_rollbacks > 0);
    assert!(rollback.correction_costs.replay_tokens_reencoded > 0);
    assert!(rollback.correction_costs.replay_delta_ops > 0);
    assert!(rollback.bitemporal_costs.snapshot_storage_bytes > 0);
    assert!(rollback.bitemporal_costs.replay_rollbacks > 0);
    assert!(rollback.bitemporal_costs.replay_tokens_reencoded > 0);
    assert!(rollback.bitemporal_costs.replay_delta_ops > 0);

    // 3. Hybrid pairs MemT snapshot with explicit lineage: full accuracy + Supported provenance + 0 replay rollbacks
    assert_eq!(
        hybrid.correction_metrics.accuracy.hits,
        hybrid.correction_metrics.accuracy.total
    );
    assert_eq!(
        hybrid.correction_metrics.provenance_exact.hits,
        hybrid.correction_metrics.provenance_exact.total
    );
    assert_eq!(hybrid.correction_costs.replay_rollbacks, 0);
    assert_eq!(
        hybrid.bitemporal_metrics.overall_accuracy.hits,
        hybrid.bitemporal_metrics.overall_accuracy.total
    );
    assert_eq!(hybrid.bitemporal_costs.replay_rollbacks, 0);

    // 4. active_records handles direct retraction & current valid-time, fails transitive invalidation & historical tx
    assert!(active.correction_metrics.stale_leakage.hits > 0);
    assert_eq!(active.correction_metrics.transitive_invalidation.hits, 0);
    assert!(active.bitemporal_metrics.unsupported_queries.hits > 0);
    assert_eq!(
        active.bitemporal_metrics.current_state.hits,
        active.bitemporal_metrics.current_state.total
    );
    assert_eq!(
        active.bitemporal_metrics.world_time_history.hits,
        active.bitemporal_metrics.world_time_history.total
    );

    // 5. lineage_retraction_supersession achieves 100% accuracy & exact provenance with 0 snapshot/replay cost
    assert_eq!(
        lineage.correction_metrics.accuracy.hits,
        lineage.correction_metrics.accuracy.total
    );
    assert_eq!(lineage.correction_metrics.stale_leakage.hits, 0);
    assert_eq!(
        lineage.correction_metrics.provenance_exact.hits,
        lineage.correction_metrics.provenance_exact.total
    );
    assert_eq!(
        lineage.bitemporal_metrics.overall_accuracy.hits,
        lineage.bitemporal_metrics.overall_accuracy.total
    );
    assert_eq!(lineage.bitemporal_metrics.future_leakage.hits, 0);
    assert_eq!(
        lineage.bitemporal_metrics.provenance_exact.hits,
        lineage.bitemporal_metrics.provenance_exact.total
    );
    assert_eq!(lineage.correction_costs.snapshot_storage_bytes, 0);
    assert_eq!(lineage.correction_costs.replay_delta_ops, 0);
    assert_eq!(lineage.bitemporal_costs.snapshot_storage_bytes, 0);
    assert_eq!(lineage.bitemporal_costs.replay_delta_ops, 0);

    // All 7 negative controls pass
    assert_eq!(r1.negative_controls.len(), 7);
    for nc in &r1.negative_controls {
        assert!(
            nc.detected_and_rejected,
            "negative control {} failed: {}",
            nc.control_id, nc.observed_detail
        );
    }

    // Zero denominator guard
    assert_eq!(safe_ratio(0, 0), None);
}

#[test]
fn oracles_are_independent_and_gold_blindness_holds() {
    let mut suite = default_memt_comparison_suite();
    let d_corr = suite.correction.visible_input_digest_sha256();
    let d_bt = suite.bitemporal.visible_input_digest_sha256();

    // Independent oracle checks
    let mut events = Vec::new();
    for cp in &suite.correction.checkpoints[..2] {
        events.extend(cp.events.iter().cloned());
    }
    assert!(matches!(
        oracle_correction_answer(&events, "verdict.release_gate"),
        CorrectionGold::RetractedAbstain { .. }
    ));
    let mut commits = Vec::new();
    for cp in &suite.bitemporal.checkpoints[..4] {
        commits.push(cp.commit.clone());
    }
    let erasure_hist_q = &suite.bitemporal.checkpoints[3].queries[1].visible;
    assert_eq!(
        oracle_bitemporal_answer(&commits, erasure_hist_q),
        BitemporalGold::Unknown
    );

    // Mutate hidden labels: visible digests must remain identical
    for cp in &mut suite.correction.checkpoints {
        for q in &mut cp.queries {
            q.hidden_label = "mutated".into();
        }
    }
    for cp in &mut suite.bitemporal.checkpoints {
        for q in &mut cp.queries {
            q.hidden_label = "mutated".into();
        }
    }
    assert_eq!(suite.correction.visible_input_digest_sha256(), d_corr);
    assert_eq!(suite.bitemporal.visible_input_digest_sha256(), d_bt);
}

#[test]
fn dense_arms_never_emit_supported_provenance_and_unsupported_is_explicit() {
    let suite = default_memt_comparison_suite();
    let report =
        evaluate_memt_latent_state(&suite, MemtLatentStateConfig { enabled: true }).unwrap();
    for arm in &report.arms {
        if arm.metadata.is_dense_latent && !arm.metadata.supports_explicit_provenance {
            for obs in &arm.correction_observations {
                if let ArmQueryOutcome::Answered(SemanticAnswer::Value { provenance, .. }) =
                    &obs.observed
                {
                    assert!(matches!(provenance, ProvenanceCitation::Unsupported { .. }));
                }
            }
        }
    }
}
