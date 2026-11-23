use memory_lab::retrieval_reader::{
    candidate_isolated_base_score_bp, evaluate_retrieval_reader, ReaderAnswer, RetrievalMode,
    RetrieverCandidate,
};
use memory_lab::retrieval_reader_adapters::default_conditions;
use memory_lab::retrieval_reader_fixture::retrieval_reader_separation;

#[test]
fn changing_only_gold_labels_changes_scores_but_not_visible_digests_or_outputs() {
    let suite_a = retrieval_reader_separation();
    let mut suite_b = retrieval_reader_separation();
    for q in &mut suite_b.queries {
        q.hidden_gold_label = format!("mutated-{}", q.hidden_gold_label);
        q.expected_answer = match &q.expected_answer {
            ReaderAnswer::Unknown => ReaderAnswer::Value("mutated-gold-only".into()),
            ReaderAnswer::Value(_) => ReaderAnswer::Unknown,
        };
    }

    let rep_a = evaluate_retrieval_reader(&suite_a, default_conditions()).unwrap();
    let rep_b = evaluate_retrieval_reader(&suite_b, default_conditions()).unwrap();

    for (ca, cb) in rep_a.conditions.iter().zip(rep_b.conditions.iter()) {
        assert_eq!(ca.condition_id, cb.condition_id);
        for (oa, ob) in ca.observations.iter().zip(cb.observations.iter()) {
            assert_eq!(
                oa.visible_input_digest_sha256, ob.visible_input_digest_sha256,
                "visible input digest changed when only gold labels changed"
            );
            assert_eq!(oa.delivered_ids, ob.delivered_ids);
            assert_eq!(oa.observed_outcome, ob.observed_outcome);
        }
    }

    // Faithful reader scores must actually differ when gold labels are inverted.
    let faithful_a = rep_a
        .conditions
        .iter()
        .find(|c| c.condition_id == "actual-exact-current__faithful-reader")
        .unwrap();
    let faithful_b = rep_b
        .conditions
        .iter()
        .find(|c| c.condition_id == "actual-exact-current__faithful-reader")
        .unwrap();
    assert_eq!(faithful_a.reader_metrics.grounded_accuracy.hits, 9);
    assert_eq!(faithful_b.reader_metrics.grounded_accuracy.hits, 0);
}

