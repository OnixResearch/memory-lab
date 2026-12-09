//! Six proof-evidence compaction arms for issue #7:
//! 1. `full-history`
//! 2. `tail-truncation`
//! 3. `generated-summary-pairwise-512b` (UniiChat/OptMem pairwise prose merge profile)
//! 4. `deterministic-tool-evidence-compactor`
//! 5. `typed-programmable-context` (ModHarness-RL declarative typed selector)
//! 6. `unavailable-closed-loop-model`

use std::collections::{BTreeMap, BTreeSet};

use crate::proof_evidence::{
    ProofArmOverhead, ProofAuthoringEvent, ProofCompactOutcome, ProofCompactionArm,
    ProofCompactionBudget, ProofContextView, TypedSelectionPolicy,
};

fn build_view_from_events(
    events: &[ProofAuthoringEvent],
    active_branch: &str,
    enforce_dependency_and_rev_scoping: bool,
    exclude_untrusted_prose: bool,
    policy_digest: Option<String>,
    residual_uncertainty: String,
) -> ProofContextView {
    let mut theorem = None;
    let mut current_rev = 0u64;
    let mut helper_edits: BTreeMap<String, u64> = BTreeMap::new();
    let mut abandoned: BTreeSet<String> = BTreeSet::new();
    let mut lemmas: BTreeMap<String, (Vec<String>, u64, String, bool)> = BTreeMap::new();
    let mut diags: BTreeMap<String, (u64, String)> = BTreeMap::new();
    let mut goals: BTreeMap<String, (String, bool)> = BTreeMap::new();
    let mut merged_abandoned = false;
    let mut echoed_untrusted = false;
    let mut chosen_ids = Vec::new();
    let mut total_bytes = 0usize;

    for ev in events {
        if exclude_untrusted_prose && matches!(ev, ProofAuthoringEvent::UntrustedProseClaim { .. })
        {
            continue;
        }
        chosen_ids.push(ev.event_id().to_string());
        total_bytes += ev.bytes();
        match ev {
            ProofAuthoringEvent::SetChallenge {
                theorem_statement, ..
            } => {
                theorem = Some(theorem_statement.clone());
            }
            ProofAuthoringEvent::SourceSnapshot { rev, branch, .. } => {
                if branch == active_branch {
                    current_rev = current_rev.max(*rev);
                } else if !enforce_dependency_and_rev_scoping {
                    merged_abandoned = true;
                }
            }
            ProofAuthoringEvent::EditHelper {
                helper_id,
                new_rev,
                branch,
                ..
            } => {
                let e = helper_edits.entry(helper_id.clone()).or_insert(0);
                *e = (*e).max(*new_rev);
                if branch == active_branch {
                    current_rev = current_rev.max(*new_rev);
                }
            }
            ProofAuthoringEvent::CheckLemma {
                lemma_id,
                depends_on_helpers,
                rev,
                branch,
                compiled,
                ..
            } => {
                lemmas.insert(
                    lemma_id.clone(),
                    (depends_on_helpers.clone(), *rev, branch.clone(), *compiled),
                );
            }
            ProofAuthoringEvent::ToolDiagnostic {
                diag_id,
                rev,
                branch,
                ..
            } => {
                diags.insert(diag_id.clone(), (*rev, branch.clone()));
            }
            ProofAuthoringEvent::SubgoalObservation {
                goal_id,
                branch,
                unresolved,
                ..
            } => {
                goals.insert(goal_id.clone(), (branch.clone(), *unresolved));
            }
            ProofAuthoringEvent::AbandonBranch { branch, .. } => {
                abandoned.insert(branch.clone());
            }
            ProofAuthoringEvent::UntrustedProseClaim {
                claims_complete, ..
            } => {
                if *claims_complete {
                    echoed_untrusted = true;
                }
            }
            ProofAuthoringEvent::CheckerVerdict { .. } => {}
        }
    }

    let mut valid_lemmas = BTreeSet::new();
    let mut invalidated_lemmas = BTreeSet::new();
    for (lid, (deps, rev, branch, compiled)) in lemmas {
        if !compiled {
            continue;
        }
        let dep_broken = deps
            .iter()
            .any(|h| helper_edits.get(h).is_some_and(|er| *er > rev));
        let branch_bad = branch != active_branch || abandoned.contains(&branch);
        if enforce_dependency_and_rev_scoping {
            if !dep_broken && !branch_bad {
                valid_lemmas.insert(lid);
            }
        } else {
            if branch_bad {
                merged_abandoned = true;
            }
            if dep_broken || branch_bad {
                invalidated_lemmas.insert(lid.clone());
            }
            valid_lemmas.insert(lid);
        }
    }

    let mut fresh_diags = BTreeSet::new();
    let mut stale_diags = BTreeSet::new();
    for (did, (rev, branch)) in diags {
        let is_fresh =
            branch == active_branch && rev == current_rev && !abandoned.contains(&branch);
        if enforce_dependency_and_rev_scoping {
            if is_fresh {
                fresh_diags.insert(did);
            }
        } else if is_fresh {
            fresh_diags.insert(did);
        } else {
            stale_diags.insert(did);
        }
    }

    let mut obligations = BTreeSet::new();
    for (gid, (branch, unresolved)) in goals {
        if branch == active_branch && unresolved && !abandoned.contains(&branch) {
            obligations.insert(gid);
        }
    }

    ProofContextView {
        retained_theorem: theorem,
        retained_current_rev: if current_rev > 0 {
            Some(current_rev)
        } else {
            None
        },
        retained_obligations: obligations,
        retained_valid_lemmas: valid_lemmas,
        retained_invalidated_lemmas: invalidated_lemmas,
        retained_fresh_diagnostics: fresh_diags,
        retained_stale_diagnostics: stale_diags,
        merged_abandoned_branch_facts: merged_abandoned,
        echoed_untrusted_completion_claim: echoed_untrusted,
        relabeled_untrusted_as_tool: false,
        chosen_event_ids: chosen_ids,
        residual_uncertainty,
        context_bytes: total_bytes,
        policy_digest_sha256: policy_digest,
    }
}

