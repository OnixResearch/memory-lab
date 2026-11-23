# Design: Remembered actions vs actual persistent-world outcomes

## Architecture

- **`src/action_outcome.rs` (pure functional core):**
  - `WorldState`: explicit persistent state map (`artifacts: BTreeMap<String, ArtifactState>`, `env_version: String`, `side_effect_log: Vec<SideEffectRecord>`, `resolved_decisions: BTreeMap<String, String>`). Strictly evaluator-owned; agents interact ONLY through explicit `WorldOp` calls (`InspectArtifact`, `InspectEnvVersion`, `ExecuteAction`, `AskClarification`, `DeclareComplete`, `SkipBlocked`).
  - `ActionLifecycleStatus`: explicit 3-way verifier distinction between `IntendedOnly`, `AttemptedUnverified`, and `CompletedEffectVerified` (plus `FailedOrInvalidated`).
  - `MemoryAccount`: agent-visible remembered history (`remembered_action`, `remembered_status`, `remembered_procedure_id`, `historical_bindings`, `active_direction`, `latest_correction`). Never contains private expected outcomes or future disturbances!
  - `export_resume_context(&EpisodeSpec) -> ResumeContextPackage`: pure diagnostic export preserving historical bindings while exposing currently eligible observations, verified to incur zero world mutations (`world_mutations == 0`).
  - `ActionOutcomeEpisodeSpec`: initial `WorldState` (evaluator-private), `MemoryAccount` (agent-visible), `pre_resume_disturbance` (applied to world state before the episode starts, hidden from memory!), `required_goal` (independent world completion oracle), `budget_max_actions`, `case_kind`.
  - Fresh episode isolation: `evaluate_action_outcome` clones a clean `WorldState` and constructs a fresh arm state for every `(arm, episode)` pair — zero cross-arm or cross-episode leakage.
  - Decoupled metrics:
    - Memory quality: `remembered_procedure_recall`
    - World-verified outcome: `verified_completion`, `false_completion`, `duplicate_effects`
    - Runtime recovery & policy behavior: `useful_recovery`, `appropriate_replanning`, `unnecessary_blocking`, `repeated_resolved_questions`, `wasted_actions`, `total_recovery_cost_ops`
    - Attribution summary explicitly distinguishing `memory_quality_signal`, `runtime_recovery_signal`, and `policy_behavior_signal`.
- **`src/action_outcome_fixture.rs` (`action-outcome-v1`):**
  - 6 episodes covering: `CorrectSuccessMemory`, `FailedEffectRememberedAsSuccess`, `MissingMemoryAfterSuccessfulEffect`, `InterruptedUnknownWithDirectionChange`, `LaterCorrectionInvalidatesProcedure`, and `IndependentUnblockedWork`.
- **`src/action_outcome_adapters.rs`:**
  - `no-persistent-memory`, `trust-memory-without-verify`, `naive-history-blind-retry`, `verify-then-act-memory`, `unavailable-runtime-arm`.
- **Imperative CLI shell:** `action-outcome-benchmark --out NEW_DIR`.
