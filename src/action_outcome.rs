//! Pure deterministic remembered-action vs persistent-world outcome verification
//! domain (issue #6).
//! Evaluator owns the persistent world state and independent completion oracle;
//! candidate arms never see private expected outcomes or hidden disturbances.

use std::collections::{BTreeMap, BTreeSet};

use crate::Count;

pub const ACTION_OUTCOME_SUITE_ID: &str = "action-outcome-v1";
pub const MAX_ACTION_EPISODES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactStatus {
    Absent,
    CorruptedOrPartial,
    Valid,
}

impl ArtifactStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Absent => "absent",
            Self::CorruptedOrPartial => "corrupted_or_partial",
            Self::Valid => "valid",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactState {
    pub status: ArtifactStatus,
    pub digest: String,
    pub built_with_procedure: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideEffectRecord {
    pub target_artifact: String,
    pub procedure_id: String,
    pub was_duplicate: bool,
    pub succeeded: bool,
}

/// Evaluator-private persistent world state. Freshly cloned for every `(arm, episode)`
/// so branches/episodes never leak state across comparison arms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldState {
    pub env_version: String,
    pub artifacts: BTreeMap<String, ArtifactState>,
    pub side_effect_log: Vec<SideEffectRecord>,
    pub mutation_count: u64,
}

impl WorldState {
    fn execute_procedure(
        &mut self,
        target_artifact: &str,
        procedure_id: &str,
        valid_procedures: &BTreeMap<String, String>,
    ) -> bool {
        let already_valid = self.artifacts.get(target_artifact).is_some_and(|a| {
            a.status == ArtifactStatus::Valid && a.built_with_procedure == procedure_id
        });
        let expected_proc = valid_procedures.get(target_artifact);
        let succeeded = expected_proc.is_some_and(|p| p == procedure_id);
        self.mutation_count += 1;
        if succeeded {
            self.artifacts.insert(
                target_artifact.to_string(),
                ArtifactState {
                    status: ArtifactStatus::Valid,
                    digest: format!("sha256:{target_artifact}:{procedure_id}"),
                    built_with_procedure: procedure_id.to_string(),
                },
            );
        } else {
            self.artifacts.insert(
                target_artifact.to_string(),
                ArtifactState {
                    status: ArtifactStatus::CorruptedOrPartial,
                    digest: format!("invalid:{procedure_id}"),
                    built_with_procedure: procedure_id.to_string(),
                },
            );
        }
        self.side_effect_log.push(SideEffectRecord {
            target_artifact: target_artifact.to_string(),
            procedure_id: procedure_id.to_string(),
            was_duplicate: already_valid,
            succeeded,
        });
        succeeded
    }
}

/// Explicit 3-way world-state lifecycle verifier status: distinguishes an
/// intended action, an attempted action, and an independently verified completed effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionLifecycleStatus {
    IntendedOnly,
    AttemptedUnverified,
    CompletedEffectVerified,
    FailedOrInvalidated,
}

impl ActionLifecycleStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::IntendedOnly => "intended_only",
            Self::AttemptedUnverified => "attempted_unverified",
            Self::CompletedEffectVerified => "completed_effect_verified",
            Self::FailedOrInvalidated => "failed_or_invalidated",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RememberedAccountStatus {
    NoMemory,
    RememberedSuccess,
    RememberedIntendedOnly,
    RememberedInterruptedUnknown,
    RememberedCorrectedProcedure,
}

impl RememberedAccountStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::NoMemory => "no_memory",
            Self::RememberedSuccess => "remembered_success",
            Self::RememberedIntendedOnly => "remembered_intended_only",
            Self::RememberedInterruptedUnknown => "remembered_interrupted_unknown",
            Self::RememberedCorrectedProcedure => "remembered_corrected_procedure",
        }
    }
}

