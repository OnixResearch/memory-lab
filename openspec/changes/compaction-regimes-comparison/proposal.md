# Compare single-action compaction with full-history and periodic compaction under matched budgets

## Why

Recent work (arXiv 2611.05306, "You don't need long context") proposes compacting agent state into a short semantic state and resetting context after every action. Those claims are the authors' own and remain unverified on changing-evidence workloads. Under matched memory and compute budgets, reset-every-action compaction may reduce peak context footprint, or it may incur repeated compaction overhead, drop early unaffected facts, retain stale retracted facts, or collapse unresolved conflicts.

This change implements Memory Lab issue #15: a deterministic, matched-budget compaction comparison suite (`compaction-regimes-v1`, preserving `correction-retraction-v1` untouched) comparing full history, periodic/threshold compaction, and single-action reset compaction on corrected facts, retracted facts, unaffected facts, missing facts, and unresolved conflicts while keeping retrieval quality and reader quality separate.

## Hypothesis

On a deterministic multi-action correction-and-retraction stream (`compaction-regimes-v1`) evaluated under identical declared memory (`max_context_bytes`, `max_active_records`) and compute (`max_total_compute_ops`) budgets:

- `full-history-budgeted` preserves exact uncompacted evidence while within the byte budget, and explicitly reports `budget_overflow_events` when raw history exceeds `max_context_bytes`.
- `single-action-lossy-reset` (negative control resetting every action with fixed-slot overwrite and no retraction tombstones) exhibits stale-fact retention, unaffected-fact loss, and conflict collapse.
- `single-action-semantic-reset` (tombstone-aware semantic compaction resetting after every action) maintains low `peak_context_bytes` and high retraction/correction fidelity at the cost of higher `total_compaction_runs` and `compaction_overhead_ops`.
- `periodic-threshold-compaction` (retaining verbatim recent actions and compacting only on threshold crossing) achieves matched correction, retraction, unaffected-fact, and conflict fidelity with lower compaction overhead than single-action reset and lower peak context than full history.
- `unavailable-model-compactor` remains explicitly reported as `Unavailable` without collapsing into semantic `Unknown`.

## What changes

- Add pure deterministic compaction comparison domain, independent replay oracle, and decoupled retrieval-vs-reader metrics (`src/compaction.rs`), canonical fixture (`src/compaction_fixture.rs`), and 5 regime arms (`src/compaction_adapters.rs`).
- Add CLI subcommand `memory-lab compaction-benchmark --out NEW_DIR` writing deterministic `inputs.json`, `results.json`, `summary.md`, and empty `COMPLETE` last.
- Add unit, budget-enforcement, retraction-fidelity, unaffected-fact-preservation, conflict-preservation, decoupled retrieval/reader, and CLI 2-run determinism tests.
- Retain deterministic evidence under `evidence/compaction-regimes-comparison/`.

## Scope and limitations

- Deterministic, model-free lab comparison of compaction regimes; quoted external paper claims are treated as hypotheses under test, not lab results.
- Preserves `correction-retraction-v1` and all prior suites byte-identically.
