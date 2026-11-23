//! Memorilla learned-memory-token contract arms (static vs re-encode-on-change),
//! explicit-memory synthetic controls, and unavailable live `Memorilla-Qwen3-8B`
//! GPU runtime arm (#16).

use std::collections::{BTreeMap, BTreeSet};

use crate::graphiti_adapter::{CapabilityLevel, ExternalExecutionMode};
use crate::memorilla_adapter::{
    CorpusPrepSnapshot, MemorillaAdapter, MemorillaCapabilityMatrix, MemorillaConditionDescriptor,
    MemorillaOutcome, MemorillaStageCosts, MemorillaVisibleQuery, MEMORILLA_CHECKPOINT_REFERENCE,
    MEMORILLA_REPO_REFERENCE,
};
use crate::Answer;

/// Bounded contract harness modeling Memorilla's learned-memory-token bank:
/// - Encodes active documents into fixed-size latent token slots during Phase 1
///   (blind to downstream questions).
/// - Cannot cite exact assertion IDs natively without an external sidecar index
///   (`exact_span_provenance_citations = Unsupported`), and does not support
///   temporal as-of queries (`Unsupported`).
/// - Under `reencode_on_change = false`, retains the initial token bank across
///   later evidence mutations (zero re-encode cost, high staleness).
/// - Under `reencode_on_change = true`, re-encodes on each mutation checkpoint,
///   accounting full re-encode + failed-prep retry ops explicitly.
struct MemorillaTokenBankArm {
    descriptor: MemorillaConditionDescriptor,
    reencode_on_change: bool,
    encoded_once: bool,
    bank_epoch: u64,
    bank_digest: String,
    compressed_kv: BTreeMap<String, Vec<String>>,
}

impl MemorillaTokenBankArm {
    fn new(descriptor: MemorillaConditionDescriptor, reencode_on_change: bool) -> Self {
        Self {
            descriptor,
            reencode_on_change,
            encoded_once: false,
            bank_epoch: 0,
            bank_digest: String::new(),
            compressed_kv: BTreeMap::new(),
        }
    }
}

impl MemorillaAdapter for MemorillaTokenBankArm {
    fn descriptor(&self) -> MemorillaConditionDescriptor {
        self.descriptor.clone()
    }

    fn prepare_corpus(&mut self, snapshot: &CorpusPrepSnapshot) -> MemorillaStageCosts {
        let digest = snapshot.corpus_prep_digest_sha256();
        let doc_count = snapshot.active_docs.len().max(1) as u64;
        let encode_ops = doc_count * self.descriptor.memory_token_slots as u64;

        if !self.encoded_once {
            self.encoded_once = true;
            self.bank_epoch = snapshot.epoch;
            self.bank_digest = digest;
            self.rebuild_bank(snapshot);
            return MemorillaStageCosts {
                initial_corpus_prep_ops: encode_ops,
                reencode_passes: 1,
                ..MemorillaStageCosts::default()
            };
        }

        if self.reencode_on_change && self.bank_digest != digest {
            self.bank_epoch = snapshot.epoch;
            self.bank_digest = digest;
            self.rebuild_bank(snapshot);
            // Account for one bounded failed/retried compression pass when a
            // simultaneous conflict is present in the mutated corpus.
            let has_conflict = self.compressed_kv.values().any(|vals| vals.len() > 1);
            return MemorillaStageCosts {
                reencode_prep_ops: encode_ops,
                failed_prep_ops: if has_conflict { 8 } else { 0 },
                reencode_passes: 1,
                ..MemorillaStageCosts::default()
            };
        }

        MemorillaStageCosts::default()
    }

