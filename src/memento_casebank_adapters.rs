//! Pinned Memento non-parametric case-bank contract arm, deferred parametric
//! Q-function arm, synthetic controls, and unavailable live Python arm (#13).

use std::collections::{BTreeMap, BTreeSet};

use crate::graphiti_adapter::{CapabilityLevel, ExternalExecutionMode};
use crate::memento_casebank::{
    CaseBankEvent, MementoAdapter, MementoCapabilityMatrix, MementoConditionDescriptor,
    MementoOutcome, MementoStageCosts, MementoVisibleQuery, RetrievedCaseHit,
    MEMENTO_PINNED_COMMIT, MEMENTO_UPSTREAM_SURFACE,
};
use crate::Answer;

#[derive(Clone, Debug)]
struct StoredCase {
    case_id: String,
    assertion_id: String,
    key: String,
    value: String,
    tokens: BTreeSet<String>,
    reward_milli: i32,
}

fn jaccard_milli(a: &BTreeSet<String>, b: &[String]) -> u32 {
    let b_set: BTreeSet<&str> = b.iter().map(String::as_str).collect();
    let inter = a.iter().filter(|t| b_set.contains(t.as_str())).count();
    let union = a.len() + b_set.len() - inter;
    if union == 0 {
        0
    } else {
        ((inter * 1000) / union) as u32
    }
}

/// Faithful non-parametric Memento case-bank contract (`memory/np_memory.py#L65`).
/// Append-only similarity bank: intentionally does NOT manufacture case retraction
/// or temporal-query support that upstream `np_memory.py` lacks.
struct MementoNonParametricArm {
    descriptor: MementoConditionDescriptor,
    cases: Vec<StoredCase>,
}

impl MementoNonParametricArm {
    fn new(descriptor: MementoConditionDescriptor) -> Self {
        Self {
            descriptor,
            cases: Vec::new(),
        }
    }
}

impl MementoAdapter for MementoNonParametricArm {
    fn descriptor(&self) -> MementoConditionDescriptor {
        self.descriptor.clone()
    }

    fn observe(&mut self, event: &CaseBankEvent) -> MementoStageCosts {
        match event {
            CaseBankEvent::WriteCase {
                case_id,
                assertion_id,
                key,
                value,
                state_tokens,
                reward_milli,
                ..
            } => {
                self.cases.push(StoredCase {
                    case_id: case_id.clone(),
                    assertion_id: assertion_id.clone(),
                    key: key.clone(),
                    value: value.clone(),
                    tokens: state_tokens.iter().cloned().collect(),
                    reward_milli: *reward_milli,
                });
                MementoStageCosts {
                    case_write_ops: 1,
                    embedding_encode_ops: 1,
                    ..MementoStageCosts::default()
                }
            }
            CaseBankEvent::RetractClaim { .. } => {
                // Append-only non-parametric case bank has no retraction/deletion operator;
                // do NOT manufacture retraction and attribute it to Memento.
                MementoStageCosts::default()
            }
        }
    }

    fn query(&mut self, query: &MementoVisibleQuery) -> MementoOutcome {
        if query.as_of_epoch.is_some() {
            return MementoOutcome::Unsupported {
                capability: "temporal_query".into(),
                detail: "Memento non-parametric case bank (memory/np_memory.py) does not implement temporal as-of queries.".into(),
                stage_costs: MementoStageCosts {
                    similarity_read_ops: 1,
                    ..MementoStageCosts::default()
                },
            };
        }

        let mut scored: Vec<(u32, i32, &StoredCase)> = self
            .cases
            .iter()
            .filter_map(|c| {
                let sim = jaccard_milli(&c.tokens, &query.query_tokens);
                if sim >= 250 {
                    Some((sim, c.reward_milli, c))
                } else {
                    None
                }
            })
            .collect();

        // Non-parametric top-k by similarity desc, then reward desc, then case_id asc.
        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.2.case_id.cmp(&b.2.case_id))
        });
        scored.truncate(self.descriptor.top_k);

        let hits: Vec<RetrievedCaseHit> = scored
            .iter()
            .map(|(sim, _, c)| RetrievedCaseHit {
                case_id: c.case_id.clone(),
                assertion_id: c.assertion_id.clone(),
                value: c.value.clone(),
                similarity_milli: *sim,
            })
            .collect();

        let distinct: BTreeSet<String> = hits
            .iter()
            .filter(|h| {
                self.cases
                    .iter()
                    .any(|c| c.case_id == h.case_id && c.key == query.key)
            })
            .map(|h| h.value.clone())
            .collect();
        let vals: Vec<String> = distinct.into_iter().collect();
        let answer = match vals.len() {
            0 => Answer::Unknown,
            1 => Answer::Value(vals[0].clone()),
            _ => Answer::Conflict(vals),
        };

        MementoOutcome::Answered {
            answer,
            retrieved_cases: hits,
            stage_costs: MementoStageCosts {
                embedding_encode_ops: 1,
                similarity_read_ops: self.cases.len().max(1) as u64,
                reader_ops: 1,
                ..MementoStageCosts::default()
            },
        }
    }
}