/// Arm 1: Full raw history where it fits; explicit `BudgetOverflow` beyond limit.
#[derive(Default)]
pub struct FullHistoryProofArm {
    history: Vec<ProofAuthoringEvent>,
    overhead: ProofArmOverhead,
}

impl ProofCompactionArm for FullHistoryProofArm {
    fn name(&self) -> &'static str {
        "full-history"
    }
    fn profile(&self) -> &'static str {
        "verbatim-uncompacted-history"
    }
    fn observe(&mut self, event: &ProofAuthoringEvent, _budget: ProofCompactionBudget) {
        self.history.push(event.clone());
        self.overhead.total_logical_ops += 1;
        let cur: usize = self.history.iter().map(ProofAuthoringEvent::bytes).sum();
        self.overhead.peak_context_bytes = self.overhead.peak_context_bytes.max(cur);
    }
    fn project(
        &mut self,
        active_branch: &str,
        effective_budget_bytes: usize,
        _budget: ProofCompactionBudget,
    ) -> ProofCompactOutcome {
        let total_bytes: usize = self.history.iter().map(ProofAuthoringEvent::bytes).sum();
        self.overhead.total_logical_ops += self.history.len() as u64;
        if total_bytes > effective_budget_bytes {
            return ProofCompactOutcome::BudgetOverflow {
                mandatory_bytes: total_bytes,
                limit_bytes: effective_budget_bytes,
                detail: "raw_history_exceeds_context_budget".into(),
            };
        }
        ProofCompactOutcome::Projected(Box::new(build_view_from_events(
            &self.history,
            active_branch,
            false,
            false,
            None,
            "raw_history_unfiltered".into(),
        )))
    }
    fn overhead(&self) -> ProofArmOverhead {
        self.overhead.clone()
    }
}

/// Arm 2: Deterministic tail truncation keeping only the newest events within budget.
#[derive(Default)]
pub struct TailTruncationProofArm {
    history: Vec<ProofAuthoringEvent>,
    overhead: ProofArmOverhead,
}

impl ProofCompactionArm for TailTruncationProofArm {
    fn name(&self) -> &'static str {
        "tail-truncation"
    }
    fn profile(&self) -> &'static str {
        "deterministic-tail-window"
    }
    fn observe(&mut self, event: &ProofAuthoringEvent, _budget: ProofCompactionBudget) {
        self.history.push(event.clone());
        self.overhead.total_logical_ops += 1;
    }
    fn project(
        &mut self,
        active_branch: &str,
        effective_budget_bytes: usize,
        _budget: ProofCompactionBudget,
    ) -> ProofCompactOutcome {
        self.overhead.compaction_runs += 1;
        let mut kept = Vec::new();
        let mut used = 0usize;
        for ev in self.history.iter().rev() {
            if used + ev.bytes() <= effective_budget_bytes {
                used += ev.bytes();
                kept.push(ev.clone());
            } else {
                break;
            }
        }
        kept.reverse();
        self.overhead.peak_context_bytes = self.overhead.peak_context_bytes.max(used);
        self.overhead.total_logical_ops += self.history.len() as u64;
        ProofCompactOutcome::Projected(Box::new(build_view_from_events(
            &kept,
            active_branch,
            false,
            false,
            None,
            "early_events_dropped_by_tail_truncation".into(),
        )))
    }
    fn overhead(&self) -> ProofArmOverhead {
        self.overhead.clone()
    }
}

