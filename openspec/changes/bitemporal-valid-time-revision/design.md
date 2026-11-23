# Design: Bitemporal valid-time and knowledge-revision evaluation

## Architecture

Following `AGENTS.md`, the implementation splits strictly between a pure,
deterministic, dependency-free library core (`unsafe_code = "forbid"`) and an
imperative CLI shell:

- **`src/bitemporal.rs` (pure functional core):**
  - `UtcTimestamp(i64)` with pure-Rust RFC 3339 parser/formatter supporting `Z`
    and `±HH:MM` offsets normalized to canonical UTC epoch seconds (`YYYY-MM-DDTHH:MM:SSZ`).
  - `ValidBound`: `At(UtcTimestamp) | Unbounded | Unknown`.
  - `ValidInterval { valid_from: ValidBound, valid_to: ValidBound }` with
    half-open `[valid_from, valid_to)` semantics.
  - `FactKind`: `Observed | Planned`.
  - `BitemporalEvent`:
    - `AssertFact { id, source_id, entity, predicate, value, kind, valid_interval, supersedes, independent_group }`
    - `TruncateValidTime { id, source_id, target_assertion_id, new_valid_to, reason }`
    - `WithdrawFact { id, source_id, target_assertion_id, reason }`
    - `EraseFact { id, source_id, target_assertion_id, reason }`
  - `RevisionCommit { revision: u64, committed_at: UtcTimestamp, events: Vec<BitemporalEvent> }`.
  - `AdapterQuery { entity, predicate, as_of_valid_time, as_of_revision }` —
    the ONLY query surface exposed to candidate adapters.
  - `BitemporalQuerySpec` — extends `AdapterQuery` with evaluator-only fields
    (`id`, `category`, `is_delayed_correction`, `is_boundary_or_unknown`,
    `is_policy_erasure_check`, `hidden_label`) that are NEVER passed to adapters.
  - `BitemporalAnswer`:
    - `Unknown`
    - `Value { value, supporting_assertion_ids, supporting_source_ids }`
    - `Conflicting { values, supporting_assertion_ids, supporting_source_ids }`
  - `BitemporalQueryOutcome`:
    - `Answered(BitemporalAnswer)`
    - `UnsupportedHistory { detail }`
    - `Unavailable { detail }`
    - `Timeout { detail }`
    - `Error { detail }`
  - `CapabilityProfile` binding `kind`, `query_mode`, `supports_valid_time`,
    `supports_native_historical_revision`, and `backend_revision`.
  - Strict structural validator `validate_bitemporal_suite` checking bounds,
    strictly increasing revisions `1..=N`, valid intervals (`valid_from < valid_to`
    when both `At`), valid supersession/truncation/withdrawal/erasure targets,
    no truncation of `Unknown` bounds, query cutoff invariants
    (`1 <= as_of_revision <= current_revision`), and unique IDs before any
    adapter observes a single event.
  - Evaluator `evaluate_bitemporal` running both stateful (`BitemporalAdapter`)
    arms and fresh prefix-replay (`FreshPrefixReplayControl`) arms against the
    independent replay oracle.

- **`src/bitemporal_oracle.rs` (independent history-prefix replay oracle):**
  - Stateless function `answer(commits_up_to_current: &[RevisionCommit], query: &AdapterQuery) -> BitemporalAnswer`.
  - Never imports or calls any adapter implementation.
  - Computes `erased_ids` from all `EraseFact` events in `commits_up_to_current`
    (reflecting current retention/access policy so historical queries never
    revive erased evidence).
  - Reconstructs epistemic state strictly from commits with
    `commit.revision <= query.as_of_revision`.
  - Evaluates each `Observed` assertion for `(entity, predicate)` that is not
    erased, not withdrawn at `<= k`, and not superseded at `<= k`:
    - Computes effective `valid_to` as the earliest known `At(e)` among initial
      `valid_to` and all `TruncateValidTime` events with `rev <= k`.
    - Checks half-open interval coverage at `t = query.as_of_valid_time`:
      - Requires `valid_from` to be `Unbounded` or `At(s)` with `s <= t`.
      - Requires effective `valid_to` to be `Unbounded` or `At(e)` with `t < e`.
      - If either bound is `Unknown`, the assertion does NOT establish a
        definite value at `t` (never coerced to `committed_at`).
  - Aggregates distinct active values:
    - 0 values -> `Unknown`
    - 1 value -> `Value` with sorted deduplicated assertion and source IDs
    - >=2 values -> `Conflicting` with sorted values, assertion IDs, and source IDs.

