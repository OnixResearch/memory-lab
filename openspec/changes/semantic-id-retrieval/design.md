# Design: Phoenix semantic-ID retrieval comparison (#8)

## Architecture

- **`src/semantic_id.rs` (pure functional core):**
  - Exact fixed-point integer vectors (`[i64; 4]`, scaled by 1000) to ensure 100% deterministic cross-platform squared-L2 distance calculations, tie-breaking (lowest centroid/record ID), and zero floating-point drift.
  - `RqCodebook`: `levels` stages of `codebook_size` centroids fitted deterministically on the declared `development` training vectors ONLY, frozen with SHA-256 `codebook_digest_sha256` and `encoder_revision` before any `selection`/`final` evaluation queries run.
  - `assign_semantic_id(&codebook, vec)`: stage-by-stage nearest centroid selection + residual subtraction -> `SemanticIdCode(Vec<u8>)` and `reconstruct_vector(&codebook, &code)`.
  - Collision safety: multiple records sharing the identical `SemanticIdCode` retain separate `record_id`, `source_id`, `revision`, and `scope` outside the codebook; code collisions NEVER merge records or inflate corroboration counts.
  - Derived-state binding: every index entry binds `(encoder_revision, codebook_digest_sha256, source_revision, eligibility_generation)`. Changing encoder or codebook invalidates incompatible derived state explicitly.
  - Eligibility recheck: producer-owned eligibility filter rejects `Withdrawn`, `Superseded`, `Erased`, and `WrongScope` records even when stale codes remain in the index.
  - Decoupled metrics: exact-neighbor Recall@k (against exact vector oracle), evidence relevance, citation validity, correction adoption, stale-index leakage, reader correctness (actual-retrieval vs oracle-evidence diagnostic under identical fixed reader & context budget), plus full cost/storage accounting (codebook fit ops, encode ops, build/rebuild ops, search/rerank ops, full-scan fallback ops, and total index storage bytes = codebook + code table + ID map + original vectors, NOT code bytes alone!).
  - Answer-blind boundary: `SemanticQueryVisibleInput` carries NO expected answers or gold IDs; SHA-256 visible-input digest proves gold-label perturbation invariance.
- **`src/semantic_id_fixture.rs` (`semantic-id-retrieval-v1`):**
  - Disjoint `development` (used for codebook fitting + dev checks), `selection`, and `final` query families; includes intentional semantic-ID collision pairs, corrections, final-support withdrawal, wrong-scope narrowing, source replacement, repeated source copies sharing one provenance, zero/missing vectors, and fewer-than-k cases.
- **`src/semantic_id_adapters.rs`:**
  - `lexical-retrieval`, `exact-vector-scan`, `semantic-id-rq-rerank`, `semantic-id-stale-no-recheck` (negative control), `semantic-id-mismatched-codebook` (invalidation control), plus `oracle-evidence-diagnostic`.
- **Imperative CLI shell:** `semantic-id-benchmark --out NEW_DIR`.
