# Measure flag-and-curator updates against immediate working-agent writes under changing evidence

## Why

A widely discussed pattern (Harrison Chase's "How to build a knowledge factory" / Nicholas Charriere's "gardener" vs "butler" framing) claims that working agents should only flag missing or wrong knowledge rather than updating the store directly, leaving a separate background curator agent to reconcile flags against raw sources and agent traces on a cadence. Those are authors' claims, not lab results, and direct writes versus flag-and-curator architectures trade off immediate update visibility against store contradictions, silent overwrite false consensus, and curator cadence latency/cost.

This change implements Memory Lab issue #18: an explicit opt-in suite (`flag-curator-vs-direct-write-v1`, never run by default `benchmark`, preserving `correction-retraction-v1` untouched) measuring immediate working-writer overwrite and append updates against a flag-and-curator workflow on corrected facts, retracted facts, unaffected facts, missing facts, and multi-writer disagreements.

## Hypothesis

On a deterministic fixture (`flag-curator-vs-direct-write-v1`) containing a correction, a retraction, an unaffected fact, a missing fact, raw sources/traces, and two working writers (`writer-alpha`, `writer-beta`) that disagree on disputed facts, evaluated across pre-cadence and post-cadence checkpoints:

- `direct-write-overwrite` (Arm A1: immediate working-writer overwrite) updates immediately with zero curator latency, but silently overwrites conflicting writer claims into settled single values (`false_consensus_count > 0`).
- `direct-write-append` (Arm A2: immediate working-writer append) preserves both writers' claims without silent overwrite, but leaves unreconciled store contradictions (`contradiction_count > 0`) and stale assertions when partial updates arrive.
- `flag-and-curator` (Arm B: writers emit flags/proposals only; background curator reconciles on declared cadence checkpoints using flags, traces, and raw sources) suppresses false consensus (`false_consensus_count == 0`), reduces store contradictions, surfaces unresolved multi-writer disputes as explicit flags/conflicts, and accurately applies verified corrections and retractions at curator cadence—while explicitly measuring non-zero `curator_resolution_latency_checkpoints` and `curator_ops_cost`.
- `unavailable-model-curator` explicitly reports `Unavailable` without requiring LangSmith, Notion, Slack, or paid model accounts, and never counts as a pass.

## What changes

- Add pure deterministic flag-and-curator comparison domain, independent oracle, and contradiction/false-consensus/latency metrics (`src/curator.rs`), canonical fixture (`src/curator_fixture.rs`), and 4 evaluation arms (`src/curator_adapters.rs`).
- Add opt-in CLI subcommand `memory-lab curator-benchmark --out NEW_DIR` writing deterministic `inputs.json`, `results.json`, `summary.md`, and empty `COMPLETE` last.
- Add unit, multi-writer disagreement, false-consensus detection, contradiction count, cadence-latency, unavailable-model-curator, and CLI 2-run determinism tests.
- Retain deterministic evidence under `evidence/flag-and-curator-comparison/`.

## Scope and limitations

- Opt-in experiment only; not part of the default seed run (`benchmark`).
- Does not restate authors' "unruly and full of contradictions" claim as a lab finding; does not import LangChain/LangSmith/Notion/Neo4j or alter Mneme's defaults.
- Deterministic scripted writer and curator policies qualify the protocol; a smoke run does not establish general superiority of one arm in production.
