# Design: DYLAN label-filtered ANN comparison (#10)

## Architecture

- **`src/label_filtered_ann.rs` (pure functional core):**
  - `FeasibilityGate`: evaluates Mneme's current `MNEME_EXACT_CHUNK_LIMIT = 512` against predeclared crossover threshold (`min_chunks_for_ann_crossover = 2048`, `min_recall_at_k_bp = 9500`, `min_speedup_factor_pct = 200`). Records explicit `FeasibilityVerdict::NoGo` for the 512-chunk Mneme production scope, while running a separate `synthetic_scaling_corpus` (explicitly marked `is_synthetic_scaling_test = true`, NOT a Mneme production claim).
  - `LabelPredicate`: `ContainsAll(Vec<String>)` | `OverlapAny(Vec<String>)` | `ExactEq(Vec<String>)` | `And(Box<LabelPredicate>, Box<LabelPredicate>)` | `Or(Box<LabelPredicate>, Box<LabelPredicate>)`.
  - Exact filtered oracle: computes `exact-f64-cosine` over all live (non-deleted) chunks matching the predicate, deterministic tie-break by `chunk_id`, plus independent document-level aggregation (`max-chunk-score` per `doc_id`, tie-broken by `doc_id`).
  - `LabelFrequencyMap`: explicitly computes frequency-ordered internal label IDs (`0` = most frequent) during initial build, retains bidirectional `external_to_internal` / `internal_to_external` maps, and distinguishes frequency-ordered initial build from out-of-order/random new-label assignments arriving during churn.
  - Churn & fixed-live-size turnover: applies a sequence of chunk deletions (tombstones) + new-label insertions keeping live count bounded; tracks `tombstone_count`, `live_count`, `tombstone_ratio_bp`, update/rebuild ops, and pre-churn vs post-churn Recall@k.
  - Concurrency accounting: models serial query access contention (e.g., `concurrency = 4` concurrent queries -> serial queue wait multiplier for upstream serial-access DYLAN vs parallel-safe exact scan).
  - Non-exhaustive ANN invariant: any empty result from an ANN arm is tagged `EmptyReason::AnnNonExhaustiveEmpty` (never `ExhaustiveAbsence`), whereas exact scans tag `EmptyReason::ExactExhaustiveEmpty`.
  - Answer-blind input boundary: `AnnQueryVisibleInput` excludes gold chunk/doc IDs and gold answers; SHA-256 visible-input digest enforces zero leakage.
  - Honest telemetry: reports logical p50/p95/p99 distance-eval ops, build/update/rebuild ops, memory footprint bytes, and explicitly marks physical CPU wall-clock latency & RSS as `unavailable` in deterministic offline mode.
- **`src/label_filtered_ann_fixture.rs` (`label-filtered-ann-v1`):**
  - Deterministic corpus covering both Mneme 512-chunk feasibility gate and a synthetic scaling workload with skewed Zipfian & overlapping labels, all predicate types (containment, overlap, equality, nested AND/OR, absent label, fewer-than-k, empty eligible set), and a fixed-live-size churn phase with new labels.
- **`src/label_filtered_ann_adapters.rs`:**
  - `exact-f64-cosine` (oracle baseline), `exact-f32-norm-sq-l2` (precision conversion control), `filtered-hnsw-baseline`, `dylan-label-filtered-ann` (bounded algorithmic harness), and `unavailable-upstream-dylan-binary` (`Unavailable` + unsupported-scope check).
- **Imperative CLI shell:** `label-filtered-ann-benchmark --out NEW_DIR`.
