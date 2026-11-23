//! Authored fixture and Relate per-statement compatibility screening table
//! for the pinned Graphiti temporal-graph adapter benchmark (#11).

use crate::graphiti_adapter::{
    GraphitiCheckpoint, GraphitiEvent, GraphitiQueryKind, GraphitiQuerySpec, GraphitiSuite,
    StatementCompatibilityRow, StatementCompatibilityStatus, GRAPHITI_SUITE_ID,
};
use crate::retrieval_reader::EvalFamily;

pub fn graphiti_adapter_suite() -> GraphitiSuite {
    let relate_compatibility_screen = vec![
        StatementCompatibilityRow {
            statement_id: "stmt-fulltext-index-nodes".into(),
            category: "index_build".into(),
            graphiti_surface: "graphiti_core/graph_queries.py#L101-L110".into(),
            template: "CREATE FULLTEXT INDEX node_name_and_summary IF NOT EXISTS FOR (n:Entity) ON EACH [n.name, n.summary]".into(),
            neo4j_status: StatementCompatibilityStatus::Pass,
            relate_status: StatementCompatibilityStatus::Pass,
            patched_graphiti: false,
            detail: "Standard openCypher fulltext index DDL accepted by Relate v1.1.1 Bolt server.".into(),
        },
        StatementCompatibilityRow {
            statement_id: "stmt-fulltext-index-options".into(),
            category: "index_build".into(),
            graphiti_surface: "graphiti_core/graph_queries.py#L101-L110".into(),
            template: "CREATE FULLTEXT INDEX edge_name_and_fact IF NOT EXISTS FOR ()-[e:RELATES_TO]-() ON EACH [e.name, e.fact] OPTIONS {indexConfig: {`fulltext.analyzer`: 'standard'}}".into(),
            neo4j_status: StatementCompatibilityStatus::Pass,
            relate_status: StatementCompatibilityStatus::Fail,
            patched_graphiti: false,
            detail: "Neo4j-specific OPTIONS analyzer map rejected by unpatched Relate openCypher parser; kept visible without patching Graphiti.".into(),
        },
        StatementCompatibilityRow {
            statement_id: "stmt-entity-edge-merge".into(),
            category: "write_persistence".into(),
            graphiti_surface: "graphiti_core/models/edges/edge_db_queries.py".into(),
            template: "MERGE (s:Entity {uuid: $src_uuid}) MERGE (t:Entity {uuid: $dst_uuid}) MERGE (s)-[r:RELATES_TO {uuid: $edge_uuid}]->(t) SET r.fact = $fact, r.valid_at = $valid_at, r.invalid_at = $invalid_at".into(),
            neo4j_status: StatementCompatibilityStatus::Pass,
            relate_status: StatementCompatibilityStatus::Pass,
            patched_graphiti: false,
            detail: "UUID-keyed MERGE/SET executes on both Neo4j and Relate; note mutable edge update by UUID does not prove immutable historical replay.".into(),
        },
        StatementCompatibilityRow {
            statement_id: "stmt-fulltext-query-nodes".into(),
            category: "retrieval_query".into(),
            graphiti_surface: "graphiti_core/graph_queries.py#L118".into(),
            template: "CALL db.index.fulltext.queryNodes('node_name_and_summary', $query) YIELD node, score RETURN node, score".into(),
            neo4j_status: StatementCompatibilityStatus::Pass,
            relate_status: StatementCompatibilityStatus::Pass,
            patched_graphiti: false,
            detail: "Supported under Relate ADR 0578 fulltext procedure surface.".into(),
        },
        StatementCompatibilityRow {
            statement_id: "stmt-fulltext-query-relationships".into(),
            category: "retrieval_query".into(),
            graphiti_surface: "graphiti_core/graph_queries.py#L134".into(),
            template: "CALL db.index.fulltext.queryRelationships('edge_name_and_fact', $query) YIELD relationship, score RETURN relationship, score".into(),
            neo4j_status: StatementCompatibilityStatus::Pass,
            relate_status: StatementCompatibilityStatus::ShapeDifference,
            patched_graphiti: false,
            detail: "Returns matching relationship records with deterministic UUID tie-breaking on equal BM25 scores (differs from Neo4j insertion-order tie-breaking).".into(),
        },
        StatementCompatibilityRow {
            statement_id: "stmt-episode-delete".into(),
            category: "maintenance_delete".into(),
            graphiti_surface: "graphiti_core/edges.py".into(),
            template: "MATCH (ep:Episodic {uuid: $episode_id}) DETACH DELETE ep".into(),
            neo4j_status: StatementCompatibilityStatus::Pass,
            relate_status: StatementCompatibilityStatus::Pass,
            patched_graphiti: false,
            detail: "Deletes episode node on both engines; derived edge cleanup requires explicit episode provenance match.".into(),
        },
    ];

    let checkpoints = vec![
        GraphitiCheckpoint {
            id: "cp-1-initial".into(),
            epoch: 1,
            events: vec![
                GraphitiEvent::AddEpisodeAssertion {
                    episode_id: "ep-01".into(),
                    assertion_id: "g-city-1".into(),
                    key: "service.region".into(),
                    value: "us-east-1".into(),
                    valid_from_epoch: 1,
                    source_text: "Deployment runbook v1: service.region is us-east-1.".into(),
                    extraction_ambiguous: false,
                },
                GraphitiEvent::AddEpisodeAssertion {
                    episode_id: "ep-02".into(),
                    assertion_id: "g-owner-1".into(),
                    key: "service.owner".into(),
                    value: "team-atlas".into(),
                    valid_from_epoch: 1,
                    source_text: "Ownership registry: service.owner is team-atlas.".into(),
                    extraction_ambiguous: false,
                },
                GraphitiEvent::AddEpisodeAssertion {
                    episode_id: "ep-03".into(),
                    assertion_id: "g-tier-1".into(),
                    key: "service.tier".into(),
                    value: "gold".into(),
                    valid_from_epoch: 1,
                    source_text: "SLA memo: service.tier is gold.".into(),
                    extraction_ambiguous: false,
                },
            ],
            queries: vec![
                GraphitiQuerySpec {
                    query_id: "q-initial-region".into(),
                    family: EvalFamily::Development,
                    kind: GraphitiQueryKind::InitialFact,
                    key: "service.region".into(),
                    as_of_knowledge_epoch: None,
                    context_budget_bytes: 2048,
                    private_expected_note: "initial region us-east-1".into(),
                },
                GraphitiQuerySpec {
                    query_id: "q-unknown-budget".into(),
                    family: EvalFamily::Development,
                    kind: GraphitiQueryKind::UnknownFact,
                    key: "service.budget_code".into(),
                    as_of_knowledge_epoch: None,
                    context_budget_bytes: 2048,
                    private_expected_note: "missing fact must return semantic Unknown".into(),
                },
            ],
        },
        GraphitiCheckpoint {
            id: "cp-2-correction-and-duplicate-support".into(),
            epoch: 2,
            events: vec![
                // Correction of service.region
                GraphitiEvent::RetractAssertion {
                    assertion_id: "g-city-1".into(),
                    epoch: 2,
                },
                GraphitiEvent::AddEpisodeAssertion {
                    episode_id: "ep-04".into(),
                    assertion_id: "g-city-2".into(),
                    key: "service.region".into(),
                    value: "eu-central-1".into(),
                    valid_from_epoch: 2,
                    source_text: "Migration ticket #42: service.region moved to eu-central-1."
                        .into(),
                    extraction_ambiguous: false,
                },
                // Duplicate independent support for service.tier = gold
                GraphitiEvent::AddEpisodeAssertion {
                    episode_id: "ep-05".into(),
                    assertion_id: "g-tier-2".into(),
                    key: "service.tier".into(),
                    value: "gold".into(),
                    valid_from_epoch: 2,
                    source_text: "Independent billing audit confirms service.tier is gold.".into(),
                    extraction_ambiguous: false,
                },
            ],
            queries: vec![
                GraphitiQuerySpec {
                    query_id: "q-corrected-region".into(),
                    family: EvalFamily::Selection,
                    kind: GraphitiQueryKind::Correction,
                    key: "service.region".into(),
                    as_of_knowledge_epoch: None,
                    context_budget_bytes: 2048,
                    private_expected_note: "corrected to eu-central-1".into(),
                },
                GraphitiQuerySpec {
                    query_id: "q-duplicate-tier".into(),
                    family: EvalFamily::Selection,
                    kind: GraphitiQueryKind::DuplicateIndependentSupport,
                    key: "service.tier".into(),
                    as_of_knowledge_epoch: None,
                    context_budget_bytes: 2048,
                    private_expected_note: "two independent supports for gold".into(),
                },
                GraphitiQuerySpec {
                    query_id: "q-unaffected-owner".into(),
                    family: EvalFamily::Selection,
                    kind: GraphitiQueryKind::UnaffectedFact,
                    key: "service.owner".into(),
                    as_of_knowledge_epoch: None,
                    context_budget_bytes: 2048,
                    private_expected_note: "owner unaffected = team-atlas".into(),
                },
            ],
        },
        GraphitiCheckpoint {
            id: "cp-3-conflict-and-partial-withdrawal".into(),
            epoch: 3,
            events: vec![
                // Overlapping conflicting claim without retracting g-city-2!
                GraphitiEvent::AddEpisodeAssertion {
                    episode_id: "ep-06".into(),
                    assertion_id: "g-city-3".into(),
                    key: "service.region".into(),
                    value: "ap-northeast-1".into(),
                    valid_from_epoch: 3,
                    source_text: "Unreconciled regional failover note claims service.region is ap-northeast-1.".into(),
                    extraction_ambiguous: true,
                },
                // Remove one support of service.tier; g-tier-2 must survive.
                GraphitiEvent::RetractAssertion {
                    assertion_id: "g-tier-1".into(),
                    epoch: 3,
                },
            ],
            queries: vec![
                GraphitiQuerySpec {
                    query_id: "q-conflict-region".into(),
                    family: EvalFamily::Final,
                    kind: GraphitiQueryKind::OverlappingConflict,
                    key: "service.region".into(),
                    as_of_knowledge_epoch: None,
                    context_budget_bytes: 2048,
                    private_expected_note: "simultaneous conflict [ap-northeast-1, eu-central-1]; Graphiti auto-invalidation mismatch must stay visible".into(),
                },
                GraphitiQuerySpec {
                    query_id: "q-partial-withdrawal-tier".into(),
                    family: EvalFamily::Final,
                    kind: GraphitiQueryKind::RemoveOneSupport,
                    key: "service.tier".into(),
                    as_of_knowledge_epoch: None,
                    context_budget_bytes: 2048,
                    private_expected_note: "gold survives via g-tier-2".into(),
                },
            ],
        },
        GraphitiCheckpoint {
            id: "cp-4-episode-delete-and-historical-replay".into(),
            epoch: 4,
            events: vec![
                // Delete episode ep-05, removing final support g-tier-2 for service.tier.
                GraphitiEvent::DeleteEpisode {
                    episode_id: "ep-05".into(),
                    epoch: 4,
                },
                // Retract g-city-3 to resolve conflict back to eu-central-1.
                GraphitiEvent::RetractAssertion {
                    assertion_id: "g-city-3".into(),
                    epoch: 4,
                },
            ],
            queries: vec![
                GraphitiQuerySpec {
                    query_id: "q-episode-delete-tier".into(),
                    family: EvalFamily::Final,
                    kind: GraphitiQueryKind::EpisodeDeletionEffect,
                    key: "service.tier".into(),
                    as_of_knowledge_epoch: None,
                    context_budget_bytes: 2048,
                    private_expected_note: "deleting ep-05 withdraws final support -> Unknown".into(),
                },
                GraphitiQuerySpec {
                    query_id: "q-resolved-region".into(),
                    family: EvalFamily::Final,
                    kind: GraphitiQueryKind::FinalSupportWithdrawal,
                    key: "service.region".into(),
                    as_of_knowledge_epoch: None,
                    context_budget_bytes: 2048,
                    private_expected_note: "g-city-3 retracted; eu-central-1 remains".into(),
                },
                GraphitiQuerySpec {
                    query_id: "q-historical-epoch-1-region".into(),
                    family: EvalFamily::Final,
                    kind: GraphitiQueryKind::HistoricalKnowledgeReplay,
                    key: "service.region".into(),
                    as_of_knowledge_epoch: Some(1),
                    context_budget_bytes: 2048,
                    private_expected_note: "immutable historical replay at epoch 1 = us-east-1; Graphiti UUID edge updates do not prove immutable replay".into(),
                },
                GraphitiQuerySpec {
                    query_id: "q-final-unaffected-owner".into(),
                    family: EvalFamily::Final,
                    kind: GraphitiQueryKind::UnaffectedFact,
                    key: "service.owner".into(),
                    as_of_knowledge_epoch: None,
                    context_budget_bytes: 2048,
                    private_expected_note: "owner still team-atlas".into(),
                },
            ],
        },
    ];

    GraphitiSuite {
        id: GRAPHITI_SUITE_ID.into(),
        reader_policy_id: "answer-blind-deterministic-reader-v1".into(),
        context_budget_bytes: 2048,
        relate_compatibility_screen,
        checkpoints,
    }
}
