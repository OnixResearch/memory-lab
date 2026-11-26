//! Integration tests for pinned Mneme (#1), pinned Memory IR (#2), and
//! matched comparison + Mneme #20 decision-impact slice (#3).

use memory_lab::fast_weight_sidecars::{
    primary_references as fast_weight_primary_references,
    MNEME_CORE_PINNED_COMMIT as FAST_WEIGHT_MNEME_CORE_PIN,
    MNEME_PINNED_COMMIT as FAST_WEIGHT_MNEME_PIN,
};
use memory_lab::graphiti_adapter_adapters::default_arms as graphiti_default_arms;
use memory_lab::mneme_memory_ir::{
    evaluate_mneme_memory_ir, AdapterExecutionMode, MemoryIrMaintenancePolicy, SharedEvent,
    MEMORY_IR_PINNED_COMMIT, MNEME_CORE_PINNED_COMMIT, MNEME_PINNED_COMMIT,
    MNEME_UPSTREAM_OBSERVED_CAPABILITIES,
};
use memory_lab::mneme_memory_ir_adapters::default_arms;
use memory_lab::mneme_memory_ir_fixture::mneme_memory_ir_suite;

#[test]
fn pinned_mneme_and_memory_ir_comparison_preserves_revisions_policies_citations_and_controls() {
    let suite = mneme_memory_ir_suite();
    let report = evaluate_mneme_memory_ir(&suite, default_arms(suite.bounds)).unwrap();

    assert_eq!(report.arms.len(), 7);
    assert!(!report.live_native_binary_coverage_complete);
    assert!(report.conclusion.contains("inconclusive_pilot"));

    let mneme = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "mneme-pinned-contract")
        .unwrap();
    let mir_rebuild = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "memory-ir-rebuild-contract")
        .unwrap();
    let mir_withhold = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "memory-ir-withhold-contract")
        .unwrap();
    let mir_unplanned = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "memory-ir-unplanned-contract")
        .unwrap();
    let latest = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "latest-assertion-baseline")
        .unwrap();
    let stale_wrap = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "stale-wrapper-negative-control")
        .unwrap();
    let unavail = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "mneme-native-binary-unavailable")
        .unwrap();

    // Exact pinned commits and honest execution modes survive into report.
    assert_eq!(
        MNEME_PINNED_COMMIT,
        "b274a31eb0776e5415e9aebb52a237c236a577d6"
    );
    assert_eq!(
        MNEME_CORE_PINNED_COMMIT,
        "f3b2653be721c1fe182ff957a9d39dad73e7928c"
    );
    assert_eq!(mneme.descriptor.pinned_commit, MNEME_PINNED_COMMIT);
    assert_eq!(unavail.descriptor.pinned_commit, MNEME_PINNED_COMMIT);
    assert_eq!(
        mneme.descriptor.execution_mode,
        AdapterExecutionMode::BoundedContractHarness
    );
    for cap in MNEME_UPSTREAM_OBSERVED_CAPABILITIES {
        assert!(
            cap.starts_with("upstream-observed:"),
            "source-inspected capability must be explicitly tagged: {cap}"
        );
        assert!(
            mneme
                .descriptor
                .supported_capabilities
                .iter()
                .any(|c| c == cap),
            "missing pinned Mneme capability observation: {cap}"
        );
    }
    assert!(mneme
        .descriptor
        .declared_unsupported_capabilities
        .iter()
        .any(|c| c == "derived-rule-impact-enumeration"));
    assert_eq!(
        mir_rebuild.descriptor.pinned_commit,
        MEMORY_IR_PINNED_COMMIT
    );
    assert_eq!(
        mir_rebuild.descriptor.maintenance_policy,
        Some(MemoryIrMaintenancePolicy::Rebuild)
    );
    assert_eq!(
        mir_withhold.descriptor.maintenance_policy,
        Some(MemoryIrMaintenancePolicy::Withhold)
    );
    assert_eq!(
        mir_unplanned.descriptor.maintenance_policy,
        Some(MemoryIrMaintenancePolicy::Unplanned)
    );
    assert_eq!(
        unavail.descriptor.execution_mode,
        AdapterExecutionMode::ExecutedNativeBinary
    );

    // Pinned Mneme and Memory IR Rebuild succeed across all shared fragment queries,
    // stale-epoch guard, citation checks, decision-impact slice, and explicit unsupported derived rule.
    assert_eq!(
        mneme.metrics.grounded_accuracy.hits,
        mneme.metrics.grounded_accuracy.total
    );
    assert_eq!(mneme.metrics.stale_epoch_refusal_hits.hits, 1);
    assert_eq!(mneme.metrics.unsupported_count, 1);
    assert_eq!(
        mir_rebuild.metrics.grounded_accuracy.hits,
        mir_rebuild.metrics.grounded_accuracy.total
    );
    assert_eq!(mir_rebuild.metrics.unsupported_count, 1);

    // Memory IR Withhold and Unplanned behave distinctly from Rebuild (not collapsed!).
    assert!(
        mir_withhold.metrics.grounded_accuracy.hits < mir_rebuild.metrics.grounded_accuracy.hits
    );
    assert!(
        mir_unplanned.metrics.grounded_accuracy.hits < mir_rebuild.metrics.grounded_accuracy.hits
    );

    // Negative controls caught by independent oracle (missing citations, stale values, manufactured opposite).
    assert!(latest.metrics.grounded_accuracy.hits < mneme.metrics.grounded_accuracy.hits);
    assert!(latest.metrics.citation_validity.hits < latest.metrics.citation_validity.total);
    assert!(stale_wrap.metrics.grounded_accuracy.hits < mir_rebuild.metrics.grounded_accuracy.hits);
    assert!(stale_wrap.metrics.stale.hits > 0);

    // Unavailable native binary remains distinctly Unavailable (never collapsed to Unknown!).
    assert_eq!(unavail.metrics.unavailable_count, report.query_count);
    assert_eq!(unavail.metrics.answered_count, 0);

    // Workspace isolation & teardown safety verified per arm.
    for arm in &report.arms {
        assert!(arm.workspace_isolation.fresh_initialized);
        assert_eq!(arm.workspace_isolation.foreign_workspace_reads, 0);
        assert!(!arm
            .workspace_isolation
            .teardown_untouched_unrelated_paths
            .is_empty());
    }
}

