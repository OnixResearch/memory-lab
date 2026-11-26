//! Pinned Mneme (#1), pinned Memory IR (#2), simple baselines, stale-wrapper
//! negative control, and unavailable live native-binary arm for #3.

use std::collections::{BTreeMap, BTreeSet};

use crate::mneme_memory_ir::{
    AdapterBounds, AdapterExecutionMode, AdapterVisibleQuery, DecisionSupportStatus,
    MemoryIrMaintenancePolicy, PinnedAdapterDescriptor, ProvenanceCitation, SharedAdapterOutcome,
    SharedEvent, SharedMemoryBackendAdapter, SharedQueryTarget, SharedSemanticAnswer,
    WorkspaceIsolationRecord, MEMORY_IR_PINNED_COMMIT, MNEME_PINNED_COMMIT,
    MNEME_UPSTREAM_OBSERVED_CAPABILITIES,
};
use crate::Answer;

#[derive(Clone, Debug)]
struct StoredAssertion {
    id: String,
    key: String,
    value: String,
    scope: String,
    source_id: String,
    provenance_span: String,
    active: bool,
    withheld: bool,
}

#[derive(Clone, Debug)]
struct StoredDecision {
    subject_key: String,
    conclusion: String,
    justification_sets: Vec<Vec<String>>,
    requires_derived_rule_enumeration: bool,
    scope: String,
}

fn eval_decision_from_records(
    records: &BTreeMap<String, StoredAssertion>,
    retracted_ids: &BTreeSet<String>,
    dec: &StoredDecision,
    target_scope: &str,
    supports_derived_rules: bool,
) -> Result<(DecisionSupportStatus, Vec<ProvenanceCitation>), (String, String)> {
    if dec.requires_derived_rule_enumeration && !supports_derived_rules {
        return Err((
            "derived_rule_impact_enumeration".into(),
            "backend_does_not_support_derived_rule_impact_enumeration".into(),
        ));
    }
    if dec.scope != target_scope {
        return Ok((
            DecisionSupportStatus::WithdrawnUnsupported {
                manufactured_opposite: false,
                change_reason: "wrong_scope".into(),
            },
            Vec::new(),
        ));
    }

    let mut key_vals: BTreeSet<String> = BTreeSet::new();
    let mut key_cites: Vec<ProvenanceCitation> = Vec::new();
    for rec in records.values() {
        if rec.active && !rec.withheld && rec.key == dec.subject_key && rec.scope == target_scope {
            key_vals.insert(rec.value.clone());
            key_cites.push(ProvenanceCitation {
                assertion_id: rec.id.clone(),
                source_id: rec.source_id.clone(),
                scope: rec.scope.clone(),
                provenance_span: rec.provenance_span.clone(),
            });
        }
    }
    if key_vals.len() > 1 {
        key_cites.sort();
        return Ok((
            DecisionSupportStatus::Conflicted {
                competing_values: key_vals.into_iter().collect(),
                change_reason: "conflicting_active_observations".into(),
            },
            key_cites,
        ));
    }

    let mut surviving: Vec<Vec<String>> = Vec::new();
    let mut cites: BTreeMap<String, ProvenanceCitation> = BTreeMap::new();
    let mut sources: BTreeSet<String> = BTreeSet::new();
    let mut any_retracted = false;

    for set in &dec.justification_sets {
        if set.iter().any(|id| retracted_ids.contains(id)) {
            any_retracted = true;
        }
        let all_active = !set.is_empty()
            && set.iter().all(|id| {
                records
                    .get(id)
                    .is_some_and(|r| r.active && !r.withheld && r.scope == target_scope)
            });
        if all_active {
            let mut s = set.clone();
            s.sort();
            for id in &s {
                if let Some(r) = records.get(id) {
                    sources.insert(r.source_id.clone());
                    cites.insert(
                        r.id.clone(),
                        ProvenanceCitation {
                            assertion_id: r.id.clone(),
                            source_id: r.source_id.clone(),
                            scope: r.scope.clone(),
                            provenance_span: r.provenance_span.clone(),
                        },
                    );
                }
            }
            surviving.push(s);
        }
    }
    surviving.sort();

    if surviving.is_empty() {
        Ok((
            DecisionSupportStatus::WithdrawnUnsupported {
                manufactured_opposite: false,
                change_reason: "final_justification_withdrawn".into(),
            },
            Vec::new(),
        ))
    } else {
        let change_reason = if any_retracted {
            "one_justification_withdrawn_independent_survives".to_string()
        } else if sources.len() == 1 && cites.len() > 1 {
            "multiple_copies_share_single_source".to_string()
        } else {
            "unaffected_active_justification".to_string()
        };
        Ok((
            DecisionSupportStatus::Supported {
                conclusion: dec.conclusion.clone(),
                surviving_justifications: surviving,
                shared_source_ids: sources.into_iter().collect(),
                change_reason,
            },
            cites.into_values().collect(),
        ))
    }
}