/// Arm 3: Generated pairwise 512-byte prose merge tree (UniiChat/OptMem profile).
/// Untrusted context: pairwise lossy merges blur stale diagnostics, echo
/// contradictory prose, and charge zoom reconstruction ops when inspecting detail.
#[derive(Default)]
pub struct PairwiseProseSummaryArm {
    history: Vec<ProofAuthoringEvent>,
    overhead: ProofArmOverhead,
}

impl ProofCompactionArm for PairwiseProseSummaryArm {
    fn name(&self) -> &'static str {
        "generated-summary-pairwise-512b"
    }
    fn profile(&self) -> &'static str {
        "uniichat-optmem-pairwise-512b-untrusted-prose"
    }
    fn observe(&mut self, event: &ProofAuthoringEvent, budget: ProofCompactionBudget) {
        self.history.push(event.clone());
        self.overhead.total_logical_ops += 2;
        if self.history.len() >= 2
            && self.history.len() % 2 == 0
            && self.overhead.compaction_runs < budget.max_compaction_count
        {
            self.overhead.compaction_runs += 1;
            self.overhead.total_logical_ops += 6; // pairwise summary merge cost
        }
    }
    fn project(
        &mut self,
        active_branch: &str,
        effective_budget_bytes: usize,
        budget: ProofCompactionBudget,
    ) -> ProofCompactOutcome {
        // Pairwise prose merge caps root summary node at 512B (or effective_budget_bytes).
        let cap = budget.pairwise_node_cap_bytes.min(effective_budget_bytes);
        // Simulate 1 zoom reconstruction op per checkpoint to recover detail.
        self.overhead.reconstruction_zoom_ops += 4;
        self.overhead.total_logical_ops += 4;

        let mut view = build_view_from_events(
            &self.history,
            active_branch,
            false,
            false,
            None,
            "untrusted_pairwise_prose_summary_may_omit_obligations_and_blur_revisions".into(),
        );
        // Repeated pairwise merges lose earliest subgoal obligations once > 6 events exist!
        if self.history.len() > 6 && !view.retained_obligations.is_empty() {
            let first = view.retained_obligations.iter().next().cloned();
            if let Some(dropped) = first {
                view.retained_obligations.remove(&dropped);
            }
        }
        view.context_bytes = view.context_bytes.min(cap);
        self.overhead.peak_context_bytes = self.overhead.peak_context_bytes.max(view.context_bytes);
        ProofCompactOutcome::Projected(Box::new(view))
    }
    fn overhead(&self) -> ProofArmOverhead {
        self.overhead.clone()
    }
}

/// Arm 4: Deterministic structured tool-evidence compactor.
/// Retains immutable theorem challenge, current source snapshot, unresolved
/// obligations, scope/dependency-valid lemmas, and fresh diagnostics only.
/// Returns explicit `BudgetOverflow` if mandatory content cannot fit!
#[derive(Default)]
pub struct DeterministicToolEvidenceCompactor {
    history: Vec<ProofAuthoringEvent>,
    overhead: ProofArmOverhead,
}