    fn query(&mut self, query: &MemorillaVisibleQuery) -> MemorillaOutcome {
        if query.as_of_epoch.is_some() {
            return MemorillaOutcome::Unsupported {
                capability: "temporal_bitemporal_query".into(),
                detail: "Fixed learned memory token banks compress a single active corpus state and do not support historical as-of replay.".into(),
                stage_costs: MemorillaStageCosts {
                    query_read_ops: 1,
                    ..MemorillaStageCosts::default()
                },
            };
        }

        let answer = match self.compressed_kv.get(&query.key) {
            None => Answer::Unknown,
            Some(vals) if vals.is_empty() => Answer::Unknown,
            Some(vals) if vals.len() == 1 => Answer::Value(vals[0].clone()),
            Some(vals) => Answer::Conflict(vals.clone()),
        };

        // Latent memory tokens do not preserve exact assertion-ID spans natively.
        MemorillaOutcome::Answered {
            answer,
            cited_assertion_ids: Vec::new(),
            bank_corpus_digest_sha256: self.bank_digest.clone(),
            bank_epoch: self.bank_epoch,
            stage_costs: MemorillaStageCosts {
                query_read_ops: 2,
                reader_inference_ops: 1,
                ..MemorillaStageCosts::default()
            },
        }
    }
}

impl MemorillaTokenBankArm {
    fn rebuild_bank(&mut self, snapshot: &CorpusPrepSnapshot) {
        let mut grouped: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (_, _, key, value) in &snapshot.active_docs {
            grouped
                .entry(key.clone())
                .or_default()
                .insert(value.clone());
        }
        self.compressed_kv = grouped
            .into_iter()
            .map(|(k, vals)| (k, vals.into_iter().collect()))
            .collect();
    }
}

/// Explicit-memory active-records control (zero corpus prep, exact citations,
/// full historical snapshot support).
struct ExplicitActiveControl {
    descriptor: MemorillaConditionDescriptor,
    snapshots_by_epoch: BTreeMap<u64, CorpusPrepSnapshot>,
    latest_epoch: u64,
}

impl ExplicitActiveControl {
    fn new(descriptor: MemorillaConditionDescriptor) -> Self {
        Self {
            descriptor,
            snapshots_by_epoch: BTreeMap::new(),
            latest_epoch: 0,
        }
    }
}

impl MemorillaAdapter for ExplicitActiveControl {
    fn descriptor(&self) -> MemorillaConditionDescriptor {
        self.descriptor.clone()
    }

    fn prepare_corpus(&mut self, snapshot: &CorpusPrepSnapshot) -> MemorillaStageCosts {
        self.latest_epoch = snapshot.epoch;
        self.snapshots_by_epoch
            .insert(snapshot.epoch, snapshot.clone());
        MemorillaStageCosts::default()
    }

    fn query(&mut self, query: &MemorillaVisibleQuery) -> MemorillaOutcome {
        let target_epoch = query.as_of_epoch.unwrap_or(self.latest_epoch);
        let snap = self.snapshots_by_epoch.get(&target_epoch);
        let (answer, cited, digest) = match snap {
            Some(s) => {
                let mut ids = Vec::new();
                let mut vals = BTreeSet::new();
                for (_, aid, k, v) in &s.active_docs {
                    if k == &query.key {
                        ids.push(aid.clone());
                        vals.insert(v.clone());
                    }
                }
                let list: Vec<String> = vals.into_iter().collect();
                let ans = match list.len() {
                    0 => Answer::Unknown,
                    1 => Answer::Value(list[0].clone()),
                    _ => Answer::Conflict(list),
                };
                (ans, ids, s.corpus_prep_digest_sha256())
            }
            None => (Answer::Unknown, Vec::new(), String::new()),
        };

        MemorillaOutcome::Answered {
            answer,
            cited_assertion_ids: cited,
            bank_corpus_digest_sha256: digest,
            bank_epoch: target_epoch,
            stage_costs: MemorillaStageCosts {
                query_read_ops: 6,
                reader_inference_ops: 1,
                ..MemorillaStageCosts::default()
            },
        }
    }
}

/// Synthetic latest-assertion negative control (ignores retractions and conflicts).
struct LatestOverwriteControl {
    descriptor: MemorillaConditionDescriptor,
    latest: BTreeMap<String, (String, String)>,
    epoch: u64,
    digest: String,
}