- **`src/bitemporal_adapters.rs` (5 independently authored arms):**
  1. `single-timestamp-recency` (`CurrentRevisionOnly`, negative control):
     conflates valid time with `committed_at`, coerces `Unknown` to
     `committed_at`, accepts `Planned` as observed, uses newest-arrival-wins,
     and drops the key on any single withdrawal (losing remaining support).
  2. `overwrite-in-place-valid-time` (`CurrentRevisionOnly`, negative control):
     handles valid-time intervals, `Planned`, `Unknown`, duplicate support,
     conflicts, and erasure accurately at `current_revision`, but mutates state
     in place without revision history, causing retroactive history forgery on
     `as_of_revision < current_revision`.
  3. `valid-time-unsupported-history` (`CurrentRevisionOnly`, honest capability
     boundary): answers `as_of_revision == current_revision` accurately and
     returns `BitemporalQueryOutcome::UnsupportedHistory` whenever
     `as_of_revision < current_revision`.
  4. `fresh-prefix-replay-control` (`FreshPrefixReplay`, prefix-replay control):
     reconstructs a fresh `OverwriteInPlaceValidTime` instance from commits
     `1..=as_of_revision` plus current-store `EraseFact` tombstones for each
     query, explicitly labeled `prefix-replay-control` with
     `supports_native_historical_revision = false`.
  5. `bitemporal-valid-and-revision` (`NativeHistoricalQuery`, reference
     bitemporal baseline): maintains incremental per-assertion revision metadata
     (assertion revision, truncation log, withdrawal revision, supersession
     revision) plus a current-store policy erasure set in a single populated
     store.

- **`src/bitemporal_fixture.rs` (`bitemporal-valid-time-revision-v1`):**
  - 5 committed revisions with explicit RFC 3339 timestamps (including `+02:00`
    and `-05:00` offsets normalized to UTC):
    - `rev 1`: initial RSI VAL harness claim (`rust_parity_defer_true`),
      `spark.a0a0` CUDA pin (`cuda-12.8-driver-570`), duplicate independent
      `spark.6d1b` thermal cap (`300W` from IPMI + DCGM in an `independent_group`),
      unchanged `rsi.prod_bundle` digest (`5c2461cf`), and `spark.secret_token`
      ephemeral rotation slot (`slot-alpha`).
    - `rev 2`: late-arriving historical boot log for `spark.a0a0` (`cuda-12.6-driver-565`
      for `[Nov 10, Nov 15)`), overlapping conflicting reports for `rsi.lockbox_v50`
      (in an `independent_group`), unconfirmed `Planned` kernel upgrade on
      `spark.e442`, and undated (`ValidBound::Unknown`) calibration note on
      `rsi.legacy_run_r6`.
    - `rev 3`: backdated RSI Lab erratum `commit:89d562c7` withdrawing mistaken
      `rust_parity_defer_true`, asserting `legacy_defer_false` for `[Nov 19, Nov 22 12:00Z)`
      and `rust_parity_defer_enforced` for `[Nov 22 12:00Z, Unbounded)`; plus
      withdrawal of IPMI sensor support for `spark.6d1b` (DCGM support remains).
    - `rev 4`: retroactive `TruncateValidTime` on `spark.a0a0` `cuda-12.8-driver-570`
      closing it at `2026-11-22T06:00:00Z`, and asserting `cuda-12.9-driver-575`
      valid `[2026-11-22T06:00:00Z, Unbounded)`; repeated historical queries at
      `k = 1`, `k = 2`, `k = 3`.
    - `rev 5`: retention-policy `EraseFact` purging `spark.secret_token`
      (`a-secret-slot`) while repeating historical `k = 1` queries for both the
      erased token (must NOT revive -> `Unknown`) and the non-erased corrected
      RSI defer mode (must STILL return `rust_parity_defer_true`!).

- **Imperative CLI shell (`src/main.rs`, `src/render.rs`):**
  - Adds `bitemporal-benchmark --out NEW_DIR`.
  - Refuses existing `--out` directories.
  - Writes deterministic `inputs.json`, `results.json`, `summary.md`, and empty
    `COMPLETE` marker last.
  - Preserves existing `benchmark`, `rsi-erratum-benchmark`, and
    `validate-adapter-transcript` behaviors and bytes untouched.

## Metrics and denominators

All metrics are exact `Count { hits, total }` fractions rendered as `hits/total`
(or `n/a (0 eligible)` when `total == 0`, never 100%):

- `overall_accuracy`: exact match across all queries.
- `current_state_accuracy`: queries with `category == CurrentState`.
- `world_time_history_accuracy`: queries with `category == WorldTimeHistory`
  (`as_of_revision == current_revision`, `as_of_valid_time < current_world_time`).
- `historical_knowledge_accuracy`: queries with `category == HistoricalKnowledge`
  (`as_of_revision < current_revision`).
- `delayed_correction_accuracy`: queries flagged `is_delayed_correction`.
- `anti_retroactive_forgery`: among non-erasure `HistoricalKnowledge` queries
  whose `as_of_revision = k1` oracle answer differs from the `current_revision`
  oracle answer at the same `(entity, predicate, as_of_valid_time)`, hits when
  the observed answer matches the `k1` expected answer.
- `future_evidence_leakage` (lower is better): among the same anti-forgery
  denominator, hits when the observed answer equals the `current_revision`
  answer instead of the `k1` expected answer.
- `policy_erasure_compliance`: among queries flagged `is_policy_erasure_check`,
  hits when the adapter matches the post-erasure expected answer and does not
  revive the erased value.
- `boundary_and_unknown_accuracy`: queries flagged `is_boundary_or_unknown`
  (half-open endpoints, equal timestamps, unknown dates, unconfirmed plans,
  duplicate support survival, overlapping conflicts).
- `execution`: exact counts of `answered`, `unsupported_history`, `unavailable`,
  `timeout`, `error`, and `incomplete` outcomes per arm.
