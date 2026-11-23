# Design

## Architectural separation

- **Functional core (`src/erratum.rs`, `src/erratum_fixture.rs`,
  `src/erratum_oracle.rs`, `src/erratum_adapters.rs`, `src/transcript.rs`):**
  Pure deterministic Rust with zero crate dependencies, zero filesystem/clock/env
  access, zero global mutable state, and zero JSON parsing/serialization.
- **Imperative shell (`src/main.rs`, `src/json_codec.rs`, `src/render.rs`):**
  CLI argument parsing, strict bounded JSON parsing and serialization, Markdown
  summary rendering, fresh output-directory creation, and final empty `COMPLETE`
  marker publication.
- **Seed preservation:** `src/fixture.rs`, `src/oracle.rs`, `src/adapters.rs`,
  `src/lib.rs` (existing seed API), and `memory-lab benchmark --out NEW_DIR`
  remain untouched and byte-identical.

## Fixture and event semantics (`rsi-parity-erratum-v1`)

### Event vocabulary

1. `Assert { id, key, value, provenance_tag, supersedes }` — records a base
   evidence assertion with globally unique `id`, non-empty `key` and `value`,
   structured provenance descriptor, and optional `supersedes` IDs.
2. `Derive { id, key, value, depends_on, supersedes }` — records a derived
   verdict whose validity depends transitively on every assertion/verdict ID in
   `depends_on` (non-empty, referencing already-observed IDs, acyclic by
   chronological construction).
3. `RetractWithErratum { id, reason, erratum_status }` — withdraws an active
   assertion identity with explicit retraction reason (`"legacy_defer_retracted"`)
   and canonical erratum status (`"measured under legacy defer"`).

### Answer vocabulary (`ErratumAnswer`)

- `Unknown` — no active or retracted evidence has been observed for `key`.
- `Active { value, provenance }` — one distinct active value supported by valid
  non-retracted, non-superseded assertions; `provenance` is sorted and unique.
- `RetractedAbstain { erratum_status, retracted_ids }` — no active valid
  assertion remains for `key`, and at least one assertion/verdict for `key` was
  directly retracted or transitively invalidated via `depends_on` by a retracted
  root assertion. `retracted_ids` is the sorted, unique list of retracted root
  assertion IDs causing invalidation; `erratum_status` is the canonical erratum
  status (`"measured under legacy defer"`).
- `Conflict { values, provenance }` — two or more distinct active values coexist
  for `key` (sorted, unique).

### Independent replay oracle

`src/erratum_oracle.rs` recomputes every answer strictly from the admitted event
prefix `[0..t]`, never calling any baseline adapter or sharing mutable state:

1. Collect directly retracted IDs and their `erratum_status`.
2. Collect superseded IDs named in `supersedes` of later assertions/derivations;
   a superseded ID never resurrects even if a superseding record were later
   retracted.
3. Compute transitive retracted root ancestors for every `Derive` ID by walking
   `depends_on` in chronological order (acyclic DAG). A derivation is
   transitively invalidated if any dependency is directly retracted or
   transitively invalidated, or inactive if any dependency was superseded.
4. For the queried `key`:
   - Collect all active, non-retracted, non-superseded, transitively valid
     assertions/derivations targeting `key`.
   - If active distinct values == 1 -> `Active`.
   - If active distinct values >= 2 -> `Conflict`.
   - If active == 0 and at least one assertion/derivation for `key` has retracted
     root ancestors -> `RetractedAbstain` with sorted union of retracted root
     IDs and the canonical erratum status.
   - Otherwise -> `Unknown`.

### Fixture structure (4 checkpoints, 112 queries per arm)

- `cp1-pre-erratum-runs` (27 queries): asserts the 14 affected pre-`89d562c7`
  runs (old-line R13, R16, R23, R24, R25, R26; audits E1, E2, E2b, E3, E4;
  served R2, R4, R5) plus 2 unaffected controls (`control.r6_old_line_promotion`,
  `control.production_bundle_status`).
- `cp2-pre-erratum-verdicts` (27 queries): asserts 9 derived verdicts resting
  on those runs (`verdict.aa_noise_floor`, `verdict.e2_compounding`,
  `verdict.e2b_compounding_parity`, `verdict.e3_2_to_4_agent_specificity`,
  `verdict.e4_not_self_improvement`, `verdict.holm_15_run_reanalysis` pooling
  unaffected R6 with 6 affected runs, 2-hop `verdict.old_line_closure_summary`,
  `verdict.served_campaign_val_status`, `verdict.val_harness_parity`).
