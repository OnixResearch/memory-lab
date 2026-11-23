//! Pinned Cognee Postgres (`postgres_demo`) + `pgvector` contract arms
//! (no-ontology primary condition and user-supplied RDF ontology condition),
//! synthetic controls, and explicitly unavailable live runtime arm (#17).

use std::collections::{BTreeMap, BTreeSet};

use crate::cognee_adapter::{
    CogneeAdapter, CogneeCapabilityMatrix, CogneeConditionDescriptor, CogneeEvent, CogneeOutcome,
    CogneeStageCosts, CogneeVisibleQuery, COGNEE_PGVECTOR_SURFACE, COGNEE_PINNED_COMMIT,
    COGNEE_POSTGRES_GRAPH_SURFACE, COGNEE_RDF_ONTOLOGY_SURFACE,
};
use crate::graphiti_adapter::{CapabilityLevel, ExternalExecutionMode};
use crate::Answer;

#[derive(Clone, Debug)]
struct CognifyChunk {
    doc_id: String,
    indexed_key: String,
    value: String,
}

/// Bounded contract harness for open-source Cognee on Postgres (`postgres_demo`)
/// + `pgvector` + local open-weight extraction.
/// - Without a user-supplied RDF ontology, ontology-aliased entities stay under
///   their raw surface alias (`org:...`), causing alias recall misses unless
///   `RDFLibOntologyResolver` resolves them to canonical keys.
/// - Supports document deletion, but does NOT manufacture fine-grained assertion
///   retraction, temporal filtering, or paid Cognee Cloud auto-ontology.
struct CogneePostgresContractArm {
    descriptor: CogneeConditionDescriptor,
    rdf_aliases: BTreeMap<String, String>,
    chunks: Vec<CognifyChunk>,
}

impl CogneePostgresContractArm {
    fn new(descriptor: CogneeConditionDescriptor, rdf_aliases: BTreeMap<String, String>) -> Self {
        Self {
            descriptor,
            rdf_aliases,
            chunks: Vec::new(),
        }
    }
}

impl CogneeAdapter for CogneePostgresContractArm {
    fn descriptor(&self) -> CogneeConditionDescriptor {
        self.descriptor.clone()
    }

    fn observe(&mut self, event: &CogneeEvent) -> CogneeStageCosts {
        match event {
            CogneeEvent::AddDocumentFact {
                doc_id,
                key,
                ontology_alias,
                value,
                extraction_retry_needed,
                ..
            } => {
                let indexed_key = match ontology_alias {
                    Some(alias) => {
                        if self.descriptor.used_rdf_ontology {
                            self.rdf_aliases
                                .get(alias)
                                .cloned()
                                .unwrap_or_else(|| alias.clone())
                        } else {
                            // Without RDF ontology resolution, local small-model extraction
                            // stores the surface alias rather than canonical key.
                            alias.clone()
                        }
                    }
                    None => key.clone(),
                };
                self.chunks.push(CognifyChunk {
                    doc_id: doc_id.clone(),
                    indexed_key,
                    value: value.clone(),
                });
                CogneeStageCosts {
                    ingestion_ops: 2,
                    extraction_ops: if self.descriptor.used_rdf_ontology {
                        4
                    } else {
                        3
                    },
                    retries_and_failed_ops: u64::from(*extraction_retry_needed) * 2,
                    ..CogneeStageCosts::default()
                }
            }
            CogneeEvent::RetractAssertion { .. } => {
                // Fine-grained assertion retraction is Unsupported in Cognee's
                // document/cognify graph pipeline; do NOT fabricate it!
                CogneeStageCosts::default()
            }
            CogneeEvent::DeleteDocument { doc_id, .. } => {
                self.chunks.retain(|c| &c.doc_id != doc_id);
                CogneeStageCosts {
                    ingestion_ops: 2,
                    ..CogneeStageCosts::default()
                }
            }
        }
    }

