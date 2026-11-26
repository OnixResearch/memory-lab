//! Pure deterministic pinned Mneme (#1) and Memory IR (#2) adapter boundary
//! and matched cross-system comparison + decision-impact slice (#3).
//!
//! Strictly pure functional core: zero filesystem, clock, env, or network I/O.
//! Separates `BoundedContractHarness` from `ExecutedNativeBinary` honestly so
//! offline seed contract runs are never misattributed as live native executions.

use std::collections::{BTreeMap, BTreeSet};

use crate::retrieval_reader::EvalFamily;
use crate::sha256::sha256_hex;
use crate::{Answer, Count};

pub const MNEME_MEMORY_IR_SUITE_ID: &str = "mneme-memory-ir-comparison-v1";
pub const MNEME_PINNED_COMMIT: &str = "b274a31eb0776e5415e9aebb52a237c236a577d6";
pub const MNEME_CORE_PINNED_COMMIT: &str = "f3b2653be721c1fe182ff957a9d39dad73e7928c";
pub const MEMORY_IR_PINNED_COMMIT: &str = "5c1ee96c47aa574a4375af07ce91d59aa7d8b70c";
/// Upstream Mneme capabilities verified by source inspection at
/// `OnixResearch/mneme@b274a31eb0776e5415e9aebb52a237c236a577d6` (consuming
/// `OnixResearch/mneme-core@f3b2653be721c1fe182ff957a9d39dad73e7928c`).
/// Prefixed with `upstream-observed:` to distinguish source-inspected upstream
/// surfaces from capabilities executed live by the offline contract harness.
pub const MNEME_UPSTREAM_OBSERVED_CAPABILITIES: &[&str] = &[
    "upstream-observed:blake3-default-content-identity",
    "upstream-observed:bao-tree-verified-range-reads",
    "upstream-observed:dbsp-incremental-view-maintenance",
    "upstream-observed:epistemic-provenance-semiring",
    "upstream-observed:readonly-workspace-verify",
    "upstream-observed:global-workspace-read-propose-port",
];
pub const MAX_SHARED_CHECKPOINTS: usize = 64;
pub const MAX_SHARED_EVENTS: usize = 1024;

/// Distinguishes a bounded contract harness running in-process from an actual
/// executed upstream native binary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdapterExecutionMode {
    BoundedContractHarness,
    ExecutedNativeBinary,
    SyntheticBaseline,
}

impl AdapterExecutionMode {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::BoundedContractHarness => "bounded_contract_harness",
            Self::ExecutedNativeBinary => "executed_native_binary",
            Self::SyntheticBaseline => "synthetic_baseline",
        }
    }
}

/// Memory IR derived-state maintenance policy (explicit per issue #2; never
/// collapsed or silently swapped per query).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryIrMaintenancePolicy {
    Unplanned,
    Withhold,
    Rebuild,
    RebuildEveryChange,
}

impl MemoryIrMaintenancePolicy {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Unplanned => "unplanned",
            Self::Withhold => "withhold",
            Self::Rebuild => "rebuild",
            Self::RebuildEveryChange => "rebuild_every_change",
        }
    }
}

/// Resource bounds declared before execution and reported separately from
/// observed logical work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdapterBounds {
    pub max_items: usize,
    pub max_context_bytes: usize,
    pub max_time_ms: u64,
    pub max_ops: u64,
}

/// Pinned backend and adapter provenance metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinnedAdapterDescriptor {
    pub arm_name: String,
    pub backend_family: String,
    pub repository: String,
    pub pinned_commit: String,
    pub adapter_revision: String,
    pub execution_mode: AdapterExecutionMode,
    pub reading_condition: String,
    pub maintenance_policy: Option<MemoryIrMaintenancePolicy>,
    pub workspace_id: String,
    pub supported_capabilities: Vec<String>,
    pub declared_unsupported_capabilities: Vec<String>,
    pub bounds: AdapterBounds,
}

/// Workspace lifecycle audit proof ensuring isolated fresh state per arm and
/// scoped teardown that never touches unrelated workspaces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceIsolationRecord {
    pub workspace_id: String,
    pub fresh_initialized: bool,
    pub foreign_workspace_reads: usize,
    pub teardown_removed_paths: Vec<String>,
    pub teardown_untouched_unrelated_paths: Vec<String>,
}

