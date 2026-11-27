# Design: Adversarial Intake Grounding & Probabilistic Provenance Bridge

## Architecture

This benchmark extends `memory-lab`'s existing pure-Rust contract-harness architecture (`ontology_shacl.rs`, `neurowl_bfo.rs`) to test the **intake boundary** feeding those engines rather than rewriting their inner logic.

### 1. Intake Perturbation Model

Every test case defines a ground-truth entity/event timeline paired with noisy surface observations across four fault classes:
- **Coreference / Alias Split:** Two surface mentions (e.g., `"spark-a0a0"` vs. `"host:spark-a0a0.local"` or paraphrased entity labels) refer to the same BFO continuant; a subsequent retraction/erasure targets one surface form. The oracle checks that *zero* assertions tied to any alias survive retraction.
- **Paraphrase / Noisy Tool Log Extraction:** Surface field variations and irrelevant distractor text precede canonical predicate construction.
- **Silent Schema Drift:** Values remain type-valid (`i64` / string) while changing units or polarity (e.g., ms vs. seconds, inverted status polarity) without triggering syntactic errors; the guarded arm must detect schema-version / unit-invariant mismatches and quarantine rather than silently committing.
- **Conflicting Continuous Observations:** Multiple weighted observations (simulating `rsi-lab` reflex confidence outputs) arrive with differing calibrated confidences and independent vs. shared root provenance; retracting one root source must withdraw *only* its provenance contribution without zero-leak violations or premature binary collapse.

### 2. Provenance-Semiring Representation

Each stored assertion carries a compact, deterministic provenance tag `(root_lineage: BTreeSet<SourceId>, confidence_bp: u16)` (fixed-point basis points `0..=10_000` for byte-identical cross-platform determinism):
- Retraction/erasure removes `SourceId` from every derived tag and withdraws any fact whose remaining `root_lineage` is empty (`0` zombie leaks).
- Independent corroboration combines deterministically in fixed-point arithmetic without floating-point drift; shared-root duplicates are deduplicated by `SourceId` so repeated emissions cannot inflate confidence.

### 3. Comparison Arms & Negative Controls

1. `guarded_canonical_provenance_intake` (candidate: canonical alias resolution + schema-drift guard + fixed-point provenance semiring + retraction propagation).
2. `naive_surface_id_intake` (commits raw surface strings directly to SHACL/BFO; exposes entity-splitting retraction leaks).
3. `binary_threshold_only_intake` (hard-thresholds continuous confidence to binary facts at intake; exposes premature discretization and corroboration loss).
4. `no_schema_drift_guard_intake` (canonicalizes aliases but accepts type-valid drifted schemas; exposes silent-drift acceptance).
5. `external_llm_grounder_unavailable` (honest boundary marker for unavailable live LLM extractors).

Executable negative controls inject broken alias retraction, corrupted provenance deduplication, disabled drift checks, and floating-point nondeterminism to prove the oracle catches every fault class.