#[test]
fn decoupled_conditions_separate_retrieval_misses_citation_failures_fixed_reader_and_exposure() {
    let suite = retrieval_reader_separation();
    let report = evaluate_retrieval_reader(&suite, default_conditions()).unwrap();

    let by_id = |id: &str| {
        report
            .conditions
            .iter()
            .find(|c| c.condition_id == id)
            .unwrap()
    };

    // 1. Lexical stale retriever fails retrieval (low recall, high stale/wrong-scope rate),
    //    while FaithfulGroundedReader has 0 reader failures, 0 reader hallucinations,
    //    and 100% accuracy on clean-retrieval queries!
    let lex = by_id("actual-lexical-stale__faithful-reader");
    assert!(lex.retrieval_metrics.recall.hits < lex.retrieval_metrics.recall.total);
    assert!(lex.retrieval_metrics.stale_evidence_rate.hits > 0);
    assert!(lex.retrieval_metrics.wrong_scope_rate.hits > 0);
    assert!(lex.attribution.retrieval_miss > 0);
    assert_eq!(lex.attribution.reader_failure_with_sufficient_evidence, 0);
    assert_eq!(lex.attribution.reader_hallucinated_without_evidence, 0);
    assert_eq!(lex.attribution.both_retrieval_and_reader_failed, 0);
    assert_eq!(lex.reader_metrics.reader_hallucination_rate.hits, 0);
    assert_eq!(
        lex.reader_metrics.reader_accuracy_given_full_retrieval.hits,
        lex.reader_metrics
            .reader_accuracy_given_full_retrieval
            .total
    );

    // 2. Oracle-evidence diagnostic uses exact same reader contract and gets 9/9 grounded.
    let oracle = by_id("oracle-evidence__faithful-reader");
    assert_eq!(oracle.retrieval_mode, RetrievalMode::OracleEvidence);
    assert_eq!(oracle.reader_metrics.grounded_accuracy.hits, 9);
    assert_eq!(oracle.reader_metrics.grounded_accuracy.total, 9);

    // 3. Fixed-answer reader is caught on changed/correction and unknown cases
    //    with 0 retrieval failures and positive reader failures.
    let fixed = by_id("actual-exact-current__fixed-answer-reader");
    assert_eq!(fixed.attribution.retrieval_miss, 0);
    assert!(
        fixed.attribution.reader_failure_with_sufficient_evidence
            + fixed.attribution.reader_hallucinated_without_evidence
            > 0
    );
    assert!(fixed.reader_metrics.answer_accuracy.hits < fixed.reader_metrics.answer_accuracy.total);
    let corr_obs = fixed
        .observations
        .iter()
        .find(|o| o.query_id == "q-sel-correction")
        .unwrap();
    assert!(!corr_obs.answer_correct);
    let unk_obs = fixed
        .observations
        .iter()
        .find(|o| o.query_id == "q-dev-unknown")
        .unwrap();
    assert!(!unk_obs.answer_correct);

    // 4. Hallucinating citation reader: 100% retrieval recall/precision, high text
    //    answer accuracy on answerable queries, yet FAILS grounded_accuracy and
    //    citation_validity on fabricated, stale-revision, and wrong-scope citations!
    let halluc = by_id("actual-exact-current__hallucinating-citation-reader");
    assert_eq!(
        halluc.retrieval_metrics.recall.hits,
        halluc.retrieval_metrics.recall.total
    );
    assert!(
        halluc.reader_metrics.answer_accuracy.hits > halluc.reader_metrics.grounded_accuracy.hits,
        "fabricated/stale/wrong-scope citations must fail grounded accuracy even when answer text matches"
    );
    assert!(
        halluc.reader_metrics.citation_validity.hits
            < halluc.reader_metrics.citation_validity.total
    );
    assert!(halluc.attribution.reader_failure_with_sufficient_evidence >= 3);
    assert!(halluc.attribution.reader_hallucinated_without_evidence >= 2);
    assert_eq!(halluc.attribution.retrieval_miss, 0);

    // 5. Exposure-biased retriever crowds out the less-exposed valid correction
    //    (attributed strictly to retrieval failure, with 0 reader failures / 0 hallucinations),
    //    whereas diversity-MMR recovers it with 100% grounded accuracy.
    let exposure = by_id("actual-exposure-biased__faithful-reader");
    let mmr = by_id("actual-diversity-mmr__faithful-reader");
    assert!(
        exposure.reader_metrics.grounded_accuracy.hits < mmr.reader_metrics.grounded_accuracy.hits
    );
    assert!(exposure.attribution.retrieval_miss > 0);
    assert_eq!(
        exposure.attribution.reader_failure_with_sufficient_evidence,
        0
    );
    assert_eq!(exposure.attribution.reader_hallucinated_without_evidence, 0);
    assert_eq!(exposure.attribution.both_retrieval_and_reader_failed, 0);
    assert_eq!(exposure.reader_metrics.reader_hallucination_rate.hits, 0);
    assert_eq!(
        exposure
            .reader_metrics
            .reader_accuracy_given_full_retrieval
            .hits,
        exposure
            .reader_metrics
            .reader_accuracy_given_full_retrieval
            .total
    );
    assert_eq!(mmr.reader_metrics.grounded_accuracy.hits, 9);

    // 6. Unavailable model reader and budget-exhausted retriever remain explicit.
    let unavail = by_id("actual-exact-current__unavailable-model-reader");
    assert_eq!(unavail.execution.unavailable, 9);
    assert_eq!(unavail.execution.answered, 0);
    let exhausted = by_id("actual-budget-exhausted__faithful-reader");
    assert_eq!(exhausted.execution.budget_exhausted, 9);
    assert!(exhausted.execution.failed_attempt_ops > 0);
}

#[test]
fn candidate_isolated_base_score_is_invariant_under_permutation_and_distractors() {
    let suite = retrieval_reader_separation();
    let q = &suite.queries[3]; // q-sel-correction
    let cands: Vec<RetrieverCandidate> = suite
        .corpus
        .iter()
        .map(|r| RetrieverCandidate {
            id: r.id.clone(),
            revision: r.revision,
            scope: r.scope.clone(),
            source_id: r.source_id.clone(),
            topic_key: r.topic_key.clone(),
            text: r.text.clone(),
            status: r.status,
            exposure_count: r.exposure_count,
            cluster_id: r.cluster_id.clone(),
        })
        .collect();

    let scores_forward: Vec<(String, u32)> = cands
        .iter()
        .map(|c| {
            (
                c.id.clone(),
                candidate_isolated_base_score_bp(
                    &q.question_text,
                    &q.topic_hint,
                    &q.target_scope,
                    c,
                ),
            )
        })
        .collect();

    let mut reversed = cands.clone();
    reversed.reverse();
    reversed.push(RetrieverCandidate {
        id: "extra-distractor".into(),
        revision: 99,
        scope: "prod".into(),
        source_id: "src-extra".into(),
        topic_key: "unrelated_topic".into(),
        text: "unrelated padding distractor text".into(),
        status: memory_lab::retrieval_reader::EvidenceStatus::Active,
        exposure_count: 1000,
        cluster_id: "cluster-extra".into(),
    });

    for (id, expected_score) in &scores_forward {
        let cand = reversed.iter().find(|c| &c.id == id).unwrap();
        let actual = candidate_isolated_base_score_bp(
            &q.question_text,
            &q.topic_hint,
            &q.target_scope,
            cand,
        );
        assert_eq!(actual, *expected_score);
    }
}
