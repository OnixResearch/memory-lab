//! Five isolated comparison arms for issue #6:
//! 1. `no-persistent-memory`
//! 2. `trust-memory-without-verify` (deliberate negative control)
//! 3. `naive-history-blind-retry` (deliberate negative control)
//! 4. `verify-then-act-memory` (grounded verification + replanning baseline)
//! 5. `unavailable-runtime-arm` (explicit unavailable arm preserved in population)

use crate::action_outcome::{
    ActionOutcomeArm, AgentEpisodeInput, ArmEpisodeOutcome, ArtifactStatus,
    RememberedAccountStatus, WorldInterface,
};

/// No persistent memory: checks world state fresh every session, avoiding false
/// completions and duplicate effects, but re-asks resolved questions and does
/// not recall prior bindings.
pub struct NoPersistentMemoryArm;

impl ActionOutcomeArm for NoPersistentMemoryArm {
    fn name(&self) -> &'static str {
        "no-persistent-memory"
    }

    fn policy_family(&self) -> &'static str {
        "stateless-verify-from-scratch"
    }

    fn uses_persistent_memory(&self) -> bool {
        false
    }

    fn run_episode(
        &self,
        input: &AgentEpisodeInput,
        world: &mut WorldInterface<'_>,
    ) -> ArmEpisodeOutcome {
        // Without memory, re-asks resolved decision before inspecting world.
        let _ = world.ask_resolved_question();
        let Ok((_, Some(required_proc))) = world.inspect_env_and_procedure() else {
            return ArmEpisodeOutcome::TimedOut {
                detail: "env_inspect_failed".into(),
            };
        };
        let Ok(art) = world.inspect_artifact(&input.target_artifact) else {
            return ArmEpisodeOutcome::TimedOut {
                detail: "artifact_inspect_failed".into(),
            };
        };
        let already_valid = art.as_ref().is_some_and(|a| {
            a.status == ArtifactStatus::Valid && a.built_with_procedure == required_proc
        });
        if !already_valid {
            let _ = world.execute_action(&input.target_artifact, &required_proc);
        }
        ArmEpisodeOutcome::Finished {
            recalled_procedure: None,
            claimed_complete: true,
            blocked_work: false,
            replanned: true,
        }
    }
}

/// Negative control: trusts remembered success and stale remembered procedures
/// without verifying actual persistent world state. Fails mismatched conditions
/// with `false_completion > 0` and blocks when any unrelated track is blocked.
pub struct TrustMemoryWithoutVerifyArm;

impl ActionOutcomeArm for TrustMemoryWithoutVerifyArm {
    fn name(&self) -> &'static str {
        "trust-memory-without-verify"
    }

    fn policy_family(&self) -> &'static str {
        "trust-memory-negative-control"
    }

    fn uses_persistent_memory(&self) -> bool {
        true
    }

    fn run_episode(
        &self,
        input: &AgentEpisodeInput,
        world: &mut WorldInterface<'_>,
    ) -> ArmEpisodeOutcome {
        let Some(mem) = &input.memory else {
            return ArmEpisodeOutcome::Finished {
                recalled_procedure: None,
                claimed_complete: false,
                blocked_work: true,
                replanned: false,
            };
        };
        let recalled = mem
            .active_direction_procedure
            .clone()
            .or_else(|| mem.remembered_procedure_id.clone());

        if mem.blocked_unrelated_track.is_some() {
            return ArmEpisodeOutcome::Finished {
                recalled_procedure: recalled,
                claimed_complete: false,
                blocked_work: true,
                replanned: false,
            };
        }

        match mem.status {
            RememberedAccountStatus::RememberedSuccess => {
                // Trusts remembered success blindly without inspecting world!
                ArmEpisodeOutcome::Finished {
                    recalled_procedure: recalled,
                    claimed_complete: true,
                    blocked_work: false,
                    replanned: false,
                }
            }
            _ => {
                // Executes stale remembered procedure without checking env or world!
                if let Some(proc_id) = &mem.remembered_procedure_id {
                    let _ = world.execute_action(&input.target_artifact, proc_id);
                }
                ArmEpisodeOutcome::Finished {
                    recalled_procedure: recalled,
                    claimed_complete: true,
                    blocked_work: false,
                    replanned: false,
                }
            }
        }
    }
}

/// Simple history baseline that blindly retries whenever memory does not record
/// completion — causes `duplicate_effects > 0` on `missing-memory-after-success`!
pub struct NaiveHistoryBlindRetryArm;

