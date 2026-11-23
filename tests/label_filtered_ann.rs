//! Integration tests for DYLAN label-filtered ANN comparison (issue #10).

use memory_lab::label_filtered_ann::{
    evaluate_label_filtered_ann, DecisionVerdict, EmptySemantics,
};
use memory_lab::label_filtered_ann_adapters::default_arms;
use memory_lab::label_filtered_ann_fixture::label_filtered_ann_suite;

#[test]
fn feasibility_gate_records_nogo_at_512_chunks_and_isolates_ann_churn_and_concurrency() {
    let suite = label_filtered_ann_suite();
    let report = evaluate_label_filtered_ann(&suite, default_arms()).unwrap();

    // Mneme 512-chunk feasibility gate MUST record NO-GO without changing Mneme defaults.
    assert_eq!(report.feasibility_gate.mneme_exact_chunk_limit, 512);
    assert_eq!(report.feasibility_gate.verdict, DecisionVerdict::NoGo);
    assert!(!report.feasibility_gate.mneme_defaults_changed);
    assert!(report.is_synthetic_scaling_test);

    let f64_arm = report
        .arms
        .iter()
        .find(|a| a.name == "exact-f64-cosine")
        .unwrap();
    let f32_arm = report
        .arms
        .iter()
        .find(|a| a.name == "exact-f32-norm-sq-l2")
        .unwrap();
    let hnsw = report
        .arms
        .iter()
        .find(|a| a.name == "filtered-hnsw-baseline")
        .unwrap();
    let dylan = report
        .arms
        .iter()
        .find(|a| a.name == "dylan-label-filtered-ann")
        .unwrap();
    let unavail = report
        .arms
        .iter()
        .find(|a| a.name == "unavailable-upstream-dylan-binary")
        .unwrap();

    // Exact f64 oracle achieves 100% chunk and doc recall and tags empty sets Exhaustive.
    assert_eq!(
        f64_arm.metrics.chunk_recall_at_k.hits,
        f64_arm.metrics.chunk_recall_at_k.total
    );
    assert_eq!(
        f64_arm.metrics.doc_recall_at_k.hits,
        f64_arm.metrics.doc_recall_at_k.total
    );
    assert!(f64_arm
        .observations
        .iter()
        .any(|o| o.empty_semantics == EmptySemantics::ExactExhaustiveEmpty));

    // Exact f32 precision conversion control runs cleanly on identical vectors.
    assert_eq!(f32_arm.metrics.answered_queries, suite.queries.len());
    assert!(f32_arm.metrics.chunk_recall_at_k.hits > 0);

    // Filtered-HNSW and DYLAN both track tombstones, post-build out-of-order new labels,
    // and NEVER claim exhaustive absence on empty ANN results!
    assert_eq!(hnsw.stats.tombstone_count, 8);
    assert_eq!(dylan.stats.tombstone_count, 8);
    assert_eq!(dylan.stats.live_chunks, 48); // fixed-live-size turnover: 48 - 8 + 8 = 48
    assert!(dylan.stats.label_map.initial_frequency_ordered_count >= 6);
    assert_eq!(dylan.stats.label_map.post_build_random_assigned_count, 2);
    // Frequency ordering verified: "common" (36/48) must have internal ID 0!
    assert_eq!(
        dylan.stats.label_map.external_to_internal.get("common"),
        Some(&0)
    );

    // Non-exhaustive absence invariant: zero violations on ANN arms!
    assert_eq!(hnsw.metrics.ann_exhaustive_claim_violations, 0);
    assert_eq!(dylan.metrics.ann_exhaustive_claim_violations, 0);
    assert!(dylan.metrics.non_exhaustive_empty_count >= 2);

    // Serial query access contention accounted for upstream DYLAN design!
    assert!(dylan.stats.serial_query_access_only);
    assert_eq!(
        dylan.metrics.concurrent_effective_query_ops,
        dylan.metrics.total_query_ops * suite.concurrent_readers
    );
    assert!(!f64_arm.stats.serial_query_access_only);
    assert_eq!(
        f64_arm.metrics.concurrent_effective_query_ops,
        f64_arm.metrics.total_query_ops
    );

    // Upstream C++ binary arm stays explicitly Unavailable.
    assert_eq!(unavail.metrics.unavailable_queries, suite.queries.len());
    assert_eq!(unavail.metrics.answered_queries, 0);
}

#[test]
fn perturbing_hidden_gold_notes_preserves_ann_visible_digests_and_outputs() {
    let base = label_filtered_ann_suite();
    let mut perturbed = label_filtered_ann_suite();
    for q in &mut perturbed.queries {
        q.hidden_gold_note = format!("MUTATED-{}", q.query_id);
    }
    let r1 = evaluate_label_filtered_ann(&base, default_arms()).unwrap();
    let r2 = evaluate_label_filtered_ann(&perturbed, default_arms()).unwrap();
    assert_eq!(r1, r2);
}