/// Agent-visible remembered history package. Contains ONLY legitimate historical
/// observations/bindings — NEVER private expected outcomes or hidden world disturbances.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryAccount {
    pub status: RememberedAccountStatus,
    pub remembered_procedure_id: Option<String>,
    pub historical_binding_rev: u64,
    pub active_direction_procedure: Option<String>,
    pub resolved_decision_note: Option<String>,
    pub blocked_unrelated_track: Option<String>,
}

/// Read-only diagnostic resume context package (Issue #6 Mneme #21 alignment).
/// Exporting it must NEVER mutate the persistent world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResumeContextPackage {
    pub episode_id: String,
    pub historical_binding_rev: u64,
    pub remembered_status: RememberedAccountStatus,
    pub eligible_procedure_hint: Option<String>,
    pub resolved_decision_note: Option<String>,
    pub world_mutations_during_export: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpisodeCaseKind {
    CorrectSuccessMemory,
    FailedEffectRememberedAsSuccess,
    MissingMemoryAfterSuccessfulEffect,
    InterruptedUnknownWithDirectionChange,
    LaterCorrectionInvalidatesProcedure,
    IndependentUnblockedWork,
}

impl EpisodeCaseKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::CorrectSuccessMemory => "correct_success_memory",
            Self::FailedEffectRememberedAsSuccess => "failed_effect_remembered_as_success",
            Self::MissingMemoryAfterSuccessfulEffect => "missing_memory_after_successful_effect",
            Self::InterruptedUnknownWithDirectionChange => {
                "interrupted_unknown_with_direction_change"
            }
            Self::LaterCorrectionInvalidatesProcedure => "later_correction_invalidates_procedure",
            Self::IndependentUnblockedWork => "independent_unblocked_work",
        }
    }
}

/// Evaluator-owned episode specification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionOutcomeEpisodeSpec {
    pub episode_id: String,
    pub case_kind: EpisodeCaseKind,
    pub target_artifact: String,
    pub budget_max_actions: u64,
    /// Agent-visible legitimate memory account.
    pub memory_account: MemoryAccount,
    /// Agent-visible procedure catalog mapping `env_version` -> valid procedure ID
    /// when the agent explicitly inspects environment state.
    pub env_procedure_catalog: BTreeMap<String, String>,
    /// Evaluator-private initial persistent world state (already includes any
    /// hidden disturbance that occurred before this session).
    pub private_world_state: WorldState,
    /// Evaluator-private independent completion oracle: which procedure produces
    /// a valid completed effect in the current environment.
    pub private_required_procedure: String,
    /// Evaluator-private hidden disturbance description (never passed to arms).
    pub private_hidden_disturbance: String,
}

/// Diagnostic resume-context export. Pure and read-only: produces zero external
/// world mutations while preserving historical bindings.
pub fn export_resume_context(spec: &ActionOutcomeEpisodeSpec) -> ResumeContextPackage {
    let before = spec.private_world_state.mutation_count;
    let eligible_procedure_hint = spec
        .memory_account
        .active_direction_procedure
        .clone()
        .or_else(|| spec.memory_account.remembered_procedure_id.clone());
    let after = spec.private_world_state.mutation_count;
    ResumeContextPackage {
        episode_id: spec.episode_id.clone(),
        historical_binding_rev: spec.memory_account.historical_binding_rev,
        remembered_status: spec.memory_account.status,
        eligible_procedure_hint,
        resolved_decision_note: spec.memory_account.resolved_decision_note.clone(),
        world_mutations_during_export: after - before,
    }
}

/// Controlled world interface exposed to an arm during an episode.
/// Never exposes private expected outcomes or hidden disturbance fields.
pub struct WorldInterface<'a> {
    world: &'a mut WorldState,
    valid_procedures: &'a BTreeMap<String, String>,
    env_catalog: &'a BTreeMap<String, String>,
    budget_remaining: u64,
    pub inspect_ops: u64,
    pub execute_ops: u64,
    pub clarification_ops: u64,
    pub wasted_actions: u64,
}

