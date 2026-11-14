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
| Per-query results and exact metric counts | Written to a new output directory |
| Mneme adapter | Planned; no Mneme comparison is claimed |
| Memory IR adapter | Planned; no Memory IR comparison is claimed |
| Model reader, semantic retrieval, derived-state reasoning | Planned research extensions |
| Physical timing, memory, storage, or energy measurements | Not produced by the seed |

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
the exact tested source. These are synthetic controls; the real adapters are
tracked in [#1](https://github.com/OnixResearch/memory-lab/issues/1) and
[#2](https://github.com/OnixResearch/memory-lab/issues/2).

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
