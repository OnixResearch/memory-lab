# Retrieval and reader separation requirements

## ADDED Requirements

### Requirement: Answer-blind input separation and identical oracle-evidence reader contract

Retriever and reader inputs SHALL exclude expected answers, gold evidence labels, future events, and private scoring annotations. Oracle-evidence diagnostic conditions SHALL use the exact same `ReaderInput` type and context budget, exposing only authorized source evidence.

#### Scenario: Changing gold labels alters scores without altering visible input digests or reader outputs

- **GIVEN** two evaluations of `retrieval-reader-separation-v1` where ONLY evaluator-owned `expected_answer` and `hidden_gold_label` are mutated
- **WHEN** evaluated by the harness
- **THEN** every query's `visible_input_digest_sha256`, `delivered_context`, and deterministic `ReaderOutput` SHALL remain byte-identical while evaluator accuracy scores change

### Requirement: Decoupled retrieval and reader metrics with strict citation verification

The harness SHALL report retrieval recall, retrieval precision, stale-evidence rate, wrong-scope rate, and full-coverage rate separately from reader answer accuracy, grounded accuracy, citation validity, reader accuracy conditioned on full retrieval, and hallucination rate.

#### Scenario: Fabricated, stale, or wrong-scope citations fail even when answer text matches

- **GIVEN** a reader that outputs the correct answer string while citing a fabricated ID, a retracted/superseded revision, or a wrong-scope copy
- **WHEN** scored by the evaluator
- **THEN** `citation_validity` and `grounded_accuracy` SHALL fail that query and classify it as a reader failure despite full retrieval coverage

#### Scenario: Fixed-answer reader, exposure bias, and unavailable/budget-exhausted conditions remain explicit

- **GIVEN** `FixedAnswerContractReader`, `ExposureBiasedRetriever`, `DiversityMmrRetriever`, `UnavailableModelReader`, and `BudgetExhaustedRetriever`
- **WHEN** evaluated on `retrieval-reader-separation-v1`
- **THEN** `FixedAnswerContractReader` SHALL fail on correction and unknown cases, `ExposureBiasedRetriever` SHALL crowd out the less-exposed valid correction while `DiversityMmrRetriever` recovers it, and `Unavailable` / `BudgetExhausted` outcomes SHALL remain strictly distinct from semantic `Unknown`
