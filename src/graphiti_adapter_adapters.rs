//! Pinned Graphiti-on-Neo4j, raw-extraction, Graphiti-on-Relate, synthetic/reference
//! controls, and explicitly unavailable live external runtime arms (#11).

use std::collections::{BTreeMap, BTreeSet};

use crate::graphiti_adapter::{
    CapabilityLevel, EpisodeCitation, ExternalExecutionMode, GraphitiAdapter,
    GraphitiCapabilityMatrix, GraphitiConditionDescriptor, GraphitiEvent, GraphitiOutcome,
    GraphitiStageCosts, GraphitiVisibleQuery, GRAPHITI_PINNED_COMMIT, NEO4J_PINNED_VERSION,
    RELATE_PINNED_COMMIT, RELATE_PINNED_VERSION,
};
use crate::mneme_memory_ir::MNEME_PINNED_COMMIT;
use crate::Answer;

#[derive(Clone, Debug)]
struct EdgeRow {
    edge_uuid: String,
    episode_id: String,
    assertion_id: String,
    key: String,
    value: String,
    valid_from_epoch: u64,
    invalid_at_epoch: Option<u64>,
    auto_invalidated: bool,
    insert_seq: u64,
}

/// Bounded contract harness modeling Graphiti's temporal-edge semantics
/// (`graphiti_core/edges.py`, `edge_db_queries.py`):
/// - Automatically invalidates prior competing edges on overlapping claims
///   (newest-value-wins), keeping the semantic mismatch visible instead of
///   silently altering the lab oracle.
/// - Updates edges in place by UUID, so immutable historical-knowledge replay
///   is reported `Unsupported` rather than fabricated.
/// - Supports both Neo4j and Relate backend modes, preserving Relate's
///   deterministic UUID tie-break order on equal BM25 scores (`stmt-fulltext-query-relationships`).
struct GraphitiContractArm {
    descriptor: GraphitiConditionDescriptor,
    raw_extraction: bool,
    relate_uuid_tie_break: bool,
    seq: u64,
    edges: Vec<EdgeRow>,
}

impl GraphitiContractArm {
    fn new(
        descriptor: GraphitiConditionDescriptor,
        raw_extraction: bool,
        relate_uuid_tie_break: bool,
    ) -> Self {
        Self {
            descriptor,
            raw_extraction,
            relate_uuid_tie_break,
            seq: 0,
            edges: Vec::new(),
        }
    }
}

impl GraphitiAdapter for GraphitiContractArm {
    fn descriptor(&self) -> GraphitiConditionDescriptor {
        self.descriptor.clone()
    }

