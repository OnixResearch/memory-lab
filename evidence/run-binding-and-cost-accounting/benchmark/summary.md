# Memory Lab Run-Binding and Cost-Accounting Report (Issue #5)

Suite: `run-binding-cost-accounting-v1` | Manifest schema: `memory-lab.run-manifest.v1`

- Verification controls matched: **10/10**
- Comparison compatibility controls matched: **4/4**

## Tamper-evident verification controls

| Scenario | Expected | Observed | Clean pinned | Findings |
| --- | --- | --- | --- | --- |
| clean-pinned-pass | `verified_clean_pinned` | `verified_clean_pinned` | true | none |
| dirty-worktree-flagged-unpinned | `verified_unpinned_or_dirty` | `verified_unpinned_or_dirty` | false | dirty_worktree_unpinned |
| unknown-backend-flagged-unpinned | `verified_unpinned_or_dirty` | `verified_unpinned_or_dirty` | false | unknown_backend_identity |
| modified-inputs-rejected | `rejected_tampered` | `rejected_tampered` | false | input_digest_mismatch |
| missing-observation-row-rejected | `rejected_tampered` | `rejected_tampered` | false | missing_or_extra_observation_rows, recomputed_summary_mismatch |
| tampered-summary-metric-rejected | `rejected_tampered` | `rejected_tampered` | false | recomputed_summary_mismatch |
| mismatched-artifact-sha256-rejected | `rejected_tampered` | `rejected_tampered` | false | artifact_digest_mismatch |
| tampered-policy-config-rejected | `rejected_tampered` | `rejected_tampered` | false | config_digest_mismatch |
| missing-complete-marker-rejected | `rejected_incomplete` | `rejected_incomplete` | false | missing_complete_marker |
| host-path-hygiene-violation-rejected | `rejected_hygiene` | `rejected_hygiene` | false | host_path_leak, config_digest_mismatch |

## Comparison compatibility gates

| Scenario | Expected compatible | Observed compatible | Blocking reasons |
| --- | --- | --- | --- |
| matched-cold-same-boundary-allowed | true | true | none |
| cold-vs-warm-blocked | false | false | preparation_state mismatch: cold vs warm |
| different-measurement-boundary-blocked | false | false | measurement_boundary mismatch: logical-e2e-v1 vs retrieval-only-v1 |
| tampered-run-comparison-blocked | false | false | right run run-tampered-summary-metric failed verification (rejected_tampered) |

All digests are computed with pure FIPS 180-4 SHA-256. Unavailable telemetry stays distinct from zero measured usage. A run is complete only when `COMPLETE` is present and empty.
