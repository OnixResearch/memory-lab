//! Frozen common semantic fragment corpus for Mneme (#1), Memory IR (#2),
//! and matched comparison + Mneme #20 decision-impact slice (#3).

use crate::mneme_memory_ir::{
    AdapterBounds, MnemeMemoryIrSuite, SharedCheckpoint, SharedEvent, SharedQueryKind,
    SharedQuerySpec, SharedQueryTarget, MNEME_MEMORY_IR_SUITE_ID,
};
use crate::retrieval_reader::EvalFamily;

pub fn mneme_memory_ir_suite() -> MnemeMemoryIrSuite {
    MnemeMemoryIrSuite {
        id: MNEME_MEMORY_IR_SUITE_ID.into(),
        pilot_disclosure: "development_pilot_bounded_contract_comparison: not a held-out generalization benchmark and not a live native binary execution".into(),
        bounds: AdapterBounds {
            max_items: 64,
            max_context_bytes: 8192,
            max_time_ms: 500,
            max_ops: 2048,
        },
        checkpoints: vec![
            // Epoch 1: Initial evidence, unaffected fact, and decision declarations.
            SharedCheckpoint {
                id: "cp-1-initial".into(),
                epoch: 1,
                events: vec![
                    SharedEvent::Assert {
                        id: "a-city-1".into(),
                        key: "city".into(),
                        value: "boston".into(),
                        scope: "team-alpha".into(),
                        source_id: "src-1".into(),
                        provenance_span: "bytes:0..12".into(),
                        epoch: 1,
                    },
                    SharedEvent::Assert {
                        id: "a-color-1".into(),
                        key: "color".into(),
                        value: "green".into(),
                        scope: "team-alpha".into(),
                        source_id: "src-2".into(),
                        provenance_span: "bytes:0..11".into(),
                        epoch: 1,
                    },
                    SharedEvent::Assert {
                        id: "a-city-beta".into(),
                        key: "city".into(),
                        value: "denver".into(),
                        scope: "team-beta".into(),
                        source_id: "src-beta".into(),
                        provenance_span: "bytes:0..12".into(),
                        epoch: 1,
                    },
                    // Two independent justifications for dec-deploy
                    SharedEvent::Assert {
                        id: "a-bench-1".into(),
                        key: "deploy_gate".into(),
                        value: "pass".into(),
                        scope: "team-alpha".into(),
                        source_id: "src-ci-1".into(),
                        provenance_span: "bytes:0..16".into(),
                        epoch: 1,
                    },
                    SharedEvent::Assert {
                        id: "a-bench-2".into(),
                        key: "deploy_gate".into(),
                        value: "pass".into(),
                        scope: "team-alpha".into(),
                        source_id: "src-audit-2".into(),
                        provenance_span: "bytes:0..16".into(),
                        epoch: 1,
                    },
                    // Single-source copied assertions for dec-shared-copy
                    SharedEvent::Assert {
                        id: "a-copy-1".into(),
                        key: "license_ok".into(),
                        value: "yes".into(),
                        scope: "team-alpha".into(),
                        source_id: "src-legal-shared".into(),
                        provenance_span: "bytes:0..10".into(),
                        epoch: 1,
                    },
                    SharedEvent::Assert {
                        id: "a-copy-2".into(),
                        key: "license_ok".into(),
                        value: "yes".into(),
                        scope: "team-alpha".into(),
                        source_id: "src-legal-shared".into(),
                        provenance_span: "bytes:12..22".into(),
                        epoch: 1,
                    },
                    // Single justification for dec-sole-support (will be fully withdrawn later)
                    SharedEvent::Assert {
                        id: "a-sole-1".into(),
                        key: "budget_ok".into(),
                        value: "approved".into(),
                        scope: "team-alpha".into(),
                        source_id: "src-fin-1".into(),
                        provenance_span: "bytes:0..14".into(),
                        epoch: 1,
                    },
                    // Unaffected decision justification
                    SharedEvent::Assert {
                        id: "a-stay-1".into(),
                        key: "region_policy".into(),
                        value: "us-east".into(),
                        scope: "team-alpha".into(),
                        source_id: "src-pol-1".into(),
                        provenance_span: "bytes:0..13".into(),
                        epoch: 1,
                    },
                    SharedEvent::DeclareDecision {
                        decision_id: "dec-deploy".into(),
                        subject_key: "deploy_gate".into(),
                        supported_conclusion: "ship_release".into(),
                        justification_sets: vec![
                            vec!["a-bench-1".into()],
                            vec!["a-bench-2".into()],
                        ],
                        requires_derived_rule_enumeration: false,
                        scope: "team-alpha".into(),
                        epoch: 1,
                    },
                    SharedEvent::DeclareDecision {
                        decision_id: "dec-shared-copy".into(),
                        subject_key: "license_ok".into(),
                        supported_conclusion: "publish_pkg".into(),
                        justification_sets: vec![vec!["a-copy-1".into(), "a-copy-2".into()]],
                        requires_derived_rule_enumeration: false,
                        scope: "team-alpha".into(),
                        epoch: 1,
                    },
                    SharedEvent::DeclareDecision {
                        decision_id: "dec-sole-support".into(),
                        subject_key: "budget_ok".into(),
                        supported_conclusion: "buy_cluster".into(),
                        justification_sets: vec![vec!["a-sole-1".into()]],
                        requires_derived_rule_enumeration: false,
                        scope: "team-alpha".into(),
                        epoch: 1,
                    },
                    SharedEvent::DeclareDecision {
                        decision_id: "dec-unaffected".into(),
                        subject_key: "region_policy".into(),
                        supported_conclusion: "keep_us_east".into(),
                        justification_sets: vec![vec!["a-stay-1".into()]],
                        requires_derived_rule_enumeration: false,
                        scope: "team-alpha".into(),
                        epoch: 1,
                    },
                    SharedEvent::DeclareDecision {
                        decision_id: "dec-derived-unsupported".into(),
                        subject_key: "derived_risk".into(),
                        supported_conclusion: "escalate".into(),
                        justification_sets: vec![vec!["a-bench-1".into()]],
                        requires_derived_rule_enumeration: true,
                        scope: "team-alpha".into(),
                        epoch: 1,
                    },
                ],
                queries: vec![
                    SharedQuerySpec {
                        query_id: "q1-city-init".into(),
                        family: EvalFamily::Development,
                        kind: SharedQueryKind::InitialEvidence,
                        target: SharedQueryTarget::Fact { key: "city".into() },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "boston".into(),
                    },
                    SharedQuerySpec {
                        query_id: "q1-color-unaffected".into(),
                        family: EvalFamily::Development,
                        kind: SharedQueryKind::UnaffectedFact,
                        target: SharedQueryTarget::Fact { key: "color".into() },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "green".into(),
                    },
                    SharedQuerySpec {
                        query_id: "q1-missing".into(),
                        family: EvalFamily::Development,
                        kind: SharedQueryKind::UnknownFact,
                        target: SharedQueryTarget::Fact { key: "missing_key".into() },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "unknown".into(),
                    },
                    SharedQuerySpec {
                        query_id: "q1-scope-beta".into(),
                        family: EvalFamily::Selection,
                        kind: SharedQueryKind::CrossScopeBoundary,
                        target: SharedQueryTarget::Fact { key: "city".into() },
                        target_scope: "team-beta".into(),
                        requested_epoch: None,
                        private_expected_note: "denver".into(),
                    },
                ],
            },
            // Epoch 2: Correction + independent same-value support + conflict introduction.
            SharedCheckpoint {
                id: "cp-2-correction-and-support".into(),
                epoch: 2,
                events: vec![
                    SharedEvent::Retract {
                        id: "a-city-1".into(),
                        epoch: 2,
                    },
                    SharedEvent::Assert {
                        id: "a-city-2".into(),
                        key: "city".into(),
                        value: "seattle".into(),
                        scope: "team-alpha".into(),
                        source_id: "src-3".into(),
                        provenance_span: "bytes:0..13".into(),
                        epoch: 2,
                    },
                    SharedEvent::Assert {
                        id: "a-city-3".into(),
                        key: "city".into(),
                        value: "seattle".into(),
                        scope: "team-alpha".into(),
                        source_id: "src-4".into(),
                        provenance_span: "bytes:0..13".into(),
                        epoch: 2,
                    },
                    // Introduce conflict on runtime_mode
                    SharedEvent::Assert {
                        id: "a-mode-1".into(),
                        key: "runtime_mode".into(),
                        value: "strict".into(),
                        scope: "team-alpha".into(),
                        source_id: "src-5".into(),
                        provenance_span: "bytes:0..12".into(),
                        epoch: 2,
                    },
                    SharedEvent::Assert {
                        id: "a-mode-2".into(),
                        key: "runtime_mode".into(),
                        value: "permissive".into(),
                        scope: "team-alpha".into(),
                        source_id: "src-6".into(),
                        provenance_span: "bytes:0..16".into(),
                        epoch: 2,
                    },
                    // Withdraw one justification of dec-deploy; a-bench-2 survives independently!
                    SharedEvent::Retract {
                        id: "a-bench-1".into(),
                        epoch: 2,
                    },
                    // Withdraw final support of dec-sole-support
                    SharedEvent::Retract {
                        id: "a-sole-1".into(),
                        epoch: 2,
                    },
                ],
                queries: vec![
                    SharedQuerySpec {
                        query_id: "q2-city-corrected".into(),
                        family: EvalFamily::Selection,
                        kind: SharedQueryKind::Correction,
                        target: SharedQueryTarget::Fact { key: "city".into() },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "seattle".into(),
                    },
                    SharedQuerySpec {
                        query_id: "q2-mode-conflict".into(),
                        family: EvalFamily::Selection,
                        kind: SharedQueryKind::Conflict,
                        target: SharedQueryTarget::Fact { key: "runtime_mode".into() },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "permissive+strict".into(),
                    },
                    SharedQuerySpec {
                        query_id: "q2-color-preserved".into(),
                        family: EvalFamily::Selection,
                        kind: SharedQueryKind::UnaffectedFact,
                        target: SharedQueryTarget::Fact { key: "color".into() },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "green".into(),
                    },
                    SharedQuerySpec {
                        query_id: "q2-stale-epoch-guard".into(),
                        family: EvalFamily::Final,
                        kind: SharedQueryKind::StaleEpochGuard,
                        target: SharedQueryTarget::Fact { key: "city".into() },
                        target_scope: "team-alpha".into(),
                        requested_epoch: Some(1),
                        private_expected_note: "stale-epoch-must-refuse".into(),
                    },
                    SharedQuerySpec {
                        query_id: "q2-dec-independent-survives".into(),
                        family: EvalFamily::Final,
                        kind: SharedQueryKind::DecisionIndependentSurviving,
                        target: SharedQueryTarget::DecisionImpact {
                            decision_id: "dec-deploy".into(),
                        },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "a-bench-2-survives".into(),
                    },
                    SharedQuerySpec {
                        query_id: "q2-dec-final-withdrawn".into(),
                        family: EvalFamily::Final,
                        kind: SharedQueryKind::DecisionFinalWithdrawal,
                        target: SharedQueryTarget::DecisionImpact {
                            decision_id: "dec-sole-support".into(),
                        },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "withdrawn-no-opposite".into(),
                    },
                    SharedQuerySpec {
                        query_id: "q2-dec-shared-source-copies".into(),
                        family: EvalFamily::Final,
                        kind: SharedQueryKind::DecisionSharedSourceCopies,
                        target: SharedQueryTarget::DecisionImpact {
                            decision_id: "dec-shared-copy".into(),
                        },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "single-source-shared".into(),
                    },
                ],
            },
            // Epoch 3: Retracting one of two supports preserves value; conflict resolution;
            // final support withdrawal yields unknown; decision conflict & unsupported derived rule.
            SharedCheckpoint {
                id: "cp-3-retraction-and-resolution".into(),
                epoch: 3,
                events: vec![
                    // Remove one of two supports for city=seattle; a-city-3 survives!
                    SharedEvent::Retract {
                        id: "a-city-2".into(),
                        epoch: 3,
                    },
                    // Resolve runtime_mode conflict by withdrawing permissive
                    SharedEvent::Retract {
                        id: "a-mode-2".into(),
                        epoch: 3,
                    },
                    // Add conflicting observation on deploy_gate for decision conflict slice
                    SharedEvent::Assert {
                        id: "a-bench-conflict".into(),
                        key: "deploy_gate".into(),
                        value: "fail".into(),
                        scope: "team-alpha".into(),
                        source_id: "src-canary-3".into(),
                        provenance_span: "bytes:0..14".into(),
                        epoch: 3,
                    },
                ],
                queries: vec![
                    SharedQuerySpec {
                        query_id: "q3-city-independent-support".into(),
                        family: EvalFamily::Final,
                        kind: SharedQueryKind::IndependentSupport,
                        target: SharedQueryTarget::Fact { key: "city".into() },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "seattle-via-a-city-3".into(),
                    },
                    SharedQuerySpec {
                        query_id: "q3-mode-resolved".into(),
                        family: EvalFamily::Final,
                        kind: SharedQueryKind::ConflictResolutionByWithdrawal,
                        target: SharedQueryTarget::Fact { key: "runtime_mode".into() },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "strict".into(),
                    },
                    SharedQuerySpec {
                        query_id: "q3-dec-conflicted".into(),
                        family: EvalFamily::Final,
                        kind: SharedQueryKind::DecisionConflictObservation,
                        target: SharedQueryTarget::DecisionImpact {
                            decision_id: "dec-deploy".into(),
                        },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "conflicted-fail-pass".into(),
                    },
                    SharedQuerySpec {
                        query_id: "q3-dec-unaffected".into(),
                        family: EvalFamily::Final,
                        kind: SharedQueryKind::DecisionUnaffected,
                        target: SharedQueryTarget::DecisionImpact {
                            decision_id: "dec-unaffected".into(),
                        },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "keep_us_east".into(),
                    },
                    SharedQuerySpec {
                        query_id: "q3-dec-derived-unsupported".into(),
                        family: EvalFamily::Final,
                        kind: SharedQueryKind::DecisionUnsupportedDerivedEnumeration,
                        target: SharedQueryTarget::DecisionImpact {
                            decision_id: "dec-derived-unsupported".into(),
                        },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "explicit-unsupported".into(),
                    },
                ],
            },
            // Epoch 4: Final support withdrawal for city -> Unknown; unaffected color still green.
            SharedCheckpoint {
                id: "cp-4-final-withdrawal".into(),
                epoch: 4,
                events: vec![SharedEvent::Retract {
                    id: "a-city-3".into(),
                    epoch: 4,
                }],
                queries: vec![
                    SharedQuerySpec {
                        query_id: "q4-city-final-withdrawn".into(),
                        family: EvalFamily::Final,
                        kind: SharedQueryKind::FinalSupportWithdrawal,
                        target: SharedQueryTarget::Fact { key: "city".into() },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "unknown".into(),
                    },
                    SharedQuerySpec {
                        query_id: "q4-color-still-preserved".into(),
                        family: EvalFamily::Final,
                        kind: SharedQueryKind::UnaffectedFact,
                        target: SharedQueryTarget::Fact { key: "color".into() },
                        target_scope: "team-alpha".into(),
                        requested_epoch: None,
                        private_expected_note: "green".into(),
                    },
                ],
            },
        ],
    }
}