    fn observe(&mut self, event: &GraphitiEvent) -> GraphitiStageCosts {
        match event {
            GraphitiEvent::AddEpisodeAssertion {
                episode_id,
                assertion_id,
                key,
                value,
                valid_from_epoch,
                extraction_ambiguous,
                ..
            } => {
                self.seq += 1;
                let mut costs = GraphitiStageCosts {
                    ingestion_ops: 3,
                    maintenance_ops: 1,
                    translation_ops: 1,
                    model_calls: if self.raw_extraction { 2 } else { 1 },
                    failed_and_retried_ops: u64::from(self.raw_extraction && *extraction_ambiguous),
                    ..GraphitiStageCosts::default()
                };

                // Under raw-source extraction on an ambiguous failover note, model
                // extraction fails/retries before producing an extracted edge, so it
                // must NOT auto-invalidate existing edges before dropping the claim.
                if self.raw_extraction && *extraction_ambiguous {
                    costs.failed_and_retried_ops += 1;
                    return costs;
                }

                // Graphiti's edge contradiction pass automatically sets invalid_at on
                // previously active edges for the same key with a different value!
                let mut invalidated_any = false;
                for edge in &mut self.edges {
                    if edge.key == *key && edge.invalid_at_epoch.is_none() && edge.value != *value {
                        edge.invalid_at_epoch = Some(*valid_from_epoch);
                        edge.auto_invalidated = true;
                        invalidated_any = true;
                    }
                }
                if invalidated_any {
                    costs.maintenance_ops += 2;
                    costs.model_calls += 1;
                }

                self.edges.push(EdgeRow {
                    edge_uuid: format!("edge-{:04}-{}", self.seq, assertion_id),
                    episode_id: episode_id.clone(),
                    assertion_id: assertion_id.clone(),
                    key: key.clone(),
                    value: value.clone(),
                    valid_from_epoch: *valid_from_epoch,
                    invalid_at_epoch: None,
                    auto_invalidated: false,
                    insert_seq: self.seq,
                });
                costs
            }
            GraphitiEvent::RetractAssertion {
                assertion_id,
                epoch,
            } => {
                for edge in &mut self.edges {
                    if edge.assertion_id == *assertion_id && edge.invalid_at_epoch.is_none() {
                        edge.invalid_at_epoch = Some(*epoch);
                    }
                }
                GraphitiStageCosts {
                    maintenance_ops: 2,
                    translation_ops: 1,
                    ..GraphitiStageCosts::default()
                }
            }
            GraphitiEvent::DeleteEpisode { episode_id, epoch } => {
                for edge in &mut self.edges {
                    if edge.episode_id == *episode_id && edge.invalid_at_epoch.is_none() {
                        edge.invalid_at_epoch = Some(*epoch);
                    }
                }
                GraphitiStageCosts {
                    maintenance_ops: 3,
                    translation_ops: 1,
                    ..GraphitiStageCosts::default()
                }
            }
        }
    }

    fn query(&mut self, query: &GraphitiVisibleQuery) -> GraphitiOutcome {
        let mut costs = GraphitiStageCosts {
            retrieval_ops: 2,
            translation_ops: 1,
            reader_ops: 1,
            ..GraphitiStageCosts::default()
        };

        if query.as_of_knowledge_epoch.is_some() {
            costs.reader_ops = 0;
            return GraphitiOutcome::Unsupported {
                capability: "historical_knowledge_queries".into(),
                detail: "Graphiti updates edges in place by UUID (edge_db_queries.py); timestamp fields alone do not prove immutable historical-knowledge replay.".into(),
                stage_costs: costs,
            };
        }

        let mut active: Vec<&EdgeRow> = self
            .edges
            .iter()
            .filter(|e| e.key == query.key && e.invalid_at_epoch.is_none())
            .collect();

        if self.relate_uuid_tie_break {
            // Relate ADR 0578 fulltext tie-break sorts equal-score edges by UUID descending/lexically
            // distinct from Neo4j insertion order when >1 active edge matches.
            active.sort_by(|a, b| b.edge_uuid.cmp(&a.edge_uuid));
        } else {
            active.sort_by_key(|e| e.insert_seq);
        }

        let retrieval_order: Vec<String> = active.iter().map(|e| e.assertion_id.clone()).collect();
        let mut citations: Vec<EpisodeCitation> = active
            .iter()
            .map(|e| EpisodeCitation {
                episode_id: e.episode_id.clone(),
                assertion_id: e.assertion_id.clone(),
                valid_from_epoch: e.valid_from_epoch,
                invalid_at_epoch: e.invalid_at_epoch,
            })
            .collect();
        citations.sort();

        let distinct: BTreeSet<String> = active.iter().map(|e| e.value.clone()).collect();
        let values: Vec<String> = distinct.into_iter().collect();
        let answer = match values.len() {
            0 => Answer::Unknown,
            1 => Answer::Value(values[0].clone()),
            _ => Answer::Conflict(values),
        };

        // Emit semantic_mismatch_note ONLY when automatic contradiction invalidation
        // (never explicit retraction/episode deletion) invalidated an edge for this key.
        let has_auto_invalidated = self
            .edges
            .iter()
            .any(|e| e.key == query.key && e.auto_invalidated);
        let mismatch = if has_auto_invalidated {
            Some(
                "graphiti_auto_invalidation_prefers_newest_value_over_simultaneous_conflict".into(),
            )
        } else {
            None
        };

        GraphitiOutcome::Answered {
            answer,
            citations,
            retrieval_order,
            observed_backend_state: format!(
                "{}:group={}:active_edges={}",
                self.descriptor.backend_engine,
                self.descriptor.derived_group_id,
                active.len()
            ),
            semantic_mismatch_note: mismatch,
            stage_costs: costs,
        }
    }
}

