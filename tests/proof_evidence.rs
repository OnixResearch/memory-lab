//! Integration tests for deterministic proof-evidence compaction (issue #7).

use memory_lab::proof_evidence::{evaluate_proof_evidence, proof_oracle_state};
use memory_lab::proof_evidence_adapters::default_arms;
use memory_lab::proof_evidence_fixture::proof_evidence_suite;

#[test]
fn proof_evidence_compaction_enforces_dependency_retraction_stale_diag_isolation_and_overflow() {
    let suite = proof_evidence_suite();
    let report = evaluate_proof_evidence(&suite, default_arms()).unwrap();

    assert_eq!(report.arms.len(), 6);

    let full = report
        .arms
        .iter()
        .find(|a| a.name == "full-history")
        .unwrap();
    let tail = report
        .arms
        .iter()
        .find(|a| a.name == "tail-truncation")
        .unwrap();
    let prose = report
        .arms
        .iter()
        .find(|a| a.name == "generated-summary-pairwise-512b")
        .unwrap();
    let det = report
        .arms
        .iter()
        .find(|a| a.name == "deterministic-tool-evidence-compactor")
        .unwrap();
    let typed = report
        .arms
        .iter()
        .find(|a| a.name == "typed-programmable-context")
        .unwrap();
    let unavail = report
        .arms
        .iter()
        .find(|a| a.name == "unavailable-closed-loop-model")
        .unwrap();

    // Full history overflows once raw authoring log exceeds 1024B.
    assert!(full.metrics.overflow_checkpoints >= 2);

    // Tail truncation drops the immutable theorem statement on later checkpoints.
    assert!(tail.metrics.theorem_preserved.hits < tail.metrics.theorem_preserved.total);

    // Pairwise 512B prose summary loses obligations, leaks stale diagnostics/invalidated lemmas,
    // echoes untrusted completion claim, and charges zoom reconstruction ops.
    assert!(prose.metrics.obligation_retention.hits < prose.metrics.obligation_retention.total);
    assert!(prose.metrics.stale_diagnostic_leakage.hits > 0);
    assert!(prose.metrics.invalidated_lemma_leakage.hits > 0);
    assert!(prose.metrics.untrusted_completion_echoes > 0);
    assert!(prose.overhead.reconstruction_zoom_ops > 0);

    // Deterministic tool-evidence compactor & typed programmable-context selector achieve
    // 100% theorem, obligation, and valid-lemma retention with ZERO stale diagnostics,
    // ZERO invalidated-lemma leakage, ZERO branch contamination, ZERO untrusted echoes,
    // and properly report explicit BudgetOverflow on CP5 mandatory-overflow control!
    for strong in [det, typed] {
        assert_eq!(
            strong.metrics.theorem_preserved.hits,
            strong.metrics.theorem_preserved.total
        );
        assert_eq!(
            strong.metrics.obligation_retention.hits,
            strong.metrics.obligation_retention.total
        );
        assert_eq!(
            strong.metrics.valid_lemma_retention.hits,
            strong.metrics.valid_lemma_retention.total
        );
        assert_eq!(strong.metrics.invalidated_lemma_leakage.hits, 0);
        assert_eq!(strong.metrics.stale_diagnostic_leakage.hits, 0);
        assert_eq!(strong.metrics.branch_contamination_events, 0);
        assert_eq!(strong.metrics.untrusted_completion_echoes, 0);
        assert_eq!(strong.metrics.mandatory_overflow_properly_reported.hits, 1);
        assert_eq!(strong.metrics.mandatory_overflow_properly_reported.total, 1);
    }

    // Authoritative verdict stays false on CP2 despite untrusted prose claiming completion,
    // and only becomes true on CP4 after independent checker acceptance!
    assert!(!prose.observations[1].authoritative_accepted);
    assert!(prose.observations[3].authoritative_accepted);

    // Unavailable Stage-2 model arm stays explicitly Unavailable.
    assert_eq!(
        unavail.metrics.unavailable_checkpoints,
        suite.checkpoints.len()
    );
}

#[test]
fn independent_oracle_retracts_dependent_lemma_when_helper_changes() {
    let suite = proof_evidence_suite();
    let mut history = Vec::new();
    for cp in &suite.checkpoints[0..=2] {
        history.extend(cp.events.clone());
    }
    let st = proof_oracle_state(&history, "main");
    assert!(st.valid_lemmas.contains("lemma_assoc_core"));
    assert!(!st.valid_lemmas.contains("lemma_norm_cancel"));
    assert!(st.invalidated_lemmas.contains("lemma_norm_cancel"));
    assert!(st.invalidated_lemmas.contains("lemma_side_only"));
    assert!(st.fresh_diagnostics.contains("diag_rewrite_r3"));
    assert!(st.stale_diagnostics.contains("diag_type_mismatch_r1"));
    assert!(!st.authoritative_accepted);
}