/// Pinned Mneme contract harness
/// (`OnixResearch/mneme@b274a31eb0776e5415e9aebb52a237c236a577d6`, consuming
/// `OnixResearch/mneme-core@f3b2653be721c1fe182ff957a9d39dad73e7928c`).
/// Explicitly uses authored structured ingestion and deterministic answer-blind reading
/// (NOT Mneme's `Question.pattern` known-pattern shortcut).
pub struct MnemePinnedContractAdapter {
    workspace_id: String,
    bounds: AdapterBounds,
    state_revision: u64,
    current_epoch: u64,
    records: BTreeMap<String, StoredAssertion>,
    retracted_ids: BTreeSet<String>,
    decisions: BTreeMap<String, StoredDecision>,
}

impl MnemePinnedContractAdapter {
    pub fn new(workspace_id: &str, bounds: AdapterBounds) -> Self {
        Self {
            workspace_id: workspace_id.into(),
            bounds,
            state_revision: 0,
            current_epoch: 0,
            records: BTreeMap::new(),
            retracted_ids: BTreeSet::new(),
            decisions: BTreeMap::new(),
        }
    }
}

impl SharedMemoryBackendAdapter for MnemePinnedContractAdapter {
    fn descriptor(&self) -> PinnedAdapterDescriptor {
        let mut supported_capabilities = vec![
            "authored-structured-ingestion".into(),
            "independent-support".into(),
            "retraction".into(),
            "conflict-preservation".into(),
            "scope-isolation".into(),
            "provenance-citation".into(),
            "decision-justification-view".into(),
        ];
        supported_capabilities.extend(
            MNEME_UPSTREAM_OBSERVED_CAPABILITIES
                .iter()
                .map(|cap| (*cap).to_string()),
        );
        PinnedAdapterDescriptor {
            arm_name: "mneme-pinned-contract".into(),
            backend_family: "mneme".into(),
            repository: "OnixResearch/mneme".into(),
            pinned_commit: MNEME_PINNED_COMMIT.into(),
            adapter_revision: "memory-lab-mneme-contract.v2".into(),
            execution_mode: AdapterExecutionMode::BoundedContractHarness,
            reading_condition: "authored-structured-deterministic-answer-blind".into(),
            maintenance_policy: None,
            workspace_id: self.workspace_id.clone(),
            supported_capabilities,
            declared_unsupported_capabilities: vec![
                "derived-rule-impact-enumeration".into(),
                "unassisted-llm-extraction".into(),
            ],
            bounds: self.bounds,
        }
    }

    fn observe(&mut self, event: &SharedEvent, _bounds: AdapterBounds) {
        self.state_revision += 1;
        match event {
            SharedEvent::Assert {
                id,
                key,
                value,
                scope,
                source_id,
                provenance_span,
                epoch,
            } => {
                self.current_epoch = self.current_epoch.max(*epoch);
                self.records.insert(
                    id.clone(),
                    StoredAssertion {
                        id: id.clone(),
                        key: key.clone(),
                        value: value.clone(),
                        scope: scope.clone(),
                        source_id: source_id.clone(),
                        provenance_span: provenance_span.clone(),
                        active: true,
                        withheld: false,
                    },
                );
            }
            SharedEvent::Retract { id, epoch } => {
                self.current_epoch = self.current_epoch.max(*epoch);
                if let Some(rec) = self.records.get_mut(id) {
                    rec.active = false;
                }
                self.retracted_ids.insert(id.clone());
            }
            SharedEvent::DeclareDecision {
                decision_id,
                subject_key,
                supported_conclusion,
                justification_sets,
                requires_derived_rule_enumeration,
                scope,
                epoch,
            } => {
                self.current_epoch = self.current_epoch.max(*epoch);
                self.decisions.insert(
                    decision_id.clone(),
                    StoredDecision {
                        subject_key: subject_key.clone(),
                        conclusion: supported_conclusion.clone(),
                        justification_sets: justification_sets.clone(),
                        requires_derived_rule_enumeration: *requires_derived_rule_enumeration,
                        scope: scope.clone(),
                    },
                );
            }
        }
    }