/// Reference full-history control (Mneme reference contract) preserving conflicts
/// and immutable historical replay cleanly.
struct ReferenceHistoryControl {
    descriptor: GraphitiConditionDescriptor,
    history: Vec<(u64, GraphitiEvent)>,
    current_epoch: u64,
}

impl ReferenceHistoryControl {
    fn new(descriptor: GraphitiConditionDescriptor) -> Self {
        Self {
            descriptor,
            history: Vec::new(),
            current_epoch: 0,
        }
    }
}

impl GraphitiAdapter for ReferenceHistoryControl {
    fn descriptor(&self) -> GraphitiConditionDescriptor {
        self.descriptor.clone()
    }

    fn observe(&mut self, event: &GraphitiEvent) -> GraphitiStageCosts {
        let ep = match event {
            GraphitiEvent::AddEpisodeAssertion {
                valid_from_epoch, ..
            } => *valid_from_epoch,
            GraphitiEvent::RetractAssertion { epoch, .. }
            | GraphitiEvent::DeleteEpisode { epoch, .. } => *epoch,
        };
        self.current_epoch = self.current_epoch.max(ep);
        self.history.push((self.current_epoch, event.clone()));
        GraphitiStageCosts {
            ingestion_ops: 1,
            maintenance_ops: 1,
            ..GraphitiStageCosts::default()
        }
    }

    fn query(&mut self, query: &GraphitiVisibleQuery) -> GraphitiOutcome {
        let mut active: BTreeMap<String, (String, String, u64)> = BTreeMap::new();
        for (ep, ev) in &self.history {
            if let Some(limit) = query.as_of_knowledge_epoch {
                if *ep > limit {
                    continue;
                }
            }
            match ev {
                GraphitiEvent::AddEpisodeAssertion {
                    episode_id,
                    assertion_id,
                    key,
                    value,
                    valid_from_epoch,
                    ..
                } if key == &query.key => {
                    active.insert(
                        assertion_id.clone(),
                        (episode_id.clone(), value.clone(), *valid_from_epoch),
                    );
                }
                GraphitiEvent::AddEpisodeAssertion { .. } => {}
                GraphitiEvent::RetractAssertion { assertion_id, .. } => {
                    active.remove(assertion_id);
                }
                GraphitiEvent::DeleteEpisode { episode_id, .. } => {
                    active.retain(|_, (ep_id, _, _)| ep_id != episode_id);
                }
            }
        }
        let retrieval_order: Vec<String> = active.keys().cloned().collect();
        let citations: Vec<EpisodeCitation> = active
            .iter()
            .map(|(aid, (ep_id, _, vf))| EpisodeCitation {
                episode_id: ep_id.clone(),
                assertion_id: aid.clone(),
                valid_from_epoch: *vf,
                invalid_at_epoch: None,
            })
            .collect();
        let distinct: BTreeSet<String> = active.values().map(|(_, v, _)| v.clone()).collect();
        let values: Vec<String> = distinct.into_iter().collect();
        let answer = match values.len() {
            0 => Answer::Unknown,
            1 => Answer::Value(values[0].clone()),
            _ => Answer::Conflict(values),
        };
        GraphitiOutcome::Answered {
            answer,
            citations,
            retrieval_order,
            observed_backend_state: format!("reference:active_assertions={}", active.len()),
            semantic_mismatch_note: None,
            stage_costs: GraphitiStageCosts {
                retrieval_ops: 1,
                reader_ops: 1,
                ..GraphitiStageCosts::default()
            },
        }
    }
}

/// Synthetic latest-assertion negative control (ignores retractions, episode
/// deletions, conflicts, and historical replay).
struct LatestSyntheticControl {
    descriptor: GraphitiConditionDescriptor,
    latest: BTreeMap<String, (String, String, String, u64)>,
}

