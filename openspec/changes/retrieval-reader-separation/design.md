# Design: Separate retrieval quality from reader/synthesizer quality

## Architecture

- **`src/retrieval_reader.rs` (pure functional core):**
  - `EvidenceStatus`: `Active | Superseded | Retracted | WrongScope`.
  - `EvidenceRecord`: `id`, `revision`, `scope`, `source_id`, `topic_key`, `text`, `value_token`, `status`, `is_paraphrase`, `is_distractor`, `exposure_count`, `base_relevance_bp`, `cluster_id`.
  - `RetrieverInput` (answer-blind): `query_id`, `question_text`, `target_scope`, `context_budget_records`, `context_budget_bytes`, `candidate_pool` (stripped of gold annotations).
  - `DeliveredEvidence` (reader-visible): `id`, `revision`, `scope`, `source_id`, `text` (canonical source bytes/revision).
  - `ReaderInput` (answer-blind, identical for ActualRetrieval and OracleEvidence): `query_id`, `question_text`, `target_scope`, `condition_id`, `delivered_context`, `context_budget_bytes`, `truncated`. Computes `visible_input_digest_sha256` via `crate::sha256::sha256_hex`.
  - `ReaderOutput`: `Answered { answer, uncertainty, citations }` | `Unavailable { detail }` | `BudgetExhausted { detail }` | `Error { detail }`.
  - `Citation { evidence_id, revision, scope, source_id }` verified by evaluator against the retained corpus: MUST exist, match exact `revision`, `source_id`, and `target_scope`, and MUST be `EvidenceStatus::Active` (not `Retracted` or `Superseded`, and not `WrongScope`). Any fabricated, stale, or wrong-scope citation fails `grounded_accuracy` and `citation_validity` even when answer text matches!
  - `RetrievalMode`: `ActualRetrieval | OracleEvidence`. Oracle-evidence selects only authorized `Active` source records in `target_scope` matching the query's supporting evidence IDs, packed under the exact same `context_budget_records` / `context_budget_bytes` and `ReaderInput` struct — zero expected-answer fields!
  - Decoupled metrics (`RetrievalMetrics`, `ReaderMetrics`, `FailureAttributionCounts`, `ExecutionOutcomeCounts`, `StageCostSummary`):
    - Retrieval: `recall`, `precision`, `stale_evidence_rate`, `wrong_scope_rate`, `full_coverage_rate`.
    - Reader: `answer_accuracy`, `grounded_accuracy`, `citation_validity`, `reader_accuracy_given_full_retrieval`, `reader_hallucination_rate`.
    - Observational attribution per query: `correct_grounded`, `evidence_absent_in_corpus`, `retrieval_miss`, `reader_failure_with_sufficient_evidence`, `both_retrieval_and_reader_failed`, `execution_unavailable_or_budget_exhausted`.
  - Candidate-isolated base scoring invariant: raw `base_relevance_bp` for a candidate depends only on `(query, candidate)` and is invariant under candidate-pool permutation or adding unrelated distractors.
- **`src/retrieval_reader_fixture.rs` (`retrieval-reader-separation-v1`):**
  - 9 queries spanning `Development`, `Selection`, and `Final` families covering: paraphrase, same-shape distractor with competing value, unknown, correction (with heavily exposed superseded claim vs less-exposed active correction), cross-scope copy, unsupported answer, stale direction, surviving independent support, and duplicate-paraphrase crowding-out.
- **`src/retrieval_reader_adapters.rs`:**
  - Retrievers: `LexicalStaleRetriever`, `ExactCurrentRetriever`, `ExposureBiasedRetriever`, `DiversityMmrRetriever`, `BudgetExhaustedRetriever`.
  - Readers: `FaithfulGroundedReader`, `FixedAnswerContractReader`, `HallucinatingCitationReader`, `UnavailableModelReader`.
  - 9 declared experimental conditions holding context budget fixed across arms.
- **Imperative CLI shell:** `retrieval-reader-benchmark --out NEW_DIR`.
