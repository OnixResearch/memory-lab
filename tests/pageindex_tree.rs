//! Integration tests for OnixResearch/memory-lab#20:
//! Pinned PageIndex hierarchical tree-navigation retrieval vs lexical, vector,
//! and graph baselines under matched budgets and #4 answer-blind separation.

use memory_lab::pageindex_tree::{
    audit_budget_compliance, oracle_changing_answer, oracle_frozen_answer, safe_ratio,
    validate_pageindex_suite, DeliveredLeafSpan, ExecutionBoundary, ExpectedAnswer,
    FailureAttribution, PageIndexConfig, ReaderOutcome, RetrievalAttempt, PAGEINDEX_REPORT_SCHEMA,
    PAGEINDEX_SUITE_ID, PAGEINDEX_UPSTREAM_REPO, PAGEINDEX_X_POST_ID,
};
use memory_lab::pageindex_tree_adapters::{evaluate_pageindex_tree, opt_in_arms};
use memory_lab::pageindex_tree_fixture::{
    default_pageindex_tree_suite, pageindex_tree_suite_for_seed,
};

#[test]
fn default_off_config_fails_closed() {
    let suite = default_pageindex_tree_suite();
    let cfg = PageIndexConfig::default();
    assert!(!cfg.enabled);
    assert!(evaluate_pageindex_tree(&suite, cfg).is_err());
    assert!(opt_in_arms(cfg).is_err());
}