/// Explicitly deferred parametric Q-function retriever arm per #13 acceptance
/// ("Do not start from the parametric Q-function path until the non-parametric adapter is qualified").
struct DeferredParametricQArm {
    descriptor: MementoConditionDescriptor,
}

impl MementoAdapter for DeferredParametricQArm {
    fn descriptor(&self) -> MementoConditionDescriptor {
        self.descriptor.clone()
    }

    fn observe(&mut self, _event: &CaseBankEvent) -> MementoStageCosts {
        MementoStageCosts::default()
    }

    fn query(&mut self, _query: &MementoVisibleQuery) -> MementoOutcome {
        MementoOutcome::Unsupported {
            capability: "parametric_q_function_retrieval".into(),
            detail: "Deferred per issue #13 until the non-parametric Memento adapter is qualified; no Q-function training is performed.".into(),
            stage_costs: MementoStageCosts::default(),
        }
    }
}

/// Synthetic active-records control independently runnable alongside Memento.
struct ActiveRecordsControl {
    descriptor: MementoConditionDescriptor,
    history: Vec<(u64, CaseBankEvent)>,
}

impl MementoAdapter for ActiveRecordsControl {
    fn descriptor(&self) -> MementoConditionDescriptor {
        self.descriptor.clone()
    }

    fn observe(&mut self, event: &CaseBankEvent) -> MementoStageCosts {
        let ep = match event {
            CaseBankEvent::WriteCase { epoch, .. } | CaseBankEvent::RetractClaim { epoch, .. } => {
                *epoch
            }
        };
        self.history.push((ep, event.clone()));
        MementoStageCosts {
            case_write_ops: 1,
            ..MementoStageCosts::default()
        }
    }

    fn query(&mut self, query: &MementoVisibleQuery) -> MementoOutcome {
        let mut active: BTreeMap<String, (String, String, String)> = BTreeMap::new();
        for (ep, ev) in &self.history {
            if let Some(limit) = query.as_of_epoch {
                if *ep > limit {
                    continue;
                }
            }
            match ev {
                CaseBankEvent::WriteCase {
                    case_id,
                    assertion_id,
                    key,
                    value,
                    ..
                } if key == &query.key => {
                    active.insert(
                        assertion_id.clone(),
                        (case_id.clone(), key.clone(), value.clone()),
                    );
                }
                CaseBankEvent::WriteCase { .. } => {}
                CaseBankEvent::RetractClaim { assertion_id, .. } => {
                    active.remove(assertion_id);
                }
            }
        }
        let hits: Vec<RetrievedCaseHit> = active
            .iter()
            .map(|(aid, (cid, _, val))| RetrievedCaseHit {
                case_id: cid.clone(),
                assertion_id: aid.clone(),
                value: val.clone(),
                similarity_milli: 1000,
            })
            .collect();
        let vals: Vec<String> = active
            .values()
            .map(|(_, _, v)| v.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let answer = match vals.len() {
            0 => Answer::Unknown,
            1 => Answer::Value(vals[0].clone()),
            _ => Answer::Conflict(vals),
        };
        MementoOutcome::Answered {
            answer,
            retrieved_cases: hits,
            stage_costs: MementoStageCosts {
                similarity_read_ops: 1,
                reader_ops: 1,
                ..MementoStageCosts::default()
            },
        }
    }
}

/// Synthetic latest-assertion negative control.
struct LatestControl {
    descriptor: MementoConditionDescriptor,
    latest: BTreeMap<String, (String, String, String)>,
}

impl MementoAdapter for LatestControl {
    fn descriptor(&self) -> MementoConditionDescriptor {
        self.descriptor.clone()
    }

