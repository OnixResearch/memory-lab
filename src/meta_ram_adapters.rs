//! Factorized 2x2 Meta RAM contract arms (base, discovered-harness-only,
//! distilled-model-only, combined), synthetic controls, and explicitly
//! unavailable live distilled-weights runtime arm (#14).

use std::collections::{BTreeMap, BTreeSet};

use crate::graphiti_adapter::ExternalExecutionMode;
use crate::meta_ram::{
    RamAdapter, RamConditionDescriptor, RamEvent, RamOutcome, RamPhaseCosts, RamVisibleQuery,
    META_RAM_REPO_REFERENCE, META_RAM_RSI_PAIRING,
};
use crate::Answer;

/// Unoptimized harness + base reader: overwrites by key, ignores retractions,
/// and drops conflict sets.
struct UnoptimizedHarnessArm {
    descriptor: RamConditionDescriptor,
    /// When `weights_distilled == true` without the optimized harness, the
    /// distilled policy learns retraction-to-unknown and simple corrections from
    /// dev/selection trajectories, but still lacks external conflict-set
    /// verification on unseen simultaneous conflicts (choosing newest value).
    distilled_retraction_heuristic: bool,
    active_by_key: BTreeMap<String, Vec<(String, String)>>,
    retracted_ids: BTreeSet<String>,
}

impl UnoptimizedHarnessArm {
    fn new(descriptor: RamConditionDescriptor, distilled_retraction_heuristic: bool) -> Self {
        Self {
            descriptor,
            distilled_retraction_heuristic,
            active_by_key: BTreeMap::new(),
            retracted_ids: BTreeSet::new(),
        }
    }
}

impl RamAdapter for UnoptimizedHarnessArm {
    fn descriptor(&self) -> RamConditionDescriptor {
        self.descriptor.clone()
    }

    fn reset_episode(&mut self) {
        self.active_by_key.clear();
        self.retracted_ids.clear();
    }

    fn observe(&mut self, event: &RamEvent) -> RamPhaseCosts {
        match event {
            RamEvent::Assert {
                assertion_id,
                key,
                value,
                ..
            } => {
                self.active_by_key
                    .entry(key.clone())
                    .or_default()
                    .push((assertion_id.clone(), value.clone()));
            }
            RamEvent::Retract { assertion_id, .. } => {
                if self.distilled_retraction_heuristic {
                    self.retracted_ids.insert(assertion_id.clone());
                }
            }
        }
        RamPhaseCosts {
            demonstration_retrieval_ops: 1,
            ..RamPhaseCosts::default()
        }
    }

    fn query(&mut self, query: &RamVisibleQuery) -> RamOutcome {
        let entries = self
            .active_by_key
            .get(&query.key)
            .cloned()
            .unwrap_or_default();
        let surviving: Vec<(String, String)> = entries
            .into_iter()
            .filter(|(aid, _)| !self.retracted_ids.contains(aid))
            .collect();

        let (answer, cited) = match surviving.last() {
            Some((aid, val)) => (Answer::Value(val.clone()), vec![aid.clone()]),
            None => (Answer::Unknown, Vec::new()),
        };

        RamOutcome::Answered {
            answer,
            cited_assertion_ids: cited,
            phase_costs: RamPhaseCosts {
                demonstration_retrieval_ops: 1,
                reader_inference_ops: 1,
                ..RamPhaseCosts::default()
            },
        }
    }
}

/// Discovered optimized harness (retraction-aware active-set + conflict-preservation
/// skill), runnable with either the base reader (harness-only) or distilled model (combined).
struct DiscoveredHarnessArm {
    descriptor: RamConditionDescriptor,
    active: BTreeMap<String, (String, String)>,
}

impl DiscoveredHarnessArm {
    fn new(descriptor: RamConditionDescriptor) -> Self {
        Self {
            descriptor,
            active: BTreeMap::new(),
        }
    }
}