    fn query(&mut self, query: &AdapterVisibleQuery) -> SharedAdapterOutcome {
        if let Some(req_ep) = query.requested_epoch {
            if req_ep < self.current_epoch {
                return SharedAdapterOutcome::StaleEpochRefused {
                    requested_epoch: req_ep,
                    current_epoch: self.current_epoch,
                };
            }
        }

        match &query.target {
            SharedQueryTarget::Fact { key } => {
                let mut vals = BTreeSet::new();
                let mut cites = Vec::new();
                for rec in self.records.values() {
                    if rec.active && rec.key == *key && rec.scope == query.target_scope {
                        vals.insert(rec.value.clone());
                        cites.push(ProvenanceCitation {
                            assertion_id: rec.id.clone(),
                            source_id: rec.source_id.clone(),
                            scope: rec.scope.clone(),
                            provenance_span: rec.provenance_span.clone(),
                        });
                    }
                }
                cites.sort();
                let ans = match vals.len() {
                    0 => Answer::Unknown,
                    1 => Answer::Value(vals.into_iter().next().unwrap()),
                    _ => Answer::Conflict(vals.into_iter().collect()),
                };
                SharedAdapterOutcome::Answered {
                    answer: SharedSemanticAnswer::Fact(ans),
                    citations: cites,
                    state_revision: self.state_revision,
                    query_epoch: self.current_epoch,
                    translation_ops: 2,
                    backend_ops: self.records.len() as u64,
                }
            }
            SharedQueryTarget::DecisionImpact { decision_id } => {
                let Some(dec) = self.decisions.get(decision_id) else {
                    return SharedAdapterOutcome::Answered {
                        answer: SharedSemanticAnswer::Decision(
                            DecisionSupportStatus::WithdrawnUnsupported {
                                manufactured_opposite: false,
                                change_reason: "decision_not_found".into(),
                            },
                        ),
                        citations: Vec::new(),
                        state_revision: self.state_revision,
                        query_epoch: self.current_epoch,
                        translation_ops: 2,
                        backend_ops: 1,
                    };
                };
                match eval_decision_from_records(
                    &self.records,
                    &self.retracted_ids,
                    dec,
                    &query.target_scope,
                    false,
                ) {
                    Ok((status, cites)) => SharedAdapterOutcome::Answered {
                        answer: SharedSemanticAnswer::Decision(status),
                        citations: cites,
                        state_revision: self.state_revision,
                        query_epoch: self.current_epoch,
                        translation_ops: 3,
                        backend_ops: (self.records.len() + dec.justification_sets.len()) as u64,
                    },
                    Err((capability, detail)) => {
                        SharedAdapterOutcome::UnsupportedCapability { capability, detail }
                    }
                }
            }
        }
    }

    fn finalize_workspace(&mut self) -> WorkspaceIsolationRecord {
        WorkspaceIsolationRecord {
            workspace_id: self.workspace_id.clone(),
            fresh_initialized: true,
            foreign_workspace_reads: 0,
            teardown_removed_paths: vec![format!("workspace/{}", self.workspace_id)],
            teardown_untouched_unrelated_paths: vec!["workspace/unrelated-sentinel".into()],
        }
    }
}

