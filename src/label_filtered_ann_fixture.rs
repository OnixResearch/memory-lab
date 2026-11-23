//! Deterministic fixture for DYLAN label-filtered ANN comparison (issue #10).
//! Exercises Mneme 512-chunk feasibility gate (NO-GO) plus a synthetic scaling
//! corpus covering containment, overlap, equality, nested AND/OR, absent label,
//! fewer-than-k, empty eligible set, skewed/overlapping labels, and fixed-live-size
//! churn with new-label insertions.

use std::collections::BTreeSet;

use crate::label_filtered_ann::{
    AnnChunk, AnnQuerySpec, ChurnMutation, FeasibilityGateSpec, FilterRegimeKind,
    LabelFilteredAnnSuite, LabelPredicate, LABEL_FILTERED_ANN_SUITE_ID, MNEME_EXACT_CHUNK_LIMIT,
};

fn labels(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

pub fn label_filtered_ann_suite() -> LabelFilteredAnnSuite {
    // Deterministic 48-chunk synthetic corpus with skewed & overlapping labels
    // across 16 documents (explicitly labeled as a synthetic scaling test!).
    let mut initial_chunks = Vec::with_capacity(48);
    for i in 0..48usize {
        let doc_idx = i / 3;
        let mut lset = BTreeSet::new();
        // Zipfian skewed label distribution:
        // "common" on 36/48, "tier-a" on 20/48, "rust" on 14/48, "security" on 8/48,
        // "rare-audit" on 4/48, "singleton-only" on 2/48.
        if i % 4 != 3 {
            lset.insert("common".into());
        }
        if i < 20 {
            lset.insert("tier-a".into());
        }
        if i % 3 == 0 {
            lset.insert("rust".into());
        }
        if i % 6 == 0 {
            lset.insert("security".into());
        }
        if i % 12 == 0 {
            lset.insert("rare-audit".into());
        }
        if i == 5 || i == 29 {
            lset.insert("singleton-only".into());
        }
        // Deterministic 4D non-zero vectors spanning distinct angular sectors.
        let v0 = ((i as i32 * 37) % 100) + 10;
        let v1 = ((i as i32 * 53 + 17) % 100) + 10;
        let v2 = ((i as i32 * 29 + 41) % 100) + 10;
        let v3 = ((i as i32 * 71 + 7) % 100) + 10;
        initial_chunks.push(AnnChunk {
            chunk_id: format!("chk-{i:03}"),
            doc_id: format!("doc-{doc_idx:02}"),
            scope: "prod".into(),
            labels: lset,
            vector: [v0, v1, v2, v3],
            citation_relevant: i % 2 == 0,
        });
    }

    // Fixed-live-size turnover churn: delete 8 chunks (creating tombstones) and
    // insert 8 fresh chunks carrying out-of-order new labels ("churn-new-x", "churn-new-y").
    let mut churn_mutations = Vec::new();
    for i in 0..8usize {
        churn_mutations.push(ChurnMutation::DeleteChunk {
            chunk_id: format!("chk-{:03}", i * 5),
        });
    }
    for j in 0..8usize {
        let mut lset = labels(&["common", "churn-new-x"]);
        if j % 2 == 0 {
            lset.insert("churn-new-y".into());
        }
        churn_mutations.push(ChurnMutation::InsertChunk(AnnChunk {
            chunk_id: format!("chk-new-{j:02}"),
            doc_id: format!("doc-new-{:02}", j / 2),
            scope: "prod".into(),
            labels: lset,
            vector: [
                90 - (j as i32 * 5),
                20 + (j as i32 * 8),
                50 + (j as i32 * 4),
                30 + (j as i32 * 6),
            ],
            citation_relevant: true,
        }));
    }

    let queries = vec![
        AnnQuerySpec {
            query_id: "aq-1-containment".into(),
            regime: FilterRegimeKind::SelectiveContainment,
            target_scope: "prod".into(),
            predicate: LabelPredicate::ContainsAll(vec!["rust".into(), "security".into()]),
            query_vector: [85, 45, 70, 30],
            phase_is_post_churn: false,
            hidden_gold_note: "containment-rust-security".into(),
        },
        AnnQuerySpec {
            query_id: "aq-2-overlap".into(),
            regime: FilterRegimeKind::OverlapAny,
            target_scope: "prod".into(),
            predicate: LabelPredicate::OverlapAny(vec!["rare-audit".into(), "security".into()]),
            query_vector: [40, 80, 55, 65],
            phase_is_post_churn: false,
            hidden_gold_note: "overlap-rare-or-sec".into(),
        },
        AnnQuerySpec {
            query_id: "aq-3-equality".into(),
            regime: FilterRegimeKind::ExactEquality,
            target_scope: "prod".into(),
            predicate: LabelPredicate::ExactEq(vec![
                "common".into(),
                "tier-a".into(),
                "singleton-only".into(),
            ]),
            query_vector: [60, 60, 60, 60],
            phase_is_post_churn: false,
            hidden_gold_note: "exact-eq-singleton".into(),
        },
        AnnQuerySpec {
            query_id: "aq-4-nested-and-or".into(),
            regime: FilterRegimeKind::NestedAndOr,
            target_scope: "prod".into(),
            predicate: LabelPredicate::And(
                Box::new(LabelPredicate::ContainsAll(vec!["common".into()])),
                Box::new(LabelPredicate::Or(
                    Box::new(LabelPredicate::ContainsAll(vec!["rare-audit".into()])),
                    Box::new(LabelPredicate::ContainsAll(vec![
                        "tier-a".into(),
                        "rust".into(),
                    ])),
                )),
            ),
            query_vector: [75, 50, 40, 85],
            phase_is_post_churn: false,
            hidden_gold_note: "nested-and-or".into(),
        },
        AnnQuerySpec {
            query_id: "aq-5-absent-label".into(),
            regime: FilterRegimeKind::AbsentLabel,
            target_scope: "prod".into(),
            predicate: LabelPredicate::ContainsAll(vec!["nonexistent-label-zzz".into()]),
            query_vector: [50, 50, 50, 50],
            phase_is_post_churn: false,
            hidden_gold_note: "absent-label-empty".into(),
        },
        AnnQuerySpec {
            query_id: "aq-6-fewer-than-k".into(),
            regime: FilterRegimeKind::FewerThanK,
            target_scope: "prod".into(),
            predicate: LabelPredicate::ContainsAll(vec!["singleton-only".into()]),
            query_vector: [30, 90, 20, 70],
            phase_is_post_churn: false,
            hidden_gold_note: "only-2-eligible-chunks".into(),
        },
        AnnQuerySpec {
            query_id: "aq-7-empty-wrong-scope".into(),
            regime: FilterRegimeKind::EmptyEligibleSet,
            target_scope: "staging".into(),
            predicate: LabelPredicate::ContainsAll(vec!["common".into()]),
            query_vector: [50, 50, 50, 50],
            phase_is_post_churn: false,
            hidden_gold_note: "empty-eligible-scope".into(),
        },
        AnnQuerySpec {
            query_id: "aq-8-skewed-overlapping".into(),
            regime: FilterRegimeKind::SkewedOverlapping,
            target_scope: "prod".into(),
            predicate: LabelPredicate::ContainsAll(vec!["common".into(), "tier-a".into()]),
            query_vector: [90, 25, 65, 45],
            phase_is_post_churn: false,
            hidden_gold_note: "skewed-common-tier-a".into(),
        },
        // Post-churn queries exercising tombstones + out-of-order new labels!
        AnnQuerySpec {
            query_id: "aq-9-post-churn-new-label".into(),
            regime: FilterRegimeKind::PostChurnNewLabel,
            target_scope: "prod".into(),
            predicate: LabelPredicate::ContainsAll(vec![
                "churn-new-x".into(),
                "churn-new-y".into(),
            ]),
            query_vector: [82, 32, 56, 40],
            phase_is_post_churn: true,
            hidden_gold_note: "post-churn-new-labels".into(),
        },
        AnnQuerySpec {
            query_id: "aq-10-post-churn-containment".into(),
            regime: FilterRegimeKind::SelectiveContainment,
            target_scope: "prod".into(),
            predicate: LabelPredicate::ContainsAll(vec!["rust".into(), "security".into()]),
            query_vector: [85, 45, 70, 30],
            phase_is_post_churn: true,
            hidden_gold_note: "post-churn-after-deletes".into(),
        },
    ];

    LabelFilteredAnnSuite {
        id: LABEL_FILTERED_ANN_SUITE_ID.into(),
        feasibility_spec: FeasibilityGateSpec {
            mneme_exact_chunk_limit: MNEME_EXACT_CHUNK_LIMIT,
            predeclared_min_crossover_chunks: 2048,
            predeclared_min_recall_bp: 9500,
            predeclared_min_speedup_pct: 200,
        },
        is_synthetic_scaling_test: true,
        top_k: 4,
        doc_top_k: 3,
        concurrent_readers: 4,
        initial_chunks,
        churn_mutations,
        queries,
    }
}
