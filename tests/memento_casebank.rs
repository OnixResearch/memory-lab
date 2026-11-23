//! Integration tests for pinned Memento case-bank adapter comparison (#13).

use memory_lab::graphiti_adapter::{CapabilityLevel, ExternalExecutionMode};
use memory_lab::memento_casebank::{
    evaluate_memento, validate_memento_suite, MementoQueryKind, MEMENTO_PINNED_COMMIT,
};
use memory_lab::memento_casebank_adapters::default_arms;
use memory_lab::memento_casebank_fixture::memento_casebank_suite;

#[test]
fn memento_non_parametric_contract_exposes_withdrawn_claim_resurfacing_and_deferred_parametric_arm()
{
    let suite = memento_casebank_suite();
    assert!(suite.opt_in_default_off);

    let report = evaluate_memento(&suite, default_arms()).unwrap();
    assert_eq!(report.arms.len(), 5);
    assert!(report.opt_in_default_off);
    assert!(!report.live_runtime_executed);
    assert_eq!(report.physical_telemetry_status, "unavailable");

    let np = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "memento-np-casebank-contract")
        .unwrap();
    let param_q = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "memento-parametric-q-deferred")
        .unwrap();
    let active = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "active-records-synthetic")
        .unwrap();
    let latest = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "latest-assertion-synthetic")
        .unwrap();
    let live_unavail = report
        .arms
        .iter()
        .find(|a| a.descriptor.arm_name == "memento-live-python-unavailable")
        .unwrap();

    assert!(np.descriptor.opt_in_default_off);
    assert_eq!(np.descriptor.pinned_commit, MEMENTO_PINNED_COMMIT);
    assert_eq!(
        np.descriptor.capabilities.case_retraction_or_deletion,
        CapabilityLevel::Unsupported
    );
    assert_eq!(
        np.descriptor.capabilities.temporal_query,
        CapabilityLevel::Unsupported
    );

    // Post-write correction query explicitly detects withdrawn-claim resurfacing, and
    // the denominator counts ONLY eligible queries on keys with a retracted claim (3/3, 0/3, 1/3).
    let corr = np
        .observations
        .iter()
        .find(|o| o.kind == MementoQueryKind::PostWriteCorrection)
        .unwrap();
    assert!(corr.withdrawn_claim_resurfaced);
    assert!(corr
        .resurfaced_assertion_ids
        .contains(&"m-city-1".to_string()));
    assert_eq!(np.metrics.withdrawn_claim_resurfaced.hits, 3);
    assert_eq!(np.metrics.withdrawn_claim_resurfaced.total, 3);

    // Temporal history query reported Unsupported (never collapsed into Unknown).
    let temporal = np
        .observations
        .iter()
        .find(|o| o.kind == MementoQueryKind::TemporalHistoryQuery)
        .unwrap();
    assert_eq!(temporal.outcome_tag, "unsupported");
    assert!(temporal.observed_answer.is_none());

    // Parametric Q-function arm explicitly deferred (all Unsupported).
    assert_eq!(param_q.metrics.unsupported_count, report.query_count);
    assert_eq!(param_q.metrics.answered_count, 0);
    assert_eq!(param_q.metrics.withdrawn_claim_resurfaced.total, 0);

    // Synthetic controls run independently alongside.
    assert_eq!(
        active.metrics.grounded_accuracy.hits,
        active.metrics.grounded_accuracy.total
    );
    assert_eq!(active.metrics.withdrawn_claim_resurfaced.hits, 0);
    assert_eq!(active.metrics.withdrawn_claim_resurfaced.total, 3);
    assert_eq!(latest.metrics.withdrawn_claim_resurfaced.hits, 1);
    assert_eq!(latest.metrics.withdrawn_claim_resurfaced.total, 3);
    assert!(latest.metrics.grounded_accuracy.hits < active.metrics.grounded_accuracy.hits);

    // Live Python runtime stays distinctly Unavailable (never Unknown).
    assert_eq!(
        live_unavail.descriptor.execution_mode,
        ExternalExecutionMode::UnavailableExternalRuntime
    );
    assert_eq!(live_unavail.metrics.unavailable_count, report.query_count);
    assert_eq!(live_unavail.metrics.answered_count, 0);
    assert_eq!(live_unavail.metrics.withdrawn_claim_resurfaced.total, 0);
}

#[test]
fn memento_rejects_default_on_suite_and_is_blind_to_private_notes() {
    let mut bad = memento_casebank_suite();
    bad.opt_in_default_off = false;
    assert!(validate_memento_suite(&bad).is_err());

    let mut non_mono = memento_casebank_suite();
    non_mono.checkpoints[2].epoch = 1;
    assert!(validate_memento_suite(&non_mono).is_err());

    let mut dup_q = memento_casebank_suite();
    dup_q.checkpoints[0].queries[1].query_id = dup_q.checkpoints[0].queries[0].query_id.clone();
    assert!(validate_memento_suite(&dup_q).is_err());

    let base = memento_casebank_suite();
    let mut perturbed = memento_casebank_suite();
    for cp in &mut perturbed.checkpoints {
        for q in &mut cp.queries {
            q.private_expected_note = format!("PERTURBED-{}", q.query_id);
        }
    }
    let r1 = evaluate_memento(&base, default_arms()).unwrap();
    let r2 = evaluate_memento(&perturbed, default_arms()).unwrap();
    assert_eq!(r1, r2);
}
