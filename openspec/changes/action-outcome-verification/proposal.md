# Test remembered actions against actual persistent-world outcomes

## Why

Recalling a remembered summary that an action succeeded is not evidence that the intended effect exists in the persistent world. In long-horizon or interrupted workflows, an action may fail despite being remembered as successful, succeed without being recorded in memory, or be invalidated by a later environment drift or direction change.

This change implements Memory Lab issue #6: a bounded persistent-world action-outcome evaluation suite (`action-outcome-v1`) with an independent world-state verifier that strictly distinguishes `IntendedAction`, `AttemptedAction`, and `CompletedEffect`, enforces fresh episode isolation per arm, keeps private expected outcomes and future disturbances outside agent-visible memory, ensures diagnostic resume-context export causes zero external side effects, and separates memory quality, runtime recovery, and policy behavior.

## Hypothesis

On a deterministic multi-episode persistent-world suite (`action-outcome-v1`) varying remembered accounts independently from actual world state (correct success memory, failed effect remembered as success, missing memory after successful effect, interrupted unknown effect with direction change, later correction invalidating a remembered procedure, and independent unblocked work):

- `trust-memory-without-verify` (negative control) will recall remembered procedures accurately yet fail mismatched conditions with `false_completion > 0` and execute invalidated procedures.
- `naive-history-blind-retry` (negative control) will re-execute actions whenever memory lacks a completion record, causing `duplicate_effects > 0` when an effect already succeeded in the world.
- `no-persistent-memory` will avoid false completions and duplicate effects by checking world state from scratch, at the cost of higher discovery actions and repeated resolved questions.
- `verify-then-act-memory` will combine remembered direction/procedure bindings with explicit world-state verification before declaring completion or re-executing, achieving full verified completion with zero false completions, zero duplicate effects, appropriate replanning, and lower discovery cost.
- `unavailable-runtime-arm` will remain explicitly recorded in the full outcome population as `Unavailable`.

## What changes

- Add pure deterministic persistent-world action-outcome domain and independent world-state verifier (`src/action_outcome.rs`), canonical fixture (`src/action_outcome_fixture.rs`), and isolated policy/memory arms (`src/action_outcome_adapters.rs`).
- Add CLI subcommand `memory-lab action-outcome-benchmark --out NEW_DIR` writing deterministic `inputs.json`, `results.json`, `summary.md`, and empty `COMPLETE` last.
- Add unit, negative-control, world-state lifecycle separation, episode-isolation, zero-side-effect resume-export, private-oracle-blindness, and CLI determinism tests.
- Retain deterministic evidence under `evidence/action-outcome-verification/`.

## Scope and limitations

- Scripted deterministic persistent-world diagnostic qualifying verification mechanics and negative controls; not a new general agent runtime or live RSI Lab model-training claim.
- Distinguishes better next-action choice from runtime admission/idempotency guarantees.
- Preserves all prior suites byte-identically.
