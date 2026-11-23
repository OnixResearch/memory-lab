# Bind retained runs to exact inputs, policy config, source revisions, and observed cost accounting

## Why

Stable suite and package version labels do not prove exact source, input, or configuration identity, and they do not distinguish clean pinned runs from dirty worktrees or tampered artifacts. Comparative efficiency claims also require stage-separated cost accounting that distinguishes unavailable telemetry from zero measured usage, includes unsuccessful attempts, and blocks unjustified comparisons across mismatched cold/warm preparation states or measurement boundaries.

This change implements Memory Lab issue #5: a pure, deterministic, dependency-free SHA-256 run-binding verifier, versioned run manifest contract (`memory-lab.run-manifest.v1`), offline metric recomputation, comparison compatibility gates, and stage-separated observed cost accounting.

## Hypothesis

A tamper-evident offline verifier checking exact SHA-256 digests of inputs, policy config, source files, and retained artifacts—combined with structural checks for `COMPLETE` markers, missing observation rows, recomputed summary metrics, hygiene constraints, and comparison-boundary compatibility—will:

- Accept clean pinned runs whose retained inputs, config, source digests, artifacts, observation rows, and recomputed summary metrics match exactly (`verified-clean-pinned`).
- Explicitly distinguish runs with unknown source/backend identities or dirty worktrees (`verified-unpinned-or-dirty`) so they can never masquerade as clean pinned runs.
- Reject modified inputs, missing observation rows, tampered summary metrics, mismatched artifact hashes, missing or non-empty `COMPLETE` markers, and host-path/credential leaks (`rejected-tampered` / `rejected-incomplete` / `rejected-hygiene`).
- Block unjustified comparisons when cold/warm preparation states, measurement boundaries, suite IDs, input digests, or scorer identities differ.
- Preserve unavailable telemetry distinctly from zero measured usage and include failed/timed-out attempt costs with explicit `cost_per_accepted_outcome` denominators.

## What changes

- Add pure FIPS 180-4 SHA-256 (`src/sha256.rs`) with zero external crate dependencies (`unsafe_code = "forbid"`).
- Add pure run-binding, manifest validation, offline metric recomputation, cost accounting, and comparison-compatibility domain (`src/run_binding.rs`).
- Add CLI subcommands:
  - `memory-lab run-binding-benchmark --out NEW_DIR`: evaluates a canonical suite of clean, unpinned/dirty, tampered, incomplete, hygiene-violating, telemetry-boundary, and comparison-compatibility controls.
  - `memory-lab verify-run-binding --run-dir DIR --out NEW_DIR`: revalidates any retained run directory containing `run_manifest.json` offline without invoking any model or backend.
- Add unit, adversarial, NIST SHA-256 vector, offline recomputation, and CLI determinism tests.
- Retain deterministic verification evidence under `evidence/run-binding-and-cost-accounting/`.

## Scope and limitations

- Bounded lab manifest and offline verifier; not a replacement artifact store, cryptographic signing service, or admission controller.
- Synthetic controls qualify manifest binding, tamper detection, cost-accounting separation, and compatibility gates; they do not claim physical hardware power/memory measurements unless actually observed by an external runner.
- Preserves `correction-retraction-v1`, `rsi-parity-erratum-v1`, `validate-adapter-transcript`, and `bitemporal-valid-time-revision-v1` byte-identically.