#[test]
fn full_comparison_evaluates_all_arms_budgets_and_negative_controls() {
    let suite = default_pageindex_tree_suite();
    validate_pageindex_suite(&suite).expect("valid default suite");

    let cfg = PageIndexConfig {
        enabled: true,
        ..PageIndexConfig::default()
    };
    let r1 = evaluate_pageindex_tree(&suite, cfg).expect("pageindex report");
    let r2 = evaluate_pageindex_tree(&suite, cfg).expect("deterministic repeat");
    assert_eq!(r1, r2);

    assert_eq!(r1.schema, PAGEINDEX_REPORT_SCHEMA);
    assert_eq!(r1.suite_id, PAGEINDEX_SUITE_ID);
    assert!(r1.default_off_harness);
    assert!(r1.opt_in_enabled);
    assert_eq!(r1.physical_telemetry_status, "unavailable");
    assert_eq!(r1.upstream_reference.repo, PAGEINDEX_UPSTREAM_REPO);
    assert_eq!(r1.upstream_reference.x_post_id, PAGEINDEX_X_POST_ID);
    assert_eq!(r1.upstream_reference.claim_status, "unverified_non_gating");
    assert!(r1.upstream_reference.non_gating_upstream_claims);
    assert_eq!(r1.arms.len(), 7);

    let find = |name: &str| {
        r1.arms
            .iter()
            .find(|a| a.metadata.name == name)
            .expect("arm present")
    };

    let tree = find("pageindex_tree_navigation");
    let tree_unguarded = find("pageindex_tree_no_retraction_guard");
    let bm25 = find("lexical_bm25_baseline");
    let bm25_filtered = find("lexical_bm25_active_filtered");
    let dense = find("dense_vector_chunk_baseline");
    let graph = find("graph_traversal_baseline");
    let unavail = find("pageindex_external_llm_navigator_unavailable");

    // Execution boundaries
    assert_eq!(
        tree.metadata.execution_boundary,
        ExecutionBoundary::BoundedContractHarness
    );
    assert_eq!(
        unavail.metadata.execution_boundary,
        ExecutionBoundary::UnavailableExternalRuntime
    );
    assert!(unavail.observations.iter().all(|o| {
        matches!(
            o.observed_outcome,
            ReaderOutcome::UnavailableExternalRuntime { .. }
        ) && o.attribution == FailureAttribution::UnavailableExternalRuntime
    }));

    // Zero budget violations across all arms
    for arm in &r1.arms {
        assert_eq!(
            arm.frozen_costs.budget_violations, 0,
            "frozen budget violation in {}",
            arm.metadata.name
        );
        assert_eq!(
            arm.changing_costs.budget_violations, 0,
            "changing budget violation in {}",
            arm.metadata.name
        );
    }

    // Tree navigation explicitly charges navigation tokens out of matched budget
    assert!(tree.frozen_costs.navigation_tokens_charged > 0);
    assert!(tree.changing_costs.navigation_tokens_charged > 0);
    assert!(tree.frozen_costs.tree_nodes_visited > 0);

    // Tree navigation nails frozen section disambiguation & changing-evidence retraction/refresh
    assert_eq!(
        tree.frozen_metrics.section_disambiguation.hits,
        tree.frozen_metrics.section_disambiguation.total
    );
    assert_eq!(
        tree.changing_metrics.grounded_accuracy.hits,
        tree.changing_metrics.grounded_accuracy.total
    );
    assert_eq!(tree.changing_metrics.stale_leakage.hits, 0);
    assert_eq!(
        tree.changing_metrics.retraction_abstention.hits,
        tree.changing_metrics.retraction_abstention.total
    );
    assert_eq!(
        tree.changing_metrics.correction_refresh.hits,
        tree.changing_metrics.correction_refresh.total
    );
    assert_eq!(
        tree.changing_metrics.preservation.hits,
        tree.changing_metrics.preservation.total
    );

    // Tight-budget tradeoff: tree navigation exhausts tight 36-token budget while flat BM25 succeeds
    let tight_tree = tree
        .observations
        .iter()
        .find(|o| o.query_id == "fq_tight_budget_err")
        .expect("tight tree obs");
    assert!(matches!(
        tight_tree.observed_outcome,
        ReaderOutcome::BudgetExhausted { .. }
    ));
    let tight_bm25 = bm25_filtered
        .observations
        .iter()
        .find(|o| o.query_id == "fq_tight_budget_err")
        .expect("tight bm25 obs");
    assert!(tight_bm25.grounded_correct);
    assert_eq!(tight_bm25.navigation_tokens_charged, 0);

    // Unguarded tree negative control leaks stale/retracted facts on changing evidence
    assert!(tree_unguarded.changing_metrics.stale_leakage.hits > 0);
    assert!(tree_unguarded.changing_metrics.retraction_abstention.hits == 0);

    // Flat unguarded BM25 and Dense Vector leak stale facts on changing evidence and pay 0 nav tokens
    assert_eq!(bm25.frozen_costs.navigation_tokens_charged, 0);
    assert_eq!(dense.frozen_costs.navigation_tokens_charged, 0);
    assert!(bm25.changing_metrics.stale_leakage.hits > 0);
    assert!(dense.changing_metrics.stale_leakage.hits > 0);

    // Active-filtered BM25 avoids stale leakage on changing evidence, but trails hierarchical tree
    // on frozen paraphrase/multi-hop/section disambiguation
    assert_eq!(bm25_filtered.changing_metrics.stale_leakage.hits, 0);
    assert!(
        tree.frozen_metrics.grounded_accuracy.hits
            >= bm25_filtered.frozen_metrics.grounded_accuracy.hits
    );

    // Graph traversal executes hops, stays retraction-safe, and pays graph edge metadata tokens
    assert!(graph.frozen_costs.graph_hops_executed > 0);
    assert!(graph.frozen_costs.navigation_tokens_charged > 0);
    assert_eq!(graph.changing_metrics.stale_leakage.hits, 0);

    // All 7 negative controls pass
    assert_eq!(r1.negative_controls.len(), 7);
    for nc in &r1.negative_controls {
        assert!(
            nc.detected_and_rejected,
            "negative control {} failed: {}",
            nc.control_id, nc.observed_detail
        );
    }

    assert_eq!(safe_ratio(0, 0), None);
}

