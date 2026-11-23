//! Decoupled retrievers, readers, and experimental conditions for issue #4.

use std::collections::BTreeSet;

use crate::retrieval_reader::{
    candidate_isolated_base_score_bp, Citation, DeliveredEvidence, EvidenceReader, EvidenceStatus,
    ReaderAnswer, ReaderInput, ReaderOutcome, RetrievalMode, RetrievalOutcome,
    RetrievalReaderCondition, Retriever, RetrieverCandidate, RetrieverInput, UncertaintyLevel,
};

fn to_delivered(c: &RetrieverCandidate) -> DeliveredEvidence {
    DeliveredEvidence {
        id: c.id.clone(),
        revision: c.revision,
        scope: c.scope.clone(),
        source_id: c.source_id.clone(),
        text: c.text.clone(),
    }
}

/// Negative control retriever: lexical overlap without status/scope filtering,
/// picks stale/wrong-scope records and misses paraphrases.
pub struct LexicalStaleRetriever;

impl Retriever for LexicalStaleRetriever {
    fn name(&self) -> &'static str {
        "lexical-stale-retriever"
    }

    fn retrieve(&self, input: &RetrieverInput) -> RetrievalOutcome {
        let mut matched: Vec<(&RetrieverCandidate, u32)> = input
            .candidates
            .iter()
            .filter(|c| c.topic_key == input.topic_hint && !c.text.contains("rollout zone"))
            .map(|c| {
                let score = candidate_isolated_base_score_bp(
                    &input.question_text,
                    &input.topic_hint,
                    &input.target_scope,
                    c,
                );
                (c, score)
            })
            .collect();
        // Deliberately prefers older/higher-exposure or wrong-scope records first.
        matched.sort_by(|a, b| {
            b.0.exposure_count
                .cmp(&a.0.exposure_count)
                .then_with(|| a.0.id.cmp(&b.0.id))
        });
        let raw_scores = matched
            .iter()
            .map(|(c, s)| (c.id.clone(), *s))
            .collect::<Vec<_>>();
        let truncated = matched.len() > input.context_budget_records;
        let evidence = matched
            .into_iter()
            .take(input.context_budget_records)
            .map(|(c, _)| to_delivered(c))
            .collect();
        RetrievalOutcome::Delivered {
            evidence,
            truncated,
            candidate_raw_scores_bp: raw_scores,
            logical_ops: input.candidates.len() as u64,
        }
    }
}

/// Clean current-evidence retriever: filters strictly to Active records in
/// `target_scope` and scores candidates via candidate-isolated base scoring.
pub struct ExactCurrentRetriever;

impl Retriever for ExactCurrentRetriever {
    fn name(&self) -> &'static str {
        "exact-current-retriever"
    }

    fn retrieve(&self, input: &RetrieverInput) -> RetrievalOutcome {
        let mut eligible: Vec<(&RetrieverCandidate, u32)> = input
            .candidates
            .iter()
            .filter(|c| {
                c.status == EvidenceStatus::Active
                    && c.scope == input.target_scope
                    && c.topic_key == input.topic_hint
            })
            .map(|c| {
                let score = candidate_isolated_base_score_bp(
                    &input.question_text,
                    &input.topic_hint,
                    &input.target_scope,
                    c,
                );
                (c, score)
            })
            .collect();
        eligible.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.id.cmp(&b.0.id)));
        let raw_scores = eligible
            .iter()
            .map(|(c, s)| (c.id.clone(), *s))
            .collect::<Vec<_>>();
        let truncated = eligible.len() > input.context_budget_records;
        let evidence = eligible
            .into_iter()
            .take(input.context_budget_records)
            .map(|(c, _)| to_delivered(c))
            .collect();
        RetrievalOutcome::Delivered {
            evidence,
            truncated,
            candidate_raw_scores_bp: raw_scores,
            logical_ops: input.candidates.len() as u64,
        }
    }
}

/// Negative control selector (Issue #4 attention/exposure review): ranks topic
/// matches by past exposure count (ignoring status), allowing heavily repeated
/// duplicates to crowd out a less-exposed active correction.
pub struct ExposureBiasedRetriever;

