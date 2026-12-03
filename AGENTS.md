# Contributor and agent guidance

## Purpose and ownership

This repository owns cross-system memory experiments. Product record formats,
truth/acceptance policy, access control, retention, query semantics, and native
correctness gates remain in their producer repositories. Training stays in RSI
Lab; model execution stays in Inference Lab.

Inspect source before describing behavior. A proposal, issue, or README is not
evidence that an adapter or experiment has run.

## Architecture

- Keep the functional core deterministic. It receives explicit values and
  returns values; it does not read files, environment, clocks, network, process
  state, or global mutable state, and it does not print or serialize JSON.
- The imperative shell owns argument parsing, filesystem operations,
  serialization, process execution, measurements, and stdout/stderr.
- Adapters receive only permitted observations and question inputs. Expected
  answers, future events, scorer annotations, and private world state belong
  to the evaluator.
- Independently authored oracle logic must not call the candidate's update or
  retrieval implementation. Sharing types does not justify sharing semantics.
- Do not fork Mneme or Memory IR into this repository. Pin real consumers to
  exact revisions and document their supported semantic fragments.

## Evidence

- Preserve raw per-query results, failures, unsupported arms, and costs of
  unsuccessful attempts. Never silently remove difficult cases.
- An unknown answer is a semantic result. An unavailable, failed, timed-out,
  or unsupported run is an execution/capability result; do not collapse them.
- Names and version strings are not content hashes. Synthetic counts are not
  physical measurements. Deterministic reproduction is not statistical evidence
  of a real-world improvement.
- Do not change the oracle, corpus, or scoring policy after seeing final results
  and report the revised result as the original comparison.
- Keep development, selection, and final-evaluation families separate when a
  comparison involves tuning. The current fixed seed is development material.

## Change workflow

Update the applicable OpenSpec proposal/spec before changing semantics or
experimental claims. Small implementation corrections can use the existing
specification; do not manufacture approval gates for routine fixes.

Use `cargo fmt --check`, `cargo test --locked`, and the available Nix checks.
Exercise the CLI against a fresh output directory when output behavior changes.
Add tests for independent semantic risks or failure controls, not line-for-line
copies of the implementation. Report checks that could not run and why.

Do not overwrite a previous run. Do not use a baseline report as evidence of
Mneme, Memory IR, model, or hardware execution unless that execution is present
in the retained run.

## Engineering & Code-Quality Invariants

- **Move bug classes to compile-time errors**: Whenever fixing a runtime bug caused by a silent fallback (`sentinel_fallback`), wildcard catch-all (`_ =>`), implicit placeholder default (`explicit_defaults`), ignored `Result` / `#[must_use]` return value (`ignored_result`), unbounded buffer/collection growth (`unbounded_collection_growth`), stringly-typed dispatch, or swapped primitive arguments (`ambiguous_params`, `numeric_units`), encode the invariant in the type system so the bug class cannot compile again (exhaustive `match` over typed enums without silent wildcards, `const` invariant assertions, `#[must_use]` on fallible APIs, domain newtypes, explicit constructors, and bounded capacities).
- **Never paper over safety lints with suppressions**: Do not add new `#[allow(...)]` suppressions for bug-class lints (`catch_all_on_enum`, `foreign_enum_catch_all`, `state_machine_exhaustiveness`, `sentinel_fallback`, `ignored_result`, `unbounded_collection_growth`, `explicit_defaults`, `no_unwrap`, `no_panic`, `unchecked_narrowing`, `raw_arithmetic_overflow`). When touching a file with legacy suppressions, burn them down by fixing the root cause; once a lint reaches zero across a workspace, add it to the repo's CI / Octet forbidden-suppression ban list with a negative self-test.
- **Extract toward hexagonal / FCIS & share pure cores**: Whenever fixing a bug or editing a file, look for pure domain logic, state transitions, wire/data facts, or policies that can be extracted into a framework-free Functional Core behind explicit hexagonal ports/adapters (checked with Vein structural seams and Octet `core_source_scopes`). Share pure cores across components (e.g., server & client) instead of duplicating wire constants or rules, and keep the base runtime a composable engine with domain features built as plugins over engine ports.
- **Ratchet structural & concurrency bounds downward**: Treat schedule/concurrency ceilings (exclusive systems, sync barriers), structural seam ceilings (Vein), and file-size god-module boundaries as one-way ratchets — never raise a ceiling to work around a feature; instead convert to typed/parallel boundaries or decompose into cohesive submodules and tighten the ceiling constant when lowered.
- **Determinism at the core, effects at the shell**: Keep wall-clock time (`ambient_clock`), randomness (`ambient_random`), environment variables (`ambient_env`), and I/O at the imperative shell behind explicit ports/resources so pure cores remain deterministic and unit-testable without mocks, sockets, or GPUs.

## Cross-Repo Rising-Tide Mandate (`OnixResearch` Labs + `lattice` + `rsi-lab`)

- **Fix bugs, issues, and improvements upstream immediately**: Whenever running an experiment or workflow surfaces a bug, limitation, missing primitive, or ergonomic gap in *any* OnixResearch repository (`lattice`, `rsi-lab`, `compiler-lab`, `data-lab`, `environment-lab`, `inference-lab`, `memory-lab`, `research-lab`, `systems-lab`, `trace-lab`, `noble`), do **not** work around it with a one-off local hack — dispatch a swarm worker to fix/implement it cleanly upstream in the owning repo, verify with tests & lints, merge/push to `main`, and update `rsi-lab` (and affected Lattice DAGs/bridges) to consume the improved upstream primitive.
- **Turn live experiment failures into permanent regression tests & typed invariants**: Every real fault caught during live GPU/fleet runs (e.g., conditional `Merge(First)` skip-propagation, `fs.protected_hardlinks` ownership mismatches, cold-start health-probe timeouts, Mamba-2 batching jitter, public-smoke pass skipping, or zero-leak schema mismatches) must become a deterministic unit/integration test and compile-time invariant in the owning lab repo so rising tides raise all ships.
- **Orchestrate multi-stage campaigns as Lattice DAGs**: Prefer declarative Lattice Nickel workflows (`workflows/*.ncl`) calling atomic, idempotent lab CLIs/stages over monolithic imperative scripts so every run exercises Lattice custody, replay, and resumption end-to-end.
## Lattice-First Orchestration Mandate

- **Orchestrate multi-step & multi-lab workflows in Lattice (`*.ncl`), not Python or Bash glue:** Whenever a workflow chains two or more stages, invokes multiple `OnixResearch/*-lab` binaries, fans out parallel checks/arms, or branches on pass/fail/promotion gates, author and run it as a typed **Lattice Nickel DAG (`*.ncl`)** via `lattice` (calling compiled Rust lab CLIs directly from Lattice nodes, using native `Condition`, `Merge(All)`, and `Merge(First)` edges) rather than writing sequential Python or Bash orchestrator scripts.
- **Keep leaf helpers thin and atomic:** Python or shell scripts are strictly for single-node atomic compute/adapters (e.g., thin JSON formatting, GPU worker kernels, or single-stage unit logic), never for multi-stage pipeline orchestration, ad-hoc retry loops, or stringing together multiple lab tools.
- **Fix Lattice upstream when orchestration hits a gap:** If a workflow cannot be expressed cleanly in Lattice (e.g., missing node policy, timeout/resume behavior, or conditional merge edge case), apply the **Cross-Repo Rising-Tide Mandate** — fix it upstream in `OnixResearch/lattice` with regression tests and merge to `main` instead of falling back to Python/Bash orchestration.