#[test]
fn multi_seed_suites_preserve_determinism_budgets_and_invariants() {
    let cfg = PageIndexConfig {
        enabled: true,
        ..PageIndexConfig::default()
    };
    for seed in [1_u64, 7, 20, 42, 99] {
        let suite = pageindex_tree_suite_for_seed(seed);
        validate_pageindex_suite(&suite).expect("seed suite valid");
        let r1 = evaluate_pageindex_tree(&suite, cfg).expect("eval");
        let r2 = evaluate_pageindex_tree(&suite, cfg).expect("eval repeat");
        assert_eq!(r1, r2, "non-deterministic report for seed {seed}");

        for arm in &r1.arms {
            assert_eq!(arm.frozen_costs.budget_violations, 0);
            assert_eq!(arm.changing_costs.budget_violations, 0);
        }
        let tree = r1
            .arms
            .iter()
            .find(|a| a.metadata.name == "pageindex_tree_navigation")
            .unwrap();
        let unguarded = r1
            .arms
            .iter()
            .find(|a| a.metadata.name == "pageindex_tree_no_retraction_guard")
            .unwrap();
        assert_eq!(tree.changing_metrics.stale_leakage.hits, 0);
        assert!(unguarded.changing_metrics.stale_leakage.hits > 0);
        assert!(r1
            .negative_controls
            .iter()
            .all(|nc| nc.detected_and_rejected));
    }
}

#[test]
fn answer_blindness_and_independent_oracles_hold() {
    let mut suite = default_pageindex_tree_suite();
    let d_frozen = suite.frozen.visible_input_digest_sha256();
    let d_changing = suite.changing.visible_input_digest_sha256();

    // Independent oracle checks
    assert!(matches!(
        oracle_frozen_answer(
            &suite.frozen.corpus,
            "emea_contingency_reserve",
            "prod_fy26"
        ),
        ExpectedAnswer::Value { .. }
    ));
    assert_eq!(
        oracle_frozen_answer(&suite.frozen.corpus, "archive_only_cap", "prod_fy26"),
        ExpectedAnswer::Unknown
    );
    let mut prefix = Vec::new();
    for cp in &suite.changing.checkpoints[..2] {
        prefix.extend(cp.events.iter().cloned());
    }
    assert!(matches!(
        oracle_changing_answer(&prefix, "vendor_bridge", "prod_fy26").unwrap(),
        ExpectedAnswer::RetractedAbstain { .. }
    ));

    // Mutate hidden labels; visible digests and arm observations stay identical
    for q in &mut suite.frozen.queries {
        q.hidden_gold_label = "mutated_hidden_label".into();
    }
    for cp in &mut suite.changing.checkpoints {
        for q in &mut cp.queries {
            q.hidden_gold_label = "mutated_hidden_label".into();
        }
    }
    assert_eq!(suite.frozen.visible_input_digest_sha256(), d_frozen);
    assert_eq!(suite.changing.visible_input_digest_sha256(), d_changing);

    let cfg = PageIndexConfig {
        enabled: true,
        ..PageIndexConfig::default()
    };
    let r_orig = evaluate_pageindex_tree(&default_pageindex_tree_suite(), cfg).unwrap();
    let r_mut = evaluate_pageindex_tree(&suite, cfg).unwrap();
    assert_eq!(r_orig, r_mut);
}

#[test]
fn budget_auditor_rejects_cheating_and_overflow() {
    let suite = default_pageindex_tree_suite();
    let span = DeliveredLeafSpan::from_record(&suite.frozen.corpus[0]);

    let zero_nav_cheat = RetrievalAttempt::Delivered {
        spans: vec![span.clone()],
        navigation_tokens_charged: 0,
        retrieval_tokens_delivered: span.tokens,
        truncated: false,
        tree_nodes_visited: 3,
        tree_branches_pruned: 1,
        chunks_scanned: 0,
        graph_hops_executed: 0,
        query_traversal_ops: 3,
    };
    assert!(audit_budget_compliance(&zero_nav_cheat, 200, 3, 2048).is_err());

    let overflow = RetrievalAttempt::Delivered {
        spans: vec![span.clone()],
        navigation_tokens_charged: 195,
        retrieval_tokens_delivered: span.tokens,
        truncated: false,
        tree_nodes_visited: 3,
        tree_branches_pruned: 1,
        chunks_scanned: 0,
        graph_hops_executed: 0,
        query_traversal_ops: 3,
    };
    assert!(audit_budget_compliance(&overflow, 200, 3, 2048).is_err());
}