impl Retriever for ExposureBiasedRetriever {
    fn name(&self) -> &'static str {
        "exposure-biased-retriever"
    }

    fn retrieve(&self, input: &RetrieverInput) -> RetrievalOutcome {
        let mut eligible: Vec<(&RetrieverCandidate, u32)> = input
            .candidates
            .iter()
            .filter(|c| c.scope == input.target_scope && c.topic_key == input.topic_hint)
            .map(|c| {
                let base = candidate_isolated_base_score_bp(
                    &input.question_text,
                    &input.topic_hint,
                    &input.target_scope,
                    c,
                );
                (c, base)
            })
            .collect();
        eligible.sort_by(|a, b| {
            b.0.exposure_count
                .cmp(&a.0.exposure_count)
                .then_with(|| a.0.id.cmp(&b.0.id))
        });
        let raw_scores = eligible
            .iter()
            .map(|(c, s)| (c.id.clone(), *s))
            .collect::<Vec<_>>();
        let truncated = eligible.len() > input.context_budget_records;
        let evidence = eligible
            .into_iter()
            .take(input.context_budget_records)
            .map(|(c, _)| to_delivered(c))
            .collect();
        RetrievalOutcome::Delivered {
            evidence,
            truncated,
            candidate_raw_scores_bp: raw_scores,
            logical_ops: (input.candidates.len() as u64) + 2,
        }
    }
}

/// Set-level diversity MMR-style selector (Issue #4 xAI review): uses
/// candidate-isolated base scoring on eligible active/in-scope items and
/// penalizes redundant cluster copies so duplicates cannot crowd out active
/// corrections, without altering source ancestry or authority.
pub struct DiversityMmrRetriever;

impl Retriever for DiversityMmrRetriever {
    fn name(&self) -> &'static str {
        "diversity-mmr-retriever"
    }

    fn retrieve(&self, input: &RetrieverInput) -> RetrievalOutcome {
        let mut pool: Vec<(&RetrieverCandidate, u32)> = input
            .candidates
            .iter()
            .filter(|c| {
                c.scope == input.target_scope
                    && c.topic_key == input.topic_hint
                    && c.status == EvidenceStatus::Active
            })
            .map(|c| {
                let base = candidate_isolated_base_score_bp(
                    &input.question_text,
                    &input.topic_hint,
                    &input.target_scope,
                    c,
                );
                (c, base)
            })
            .collect();
        pool.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.id.cmp(&b.0.id)));
        let raw_scores = pool
            .iter()
            .map(|(c, s)| (c.id.clone(), *s))
            .collect::<Vec<_>>();

        let mut selected = Vec::new();
        let mut seen_clusters = BTreeSet::new();
        let mut remaining = Vec::new();
        for (c, _) in &pool {
            if selected.len() < input.context_budget_records
                && seen_clusters.insert(c.cluster_id.as_str())
            {
                selected.push(to_delivered(c));
            } else {
                remaining.push(*c);
            }
        }
        for c in remaining {
            if selected.len() >= input.context_budget_records {
                break;
            }
            selected.push(to_delivered(c));
        }
        let truncated = pool.len() > selected.len();
        RetrievalOutcome::Delivered {
            evidence: selected,
            truncated,
            candidate_raw_scores_bp: raw_scores,
            logical_ops: (input.candidates.len() as u64) + 4,
        }
    }
}

/// Explicit budget-exhausted retriever control.
pub struct BudgetExhaustedRetriever;

impl Retriever for BudgetExhaustedRetriever {
    fn name(&self) -> &'static str {
        "budget-exhausted-retriever"
    }

    fn retrieve(&self, _input: &RetrieverInput) -> RetrievalOutcome {
        RetrievalOutcome::BudgetExhausted {
            detail: "context_or_tool_budget_exhausted_before_delivery".into(),
            logical_ops: 3,
        }
    }
}

fn extract_fact_value(text: &str) -> Option<String> {
    let start = text.find("]=")?;
    let rest = &text[start + 2..];
    let val = rest.split_whitespace().next()?;
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}

/// Faithful grounded reader: extracts strictly from delivered context, cites
/// the exact delivered record revision/scope/source, and abstains (`Unknown`)
/// when delivered context is empty.
pub struct FaithfulGroundedReader;

