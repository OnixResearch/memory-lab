# Design: Flag-and-curator vs immediate working-agent writes

## Architecture

- **`src/curator.rs` (pure functional core):**
  - `RawSourceRecord`: authoritative raw source truth (`source_id`, `key`, `op: RawSourceOp::Assert(val) | RawSourceOp::Retract(target_id)`), accessible to the background curator on cadence ticks (never silently rewritten by writers).
  - `WriterObservation`: `writer_id`, `key`, `proposed_op: WriterOp::Assert(val) | WriterOp::Retract(target_id)`, `trace_id`, `basis_note`.
  - `CuratorCheckpoint`: `id`, `raw_sources: Vec<RawSourceRecord>`, `writer_observations: Vec<WriterObservation>`, `curator_tick: bool`, `queries: Vec<CuratorQuerySpec>`.
  - `CuratorQueryCategory`: `CorrectedFact | RetractedFact | UnaffectedFact | MissingFact | DisputedMultiWriterFact`.
  - `CuratorAnswer`: `Unknown | SettledValue(String) | ExplicitConflict { values, flagged } | PendingFlagged { prior_value, flag_ids }`.
  - Independent oracle computes canonical expected state strictly from `raw_sources` and multi-writer disagreement structure (where two writers disagree without an authoritative raw-source tiebreaker, the canonical answer is `ExplicitConflict` — presenting a single settled value is scored as **false consensus**!).
  - Metrics:
    - `corrected_facts_accuracy`, `retraction_accuracy`, `unaffected_facts_accuracy`, `missing_facts_accuracy`
    - `contradiction_count`: pre-declared count of store keys holding multiple incompatible active assertions or unretired superseded assertions at query checkpoints
    - `false_consensus_count`: pre-declared count of disputed multi-writer or unverified claims returned as `SettledValue` without authoritative raw-source verification
    - `flagged_conflict_surfacing`: disputes properly surfaced via flags or `ExplicitConflict`
    - `curator_resolution_latency_checkpoints`: exact checkpoint delay between flag emission and curator reconciliation
    - `writer_ops_cost` and `curator_ops_cost`
    - `execution`: `answered`, `unavailable`, `error`.
- **`src/curator_fixture.rs` (`flag-curator-vs-direct-write-v1`):**
  - 5 checkpoints including: initial seed facts (including unaffected fact), writer-alpha correction & writer-beta retraction flags (queried BEFORE and AFTER curator tick to measure latency!), simultaneous disagreement between `writer-alpha` and `writer-beta` on a disputed policy key (both an unverified dispute where no raw source settles it AND a raw-source-settled dispute), plus a missing fact query.
- **`src/curator_adapters.rs`:**
  - `direct-write-overwrite`, `direct-write-append`, `flag-and-curator`, `unavailable-model-curator`.
- **Imperative CLI shell:** `curator-benchmark --out NEW_DIR`.
