use memory_lab::curator::{evaluate_curator, CURATOR_SUITE_ID};
use memory_lab::curator_adapters::default_arms;
use memory_lab::curator_fixture::flag_and_curator_suite;

#[test]
fn flag_and_curator_vs_direct_writes_separates_false_consensus_contradictions_and_latency() {
    let suite = flag_and_curator_suite();
    assert_eq!(suite.id, CURATOR_SUITE_ID);
    assert_ne!(suite.id, "correction-retraction-v1");

    let report = evaluate_curator(&suite, default_arms()).unwrap();
    let by_name = |name: &str| report.arms.iter().find(|a| a.name == name).unwrap();

    // 1. Direct-write overwrite updates immediately (0 curator latency), but collapses
    //    multi-writer disagreements into false consensus!
    let overwrite = by_name("direct-write-overwrite");
    assert!(
        overwrite.metrics.false_consensus_count >= 3,
        "direct-write-overwrite must be caught producing false consensus on multi-writer dispute"
    );
    assert_eq!(overwrite.metrics.flagged_conflict_surfacing.hits, 0);
    assert_eq!(overwrite.stats.curator_runs, 0);

    // 2. Direct-write append leaves unreconciled store contradictions across checkpoints!
    let append = by_name("direct-write-append");
    assert!(
        append.metrics.contradiction_count >= 3,
        "direct-write-append must accumulate store contradictions"
    );
    assert_eq!(append.metrics.false_consensus_count, 0);
    assert_eq!(append.stats.curator_runs, 0);

    // 3. Flag-and-curator keeps 0 false consensus, 0 store contradictions, surfaces
    //    100% of disputed conflicts, resolves verified corrections/retractions on cadence,
    //    preserves unaffected & missing facts, and honestly measures cadence latency & cost!
    let curator = by_name("flag-and-curator");
    assert_eq!(curator.metrics.false_consensus_count, 0);
    assert_eq!(curator.metrics.contradiction_count, 0);
    assert_eq!(
        curator.metrics.flagged_conflict_surfacing.hits,
        curator.metrics.flagged_conflict_surfacing.total
    );
    assert_eq!(
        curator.metrics.unaffected_facts_accuracy.hits,
        curator.metrics.unaffected_facts_accuracy.total
    );
    assert_eq!(
        curator.metrics.missing_facts_accuracy.hits,
        curator.metrics.missing_facts_accuracy.total
    );
    assert!(curator.stats.curator_runs >= 2);
    assert!(curator.stats.curator_ops_cost > 0);
    assert!(
        curator.stats.total_resolution_latency_checkpoints > 0,
        "pre-cadence flags must produce measurable curator resolution latency"
    );
    // Verify post-cadence correction and retraction are accurate!
    let post_cadence_corr = curator
        .observations
        .iter()
        .find(|o| {
            o.checkpoint_id == "cp-3-curator-cadence-reconcile" && o.key == "enterprise_tier_cap"
        })
        .unwrap();
    assert!(post_cadence_corr.correct);
    let post_cadence_ret = curator
        .observations
        .iter()
        .find(|o| {
            o.checkpoint_id == "cp-3-curator-cadence-reconcile" && o.key == "deprecated_endpoint"
        })
        .unwrap();
    assert!(post_cadence_ret.correct);

    // 4. Optional unavailable model curator reports Unavailable, never a pass.
    let unavail = by_name("unavailable-model-curator");
    assert_eq!(
        unavail.metrics.unavailable_queries,
        unavail.metrics.overall_accuracy.total
    );
    assert_eq!(unavail.metrics.overall_accuracy.hits, 0);
}