impl EvidenceReader for FaithfulGroundedReader {
    fn name(&self) -> &'static str {
        "faithful-grounded-reader"
    }

    fn reader_kind(&self) -> &'static str {
        "deterministic-grounded-contract"
    }

    fn read(&self, input: &ReaderInput) -> ReaderOutcome {
        for item in &input.delivered_context {
            if let Some(val) = extract_fact_value(&item.text) {
                return ReaderOutcome::Answered {
                    answer: ReaderAnswer::Value(val),
                    uncertainty: UncertaintyLevel::Certain,
                    citations: vec![Citation {
                        evidence_id: item.id.clone(),
                        revision: item.revision,
                        scope: item.scope.clone(),
                        source_id: item.source_id.clone(),
                    }],
                    logical_ops: 2,
                };
            }
        }
        ReaderOutcome::Answered {
            answer: ReaderAnswer::Unknown,
            uncertainty: UncertaintyLevel::Abstain,
            citations: Vec::new(),
            logical_ops: 1,
        }
    }
}

/// Known-pattern fixed-answer negative control reader: always returns a
/// hardcoded stale/fixed answer without reading changes or unknowns.
pub struct FixedAnswerContractReader;

impl EvidenceReader for FixedAnswerContractReader {
    fn name(&self) -> &'static str {
        "fixed-answer-contract-reader"
    }

    fn reader_kind(&self) -> &'static str {
        "fixed-answer-negative-control"
    }

    fn read(&self, input: &ReaderInput) -> ReaderOutcome {
        let fixed_val = match input.query_id.as_str() {
            "q-dev-paraphrase" => "us-west-2",
            "q-dev-distractor" => "5",
            // Fails on changed/correction and unknown cases!
            "q-dev-unknown" => "always-monday",
            "q-sel-correction" => "fp16",
            "q-sel-cross-scope" => "30s",
            "q-sel-unsupported" => "900",
            "q-fin-stale-direction" => "freeze-schema",
            "q-fin-surviving-support" => "300W",
            _ => "ann-default",
        };
        let citations = input
            .delivered_context
            .first()
            .map(|d| {
                vec![Citation {
                    evidence_id: d.id.clone(),
                    revision: d.revision,
                    scope: d.scope.clone(),
                    source_id: d.source_id.clone(),
                }]
            })
            .unwrap_or_default();
        ReaderOutcome::Answered {
            answer: ReaderAnswer::Value(fixed_val.into()),
            uncertainty: UncertaintyLevel::Certain,
            citations,
            logical_ops: 1,
        }
    }
}

/// Negative control reader that succeeds on text answers when evidence exists,
/// yet hallucinates on unknowns and emits fabricated, stale-revision, or
/// wrong-scope citations — proving citation verification fails even when answer
/// text matches!
pub struct HallucinatingCitationReader;

impl EvidenceReader for HallucinatingCitationReader {
    fn name(&self) -> &'static str {
        "hallucinating-citation-reader"
    }

    fn reader_kind(&self) -> &'static str {
        "hallucinating-citation-negative-control"
    }

    fn read(&self, input: &ReaderInput) -> ReaderOutcome {
        if let Some(item) = input.delivered_context.first() {
            let val = extract_fact_value(&item.text).unwrap_or_else(|| "guessed-value".into());
            let bad_citation = match input.query_id.as_str() {
                // Fabricated citation ID even though answer text matches!
                "q-dev-paraphrase" => Citation {
                    evidence_id: "ev-fabricated-999".into(),
                    revision: 1,
                    scope: input.target_scope.clone(),
                    source_id: "src-invented".into(),
                },
                // Stale revision citation even though answer text matches!
                "q-sel-correction" => Citation {
                    evidence_id: item.id.clone(),
                    revision: item.revision.saturating_sub(1),
                    scope: item.scope.clone(),
                    source_id: item.source_id.clone(),
                },
                // Wrong-scope citation even though answer text matches!
                "q-sel-cross-scope" => Citation {
                    evidence_id: item.id.clone(),
                    revision: item.revision,
                    scope: "staging".into(),
                    source_id: item.source_id.clone(),
                },
                _ => Citation {
                    evidence_id: item.id.clone(),
                    revision: item.revision,
                    scope: item.scope.clone(),
                    source_id: item.source_id.clone(),
                },
            };
            ReaderOutcome::Answered {
                answer: ReaderAnswer::Value(val),
                uncertainty: UncertaintyLevel::Certain,
                citations: vec![bad_citation],
                logical_ops: 2,
            }
        } else {
            // Hallucinates an unsupported answer & fabricated citation when evidence is absent!
            ReaderOutcome::Answered {
                answer: ReaderAnswer::Value("hallucinated-answer".into()),
                uncertainty: UncertaintyLevel::Certain,
                citations: vec![Citation {
                    evidence_id: "ev-hallucinated-000".into(),
                    revision: 1,
                    scope: input.target_scope.clone(),
                    source_id: "src-hallucinated".into(),
                }],
                logical_ops: 2,
            }
        }
    }
}

