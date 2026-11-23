use memory_lab::compaction::evaluate_compaction;
use memory_lab::compaction_adapters::default_arms;
use memory_lab::compaction_fixture::compaction_regimes;

#[test]
fn compaction_regimes_separate_budget_overflow_stale_retention_and_compaction_overhead() {
    let suite = compaction_regimes();
    let report = evaluate_compaction(&suite, default_arms()).unwrap();

    let by_name = |name: &str| report.arms.iter().find(|a| a.name == name).unwrap();

    // 1. Full history overflows matched max_context_bytes once action noise accumulates.
    let full = by_name("full-history-budgeted");
    assert!(full.overhead.budget_overflow_events > 0);
    assert!(full.metrics.budget_overflow_queries > 0);
    assert_eq!(full.overhead.total_compaction_runs, 0);

    // 2. Lossy single-action reset drops early unaffected facts, retains stale retracted facts,
    //    and collapses conflicts!
    let lossy = by_name("single-action-lossy-reset");
    assert!(lossy.metrics.stale_fact_retention.hits > 0);
    assert!(
        lossy.metrics.unaffected_facts_accuracy.hits
            < lossy.metrics.unaffected_facts_accuracy.total
    );
    assert_eq!(lossy.metrics.conflict_preservation.hits, 0);
    assert!(
        lossy.metrics.retraction_fidelity.hits < lossy.metrics.retraction_fidelity.total,
        "lossy single-action reset must fail retraction fidelity"
    );

    // 3. Tombstone-aware single-action semantic reset keeps peak context tiny and achieves
    //    100% correction, retraction, unaffected, missing, conflict, and retrieval coverage,
    //    at higher compaction frequency & overhead than periodic compaction.
    let single = by_name("single-action-semantic-reset");
    assert_eq!(
        single.metrics.overall_accuracy.hits,
        single.metrics.overall_accuracy.total
    );
    assert_eq!(
        single.metrics.retraction_fidelity.hits,
        single.metrics.retraction_fidelity.total
    );
    assert_eq!(single.metrics.stale_fact_retention.hits, 0);
    assert_eq!(
        single.metrics.conflict_preservation.hits,
        single.metrics.conflict_preservation.total
    );
    assert_eq!(
        single.metrics.retrieval_coverage.hits,
        single.metrics.retrieval_coverage.total
    );
    assert_eq!(
        single.metrics.reader_accuracy_given_coverage.hits,
        single.metrics.reader_accuracy_given_coverage.total
    );

    // 4. Periodic threshold compaction achieves 100% fidelity with strictly fewer
    //    compaction runs and lower compaction overhead than single-action reset,
    //    and strictly lower peak context bytes than full history.
    let periodic = by_name("periodic-threshold-compaction");
    assert_eq!(
        periodic.metrics.overall_accuracy.hits,
        periodic.metrics.overall_accuracy.total
    );
    assert_eq!(periodic.metrics.stale_fact_retention.hits, 0);
    assert!(periodic.overhead.total_compaction_runs < single.overhead.total_compaction_runs);
    assert!(periodic.overhead.compaction_overhead_ops < single.overhead.compaction_overhead_ops);
    assert!(single.overhead.peak_context_bytes < periodic.overhead.peak_context_bytes);
    assert!(periodic.overhead.peak_context_bytes <= suite.budget.max_context_bytes);

    // 5. Unavailable model compactor stays explicit Unavailable.
    let unavail = by_name("unavailable-model-compactor");
    assert_eq!(
        unavail.metrics.unavailable_queries,
        unavail.metrics.overall_accuracy.total
    );
    assert_eq!(unavail.metrics.answered_queries, 0);
}