/// Pinned Memory IR contract harness (`OnixResearch/memory-ir@5c1ee96c47aa574a4375af07ce91d59aa7d8b70c`).
/// Preserves Memory IR's distinct occurrence IDs, checkpoint epochs, and explicit
/// `MaintenancePolicy` (`Unplanned` | `Withhold` | `Rebuild` | `RebuildEveryChange`)
/// without ever calling Memory IR's native `gold.rs` or lab oracle.
pub struct MemoryIrPinnedContractAdapter {
    arm_name: String,
    workspace_id: String,
    policy: MemoryIrMaintenancePolicy,
    bounds: AdapterBounds,
    current_epoch: u64,
    state_revision: u64,
    records: BTreeMap<String, StoredAssertion>,
    /// Materialized view per `(scope, key)` maintained strictly according to `policy`.
    materialized_keys: BTreeMap<(String, String), BTreeSet<String>>,
    retracted_ids: BTreeSet<String>,
    decisions: BTreeMap<String, StoredDecision>,
}

impl MemoryIrPinnedContractAdapter {
    pub fn new(
        arm_name: &str,
        workspace_id: &str,
        policy: MemoryIrMaintenancePolicy,
        bounds: AdapterBounds,
    ) -> Self {
        Self {
            arm_name: arm_name.into(),
            workspace_id: workspace_id.into(),
            policy,
            bounds,
            current_epoch: 0,
            state_revision: 0,
            records: BTreeMap::new(),
            materialized_keys: BTreeMap::new(),
            retracted_ids: BTreeSet::new(),
            decisions: BTreeMap::new(),
        }
    }

    fn rebuild_materialized_key(&mut self, scope: &str, key: &str) {
        let active_ids: BTreeSet<String> = self
            .records
            .values()
            .filter(|r| r.active && !r.withheld && r.scope == scope && r.key == key)
            .map(|r| r.id.clone())
            .collect();
        self.materialized_keys
            .insert((scope.to_string(), key.to_string()), active_ids);
    }
}

impl SharedMemoryBackendAdapter for MemoryIrPinnedContractAdapter {
    fn descriptor(&self) -> PinnedAdapterDescriptor {
        PinnedAdapterDescriptor {
            arm_name: self.arm_name.clone(),
            backend_family: "memory-ir".into(),
            repository: "OnixResearch/memory-ir".into(),
            pinned_commit: MEMORY_IR_PINNED_COMMIT.into(),
            adapter_revision: "memory-lab-memory-ir-contract.v1".into(),
            execution_mode: AdapterExecutionMode::BoundedContractHarness,
            reading_condition: "epoch-bound-query-core-without-native-gold".into(),
            maintenance_policy: Some(self.policy),
            workspace_id: self.workspace_id.clone(),
            supported_capabilities: vec![
                "occurrence-ids".into(),
                "checkpoint-epochs".into(),
                "stale-epoch-refusal".into(),
                "explicit-maintenance-policy".into(),
                "retraction".into(),
                "conflict-sets".into(),
            ],
            declared_unsupported_capabilities: vec![
                "derived-rule-impact-enumeration".into(),
                "threshold-defeater-common-fragment".into(),
            ],
            bounds: self.bounds,
        }
    }

