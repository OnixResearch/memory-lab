# Run binding and observed cost accounting requirements

## ADDED Requirements

### Requirement: Tamper-evident offline run verification and metric recomputation

The harness SHALL verify retained runs offline against `memory-lab.run-manifest.v1` using exact SHA-256 digests and raw retained observations without invoking any model or backend.

#### Scenario: Modified inputs, missing rows, changed summaries, or mismatched artifact hashes are detected

- **GIVEN** a retained run bundle where any of `inputs.json`, `policy_config`, `source_files`, an artifact file, an observation row, or a claimed summary metric has been altered or dropped
- **WHEN** `verify_retained_run` or `memory-lab verify-run-binding --run-dir DIR --out NEW_DIR` runs
- **THEN** the verifier SHALL reject the run with explicit finding codes naming the exact digest, row-count, or recomputed-metric mismatch

#### Scenario: Dirty worktrees and unknown identities cannot masquerade as clean pinned runs

- **GIVEN** a retained run whose `source_revision` is `DirtyWorktree` or `Unknown`, or whose `backend_identity` is `Unknown`
- **WHEN** `verify_retained_run` runs
- **THEN** the status SHALL be `VerifiedUnpinnedOrDirty` with explicit pinning warnings and SHALL NEVER report `VerifiedCleanPinned`

#### Scenario: Partial outputs, absent COMPLETE, unavailable telemetry, and zero usage stay distinct

- **GIVEN** runs with absent `COMPLETE` markers, partial writes, `Unavailable` telemetry, and `Observed { value: 0 }` telemetry
- **WHEN** verified and serialized
- **THEN** absent `COMPLETE` SHALL be classified as `RejectedIncomplete`, and `Unavailable` telemetry SHALL remain structurally distinct from zero measured usage

### Requirement: Stage-separated cost accounting and comparison compatibility

Stage costs SHALL separate ingestion, maintenance, retrieval, translation, reader inference, and total elapsed work, include unsuccessful attempts with explicit `cost_per_accepted_outcome` denominators, and reject hygiene violations (host paths, credentials). Comparison compatibility SHALL reject mismatched cold/warm preparation states or measurement boundaries.
