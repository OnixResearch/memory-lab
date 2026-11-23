# RSI Lab parity-bug erratum correction-retraction benchmark and adapter contract

## Why

During the RSI Lab weight-compiler campaigns, commit `89d562c7` uncovered a
validation-harness parity bug: 14 pre-`89d562c7` VAL and audit configurations
declared `controller.rust_parity_defer = true` while `spark_fleet_replication.py`
and `astra_weight_replication.py` silently executed VAL under legacy defer
(`RUST_PARITY_DEFER = False`). Several downstream verdicts rested on those runs
(E1 A/A noise floor, E2 compounding, E2b comparability, E3 2–4-agent
specificity, E4 constrained-oracle-distillation classification, the 15-run
Holm–Bonferroni re-analysis, old-line closure summary, and pre-Round-6 served
transfer status), while post-`89d562c7` evidence (`89d562c7` fix, `served-r6`,
Wave B1 A/A `0/192`, and Wave D `v50` lockbox replication) later superseded a
subset of those verdicts while leaving others unreplaced.

Before RSI Lab trusts an external persistent-memory system such as
`OnixResearch/mneme` as research memory, Memory Lab needs:

1. A deterministic, model-free correction-retraction fixture grounded in that
   exact 14-run parity-bug erratum, testing transitive retraction propagation to
   derived verdicts, exact erratum citation (`"measured under legacy defer"`),
   abstention without replacement, clean post-fix supersession, and preservation
   of unaffected controls.
2. A versioned, bounded external-adapter validation contract
   (`memory-lab.adapter-transcript.v1`) so external memory backends can be
   evaluated against the identical fixture and independent replay oracle without
   embedding backend code or blurring semantic abstention with execution
   failures.

## Hypothesis

On an identical chronological evidence stream containing base run assertions,
multi-hop derived verdicts, bulk erratum retraction of 14 affected runs, and
partial post-fix supersession:

- A recency-only baseline (`naive-append-recency`) will leak every retracted
  run and derived verdict (`stale_verdict_leakage > 0`, `retracted_resurrection > 0`).
- A direct-retraction baseline (`direct-retraction-only`) will clear directly
  retracted run records but fail transitive propagation (`transitive_retraction = 0`),
  leaking every downstream derived verdict resting on withdrawn evidence.
- A lineage-tracking baseline (`lineage-retraction-supersession`) will achieve
  zero stale-verdict leakage, zero retracted resurrection, complete transitive
  invalidation with exact `"measured under legacy defer"` erratum citation,
  clean adoption of post-fix superseding evidence, and preservation of
  unaffected facts.

## What changes

- Preserve the existing `correction-retraction-v1` seed benchmark, tests, and
  CLI outputs byte-identically, with zero new crate dependencies (`--locked`).
- Add a pure deterministic RSI erratum domain, canonical fixture
  (`rsi-parity-erratum-v1`), independent prefix-replay oracle, three synthetic
  baselines (`naive-append-recency`, `direct-retraction-only`,
  `lineage-retraction-supersession`), and exact metric/gate evaluators in the
  Rust library core.
- Add `memory-lab rsi-erratum-benchmark --out NEW_DIR` writing deterministic
  `inputs.json`, `results.json`, `summary.md`, and an empty `COMPLETE` marker
  last.
- Add the bounded `memory-lab.adapter-transcript.v1` contract and
  `memory-lab validate-adapter-transcript --input FILE --out NEW_DIR` with a
  strict dependency-free JSON parser (rejecting duplicate keys, unknown fields,
  malformed payloads, excessive depth/size, and crossed/missing/duplicate query
  IDs) and explicit qualification gates.
- Retain deterministic local verification evidence under
  `evidence/rsi-parity-erratum-retraction/` with SHA-256 `manifest.json` and
  `COMPLETE` written last.

## Scope and limitations

- **Common fixture:** `rsi-parity-erratum-v1` (4 checkpoints, 112 queries per
  arm covering all 14 pre-`89d562c7` runs, 9 derived verdicts including a
  2-hop closure summary, 2 unaffected controls, 1 unobserved control, and 4
  post-fix runs + 4 post-fix verdicts).
- **Changed factor:** Memory update/retrieval policy (recency vs direct
  retraction vs transitive lineage retraction with supersession) over identical
  candidate-visible event prefixes.
- **Limitations:** This fixture is authored development and contract-qualification
  material grounded in one historical erratum. Passing the synthetic baselines
  or synthetic qualification transcripts verifies harness semantics and contract
  boundaries only; it does **not** constitute live Mneme execution, statistical
  generalization to unseen research histories, extraction quality, or physical
  latency, memory, storage, token, or energy measurements.
