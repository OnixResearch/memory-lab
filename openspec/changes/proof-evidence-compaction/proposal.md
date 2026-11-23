# Deterministic proof-evidence compaction benchmark (#7)

## Why

Proof-assistant agents accumulate long authoring trajectories containing theorem statements, source revisions, tactic attempts, compiler diagnostics, subgoal obligations, and checked helper lemmas. Naive truncation drops theorem assumptions and valid lemmas; prose summaries (including pairwise 512-byte merge trees such as UniiChat/OptMem profiles) can blur stale diagnostics, merge incompatible proof branches, or echo plausible "proof complete" prose that is not an independently accepted theorem.

This change implements Memory Lab issue #7 (including its pairwise prose-merge profile and typed programmable-context arm notes): a deterministic, model-free Stage-1 benchmark (`proof-evidence-compaction-v1`) comparing full history, deterministic tail truncation, generated pairwise 512-byte prose summary, deterministic structured tool-evidence compaction, a minimal declarative typed programmable-context selector, and an explicitly unavailable closed-loop model stage.

## What changes

- Add pure deterministic proof-evidence compaction domain, independent fixture oracle, dependency/environment scope retraction verifier, and authoritative checker gate (`src/proof_evidence.rs`), scripted Lean-shaped authoring fixture (`src/proof_evidence_fixture.rs`), and 6 arms (`src/proof_evidence_adapters.rs`).
- Add CLI subcommand `memory-lab proof-evidence-benchmark --out NEW_DIR` writing deterministic `inputs.json`, `results.json`, `summary.md`, and empty `COMPLETE` last.
- Add unit, stale-diagnostic, invalidated-lemma dependency propagation, branch-conflict isolation, summary-cannot-alter-verdict, mandatory-overflow, typed-selector boundary, negative-control, and CLI 2-run determinism tests.
- Retain deterministic evidence under `evidence/proof-evidence-compaction/`.

## Scope and limitations

- Stage-1 deterministic retention/identity benchmark without external LLM calls; Stage-2 opt-in closed-loop model continuation is represented honestly as an `Unavailable` arm.
- Proof acceptance semantics stay with an independent checker verdict; summaries and context views never alter the authoritative challenge, permissions, accepted lemma inventory, or final verdict.