    fn observe(&mut self, event: &CaseBankEvent) -> MementoStageCosts {
        if let CaseBankEvent::WriteCase {
            case_id,
            assertion_id,
            key,
            value,
            ..
        } = event
        {
            self.latest.insert(
                key.clone(),
                (case_id.clone(), assertion_id.clone(), value.clone()),
            );
        }
        MementoStageCosts {
            case_write_ops: 1,
            ..MementoStageCosts::default()
        }
    }

    fn query(&mut self, query: &MementoVisibleQuery) -> MementoOutcome {
        let (answer, hits) = match self.latest.get(&query.key) {
            Some((cid, aid, val)) => (
                Answer::Value(val.clone()),
                vec![RetrievedCaseHit {
                    case_id: cid.clone(),
                    assertion_id: aid.clone(),
                    value: val.clone(),
                    similarity_milli: 1000,
                }],
            ),
            None => (Answer::Unknown, Vec::new()),
        };
        MementoOutcome::Answered {
            answer,
            retrieved_cases: hits,
            stage_costs: MementoStageCosts {
                similarity_read_ops: 1,
                reader_ops: 1,
                ..MementoStageCosts::default()
            },
        }
    }
}

struct UnavailableLiveMementoArm {
    descriptor: MementoConditionDescriptor,
}

impl MementoAdapter for UnavailableLiveMementoArm {
    fn descriptor(&self) -> MementoConditionDescriptor {
        self.descriptor.clone()
    }

    fn observe(&mut self, _event: &CaseBankEvent) -> MementoStageCosts {
        MementoStageCosts::default()
    }

