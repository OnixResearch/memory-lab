//! Supported changing-evidence fixture and user-supplied RDF ontology map
//! for the pinned Cognee Postgres/pgvector adapter comparison (#17).

use std::collections::BTreeMap;

use crate::cognee_adapter::{
    CogneeCheckpoint, CogneeEvent, CogneeQueryKind, CogneeQuerySpec, CogneeSuite,
    UpstreamUnverifiedClaim, COGNEE_BEAM_RUBRIC_SURFACE, COGNEE_SUITE_ID,
};
use crate::retrieval_reader::EvalFamily;

pub fn cognee_adapter_suite() -> CogneeSuite {
    let mut rdf_ontology_aliases = BTreeMap::new();
    rdf_ontology_aliases.insert(
        "org:primaryDataResidencyZone".into(),
        "company.data_residency".into(),
    );
    rdf_ontology_aliases.insert("org:chiefPrivacyOfficer".into(), "company.dpo".into());

    let upstream_unverified_claims = vec![
        UpstreamUnverifiedClaim {
            benchmark: "LoCoMo".into(),
            reported_score: "91% (poster claim, unverified)".into(),
            source_reference: "https://x.com/tricalt/status/2123445947476935050".into(),
            evaluator_surface: "upstream_external_claim".into(),
            used_as_lab_oracle: false,
            verified_by_lab: false,
        },
        UpstreamUnverifiedClaim {
            benchmark: "BEAM".into(),
            reported_score: "79% (Cognee-native rubric claim, unverified)".into(),
            source_reference: "https://x.com/tricalt/status/2123445947476935050".into(),
            evaluator_surface: COGNEE_BEAM_RUBRIC_SURFACE.into(),
            used_as_lab_oracle: false,
            verified_by_lab: false,
        },
    ];

    let checkpoints = vec![
        CogneeCheckpoint {
            id: "cp-1-initial-company-ontology".into(),
            epoch: 1,
            events: vec![
                CogneeEvent::AddDocumentFact {
                    doc_id: "cdoc-01".into(),
                    assertion_id: "cg-1".into(),
                    key: "company.data_residency".into(),
                    ontology_alias: Some("org:primaryDataResidencyZone".into()),
                    value: "eu-central".into(),
                    extraction_retry_needed: false,
                    epoch: 1,
                },
                CogneeEvent::AddDocumentFact {
                    doc_id: "cdoc-02".into(),
                    assertion_id: "cg-2".into(),
                    key: "company.dpo".into(),
                    ontology_alias: Some("org:chiefPrivacyOfficer".into()),
                    value: "dr-lin".into(),
                    extraction_retry_needed: true,
                    epoch: 1,
                },
                CogneeEvent::AddDocumentFact {
                    doc_id: "cdoc-03".into(),
                    assertion_id: "cg-3".into(),
                    key: "company.audit_cycle".into(),
                    ontology_alias: None,
                    value: "quarterly".into(),
                    extraction_retry_needed: false,
                    epoch: 1,
                },
            ],
            queries: vec![
                CogneeQuerySpec {
                    query_id: "q-ontology-residency".into(),
                    family: EvalFamily::Development,
                    kind: CogneeQueryKind::OntologyTypedEntityFact,
                    key: "company.data_residency".into(),
                    as_of_epoch: None,
                    requires_paid_auto_ontology: false,
                    context_budget_bytes: 2048,
                    private_expected_note: "eu-central (requires RDF alias resolution when ontology enabled)".into(),
                },
                CogneeQuerySpec {
                    query_id: "q-unknown-subsidiary".into(),
                    family: EvalFamily::Development,
                    kind: CogneeQueryKind::UnknownFact,
                    key: "company.subsidiary_id".into(),
                    as_of_epoch: None,
                    requires_paid_auto_ontology: false,
                    context_budget_bytes: 2048,
                    private_expected_note: "missing -> Unknown".into(),
                },
            ],
        },
        CogneeCheckpoint {
            id: "cp-2-correction-and-support".into(),
            epoch: 2,
            events: vec![
                // Document deletion + replacement document for company.audit_cycle
                CogneeEvent::DeleteDocument {
                    doc_id: "cdoc-03".into(),
                    epoch: 2,
                },
                CogneeEvent::AddDocumentFact {
                    doc_id: "cdoc-04".into(),
                    assertion_id: "cg-4".into(),
                    key: "company.audit_cycle".into(),
                    ontology_alias: None,
                    value: "monthly".into(),
                    extraction_retry_needed: false,
                    epoch: 2,
                },
                // Duplicate independent support for company.audit_cycle = monthly
                CogneeEvent::AddDocumentFact {
                    doc_id: "cdoc-05".into(),
                    assertion_id: "cg-5".into(),
                    key: "company.audit_cycle".into(),
                    ontology_alias: None,
                    value: "monthly".into(),
                    extraction_retry_needed: false,
                    epoch: 2,
                },
            ],
            queries: vec![
                CogneeQuerySpec {
                    query_id: "q-corrected-audit".into(),
                    family: EvalFamily::Selection,
                    kind: CogneeQueryKind::Correction,
                    key: "company.audit_cycle".into(),
                    as_of_epoch: None,
                    requires_paid_auto_ontology: false,
                    context_budget_bytes: 2048,
                    private_expected_note: "monthly after cdoc-03 delete + cdoc-04/05".into(),
                },
                CogneeQuerySpec {
                    query_id: "q-unaffected-dpo".into(),
                    family: EvalFamily::Selection,
                    kind: CogneeQueryKind::UnaffectedFact,
                    key: "company.dpo".into(),
                    as_of_epoch: None,
                    requires_paid_auto_ontology: false,
                    context_budget_bytes: 2048,
                    private_expected_note: "dr-lin unaffected".into(),
                },
            ],
        },
        CogneeCheckpoint {
            id: "cp-3-retraction-conflict-and-boundaries".into(),
            epoch: 3,
            events: vec![
                // Fine-grained assertion retraction (without deleting the document)
                CogneeEvent::RetractAssertion {
                    assertion_id: "cg-1".into(),
                    epoch: 3,
                },
                // Competing claim on company.audit_cycle -> conflict [annual, monthly]
                CogneeEvent::AddDocumentFact {
                    doc_id: "cdoc-06".into(),
                    assertion_id: "cg-6".into(),
                    key: "company.audit_cycle".into(),
                    ontology_alias: None,
                    value: "annual".into(),
                    extraction_retry_needed: true,
                    epoch: 3,
                },
            ],
            queries: vec![
                CogneeQuerySpec {
                    query_id: "q-retracted-residency".into(),
                    family: EvalFamily::Final,
                    kind: CogneeQueryKind::AssertionRetraction,
                    key: "company.data_residency".into(),
                    as_of_epoch: None,
                    requires_paid_auto_ontology: false,
                    context_budget_bytes: 2048,
                    private_expected_note: "cg-1 retracted -> Unknown; Cognee does not support fine-grained assertion retraction".into(),
                },
                CogneeQuerySpec {
                    query_id: "q-conflict-audit".into(),
                    family: EvalFamily::Final,
                    kind: CogneeQueryKind::OverlappingConflict,
                    key: "company.audit_cycle".into(),
                    as_of_epoch: None,
                    requires_paid_auto_ontology: false,
                    context_budget_bytes: 2048,
                    private_expected_note: "simultaneous conflict [annual, monthly]".into(),
                },
                CogneeQuerySpec {
                    query_id: "q-temporal-epoch-1-audit".into(),
                    family: EvalFamily::Final,
                    kind: CogneeQueryKind::TemporalFilterQuery,
                    key: "company.audit_cycle".into(),
                    as_of_epoch: Some(1),
                    requires_paid_auto_ontology: false,
                    context_budget_bytes: 2048,
                    private_expected_note: "temporal filtering unsupported by open-source Cognee postgres_demo".into(),
                },
                CogneeQuerySpec {
                    query_id: "q-paid-auto-ontology-probe".into(),
                    family: EvalFamily::Final,
                    kind: CogneeQueryKind::PaidAutoOntologyNonGoal,
                    key: "company.data_residency".into(),
                    as_of_epoch: None,
                    requires_paid_auto_ontology: true,
                    context_budget_bytes: 2048,
                    private_expected_note: "Cognee Cloud paid auto-ontology is an explicit non-goal / Unsupported".into(),
                },
            ],
        },
    ];

    CogneeSuite {
        id: COGNEE_SUITE_ID.into(),
        reader_policy_id: "answer-blind-deterministic-reader-v1".into(),
        context_budget_bytes: 2048,
        rdf_ontology_aliases,
        upstream_unverified_claims,
        checkpoints,
    }
}
