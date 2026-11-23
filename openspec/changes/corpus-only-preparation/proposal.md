# Corpus-only preparation comparison with amortized cost curves (#9)

## Why

StudyBench and Machine Studying ask whether studying a repository corpus before seeing downstream questions yields higher accuracy at matched per-query inference budgets while keeping the original corpus accessible. Evaluating this honestly requires:
1. Strict two-phase isolation: Phase 1 (preparation) sees ONLY the frozen corpus snapshot and common instructions—never downstream questions, answers, or grading rubrics—and freezes/hashes its output before Phase 2 begins.
2. Transient-state reset between downstream queries while retaining only the declared study artifact and equal corpus access across all arms.
3. Full cost accounting charging exploration, note generation, failed preparation, loading, and all query work, reporting full accuracy-vs-observed-cost curves, preregistered weighted expertise, amortized cost at declared query counts (`N`), and measured break-even query count `N*`.
4. Separating StudyBench-shaped development qualification examples from a lineage-disjoint final cohort, and separating independent executable verification from rubric-judge agreement.

This change implements Memory Lab issue #9 (`corpus-prep-v1`).

## What changes

- Add pure deterministic two-phase corpus-only preparation domain, SHA-256 artifact binding, preregistered inference-budget grid, independent executable verifier + rubric-judge agreement tracker, and amortization/break-even analyzer (`src/corpus_prep.rs`), authored repository snapshot + disjoint dev/final/regression cohorts (`src/corpus_prep_fixture.rs`), and 5 preparation arms (`src/corpus_prep_adapters.rs`).
- Add CLI subcommand `memory-lab corpus-prep-benchmark --out NEW_DIR` writing deterministic `inputs.json`, `results.json`, `summary.md`, and empty `COMPLETE` last.
- Add tests for zero question/gold leakage into Phase 1, artifact hash invariance, failed-prep cost accounting, amortization & break-even math, executable-vs-rubric separation, and CLI 2-run determinism.
- Retain deterministic evidence under `evidence/corpus-only-preparation/`.