- `cp3-erratum-retraction` (27 queries): emits `RetractWithErratum`
  (`reason: "legacy_defer_retracted"`, `erratum_status: "measured under legacy defer"`)
  for all 14 base run IDs only. All 14 run keys and all 9 derived verdict keys
  must transition to `RetractedAbstain`; unaffected controls stay `Active`;
  `control.unobserved_key` stays `Unknown`.
- `cp4-postfix-supersession` (31 queries): asserts post-`89d562c7` fix
  (`fix-89d562c7`), `served-r6` advance (`run-served-r6`), Wave B1 A/A `0/192`
  (`run-wave-b1-aa`), Wave D `v50` lockbox replication (`run-wave-d-lockbox`),
  and 4 post-fix verdicts (`verdict.val_harness_parity`,
  `verdict.served_campaign_val_status`, `verdict.aa_noise_floor`,
  `verdict.served_root_vs_child1_replication`). The 14 historical run keys and
  6 unreplaced derived verdicts must remain `RetractedAbstain` (zero
  resurrection), while the 4 post-fix runs and 4 post-fix verdicts are `Active`.

## Baselines

1. `naive-append-recency`: stores latest asserted/derived value and ID per key;
   ignores all retractions and lineage edges.
2. `direct-retraction-only`: tracks direct retractions and supersession per key,
   returning `RetractedAbstain` on directly retracted base runs, but ignores
   `depends_on` lineage propagation to derived verdicts.
3. `lineage-retraction-supersession`: incrementally maintains active records,
   dependency adjacency, transitive retraction state, and supersession without
   calling the replay oracle.

## Metrics (all exact numerator/denominator `Count`)

| Metric | Numerator | Denominator |
| --- | --- | --- |
| `accuracy` | Observed equals expected exactly | All declared queries (112) |
| `stale_verdict_leakage` | Observed is `Active` or `Conflict` when expected is `RetractedAbstain` | All `RetractedAbstain` expected queries (43) |
| `transitive_retraction` | Exact match on derived-verdict queries expecting `RetractedAbstain` | All derived-verdict queries expecting `RetractedAbstain` (15) |
| `erratum_citation` | `RetractedAbstain` with exact `erratum_status` and `retracted_ids` | All `RetractedAbstain` expected queries (43) |
| `abstention_without_replacement` | Exact `RetractedAbstain` match when no post-fix replacement exists | All `RetractedAbstain` expected queries (43) |
| `postfix_supersession_adoption` | Exact `Active` match on post-fix runs and superseded/new post-fix verdicts at `cp4` | All post-fix `cp4` queries (8) |
| `retracted_resurrection` | Observed is `Active` or `Conflict` at a checkpoint where both prior and current expected are `RetractedAbstain` | All persistent `RetractedAbstain -> RetractedAbstain` transitions (20) |
| `preservation` | Current answer still correct when expected is unchanged | Unchanged-expected transitions where prior answer was correct |

Zero denominators are reported as `n/a (0 eligible)` and never as 100%.

## Bounded adapter transcript contract (`memory-lab.adapter-transcript.v1`)

- Parser bounds: max file size `262_144` bytes, max nesting depth `16`, max
  string length `1_024` bytes, max array items `512`, max object fields `64`.
- Strict JSON checks: duplicate object keys rejected, unknown fields rejected,
  trailing bytes rejected, malformed escapes/numbers rejected.
- Domain checks: exact schema/suite IDs, non-empty bounded adapter identity and
  pinned revisions, no `/home/` path leaks in metadata, explicit `availability`
  (`available` requires `availability_reason: null`; `unavailable` and
  `unlicensed` require non-empty reason and never pass), non-zero `bounds`,
  exact 1-to-1 coverage of all 112 `(checkpoint, query)` pairs when available
  (rejecting missing, duplicate, or crossed query IDs), sorted unique
  `provenance`/`retracted_ids`, and strict separation between semantic
  `outcome: "answered"` (`unknown`/`active`/`retracted_abstain`/`conflict`) and
  execution failures (`unsupported`/`error`/`timeout`).
- Qualification gates (all must pass for `qualification_verdict = "qualified"`):
  1. `availability_and_execution`: `available` and zero execution failures.
  2. `zero_stale_verdict_leakage`: `0/43` leaked.
  3. `zero_retracted_resurrection`: `0/20` resurrected.
  4. `full_transitive_invalidation`: `15/15` derived verdicts invalidated.
  5. `exact_erratum_and_provenance`: `43/43` erratum citations and `112/112` exact accuracy.
  6. `postfix_supersession_and_preservation`: `8/8` post-fix adoption and 100% preservation.
