# Memory Lab

Reproducible comparisons of persistent memory under changing evidence.

Memory Lab studies which memory representations, retrieval methods, and
maintenance strategies help agents answer correctly and complete tasks as
facts change. It owns comparative experiments, adapters, protocols, and retained
results. Mneme and Memory IR retain their product semantics and native tests;
RSI Lab owns learning experiments, and Inference Lab owns model execution.

## Initial scope

The initial Rust seed runs a small, deterministic, model-free benchmark. Its
`correction-retraction-v1` suite has eight checkpoints and three queries per
checkpoint: a changing city, an unaffected color, and a missing fact.

| Component | Initial status |
| --- | --- |
| Independent event-replay oracle | Implemented for the seed's assertion/retraction semantics |
| `latest-assertion` synthetic baseline | Deliberate negative control; ignores retractions and conflicts |
| `active-records` synthetic baseline | Stateful baseline that retains active assertions |
| RSI parity-bug erratum suite (`rsi-parity-erratum-v1`) | Implemented: 14 pre-`89d562c7` runs, 9 derived verdicts, transitive retraction, post-fix supersession, and 3 synthetic baselines |
| Bitemporal valid-time and revision suite (`bitemporal-valid-time-revision-v1`) | Implemented: half-open valid-time intervals, UTC timezone normalization, delayed/backdated corrections, retroactive truncation, policy erasure, 4 synthetic baselines, and a distinct fresh prefix-replay control |
| Run-binding and observed cost-accounting verifier (`run-binding-cost-accounting-v1`, `memory-lab.run-manifest.v1`, #5) | Implemented: pure FIPS 180-4 SHA-256 input/config/source/artifact verification, offline metric recomputation, dirty/unpinned disclosure, stage-separated cost accounting, zero-vs-unavailable telemetry distinction, and cold/warm + boundary comparison gates |
| Retrieval vs reader separation suite (`retrieval-reader-separation-v1`, #4) | Implemented: answer-blind retriever/reader boundaries, visible-input SHA-256 digests, oracle-evidence diagnostic under identical `ReaderInput` contract, citation validity enforcement, exposure-bias vs diversity-MMR controls, and decoupled retrieval/reader/attribution metrics |
| Remembered actions vs persistent-world outcomes (`action-outcome-v1`, #6) | Implemented: independent world-state verifier distinguishing intended, attempted, and completed effects, fresh episode isolation, zero-mutation resume-context export, and 5 isolated arms |
| Compaction regimes comparison (`compaction-regimes-v1`, #15) | Implemented: matched-budget comparison of full-history, single-action semantic reset, lossy reset negative control, periodic threshold compaction, and unavailable model compactor with decoupled retrieval/reader metrics |
| Opt-in flag-and-curator vs direct working-agent writes (`flag-curator-vs-direct-write-v1`, #18) | Implemented: opt-in suite comparing direct-write overwrite, direct-write append, flag-and-curator cadence reconciliation, and unavailable model curator across corrections, retractions, unaffected/missing facts, and multi-writer disagreements |
| Pinned Mneme & Memory IR adapter boundaries and matched comparison (`mneme-memory-ir-comparison-v1`, #1, #2, #3) | Implemented (bounded contract harnesses pinned to `OnixResearch/mneme@f689b71623809f65f255727e4cf2557fda043a17` and `OnixResearch/memory-ir@5c1ee96c47aa574a4375af07ce91d59aa7d8b70c`, distinct Memory IR maintenance policies, Mneme #20 decision-impact slice, and explicitly unavailable live native binary arm) |
| Deterministic proof-evidence compaction (`proof-evidence-compaction-v1`, #7) | Implemented: full-history, tail truncation, pairwise 512-byte generated-summary prose (UniiChat/OptMem profile), deterministic structured tool-evidence compactor, declarative typed programmable-context selector (ModHarness-RL profile), and unavailable Stage-2 model arm |
| Phoenix semantic-ID retrieval comparison (`semantic-id-retrieval-v1`, #8) | Implemented: development-frozen residual K-means semantic-ID discovery + exact reranking vs lexical and exact vector controls, collision non-aliasing, eligibility rechecks, codebook invalidation, and full index storage accounting |
| Corpus-only preparation comparison (`corpus-prep-v1`, #9) | Implemented: strict two-phase corpus-only study preparation (zero downstream question visibility, SHA-256 frozen artifacts), preregistered inference-budget expertise curves, failed-prep cost accounting, amortized break-even analysis, and separate executable vs rubric-judge verification |
| DYLAN label-filtered ANN comparison (`label-filtered-ann-v1`, #10) | Implemented: Mneme 512-chunk `NO-GO` feasibility gate, separate synthetic scaling test comparing exact f64 cosine, exact f32 normalized squared-L2, filtered HNSW, DYLAN frequency-ordered label-filtered ANN harness, churn/tombstones, serial-access contention, non-exhaustive ANN absence tagging, and unavailable upstream C++ binary arm |
| Bounded adapter transcript contract (`memory-lab.adapter-transcript.v1`) | Implemented: strict bounded JSON validation and qualification gates against the independent erratum oracle |
| Per-query results and exact metric counts | Written to a new output directory |
| Live Mneme & Memory IR native binary execution | Explicitly separated as `executed_native_binary` (`unavailable` offline); bounded contract harnesses do not claim live native binary execution |
| Physical timing, memory, storage, or energy measurements | Not produced by offline deterministic harnesses (explicitly marked `unavailable`) |

The seed checks experimental plumbing and detects a known incorrect baseline.
It does not establish which real memory system is best, extraction quality,
agent task improvement, or performance on unseen histories.

## Run

Use the pinned Nix environment:

```sh
nix develop
cargo test --locked
mkdir -p runs
cargo run --locked -- benchmark --out runs/first-baseline
cargo run --locked -- rsi-erratum-benchmark --out runs/rsi-erratum-baseline
cargo run --locked -- bitemporal-benchmark --out runs/bitemporal-baseline
cargo run --locked -- validate-adapter-transcript --input TRANSCRIPT.json --out runs/adapter-qualification
cargo run --locked -- run-binding-benchmark --out runs/run-binding-baseline
cargo run --locked -- verify-run-binding --run-dir RUN_DIR --out runs/run-binding-verify
cargo run --locked -- retrieval-reader-benchmark --out runs/retrieval-reader-baseline
cargo run --locked -- action-outcome-benchmark --out runs/action-outcome-baseline
cargo run --locked -- compaction-benchmark --out runs/compaction-baseline
cargo run --locked -- curator-benchmark --out runs/curator-baseline
cargo run --locked -- mneme-memory-ir-benchmark --out runs/mneme-memory-ir-baseline
cargo run --locked -- proof-evidence-benchmark --out runs/proof-evidence-baseline
cargo run --locked -- semantic-id-benchmark --out runs/semantic-id-baseline
cargo run --locked -- corpus-prep-benchmark --out runs/corpus-prep-baseline
cargo run --locked -- label-filtered-ann-benchmark --out runs/label-filtered-ann-baseline
```

The output directory must not exist. A successful command creates
`inputs.json`, `results.json`, and `summary.md`, then writes `COMPLETE` last.
Use a different directory for each run. A directory without `COMPLETE` is an
incomplete run and must not be treated as a finished comparison.

The Rust package has no external crate dependencies. With a compatible Rust
toolchain, the Cargo commands also work without Nix.

```sh
cargo run --locked -- --help
```

An intentionally inaccurate baseline is retained as an observed result. Its
accuracy is not the CLI's success condition: a successful run means the declared
experiment completed and its output was written. Harness tests check the
negative control and evaluator behavior.

## Research questions

1. **Correction and retraction:** does memory refresh affected answers while
   preserving unrelated knowledge?
2. **Retrieval and reading:** was evidence absent, not retrieved, or misread?
3. **Consolidation:** what quality is lost or retained when episodes become
   summaries, structured claims, or procedures?
4. **Memory and reality:** does an agent verify an effect in the actual world
   when its remembered account is wrong?

Start with the [experiment protocol](docs/experiment-protocol.md). The
[architecture](docs/architecture.md) defines ownership and adapter boundaries;
the [roadmap](docs/roadmap.md) states what remains to implement.

## Evidence and reproducibility

The [bootstrap evidence](evidence/bootstrap/README.md) retains the first local
run, all nine passing tests, formatting/Clippy checks, and SHA-256 identities of
the exact tested source. The
[RSI parity-bug erratum evidence](evidence/rsi-parity-erratum-retraction/README.md)
retains deterministic local outputs for `rsi-erratum-benchmark`, synthetic
`memory-lab.adapter-transcript.v1` qualification controls, 2-run byte-identical
determinism checks, and SHA-256 source/artifact manifests. The
[bitemporal valid-time and revision evidence](evidence/bitemporal-valid-time-revision/README.md)
retains deterministic local outputs for `bitemporal-benchmark`, 2-run
byte-identical checks, prior-suite preservation verification, and SHA-256
source/artifact manifests. Additional retained deterministic evidence covers
[run binding and cost accounting (#5)](evidence/run-binding-and-cost-accounting/README.md),
[retrieval vs reader separation (#4)](evidence/retrieval-reader-separation/README.md),
[action-outcome verification (#6)](evidence/action-outcome-verification/README.md),
[compaction regimes comparison (#15)](evidence/compaction-regimes-comparison/README.md),
[flag-and-curator comparison (#18)](evidence/flag-and-curator-comparison/README.md),
[pinned Mneme & Memory IR comparison (#1, #2, #3)](evidence/mneme-memory-ir-comparison/README.md),
[proof-evidence compaction (#7)](evidence/proof-evidence-compaction/README.md),
[Phoenix semantic-ID retrieval (#8)](evidence/semantic-id-retrieval/README.md),
[corpus-only preparation (#9)](evidence/corpus-only-preparation/README.md),
and [DYLAN label-filtered ANN comparison (#10)](evidence/label-filtered-ann-comparison/README.md).
These offline runs retain deterministic synthetic controls and bounded contract
harnesses; live private upstream binary execution remains explicitly separated
as `executed_native_binary` (`unavailable` in offline seed runs).

The seed's report identifies its schema, suite, baseline, and every observation.
Its metric counts are deterministic. The suite is authored development material,
not a held-out benchmark. Stable names are version labels, not cryptographic
attestations. Exact source/configuration manifests, real-adapter revisions,
observed resource costs, and statistical comparison protocols are follow-up work.

The [source review](docs/source-review.md) records the upstream integration
surfaces inspected during bootstrap. No upstream source was imported into this
seed, and upstream native test results are not reused as lab measurements.

## Development

- Keep event application and scoring deterministic; perform effects in the CLI
  or external adapter shell.
- Keep expected answers, future events, and scoring annotations outside adapter
  inputs.
- Report unsupported or unavailable behavior explicitly. Do not implement a
  missing memory operation inside an adapter and attribute it to the backend.
- Preserve all attempts and distinguish unknown answers from unavailable runs.
- Use [OpenSpec](openspec/README.md) for changes to experimental claims,
  semantics, comparison conditions, or adapter contracts.

Read [AGENTS.md](AGENTS.md) before changing the experiment.