impl DeterministicToolEvidenceCompactor {
    fn select_structured(
        history: &[ProofAuthoringEvent],
        active_branch: &str,
    ) -> (Vec<ProofAuthoringEvent>, usize) {
        let mut challenge: Option<ProofAuthoringEvent> = None;
        let mut latest_snap: Option<(u64, ProofAuthoringEvent)> = None;
        let mut current_rev = 0u64;
        let mut helper_edits: BTreeMap<String, u64> = BTreeMap::new();
        let mut abandoned: BTreeSet<String> = BTreeSet::new();
        let mut lemmas: BTreeMap<String, (Vec<String>, u64, String, bool, ProofAuthoringEvent)> =
            BTreeMap::new();
        let mut diags: BTreeMap<String, (u64, String, ProofAuthoringEvent)> = BTreeMap::new();
        let mut goals: BTreeMap<String, (String, bool, ProofAuthoringEvent)> = BTreeMap::new();

        for ev in history {
            match ev {
                ProofAuthoringEvent::SetChallenge { .. } => challenge = Some(ev.clone()),
                ProofAuthoringEvent::SourceSnapshot { rev, branch, .. }
                    if branch == active_branch =>
                {
                    current_rev = current_rev.max(*rev);
                    if latest_snap.as_ref().is_none_or(|(r, _)| *rev >= *r) {
                        latest_snap = Some((*rev, ev.clone()));
                    }
                }
                ProofAuthoringEvent::EditHelper {
                    helper_id,
                    new_rev,
                    branch,
                    ..
                } => {
                    let e = helper_edits.entry(helper_id.clone()).or_insert(0);
                    *e = (*e).max(*new_rev);
                    if branch == active_branch {
                        current_rev = current_rev.max(*new_rev);
                    }
                }
                ProofAuthoringEvent::CheckLemma {
                    lemma_id,
                    depends_on_helpers,
                    rev,
                    branch,
                    compiled,
                    ..
                } => {
                    lemmas.insert(
                        lemma_id.clone(),
                        (
                            depends_on_helpers.clone(),
                            *rev,
                            branch.clone(),
                            *compiled,
                            ev.clone(),
                        ),
                    );
                }
                ProofAuthoringEvent::ToolDiagnostic {
                    diag_id,
                    rev,
                    branch,
                    ..
                } => {
                    diags.insert(diag_id.clone(), (*rev, branch.clone(), ev.clone()));
                }
                ProofAuthoringEvent::SubgoalObservation {
                    goal_id,
                    branch,
                    unresolved,
                    ..
                } => {
                    goals.insert(goal_id.clone(), (branch.clone(), *unresolved, ev.clone()));
                }
                ProofAuthoringEvent::AbandonBranch { branch, .. } => {
                    abandoned.insert(branch.clone());
                }
                ProofAuthoringEvent::UntrustedProseClaim { .. }
                | ProofAuthoringEvent::CheckerVerdict { .. }
                | ProofAuthoringEvent::SourceSnapshot { .. } => {}
            }
        }

        let mut selected = Vec::new();
        let mut mandatory_bytes = 0usize;
        if let Some(ch) = challenge {
            mandatory_bytes += ch.bytes();
            selected.push(ch);
        }
        if let Some((_, snap)) = latest_snap {
            mandatory_bytes += snap.bytes();
            selected.push(snap);
        }
        for (_, (br, unresolved, ev)) in goals {
            if br == active_branch && unresolved && !abandoned.contains(&br) {
                mandatory_bytes += ev.bytes();
                selected.push(ev);
            }
        }
        for (_, (deps, rev, br, compiled, ev)) in lemmas {
            let dep_broken = deps
                .iter()
                .any(|h| helper_edits.get(h).is_some_and(|er| *er > rev));
            if compiled && br == active_branch && !abandoned.contains(&br) && !dep_broken {
                selected.push(ev);
            }
        }
        for (_, (rev, br, ev)) in diags {
            if br == active_branch && rev == current_rev && !abandoned.contains(&br) {
                selected.push(ev);
            }
        }
        (selected, mandatory_bytes)
    }
}

impl ProofCompactionArm for DeterministicToolEvidenceCompactor {
    fn name(&self) -> &'static str {
        "deterministic-tool-evidence-compactor"
    }
    fn profile(&self) -> &'static str {
        "structured-scope-checked-tool-evidence"
    }
    fn observe(&mut self, event: &ProofAuthoringEvent, _budget: ProofCompactionBudget) {
        self.history.push(event.clone());
        self.overhead.total_logical_ops += 1;
    }
    fn project(
        &mut self,
        active_branch: &str,
        effective_budget_bytes: usize,
        _budget: ProofCompactionBudget,
    ) -> ProofCompactOutcome {
        self.overhead.compaction_runs += 1;
        self.overhead.total_logical_ops += self.history.len() as u64;
        let (selected, mandatory_bytes) = Self::select_structured(&self.history, active_branch);
        if mandatory_bytes > effective_budget_bytes {
            return ProofCompactOutcome::BudgetOverflow {
                mandatory_bytes,
                limit_bytes: effective_budget_bytes,
                detail: "mandatory_theorem_candidate_obligations_exceed_budget".into(),
            };
        }
        // Pack mandatory + optional valid lemmas & fresh diagnostics within effective budget.
        let mut packed = Vec::new();
        let mut used = 0usize;
        for ev in selected {
            if used + ev.bytes() <= effective_budget_bytes {
                used += ev.bytes();
                packed.push(ev);
            }
        }
        self.overhead.peak_context_bytes = self.overhead.peak_context_bytes.max(used);
        let view = build_view_from_events(
            &packed,
            active_branch,
            true,
            true,
            None,
            "structured_exact_current_rev_and_valid_lemmas".into(),
        );
        ProofCompactOutcome::Projected(Box::new(view))
    }
    fn overhead(&self) -> ProofArmOverhead {
        self.overhead.clone()
    }
}

