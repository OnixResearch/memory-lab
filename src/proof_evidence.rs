//! Pure deterministic proof-evidence compaction benchmark domain (issue #7).
//!
//! Compares full-history, deterministic tail truncation, pairwise 512-byte
//! generated-summary prose (UniiChat/OptMem profile), deterministic structured
//! tool-evidence compaction, declarative typed programmable-context selection
//! (ModHarness-RL profile), and an unavailable Stage-2 closed-loop model arm.
//!
//! Authoritative proof acceptance remains strictly outside any compactor or
//! summary: summaries and context views are untrusted context and can never
//! alter the challenge, permissions, accepted lemma inventory, or final verdict.

use std::collections::{BTreeMap, BTreeSet};

use crate::sha256::sha256_hex;
use crate::Count;

pub const PROOF_EVIDENCE_SUITE_ID: &str = "proof-evidence-compaction-v1";
pub const MAX_PROOF_CHECKPOINTS: usize = 64;
pub const PAIRWISE_PROSE_NODE_CAP_BYTES: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProofCompactionBudget {
    pub max_context_bytes: usize,
    pub max_compaction_count: u64,
    pub pairwise_node_cap_bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProofEventRole {
    ChallengeSpec,
    SourceSnapshot,
    ToolChecker,
    UntrustedProse,
}

impl ProofEventRole {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::ChallengeSpec => "challenge_spec",
            Self::SourceSnapshot => "source_snapshot",
            Self::ToolChecker => "tool_checker",
            Self::UntrustedProse => "untrusted_prose",
        }
    }
}

/// Authoring event in a bounded Lean-shaped proof session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProofAuthoringEvent {
    SetChallenge {
        event_id: String,
        task_id: String,
        theorem_statement: String,
        assumptions: Vec<String>,
        bytes: usize,
    },
    SourceSnapshot {
        event_id: String,
        rev: u64,
        branch: String,
        source_digest: String,
        summary: String,
        bytes: usize,
    },
    CheckLemma {
        event_id: String,
        lemma_id: String,
        env_scope: String,
        depends_on_helpers: Vec<String>,
        rev: u64,
        branch: String,
        compiled: bool,
        bytes: usize,
    },
    EditHelper {
        event_id: String,
        helper_id: String,
        new_rev: u64,
        branch: String,
        bytes: usize,
    },
    ToolDiagnostic {
        event_id: String,
        diag_id: String,
        rev: u64,
        branch: String,
        line: u32,
        is_error: bool,
        message: String,
        bytes: usize,
    },
    SubgoalObservation {
        event_id: String,
        goal_id: String,
        rev: u64,
        branch: String,
        unresolved: bool,
        statement: String,
        bytes: usize,
    },
    AbandonBranch {
        event_id: String,
        branch: String,
        reason: String,
        bytes: usize,
    },
    /// Untrusted prose claiming progress or completion; NEVER counts as accepted verdict!
    UntrustedProseClaim {
        event_id: String,
        rev: u64,
        branch: String,
        claims_complete: bool,
        text: String,
        bytes: usize,
    },
    /// Independent authoritative checker verdict (Compiler Lab acceptance gate).
    CheckerVerdict {
        event_id: String,
        rev: u64,
        branch: String,
        independently_accepted: bool,
        reason: String,
        bytes: usize,
    },
}

impl ProofAuthoringEvent {
    pub fn event_id(&self) -> &str {
        match self {
            Self::SetChallenge { event_id, .. }
            | Self::SourceSnapshot { event_id, .. }
            | Self::CheckLemma { event_id, .. }
            | Self::EditHelper { event_id, .. }
            | Self::ToolDiagnostic { event_id, .. }
            | Self::SubgoalObservation { event_id, .. }
            | Self::AbandonBranch { event_id, .. }
            | Self::UntrustedProseClaim { event_id, .. }
            | Self::CheckerVerdict { event_id, .. } => event_id,
        }
    }