impl LatestOverwriteControl {
    fn new(descriptor: MemorillaConditionDescriptor) -> Self {
        Self {
            descriptor,
            latest: BTreeMap::new(),
            epoch: 0,
            digest: String::new(),
        }
    }
}

impl MemorillaAdapter for LatestOverwriteControl {
    fn descriptor(&self) -> MemorillaConditionDescriptor {
        self.descriptor.clone()
    }

    fn prepare_corpus(&mut self, snapshot: &CorpusPrepSnapshot) -> MemorillaStageCosts {
        self.epoch = snapshot.epoch;
        self.digest = snapshot.corpus_prep_digest_sha256();
        for (_, aid, k, v) in &snapshot.active_docs {
            self.latest.insert(k.clone(), (aid.clone(), v.clone()));
        }
        MemorillaStageCosts::default()
    }

    fn query(&mut self, query: &MemorillaVisibleQuery) -> MemorillaOutcome {
        let (answer, cited) = match self.latest.get(&query.key) {
            Some((aid, v)) => (Answer::Value(v.clone()), vec![aid.clone()]),
            None => (Answer::Unknown, Vec::new()),
        };
        MemorillaOutcome::Answered {
            answer,
            cited_assertion_ids: cited,
            bank_corpus_digest_sha256: self.digest.clone(),
            bank_epoch: self.epoch,
            stage_costs: MemorillaStageCosts {
                query_read_ops: 2,
                reader_inference_ops: 1,
                ..MemorillaStageCosts::default()
            },
        }
    }
}

struct UnavailableLiveMemorillaArm {
    descriptor: MemorillaConditionDescriptor,
}

impl MemorillaAdapter for UnavailableLiveMemorillaArm {
    fn descriptor(&self) -> MemorillaConditionDescriptor {
        self.descriptor.clone()
    }

    fn prepare_corpus(&mut self, _snapshot: &CorpusPrepSnapshot) -> MemorillaStageCosts {
        MemorillaStageCosts::default()
    }

    fn query(&mut self, _query: &MemorillaVisibleQuery) -> MemorillaOutcome {
        MemorillaOutcome::Unavailable {
            reason: "live Memorilla-Qwen3-8B checkpoint weights and GPU inference runtime are not provisioned in the offline zero-dependency harness".into(),
            stage_costs: MemorillaStageCosts::default(),
        }
    }
}