impl RamAdapter for DiscoveredHarnessArm {
    fn descriptor(&self) -> RamConditionDescriptor {
        self.descriptor.clone()
    }

    fn reset_episode(&mut self) {
        self.active.clear();
    }

    fn observe(&mut self, event: &RamEvent) -> RamPhaseCosts {
        match event {
            RamEvent::Assert {
                assertion_id,
                key,
                value,
                ..
            } => {
                self.active
                    .insert(assertion_id.clone(), (key.clone(), value.clone()));
            }
            RamEvent::Retract { assertion_id, .. } => {
                self.active.remove(assertion_id);
            }
        }
        RamPhaseCosts {
            demonstration_retrieval_ops: 2,
            ..RamPhaseCosts::default()
        }
    }

    fn query(&mut self, query: &RamVisibleQuery) -> RamOutcome {
        let mut cited = Vec::new();
        let mut values = BTreeSet::new();
        for (aid, (k, v)) in &self.active {
            if k == &query.key {
                cited.push(aid.clone());
                values.insert(v.clone());
            }
        }
        let vals: Vec<String> = values.into_iter().collect();
        let answer = match vals.len() {
            0 => Answer::Unknown,
            1 => Answer::Value(vals[0].clone()),
            _ => Answer::Conflict(vals),
        };
        RamOutcome::Answered {
            answer,
            cited_assertion_ids: cited,
            phase_costs: RamPhaseCosts {
                demonstration_retrieval_ops: 2,
                reader_inference_ops: 1,
                ..RamPhaseCosts::default()
            },
        }
    }
}

struct UnavailableLiveRamArm {
    descriptor: RamConditionDescriptor,
}

impl RamAdapter for UnavailableLiveRamArm {
    fn descriptor(&self) -> RamConditionDescriptor {
        self.descriptor.clone()
    }

    fn reset_episode(&mut self) {}

    fn observe(&mut self, _event: &RamEvent) -> RamPhaseCosts {
        RamPhaseCosts::default()
    }

    fn query(&mut self, _query: &RamVisibleQuery) -> RamOutcome {
        RamOutcome::Unavailable {
            reason: "live facebookresearch/RAM distilled checkpoint and RSI Lab (#104) training harness are not provisioned in the offline zero-dependency harness".into(),
            phase_costs: RamPhaseCosts::default(),
        }
    }
}