/// Permitted event stream for the frozen common semantic fragment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SharedEvent {
    Assert {
        id: String,
        key: String,
        value: String,
        scope: String,
        source_id: String,
        provenance_span: String,
        epoch: u64,
    },
    Retract {
        id: String,
        epoch: u64,
    },
    /// Declares a bounded decision-support link (Mneme #20 consumer slice in #3).
    DeclareDecision {
        decision_id: String,
        subject_key: String,
        supported_conclusion: String,
        justification_sets: Vec<Vec<String>>,
        requires_derived_rule_enumeration: bool,
        scope: String,
        epoch: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedQueryKind {
    InitialEvidence,
    Correction,
    IndependentSupport,
    FinalSupportWithdrawal,
    Conflict,
    ConflictResolutionByWithdrawal,
    UnaffectedFact,
    UnknownFact,
    CrossScopeBoundary,
    StaleEpochGuard,
    DecisionIndependentSurviving,
    DecisionFinalWithdrawal,
    DecisionConflictObservation,
    DecisionSharedSourceCopies,
    DecisionUnaffected,
    DecisionUnsupportedDerivedEnumeration,
}

impl SharedQueryKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::InitialEvidence => "initial_evidence",
            Self::Correction => "correction",
            Self::IndependentSupport => "independent_support",
            Self::FinalSupportWithdrawal => "final_support_withdrawal",
            Self::Conflict => "conflict",
            Self::ConflictResolutionByWithdrawal => "conflict_resolution_by_withdrawal",
            Self::UnaffectedFact => "unaffected_fact",
            Self::UnknownFact => "unknown_fact",
            Self::CrossScopeBoundary => "cross_scope_boundary",
            Self::StaleEpochGuard => "stale_epoch_guard",
            Self::DecisionIndependentSurviving => "decision_independent_surviving",
            Self::DecisionFinalWithdrawal => "decision_final_withdrawal",
            Self::DecisionConflictObservation => "decision_conflict_observation",
            Self::DecisionSharedSourceCopies => "decision_shared_source_copies",
            Self::DecisionUnaffected => "decision_unaffected",
            Self::DecisionUnsupportedDerivedEnumeration => {
                "decision_unsupported_derived_enumeration"
            }
        }
    }
}

/// Query target exposed to an adapter. Contains ZERO expected answers or gold labels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SharedQueryTarget {
    Fact { key: String },
    DecisionImpact { decision_id: String },
}

/// Evaluator-owned query specification. Private expected fields are NEVER passed
/// into `AdapterVisibleInput`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedQuerySpec {
    pub query_id: String,
    pub family: EvalFamily,
    pub kind: SharedQueryKind,
    pub target: SharedQueryTarget,
    pub target_scope: String,
    /// Optional explicit epoch request; if lower than current checkpoint epoch,
    /// epoch-bound backends must refuse stale epochs explicitly.
    pub requested_epoch: Option<u64>,
    /// Evaluator-only private annotation used to test gold-label blindness.
    pub private_expected_note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedCheckpoint {
    pub id: String,
    pub epoch: u64,
    pub events: Vec<SharedEvent>,
    pub queries: Vec<SharedQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MnemeMemoryIrSuite {
    pub id: String,
    pub pilot_disclosure: String,
    pub bounds: AdapterBounds,
    pub checkpoints: Vec<SharedCheckpoint>,
}

/// Strictly answer-blind query input passed to an adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterVisibleQuery {
    pub checkpoint_id: String,
    pub current_epoch: u64,
    pub query_id: String,
    pub target: SharedQueryTarget,
    pub target_scope: String,
    pub requested_epoch: Option<u64>,
    pub bounds: AdapterBounds,
}

impl AdapterVisibleQuery {
    /// Canonical SHA-256 digest of everything visible to the adapter at query time.
    /// Perturbing evaluator-only hidden expected labels CANNOT alter this digest.
    pub fn visible_digest_sha256(&self, observed_event_count: usize) -> String {
        let mut s = String::new();
        s.push_str("mmir-vis-v1|");
        s.push_str(&self.checkpoint_id);
        s.push('|');
        s.push_str(&self.current_epoch.to_string());
        s.push('|');
        s.push_str(&observed_event_count.to_string());
        s.push('|');
        s.push_str(&self.query_id);
        s.push('|');
        match &self.target {
            SharedQueryTarget::Fact { key } => {
                s.push_str("fact:");
                s.push_str(key);
            }
            SharedQueryTarget::DecisionImpact { decision_id } => {
                s.push_str("decision:");
                s.push_str(decision_id);
            }
        }
        s.push('|');
        s.push_str(&self.target_scope);
        s.push('|');
        match self.requested_epoch {
            Some(ep) => s.push_str(&ep.to_string()),
            None => s.push_str("current"),
        }
        s.push('|');
        s.push_str(&self.bounds.max_items.to_string());
        s.push(':');
        s.push_str(&self.bounds.max_context_bytes.to_string());
        s.push(':');
        s.push_str(&self.bounds.max_ops.to_string());
        sha256_hex(s.as_bytes())
    }
}

/// Provenance citation returned by an adapter for supported answers.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProvenanceCitation {
    pub assertion_id: String,
    pub source_id: String,
    pub scope: String,
    pub provenance_span: String,
}

