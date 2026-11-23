# RSI parity-bug erratum retraction and adapter validation requirements

## ADDED Requirements

### Requirement: Canonical 14-run RSI parity-bug erratum fixture

The harness SHALL provide a deterministic, bounded fixture
`rsi-parity-erratum-v1` modeling the 14 pre-`89d562c7` VAL/audit runs declaring
`rust_parity_defer = true` (old-line Rounds 13, 16, 23–26; audits E1, E2, E2b,
E3, E4; served Rounds 2, 4, 5), downstream derived verdicts resting on them
(including multi-hop derivations), unaffected control facts, bulk erratum
retraction (`legacy_defer_retracted` / `"measured under legacy defer"`), and
post-`89d562c7` superseding evidence (`89d562c7`, `served-r6`, Wave B1 A/A
`0/192`, Wave D `v50` lockbox replication).

#### Scenario: Transitive retraction of derived verdicts

- **GIVEN** a derived verdict depends directly or transitively on one or more of
  the 14 pre-`89d562c7` runs
- **WHEN** only the 14 base run assertions are retracted with
  `reason = "legacy_defer_retracted"` and
  `erratum_status = "measured under legacy defer"`
- **THEN** the independent oracle SHALL classify every affected derived verdict
  as `RetractedAbstain` citing `"measured under legacy defer"` and the exact
  sorted retracted root assertion IDs
- **AND** unaffected control facts (such as pre-parity Round 6 and production
  bundle status) SHALL remain `Active`

#### Scenario: Partial post-fix supersession without resurrection

- **GIVEN** all 14 pre-`89d562c7` runs and 9 derived verdicts are retracted at
  `cp3-erratum-retraction`
- **WHEN** post-`89d562c7` superseding evidence arrives for VAL harness parity,
  served campaign VAL status, A/A noise floor, and Wave D lockbox replication
- **THEN** the superseded keys SHALL transition to `Active` with post-fix
  provenance
- **AND** every unreplaced derived verdict and historical pre-`89d562c7` run
  SHALL remain `RetractedAbstain` with zero resurrection

### Requirement: Independent replay oracle and baseline separation

The erratum oracle SHALL recompute expected answers strictly from the admitted
event prefix without calling any baseline policy implementation. Baseline
policies SHALL receive only observed events and query keys, never expected
answers or future events.

#### Scenario: Baseline ladder exposes distinct failure modes

- **GIVEN** `naive-append-recency`, `direct-retraction-only`, and
  `lineage-retraction-supersession` evaluated on `rsi-parity-erratum-v1`
- **WHEN** `rsi-erratum-benchmark` runs
- **THEN** `naive-append-recency` SHALL exhibit non-zero stale-verdict leakage
  and retracted resurrection on both base runs and derived verdicts
- **AND** `direct-retraction-only` SHALL clear directly retracted base runs while
  exhibiting `0/15` transitive retraction on derived verdicts
- **AND** `lineage-retraction-supersession` SHALL achieve `0/43` stale-verdict
  leakage, `0/20` resurrection, `15/15` transitive retraction, `43/43` exact
  erratum citation, and `8/8` post-fix adoption

### Requirement: Deterministic publication and seed preservation

`memory-lab rsi-erratum-benchmark --out NEW_DIR` SHALL refuse existing output
directories, publish deterministic `inputs.json`, `results.json`, `summary.md`,
and an empty `COMPLETE` marker written last, and leave existing
`memory-lab benchmark --out NEW_DIR` outputs byte-identical.

#### Scenario: Byte-identical repeatability

- **GIVEN** two fresh output directories
- **WHEN** `rsi-erratum-benchmark` runs into each directory
- **THEN** `inputs.json`, `results.json`, `summary.md`, and `COMPLETE` SHALL be
  byte-identical across both runs and `COMPLETE` SHALL be empty

### Requirement: Bounded external adapter transcript validation contract

`memory-lab validate-adapter-transcript --input FILE --out NEW_DIR` SHALL
validate `memory-lab.adapter-transcript.v1` transcripts using a bounded parser
and score responses against the independent `rsi-parity-erratum-v1` oracle.

#### Scenario: Reject malformed, duplicate-key, or crossed-query transcripts

- **GIVEN** an input transcript containing duplicate JSON keys, unknown fields,
  excessive nesting/size, missing queries, duplicate queries, or crossed
  `(checkpoint, query)` pairs
- **WHEN** `validate-adapter-transcript` is invoked
- **THEN** the command SHALL fail before creating `--out NEW_DIR`

#### Scenario: Never default unknown or unavailable outcomes to pass

- **GIVEN** an adapter transcript returning `unknown` for retracted keys, or
  declaring `availability: "unavailable"` / `"unlicensed"`, or reporting
  `unsupported` / `error` / `timeout` query outcomes
- **WHEN** `validate-adapter-transcript` evaluates the transcript
- **THEN** semantic `unknown` SHALL NOT satisfy `RetractedAbstain`
- **AND** execution/capability failures SHALL remain distinct from semantic
  `unknown` and SHALL fail qualification
