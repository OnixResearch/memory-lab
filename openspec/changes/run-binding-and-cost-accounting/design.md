# Design: Run binding, offline revalidation, and observed cost accounting

## Architecture

- **`src/sha256.rs` (pure functional core):**
  - Dependency-free, `unsafe_code = "forbid"` FIPS 180-4 SHA-256 implementation exposing `sha256_bytes(&[u8]) -> [u8; 32]` and `sha256_hex(&[u8]) -> String`.
- **`src/run_binding.rs` (pure functional core):**
  - `RunManifest` (`schema = "memory-lab.run-manifest.v1"`): binds `suite_id`, `suite_digest_sha256`, `input_digest_sha256`, `scorer_identity`, `policy_config` (parameters + `config_digest_sha256`), `adapter_identity`, `backend_identity` (`Pinned` vs `Unknown`), `source_revision` (`CleanPinned` | `DirtyWorktree` | `Unknown`), `source_files` (relative path -> SHA-256), `preparation_state` (`Cold` | `Warm`), `measurement_boundary`, `requested_bounds`, `execution_status`, `expected_observation_count`, `claimed_summary_metrics`, `cost_accounting`, and `artifacts` (relative path, `sha256`, `bytes`).
  - `TelemetryValue<T>`: `Observed { value, unit, method } | Unavailable { reason }`. Strictly separates zero measured usage (`Observed { value: 0, .. }`) from missing telemetry (`Unavailable`).
  - `StageCostAccounting`: distinct stages (`ingestion`, `maintenance`, `retrieval`, `translation`, `reader_inference`, `total_elapsed`) with separate typed fields for logical counts, serialized bytes, physical storage writes, resident memory, model tokens in/out, energy millijoules, and elapsed microseconds, plus explicit `failed_attempt_count`, `failed_attempt_logical_ops`, `failed_attempt_elapsed_micros`, `accepted_outcomes`, and `total_attempts`.
  - `verify_retained_run(&RetainedRunInput) -> RunVerificationResult`:
    1. Enforces hygiene (rejects `/home/`, `/Users/`, `/root/`, `/tmp/`, `C:\`, `..`, leading `/`, and credential markers like `Bearer `, `api_key`, `secret`, `password`, `token=`).
    2. Checks `COMPLETE` marker presence & emptiness (missing/partial => `RejectedIncomplete`).
    3. Recomputes exact SHA-256 of inputs, policy config, source files (when provided), and every declared artifact; any mismatch => `RejectedTampered`.
    4. Checks observation row completeness against `expected_observation_count` and unique `(arm, checkpoint, query)` slots.
    5. Recomputes exact `accuracy` (`hits`/`total`) offline from raw observation rows and compares against `claimed_summary_metrics`; any discrepancy => `RejectedTampered`.
    6. Classifies pinning cleanliness: unknown backend/source or `DirtyWorktree` => `VerifiedUnpinnedOrDirty` (never `VerifiedCleanPinned`).
  - `check_comparison_compatibility(left, right) -> ComparisonCompatibility`: rejects comparison if either run is rejected, or if `suite_id`, `input_digest_sha256`, `scorer_identity`, `preparation_state`, or `measurement_boundary` mismatch, and flags unpinned/dirty runs explicitly.
  - `evaluate_run_binding_suite() -> RunBindingReport`: runs a deterministic suite (`run-binding-cost-accounting-v1`) covering clean pinned pass, dirty worktree/unknown backend pinning disclosure, modified inputs, missing observation rows, tampered summary counts, mismatched artifact SHA-256, missing `COMPLETE`, hygiene leak rejection, zero-vs-unavailable telemetry distinction, failed-attempt cost accounting, and cold-vs-warm / boundary comparison gating.
- **Imperative CLI shell (`src/main.rs`, `src/json_codec.rs`, `src/render_core_suites.rs`):**
  - `run-binding-benchmark --out NEW_DIR` writes `inputs.json`, `results.json`, `summary.md`, and empty `COMPLETE` last.
  - `verify-run-binding --run-dir DIR --out NEW_DIR` reads `run_manifest.json` and referenced files from `DIR` using bounded reads, runs `verify_retained_run` offline, and writes `inputs.json`, `results.json`, `summary.md`, and empty `COMPLETE` last.