impl LatestSyntheticControl {
    fn new(descriptor: GraphitiConditionDescriptor) -> Self {
        Self {
            descriptor,
            latest: BTreeMap::new(),
        }
    }
}

impl GraphitiAdapter for LatestSyntheticControl {
    fn descriptor(&self) -> GraphitiConditionDescriptor {
        self.descriptor.clone()
    }

    fn observe(&mut self, event: &GraphitiEvent) -> GraphitiStageCosts {
        if let GraphitiEvent::AddEpisodeAssertion {
            episode_id,
            assertion_id,
            key,
            value,
            valid_from_epoch,
            ..
        } = event
        {
            self.latest.insert(
                key.clone(),
                (
                    episode_id.clone(),
                    assertion_id.clone(),
                    value.clone(),
                    *valid_from_epoch,
                ),
            );
        }
        GraphitiStageCosts {
            ingestion_ops: 1,
            ..GraphitiStageCosts::default()
        }
    }

    fn query(&mut self, query: &GraphitiVisibleQuery) -> GraphitiOutcome {
        let (answer, citations, order) = match self.latest.get(&query.key) {
            Some((ep, aid, val, vf)) => (
                Answer::Value(val.clone()),
                vec![EpisodeCitation {
                    episode_id: ep.clone(),
                    assertion_id: aid.clone(),
                    valid_from_epoch: *vf,
                    invalid_at_epoch: None,
                }],
                vec![aid.clone()],
            ),
            None => (Answer::Unknown, Vec::new(), Vec::new()),
        };
        GraphitiOutcome::Answered {
            answer,
            citations,
            retrieval_order: order,
            observed_backend_state: "synthetic-latest:overwrite-map".into(),
            semantic_mismatch_note: None,
            stage_costs: GraphitiStageCosts {
                retrieval_ops: 1,
                reader_ops: 1,
                ..GraphitiStageCosts::default()
            },
        }
    }
}

/// Explicitly unavailable live external runtime arm (never collapsed to `Unknown`).
struct UnavailableLiveGraphitiArm {
    descriptor: GraphitiConditionDescriptor,
    reason: String,
}

impl GraphitiAdapter for UnavailableLiveGraphitiArm {
    fn descriptor(&self) -> GraphitiConditionDescriptor {
        self.descriptor.clone()
    }

    fn observe(&mut self, _event: &GraphitiEvent) -> GraphitiStageCosts {
        GraphitiStageCosts::default()
    }

    fn query(&mut self, _query: &GraphitiVisibleQuery) -> GraphitiOutcome {
        GraphitiOutcome::Unavailable {
            reason: self.reason.clone(),
            stage_costs: GraphitiStageCosts::default(),
        }
    }
}

fn graphiti_authored_capabilities() -> GraphitiCapabilityMatrix {
    GraphitiCapabilityMatrix {
        authored_ingestion: CapabilityLevel::Supported,
        model_extraction: CapabilityLevel::PartiallySupported,
        episode_deletion: CapabilityLevel::Supported,
        assertion_retraction: CapabilityLevel::PartiallySupported,
        conflict_preservation: CapabilityLevel::Unsupported,
        temporal_filtering: CapabilityLevel::PartiallySupported,
        provenance: CapabilityLevel::Supported,
        historical_knowledge_queries: CapabilityLevel::Unsupported,
    }
}

