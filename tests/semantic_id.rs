//! Integration tests for Phoenix semantic-ID retrieval comparison (issue #8).

use memory_lab::semantic_id::{evaluate_semantic_id, RqCodebook};
use memory_lab::semantic_id_adapters::default_arms;
use memory_lab::semantic_id_fixture::semantic_id_suite;

#[test]
fn independent_residual_quantization_mechanics_verify_stage_order_and_reconstruction() {
    // Independently constructed 2-level codebook where stage 0 captures coarse axis
    // and stage 1 captures signed residual offset.
    let cb = RqCodebook::from_explicit_levels(
        "test-enc.v1",
        vec![
            vec![[1000, 0, 0, 0], [0, 1000, 0, 0]],
            vec![[50, 0, 0, 0], [-50, 0, 0, 0]],
        ],
    );
    let (c1, _) = cb.assign(&[1045, 2, 0, 0]);
    let (c2, _) = cb.assign(&[955, 1, 0, 0]);
    let (c3, _) = cb.assign(&[40, 995, 0, 0]);
    assert_eq!(c1.0, vec![0, 0]);
    assert_eq!(c2.0, vec![0, 1]);
    assert_eq!(c3.0, vec![1, 0]);
    assert_eq!(cb.reconstruct(&c1), [1050, 0, 0, 0]);
    assert_eq!(cb.reconstruct(&c2), [950, 0, 0, 0]);
    assert_eq!(cb.reconstruct(&c3), [50, 1000, 0, 0]);
}

#[test]
fn semantic_id_comparison_separates_collisions_eligibility_invalidation_and_total_storage() {
    let suite = semantic_id_suite();
    let report = evaluate_semantic_id(&suite, default_arms()).unwrap();

    assert_eq!(report.arms.len(), 5);
    assert!(report.collision_pair_count >= 1);

    let exact = report
        .arms
        .iter()
        .find(|a| a.name == "exact-vector-scan")
        .unwrap();
    let rq = report
        .arms
        .iter()
        .find(|a| a.name == "semantic-id-rq-rerank")
        .unwrap();
    let stale = report
        .arms
        .iter()
        .find(|a| a.name == "semantic-id-stale-no-recheck")
        .unwrap();
    let mismatch = report
        .arms
        .iter()
        .find(|a| a.name == "semantic-id-mismatched-codebook")
        .unwrap();

    // Qualified semantic-ID arm preserves distinct records under collision, blocks all
    // withdrawn/superseded/wrong-scope stale entries, and reports total index bytes > code bytes!
    assert!(rq.metrics.distinct_records_preserved_under_collision);
    assert_eq!(rq.metrics.stale_index_leakage.hits, 0);
    assert_eq!(
        rq.metrics.citation_validity.hits,
        rq.metrics.citation_validity.total
    );
    assert_eq!(
        rq.metrics.exact_neighbor_recall_at_k.hits,
        exact.metrics.exact_neighbor_recall_at_k.hits
    );
    assert!(rq.costs.storage.total_index_bytes > rq.costs.storage.code_bytes);
    assert!(rq.costs.storage.original_vectors_bytes > 0);
    assert!(rq.costs.codebook_fit_ops > 0);

    // Eligibility-blind negative control leaks stale/withdrawn/wrong-scope records!
    assert!(stale.metrics.stale_index_leakage.hits > 0);
    assert!(stale.metrics.citation_validity.hits < stale.metrics.citation_validity.total);

    // Mismatched encoder/codebook invalidates derived state explicitly on every query!
    assert_eq!(
        mismatch.metrics.invalidated_state_queries,
        suite.queries.len()
    );
    assert_eq!(mismatch.metrics.answered_queries, 0);
}

#[test]
fn gold_label_perturbation_leaves_visible_digests_codebook_and_retrieval_unchanged() {
    let base = semantic_id_suite();
    let mut perturbed = semantic_id_suite();
    for q in &mut perturbed.queries {
        q.hidden_gold_label = format!("CHANGED-{}", q.query_id);
    }
    let r1 = evaluate_semantic_id(&base, default_arms()).unwrap();
    let r2 = evaluate_semantic_id(&perturbed, default_arms()).unwrap();
    assert_eq!(r1.codebook_digest_sha256, r2.codebook_digest_sha256);
    assert_eq!(r1, r2);
}
