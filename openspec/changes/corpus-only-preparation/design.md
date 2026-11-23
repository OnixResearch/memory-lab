# Design: Corpus-only preparation comparison (#9)

## Architecture

- **`src/corpus_prep.rs` (pure functional core):**
  - `RepoCorpusSnapshot`: frozen files (`path`, `content`, `symbols`, `invariants`, `dependencies`) with `corpus_digest_sha256()`.
  - `PreparationInput`: contains ONLY `corpus: RepoCorpusSnapshot`, `common_instructions: String`, and `prep_budget_ops: u64` — zero downstream questions, answers, or rubrics!
  - `FrozenStudyArtifact`: returned by Phase 1 with `prep_status` (`Succeeded | FailedBudgetOverflow | Unavailable`), `artifact_entries`, `artifact_bytes`, `prep_exploration_ops`, `prep_generation_ops`, `failed_prep_ops`, `artifact_digest_sha256`. Frozen and hashed BEFORE Phase 2 starts.
  - `Cohort`: `StudyBenchDevMechanics | LineageDisjointFinal | RetentionRegression`.
  - Preregistered inference budget grid: `[16, 32, 64, 128]` logical ops/query with preregistered uniform weights `[2500, 2500, 2500, 2500]` bps (summing to 10000 bps) and explicit missing-budget treatment (`score = 0` when a budget point is skipped or unavailable).
  - Independent verification: `ExecutableCheck` (authoritative deterministic check of candidate answer/expression against frozen repo invariants) reported separately from `RubricJudge` agreement (`exact_agreement`, `false_positive_rubric`, `false_negative_rubric`).
  - Amortization & break-even: computes amortized cost per query `(total_prep_ops + N * (load_ops + avg_query_ops)) / N` for `N in [1, 5, 10, 25, 50, 100]` and exact break-even `N*` relative to `no-preparation` at each budget point.
  - Identity binding: SHA-256 digests of corpus, instructions, study artifact, queries, and scorer. Publishes `gain | loss | inconclusive` outcome without changing defaults.
- **`src/corpus_prep_fixture.rs` (`corpus-prep-v1`):**
  - Self-contained mini-repository snapshot (6 source files with symbols, call edges, invariants, and edge cases) and 12 queries split across `StudyBenchDevMechanics` (4), `LineageDisjointFinal` (6), and `RetentionRegression` (2).
- **`src/corpus_prep_adapters.rs`:**
  - `no-preparation`, `deterministic-repo-map`, `bounded-study-notes`, `failed-prep-fallback` (negative control where prep fails and its cost is still charged), and `unavailable-frozen-llm-study` (`Unavailable`).
- **Imperative CLI shell:** `corpus-prep-benchmark --out NEW_DIR`.
