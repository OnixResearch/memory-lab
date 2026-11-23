# Design: Pinned Memento case-bank adapter (#13)

## Architecture

- **`src/memento_casebank.rs` (pure functional core):**
  - `MementoConditionDescriptor`: pins `Agent-on-the-Fly/Memento@42fbbcac63dd58ed6856c0761357345a58e4f032`, `opt_in_default_off = true`, `encoder_id`, `retrieval_policy` (`non_parametric_cosine_top_k` vs `parametric_q_function_deferred`), `adapter_revision`, `execution_mode`, and `MementoCapabilityMatrix`.
  - `MementoCapabilityMatrix`: declares separate support status for `case_write`, `similarity_read`, `case_retraction_or_deletion`, `conflict_old_case_vs_later_correction`, `unaffected_fact_query`, `temporal_query`, and `parametric_q_function_retrieval`.
  - `CaseBankEvent`: `WriteCase { case_id, assertion_id, key, value, state_tokens, action, reward_milli, source_id, epoch }` | `RetractClaim { assertion_id, epoch }`.
  - `MementoVisibleQuery`: strictly answer-blind query (query tokens + target key + fixed top-k + context budget), hashed with SHA-256 (`visible_input_digest_sha256()`).
  - Independent replay oracle: computes exact gold answers, active assertions, and explicitly tracks `withdrawn_claim_resurfaced` whenever similarity retrieval returns a case backed by a retracted or superseded assertion.
  - Stage cost accounting: `case_write_ops`, `embedding_encode_ops`, `similarity_read_ops`, `reader_ops`, `failed_and_retried_ops`; physical latency/tokens explicitly `unavailable`.
- **`src/memento_casebank_adapters.rs`:**
  - `memento-np-casebank-contract`: faithful non-parametric append-only similarity retriever over case embeddings (`memory/np_memory.py` semantics); does NOT manufacture retraction or temporal-query behavior, explicitly reporting `Unsupported` on temporal queries and surfacing withdrawn cases when similarity matches them.
  - `memento-parametric-q-deferred`: explicitly reports `Unsupported` (`parametric_q_function_deferred_until_np_qualifies`) so no unverified Q-function training is fabricated.
  - `active-records-synthetic` & `latest-assertion-synthetic`: independently runnable synthetic controls.
  - `memento-live-python-unavailable`: `unavailable_external_runtime` reporting `Unavailable` distinctly from `Unknown`.
- **Imperative CLI shell:** `memento-casebank-benchmark --out NEW_DIR`.