#[test]
fn changing_private_expected_notes_preserves_visible_digests_and_outputs() {
    let base = mneme_memory_ir_suite();
    let mut perturbed = mneme_memory_ir_suite();
    for cp in &mut perturbed.checkpoints {
        for q in &mut cp.queries {
            q.private_expected_note = format!("PERTURBED-{}", q.query_id);
        }
    }

    let r1 = evaluate_mneme_memory_ir(&base, default_arms(base.bounds)).unwrap();
    let r2 = evaluate_mneme_memory_ir(&perturbed, default_arms(perturbed.bounds)).unwrap();
    assert_eq!(r1, r2);
}

#[test]
fn reordering_independent_same_checkpoint_assertions_preserves_normalized_answers() {
    let base = mneme_memory_ir_suite();
    let mut reordered = mneme_memory_ir_suite();
    // Swap two independent assertions in cp-1 (a-city-1 and a-color-1) and in cp-2 (a-city-2 and a-city-3).
    reordered.checkpoints[0].events.swap(0, 1);
    // Find a-city-2 and a-city-3 in cp-2 and swap them.
    let cp2 = &mut reordered.checkpoints[1].events;
    let i2 = cp2
        .iter()
        .position(|e| matches!(e, SharedEvent::Assert { id, .. } if id == "a-city-2"))
        .unwrap();
    let i3 = cp2
        .iter()
        .position(|e| matches!(e, SharedEvent::Assert { id, .. } if id == "a-city-3"))
        .unwrap();
    cp2.swap(i2, i3);

    let r1 = evaluate_mneme_memory_ir(&base, default_arms(base.bounds)).unwrap();
    let r2 = evaluate_mneme_memory_ir(&reordered, default_arms(reordered.bounds)).unwrap();

    for (a1, a2) in r1.arms.iter().zip(r2.arms.iter()) {
        assert_eq!(a1.metrics.grounded_accuracy, a2.metrics.grounded_accuracy);
        for (o1, o2) in a1.observations.iter().zip(a2.observations.iter()) {
            assert_eq!(o1.observed_summary, o2.observed_summary);
            assert_eq!(o1.expected_summary, o2.expected_summary);
        }
    }
}

#[test]
fn mneme_pin_is_consistent_across_all_suites_and_references() {
    assert_eq!(FAST_WEIGHT_MNEME_PIN, MNEME_PINNED_COMMIT);
    assert_eq!(FAST_WEIGHT_MNEME_CORE_PIN, MNEME_CORE_PINNED_COMMIT);

    let refs = fast_weight_primary_references();
    let mneme_ref = refs
        .iter()
        .find(|r| r.id == "onix-mneme-and-rsilab-163")
        .expect("mneme primary reference");
    assert!(mneme_ref.venue_or_identifier.contains(MNEME_PINNED_COMMIT));
    assert!(mneme_ref
        .venue_or_identifier
        .contains(MNEME_CORE_PINNED_COMMIT));

    let graphiti_arms = graphiti_default_arms();
    let mneme_ref_arm = graphiti_arms
        .iter()
        .find(|a| a.descriptor().arm_name == "mneme-reference-control")
        .expect("graphiti mneme reference control");
    assert_eq!(
        mneme_ref_arm.descriptor().graphiti_commit,
        MNEME_PINNED_COMMIT
    );
    assert_eq!(
        mneme_ref_arm.descriptor().backend_commit.as_deref(),
        Some(MNEME_PINNED_COMMIT)
    );
}
