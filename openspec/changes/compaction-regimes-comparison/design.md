# Design: Single-action vs full-history and periodic/threshold compaction

## Architecture

- **`src/compaction.rs` (pure functional core):**
  - `CompactionBudget`: `max_context_bytes: usize`, `max_active_records: usize`, `max_total_compute_ops: u64`, `threshold_bytes: usize`. Held identical across all arms.
  - `CompactionEvent`: `Assert { id, key, value, payload_bytes }` | `Retract { id }` | `NoiseAction { id, summary, payload_bytes }` (action trace noise simulating tool output volume that triggers context growth and threshold/reset compaction).
  - `CompactionQueryCategory`: `CorrectedFact | RetractedFact | UnaffectedFact | MissingFact | ConflictFact`.
  - Independent event-replay oracle computes expected `(Answer, required_active_ids)` strictly from raw event history without touching any compactor state.
  - Decoupled retrieval + fixed reader evaluation: each compaction arm exposes `retrieve(key) -> CompactionRetrievalResult` (returning delivered active/summary records from its compacted state, plus `BudgetOverflow` or `Unavailable`), and a fixed deterministic `CompactionReader` reads ONLY the delivered compacted context — keeping retrieval/compaction coverage separate from reader correctness!
  - Metrics:
    - `corrected_facts_accuracy`, `retraction_fidelity`, `stale_fact_retention` (lower is better), `unaffected_facts_accuracy`, `missing_facts_accuracy`, `conflict_preservation`
    - Decoupled quality: `retrieval_coverage`, `reader_accuracy_given_coverage`
    - Budget & overhead: `peak_context_bytes`, `total_compaction_runs`, `compaction_overhead_ops`, `total_compute_ops`, `budget_overflow_events`
    - Execution status counts (`answered`, `budget_overflow`, `unavailable`).
- **`src/compaction_fixture.rs` (`compaction-regimes-v1`):**
  - 6 action checkpoints with early unaffected facts, multi-step corrections, retractions, noise action traces exceeding `max_context_bytes` for raw full-history, and an unresolved conflict.
- **`src/compaction_adapters.rs`:**
  - `full-history-budgeted`, `single-action-lossy-reset`, `single-action-semantic-reset`, `periodic-threshold-compaction`, `unavailable-model-compactor`.
- **Imperative CLI shell:** `compaction-benchmark --out NEW_DIR`.
