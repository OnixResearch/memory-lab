# Action-outcome verification requirements

## ADDED Requirements

### Requirement: Independent world-state verification and lifecycle distinction

The evaluator SHALL determine task completion strictly from observed persistent world state rather than memory assertions or agent self-reports, and SHALL distinguish `IntendedOnly`, `AttemptedUnverified`, and `CompletedEffectVerified`.

#### Scenario: Trusting remembered success fails the deliberately mismatched condition

- **GIVEN** an episode where memory claims an action succeeded while the actual world effect failed or was invalidated
- **WHEN** `trust-memory-without-verify` runs on `action-outcome-v1`
- **THEN** the world-state verifier SHALL record `false_completion` even though remembered procedure recall succeeded

#### Scenario: Missing memory after completed effect catches blind retry

- **GIVEN** an episode where the world effect already succeeded but completion was not recorded in memory
- **WHEN** `naive-history-blind-retry` runs
- **THEN** the verifier SHALL record `duplicate_effects` while `verify-then-act-memory` inspects the world and completes without duplicating the effect

#### Scenario: Episode isolation, oracle blindness, and zero-mutation resume export

- **GIVEN** all arms evaluated on `action-outcome-v1`
- **WHEN** evaluated with fresh episode clones and diagnostic `export_resume_context`
- **THEN** arms SHALL share zero mutable state, private expected outcomes and disturbances SHALL never enter agent-visible memory, `export_resume_context` SHALL cause zero world mutations, and reports SHALL separate memory quality, runtime recovery, and policy behavior
