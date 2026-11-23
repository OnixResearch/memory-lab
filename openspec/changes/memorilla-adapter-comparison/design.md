# Design: Pinned Memorilla learned-memory-token adapter (#16)

## Architecture

- **`src/memorilla_adapter.rs` (pure functional core):**
  - `MemorillaCapabilityMatrix`: declares separate support status for `corpus_token_encoding`, `fixed_budget_query_read`, `incremental_assertion_retraction`, `simultaneous_conflict_preservation`, `exact_span_provenance_citations`, and `temporal_bitemporal_query`.
  - Two-phase `#9` corpus-only preparation boundary: `CorpusPrepArtifact { prep_epoch, memory_token_slots, active_doc_count, corpus_prep_digest_sha256, saw_downstream_questions: false }`. Perturbing downstream questions or private expected answers never alters `corpus_prep_digest_sha256`.
  - Cost accounting (`#5` + `#9`): `initial_corpus_prep_ops`, `reencode_prep_ops`, `failed_prep_ops`, `reencode_passes`, `query_read_ops`, `reader_inference_ops`, `amortized_prep_ops_per_query_x1000`, and `break_even_queries_vs_explicit_scan`; physical GPU latency/VRAM/tokens explicitly `unavailable`.
  - Independent replay oracle: verifies semantic accuracy, refresh, preservation, stale rate, citation validity (honestly exposing that compressed latent tokens lack exact assertion-ID citations unless paired with an external sidecar), and conflict-capacity loss.
- **`src/memorilla_adapter_adapters.rs`:**
  - `memorilla-static-tokens-contract`: encodes the corpus once at checkpoint 1 (low prep cost, high staleness after corrections/retractions).
  - `memorilla-reencode-on-change-contract`: re-encodes the active corpus into fresh learned memory tokens on each evidence mutation checkpoint (tracks full re-encode cost, refreshes corrections/retractions, exposes latent-token provenance citation boundary and unsupported temporal queries).
  - `active-records-synthetic` & `latest-assertion-synthetic`: matched explicit-memory controls on identical histories.
  - `memorilla-qwen3-8b-live-unavailable`: `unavailable_external_runtime` (`memorilla/Memorilla-Qwen3-8B` checkpoint unavailable offline; never collapsed to `Unknown`).
- **Imperative CLI shell:** `memorilla-adapter-benchmark --out NEW_DIR`.