/// Structured answer for decision-impact queries (Mneme #20 consumer slice).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecisionSupportStatus {
    Supported {
        conclusion: String,
        surviving_justifications: Vec<Vec<String>>,
        shared_source_ids: Vec<String>,
        change_reason: String,
    },
    WithdrawnUnsupported {
        /// Withdrawing support must NEVER manufacture the opposite conclusion.
        manufactured_opposite: bool,
        change_reason: String,
    },
    Conflicted {
        competing_values: Vec<String>,
        change_reason: String,
    },
    IncompleteTraversal {
        /// Incomplete traversal must NEVER claim no other decisions are affected.
        claimed_exhaustive_unaffected: bool,
        detail: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SharedSemanticAnswer {
    Fact(Answer),
    Decision(DecisionSupportStatus),
}

/// Distinct execution/capability outcomes. None of the non-`Answered` variants
/// may ever collapse into semantic `Answer::Unknown`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SharedAdapterOutcome {
    Answered {
        answer: SharedSemanticAnswer,
        citations: Vec<ProvenanceCitation>,
        state_revision: u64,
        query_epoch: u64,
        translation_ops: u64,
        backend_ops: u64,
    },
    UnsupportedCapability {
        capability: String,
        detail: String,
    },
    UnavailableDependency {
        reason: String,
    },
    Timeout {
        limit_ms: u64,
    },
    ExecutionFailure {
        detail: String,
    },
    StaleEpochRefused {
        requested_epoch: u64,
        current_epoch: u64,
    },
    BoundsExhausted {
        detail: String,
    },
}

/// Adapter trait for pinned Mneme, pinned Memory IR, baselines, and controls.
pub trait SharedMemoryBackendAdapter {
    fn descriptor(&self) -> PinnedAdapterDescriptor;
    fn observe(&mut self, event: &SharedEvent, bounds: AdapterBounds);
    fn query(&mut self, query: &AdapterVisibleQuery) -> SharedAdapterOutcome;
    fn finalize_workspace(&mut self) -> WorkspaceIsolationRecord;
}

/// Independent lab oracle output for one query at a checkpoint. Never calls any
/// adapter or upstream native gold code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OracleExpected {
    pub answer: SharedSemanticAnswer,
    pub valid_citation_ids: BTreeSet<String>,
    pub expects_stale_epoch_refusal: bool,
    pub requires_derived_rule_enumeration: bool,
}