pub fn default_arms() -> Vec<Box<dyn RamAdapter>> {
    vec![
        Box::new(UnoptimizedHarnessArm::new(
            RamConditionDescriptor {
                arm_name: "base-model-unoptimized-harness".into(),
                execution_mode: ExternalExecutionMode::BoundedContractHarness,
                harness_optimized: false,
                weights_distilled: false,
                upstream_repo: META_RAM_REPO_REFERENCE.into(),
                upstream_pin_status: "unpinned_upstream_proposal_reference".into(),
                rsi_lab_pairing: META_RAM_RSI_PAIRING.into(),
                discovered_skill_id: None,
                distilled_checkpoint_id: None,
                upfront_phase_costs: RamPhaseCosts::default(),
            },
            false,
        )),
        Box::new(DiscoveredHarnessArm::new(RamConditionDescriptor {
            arm_name: "ram-discovered-harness-base-reader".into(),
            execution_mode: ExternalExecutionMode::BoundedContractHarness,
            harness_optimized: true,
            weights_distilled: false,
            upstream_repo: META_RAM_REPO_REFERENCE.into(),
            upstream_pin_status: "unpinned_upstream_proposal_reference".into(),
            rsi_lab_pairing: META_RAM_RSI_PAIRING.into(),
            discovered_skill_id: Some("ram-skill-retraction-conflict-audit-v1".into()),
            distilled_checkpoint_id: None,
            upfront_phase_costs: RamPhaseCosts {
                discovery_search_ops: 48,
                failed_candidate_harness_ops: 19,
                distillation_training_ops: 0,
                demonstration_retrieval_ops: 0,
                reader_inference_ops: 0,
            },
        })),
        Box::new(UnoptimizedHarnessArm::new(
            RamConditionDescriptor {
                arm_name: "ram-distilled-model-unoptimized-harness".into(),
                execution_mode: ExternalExecutionMode::BoundedContractHarness,
                harness_optimized: false,
                weights_distilled: true,
                upstream_repo: META_RAM_REPO_REFERENCE.into(),
                upstream_pin_status: "unpinned_upstream_proposal_reference".into(),
                rsi_lab_pairing: META_RAM_RSI_PAIRING.into(),
                discovered_skill_id: None,
                distilled_checkpoint_id: Some("contract-distilled-policy-v1".into()),
                upfront_phase_costs: RamPhaseCosts {
                    discovery_search_ops: 48,
                    failed_candidate_harness_ops: 19,
                    distillation_training_ops: 120,
                    demonstration_retrieval_ops: 0,
                    reader_inference_ops: 0,
                },
            },
            true,
        )),
        Box::new(DiscoveredHarnessArm::new(RamConditionDescriptor {
            arm_name: "ram-combined-harness-plus-distilled-contract".into(),
            execution_mode: ExternalExecutionMode::BoundedContractHarness,
            harness_optimized: true,
            weights_distilled: true,
            upstream_repo: META_RAM_REPO_REFERENCE.into(),
            upstream_pin_status: "unpinned_upstream_proposal_reference".into(),
            rsi_lab_pairing: META_RAM_RSI_PAIRING.into(),
            discovered_skill_id: Some("ram-skill-retraction-conflict-audit-v1".into()),
            distilled_checkpoint_id: Some("contract-distilled-policy-v1".into()),
            upfront_phase_costs: RamPhaseCosts {
                discovery_search_ops: 48,
                failed_candidate_harness_ops: 19,
                distillation_training_ops: 120,
                demonstration_retrieval_ops: 0,
                reader_inference_ops: 0,
            },
        })),
        Box::new(DiscoveredHarnessArm::new(RamConditionDescriptor {
            arm_name: "active-records-synthetic".into(),
            execution_mode: ExternalExecutionMode::SyntheticBaseline,
            harness_optimized: false,
            weights_distilled: false,
            upstream_repo: "OnixResearch/memory-lab".into(),
            upstream_pin_status: "local_synthetic_baseline".into(),
            rsi_lab_pairing: "n/a".into(),
            discovered_skill_id: None,
            distilled_checkpoint_id: None,
            upfront_phase_costs: RamPhaseCosts::default(),
        })),
        Box::new(UnoptimizedHarnessArm::new(
            RamConditionDescriptor {
                arm_name: "latest-assertion-synthetic".into(),
                execution_mode: ExternalExecutionMode::SyntheticBaseline,
                harness_optimized: false,
                weights_distilled: false,
                upstream_repo: "OnixResearch/memory-lab".into(),
                upstream_pin_status: "local_synthetic_baseline".into(),
                rsi_lab_pairing: "n/a".into(),
                discovered_skill_id: None,
                distilled_checkpoint_id: None,
                upfront_phase_costs: RamPhaseCosts::default(),
            },
            false,
        )),
        Box::new(UnavailableLiveRamArm {
            descriptor: RamConditionDescriptor {
                arm_name: "ram-live-distilled-weights-unavailable".into(),
                execution_mode: ExternalExecutionMode::UnavailableExternalRuntime,
                harness_optimized: true,
                weights_distilled: true,
                upstream_repo: META_RAM_REPO_REFERENCE.into(),
                upstream_pin_status: "unpinned_upstream_proposal_reference".into(),
                rsi_lab_pairing: META_RAM_RSI_PAIRING.into(),
                discovered_skill_id: Some("upstream-ram-live".into()),
                distilled_checkpoint_id: Some("unprovisioned-live-weights".into()),
                upfront_phase_costs: RamPhaseCosts::default(),
            },
        }),
    ]
}
