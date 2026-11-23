# Bitemporal Valid-Time and Knowledge-Revision Evidence

This directory retains deterministic local verification outputs for the
authored, model-free `bitemporal-valid-time-revision-v1` benchmark (issue #12).
No live Mneme, Memory IR, Graphiti, model, or physical resource execution is
claimed here; this fixture is development and contract-qualification material.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab bitemporal-benchmark --out <dir>` evaluating 5 committed
  revisions and 32 queries per arm across late historical hardware-pin
  evidence, backdated RSI Lab erratum correction (`commit:89d562c7`),
  retroactive valid-time truncation, RFC 3339 timezone normalization (`+02:00`,
  `-05:00` -> UTC), half-open `[valid_from, valid_to)` boundary handoffs,
  independent duplicate support survival after single withdrawal, overlapping
  conflicts, unchanged facts, unconfirmed planned events, unknown valid dates
  (non-coercion), and retention-policy erasure (blocking historical revival).
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.

## Observed baseline summary (`bitemporal-valid-time-revision-v1`)

| Arm | Kind | Query mode | Native history | Overall | Current state | World-time history | Historical knowledge | Delayed correction | Anti-forgery | Future leakage | Policy erasure | Boundary/Unknown | Unsupported |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `single-timestamp-recency` | `synthetic-baseline` | `current-revision-only` | `false` | 12/32 | 8/14 | 2/11 | 2/7 | 4/15 | 1/6 | 0/6 | 2/2 | 3/14 | 0 |
| `overwrite-in-place-valid-time` | `synthetic-baseline` | `current-revision-only` | `false` | 26/32 | 14/14 | 11/11 | 1/7 | 10/15 | 0/6 | 6/6 | 2/2 | 13/14 | 0 |
| `valid-time-unsupported-history` | `synthetic-baseline` | `current-revision-only` | `false` | 25/32 | 14/14 | 11/11 | 0/7 | 10/15 | 0/6 | 0/6 | 1/2 | 13/14 | 7 |
| `fresh-prefix-replay-control` | `prefix-replay-control` | `fresh-prefix-replay` | `false` | 32/32 | 14/14 | 11/11 | 7/7 | 15/15 | 6/6 | 0/6 | 2/2 | 14/14 | 0 |
| `bitemporal-valid-and-revision` | `synthetic-baseline` | `native-historical-query` | `true` | 32/32 | 14/14 | 11/11 | 7/7 | 15/15 | 6/6 | 0/6 | 2/2 | 14/14 | 0 |

## Determinism and prior-suite preservation

- Existing `memory-lab benchmark --out <dir>` was verified byte-identical across
  2 fresh runs and byte-identical to `evidence/bootstrap/{inputs.json,results.json,summary.md,COMPLETE}`.
- Existing `memory-lab rsi-erratum-benchmark --out <dir>` was verified
  byte-identical across 2 fresh runs and byte-identical to
  `evidence/rsi-parity-erratum-retraction/benchmark/{inputs.json,results.json,summary.md,COMPLETE}`.
- `memory-lab bitemporal-benchmark --out <dir>` was verified byte-identical
  across 2 fresh runs with empty `COMPLETE` written last.