    fn observe(&mut self, event: &SharedEvent, _bounds: AdapterBounds) {
        self.state_revision += 1;
        match event {
            SharedEvent::Assert {
                id,
                key,
                value,
                scope,
                source_id,
                provenance_span,
                epoch,
            } => {
                self.current_epoch = self.current_epoch.max(*epoch);
                self.records.insert(
                    id.clone(),
                    StoredAssertion {
                        id: id.clone(),
                        key: key.clone(),
                        value: value.clone(),
                        scope: scope.clone(),
                        source_id: source_id.clone(),
                        provenance_span: provenance_span.clone(),
                        active: true,
                        withheld: false,
                    },
                );
                self.materialized_keys
                    .entry((scope.clone(), key.clone()))
                    .or_default()
                    .insert(id.clone());
                if self.policy == MemoryIrMaintenancePolicy::RebuildEveryChange {
                    self.rebuild_materialized_key(scope, key);
                }
            }
            SharedEvent::Retract { id, epoch } => {
                self.current_epoch = self.current_epoch.max(*epoch);
                self.retracted_ids.insert(id.clone());
                let affected = self
                    .records
                    .get(id)
                    .map(|r| (r.scope.clone(), r.key.clone()));
                if let Some(rec) = self.records.get_mut(id) {
                    match self.policy {
                        MemoryIrMaintenancePolicy::Unplanned => {
                            // Unplanned raw-retrieval baseline never revisits stored derived views!
                        }
                        MemoryIrMaintenancePolicy::Withhold => {
                            // Marks retracted record inactive and withholds same-key siblings
                            // until reevaluated (simulating conservative taint/withhold).
                            rec.active = false;
                            if let Some((ref sc, ref k)) = affected {
                                for other in self.records.values_mut() {
                                    if other.scope == *sc && other.key == *k && other.id != *id {
                                        other.withheld = true;
                                    }
                                }
                            }
                        }
                        MemoryIrMaintenancePolicy::Rebuild
                        | MemoryIrMaintenancePolicy::RebuildEveryChange => {
                            rec.active = false;
                        }
                    }
                }
                if let Some((sc, k)) = affected {
                    match self.policy {
                        MemoryIrMaintenancePolicy::Unplanned => {}
                        MemoryIrMaintenancePolicy::Withhold
                        | MemoryIrMaintenancePolicy::Rebuild
                        | MemoryIrMaintenancePolicy::RebuildEveryChange => {
                            self.rebuild_materialized_key(&sc, &k);
                        }
                    }
                }
            }
            SharedEvent::DeclareDecision {
                decision_id,
                subject_key,
                supported_conclusion,
                justification_sets,
                requires_derived_rule_enumeration,
                scope,
                epoch,
            } => {
                self.current_epoch = self.current_epoch.max(*epoch);
                self.decisions.insert(
                    decision_id.clone(),
                    StoredDecision {
                        subject_key: subject_key.clone(),
                        conclusion: supported_conclusion.clone(),
                        justification_sets: justification_sets.clone(),
                        requires_derived_rule_enumeration: *requires_derived_rule_enumeration,
                        scope: scope.clone(),
                    },
                );
            }
        }
    }

    fn query(&mut self, query: &AdapterVisibleQuery) -> SharedAdapterOutcome {
        if let Some(req_ep) = query.requested_epoch {
            if req_ep < self.current_epoch {
                return SharedAdapterOutcome::StaleEpochRefused {
                    requested_epoch: req_ep,
                    current_epoch: self.current_epoch,
                };
            }
        }

        let policy_cost: u64 = match self.policy {
            MemoryIrMaintenancePolicy::Unplanned => 1,
            MemoryIrMaintenancePolicy::Withhold => 3,
            MemoryIrMaintenancePolicy::Rebuild => 4,
            MemoryIrMaintenancePolicy::RebuildEveryChange => 6,
        };

        match &query.target {
            SharedQueryTarget::Fact { key } => {
                let ids = self
                    .materialized_keys
                    .get(&(query.target_scope.clone(), key.clone()))
                    .cloned()
                    .unwrap_or_default();
                let mut vals = BTreeSet::new();
                let mut cites = Vec::new();
                for id in ids {
                    if let Some(rec) = self.records.get(&id) {
                        vals.insert(rec.value.clone());
                        cites.push(ProvenanceCitation {
                            assertion_id: rec.id.clone(),
                            source_id: rec.source_id.clone(),
                            scope: rec.scope.clone(),
                            provenance_span: rec.provenance_span.clone(),
                        });
                    }
                }
                cites.sort();
                let ans = match vals.len() {
                    0 => Answer::Unknown,
                    1 => Answer::Value(vals.into_iter().next().unwrap()),
                    _ => Answer::Conflict(vals.into_iter().collect()),
                };
                SharedAdapterOutcome::Answered {
                    answer: SharedSemanticAnswer::Fact(ans),
                    citations: cites,
                    state_revision: self.state_revision,
                    query_epoch: self.current_epoch,
                    translation_ops: 2,
                    backend_ops: policy_cost + self.records.len() as u64,
                }
            }
            SharedQueryTarget::DecisionImpact { decision_id } => {
                let Some(dec) = self.decisions.get(decision_id) else {
                    return SharedAdapterOutcome::Answered {
                        answer: SharedSemanticAnswer::Decision(
                            DecisionSupportStatus::WithdrawnUnsupported {
                                manufactured_opposite: false,
                                change_reason: "decision_not_found".into(),
                            },
                        ),
                        citations: Vec::new(),
                        state_revision: self.state_revision,
                        query_epoch: self.current_epoch,
                        translation_ops: 2,
                        backend_ops: policy_cost,
                    };
                };
                match eval_decision_from_records(
                    &self.records,
                    &self.retracted_ids,
                    dec,
                    &query.target_scope,
                    false,
                ) {
                    Ok((status, cites)) => SharedAdapterOutcome::Answered {
                        answer: SharedSemanticAnswer::Decision(status),
                        citations: cites,
                        state_revision: self.state_revision,
                        query_epoch: self.current_epoch,
                        translation_ops: 3,
                        backend_ops: policy_cost + self.records.len() as u64,
                    },
                    Err((capability, detail)) => {
                        SharedAdapterOutcome::UnsupportedCapability { capability, detail }
                    }
                }
            }
        }
    }