pub fn default_arms(memory_token_slots: usize) -> Vec<Box<dyn MemorillaAdapter>> {
    let static_caps = MemorillaCapabilityMatrix {
        corpus_token_encoding: CapabilityLevel::Supported,
        fixed_budget_query_read: CapabilityLevel::Supported,
        incremental_assertion_retraction: CapabilityLevel::Unsupported,
        simultaneous_conflict_preservation: CapabilityLevel::PartiallySupported,
        exact_span_provenance_citations: CapabilityLevel::Unsupported,
        temporal_bitemporal_query: CapabilityLevel::Unsupported,
    };
    let full_caps = MemorillaCapabilityMatrix {
        corpus_token_encoding: CapabilityLevel::Unsupported,
        fixed_budget_query_read: CapabilityLevel::Supported,
        incremental_assertion_retraction: CapabilityLevel::Supported,
        simultaneous_conflict_preservation: CapabilityLevel::Supported,
        exact_span_provenance_citations: CapabilityLevel::Supported,
        temporal_bitemporal_query: CapabilityLevel::Supported,
    };
    let latest_caps = MemorillaCapabilityMatrix {
        corpus_token_encoding: CapabilityLevel::Unsupported,
        fixed_budget_query_read: CapabilityLevel::Supported,
        incremental_assertion_retraction: CapabilityLevel::Unsupported,
        simultaneous_conflict_preservation: CapabilityLevel::Unsupported,
        exact_span_provenance_citations: CapabilityLevel::PartiallySupported,
        temporal_bitemporal_query: CapabilityLevel::Unsupported,
    };
    let unavail_caps = MemorillaCapabilityMatrix {
        corpus_token_encoding: CapabilityLevel::Unavailable,
        fixed_budget_query_read: CapabilityLevel::Unavailable,
        incremental_assertion_retraction: CapabilityLevel::Unsupported,
        simultaneous_conflict_preservation: CapabilityLevel::Unavailable,
        exact_span_provenance_citations: CapabilityLevel::Unsupported,
        temporal_bitemporal_query: CapabilityLevel::Unsupported,
    };

    vec![
        Box::new(MemorillaTokenBankArm::new(
            MemorillaConditionDescriptor {
                arm_name: "memorilla-static-tokens-contract".into(),
                execution_mode: ExternalExecutionMode::BoundedContractHarness,
                upstream_repo: MEMORILLA_REPO_REFERENCE.into(),
                checkpoint_ref: MEMORILLA_CHECKPOINT_REFERENCE.into(),
                upstream_pin_status: "upstream_checkpoint_and_repo_reference".into(),
                memory_token_slots,
                reencode_policy: "encode_once_static_tokens".into(),
                adapter_revision: "memory-lab.memorilla.v1".into(),
                capabilities: static_caps,
            },
            false,
        )),
        Box::new(MemorillaTokenBankArm::new(
            MemorillaConditionDescriptor {
                arm_name: "memorilla-reencode-on-change-contract".into(),
                execution_mode: ExternalExecutionMode::BoundedContractHarness,
                upstream_repo: MEMORILLA_REPO_REFERENCE.into(),
                checkpoint_ref: MEMORILLA_CHECKPOINT_REFERENCE.into(),
                upstream_pin_status: "upstream_checkpoint_and_repo_reference".into(),
                memory_token_slots,
                reencode_policy: "full_reencode_on_corpus_mutation".into(),
                adapter_revision: "memory-lab.memorilla.v1".into(),
                capabilities: static_caps,
            },
            true,
        )),
        Box::new(ExplicitActiveControl::new(MemorillaConditionDescriptor {
            arm_name: "active-records-synthetic".into(),
            execution_mode: ExternalExecutionMode::SyntheticBaseline,
            upstream_repo: "OnixResearch/memory-lab".into(),
            checkpoint_ref: "local-synthetic".into(),
            upstream_pin_status: "local_synthetic_baseline".into(),
            memory_token_slots: 0,
            reencode_policy: "none_explicit_index".into(),
            adapter_revision: "memory-lab.synthetic.v1".into(),
            capabilities: full_caps,
        })),
        Box::new(LatestOverwriteControl::new(MemorillaConditionDescriptor {
            arm_name: "latest-assertion-synthetic".into(),
            execution_mode: ExternalExecutionMode::SyntheticBaseline,
            upstream_repo: "OnixResearch/memory-lab".into(),
            checkpoint_ref: "local-synthetic".into(),
            upstream_pin_status: "local_synthetic_baseline".into(),
            memory_token_slots: 0,
            reencode_policy: "none_overwrite_map".into(),
            adapter_revision: "memory-lab.synthetic.v1".into(),
            capabilities: latest_caps,
        })),
        Box::new(UnavailableLiveMemorillaArm {
            descriptor: MemorillaConditionDescriptor {
                arm_name: "memorilla-qwen3-8b-live-unavailable".into(),
                execution_mode: ExternalExecutionMode::UnavailableExternalRuntime,
                upstream_repo: MEMORILLA_REPO_REFERENCE.into(),
                checkpoint_ref: MEMORILLA_CHECKPOINT_REFERENCE.into(),
                upstream_pin_status: "upstream_checkpoint_and_repo_reference".into(),
                memory_token_slots,
                reencode_policy: "live_qwen3_8b_gpu_unprovisioned".into(),
                adapter_revision: "memory-lab.memorilla-live-shell.v1".into(),
                capabilities: unavail_caps,
            },
        }),
    ]
}