    fn query(&mut self, query: &CogneeVisibleQuery) -> CogneeOutcome {
        if query.requires_paid_auto_ontology {
            return CogneeOutcome::Unsupported {
                capability: "paid_auto_ontology".into(),
                detail: "Cognee Cloud paid auto-ontology is explicitly excluded (non-goal in issue #17).".into(),
                stage_costs: CogneeStageCosts::default(),
            };
        }
        if query.as_of_epoch.is_some() {
            return CogneeOutcome::Unsupported {
                capability: "temporal_filtering".into(),
                detail: "Open-source Cognee postgres_demo + pgvector adapter does not implement bitemporal as-of filtering.".into(),
                stage_costs: CogneeStageCosts {
                    retrieval_ops: 1,
                    ..CogneeStageCosts::default()
                },
            };
        }

        let matched: Vec<&CognifyChunk> = self
            .chunks
            .iter()
            .filter(|c| c.indexed_key == query.key)
            .collect();

        let cited_doc_ids: Vec<String> = matched
            .iter()
            .map(|c| c.doc_id.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let vals: Vec<String> = matched
            .iter()
            .map(|c| c.value.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let answer = match vals.len() {
            0 => Answer::Unknown,
            1 => Answer::Value(vals[0].clone()),
            _ => Answer::Conflict(vals),
        };

        // Cognee preserves document/chunk provenance, not assertion-ID provenance.
        CogneeOutcome::Answered {
            answer,
            cited_doc_ids,
            cited_assertion_ids: Vec::new(),
            stage_costs: CogneeStageCosts {
                retrieval_ops: 3,
                reader_ops: 1,
                ..CogneeStageCosts::default()
            },
        }
    }
}

/// Synthetic active-records control rerun alongside Cognee.
struct ActiveRecordsControl {
    descriptor: CogneeConditionDescriptor,
    history: Vec<(u64, CogneeEvent)>,
}

impl CogneeAdapter for ActiveRecordsControl {
    fn descriptor(&self) -> CogneeConditionDescriptor {
        self.descriptor.clone()
    }

    fn observe(&mut self, event: &CogneeEvent) -> CogneeStageCosts {
        let ep = match event {
            CogneeEvent::AddDocumentFact { epoch, .. }
            | CogneeEvent::RetractAssertion { epoch, .. }
            | CogneeEvent::DeleteDocument { epoch, .. } => *epoch,
        };
        self.history.push((ep, event.clone()));
        CogneeStageCosts {
            ingestion_ops: 1,
            ..CogneeStageCosts::default()
        }
    }

    fn query(&mut self, query: &CogneeVisibleQuery) -> CogneeOutcome {
        if query.requires_paid_auto_ontology {
            return CogneeOutcome::Unsupported {
                capability: "paid_auto_ontology".into(),
                detail: "Synthetic baseline does not provide paid auto-ontology.".into(),
                stage_costs: CogneeStageCosts::default(),
            };
        }
        let mut active: BTreeMap<String, (String, String, String)> = BTreeMap::new();
        for (ep, ev) in &self.history {
            if let Some(limit) = query.as_of_epoch {
                if *ep > limit {
                    continue;
                }
            }
            match ev {
                CogneeEvent::AddDocumentFact {
                    doc_id,
                    assertion_id,
                    key,
                    value,
                    ..
                } if key == &query.key => {
                    active.insert(
                        assertion_id.clone(),
                        (doc_id.clone(), key.clone(), value.clone()),
                    );
                }
                CogneeEvent::AddDocumentFact { .. } => {}
                CogneeEvent::RetractAssertion { assertion_id, .. } => {
                    active.remove(assertion_id);
                }
                CogneeEvent::DeleteDocument { doc_id, .. } => {
                    active.retain(|_, (d, _, _)| d != doc_id);
                }
            }
        }
        let docs: Vec<String> = active
            .values()
            .map(|(d, _, _)| d.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let aids: Vec<String> = active.keys().cloned().collect();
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
        CogneeOutcome::Answered {
            answer,
            cited_doc_ids: docs,
            cited_assertion_ids: aids,
            stage_costs: CogneeStageCosts {
                retrieval_ops: 1,
                reader_ops: 1,
                ..CogneeStageCosts::default()
            },
        }
    }
}

/// Synthetic latest-assertion negative control.
struct LatestControl {
    descriptor: CogneeConditionDescriptor,
    latest: BTreeMap<String, (String, String, String)>,
}

impl CogneeAdapter for LatestControl {
    fn descriptor(&self) -> CogneeConditionDescriptor {
        self.descriptor.clone()
    }

    fn observe(&mut self, event: &CogneeEvent) -> CogneeStageCosts {
        if let CogneeEvent::AddDocumentFact {
            doc_id,
            assertion_id,
            key,
            value,
            ..
        } = event
        {
            self.latest.insert(
                key.clone(),
                (doc_id.clone(), assertion_id.clone(), value.clone()),
            );
        }
        CogneeStageCosts {
            ingestion_ops: 1,
            ..CogneeStageCosts::default()
        }
    }

    fn query(&mut self, query: &CogneeVisibleQuery) -> CogneeOutcome {
        if query.requires_paid_auto_ontology {
            return CogneeOutcome::Unsupported {
                capability: "paid_auto_ontology".into(),
                detail: "Synthetic baseline does not provide paid auto-ontology.".into(),
                stage_costs: CogneeStageCosts::default(),
            };
        }
        let (answer, docs, aids) = match self.latest.get(&query.key) {
            Some((d, a, v)) => (Answer::Value(v.clone()), vec![d.clone()], vec![a.clone()]),
            None => (Answer::Unknown, Vec::new(), Vec::new()),
        };
        CogneeOutcome::Answered {
            answer,
            cited_doc_ids: docs,
            cited_assertion_ids: aids,
            stage_costs: CogneeStageCosts {
                retrieval_ops: 1,
                reader_ops: 1,
                ..CogneeStageCosts::default()
            },
        }
    }
}

struct UnavailableLiveCogneeArm {
    descriptor: CogneeConditionDescriptor,
}

impl CogneeAdapter for UnavailableLiveCogneeArm {
    fn descriptor(&self) -> CogneeConditionDescriptor {
        self.descriptor.clone()
    }

    fn observe(&mut self, _event: &CogneeEvent) -> CogneeStageCosts {
        CogneeStageCosts::default()
    }

    fn query(&mut self, _query: &CogneeVisibleQuery) -> CogneeOutcome {
        CogneeOutcome::Unavailable {
            reason: "live Cognee Python library, PostgreSQL+pgvector server, and local open-weight LLM extractor are not provisioned in the offline zero-dependency harness".into(),
            stage_costs: CogneeStageCosts::default(),
        }
    }
}

pub fn default_arms(rdf_aliases: &BTreeMap<String, String>) -> Vec<Box<dyn CogneeAdapter>> {
    let cognee_caps = CogneeCapabilityMatrix {
        ingestion: CapabilityLevel::Supported,
        local_model_extraction: CapabilityLevel::Supported,
        document_deletion: CapabilityLevel::PartiallySupported,
        assertion_retraction: CapabilityLevel::Unsupported,
        conflict_preservation: CapabilityLevel::PartiallySupported,
        temporal_filtering: CapabilityLevel::Unsupported,
        provenance: CapabilityLevel::PartiallySupported,
        paid_auto_ontology: CapabilityLevel::Unsupported,
    };
    let full_caps = CogneeCapabilityMatrix {
        ingestion: CapabilityLevel::Supported,
        local_model_extraction: CapabilityLevel::Unsupported,
        document_deletion: CapabilityLevel::Supported,
        assertion_retraction: CapabilityLevel::Supported,
        conflict_preservation: CapabilityLevel::Supported,
        temporal_filtering: CapabilityLevel::Supported,
        provenance: CapabilityLevel::Supported,
        paid_auto_ontology: CapabilityLevel::Unsupported,
    };
    let latest_caps = CogneeCapabilityMatrix {
        ingestion: CapabilityLevel::Supported,
        local_model_extraction: CapabilityLevel::Unsupported,
        document_deletion: CapabilityLevel::Unsupported,
        assertion_retraction: CapabilityLevel::Unsupported,
        conflict_preservation: CapabilityLevel::Unsupported,
        temporal_filtering: CapabilityLevel::Unsupported,
        provenance: CapabilityLevel::PartiallySupported,
        paid_auto_ontology: CapabilityLevel::Unsupported,
    };
    let unavail_caps = CogneeCapabilityMatrix {
        ingestion: CapabilityLevel::Unavailable,
        local_model_extraction: CapabilityLevel::Unavailable,
        document_deletion: CapabilityLevel::Unavailable,
        assertion_retraction: CapabilityLevel::Unsupported,
        conflict_preservation: CapabilityLevel::Unavailable,
        temporal_filtering: CapabilityLevel::Unsupported,
        provenance: CapabilityLevel::Unavailable,
        paid_auto_ontology: CapabilityLevel::Unsupported,
    };

    vec![
        Box::new(CogneePostgresContractArm::new(
            CogneeConditionDescriptor {
                arm_name: "cognee-postgres-pgvector-no-ontology-contract".into(),
                execution_mode: ExternalExecutionMode::BoundedContractHarness,
                upstream_repo: "topoteretes/cognee".into(),
                pinned_commit: COGNEE_PINNED_COMMIT.into(),
                graph_store: COGNEE_POSTGRES_GRAPH_SURFACE.into(),
                vector_store: COGNEE_PGVECTOR_SURFACE.into(),
                extraction_model: "local-open-weight-contract-extractor-v1".into(),
                prompt_revision: "cognee-cognify-1961133d".into(),
                query_policy: "postgres_graph_plus_pgvector_hybrid_v1".into(),
                ontology_mode: "none".into(),
                used_rdf_ontology: false,
                required_non_postgres_graph_store: false,
                required_hosted_model: false,
                adapter_revision: "memory-lab.cognee.v1".into(),
                capabilities: cognee_caps,
            },
            BTreeMap::new(),
        )),
        Box::new(CogneePostgresContractArm::new(
            CogneeConditionDescriptor {
                arm_name: "cognee-postgres-pgvector-rdf-ontology-contract".into(),
                execution_mode: ExternalExecutionMode::BoundedContractHarness,
                upstream_repo: "topoteretes/cognee".into(),
                pinned_commit: COGNEE_PINNED_COMMIT.into(),
                graph_store: COGNEE_POSTGRES_GRAPH_SURFACE.into(),
                vector_store: COGNEE_PGVECTOR_SURFACE.into(),
                extraction_model: "local-open-weight-contract-extractor-v1".into(),
                prompt_revision: "cognee-cognify-1961133d".into(),
                query_policy: "postgres_graph_plus_pgvector_hybrid_v1".into(),
                ontology_mode: COGNEE_RDF_ONTOLOGY_SURFACE.into(),
                used_rdf_ontology: true,
                required_non_postgres_graph_store: false,
                required_hosted_model: false,
                adapter_revision: "memory-lab.cognee.v1".into(),
                capabilities: cognee_caps,
            },
            rdf_aliases.clone(),
        )),
        Box::new(ActiveRecordsControl {
            descriptor: CogneeConditionDescriptor {
                arm_name: "active-records-synthetic".into(),
                execution_mode: ExternalExecutionMode::SyntheticBaseline,
                upstream_repo: "OnixResearch/memory-lab".into(),
                pinned_commit: "local-synthetic".into(),
                graph_store: "in-memory-btree".into(),
                vector_store: "none".into(),
                extraction_model: "none".into(),
                prompt_revision: "none".into(),
                query_policy: "active_records".into(),
                ontology_mode: "none".into(),
                used_rdf_ontology: false,
                required_non_postgres_graph_store: false,
                required_hosted_model: false,
                adapter_revision: "memory-lab.synthetic.v1".into(),
                capabilities: full_caps,
            },
            history: Vec::new(),
        }),
        Box::new(LatestControl {
            descriptor: CogneeConditionDescriptor {
                arm_name: "latest-assertion-synthetic".into(),
                execution_mode: ExternalExecutionMode::SyntheticBaseline,
                upstream_repo: "OnixResearch/memory-lab".into(),
                pinned_commit: "local-synthetic".into(),
                graph_store: "in-memory-overwrite-map".into(),
                vector_store: "none".into(),
                extraction_model: "none".into(),
                prompt_revision: "none".into(),
                query_policy: "latest_overwrite".into(),
                ontology_mode: "none".into(),
                used_rdf_ontology: false,
                required_non_postgres_graph_store: false,
                required_hosted_model: false,
                adapter_revision: "memory-lab.synthetic.v1".into(),
                capabilities: latest_caps,
            },
            latest: BTreeMap::new(),
        }),
        Box::new(UnavailableLiveCogneeArm {
            descriptor: CogneeConditionDescriptor {
                arm_name: "cognee-postgres-pgvector-live-unavailable".into(),
                execution_mode: ExternalExecutionMode::UnavailableExternalRuntime,
                upstream_repo: "topoteretes/cognee".into(),
                pinned_commit: COGNEE_PINNED_COMMIT.into(),
                graph_store: COGNEE_POSTGRES_GRAPH_SURFACE.into(),
                vector_store: COGNEE_PGVECTOR_SURFACE.into(),
                extraction_model: "local-open-weight-llm-unprovisioned".into(),
                prompt_revision: "cognee-cognify-1961133d".into(),
                query_policy: "live_postgres_pgvector".into(),
                ontology_mode: "none".into(),
                used_rdf_ontology: false,
                required_non_postgres_graph_store: false,
                required_hosted_model: false,
                adapter_revision: "memory-lab.cognee-live-shell.v1".into(),
                capabilities: unavail_caps,
            },
        }),
    ]
}