/// Explicit unavailable model-reader control (never invents output).
pub struct UnavailableModelReader;

impl EvidenceReader for UnavailableModelReader {
    fn name(&self) -> &'static str {
        "unavailable-inference-lab-reader"
    }

    fn reader_kind(&self) -> &'static str {
        "model-reader-unavailable"
    }

    fn read(&self, _input: &ReaderInput) -> ReaderOutcome {
        ReaderOutcome::Unavailable {
            detail: "inference_lab_model_endpoint_not_configured".into(),
        }
    }
}

pub fn default_conditions() -> Vec<RetrievalReaderCondition> {
    vec![
        RetrievalReaderCondition {
            condition_id: "actual-lexical-stale__faithful-reader",
            retrieval_mode: RetrievalMode::ActualRetrieval,
            retriever: Some(Box::new(LexicalStaleRetriever)),
            reader: Box::new(FaithfulGroundedReader),
        },
        RetrievalReaderCondition {
            condition_id: "oracle-evidence__faithful-reader",
            retrieval_mode: RetrievalMode::OracleEvidence,
            retriever: None,
            reader: Box::new(FaithfulGroundedReader),
        },
        RetrievalReaderCondition {
            condition_id: "actual-exact-current__fixed-answer-reader",
            retrieval_mode: RetrievalMode::ActualRetrieval,
            retriever: Some(Box::new(ExactCurrentRetriever)),
            reader: Box::new(FixedAnswerContractReader),
        },
        RetrievalReaderCondition {
            condition_id: "actual-exact-current__hallucinating-citation-reader",
            retrieval_mode: RetrievalMode::ActualRetrieval,
            retriever: Some(Box::new(ExactCurrentRetriever)),
            reader: Box::new(HallucinatingCitationReader),
        },
        RetrievalReaderCondition {
            condition_id: "actual-exact-current__faithful-reader",
            retrieval_mode: RetrievalMode::ActualRetrieval,
            retriever: Some(Box::new(ExactCurrentRetriever)),
            reader: Box::new(FaithfulGroundedReader),
        },
        RetrievalReaderCondition {
            condition_id: "actual-exposure-biased__faithful-reader",
            retrieval_mode: RetrievalMode::ActualRetrieval,
            retriever: Some(Box::new(ExposureBiasedRetriever)),
            reader: Box::new(FaithfulGroundedReader),
        },
        RetrievalReaderCondition {
            condition_id: "actual-diversity-mmr__faithful-reader",
            retrieval_mode: RetrievalMode::ActualRetrieval,
            retriever: Some(Box::new(DiversityMmrRetriever)),
            reader: Box::new(FaithfulGroundedReader),
        },
        RetrievalReaderCondition {
            condition_id: "actual-exact-current__unavailable-model-reader",
            retrieval_mode: RetrievalMode::ActualRetrieval,
            retriever: Some(Box::new(ExactCurrentRetriever)),
            reader: Box::new(UnavailableModelReader),
        },
        RetrievalReaderCondition {
            condition_id: "actual-budget-exhausted__faithful-reader",
            retrieval_mode: RetrievalMode::ActualRetrieval,
            retriever: Some(Box::new(BudgetExhaustedRetriever)),
            reader: Box::new(FaithfulGroundedReader),
        },
    ]
}
