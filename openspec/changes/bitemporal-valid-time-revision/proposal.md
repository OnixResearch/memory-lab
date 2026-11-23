# Bitemporal valid-time and knowledge-revision evaluation under delayed evidence

## Why

Memory systems that track temporal facts must distinguish two independent time
axes:

1. **Valid time (`world time t`):** when a fact actually applied in the world,
   modeled as a half-open interval `[valid_from, valid_to)` with explicit
   distinction between known timestamps, unbounded endpoints, and unknown dates.
2. **Knowledge revision (`committed revision k`):** when evidence arrived, was
   corrected, was retroactively truncated, or was withdrawn in the memory store.

Conflating these two axes causes severe silent errors under delayed or
retroactive evidence:

- Late-arriving historical evidence can overwrite a newer valid-time fact if a
  system uses arrival recency (`newest-arrival-wins`).
- Backdated corrections or retroactive valid-time truncations can silently forge
  past knowledge states if a store mutates intervals in place without versioning
  by revision `k`, making an earlier `as_of_revision = k1` query leak knowledge
  that only arrived at `k2 > k1`.
- Unknown valid-time dates get coerced to ingestion time instead of remaining
  unknown, unconfirmed plans get treated as observed facts, and withdrawing one
  independent support destroys remaining duplicate support.
- Conversely, retention/access-control erasure (`EraseFact`) must prevent
  historical queries from reviving currently forbidden or erased evidence.

Memory Lab needs an independently authored, model-free bitemporal evaluation
suite (`bitemporal-valid-time-revision-v1`) to qualify valid-time and
knowledge-revision semantics before any model-backed or live producer backend
comparison (Mneme, Memory IR, Graphiti).

## Hypothesis

On a deterministic multi-revision evidence stream containing late historical
evidence, backdated RSI Lab erratum corrections, retroactive hardware-pin
valid-time truncation, overlapping conflicts, independent duplicate support with
single-support withdrawal, unchanged facts, unconfirmed plans, unknown dates,
and retention-policy erasure:

- **`single-timestamp-recency`** (negative control conflating valid time with
  ingestion time and using newest-arrival-wins) will fail across valid-time
  history, historical knowledge, delayed corrections, anti-retroactive-forgery,
  boundary/unknown handling, and remaining independent support.
- **`overwrite-in-place-valid-time`** (negative control implementing valid-time
  intervals in place without revision versioning) will pass current-state and
  world-time-history queries at the latest revision, but fail historical
  knowledge queries and anti-retroactive-forgery by leaking `k2` corrections
  back into `k1` queries (`future_evidence_leakage > 0`).
- **`valid-time-unsupported-history`** (honest capability-boundary baseline)
  will pass current-state and world-time-history queries while reporting
  `UnsupportedHistory` (distinct from semantic `Unknown`) for all
  `as_of_revision < current_revision` queries without dropping any query from
  the report or denominators.
- **`fresh-prefix-replay-control`** (prefix-reconstruction control replaying
  commits `1..=k` plus current-store policy erasures into a fresh store) will
  match the oracle semantically while carrying a distinct capability/condition
  identity (`prefix-replay-control`, `supports_native_historical_revision = false`)
  so prefix replay is never conflated with native historical-query support.
- **`bitemporal-valid-and-revision`** (native incremental bitemporal baseline
  in a single populated store) will achieve exact 100% agreement with the
  independent replay oracle across current-state, world-time-history,
  historical-knowledge, delayed-correction, anti-retroactive-forgery,
  policy-erasure, and boundary/unknown dimensions with zero future-evidence
  leakage.

## What changes

- Preserve `correction-retraction-v1` and `rsi-parity-erratum-v1` suites, tests,
  evidence, and CLI outputs byte-identically, with zero new crate dependencies
  (`Cargo.toml` and `Cargo.lock` untouched).
- Add a pure deterministic bitemporal domain (`src/bitemporal.rs`), independent
  history-prefix replay oracle (`src/bitemporal_oracle.rs`), canonical fixture
  (`src/bitemporal_fixture.rs`, suite ID `bitemporal-valid-time-revision-v1`),
  and five synthetic evaluation arms (`src/bitemporal_adapters.rs`).
- Add CLI subcommand `memory-lab bitemporal-benchmark --out NEW_DIR` writing
  deterministic `inputs.json`, `results.json`, `summary.md`, and an empty
  `COMPLETE` marker last.
- Add comprehensive unit, adversarial, permutation-invariance, label-isolation,
  and CLI determinism tests.
- Retain deterministic local verification evidence under
  `evidence/bitemporal-valid-time-revision/` with SHA-256 `manifest.json` and
  an empty `COMPLETE` marker written last.

## Scope and limitations

- **Common fixture:** `bitemporal-valid-time-revision-v1` (5 committed
  revisions, canonical UTC timestamps normalized from RFC 3339 inputs including
  non-Z offsets, covering RSI Lab erratum backdated correction, Spark hardware
  pin late history and retroactive truncation, duplicate support survival,
  overlapping conflicts, unchanged facts, unconfirmed plans, unknown dates, and
  policy erasure).
- **Changed factor:** Memory policy and query execution mode over identical
  candidate-visible committed revisions and adapter-visible query inputs.
- **Limitations:** This suite is authored development and contract-qualification
  material. It qualifies bitemporal harness mechanics and negative controls
  only; effectiveness claims across real memory backends require separately
  frozen evaluation families and pinned producer adapter executions. No live
  Mneme, Memory IR, Graphiti, model, latency, memory, storage, token, or energy
  measurements are claimed.
