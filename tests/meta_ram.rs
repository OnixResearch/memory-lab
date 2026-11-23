//! Integration tests for Meta RAM Self-Improving Memory factorized harness vs
//! distilled-model attribution suite (#14).

use memory_lab::graphiti_adapter::ExternalExecutionMode;
use memory_lab::meta_ram::{evaluate_meta_ram, META_RAM_RSI_PAIRING};
use memory_lab::meta_ram_adapters::default_arms;
use memory_lab::meta_ram_fixture::meta_ram_suite;

#[test]
fn meta_ram_separates_optimized_harness_gain_from_distilled_model_gain_on_disjoint_splits() {
    let suite = meta_ram_suite();
    let report = evaluate_meta_ram(&suite, default_arms()).unwrap();

    assert_eq!(report.arms.len(), 7);
    assert!(!report.live_runtime_executed);
    assert_eq!(report.physical_telemetry_status, "unavailable");

    let attr_final = report
        .attribution_final_split
        .as_ref()
        .expect("final-split attribution must be computed");
    let attr_overall = report
        .attribution_overall
        .as_ref()
        .expect("overall attribution must be computed");

    // On unseen final split:
    // - Optimized harness alone gains more than distilled weights alone (preserves unseen conflicts).
    // - Distilled model alone still improves over base (retraction-to-unknown).
    // - Exact additive decomposition holds: combined = base + harness_delta + distilled_delta + interaction.
    assert!(attr_final.harness_only_delta_hits > 0);
    assert!(attr_final.distilled_only_delta_hits > 0);
    assert!(attr_final.harness_only_delta_hits > attr_final.distilled_only_delta_hits);
    assert_eq!(
        attr_final.combined_delta_hits,
        attr_final.harness_only_delta_hits
            + attr_final.distilled_only_delta_hits
            + attr_final.interaction_delta_hits
    );
    assert_eq!(
        attr_overall.combined_delta_hits,
        attr_overall.harness_only_delta_hits
            + attr_overall.distilled_only_delta_hits
            + attr_overall.interaction_delta_hits
    );

    // Discovery and distillation costs are accounted separately from demonstration/reader ops.
    let harness_only = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "ram-discovered-harness-base-reader")
        .unwrap();
    let distilled_only = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "ram-distilled-model-unoptimized-harness")
        .unwrap();
    let live_unavail = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "ram-live-distilled-weights-unavailable")
        .unwrap();

    assert_eq!(
        harness_only.descriptor.rsi_lab_pairing,
        META_RAM_RSI_PAIRING
    );
    assert!(harness_only.metrics.total_phase_costs.discovery_search_ops > 0);
    assert!(
        harness_only
            .metrics
            .total_phase_costs
            .failed_candidate_harness_ops
            > 0
    );
    assert_eq!(
        harness_only
            .metrics
            .total_phase_costs
            .distillation_training_ops,
        0
    );
    assert!(
        distilled_only
            .metrics
            .total_phase_costs
            .distillation_training_ops
            > 0
    );

    assert_eq!(
        live_unavail.descriptor.execution_mode,
        ExternalExecutionMode::UnavailableExternalRuntime
    );
    assert_eq!(live_unavail.metrics.unavailable_count, report.query_count);
    assert_eq!(live_unavail.metrics.answered_count, 0);
}

#[test]
fn meta_ram_visible_digests_and_outputs_are_blind_to_private_expected_notes() {
    use memory_lab::meta_ram::validate_meta_ram_suite;

    let mut dup_q = meta_ram_suite();
    dup_q.episodes[0].queries[1].query_id = dup_q.episodes[0].queries[0].query_id.clone();
    assert!(validate_meta_ram_suite(&dup_q).is_err());

    let mut empty_key = meta_ram_suite();
    empty_key.episodes[0].queries[0].key.clear();
    assert!(validate_meta_ram_suite(&empty_key).is_err());

    let base = meta_ram_suite();
    let mut perturbed = meta_ram_suite();
    for ep in &mut perturbed.episodes {
        for q in &mut ep.queries {
            q.private_expected_note = format!("PERTURBED-{}", q.query_id);
        }
    }
    let r1 = evaluate_meta_ram(&base, default_arms()).unwrap();
    let r2 = evaluate_meta_ram(&perturbed, default_arms()).unwrap();
    assert_eq!(r1, r2);
}