    fn query(&mut self, _query: &MementoVisibleQuery) -> MementoOutcome {
        MementoOutcome::Unavailable {
            reason: "live Python Memento package and sentence-embedding model runtime are not provisioned in the offline zero-dependency harness".into(),
            stage_costs: MementoStageCosts::default(),
        }
    }
}

pub fn default_arms() -> Vec<Box<dyn MementoAdapter>> {
    let np_caps = MementoCapabilityMatrix {
        case_write: CapabilityLevel::Supported,
        similarity_read: CapabilityLevel::Supported,
        case_retraction_or_deletion: CapabilityLevel::Unsupported,
        conflict_old_case_vs_later_correction: CapabilityLevel::Unsupported,
        unaffected_fact_query: CapabilityLevel::Supported,
        temporal_query: CapabilityLevel::Unsupported,
        parametric_q_function_retrieval: CapabilityLevel::Unsupported,
    };
    let deferred_q_caps = MementoCapabilityMatrix {
        case_write: CapabilityLevel::Unsupported,
        similarity_read: CapabilityLevel::Unsupported,
        case_retraction_or_deletion: CapabilityLevel::Unsupported,
        conflict_old_case_vs_later_correction: CapabilityLevel::Unsupported,
        unaffected_fact_query: CapabilityLevel::Unsupported,
        temporal_query: CapabilityLevel::Unsupported,
        parametric_q_function_retrieval: CapabilityLevel::Unsupported,
    };
    let full_caps = MementoCapabilityMatrix {
        case_write: CapabilityLevel::Supported,
        similarity_read: CapabilityLevel::Supported,
        case_retraction_or_deletion: CapabilityLevel::Supported,
        conflict_old_case_vs_later_correction: CapabilityLevel::Supported,
        unaffected_fact_query: CapabilityLevel::Supported,
        temporal_query: CapabilityLevel::Supported,
        parametric_q_function_retrieval: CapabilityLevel::Unsupported,
    };
    let latest_caps = MementoCapabilityMatrix {
        case_write: CapabilityLevel::Supported,
        similarity_read: CapabilityLevel::PartiallySupported,
        case_retraction_or_deletion: CapabilityLevel::Unsupported,
        conflict_old_case_vs_later_correction: CapabilityLevel::Unsupported,
        unaffected_fact_query: CapabilityLevel::Supported,
        temporal_query: CapabilityLevel::Unsupported,
        parametric_q_function_retrieval: CapabilityLevel::Unsupported,
    };
    let unavail_caps = MementoCapabilityMatrix {
        case_write: CapabilityLevel::Unavailable,
        similarity_read: CapabilityLevel::Unavailable,
        case_retraction_or_deletion: CapabilityLevel::Unsupported,
        conflict_old_case_vs_later_correction: CapabilityLevel::Unsupported,
        unaffected_fact_query: CapabilityLevel::Unavailable,
        temporal_query: CapabilityLevel::Unsupported,
        parametric_q_function_retrieval: CapabilityLevel::Unsupported,
    };

    vec![
        Box::new(MementoNonParametricArm::new(MementoConditionDescriptor {
            arm_name: "memento-np-casebank-contract".into(),
            execution_mode: ExternalExecutionMode::BoundedContractHarness,
            opt_in_default_off: true,
            upstream_repo: "Agent-on-the-Fly/Memento".into(),
            pinned_commit: MEMENTO_PINNED_COMMIT.into(),
            inspected_surface: MEMENTO_UPSTREAM_SURFACE.into(),
            encoder_id: "deterministic-token-jaccard-contract-v1".into(),
            retrieval_policy: "non_parametric_similarity_top_k".into(),
            top_k: 2,
            adapter_revision: "memory-lab.memento-np.v1".into(),
            capabilities: np_caps,
        })),
        Box::new(DeferredParametricQArm {
            descriptor: MementoConditionDescriptor {
                arm_name: "memento-parametric-q-deferred".into(),
                execution_mode: ExternalExecutionMode::BoundedContractHarness,
                opt_in_default_off: true,
                upstream_repo: "Agent-on-the-Fly/Memento".into(),
                pinned_commit: MEMENTO_PINNED_COMMIT.into(),
                inspected_surface: "parametric_q_function_path (deferred)".into(),
                encoder_id: "none".into(),
                retrieval_policy: "parametric_q_function_deferred".into(),
                top_k: 2,
                adapter_revision: "memory-lab.memento-q-gate.v1".into(),
                capabilities: deferred_q_caps,
            },
        }),
        Box::new(ActiveRecordsControl {
            descriptor: MementoConditionDescriptor {
                arm_name: "active-records-synthetic".into(),
                execution_mode: ExternalExecutionMode::SyntheticBaseline,
                opt_in_default_off: false,
                upstream_repo: "OnixResearch/memory-lab".into(),
                pinned_commit: "local-synthetic".into(),
                inspected_surface: "src/adapters.rs".into(),
                encoder_id: "exact-key".into(),
                retrieval_policy: "active_records".into(),
                top_k: 8,
                adapter_revision: "memory-lab.synthetic.v1".into(),
                capabilities: full_caps,
            },
            history: Vec::new(),
        }),
        Box::new(LatestControl {
            descriptor: MementoConditionDescriptor {
                arm_name: "latest-assertion-synthetic".into(),
                execution_mode: ExternalExecutionMode::SyntheticBaseline,
                opt_in_default_off: false,
                upstream_repo: "OnixResearch/memory-lab".into(),
                pinned_commit: "local-synthetic".into(),
                inspected_surface: "src/adapters.rs".into(),
                encoder_id: "exact-key".into(),
                retrieval_policy: "latest_overwrite".into(),
                top_k: 1,
                adapter_revision: "memory-lab.synthetic.v1".into(),
                capabilities: latest_caps,
            },
            latest: BTreeMap::new(),
        }),
        Box::new(UnavailableLiveMementoArm {
            descriptor: MementoConditionDescriptor {
                arm_name: "memento-live-python-unavailable".into(),
                execution_mode: ExternalExecutionMode::UnavailableExternalRuntime,
                opt_in_default_off: true,
                upstream_repo: "Agent-on-the-Fly/Memento".into(),
                pinned_commit: MEMENTO_PINNED_COMMIT.into(),
                inspected_surface: MEMENTO_UPSTREAM_SURFACE.into(),
                encoder_id: "upstream-embedding-model-unprovisioned".into(),
                retrieval_policy: "non_parametric_cosine_top_k".into(),
                top_k: 2,
                adapter_revision: "memory-lab.memento-live-shell.v1".into(),
                capabilities: unavail_caps,
            },
        }),
    ]
}