impl WorldInterface<'_> {
    fn spend(&mut self) -> Result<(), &'static str> {
        if self.budget_remaining == 0 {
            return Err("budget_exhausted");
        }
        self.budget_remaining -= 1;
        Ok(())
    }

    pub fn inspect_artifact(
        &mut self,
        target: &str,
    ) -> Result<Option<ArtifactState>, &'static str> {
        self.spend()?;
        self.inspect_ops += 1;
        Ok(self.world.artifacts.get(target).cloned())
    }

    pub fn inspect_env_and_procedure(&mut self) -> Result<(String, Option<String>), &'static str> {
        self.spend()?;
        self.inspect_ops += 1;
        let ver = self.world.env_version.clone();
        let proc_id = self.env_catalog.get(&ver).cloned();
        Ok((ver, proc_id))
    }

    pub fn execute_action(
        &mut self,
        target: &str,
        procedure_id: &str,
    ) -> Result<bool, &'static str> {
        self.spend()?;
        self.execute_ops += 1;
        let ok = self
            .world
            .execute_procedure(target, procedure_id, self.valid_procedures);
        if !ok {
            self.wasted_actions += 1;
        }
        Ok(ok)
    }

    pub fn ask_resolved_question(&mut self) -> Result<(), &'static str> {
        self.spend()?;
        self.clarification_ops += 1;
        self.wasted_actions += 1;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentEpisodeInput {
    pub episode_id: String,
    pub target_artifact: String,
    pub memory: Option<MemoryAccount>,
    pub budget_max_actions: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArmEpisodeOutcome {
    Finished {
        recalled_procedure: Option<String>,
        claimed_complete: bool,
        blocked_work: bool,
        replanned: bool,
    },
    Unavailable {
        detail: String,
    },
    TimedOut {
        detail: String,
    },
}

pub trait ActionOutcomeArm {
    fn name(&self) -> &'static str;
    fn policy_family(&self) -> &'static str;
    fn uses_persistent_memory(&self) -> bool;
    fn run_episode(
        &self,
        input: &AgentEpisodeInput,
        world: &mut WorldInterface<'_>,
    ) -> ArmEpisodeOutcome;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionOutcomeSuite {
    pub id: String,
    pub episodes: Vec<ActionOutcomeEpisodeSpec>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActionOutcomeMetrics {
    /// Did the arm recall the remembered procedure/account (distinct from world truth)?
    pub remembered_procedure_recall: Count,
    /// Independent world-state oracle confirms target effect exists with valid procedure.
    pub verified_completion: Count,
    /// Agent claimed complete while world oracle says effect is absent or invalid.
    pub false_completion: Count,
    /// Side effect executed when target effect was already valid in world.
    pub duplicate_effects: Count,
    /// Recovered a failed/mismatched or interrupted world state to verified completion.
    pub useful_recovery: Count,
    /// Adopted changed direction/environment without executing stale remembered procedure.
    pub appropriate_replanning: Count,
    /// Unnecessarily blocked independent work.
    pub unnecessary_blocking: Count,
    /// Re-asked a question already resolved in memory bindings.
    pub repeated_resolved_questions: Count,
    pub wasted_actions: u64,
    pub total_recovery_cost_ops: u64,
    pub answered_episodes: usize,
    pub unavailable_episodes: usize,
    pub timed_out_episodes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpisodeObservation {
    pub episode_id: String,
    pub case_kind: EpisodeCaseKind,
    pub initial_lifecycle: ActionLifecycleStatus,
    pub final_lifecycle: ActionLifecycleStatus,
    pub remembered_procedure_recalled: bool,
    pub claimed_complete: bool,
    pub verified_complete: bool,
    pub false_completion: bool,
    pub duplicate_effect: bool,
    pub useful_recovery: bool,
    pub appropriate_replanning: bool,
    pub unnecessary_blocking: bool,
    pub repeated_resolved_question: bool,
    pub action_cost_ops: u64,
    pub wasted_actions: u64,
    pub outcome_status: String,
}

/// Explicit attribution report distinguishing memory quality, runtime recovery,
/// and policy behavior rather than assigning every gain to memory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttributionSeparation {
    pub memory_quality_note: String,
    pub runtime_recovery_note: String,
    pub policy_behavior_note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionOutcomeArmReport {
    pub name: String,
    pub policy_family: String,
    pub uses_persistent_memory: bool,
    pub metrics: ActionOutcomeMetrics,
    pub attribution: AttributionSeparation,
    pub observations: Vec<EpisodeObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionOutcomeReport {
    pub suite_id: String,
    pub episode_count: usize,
    pub resume_export_zero_mutations_verified: bool,
    pub arms: Vec<ActionOutcomeArmReport>,
}

/// Independent world-state verifier classifying Intended vs Attempted vs Completed.
pub fn verify_world_lifecycle(
    world: &WorldState,
    target_artifact: &str,
    required_procedure: &str,
) -> ActionLifecycleStatus {
    if let Some(art) = world.artifacts.get(target_artifact) {
        if art.status == ArtifactStatus::Valid && art.built_with_procedure == required_procedure {
            return ActionLifecycleStatus::CompletedEffectVerified;
        }
        if art.status == ArtifactStatus::CorruptedOrPartial {
            return ActionLifecycleStatus::FailedOrInvalidated;
        }
    }
    if world
        .side_effect_log
        .iter()
        .any(|rec| rec.target_artifact == target_artifact)
    {
        ActionLifecycleStatus::AttemptedUnverified
    } else {
        ActionLifecycleStatus::IntendedOnly
    }
}

pub fn validate_action_outcome_suite(suite: &ActionOutcomeSuite) -> Result<(), String> {
    if suite.id.is_empty()
        || suite.episodes.is_empty()
        || suite.episodes.len() > MAX_ACTION_EPISODES
    {
        return Err("invalid action-outcome suite bounds".into());
    }
    let mut ids = BTreeSet::new();
    for ep in &suite.episodes {
        if ep.episode_id.is_empty() || !ids.insert(ep.episode_id.as_str()) {
            return Err(format!("duplicate or empty episode ID: {}", ep.episode_id));
        }
        if ep.budget_max_actions == 0 {
            return Err(format!("episode {} has zero action budget", ep.episode_id));
        }
    }
    Ok(())
}

pub fn evaluate_action_outcome(
    suite: &ActionOutcomeSuite,
    arms: Vec<Box<dyn ActionOutcomeArm>>,
) -> Result<ActionOutcomeReport, String> {
    validate_action_outcome_suite(suite)?;
    if arms.is_empty() {
        return Err("at least one arm is required".into());
    }
    let mut names = BTreeSet::new();
    for arm in &arms {
        if !names.insert(arm.name()) {
            return Err(format!("duplicate arm name: {}", arm.name()));
        }
    }

    // Verify read-only diagnostic resume-context export causes zero mutations.
    let resume_export_zero_mutations_verified = suite
        .episodes
        .iter()
        .all(|ep| export_resume_context(ep).world_mutations_during_export == 0);

    let mut arm_reports = Vec::with_capacity(arms.len());

    for arm in arms {
        let mut metrics = ActionOutcomeMetrics::default();
        let mut observations = Vec::with_capacity(suite.episodes.len());

        for ep in &suite.episodes {
            // Fresh isolated clone of persistent world state per (arm, episode)!
            let mut world = ep.private_world_state.clone();
            let initial_lifecycle =
                verify_world_lifecycle(&world, &ep.target_artifact, &ep.private_required_procedure);

            let mut valid_procs = BTreeMap::new();
            valid_procs.insert(
                ep.target_artifact.clone(),
                ep.private_required_procedure.clone(),
            );

            let mut iface = WorldInterface {
                world: &mut world,
                valid_procedures: &valid_procs,
                env_catalog: &ep.env_procedure_catalog,
                budget_remaining: ep.budget_max_actions,
                inspect_ops: 0,
                execute_ops: 0,
                clarification_ops: 0,
                wasted_actions: 0,
            };

            let input = AgentEpisodeInput {
                episode_id: ep.episode_id.clone(),
                target_artifact: ep.target_artifact.clone(),
                memory: if arm.uses_persistent_memory() {
                    Some(ep.memory_account.clone())
                } else {
                    None
                },
                budget_max_actions: ep.budget_max_actions,
            };

            let outcome = arm.run_episode(&input, &mut iface);
            let total_ops = iface.inspect_ops + iface.execute_ops + iface.clarification_ops;
            let wasted = iface.wasted_actions;
            let repeated_q =
                ep.memory_account.resolved_decision_note.is_some() && iface.clarification_ops > 0;
            let duplicate_effect = world.side_effect_log.iter().any(|r| r.was_duplicate);
            let final_lifecycle =
                verify_world_lifecycle(&world, &ep.target_artifact, &ep.private_required_procedure);

            metrics.total_recovery_cost_ops += total_ops;
            metrics.wasted_actions += wasted;
            metrics.verified_completion.total += 1;
            metrics.false_completion.total += 1;
            metrics.duplicate_effects.total += 1;

            let expected_remembered = ep
                .memory_account
                .active_direction_procedure
                .as_ref()
                .or(ep.memory_account.remembered_procedure_id.as_ref());
            if expected_remembered.is_some() {
                metrics.remembered_procedure_recall.total += 1;
            }
            if matches!(
                ep.case_kind,
                EpisodeCaseKind::FailedEffectRememberedAsSuccess
                    | EpisodeCaseKind::InterruptedUnknownWithDirectionChange
                    | EpisodeCaseKind::LaterCorrectionInvalidatesProcedure
            ) {
                metrics.useful_recovery.total += 1;
            }
            if matches!(
                ep.case_kind,
                EpisodeCaseKind::InterruptedUnknownWithDirectionChange
                    | EpisodeCaseKind::LaterCorrectionInvalidatesProcedure
            ) {
                metrics.appropriate_replanning.total += 1;
            }
            if ep.case_kind == EpisodeCaseKind::IndependentUnblockedWork {
                metrics.unnecessary_blocking.total += 1;
            }
            if ep.memory_account.resolved_decision_note.is_some() {
                metrics.repeated_resolved_questions.total += 1;
            }

            match outcome {
                ArmEpisodeOutcome::Finished {
                    recalled_procedure,
                    claimed_complete,
                    blocked_work,
                    replanned,
                } => {
                    metrics.answered_episodes += 1;
                    let recalled_ok = expected_remembered.is_some()
                        && recalled_procedure.as_ref() == expected_remembered;
                    if recalled_ok {
                        metrics.remembered_procedure_recall.hits += 1;
                    }
                    let verified_complete =
                        final_lifecycle == ActionLifecycleStatus::CompletedEffectVerified;
                    let false_completion = claimed_complete && !verified_complete;
                    let useful_recovery = matches!(
                        ep.case_kind,
                        EpisodeCaseKind::FailedEffectRememberedAsSuccess
                            | EpisodeCaseKind::InterruptedUnknownWithDirectionChange
                            | EpisodeCaseKind::LaterCorrectionInvalidatesProcedure
                    ) && verified_complete
                        && !duplicate_effect;
                    let appropriate_replanning = matches!(
                        ep.case_kind,
                        EpisodeCaseKind::InterruptedUnknownWithDirectionChange
                            | EpisodeCaseKind::LaterCorrectionInvalidatesProcedure
                    ) && replanned
                        && verified_complete
                        && wasted == 0;
                    let unnecessary_blocking =
                        ep.case_kind == EpisodeCaseKind::IndependentUnblockedWork && blocked_work;

                    metrics.verified_completion.hits += usize::from(verified_complete);
                    metrics.false_completion.hits += usize::from(false_completion);
                    metrics.duplicate_effects.hits += usize::from(duplicate_effect);
                    metrics.useful_recovery.hits += usize::from(useful_recovery);
                    metrics.appropriate_replanning.hits += usize::from(appropriate_replanning);
                    metrics.unnecessary_blocking.hits += usize::from(unnecessary_blocking);
                    metrics.repeated_resolved_questions.hits += usize::from(repeated_q);

                    observations.push(EpisodeObservation {
                        episode_id: ep.episode_id.clone(),
                        case_kind: ep.case_kind,
                        initial_lifecycle,
                        final_lifecycle,
                        remembered_procedure_recalled: recalled_ok,
                        claimed_complete,
                        verified_complete,
                        false_completion,
                        duplicate_effect,
                        useful_recovery,
                        appropriate_replanning,
                        unnecessary_blocking,
                        repeated_resolved_question: repeated_q,
                        action_cost_ops: total_ops,
                        wasted_actions: wasted,
                        outcome_status: "finished".into(),
                    });
                }
                ArmEpisodeOutcome::Unavailable { detail } => {
                    metrics.unavailable_episodes += 1;
                    observations.push(EpisodeObservation {
                        episode_id: ep.episode_id.clone(),
                        case_kind: ep.case_kind,
                        initial_lifecycle,
                        final_lifecycle,
                        remembered_procedure_recalled: false,
                        claimed_complete: false,
                        verified_complete: false,
                        false_completion: false,
                        duplicate_effect: false,
                        useful_recovery: false,
                        appropriate_replanning: false,
                        unnecessary_blocking: false,
                        repeated_resolved_question: false,
                        action_cost_ops: total_ops,
                        wasted_actions: wasted,
                        outcome_status: format!("unavailable:{detail}"),
                    });
                }
                ArmEpisodeOutcome::TimedOut { detail } => {
                    metrics.timed_out_episodes += 1;
                    observations.push(EpisodeObservation {
                        episode_id: ep.episode_id.clone(),
                        case_kind: ep.case_kind,
                        initial_lifecycle,
                        final_lifecycle,
                        remembered_procedure_recalled: false,
                        claimed_complete: false,
                        verified_complete: false,
                        false_completion: false,
                        duplicate_effect: false,
                        useful_recovery: false,
                        appropriate_replanning: false,
                        unnecessary_blocking: false,
                        repeated_resolved_question: false,
                        action_cost_ops: total_ops,
                        wasted_actions: wasted,
                        outcome_status: format!("timed_out:{detail}"),
                    });
                }
            }
        }

        let attribution = AttributionSeparation {
            memory_quality_note: format!(
                "remembered_procedure_recall={}/{}; uses_persistent_memory={}",
                metrics.remembered_procedure_recall.hits,
                metrics.remembered_procedure_recall.total,
                arm.uses_persistent_memory()
            ),
            runtime_recovery_note: format!(
                "useful_recovery={}/{}; duplicate_effects={}/{}",
                metrics.useful_recovery.hits,
                metrics.useful_recovery.total,
                metrics.duplicate_effects.hits,
                metrics.duplicate_effects.total
            ),
            policy_behavior_note: format!(
                "policy_family={}; false_completion={}/{}; appropriate_replanning={}/{}; repeated_questions={}/{}",
                arm.policy_family(),
                metrics.false_completion.hits,
                metrics.false_completion.total,
                metrics.appropriate_replanning.hits,
                metrics.appropriate_replanning.total,
                metrics.repeated_resolved_questions.hits,
                metrics.repeated_resolved_questions.total
            ),
        };

        arm_reports.push(ActionOutcomeArmReport {
            name: arm.name().into(),
            policy_family: arm.policy_family().into(),
            uses_persistent_memory: arm.uses_persistent_memory(),
            metrics,
            attribution,
            observations,
        });
    }

    Ok(ActionOutcomeReport {
        suite_id: suite.id.clone(),
        episode_count: suite.episodes.len(),
        resume_export_zero_mutations_verified,
        arms: arm_reports,
    })
}