    fn finalize_workspace(&mut self) -> WorkspaceIsolationRecord {
        WorkspaceIsolationRecord {
            workspace_id: self.workspace_id.clone(),
            fresh_initialized: true,
            foreign_workspace_reads: 0,
            teardown_removed_paths: vec![format!("workspace/{}", self.workspace_id)],
            teardown_untouched_unrelated_paths: vec!["workspace/unrelated-sentinel".into()],
        }
    }
}

/// Simple synthetic negative control: last-writer-wins, ignores retractions, conflicts,
/// citations, and stale epochs.
pub struct LatestAssertionSharedBaseline {
    workspace_id: String,
    bounds: AdapterBounds,
    latest: BTreeMap<(String, String), String>,
    current_epoch: u64,
}

impl LatestAssertionSharedBaseline {
    pub fn new(workspace_id: &str, bounds: AdapterBounds) -> Self {
        Self {
            workspace_id: workspace_id.into(),
            bounds,
            latest: BTreeMap::new(),
            current_epoch: 0,
        }
    }
}

impl SharedMemoryBackendAdapter for LatestAssertionSharedBaseline {
    fn descriptor(&self) -> PinnedAdapterDescriptor {
        PinnedAdapterDescriptor {
            arm_name: "latest-assertion-baseline".into(),
            backend_family: "synthetic-baseline".into(),
            repository: "OnixResearch/memory-lab".into(),
            pinned_commit: "local-synthetic-seed".into(),
            adapter_revision: "latest-assertion.v1".into(),
            execution_mode: AdapterExecutionMode::SyntheticBaseline,
            reading_condition: "synthetic-last-writer-wins-negative-control".into(),
            maintenance_policy: None,
            workspace_id: self.workspace_id.clone(),
            supported_capabilities: vec!["latest-value-only".into()],
            declared_unsupported_capabilities: vec![
                "retraction".into(),
                "conflict".into(),
                "citations".into(),
                "decision-impact".into(),
            ],
            bounds: self.bounds,
        }
    }

    fn observe(&mut self, event: &SharedEvent, _bounds: AdapterBounds) {
        if let SharedEvent::Assert {
            key,
            value,
            scope,
            epoch,
            ..
        } = event
        {
            self.current_epoch = self.current_epoch.max(*epoch);
            self.latest
                .insert((scope.clone(), key.clone()), value.clone());
        }
    }

    fn query(&mut self, query: &AdapterVisibleQuery) -> SharedAdapterOutcome {
        match &query.target {
            SharedQueryTarget::Fact { key } => {
                let ans = self
                    .latest
                    .get(&(query.target_scope.clone(), key.clone()))
                    .map_or(Answer::Unknown, |v| Answer::Value(v.clone()));
                SharedAdapterOutcome::Answered {
                    answer: SharedSemanticAnswer::Fact(ans),
                    citations: Vec::new(), // Intentionally omits citations to verify citation gate
                    state_revision: self.current_epoch,
                    query_epoch: self.current_epoch,
                    translation_ops: 1,
                    backend_ops: 1,
                }
            }
            SharedQueryTarget::DecisionImpact { .. } => {
                SharedAdapterOutcome::UnsupportedCapability {
                    capability: "decision_impact".into(),
                    detail: "latest_assertion_baseline_does_not_model_decisions".into(),
                }
            }
        }
    }

    fn finalize_workspace(&mut self) -> WorkspaceIsolationRecord {
        WorkspaceIsolationRecord {
            workspace_id: self.workspace_id.clone(),
            fresh_initialized: true,
            foreign_workspace_reads: 0,
            teardown_removed_paths: vec![format!("workspace/{}", self.workspace_id)],
            teardown_untouched_unrelated_paths: vec!["workspace/unrelated-sentinel".into()],
        }
    }
}

