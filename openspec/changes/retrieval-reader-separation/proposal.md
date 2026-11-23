# Separate retrieval quality from reader/synthesizer quality with answer-blind comparison conditions

## Why

When a memory-backed answer fails, aggregate end-to-end accuracy cannot tell whether the required evidence was absent from the corpus, missed or contaminated during retrieval, or misread/hallucinated by the reader/synthesizer. Moreover, if expected labels leak into reader or retriever inputs, or if invalid/stale/wrong-scope citations are ignored whenever answer text happens to match, experimental comparisons lose validity.

This change implements Memory Lab issue #4: decoupled, answer-blind retrieval and reader/synthesizer experimental conditions (`retrieval-reader-separation-v1`) with actual-retrieval and oracle-evidence diagnostic arms, citation verification against retained source bytes/revisions, visible-input SHA-256 digests, candidate-isolated scoring and diversity/exposure controls, explicit unavailable/budget-exhausted outcomes, and separate retrieval vs reader metrics.

## Hypothesis

On a deterministic suite (`retrieval-reader-separation-v1`) covering paraphrases, same-shape distractors with competing values, unknowns, corrections, cross-scope copies, unsupported answers, stale directions, and surviving independent support across separate `development`, `selection`, and `final` families:

- `lexical-stale-retriever + faithful-reader` will expose retrieval misses and stale/wrong-scope evidence contamination while maintaining high reader accuracy on queries where retrieval succeeds.
- `oracle-evidence + faithful-reader` (using the exact same `ReaderInput` contract and context budget, exposing only authorized source evidence with zero expected-answer fields) will diagnose whether failures belong to retrieval or reading.
- `exact-current-retriever + fixed-answer-reader` will be caught on changed/correction and unknown cases.
- `exact-current-retriever + hallucinating-citation-reader` will achieve full retrieval recall/precision while failing grounded accuracy and citation validity due to fabricated, stale, and wrong-scope citations and hallucinated answers on unknown/unsupported queries.
- `exposure-biased-retriever + faithful-reader` will show exposure-driven crowding-out of a less-exposed valid correction, while `diversity-mmr-retriever + faithful-reader` will preserve the correction via candidate-isolated base scoring plus set-level diversity without altering source provenance or independence.
- `exact-current-retriever + unavailable-model-reader` and `budget-exhausted-retriever + faithful-reader` will explicitly preserve `Unavailable` and `BudgetExhausted` outcomes distinctly from semantic `Unknown`.
- Mutating evaluator-only gold labels will alter scores without changing any retriever/reader-visible input SHA-256 digest or frozen deterministic output.

## What changes

- Add pure deterministic retrieval/reader separation domain (`src/retrieval_reader.rs`), canonical fixture (`src/retrieval_reader_fixture.rs`), and decoupled retrievers/readers/conditions (`src/retrieval_reader_adapters.rs`).
- Add CLI subcommand `memory-lab retrieval-reader-benchmark --out NEW_DIR` writing deterministic `inputs.json`, `results.json`, `summary.md`, and an empty `COMPLETE` marker last.
- Add unit, label-blindness digest, citation-failure, fixed-answer-reader, oracle-contract, permutation/candidate-isolation, unavailable/budget-exhaustion, and CLI determinism tests.
- Retain deterministic evidence under `evidence/retrieval-reader-separation/`.

## Scope and limitations

- In-process type boundaries establish protocol separation, not hostile-adapter OS containment.
- Synthetic controls qualify decoupled retrieval/reader experimental plumbing, negative controls, and attribution counters; live Mneme/Inference Lab model comparisons require pinned producer adapters.
- Preserves all prior suites byte-identically with zero external crate dependencies.