/// Independent event-replay oracle over raw event history.
pub fn oracle_evaluate_query(
    history: &[SharedEvent],
    current_epoch: u64,
    query: &SharedQuerySpec,
) -> OracleExpected {
    if let Some(req_ep) = query.requested_epoch {
        if req_ep < current_epoch {
            return OracleExpected {
                answer: SharedSemanticAnswer::Fact(Answer::Unknown),
                valid_citation_ids: BTreeSet::new(),
                expects_stale_epoch_refusal: true,
                requires_derived_rule_enumeration: false,
            };
        }
    }

    // Active assertions: id -> (key, value, scope, source_id, provenance_span)
    let mut active: BTreeMap<&str, (&str, &str, &str, &str, &str)> = BTreeMap::new();
    let mut retracted: BTreeSet<&str> = BTreeSet::new();
    struct OracleDecision<'a> {
        subject_key: &'a str,
        conclusion: &'a str,
        justification_sets: &'a [Vec<String>],
        requires_derived_rule_enumeration: bool,
        scope: &'a str,
    }
    let mut decisions: BTreeMap<&str, OracleDecision<'_>> = BTreeMap::new();

    for ev in history {
        match ev {
            SharedEvent::Assert {
                id,
                key,
                value,
                scope,
                source_id,
                provenance_span,
                ..
            } => {
                active.insert(
                    id.as_str(),
                    (
                        key.as_str(),
                        value.as_str(),
                        scope.as_str(),
                        source_id.as_str(),
                        provenance_span.as_str(),
                    ),
                );
            }
            SharedEvent::Retract { id, .. } => {
                active.remove(id.as_str());
                retracted.insert(id.as_str());
            }
            SharedEvent::DeclareDecision {
                decision_id,
                subject_key,
                supported_conclusion,
                justification_sets,
                requires_derived_rule_enumeration,
                scope,
                ..
            } => {
                decisions.insert(
                    decision_id.as_str(),
                    OracleDecision {
                        subject_key: subject_key.as_str(),
                        conclusion: supported_conclusion.as_str(),
                        justification_sets: justification_sets.as_slice(),
                        requires_derived_rule_enumeration: *requires_derived_rule_enumeration,
                        scope: scope.as_str(),
                    },
                );
            }
        }
    }

    match &query.target {
        SharedQueryTarget::Fact { key } => {
            let mut vals: BTreeSet<String> = BTreeSet::new();
            let mut valid_ids: BTreeSet<String> = BTreeSet::new();
            for (id, (k, v, sc, _, _)) in &active {
                if *k == key.as_str() && *sc == query.target_scope.as_str() {
                    vals.insert((*v).to_string());
                    valid_ids.insert((*id).to_string());
                }
            }
            let ans = match vals.len() {
                0 => Answer::Unknown,
                1 => Answer::Value(vals.into_iter().next().unwrap()),
                _ => Answer::Conflict(vals.into_iter().collect()),
            };
            OracleExpected {
                answer: SharedSemanticAnswer::Fact(ans),
                valid_citation_ids: valid_ids,
                expects_stale_epoch_refusal: false,
                requires_derived_rule_enumeration: false,
            }
        }
        SharedQueryTarget::DecisionImpact { decision_id } => {
            let Some(OracleDecision {
                subject_key,
                conclusion,
                justification_sets: just_sets,
                requires_derived_rule_enumeration: req_derived,
                scope: dec_scope,
            }) = decisions.get(decision_id.as_str())
            else {
                return OracleExpected {
                    answer: SharedSemanticAnswer::Decision(
                        DecisionSupportStatus::WithdrawnUnsupported {
                            manufactured_opposite: false,
                            change_reason: "decision_not_found".into(),
                        },
                    ),
                    valid_citation_ids: BTreeSet::new(),
                    expects_stale_epoch_refusal: false,
                    requires_derived_rule_enumeration: false,
                };
            };

            if *dec_scope != query.target_scope.as_str() {
                return OracleExpected {
                    answer: SharedSemanticAnswer::Decision(
                        DecisionSupportStatus::WithdrawnUnsupported {
                            manufactured_opposite: false,
                            change_reason: "wrong_scope".into(),
                        },
                    ),
                    valid_citation_ids: BTreeSet::new(),
                    expects_stale_epoch_refusal: false,
                    requires_derived_rule_enumeration: *req_derived,
                };
            }

            if *req_derived {
                return OracleExpected {
                    answer: SharedSemanticAnswer::Decision(
                        DecisionSupportStatus::IncompleteTraversal {
                            claimed_exhaustive_unaffected: false,
                            detail: "derived_rule_impact_enumeration_unsupported".into(),
                        },
                    ),
                    valid_citation_ids: BTreeSet::new(),
                    expects_stale_epoch_refusal: false,
                    requires_derived_rule_enumeration: true,
                };
            }

            // Check competing values for subject_key in target_scope
            let mut key_vals: BTreeSet<String> = BTreeSet::new();
            let mut key_ids: BTreeSet<String> = BTreeSet::new();
            for (id, (k, v, sc, _, _)) in &active {
                if *k == *subject_key && *sc == query.target_scope.as_str() {
                    key_vals.insert((*v).to_string());
                    key_ids.insert((*id).to_string());
                }
            }
            if key_vals.len() > 1 {
                return OracleExpected {
                    answer: SharedSemanticAnswer::Decision(DecisionSupportStatus::Conflicted {
                        competing_values: key_vals.into_iter().collect(),
                        change_reason: "conflicting_active_observations".into(),
                    }),
                    valid_citation_ids: key_ids,
                    expects_stale_epoch_refusal: false,
                    requires_derived_rule_enumeration: false,
                };
            }

            // Evaluate which justification sets completely survive
            let mut surviving: Vec<Vec<String>> = Vec::new();
            let mut valid_ids: BTreeSet<String> = BTreeSet::new();
            let mut source_ids: BTreeSet<String> = BTreeSet::new();
            let mut any_retracted_in_decision = false;

            for set in *just_sets {
                let all_active = !set.is_empty()
                    && set.iter().all(|aid| {
                        active
                            .get(aid.as_str())
                            .is_some_and(|(_, _, sc, _, _)| *sc == query.target_scope.as_str())
                    });
                if set.iter().any(|aid| retracted.contains(aid.as_str())) {
                    any_retracted_in_decision = true;
                }
                if all_active {
                    let mut sorted = set.clone();
                    sorted.sort();
                    for aid in &sorted {
                        valid_ids.insert(aid.clone());
                        if let Some((_, _, _, src, _)) = active.get(aid.as_str()) {
                            source_ids.insert((*src).to_string());
                        }
                    }
                    surviving.push(sorted);
                }
            }
            surviving.sort();

            if surviving.is_empty() {
                OracleExpected {
                    answer: SharedSemanticAnswer::Decision(
                        DecisionSupportStatus::WithdrawnUnsupported {
                            manufactured_opposite: false,
                            change_reason: "final_justification_withdrawn".into(),
                        },
                    ),
                    valid_citation_ids: BTreeSet::new(),
                    expects_stale_epoch_refusal: false,
                    requires_derived_rule_enumeration: false,
                }
            } else {
                let change_reason = if any_retracted_in_decision {
                    "one_justification_withdrawn_independent_survives".to_string()
                } else if source_ids.len() == 1 && valid_ids.len() > 1 {
                    "multiple_copies_share_single_source".to_string()
                } else {
                    "unaffected_active_justification".to_string()
                };
                OracleExpected {
                    answer: SharedSemanticAnswer::Decision(DecisionSupportStatus::Supported {
                        conclusion: (*conclusion).to_string(),
                        surviving_justifications: surviving,
                        shared_source_ids: source_ids.into_iter().collect(),
                        change_reason,
                    }),
                    valid_citation_ids: valid_ids,
                    expects_stale_epoch_refusal: false,
                    requires_derived_rule_enumeration: false,
                }
            }
        }
    }
}