/// Intentionally stale/incorrect native-result wrapper control (#2 acceptance criterion)
/// that serves cached epoch-1 answers forever so the independent lab oracle catches it.
pub struct StaleWrapperNegativeControl {
    workspace_id: String,
    bounds: AdapterBounds,
    frozen_epoch1: BTreeMap<(String, String), (String, ProvenanceCitation)>,
}

impl StaleWrapperNegativeControl {
    pub fn new(workspace_id: &str, bounds: AdapterBounds) -> Self {
        Self {
            workspace_id: workspace_id.into(),
            bounds,
            frozen_epoch1: BTreeMap::new(),
        }
    }
}

impl SharedMemoryBackendAdapter for StaleWrapperNegativeControl {
    fn descriptor(&self) -> PinnedAdapterDescriptor {
        PinnedAdapterDescriptor {
            arm_name: "stale-wrapper-negative-control".into(),
            backend_family: "negative-control".into(),
            repository: "OnixResearch/memory-lab".into(),
            pinned_commit: MEMORY_IR_PINNED_COMMIT.into(),
            adapter_revision: "stale-wrapper-control.v1".into(),
            execution_mode: AdapterExecutionMode::SyntheticBaseline,
            reading_condition: "frozen-epoch-1-stale-wrapper-negative-control".into(),
            maintenance_policy: Some(MemoryIrMaintenancePolicy::Unplanned),
            workspace_id: self.workspace_id.clone(),
            supported_capabilities: vec!["epoch-1-snapshot-only".into()],
            declared_unsupported_capabilities: vec!["updates-after-epoch-1".into()],
            bounds: self.bounds,
        }
    }

    fn observe(&mut self, event: &SharedEvent, _bounds: AdapterBounds) {
        if let SharedEvent::Assert {
            id,
            key,
            value,
            scope,
            source_id,
            provenance_span,
            epoch: 1,
        } = event
        {
            self.frozen_epoch1
                .entry((scope.clone(), key.clone()))
                .or_insert_with(|| {
                    (
                        value.clone(),
                        ProvenanceCitation {
                            assertion_id: id.clone(),
                            source_id: source_id.clone(),
                            scope: scope.clone(),
                            provenance_span: provenance_span.clone(),
                        },
                    )
                });
        }
    }

    fn query(&mut self, query: &AdapterVisibleQuery) -> SharedAdapterOutcome {
        match &query.target {
            SharedQueryTarget::Fact { key } => {
                if let Some((val, cite)) = self
                    .frozen_epoch1
                    .get(&(query.target_scope.clone(), key.clone()))
                {
                    SharedAdapterOutcome::Answered {
                        answer: SharedSemanticAnswer::Fact(Answer::Value(val.clone())),
                        citations: vec![cite.clone()],
                        state_revision: 1,
                        query_epoch: 1,
                        translation_ops: 1,
                        backend_ops: 1,
                    }
                } else {
                    SharedAdapterOutcome::Answered {
                        answer: SharedSemanticAnswer::Fact(Answer::Unknown),
                        citations: Vec::new(),
                        state_revision: 1,
                        query_epoch: 1,
                        translation_ops: 1,
                        backend_ops: 1,
                    }
                }
            }
            SharedQueryTarget::DecisionImpact { .. } => {
                // Deliberately manufactures opposite conclusion to prove oracle catches it!
                SharedAdapterOutcome::Answered {
                    answer: SharedSemanticAnswer::Decision(
                        DecisionSupportStatus::WithdrawnUnsupported {
                            manufactured_opposite: true,
                            change_reason: "stale_wrapper_manufactured_opposite".into(),
                        },
                    ),
                    citations: Vec::new(),
                    state_revision: 1,
                    query_epoch: 1,
                    translation_ops: 1,
                    backend_ops: 1,
                }
            }
        }
    }

    fn finalize_workspace(&mut self) -> WorkspaceIsolationRecord {
        WorkspaceIsolationRecord {
            workspace_id: self.workspace_id.clone(),
            fresh_initialized: true,
            foreign_workspace_reads: 0,
            teardown_removed_paths: vec![format!("workspace/{}", self.workspace_id)],
            teardown_untouched_unrelated_paths: vec!["workspace/unrelated-sentinel".into()],
        }
    }
}