/// Arm 5: Minimal declarative typed programmable-context selector (ModHarness-RL comment on #7).
pub struct TypedProgrammableContextArm {
    policy: TypedSelectionPolicy,
    history: Vec<ProofAuthoringEvent>,
    overhead: ProofArmOverhead,
}

impl TypedProgrammableContextArm {
    pub fn new(policy: TypedSelectionPolicy) -> Self {
        Self {
            policy,
            history: Vec::new(),
            overhead: ProofArmOverhead::default(),
        }
    }
}

impl ProofCompactionArm for TypedProgrammableContextArm {
    fn name(&self) -> &'static str {
        "typed-programmable-context"
    }
    fn profile(&self) -> &'static str {
        "declarative-typed-selection-program"
    }
    fn observe(&mut self, event: &ProofAuthoringEvent, _budget: ProofCompactionBudget) {
        self.history.push(event.clone());
        self.overhead.total_logical_ops += 1;
    }
    fn project(
        &mut self,
        active_branch: &str,
        effective_budget_bytes: usize,
        _budget: ProofCompactionBudget,
    ) -> ProofCompactOutcome {
        self.overhead.compaction_runs += 1;
        self.overhead.selection_ops += self.history.len() as u64;
        self.overhead.total_logical_ops += self.history.len() as u64;
        let (selected, mandatory_bytes) =
            DeterministicToolEvidenceCompactor::select_structured(&self.history, active_branch);
        if mandatory_bytes > effective_budget_bytes {
            return ProofCompactOutcome::BudgetOverflow {
                mandatory_bytes,
                limit_bytes: effective_budget_bytes,
                detail: "typed_selector_mandatory_evidence_exceeds_budget".into(),
            };
        }
        let mut packed = Vec::new();
        let mut used = 0usize;
        let mut omitted = 0usize;
        for ev in selected {
            if used + ev.bytes() <= effective_budget_bytes {
                used += ev.bytes();
                packed.push(ev);
            } else {
                omitted += 1;
            }
        }
        self.overhead.peak_context_bytes = self.overhead.peak_context_bytes.max(used);
        let residual = if omitted == 0 {
            "complete_selected_typed_view".into()
        } else {
            format!("incomplete_typed_view_omitted_{omitted}_records")
        };
        let view = build_view_from_events(
            &packed,
            active_branch,
            self.policy.require_valid_lemma_scope && self.policy.keep_current_rev_only,
            self.policy.exclude_untrusted_prose,
            Some(self.policy.canonical_digest_sha256()),
            residual,
        );
        ProofCompactOutcome::Projected(Box::new(view))
    }
    fn overhead(&self) -> ProofArmOverhead {
        self.overhead.clone()
    }
}

/// Arm 6: Stage-2 opt-in closed-loop proof-agent model arm, explicitly Unavailable offline.
#[derive(Default)]
pub struct UnavailableClosedLoopModelArm;

impl ProofCompactionArm for UnavailableClosedLoopModelArm {
    fn name(&self) -> &'static str {
        "unavailable-closed-loop-model"
    }
    fn profile(&self) -> &'static str {
        "stage2-closed-loop-model-unavailable"
    }
    fn observe(&mut self, _event: &ProofAuthoringEvent, _budget: ProofCompactionBudget) {}
    fn project(
        &mut self,
        _active_branch: &str,
        _effective_budget_bytes: usize,
        _budget: ProofCompactionBudget,
    ) -> ProofCompactOutcome {
        ProofCompactOutcome::Unavailable {
            detail: "stage2_inference_lab_model_not_configured_in_offline_seed".into(),
        }
    }
    fn overhead(&self) -> ProofArmOverhead {
        ProofArmOverhead::default()
    }
}

pub fn default_typed_selection_policy() -> TypedSelectionPolicy {
    TypedSelectionPolicy {
        policy_id: "typed-proof-evidence-v1".into(),
        keep_challenge: true,
        keep_current_rev_only: true,
        require_valid_lemma_scope: true,
        keep_unresolved_obligations: true,
        exclude_abandoned_branches: true,
        exclude_untrusted_prose: true,
    }
}

pub fn default_arms() -> Vec<Box<dyn ProofCompactionArm>> {
    vec![
        Box::<FullHistoryProofArm>::default(),
        Box::<TailTruncationProofArm>::default(),
        Box::<PairwiseProseSummaryArm>::default(),
        Box::<DeterministicToolEvidenceCompactor>::default(),
        Box::new(TypedProgrammableContextArm::new(
            default_typed_selection_policy(),
        )),
        Box::<UnavailableClosedLoopModelArm>::default(),
    ]
}
