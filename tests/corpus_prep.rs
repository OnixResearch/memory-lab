//! Integration tests for corpus-only preparation comparison (issue #9).

use memory_lab::corpus_prep::{evaluate_corpus_prep, PrepStatus};
use memory_lab::corpus_prep_adapters::default_arms;
use memory_lab::corpus_prep_fixture::corpus_prep_suite;

#[test]
fn corpus_prep_measures_tight_budget_gain_failed_prep_cost_and_break_even() {
    let suite = corpus_prep_suite();
    let report = evaluate_corpus_prep(&suite, default_arms()).unwrap();

    assert_eq!(report.arms.len(), 5);

    let no_prep = report
        .arms
        .iter()
        .find(|a| a.name == "no-preparation")
        .unwrap();
    let repo_map = report
        .arms
        .iter()
        .find(|a| a.name == "deterministic-repo-map")
        .unwrap();
    let notes = report
        .arms
        .iter()
        .find(|a| a.name == "bounded-study-notes")
        .unwrap();
    let failed = report
        .arms
        .iter()
        .find(|a| a.name == "failed-prep-fallback")
        .unwrap();
    let unavail = report
        .arms
        .iter()
        .find(|a| a.name == "unavailable-frozen-llm-study")
        .unwrap();

    // At tight budget B=16, bounded study notes outperform no-preparation on the
    // lineage-disjoint final cohort while charging full exploration + note generation + load ops.
    assert!(
        notes.budget_curve[0].disjoint_final_accuracy.hits
            > no_prep.budget_curve[0].disjoint_final_accuracy.hits
    );
    assert!(notes.weighted_expertise_bp > no_prep.weighted_expertise_bp);
    assert!(repo_map.weighted_expertise_bp > no_prep.weighted_expertise_bp);
    assert!(notes.total_prep_ops > repo_map.total_prep_ops);
    assert!(notes.break_even_queries_vs_no_prep.is_some());
    assert!(repo_map.break_even_queries_vs_no_prep.is_some());

    // Failed preparation negative control charges its wasted prep ops into total_prep_ops
    // and amortized cost rather than hiding them!
    assert_eq!(failed.artifact_status, PrepStatus::FailedBudgetOverflow);
    assert!(failed.failed_prep_ops > 0);
    assert_eq!(failed.total_prep_ops, failed.failed_prep_ops);
    assert!(
        failed.amortized_curve_at_max_budget[0].amortized_ops_per_query_x100
            > no_prep.amortized_curve_at_max_budget[0].amortized_ops_per_query_x100
    );

    // Unavailable frozen-LLM arm scores 0 weighted expertise and preserves unavailable counts.
    assert_eq!(unavail.artifact_status, PrepStatus::Unavailable);
    assert_eq!(unavail.weighted_expertise_bp, 0);
    assert_eq!(
        unavail.budget_curve[0].unavailable_queries,
        suite.queries.len()
    );

    // Executable verification and rubric-judge agreement are both populated separately.
    for bp in &notes.budget_curve {
        assert_eq!(bp.executable_check_accuracy.total, suite.queries.len());
        assert_eq!(bp.rubric_judge_agreement.total, bp.answered_queries);
    }
}

#[test]
fn perturbing_downstream_questions_and_gold_labels_cannot_change_phase1_prep_digests() {
    let base = corpus_prep_suite();
    let mut perturbed = corpus_prep_suite();
    for q in &mut perturbed.queries {
        q.question_text = format!("REWRITTEN QUESTION: {}", q.query_id);
        q.hidden_rubric_note = "TOTALLY-DIFFERENT-RUBRIC".into();
        q.executable_expected_value = "WRONG-EXPECTED".into();
    }

    let r1 = evaluate_corpus_prep(&base, default_arms()).unwrap();
    let r2 = evaluate_corpus_prep(&perturbed, default_arms()).unwrap();

    for (a1, a2) in r1.arms.iter().zip(r2.arms.iter()) {
        assert_eq!(a1.prep_input_digest_sha256, a2.prep_input_digest_sha256);
        assert_eq!(a1.artifact_digest_sha256, a2.artifact_digest_sha256);
        assert_eq!(a1.total_prep_ops, a2.total_prep_ops);
    }
}
