//! Deterministic experiment domain. This module performs no effects.

use std::collections::{BTreeMap, BTreeSet};

pub mod action_outcome;
pub mod action_outcome_adapters;
pub mod action_outcome_fixture;
pub mod adapters;
pub mod bitemporal;
pub mod bitemporal_adapters;
pub mod bitemporal_fixture;
mod bitemporal_oracle;
pub mod cognee_adapter;
pub mod cognee_adapter_adapters;
pub mod cognee_adapter_fixture;
pub mod compaction;
pub mod compaction_adapters;
pub mod compaction_fixture;
pub mod corpus_prep;
pub mod corpus_prep_adapters;
pub mod corpus_prep_fixture;
pub mod curator;
pub mod curator_adapters;
pub mod curator_fixture;
pub mod erratum;
pub mod erratum_adapters;
pub mod erratum_fixture;
mod erratum_oracle;
pub mod fast_weight_sidecars;
pub mod fixture;
pub mod graphiti_adapter;
pub mod graphiti_adapter_adapters;
pub mod graphiti_adapter_fixture;
pub mod label_filtered_ann;
pub mod label_filtered_ann_adapters;
pub mod label_filtered_ann_fixture;
pub mod memento_casebank;
pub mod memento_casebank_adapters;
pub mod memento_casebank_fixture;
pub mod memorilla_adapter;
pub mod memorilla_adapter_adapters;
pub mod memorilla_adapter_fixture;
pub mod memt_latent_state;
pub mod memt_latent_state_adapters;
pub mod memt_latent_state_fixture;
pub mod meta_ram;
pub mod meta_ram_adapters;
pub mod meta_ram_fixture;
pub mod mneme_memory_ir;
pub mod mneme_memory_ir_adapters;
pub mod mneme_memory_ir_fixture;
pub mod neurowl_bfo;
pub mod neurowl_bfo_adapters;
pub mod neurowl_bfo_fixture;
pub mod noble_kv_memory;
pub mod ontology_shacl;
pub mod ontology_shacl_adapters;
pub mod ontology_shacl_fixture;
mod oracle;
pub mod pageindex_tree;
pub mod pageindex_tree_adapters;
pub mod pageindex_tree_fixture;
pub mod proof_evidence;
pub mod proof_evidence_adapters;
pub mod proof_evidence_fixture;
pub mod retrieval_reader;
pub mod retrieval_reader_adapters;
pub mod retrieval_reader_fixture;
pub mod rsi_repair_memory;
pub mod rsi_repair_memory_fixture;
pub mod run_binding;
pub mod rwkv_retrievability;
pub mod rwkv_retrievability_adapters;
pub mod rwkv_retrievability_fixture;
pub mod semantic_id;
pub mod semantic_id_adapters;
pub mod semantic_id_fixture;
pub mod sha256;
pub mod shelley_compaction;
pub mod shelley_compaction_adapters;
pub mod shelley_compaction_fixture;
pub mod sleep_replay_syntax;
pub mod transcript;
pub mod vault_derivation_parity;