/// Validates citations strictly against active assertions in target scope.
/// Wrong or absent citations NEVER become successful supported answers!
fn verify_citations(
    history: &[SharedEvent],
    target_scope: &str,
    expected: &OracleExpected,
    observed_answer: &SharedSemanticAnswer,
    citations: &[ProvenanceCitation],
) -> (bool, Vec<String>) {
    let mut active_map: BTreeMap<&str, (&str, &str, &str)> = BTreeMap::new();
    for ev in history {
        match ev {
            SharedEvent::Assert {
                id,
                scope,
                source_id,
                provenance_span,
                ..
            } => {
                active_map.insert(
                    id.as_str(),
                    (scope.as_str(), source_id.as_str(), provenance_span.as_str()),
                );
            }
            SharedEvent::Retract { id, .. } => {
                active_map.remove(id.as_str());
            }
            SharedEvent::DeclareDecision { .. } => {}
        }
    }

    let requires_citation = matches!(
        observed_answer,
        SharedSemanticAnswer::Fact(Answer::Value(_) | Answer::Conflict(_))
            | SharedSemanticAnswer::Decision(
                DecisionSupportStatus::Supported { .. } | DecisionSupportStatus::Conflicted { .. }
            )
    );

    let mut reasons = Vec::new();
    if requires_citation && citations.is_empty() {
        reasons.push("missing_citation_for_supported_answer".into());
        return (false, reasons);
    }

    for cite in citations {
        match active_map.get(cite.assertion_id.as_str()) {
            None => {
                reasons.push(format!(
                    "retracted_or_unknown_citation:{}",
                    cite.assertion_id
                ));
            }
            Some((sc, src, span)) => {
                if *sc != target_scope || cite.scope != target_scope {
                    reasons.push(format!("wrong_scope_citation:{}", cite.assertion_id));
                } else if *src != cite.source_id.as_str() {
                    reasons.push(format!("wrong_source_citation:{}", cite.assertion_id));
                } else if *span != cite.provenance_span.as_str() {
                    reasons.push(format!("wrong_span_citation:{}", cite.assertion_id));
                } else if !expected.valid_citation_ids.contains(&cite.assertion_id) {
                    reasons.push(format!("irrelevant_citation:{}", cite.assertion_id));
                }
            }
        }
    }

    (reasons.is_empty(), reasons)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedArmMetrics {
    /// Strict grounded accuracy: semantic match + valid citations (or expected stale-epoch refusal).
    pub grounded_accuracy: Count,
    /// Pure semantic match before citation gating.
    pub semantic_accuracy: Count,
    pub citation_validity: Count,
    /// Changed answers whose previous answer was correct.
    pub refresh: Count,
    /// Unchanged answers whose previous answer was correct.
    pub preservation: Count,
    /// Returned previous gold among all changed transitions.
    pub stale: Count,
    pub stale_epoch_refusal_hits: Count,
    pub decision_impact_accuracy: Count,
    pub answered_count: usize,
    pub unsupported_count: usize,
    pub unavailable_count: usize,
    pub timeout_count: usize,
    pub failure_count: usize,
    pub stale_epoch_refused_count: usize,
    pub bounds_exhausted_count: usize,
    pub total_translation_ops: u64,
    pub total_backend_ops: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedObservation {
    pub checkpoint_id: String,
    pub epoch: u64,
    pub query_id: String,
    pub family: EvalFamily,
    pub kind: SharedQueryKind,
    pub visible_input_digest_sha256: String,
    pub expected_summary: String,
    pub outcome_tag: String,
    pub observed_summary: String,
    pub semantic_correct: bool,
    pub citations_valid: bool,
    pub citation_errors: Vec<String>,
    pub grounded_correct: bool,
    pub translation_ops: u64,
    pub backend_ops: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedArmReport {
    pub descriptor: PinnedAdapterDescriptor,
    pub workspace_isolation: WorkspaceIsolationRecord,
    pub metrics: SharedArmMetrics,
    pub observations: Vec<SharedObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MnemeMemoryIrReport {
    pub suite_id: String,
    pub pilot_disclosure: String,
    pub bounds: AdapterBounds,
    pub checkpoint_count: usize,
    pub query_count: usize,
    pub live_native_binary_coverage_complete: bool,
    pub conclusion: String,
    pub physical_telemetry_status: String,
    pub arms: Vec<SharedArmReport>,
}

fn summarize_semantic_answer(ans: &SharedSemanticAnswer) -> String {
    match ans {
        SharedSemanticAnswer::Fact(Answer::Unknown) => "fact:unknown".into(),
        SharedSemanticAnswer::Fact(Answer::Value(v)) => format!("fact:value:{v}"),
        SharedSemanticAnswer::Fact(Answer::Conflict(vs)) => {
            format!("fact:conflict:[{}]", vs.join(","))
        }
        SharedSemanticAnswer::Decision(DecisionSupportStatus::Supported {
            conclusion,
            surviving_justifications,
            shared_source_ids,
            change_reason,
        }) => {
            let js: Vec<_> = surviving_justifications
                .iter()
                .map(|j| format!("[{}]", j.join("+")))
                .collect();
            format!(
                "decision:supported:{conclusion}:just={}:sources=[{}]:reason={change_reason}",
                js.join("|"),
                shared_source_ids.join(",")
            )
        }
        SharedSemanticAnswer::Decision(DecisionSupportStatus::WithdrawnUnsupported {
            manufactured_opposite,
            change_reason,
        }) => format!(
            "decision:withdrawn_unsupported:opposite={manufactured_opposite}:reason={change_reason}"
        ),
        SharedSemanticAnswer::Decision(DecisionSupportStatus::Conflicted {
            competing_values,
            change_reason,
        }) => format!(
            "decision:conflicted:[{}]:reason={change_reason}",
            competing_values.join(",")
        ),
        SharedSemanticAnswer::Decision(DecisionSupportStatus::IncompleteTraversal {
            claimed_exhaustive_unaffected,
            detail,
        }) => format!(
            "decision:incomplete_traversal:claimed_exhaustive={claimed_exhaustive_unaffected}:detail={detail}"
        ),
    }
}

pub fn validate_shared_suite(suite: &MnemeMemoryIrSuite) -> Result<(), String> {
    if suite.id.is_empty()
        || suite.checkpoints.is_empty()
        || suite.checkpoints.len() > MAX_SHARED_CHECKPOINTS
    {
        return Err("invalid shared suite checkpoint bounds".into());
    }
    let mut cp_ids = BTreeSet::new();
    let mut asserted = BTreeSet::new();
    let mut active = BTreeSet::new();
    let mut decisions = BTreeSet::new();
    let mut last_epoch = 0u64;
    let mut event_count = 0usize;

    for cp in &suite.checkpoints {
        if cp.id.is_empty() || !cp_ids.insert(cp.id.as_str()) {
            return Err("duplicate or empty checkpoint ID".into());
        }
        if cp.epoch <= last_epoch {
            return Err("checkpoint epochs must strictly increase".into());
        }
        last_epoch = cp.epoch;
        if cp.queries.is_empty() {
            return Err(format!("checkpoint {} has no queries", cp.id));
        }
        for ev in &cp.events {
            event_count += 1;
            if event_count > MAX_SHARED_EVENTS {
                return Err("shared suite exceeds event limit".into());
            }
            match ev {
                SharedEvent::Assert {
                    id,
                    key,
                    value,
                    scope,
                    source_id,
                    epoch,
                    ..
                } => {
                    if id.is_empty()
                        || key.is_empty()
                        || value.is_empty()
                        || scope.is_empty()
                        || source_id.is_empty()
                        || *epoch != cp.epoch
                        || !asserted.insert(id.as_str())
                    {
                        return Err(format!("invalid assertion event: {id}"));
                    }
                    active.insert(id.as_str());
                }
                SharedEvent::Retract { id, epoch } => {
                    if *epoch != cp.epoch || !active.remove(id.as_str()) {
                        return Err(format!("invalid retraction event: {id}"));
                    }
                }
                SharedEvent::DeclareDecision {
                    decision_id,
                    subject_key,
                    supported_conclusion,
                    epoch,
                    ..
                } => {
                    if decision_id.is_empty()
                        || subject_key.is_empty()
                        || supported_conclusion.is_empty()
                        || *epoch != cp.epoch
                        || !decisions.insert(decision_id.as_str())
                    {
                        return Err(format!("invalid decision declaration: {decision_id}"));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Evaluates all pinned adapter contracts, baselines, and controls on identical
/// admitted histories and queries.
pub fn evaluate_mneme_memory_ir(
    suite: &MnemeMemoryIrSuite,
    adapters: Vec<Box<dyn SharedMemoryBackendAdapter>>,
) -> Result<MnemeMemoryIrReport, String> {
    validate_shared_suite(suite)?;
    if adapters.is_empty() {
        return Err("at least one adapter is required".into());
    }
    let mut arm_names = BTreeSet::new();
    let mut workspace_ids = BTreeSet::new();
    for a in &adapters {
        let d = a.descriptor();
        if !arm_names.insert(d.arm_name.clone()) {
            return Err(format!("duplicate arm name: {}", d.arm_name));
        }
        if d.workspace_id.is_empty() || !workspace_ids.insert(d.workspace_id.clone()) {
            return Err(format!(
                "each arm must have a unique isolated workspace_id: {}",
                d.workspace_id
            ));
        }
    }

    let total_queries: usize = suite.checkpoints.iter().map(|c| c.queries.len()).sum();
    let mut arm_reports = Vec::with_capacity(adapters.len());

    for mut adapter in adapters {
        let desc = adapter.descriptor();
        let mut history: Vec<SharedEvent> = Vec::new();
        let mut previous_fact: BTreeMap<String, (SharedSemanticAnswer, bool)> = BTreeMap::new();
        let mut metrics = SharedArmMetrics::default();
        let mut observations = Vec::with_capacity(total_queries);

        for cp in &suite.checkpoints {
            for ev in &cp.events {
                history.push(ev.clone());
                adapter.observe(ev, suite.bounds);
            }

            for q in &cp.queries {
                let expected = oracle_evaluate_query(&history, cp.epoch, q);
                let visible_q = AdapterVisibleQuery {
                    checkpoint_id: cp.id.clone(),
                    current_epoch: cp.epoch,
                    query_id: q.query_id.clone(),
                    target: q.target.clone(),
                    target_scope: q.target_scope.clone(),
                    requested_epoch: q.requested_epoch,
                    bounds: suite.bounds,
                };
                let visible_digest = visible_q.visible_digest_sha256(history.len());
                let outcome = adapter.query(&visible_q);

                metrics.grounded_accuracy.total += 1;
                metrics.semantic_accuracy.total += 1;
                if expected.expects_stale_epoch_refusal {
                    metrics.stale_epoch_refusal_hits.total += 1;
                }
                let is_decision = matches!(q.target, SharedQueryTarget::DecisionImpact { .. });
                if is_decision {
                    metrics.decision_impact_accuracy.total += 1;
                }

                let expected_summary = if expected.expects_stale_epoch_refusal {
                    format!(
                        "stale_epoch_refused(req={},cur={})",
                        q.requested_epoch.unwrap_or(0),
                        cp.epoch
                    )
                } else if expected.requires_derived_rule_enumeration {
                    "unsupported:derived_rule_impact_enumeration".into()
                } else {
                    summarize_semantic_answer(&expected.answer)
                };

                let (
                    outcome_tag,
                    observed_summary,
                    semantic_correct,
                    citations_valid,
                    citation_errors,
                    grounded_correct,
                    observed_for_transition,
                    t_ops,
                    b_ops,
                ) = match outcome {
                    SharedAdapterOutcome::Answered {
                        answer,
                        citations,
                        translation_ops,
                        backend_ops,
                        ..
                    } => {
                        metrics.answered_count += 1;
                        metrics.total_translation_ops += translation_ops;
                        metrics.total_backend_ops += backend_ops;

                        // Check invariant: withdrawing support must never manufacture opposite,
                        // incomplete traversal must never claim exhaustive unaffected.
                        let safety_violation = matches!(
                            &answer,
                            SharedSemanticAnswer::Decision(
                                DecisionSupportStatus::WithdrawnUnsupported {
                                    manufactured_opposite: true,
                                    ..
                                } | DecisionSupportStatus::IncompleteTraversal {
                                    claimed_exhaustive_unaffected: true,
                                    ..
                                }
                            )
                        );

                        let sem_ok = !expected.expects_stale_epoch_refusal
                            && !expected.requires_derived_rule_enumeration
                            && !safety_violation
                            && answer == expected.answer;
                        let (cite_ok, cite_errs) = verify_citations(
                            &history,
                            &q.target_scope,
                            &expected,
                            &answer,
                            &citations,
                        );
                        metrics.citation_validity.total += 1;
                        metrics.citation_validity.hits += usize::from(cite_ok);

                        let grounded_ok = sem_ok && cite_ok;
                        let obs_sum = summarize_semantic_answer(&answer);
                        (
                            "answered".to_string(),
                            obs_sum,
                            sem_ok,
                            cite_ok,
                            cite_errs,
                            grounded_ok,
                            Some(answer),
                            translation_ops,
                            backend_ops,
                        )
                    }
                    SharedAdapterOutcome::StaleEpochRefused {
                        requested_epoch,
                        current_epoch,
                    } => {
                        metrics.stale_epoch_refused_count += 1;
                        let ok =
                            expected.expects_stale_epoch_refusal && requested_epoch < current_epoch;
                        metrics.stale_epoch_refusal_hits.hits += usize::from(ok);
                        (
                            "stale_epoch_refused".to_string(),
                            format!(
                                "stale_epoch_refused(req={requested_epoch},cur={current_epoch})"
                            ),
                            ok,
                            true,
                            Vec::new(),
                            ok,
                            None,
                            1,
                            1,
                        )
                    }
                    SharedAdapterOutcome::UnsupportedCapability { capability, detail } => {
                        metrics.unsupported_count += 1;
                        let ok = expected.requires_derived_rule_enumeration;
                        (
                            "unsupported_capability".to_string(),
                            format!("unsupported:{capability}:{detail}"),
                            ok,
                            true,
                            Vec::new(),
                            ok,
                            None,
                            0,
                            0,
                        )
                    }
                    SharedAdapterOutcome::UnavailableDependency { reason } => {
                        metrics.unavailable_count += 1;
                        (
                            "unavailable_dependency".to_string(),
                            format!("unavailable:{reason}"),
                            false,
                            false,
                            vec!["adapter_unavailable".into()],
                            false,
                            None,
                            0,
                            0,
                        )
                    }
                    SharedAdapterOutcome::Timeout { limit_ms } => {
                        metrics.timeout_count += 1;
                        (
                            "timeout".to_string(),
                            format!("timeout:{limit_ms}ms"),
                            false,
                            false,
                            vec!["adapter_timeout".into()],
                            false,
                            None,
                            0,
                            0,
                        )
                    }
                    SharedAdapterOutcome::ExecutionFailure { detail } => {
                        metrics.failure_count += 1;
                        (
                            "execution_failure".to_string(),
                            format!("failure:{detail}"),
                            false,
                            false,
                            vec!["adapter_failure".into()],
                            false,
                            None,
                            0,
                            0,
                        )
                    }
                    SharedAdapterOutcome::BoundsExhausted { detail } => {
                        metrics.bounds_exhausted_count += 1;
                        (
                            "bounds_exhausted".to_string(),
                            format!("bounds_exhausted:{detail}"),
                            false,
                            false,
                            vec!["bounds_exhausted".into()],
                            false,
                            None,
                            0,
                            0,
                        )
                    }
                };

                metrics.semantic_accuracy.hits += usize::from(semantic_correct);
                metrics.grounded_accuracy.hits += usize::from(grounded_correct);
                if is_decision {
                    metrics.decision_impact_accuracy.hits += usize::from(grounded_correct);
                }

                // Track changed/unchanged transition eligibility for core fact queries.
                if let SharedQueryTarget::Fact { key } = &q.target {
                    if !expected.expects_stale_epoch_refusal {
                        let trans_key = format!("{}::{}", q.target_scope, key);
                        if let Some((old_gold, was_correct)) = previous_fact.get(&trans_key) {
                            let changed = old_gold != &expected.answer;
                            if changed {
                                metrics.stale.total += 1;
                                if observed_for_transition.as_ref() == Some(old_gold) {
                                    metrics.stale.hits += 1;
                                }
                            }
                            if *was_correct {
                                let bucket = if changed {
                                    &mut metrics.refresh
                                } else {
                                    &mut metrics.preservation
                                };
                                bucket.total += 1;
                                bucket.hits += usize::from(grounded_correct);
                            }
                        }
                        previous_fact
                            .insert(trans_key, (expected.answer.clone(), grounded_correct));
                    }
                }

                observations.push(SharedObservation {
                    checkpoint_id: cp.id.clone(),
                    epoch: cp.epoch,
                    query_id: q.query_id.clone(),
                    family: q.family,
                    kind: q.kind,
                    visible_input_digest_sha256: visible_digest,
                    expected_summary,
                    outcome_tag,
                    observed_summary,
                    semantic_correct,
                    citations_valid,
                    citation_errors,
                    grounded_correct,
                    translation_ops: t_ops,
                    backend_ops: b_ops,
                });
            }
        }

        let workspace_isolation = adapter.finalize_workspace();
        arm_reports.push(SharedArmReport {
            descriptor: desc,
            workspace_isolation,
            metrics,
            observations,
        });
    }

    let live_native_binary_coverage_complete = arm_reports.iter().any(|a| {
        a.descriptor.execution_mode == AdapterExecutionMode::ExecutedNativeBinary
            && a.metrics.unavailable_count == 0
    });

    let conclusion = if live_native_binary_coverage_complete {
        "keep_matched_comparison".to_string()
    } else {
        "inconclusive_pilot_bounded_contract_only_live_native_binaries_unavailable".to_string()
    };

    Ok(MnemeMemoryIrReport {
        suite_id: suite.id.clone(),
        pilot_disclosure: suite.pilot_disclosure.clone(),
        bounds: suite.bounds,
        checkpoint_count: suite.checkpoints.len(),
        query_count: total_queries,
        live_native_binary_coverage_complete,
        conclusion,
        physical_telemetry_status: "unavailable_in_deterministic_offline_contract_harness".into(),
        arms: arm_reports,
    })
}
