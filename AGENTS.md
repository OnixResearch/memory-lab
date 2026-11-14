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