/// An assertion has an immutable identity. Corrections retract an old identity
/// and assert a new one; assertion identities cannot be reused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Assert {
        id: String,
        key: String,
        value: String,
    },
    Retract {
        id: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Unknown,
    Value(String),
    /// At least two distinct values, sorted lexically.
    Conflict(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    pub id: String,
    pub events: Vec<Event>,
    pub queries: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suite {
    pub id: String,
    pub checkpoints: Vec<Checkpoint>,
}

/// Adapters receive only observed events and query keys. The evaluator never
/// passes expected answers or future events through this interface.
pub trait MemoryAdapter {
    fn name(&self) -> &'static str;
    fn observe(&mut self, event: &Event);
    fn query(&self, key: &str) -> Answer;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub hits: usize,
    pub total: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metrics {
    pub accuracy: Count,
    /// Correct now, among changed answers that were previously correct.
    pub refresh: Count,
    /// Correct now, among unchanged answers that were previously correct.
    pub preservation: Count,
    /// Returned previous gold, among all changed query transitions.
    pub stale: Count,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub checkpoint: String,
    pub query: String,
    pub expected: Answer,
    pub observed: Answer,
    pub correct: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmReport {
    pub name: String,
    pub metrics: Metrics,
    pub observations: Vec<Observation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub suite_id: String,
    pub checkpoint_count: usize,
    pub arms: Vec<ArmReport>,
}

/// Reject malformed fixtures before exposing any events to an adapter.
pub fn validate(suite: &Suite) -> Result<(), String> {
    if suite.id.is_empty() || suite.checkpoints.is_empty() || suite.checkpoints.len() > 64 {
        return Err("suite needs an ID and 1..=64 checkpoints".into());
    }
    let mut checkpoints = BTreeSet::new();
    let mut asserted = BTreeSet::new();
    let mut active = BTreeSet::new();
    let mut event_count = 0;
    for checkpoint in &suite.checkpoints {
        if checkpoint.id.is_empty() || !checkpoints.insert(&checkpoint.id) {
            return Err("checkpoint IDs must be nonempty and unique".into());
        }
        let mut queries = BTreeSet::new();
        if checkpoint.queries.is_empty() || checkpoint.queries.len() > 64 {
            return Err("each checkpoint needs 1..=64 queries".into());
        }
        for query in &checkpoint.queries {
            if query.is_empty() || !queries.insert(query) {
                return Err("query keys must be nonempty and unique within a checkpoint".into());
            }
        }
        for event in &checkpoint.events {
            event_count += 1;
            if event_count > 1024 {
                return Err("suite exceeds 1024 events".into());
            }
            match event {
                Event::Assert { id, key, value } => {
                    if id.is_empty() || key.is_empty() || value.is_empty() || !asserted.insert(id) {
                        return Err(
                            "assertions need nonempty fields and globally unique IDs".into()
                        );
                    }
                    active.insert(id);
                }
                Event::Retract { id } => {
                    if !active.remove(id) {
                        return Err(format!("retraction names no active assertion: {id}"));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Evaluate each fresh adapter on exactly the same event prefixes. Oracle
/// recomputation and scoring live here, outside the adapter interface.
pub fn evaluate(suite: &Suite, adapters: Vec<Box<dyn MemoryAdapter>>) -> Result<Report, String> {
    validate(suite)?;
    if adapters.is_empty() {
        return Err("at least one adapter is required".into());
    }
    let mut names = BTreeSet::new();
    for adapter in &adapters {
        if !names.insert(adapter.name()) {
            return Err("adapter names must be unique".into());
        }
    }
    let mut arms = Vec::new();
    for mut adapter in adapters {
        let mut history = Vec::new();
        let mut previous: BTreeMap<String, (Answer, bool)> = BTreeMap::new();
        let mut arm = ArmReport {
            name: adapter.name().into(),
            metrics: Metrics::default(),
            observations: Vec::new(),
        };
        for checkpoint in &suite.checkpoints {
            for event in &checkpoint.events {
                history.push(event.clone());
                adapter.observe(event);
            }
            for query in &checkpoint.queries {
                let expected = oracle::answer(&history, query);
                let observed = adapter.query(query);
                let correct = observed == expected;
                arm.metrics.accuracy.total += 1;
                arm.metrics.accuracy.hits += usize::from(correct);
                if let Some((old_gold, was_correct)) = previous.get(query) {
                    let changed = old_gold != &expected;
                    if changed {
                        arm.metrics.stale.total += 1;
                        arm.metrics.stale.hits += usize::from(&observed == old_gold);
                    }
                    if *was_correct {
                        let metric = if changed {
                            &mut arm.metrics.refresh
                        } else {
                            &mut arm.metrics.preservation
                        };
                        metric.total += 1;
                        metric.hits += usize::from(correct);
                    }
                }
                previous.insert(query.clone(), (expected.clone(), correct));
                arm.observations.push(Observation {
                    checkpoint: checkpoint.id.clone(),
                    query: query.clone(),
                    expected,
                    observed,
                    correct,
                });
            }
        }
        arms.push(arm);
    }
    Ok(Report {
        suite_id: suite.id.clone(),
        checkpoint_count: suite.checkpoints.len(),
        arms,
    })
}