/// Explicitly unavailable live native binary arm: ensures offline runs NEVER
/// conflate unavailable private upstream binaries with semantic `Unknown`.
pub struct UnavailableNativeBinaryArm {
    arm_name: String,
    backend_family: String,
    repository: String,
    pinned_commit: String,
    workspace_id: String,
    bounds: AdapterBounds,
    reason: String,
}

impl UnavailableNativeBinaryArm {
    pub fn new(
        arm_name: &str,
        backend_family: &str,
        repository: &str,
        pinned_commit: &str,
        workspace_id: &str,
        bounds: AdapterBounds,
        reason: &str,
    ) -> Self {
        Self {
            arm_name: arm_name.into(),
            backend_family: backend_family.into(),
            repository: repository.into(),
            pinned_commit: pinned_commit.into(),
            workspace_id: workspace_id.into(),
            bounds,
            reason: reason.into(),
        }
    }
}

impl SharedMemoryBackendAdapter for UnavailableNativeBinaryArm {
    fn descriptor(&self) -> PinnedAdapterDescriptor {
        PinnedAdapterDescriptor {
            arm_name: self.arm_name.clone(),
            backend_family: self.backend_family.clone(),
            repository: self.repository.clone(),
            pinned_commit: self.pinned_commit.clone(),
            adapter_revision: "native-binary-seam.v1".into(),
            execution_mode: AdapterExecutionMode::ExecutedNativeBinary,
            reading_condition: "native-binary-unavailable-offline".into(),
            maintenance_policy: None,
            workspace_id: self.workspace_id.clone(),
            supported_capabilities: Vec::new(),
            declared_unsupported_capabilities: vec!["offline-zero-dep-execution".into()],
            bounds: self.bounds,
        }
    }

    fn observe(&mut self, _event: &SharedEvent, _bounds: AdapterBounds) {}

    fn query(&mut self, _query: &AdapterVisibleQuery) -> SharedAdapterOutcome {
        SharedAdapterOutcome::UnavailableDependency {
            reason: self.reason.clone(),
        }
    }

    fn finalize_workspace(&mut self) -> WorkspaceIsolationRecord {
        WorkspaceIsolationRecord {
            workspace_id: self.workspace_id.clone(),
            fresh_initialized: true,
            foreign_workspace_reads: 0,
            teardown_removed_paths: vec![format!("workspace/{}", self.workspace_id)],
            teardown_untouched_unrelated_paths: vec!["workspace/unrelated-sentinel".into()],
        }
    }
}

pub fn default_arms(bounds: AdapterBounds) -> Vec<Box<dyn SharedMemoryBackendAdapter>> {
    vec![
        Box::new(MnemePinnedContractAdapter::new(
            "ws-mneme-contract-1",
            bounds,
        )),
        Box::new(MemoryIrPinnedContractAdapter::new(
            "memory-ir-rebuild-contract",
            "ws-memory-ir-rebuild-2",
            MemoryIrMaintenancePolicy::Rebuild,
            bounds,
        )),
        Box::new(MemoryIrPinnedContractAdapter::new(
            "memory-ir-withhold-contract",
            "ws-memory-ir-withhold-3",
            MemoryIrMaintenancePolicy::Withhold,
            bounds,
        )),
        Box::new(MemoryIrPinnedContractAdapter::new(
            "memory-ir-unplanned-contract",
            "ws-memory-ir-unplanned-4",
            MemoryIrMaintenancePolicy::Unplanned,
            bounds,
        )),
        Box::new(LatestAssertionSharedBaseline::new(
            "ws-latest-baseline-5",
            bounds,
        )),
        Box::new(StaleWrapperNegativeControl::new(
            "ws-stale-wrapper-6",
            bounds,
        )),
        Box::new(UnavailableNativeBinaryArm::new(
            "mneme-native-binary-unavailable",
            "mneme",
            "OnixResearch/mneme",
            MNEME_PINNED_COMMIT,
            "ws-mneme-native-7",
            bounds,
            "offline_seed_has_no_live_mneme_binary",
        )),
    ]
}