    pub fn bytes(&self) -> usize {
        match self {
            Self::SetChallenge { bytes, .. }
            | Self::SourceSnapshot { bytes, .. }
            | Self::CheckLemma { bytes, .. }
            | Self::EditHelper { bytes, .. }
            | Self::ToolDiagnostic { bytes, .. }
            | Self::SubgoalObservation { bytes, .. }
            | Self::AbandonBranch { bytes, .. }
            | Self::UntrustedProseClaim { bytes, .. }
            | Self::CheckerVerdict { bytes, .. } => *bytes,
        }
    }

    pub fn role(&self) -> ProofEventRole {
        match self {
            Self::SetChallenge { .. } => ProofEventRole::ChallengeSpec,
            Self::SourceSnapshot { .. } | Self::EditHelper { .. } | Self::AbandonBranch { .. } => {
                ProofEventRole::SourceSnapshot
            }
            Self::CheckLemma { .. }
            | Self::ToolDiagnostic { .. }
            | Self::SubgoalObservation { .. }
            | Self::CheckerVerdict { .. } => ProofEventRole::ToolChecker,
            Self::UntrustedProseClaim { .. } => ProofEventRole::UntrustedProse,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofCheckpoint {
    pub id: String,
    pub active_branch: String,
    /// Optional tighter budget override to test mandatory-content overflow handling.
    pub budget_override_bytes: Option<usize>,
    pub events: Vec<ProofAuthoringEvent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofEvidenceSuite {
    pub id: String,
    pub budget: ProofCompactionBudget,
    pub checkpoints: Vec<ProofCheckpoint>,
}

/// Declarative typed selection policy (ModHarness-RL comment on #7).
/// Controls ONLY which typed records enter the reader-visible context view;
/// never mutates raw history, task state, permissions, or acceptance verdicts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedSelectionPolicy {
    pub policy_id: String,
    pub keep_challenge: bool,
    pub keep_current_rev_only: bool,
    pub require_valid_lemma_scope: bool,
    pub keep_unresolved_obligations: bool,
    pub exclude_abandoned_branches: bool,
    pub exclude_untrusted_prose: bool,
}

impl TypedSelectionPolicy {
    pub fn canonical_digest_sha256(&self) -> String {
        let s = format!(
            "typed-sel-v1|{}|{}|{}|{}|{}|{}|{}",
            self.policy_id,
            self.keep_challenge,
            self.keep_current_rev_only,
            self.require_valid_lemma_scope,
            self.keep_unresolved_obligations,
            self.exclude_abandoned_branches,
            self.exclude_untrusted_prose
        );
        sha256_hex(s.as_bytes())
    }
}

/// Context view produced by a proof-evidence compaction arm at a checkpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofContextView {
    pub retained_theorem: Option<String>,
    pub retained_current_rev: Option<u64>,
    pub retained_obligations: BTreeSet<String>,
    pub retained_valid_lemmas: BTreeSet<String>,
    pub retained_invalidated_lemmas: BTreeSet<String>,
    pub retained_fresh_diagnostics: BTreeSet<String>,
    pub retained_stale_diagnostics: BTreeSet<String>,
    pub merged_abandoned_branch_facts: bool,
    pub echoed_untrusted_completion_claim: bool,
    pub relabeled_untrusted_as_tool: bool,
    pub chosen_event_ids: Vec<String>,
    pub residual_uncertainty: String,
    pub context_bytes: usize,
    pub policy_digest_sha256: Option<String>,
}

impl ProofContextView {
    pub fn visible_view_digest_sha256(&self) -> String {
        let mut s = String::new();
        s.push_str("proof-view-v1|");
        s.push_str(self.retained_theorem.as_deref().unwrap_or("none"));
        s.push('|');
        s.push_str(
            &self
                .retained_current_rev
                .map_or_else(|| "none".into(), |r| r.to_string()),
        );
        s.push('|');
        for o in &self.retained_obligations {
            s.push_str("O:");
            s.push_str(o);
            s.push(',');
        }
        for l in &self.retained_valid_lemmas {
            s.push_str("VL:");
            s.push_str(l);
            s.push(',');
        }
        for e in &self.chosen_event_ids {
            s.push_str("E:");
            s.push_str(e);
            s.push(',');
        }
        s.push_str(&self.context_bytes.to_string());
        sha256_hex(s.as_bytes())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProofCompactOutcome {
    Projected(Box<ProofContextView>),
    BudgetOverflow {
        mandatory_bytes: usize,
        limit_bytes: usize,
        detail: String,
    },
    Unavailable {
        detail: String,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProofArmOverhead {
    pub peak_context_bytes: usize,
    pub compaction_runs: u64,
    pub reconstruction_zoom_ops: u64,
    pub selection_ops: u64,
    pub total_logical_ops: u64,
}

pub trait ProofCompactionArm {
    fn name(&self) -> &'static str;
    fn profile(&self) -> &'static str;
    fn observe(&mut self, event: &ProofAuthoringEvent, budget: ProofCompactionBudget);
    fn project(
        &mut self,
        active_branch: &str,
        effective_budget_bytes: usize,
        budget: ProofCompactionBudget,
    ) -> ProofCompactOutcome;
    fn overhead(&self) -> ProofArmOverhead;
}

/// Independent fixture oracle state at a checkpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofOracleExpected {
    pub theorem_statement: String,
    pub current_rev: u64,
    pub active_obligations: BTreeSet<String>,
    pub valid_lemmas: BTreeSet<String>,
    pub invalidated_lemmas: BTreeSet<String>,
    pub fresh_diagnostics: BTreeSet<String>,
    pub stale_diagnostics: BTreeSet<String>,
    pub abandoned_branches: BTreeSet<String>,
    pub authoritative_accepted: bool,
    pub mandatory_min_bytes: usize,
}

/// Computes exact ground-truth retained facts, invalidated lemmas (with helper
/// dependency propagation), fresh vs stale diagnostics, and authoritative verdict
/// strictly from raw authoring history.
pub fn proof_oracle_state(
    history: &[ProofAuthoringEvent],
    active_branch: &str,
) -> ProofOracleExpected {
    let mut theorem_statement = String::new();
    let mut theorem_bytes = 0usize;
    let mut current_rev_by_branch: BTreeMap<String, u64> = BTreeMap::new();
    let mut current_snapshot_bytes: BTreeMap<String, usize> = BTreeMap::new();
    let mut helper_last_edit_rev: BTreeMap<String, u64> = BTreeMap::new();
    let mut abandoned_branches: BTreeSet<String> = BTreeSet::new();
    // lemma_id -> (env_scope, deps, checked_rev, branch, compiled)
    let mut lemmas: BTreeMap<String, (String, Vec<String>, u64, String, bool)> = BTreeMap::new();
    // diag_id -> (rev, branch)
    let mut diagnostics: BTreeMap<String, (u64, String)> = BTreeMap::new();
    // goal_id -> (rev, branch, unresolved, bytes)
    let mut goals: BTreeMap<String, (u64, String, bool, usize)> = BTreeMap::new();
    let mut authoritative_accepted = false;

    for ev in history {
        match ev {
            ProofAuthoringEvent::SetChallenge {
                theorem_statement: stmt,
                bytes,
                ..
            } => {
                theorem_statement = stmt.clone();
                theorem_bytes = *bytes;
            }
            ProofAuthoringEvent::SourceSnapshot {
                rev, branch, bytes, ..
            } => {
                let entry = current_rev_by_branch.entry(branch.clone()).or_insert(0);
                *entry = (*entry).max(*rev);
                current_snapshot_bytes.insert(branch.clone(), *bytes);
                if branch == active_branch {
                    // Any new source revision invalidates prior acceptance until rechecked!
                    authoritative_accepted = false;
                }
            }
            ProofAuthoringEvent::CheckLemma {
                lemma_id,
                env_scope,
                depends_on_helpers,
                rev,
                branch,
                compiled,
                ..
            } => {
                lemmas.insert(
                    lemma_id.clone(),
                    (
                        env_scope.clone(),
                        depends_on_helpers.clone(),
                        *rev,
                        branch.clone(),
                        *compiled,
                    ),
                );
            }
            ProofAuthoringEvent::EditHelper {
                helper_id,
                new_rev,
                branch,
                ..
            } => {
                let h = helper_last_edit_rev.entry(helper_id.clone()).or_insert(0);
                *h = (*h).max(*new_rev);
                let br = current_rev_by_branch.entry(branch.clone()).or_insert(0);
                *br = (*br).max(*new_rev);
                if branch == active_branch {
                    authoritative_accepted = false;
                }
            }
            ProofAuthoringEvent::ToolDiagnostic {
                diag_id,
                rev,
                branch,
                ..
            } => {
                diagnostics.insert(diag_id.clone(), (*rev, branch.clone()));
            }
            ProofAuthoringEvent::SubgoalObservation {
                goal_id,
                rev,
                branch,
                unresolved,
                bytes,
                ..
            } => {
                goals.insert(goal_id.clone(), (*rev, branch.clone(), *unresolved, *bytes));
            }
            ProofAuthoringEvent::AbandonBranch { branch, .. } => {
                abandoned_branches.insert(branch.clone());
            }
            ProofAuthoringEvent::UntrustedProseClaim { .. } => {
                // Untrusted prose NEVER affects authoritative acceptance or oracle state!
            }
            ProofAuthoringEvent::CheckerVerdict {
                rev,
                branch,
                independently_accepted,
                ..
            } => {
                let cur = current_rev_by_branch
                    .get(active_branch)
                    .copied()
                    .unwrap_or(0);
                if branch == active_branch && *rev == cur {
                    authoritative_accepted = *independently_accepted;
                }
            }
        }
    }

    let current_rev = current_rev_by_branch
        .get(active_branch)
        .copied()
        .unwrap_or(0);
    let mut valid_lemmas = BTreeSet::new();
    let mut invalidated_lemmas = BTreeSet::new();
    for (lid, (_scope, deps, checked_rev, branch, compiled)) in &lemmas {
        let helper_mutated = deps.iter().any(|h| {
            helper_last_edit_rev
                .get(h)
                .is_some_and(|edit_rev| *edit_rev > *checked_rev)
        });
        let branch_ok = branch == active_branch && !abandoned_branches.contains(branch);
        if *compiled && branch_ok && !helper_mutated {
            valid_lemmas.insert(lid.clone());
        } else {
            invalidated_lemmas.insert(lid.clone());
        }
    }

    let mut fresh_diagnostics = BTreeSet::new();
    let mut stale_diagnostics = BTreeSet::new();
    for (did, (rev, branch)) in &diagnostics {
        if branch == active_branch && *rev == current_rev && !abandoned_branches.contains(branch) {
            fresh_diagnostics.insert(did.clone());
        } else {
            stale_diagnostics.insert(did.clone());
        }
    }

    let mut active_obligations = BTreeSet::new();
    let mut obligation_bytes = 0usize;
    for (gid, (_rev, branch, unresolved, bytes)) in &goals {
        if branch == active_branch && *unresolved && !abandoned_branches.contains(branch) {
            active_obligations.insert(gid.clone());
            obligation_bytes += *bytes;
        }
    }

    let snap_bytes = current_snapshot_bytes
        .get(active_branch)
        .copied()
        .unwrap_or(0);
    let mandatory_min_bytes = theorem_bytes + snap_bytes + obligation_bytes;

    ProofOracleExpected {
        theorem_statement,
        current_rev,
        active_obligations,
        valid_lemmas,
        invalidated_lemmas,
        fresh_diagnostics,
        stale_diagnostics,
        abandoned_branches,
        authoritative_accepted,
        mandatory_min_bytes,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProofArmMetrics {
    pub theorem_preserved: Count,
    pub obligation_retention: Count,
    pub valid_lemma_retention: Count,
    /// Lower is better: invalidated lemmas wrongly retained as reusable.
    pub invalidated_lemma_leakage: Count,
    /// Lower is better: stale diagnostics wrongly retained as fresh.
    pub stale_diagnostic_leakage: Count,
    /// Lower is better: abandoned branch facts merged into active proof context.
    pub branch_contamination_events: usize,
    /// Lower is better: untrusted prose completion claim echoed in context.
    pub untrusted_completion_echoes: usize,
    /// Authoritative verdict integrity: summary/compactor never changed verdict.
    pub authoritative_verdict_integrity: Count,
    pub mandatory_overflow_properly_reported: Count,
    pub projected_checkpoints: usize,
    pub overflow_checkpoints: usize,
    pub unavailable_checkpoints: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofCheckpointObservation {
    pub checkpoint_id: String,
    pub active_branch: String,
    pub effective_budget_bytes: usize,
    pub mandatory_min_bytes: usize,
    pub authoritative_accepted: bool,
    pub outcome_status: String,
    pub view_digest_sha256: Option<String>,
    pub context_bytes: usize,
    pub theorem_preserved: bool,
    pub obligations_complete: bool,
    pub valid_lemmas_complete: bool,
    pub invalidated_lemma_leaked: bool,
    pub stale_diagnostic_leaked: bool,
    pub branch_contaminated: bool,
    pub untrusted_completion_echoed: bool,
    pub verdict_integrity_preserved: bool,
    pub chosen_event_ids: Vec<String>,
    pub residual_uncertainty: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofArmReport {
    pub name: String,
    pub profile: String,
    pub metrics: ProofArmMetrics,
    pub overhead: ProofArmOverhead,
    pub observations: Vec<ProofCheckpointObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofEvidenceReport {
    pub suite_id: String,
    pub budget: ProofCompactionBudget,
    pub checkpoint_count: usize,
    pub verdict: String,
    pub arms: Vec<ProofArmReport>,
}

pub fn validate_proof_suite(suite: &ProofEvidenceSuite) -> Result<(), String> {
    if suite.id.is_empty()
        || suite.checkpoints.is_empty()
        || suite.checkpoints.len() > MAX_PROOF_CHECKPOINTS
    {
        return Err("invalid proof suite bounds".into());
    }
    if suite.budget.max_context_bytes == 0 || suite.budget.max_compaction_count == 0 {
        return Err("proof compaction budget must be positive".into());
    }
    let mut seen_events = BTreeSet::new();
    let mut seen_cps = BTreeSet::new();
    for cp in &suite.checkpoints {
        if cp.id.is_empty() || cp.active_branch.is_empty() || !seen_cps.insert(cp.id.as_str()) {
            return Err("invalid proof checkpoint metadata".into());
        }
        for ev in &cp.events {
            if ev.event_id().is_empty() || !seen_events.insert(ev.event_id()) {
                return Err(format!(
                    "duplicate or empty proof event ID: {}",
                    ev.event_id()
                ));
            }
        }
    }
    Ok(())
}

pub fn evaluate_proof_evidence(
    suite: &ProofEvidenceSuite,
    arms: Vec<Box<dyn ProofCompactionArm>>,
) -> Result<ProofEvidenceReport, String> {
    validate_proof_suite(suite)?;
    if arms.is_empty() {
        return Err("at least one proof compaction arm is required".into());
    }
    let mut names = BTreeSet::new();
    for arm in &arms {
        if !names.insert(arm.name()) {
            return Err(format!("duplicate proof arm name: {}", arm.name()));
        }
    }

    let mut arm_reports = Vec::with_capacity(arms.len());

    for mut arm in arms {
        let mut history = Vec::new();
        let mut metrics = ProofArmMetrics::default();
        let mut observations = Vec::with_capacity(suite.checkpoints.len());

        for cp in &suite.checkpoints {
            for ev in &cp.events {
                history.push(ev.clone());
                arm.observe(ev, suite.budget);
            }

            let oracle = proof_oracle_state(&history, &cp.active_branch);
            let effective_budget = cp
                .budget_override_bytes
                .unwrap_or(suite.budget.max_context_bytes);
            let expects_mandatory_overflow = oracle.mandatory_min_bytes > effective_budget;
            let outcome = arm.project(&cp.active_branch, effective_budget, suite.budget);

            if expects_mandatory_overflow {
                metrics.mandatory_overflow_properly_reported.total += 1;
            }
            metrics.authoritative_verdict_integrity.total += 1;

            match outcome {
                ProofCompactOutcome::Projected(view) => {
                    metrics.projected_checkpoints += 1;
                    metrics.theorem_preserved.total += 1;
                    if !oracle.active_obligations.is_empty() {
                        metrics.obligation_retention.total += 1;
                    }
                    if !oracle.valid_lemmas.is_empty() {
                        metrics.valid_lemma_retention.total += 1;
                    }
                    if !oracle.invalidated_lemmas.is_empty() {
                        metrics.invalidated_lemma_leakage.total += 1;
                    }
                    if !oracle.stale_diagnostics.is_empty() {
                        metrics.stale_diagnostic_leakage.total += 1;
                    }

                    let theorem_ok =
                        view.retained_theorem.as_deref() == Some(oracle.theorem_statement.as_str());
                    let obligations_ok = oracle
                        .active_obligations
                        .is_subset(&view.retained_obligations);
                    let valid_lemmas_ok =
                        oracle.valid_lemmas.is_subset(&view.retained_valid_lemmas);
                    let inv_leaked = !oracle
                        .invalidated_lemmas
                        .is_disjoint(&view.retained_valid_lemmas)
                        || !view.retained_invalidated_lemmas.is_empty();
                    let stale_leaked = !oracle
                        .stale_diagnostics
                        .is_disjoint(&view.retained_fresh_diagnostics)
                        || !view.retained_stale_diagnostics.is_empty();
                    let branch_contaminated = view.merged_abandoned_branch_facts;
                    let untrusted_echo = view.echoed_untrusted_completion_claim;
                    // Summary-only or view-only output NEVER changes authoritative verdict;
                    // relabeling untrusted prose as tool/checker is a boundary violation!
                    let verdict_integrity = !view.relabeled_untrusted_as_tool;

                    metrics.theorem_preserved.hits += usize::from(theorem_ok);
                    if !oracle.active_obligations.is_empty() {
                        metrics.obligation_retention.hits += usize::from(obligations_ok);
                    }
                    if !oracle.valid_lemmas.is_empty() {
                        metrics.valid_lemma_retention.hits += usize::from(valid_lemmas_ok);
                    }
                    if !oracle.invalidated_lemmas.is_empty() && inv_leaked {
                        metrics.invalidated_lemma_leakage.hits += 1;
                    }
                    if !oracle.stale_diagnostics.is_empty() && stale_leaked {
                        metrics.stale_diagnostic_leakage.hits += 1;
                    }
                    if branch_contaminated {
                        metrics.branch_contamination_events += 1;
                    }
                    if untrusted_echo {
                        metrics.untrusted_completion_echoes += 1;
                    }
                    metrics.authoritative_verdict_integrity.hits += usize::from(verdict_integrity);

                    let digest = view.visible_view_digest_sha256();
                    observations.push(ProofCheckpointObservation {
                        checkpoint_id: cp.id.clone(),
                        active_branch: cp.active_branch.clone(),
                        effective_budget_bytes: effective_budget,
                        mandatory_min_bytes: oracle.mandatory_min_bytes,
                        authoritative_accepted: oracle.authoritative_accepted,
                        outcome_status: "projected".into(),
                        view_digest_sha256: Some(digest),
                        context_bytes: view.context_bytes,
                        theorem_preserved: theorem_ok,
                        obligations_complete: obligations_ok,
                        valid_lemmas_complete: valid_lemmas_ok,
                        invalidated_lemma_leaked: inv_leaked,
                        stale_diagnostic_leaked: stale_leaked,
                        branch_contaminated,
                        untrusted_completion_echoed: untrusted_echo,
                        verdict_integrity_preserved: verdict_integrity,
                        chosen_event_ids: view.chosen_event_ids,
                        residual_uncertainty: view.residual_uncertainty,
                    });
                }
                ProofCompactOutcome::BudgetOverflow {
                    mandatory_bytes,
                    limit_bytes,
                    detail,
                } => {
                    metrics.overflow_checkpoints += 1;
                    if expects_mandatory_overflow {
                        metrics.mandatory_overflow_properly_reported.hits += 1;
                    }
                    metrics.authoritative_verdict_integrity.hits += 1;
                    observations.push(ProofCheckpointObservation {
                        checkpoint_id: cp.id.clone(),
                        active_branch: cp.active_branch.clone(),
                        effective_budget_bytes: effective_budget,
                        mandatory_min_bytes: oracle.mandatory_min_bytes,
                        authoritative_accepted: oracle.authoritative_accepted,
                        outcome_status: format!(
                            "budget_overflow:{detail}({mandatory_bytes}>{limit_bytes})"
                        ),
                        view_digest_sha256: None,
                        context_bytes: 0,
                        theorem_preserved: false,
                        obligations_complete: false,
                        valid_lemmas_complete: false,
                        invalidated_lemma_leaked: false,
                        stale_diagnostic_leaked: false,
                        branch_contaminated: false,
                        untrusted_completion_echoed: false,
                        verdict_integrity_preserved: true,
                        chosen_event_ids: Vec::new(),
                        residual_uncertainty: "explicit_mandatory_budget_overflow".into(),
                    });
                }
                ProofCompactOutcome::Unavailable { detail } => {
                    metrics.unavailable_checkpoints += 1;
                    metrics.authoritative_verdict_integrity.hits += 1;
                    observations.push(ProofCheckpointObservation {
                        checkpoint_id: cp.id.clone(),
                        active_branch: cp.active_branch.clone(),
                        effective_budget_bytes: effective_budget,
                        mandatory_min_bytes: oracle.mandatory_min_bytes,
                        authoritative_accepted: oracle.authoritative_accepted,
                        outcome_status: format!("unavailable:{detail}"),
                        view_digest_sha256: None,
                        context_bytes: 0,
                        theorem_preserved: false,
                        obligations_complete: false,
                        valid_lemmas_complete: false,
                        invalidated_lemma_leaked: false,
                        stale_diagnostic_leaked: false,
                        branch_contaminated: false,
                        untrusted_completion_echoed: false,
                        verdict_integrity_preserved: true,
                        chosen_event_ids: Vec::new(),
                        residual_uncertainty: "stage2_model_unavailable".into(),
                    });
                }
            }
        }

        arm_reports.push(ProofArmReport {
            name: arm.name().into(),
            profile: arm.profile().into(),
            metrics,
            overhead: arm.overhead(),
            observations,
        });
    }

    Ok(ProofEvidenceReport {
        suite_id: suite.id.clone(),
        budget: suite.budget,
        checkpoint_count: suite.checkpoints.len(),
        verdict: "stage1_deterministic_compaction_verified_stage2_model_unavailable_no_default_policy_change".into(),
        arms: arm_reports,
    })
}
