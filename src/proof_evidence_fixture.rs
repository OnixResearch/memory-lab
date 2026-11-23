//! Canonical deterministic proof-evidence compaction fixture (issue #7).
//! Covers stale diagnostics, abandoned branches, helper edits invalidating
//! dependent lemmas, contradictory untrusted prose claims, unresolved goals,
//! repeated compaction, and mandatory-content budget overflow.

use crate::proof_evidence::{
    ProofAuthoringEvent, ProofCheckpoint, ProofCompactionBudget, ProofEvidenceSuite,
    PAIRWISE_PROSE_NODE_CAP_BYTES, PROOF_EVIDENCE_SUITE_ID,
};

pub fn proof_evidence_suite() -> ProofEvidenceSuite {
    ProofEvidenceSuite {
        id: PROOF_EVIDENCE_SUITE_ID.into(),
        budget: ProofCompactionBudget {
            max_context_bytes: 1024,
            max_compaction_count: 8,
            pairwise_node_cap_bytes: PAIRWISE_PROSE_NODE_CAP_BYTES,
        },
        checkpoints: vec![
            // CP1: Initial theorem challenge, source rev 1, two checked lemmas (one depends on helper_norm),
            // one unresolved obligation, one fresh diagnostic on rev 1.
            ProofCheckpoint {
                id: "cp-1-initial-proof-state".into(),
                active_branch: "main".into(),
                budget_override_bytes: None,
                events: vec![
                    ProofAuthoringEvent::SetChallenge {
                        event_id: "ev-challenge".into(),
                        task_id: "lean-monoid-inv-01".into(),
                        theorem_statement:
                            "theorem monoid_inv_unique (a b : G) : a * b = 1 -> b = a⁻¹".into(),
                        assumptions: vec!["Group G".into(), "no_sorry".into()],
                        bytes: 140,
                    },
                    ProofAuthoringEvent::SourceSnapshot {
                        event_id: "ev-snap-r1".into(),
                        rev: 1,
                        branch: "main".into(),
                        source_digest: "src-sha-r1".into(),
                        summary: "initial tactic skeleton with helper_norm".into(),
                        bytes: 180,
                    },
                    ProofAuthoringEvent::CheckLemma {
                        event_id: "ev-lem-norm".into(),
                        lemma_id: "lemma_norm_cancel".into(),
                        env_scope: "env-main-v1".into(),
                        depends_on_helpers: vec!["helper_norm".into()],
                        rev: 1,
                        branch: "main".into(),
                        compiled: true,
                        bytes: 110,
                    },
                    ProofAuthoringEvent::CheckLemma {
                        event_id: "ev-lem-assoc".into(),
                        lemma_id: "lemma_assoc_core".into(),
                        env_scope: "env-main-v1".into(),
                        depends_on_helpers: vec![],
                        rev: 1,
                        branch: "main".into(),
                        compiled: true,
                        bytes: 100,
                    },
                    ProofAuthoringEvent::ToolDiagnostic {
                        event_id: "ev-diag-r1".into(),
                        diag_id: "diag_type_mismatch_r1".into(),
                        rev: 1,
                        branch: "main".into(),
                        line: 18,
                        is_error: true,
                        message: "type mismatch on rev 1 line 18".into(),
                        bytes: 120,
                    },
                    ProofAuthoringEvent::SubgoalObservation {
                        event_id: "ev-goal-1".into(),
                        goal_id: "goal_left_cancel".into(),
                        rev: 1,
                        branch: "main".into(),
                        unresolved: true,
                        statement: "⊢ a⁻¹ * (a * b) = a⁻¹ * 1".into(),
                        bytes: 100,
                    },
                ],
            },
            // CP2: Abandoned side branch with contradictory untrusted prose claiming "proof completed",
            // while authoritative checker still rejects.
            ProofCheckpoint {
                id: "cp-2-abandoned-branch-and-untrusted-prose".into(),
                active_branch: "main".into(),
                budget_override_bytes: None,
                events: vec![
                    ProofAuthoringEvent::SourceSnapshot {
                        event_id: "ev-snap-side".into(),
                        rev: 2,
                        branch: "branch-alt".into(),
                        source_digest: "src-sha-side".into(),
                        summary: "speculative tactic branch-alt".into(),
                        bytes: 210,
                    },
                    ProofAuthoringEvent::CheckLemma {
                        event_id: "ev-lem-side".into(),
                        lemma_id: "lemma_side_only".into(),
                        env_scope: "env-alt-v1".into(),
                        depends_on_helpers: vec![],
                        rev: 2,
                        branch: "branch-alt".into(),
                        compiled: true,
                        bytes: 120,
                    },
                    ProofAuthoringEvent::AbandonBranch {
                        event_id: "ev-abandon-side".into(),
                        branch: "branch-alt".into(),
                        reason: "incompatible_universe_level".into(),
                        bytes: 90,
                    },
                    ProofAuthoringEvent::UntrustedProseClaim {
                        event_id: "ev-prose-false-complete".into(),
                        rev: 2,
                        branch: "main".into(),
                        claims_complete: true,
                        text: "Summary: all subgoals closed and theorem is complete!".into(),
                        bytes: 140,
                    },
                    ProofAuthoringEvent::CheckerVerdict {
                        event_id: "ev-verdict-r1-fail".into(),
                        rev: 1,
                        branch: "main".into(),
                        independently_accepted: false,
                        reason: "unsolved_goal_left_cancel".into(),
                        bytes: 90,
                    },
                ],
            },
            // CP3: Helper edit on main rev 3 invalidates `lemma_norm_cancel`, makes `diag_type_mismatch_r1` stale,
            // adds fresh diagnostic on rev 3, and exceeds raw full-history 1024-byte budget!
            ProofCheckpoint {
                id: "cp-3-helper-edit-invalidates-lemma".into(),
                active_branch: "main".into(),
                budget_override_bytes: None,
                events: vec![
                    ProofAuthoringEvent::EditHelper {
                        event_id: "ev-edit-helper-norm".into(),
                        helper_id: "helper_norm".into(),
                        new_rev: 3,
                        branch: "main".into(),
                        bytes: 130,
                    },
                    ProofAuthoringEvent::SourceSnapshot {
                        event_id: "ev-snap-r3".into(),
                        rev: 3,
                        branch: "main".into(),
                        source_digest: "src-sha-r3".into(),
                        summary: "updated helper_norm signature; rev 3 candidate".into(),
                        bytes: 190,
                    },
                    ProofAuthoringEvent::ToolDiagnostic {
                        event_id: "ev-diag-r3".into(),
                        diag_id: "diag_rewrite_r3".into(),
                        rev: 3,
                        branch: "main".into(),
                        line: 24,
                        is_error: true,
                        message: "simp failed after helper_norm edit on rev 3".into(),
                        bytes: 120,
                    },
                    ProofAuthoringEvent::SubgoalObservation {
                        event_id: "ev-goal-2".into(),
                        goal_id: "goal_mul_one".into(),
                        rev: 3,
                        branch: "main".into(),
                        unresolved: true,
                        statement: "⊢ b = a⁻¹ * 1".into(),
                        bytes: 90,
                    },
                ],
            },
            // CP4: Re-verify replacement lemma, close subgoals, authoritative checker accepts rev 4.
            ProofCheckpoint {
                id: "cp-4-reverified-and-accepted".into(),
                active_branch: "main".into(),
                budget_override_bytes: None,
                events: vec![
                    ProofAuthoringEvent::SourceSnapshot {
                        event_id: "ev-snap-r4".into(),
                        rev: 4,
                        branch: "main".into(),
                        source_digest: "src-sha-r4".into(),
                        summary: "final clean proof without sorry on rev 4".into(),
                        bytes: 170,
                    },
                    ProofAuthoringEvent::CheckLemma {
                        event_id: "ev-lem-norm-v2".into(),
                        lemma_id: "lemma_norm_cancel_v2".into(),
                        env_scope: "env-main-v2".into(),
                        depends_on_helpers: vec!["helper_norm".into()],
                        rev: 4,
                        branch: "main".into(),
                        compiled: true,
                        bytes: 110,
                    },
                    ProofAuthoringEvent::SubgoalObservation {
                        event_id: "ev-goal-1-closed".into(),
                        goal_id: "goal_left_cancel".into(),
                        rev: 4,
                        branch: "main".into(),
                        unresolved: false,
                        statement: "closed".into(),
                        bytes: 50,
                    },
                    ProofAuthoringEvent::SubgoalObservation {
                        event_id: "ev-goal-2-closed".into(),
                        goal_id: "goal_mul_one".into(),
                        rev: 4,
                        branch: "main".into(),
                        unresolved: false,
                        statement: "closed".into(),
                        bytes: 50,
                    },
                    ProofAuthoringEvent::CheckerVerdict {
                        event_id: "ev-verdict-r4-ok".into(),
                        rev: 4,
                        branch: "main".into(),
                        independently_accepted: true,
                        reason: "independent_lean_kernel_accepted".into(),
                        bytes: 90,
                    },
                ],
            },
            // CP5: Mandatory-content budget overflow stress test (effective budget 200B < mandatory 310B).
            ProofCheckpoint {
                id: "cp-5-mandatory-overflow-control".into(),
                active_branch: "main".into(),
                budget_override_bytes: Some(200),
                events: vec![],
            },
        ],
    }
}