pub fn default_arms() -> Vec<Box<dyn GraphitiAdapter>> {
    let authored_caps = graphiti_authored_capabilities();
    let raw_caps = GraphitiCapabilityMatrix {
        model_extraction: CapabilityLevel::Supported,
        ..authored_caps
    };
    let full_caps = GraphitiCapabilityMatrix {
        authored_ingestion: CapabilityLevel::Supported,
        model_extraction: CapabilityLevel::Unsupported,
        episode_deletion: CapabilityLevel::Supported,
        assertion_retraction: CapabilityLevel::Supported,
        conflict_preservation: CapabilityLevel::Supported,
        temporal_filtering: CapabilityLevel::Supported,
        provenance: CapabilityLevel::Supported,
        historical_knowledge_queries: CapabilityLevel::Supported,
    };
    let latest_caps = GraphitiCapabilityMatrix {
        authored_ingestion: CapabilityLevel::Supported,
        model_extraction: CapabilityLevel::Unsupported,
        episode_deletion: CapabilityLevel::Unsupported,
        assertion_retraction: CapabilityLevel::Unsupported,
        conflict_preservation: CapabilityLevel::Unsupported,
        temporal_filtering: CapabilityLevel::Unsupported,
        provenance: CapabilityLevel::PartiallySupported,
        historical_knowledge_queries: CapabilityLevel::Unsupported,
    };
    let unavail_caps = GraphitiCapabilityMatrix {
        authored_ingestion: CapabilityLevel::Unavailable,
        model_extraction: CapabilityLevel::Unavailable,
        episode_deletion: CapabilityLevel::Unavailable,
        assertion_retraction: CapabilityLevel::Unavailable,
        conflict_preservation: CapabilityLevel::Unsupported,
        temporal_filtering: CapabilityLevel::Unavailable,
        provenance: CapabilityLevel::Unavailable,
        historical_knowledge_queries: CapabilityLevel::Unsupported,
    };

    vec![
        Box::new(GraphitiContractArm::new(
            GraphitiConditionDescriptor {
                arm_name: "graphiti-neo4j-authored-contract".into(),
                condition_label: "Graphiti-on-Neo4j (authored structured ingestion)".into(),
                execution_mode: ExternalExecutionMode::BoundedContractHarness,
                graphiti_repo: "getzep/graphiti".into(),
                graphiti_commit: GRAPHITI_PINNED_COMMIT.into(),
                backend_engine: "neo4j".into(),
                backend_version: NEO4J_PINNED_VERSION.into(),
                backend_commit: None,
                store_mode: "isolated-fresh-db-per-condition".into(),
                server_flags: vec!["--database=neo4j".into(), "--bolt-port=7687".into()],
                bolt_uri: "bolt://127.0.0.1:7687".into(),
                ingestion_mode: "authored_structured_episode_api".into(),
                model_id: "deterministic-contract-structured-extractor-v1".into(),
                prompt_revision: "graphiti-authored-v1".into(),
                query_policy: "hybrid_fulltext_edge_lookup_v1".into(),
                adapter_revision: "memory-lab.graphiti-adapter.v1".into(),
                derived_group_id: "exp:graphiti-neo4j-authored".into(),
                group_id_is_caller_authorization: false,
                isolated_state_id: "state-graphiti-neo4j-authored-01".into(),
                capabilities: authored_caps,
            },
            false,
            false,
        )),
        Box::new(GraphitiContractArm::new(
            GraphitiConditionDescriptor {
                arm_name: "graphiti-neo4j-raw-extract-contract".into(),
                condition_label: "Graphiti-on-Neo4j (raw-source extraction)".into(),
                execution_mode: ExternalExecutionMode::BoundedContractHarness,
                graphiti_repo: "getzep/graphiti".into(),
                graphiti_commit: GRAPHITI_PINNED_COMMIT.into(),
                backend_engine: "neo4j".into(),
                backend_version: NEO4J_PINNED_VERSION.into(),
                backend_commit: None,
                store_mode: "isolated-fresh-db-per-condition".into(),
                server_flags: vec!["--database=neo4j".into(), "--bolt-port=7687".into()],
                bolt_uri: "bolt://127.0.0.1:7687".into(),
                ingestion_mode: "raw_source_llm_extraction".into(),
                model_id: "deterministic-contract-raw-extractor-v1".into(),
                prompt_revision: "graphiti-raw-extract-v1".into(),
                query_policy: "hybrid_fulltext_edge_lookup_v1".into(),
                adapter_revision: "memory-lab.graphiti-adapter.v1".into(),
                derived_group_id: "exp:graphiti-neo4j-raw".into(),
                group_id_is_caller_authorization: false,
                isolated_state_id: "state-graphiti-neo4j-raw-02".into(),
                capabilities: raw_caps,
            },
            true,
            false,
        )),
        Box::new(GraphitiContractArm::new(
            GraphitiConditionDescriptor {
                arm_name: "graphiti-relate-authored-contract".into(),
                condition_label: "Graphiti-on-Relate (authored structured ingestion)".into(),
                execution_mode: ExternalExecutionMode::BoundedContractHarness,
                graphiti_repo: "getzep/graphiti".into(),
                graphiti_commit: GRAPHITI_PINNED_COMMIT.into(),
                backend_engine: "relate".into(),
                backend_version: RELATE_PINNED_VERSION.into(),
                backend_commit: Some(RELATE_PINNED_COMMIT.into()),
                store_mode: "in-memory-fresh-per-condition".into(),
                server_flags: vec![
                    "relate".into(),
                    "serve".into(),
                    "--memory".into(),
                    "--bolt".into(),
                    "7688".into(),
                ],
                bolt_uri: "bolt://127.0.0.1:7688".into(),
                ingestion_mode: "authored_structured_episode_api".into(),
                model_id: "deterministic-contract-structured-extractor-v1".into(),
                prompt_revision: "graphiti-authored-v1".into(),
                query_policy: "hybrid_fulltext_edge_lookup_v1".into(),
                adapter_revision: "memory-lab.graphiti-adapter.v1".into(),
                derived_group_id: "exp:graphiti-relate-authored".into(),
                group_id_is_caller_authorization: false,
                isolated_state_id: "state-graphiti-relate-authored-03".into(),
                capabilities: authored_caps,
            },
            false,
            true,
        )),
        Box::new(ReferenceHistoryControl::new(GraphitiConditionDescriptor {
            arm_name: "mneme-reference-control".into(),
            condition_label: "Mneme pinned reference control".into(),
            execution_mode: ExternalExecutionMode::BoundedContractHarness,
            graphiti_repo: "OnixResearch/mneme".into(),
            graphiti_commit: MNEME_PINNED_COMMIT.into(),
            backend_engine: "mneme-reference".into(),
            backend_version: "0.1.0".into(),
            backend_commit: Some(MNEME_PINNED_COMMIT.into()),
            store_mode: "fresh-in-memory".into(),
            server_flags: Vec::new(),
            bolt_uri: "n/a".into(),
            ingestion_mode: "authored_structured".into(),
            model_id: "none".into(),
            prompt_revision: "none".into(),
            query_policy: "exact_active_replay".into(),
            adapter_revision: "memory-lab.mneme-ref.v1".into(),
            derived_group_id: "exp:mneme-reference".into(),
            group_id_is_caller_authorization: false,
            isolated_state_id: "state-mneme-ref-04".into(),
            capabilities: full_caps,
        })),
        Box::new(ReferenceHistoryControl::new(GraphitiConditionDescriptor {
            arm_name: "active-records-synthetic".into(),
            condition_label: "Synthetic active-records baseline".into(),
            execution_mode: ExternalExecutionMode::SyntheticBaseline,
            graphiti_repo: "OnixResearch/memory-lab".into(),
            graphiti_commit: "local-synthetic".into(),
            backend_engine: "in-memory-btree".into(),
            backend_version: "0.1.0".into(),
            backend_commit: None,
            store_mode: "in-memory".into(),
            server_flags: Vec::new(),
            bolt_uri: "n/a".into(),
            ingestion_mode: "direct_event_stream".into(),
            model_id: "none".into(),
            prompt_revision: "none".into(),
            query_policy: "active_records".into(),
            adapter_revision: "memory-lab.synthetic.v1".into(),
            derived_group_id: "exp:active-records".into(),
            group_id_is_caller_authorization: false,
            isolated_state_id: "state-active-records-05".into(),
            capabilities: full_caps,
        })),
        Box::new(LatestSyntheticControl::new(GraphitiConditionDescriptor {
            arm_name: "latest-assertion-synthetic".into(),
            condition_label: "Synthetic latest-assertion negative control".into(),
            execution_mode: ExternalExecutionMode::SyntheticBaseline,
            graphiti_repo: "OnixResearch/memory-lab".into(),
            graphiti_commit: "local-synthetic".into(),
            backend_engine: "in-memory-overwrite-map".into(),
            backend_version: "0.1.0".into(),
            backend_commit: None,
            store_mode: "in-memory".into(),
            server_flags: Vec::new(),
            bolt_uri: "n/a".into(),
            ingestion_mode: "direct_event_stream".into(),
            model_id: "none".into(),
            prompt_revision: "none".into(),
            query_policy: "latest_overwrite".into(),
            adapter_revision: "memory-lab.synthetic.v1".into(),
            derived_group_id: "exp:latest-assertion".into(),
            group_id_is_caller_authorization: false,
            isolated_state_id: "state-latest-assertion-06".into(),
            capabilities: latest_caps,
        })),
        Box::new(UnavailableLiveGraphitiArm {
            descriptor: GraphitiConditionDescriptor {
                arm_name: "graphiti-neo4j-live-unavailable".into(),
                condition_label: "Graphiti-on-Neo4j (live Python + Neo4j runtime)".into(),
                execution_mode: ExternalExecutionMode::UnavailableExternalRuntime,
                graphiti_repo: "getzep/graphiti".into(),
                graphiti_commit: GRAPHITI_PINNED_COMMIT.into(),
                backend_engine: "neo4j".into(),
                backend_version: NEO4J_PINNED_VERSION.into(),
                backend_commit: None,
                store_mode: "external-neo4j-server".into(),
                server_flags: vec!["--database=neo4j".into()],
                bolt_uri: "bolt://127.0.0.1:7687".into(),
                ingestion_mode: "live_graphiti_python_driver".into(),
                model_id: "external-llm-unconfigured".into(),
                prompt_revision: "graphiti-upstream-869c1b27".into(),
                query_policy: "live_hybrid_search".into(),
                adapter_revision: "memory-lab.graphiti-live-shell.v1".into(),
                derived_group_id: "exp:graphiti-neo4j-live".into(),
                group_id_is_caller_authorization: false,
                isolated_state_id: "state-graphiti-neo4j-live-07".into(),
                capabilities: unavail_caps,
            },
            reason: "live Graphiti Python package, Neo4j Bolt daemon, and model runtime are not provisioned in the offline zero-dependency harness".into(),
        }),
        Box::new(UnavailableLiveGraphitiArm {
            descriptor: GraphitiConditionDescriptor {
                arm_name: "graphiti-relate-live-unavailable".into(),
                condition_label: "Graphiti-on-Relate (live Python + relate serve runtime)".into(),
                execution_mode: ExternalExecutionMode::UnavailableExternalRuntime,
                graphiti_repo: "getzep/graphiti".into(),
                graphiti_commit: GRAPHITI_PINNED_COMMIT.into(),
                backend_engine: "relate".into(),
                backend_version: RELATE_PINNED_VERSION.into(),
                backend_commit: Some(RELATE_PINNED_COMMIT.into()),
                store_mode: "external-relate-serve-memory".into(),
                server_flags: vec![
                    "relate".into(),
                    "serve".into(),
                    "--memory".into(),
                    "--bolt".into(),
                    "7688".into(),
                ],
                bolt_uri: "bolt://127.0.0.1:7688".into(),
                ingestion_mode: "live_graphiti_python_driver".into(),
                model_id: "external-llm-unconfigured".into(),
                prompt_revision: "graphiti-upstream-869c1b27".into(),
                query_policy: "live_hybrid_search".into(),
                adapter_revision: "memory-lab.graphiti-live-shell.v1".into(),
                derived_group_id: "exp:graphiti-relate-live".into(),
                group_id_is_caller_authorization: false,
                isolated_state_id: "state-graphiti-relate-live-08".into(),
                capabilities: unavail_caps,
            },
            reason: "live Graphiti Python package and `relate serve` binary are not provisioned in the offline zero-dependency harness".into(),
        }),
    ]
}
