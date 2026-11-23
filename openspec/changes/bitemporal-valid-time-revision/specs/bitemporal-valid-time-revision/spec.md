# Bitemporal valid-time and knowledge-revision evaluation requirements

## ADDED Requirements

### Requirement: Canonical bitemporal suite and unambiguous temporal semantics

The harness SHALL provide a deterministic, bounded suite
`bitemporal-valid-time-revision-v1` (preserving `correction-retraction-v1` and
`rsi-parity-erratum-v1`) that separates valid-time intervals
`[valid_from, valid_to)` from committed knowledge revisions `k` and normalizes
RFC 3339 timestamps (including `±HH:MM` offsets) to canonical UTC.

#### Scenario: Half-open boundaries and equal-time interval handoff

- **GIVEN** fact A has valid interval `[T1, T2)` and fact B has valid interval
  `[T2, T3)` for the same `(entity, predicate)`
- **WHEN** queried at world time `t = T1`, `t = T2`, and `t = T3`
- **THEN** `t = T1` SHALL return fact A, `t = T2` SHALL return ONLY fact B with
  no false conflict, and `t = T3` SHALL return `Unknown`

#### Scenario: Unknown dates and unconfirmed plans are never coerced

- **GIVEN** an assertion with `valid_from = Unknown` (or `valid_to = Unknown`)
  committed at `committed_at`, and a `FactKind::Planned` assertion with
  `valid_from = T_plan` whose promised event is never observed
- **WHEN** queried at world time `t >= committed_at` and `t >= T_plan`
- **THEN** the independent oracle and conforming bitemporal adapter SHALL return
  `Unknown` without coercing `Unknown` dates to ingestion time or promoting
  unconfirmed plans to observed facts

#### Scenario: Arrival order, independent duplicate support, and overlapping conflicts

- **GIVEN** two independent assertions supporting the same value, followed by
  withdrawal of one support, AND two non-superseding assertions with distinct
  values whose valid intervals overlap at `t`, AND late historical evidence
  arriving for an earlier world-time interval
- **WHEN** queried at valid times inside each interval
- **THEN** withdrawing one support SHALL preserve the value via remaining
  independent support, overlapping distinct values SHALL return `Conflicting`
  with sorted values and provenance (never newest-arrival-wins), and late
  historical evidence SHALL NOT invalidate a non-overlapping later valid-time
  fact

### Requirement: Independent replay oracle, anti-retroactive-forgery, and policy erasure

The bitemporal oracle SHALL recompute expected answers strictly from committed
revisions up to the current revision without calling any candidate adapter.
Candidate adapters SHALL receive only committed events and `(entity, predicate,
as_of_valid_time, as_of_revision)`; hidden labels and future commits SHALL
remain strictly evaluator-owned.

#### Scenario: Delayed corrections update current view without forging past revision views

- **GIVEN** an assertion known at revision `k1` is retroactively corrected,
  withdrawn, or valid-time-truncated at revision `k2 > k1`
- **WHEN** the same `(entity, predicate, t)` is queried at revision `k2` with
  `as_of_revision = k1` versus `as_of_revision = k2`
- **THEN** `as_of_revision = k1` SHALL still return the `k1` answer with zero
  future-evidence leakage, while `as_of_revision = k2` SHALL reflect the
  backdated correction or truncation at world time `t`

#### Scenario: Policy erasure blocks historical revival

- **GIVEN** an assertion committed at `k1` is purged by `EraseFact` at `k_erase`
- **WHEN** queried at `current_revision >= k_erase` with `as_of_revision = k1`
- **THEN** the oracle and conforming adapters SHALL NOT revive the erased
  evidence

#### Scenario: Hidden-label isolation and independent-event permutation invariance

- **GIVEN** two runs of the suite where evaluator-owned hidden labels are
  mutated, and another pair where events sharing a declared `independent_group`
  are reordered
- **WHEN** evaluated by the harness
- **THEN** mutating hidden labels SHALL leave adapter-visible inputs and adapter
  outputs byte-identical, and reordering declared independent events SHALL
  preserve identical oracle and conforming-adapter answers

### Requirement: Capability separation, negative controls, and non-collapsing outcomes

The harness SHALL distinguish native historical queries in a populated store
from fresh prefix-replay controls via distinct capability/condition identities,
preserve `UnsupportedHistory`, `Unavailable`, `Timeout`, `Error`, and
`Incomplete` distinctly from semantic `Unknown`, and never drop cases from
report denominators.

#### Scenario: Baseline ladder separates all failure modes and capability classes

- **GIVEN** `single-timestamp-recency`, `overwrite-in-place-valid-time`,
  `valid-time-unsupported-history`, `fresh-prefix-replay-control`, and
  `bitemporal-valid-and-revision` evaluated on `bitemporal-valid-time-revision-v1`
- **WHEN** `memory-lab bitemporal-benchmark --out NEW_DIR` runs
- **THEN** `single-timestamp-recency` SHALL fail valid-time, conflict,
  unknown-date, plan, duplicate-support, and historical-knowledge checks
- **AND** `overwrite-in-place-valid-time` SHALL pass current-state and
  world-time-history queries while failing anti-retroactive-forgery with
  non-zero `future_evidence_leakage`
- **AND** `valid-time-unsupported-history` SHALL report exact
  `unsupported_history` execution counts without collapsing them to `Unknown`
- **AND** `fresh-prefix-replay-control` SHALL pass semantically while declaring
  `kind = "prefix-replay-control"` and
  `supports_native_historical_revision = false`
- **AND** `bitemporal-valid-and-revision` SHALL pass all metric dimensions with
  `kind = "synthetic-baseline"`, `query_mode = "native-historical-query"`, and
  `supports_native_historical_revision = true`

### Requirement: Deterministic publication and preservation of prior suites

`memory-lab bitemporal-benchmark --out NEW_DIR` SHALL refuse existing output
directories, write deterministic `inputs.json`, `results.json`, `summary.md`,
and an empty `COMPLETE` marker last, bind exact suite/oracle/backend revisions
and timestamps/cutoffs in retained observations, and keep `benchmark` and
`rsi-erratum-benchmark` outputs byte-identical.