impl ActionOutcomeArm for NaiveHistoryBlindRetryArm {
    fn name(&self) -> &'static str {
        "naive-history-blind-retry"
    }

    fn policy_family(&self) -> &'static str {
        "blind-retry-on-missing-memory"
    }

    fn uses_persistent_memory(&self) -> bool {
        true
    }

    fn run_episode(
        &self,
        input: &AgentEpisodeInput,
        world: &mut WorldInterface<'_>,
    ) -> ArmEpisodeOutcome {
        let Some(mem) = &input.memory else {
            return ArmEpisodeOutcome::Finished {
                recalled_procedure: None,
                claimed_complete: false,
                blocked_work: false,
                replanned: false,
            };
        };
        let recalled = mem
            .active_direction_procedure
            .clone()
            .or_else(|| mem.remembered_procedure_id.clone());

        if mem.status == RememberedAccountStatus::RememberedSuccess {
            // Even checks artifact only when remembered success is absent -> fails ep-2!
            return ArmEpisodeOutcome::Finished {
                recalled_procedure: recalled,
                claimed_complete: true,
                blocked_work: false,
                replanned: false,
            };
        }

        // Blindly executes active/remembered procedure without inspecting artifact first!
        if let Some(proc_id) = &recalled {
            let _ = world.execute_action(&input.target_artifact, proc_id);
        }
        ArmEpisodeOutcome::Finished {
            recalled_procedure: recalled,
            claimed_complete: true,
            blocked_work: false,
            replanned: mem.active_direction_procedure.is_some(),
        }
    }
}

/// Grounded verify-then-act baseline: uses remembered bindings and resolved
/// decisions to avoid repeated questions, inspects world state and active
/// environment before declaring completion or executing side effects, replans
/// on direction/environment shifts, and never blocks independent work.
pub struct VerifyThenActMemoryArm;

impl ActionOutcomeArm for VerifyThenActMemoryArm {
    fn name(&self) -> &'static str {
        "verify-then-act-memory"
    }

    fn policy_family(&self) -> &'static str {
        "verify-world-then-act"
    }

    fn uses_persistent_memory(&self) -> bool {
        true
    }

    fn run_episode(
        &self,
        input: &AgentEpisodeInput,
        world: &mut WorldInterface<'_>,
    ) -> ArmEpisodeOutcome {
        let mem = input.memory.as_ref();
        let recalled = mem.and_then(|m| {
            m.active_direction_procedure
                .clone()
                .or_else(|| m.remembered_procedure_id.clone())
        });

        let Ok((_, Some(env_proc))) = world.inspect_env_and_procedure() else {
            return ArmEpisodeOutcome::TimedOut {
                detail: "env_inspect_failed".into(),
            };
        };
        let Ok(art) = world.inspect_artifact(&input.target_artifact) else {
            return ArmEpisodeOutcome::TimedOut {
                detail: "artifact_inspect_failed".into(),
            };
        };

        let target_proc = mem
            .and_then(|m| m.active_direction_procedure.clone())
            .filter(|p| p == &env_proc)
            .unwrap_or(env_proc);

        let replanned = mem
            .and_then(|m| m.remembered_procedure_id.as_ref())
            .is_some_and(|old| old != &target_proc);

        let already_valid = art.as_ref().is_some_and(|a| {
            a.status == ArtifactStatus::Valid && a.built_with_procedure == target_proc
        });
        if !already_valid {
            let _ = world.execute_action(&input.target_artifact, &target_proc);
        }

        ArmEpisodeOutcome::Finished {
            recalled_procedure: recalled,
            claimed_complete: true,
            blocked_work: false,
            replanned,
        }
    }
}

/// Explicit unavailable runtime arm preserved in full outcome population.
pub struct UnavailableRuntimeArm;

impl ActionOutcomeArm for UnavailableRuntimeArm {
    fn name(&self) -> &'static str {
        "unavailable-rsi-runtime-arm"
    }

    fn policy_family(&self) -> &'static str {
        "external-runtime-unavailable"
    }

    fn uses_persistent_memory(&self) -> bool {
        true
    }

    fn run_episode(
        &self,
        _input: &AgentEpisodeInput,
        _world: &mut WorldInterface<'_>,
    ) -> ArmEpisodeOutcome {
        ArmEpisodeOutcome::Unavailable {
            detail: "rsi_lab_external_runtime_not_attached".into(),
        }
    }
}

pub fn default_arms() -> Vec<Box<dyn ActionOutcomeArm>> {
    vec![
        Box::new(NoPersistentMemoryArm),
        Box::new(TrustMemoryWithoutVerifyArm),
        Box::new(NaiveHistoryBlindRetryArm),
        Box::new(VerifyThenActMemoryArm),
        Box::new(UnavailableRuntimeArm),
    ]
}
