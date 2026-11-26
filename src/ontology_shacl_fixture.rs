//! Deterministic benchmark suites and formal RDF/OWL + SHACL schema for
//! OnixResearch/memory-lab#23 (default-off).
//!
//! Pure functional module: zero I/O, zero clocks/env/global state.

use std::collections::{BTreeMap, BTreeSet};

use crate::bitemporal::{FactKind, UtcTimestamp, ValidBound, ValidInterval};
use crate::ontology_shacl::{
    BitemporalCheckpoint, BitemporalQueryCategory, BitemporalQuerySpec, BitemporalSuite,
    BitemporalTripleAssertion, CandidateRepairOption, CorrectionCheckpoint, CorrectionQueryKind,
    CorrectionQuerySpec, CorrectionSuite, OntologySchema, OntologyShaclSuite, PredicateShape,
    VisibleBitemporalCommit, VisibleBitemporalEvent, VisibleBitemporalQuery,
    VisibleCorrectionEvent, VisibleCorrectionQuery, ONTOLOGY_SHACL_SUITE_ID,
};

fn ts(rfc3339: &str) -> UtcTimestamp {
    UtcTimestamp::parse_rfc3339(rfc3339).expect("valid static RFC 3339 timestamp")
}

pub fn default_ontology_schema() -> OntologySchema {
    let classes: BTreeSet<String> = [
        "Thing",
        "ServiceNode",
        "ActiveDeployment",
        "DecommissionedDeployment",
        "EvidenceRecord",
        "DerivedVerdict",
        "VerifiedPass",
        "RetractedErratum",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    let disjoint_pairs: BTreeSet<(String, String)> = [
        OntologySchema::canonical_disjoint_pair("ActiveDeployment", "DecommissionedDeployment"),
        OntologySchema::canonical_disjoint_pair("VerifiedPass", "RetractedErratum"),
    ]
    .into_iter()
    .collect();

    let mut predicate_shapes = BTreeMap::new();
    for (pred, domain, range, max_count) in [
        ("rdf:type", "Thing", "OwlClass", None),
        ("hasPrimaryRegion", "ServiceNode", "RegionLiteral", Some(1)),
        (
            "hasActiveEndpoint",
            "ActiveDeployment",
            "EndpointLiteral",
            Some(1),
        ),
        (
            "hasDecommissionReason",
            "DecommissionedDeployment",
            "ReasonLiteral",
            Some(1),
        ),
        ("hasParityScore", "EvidenceRecord", "ScoreLiteral", Some(1)),
        ("hasReleaseStatus", "DerivedVerdict", "GateStatus", Some(1)),
        ("hasNeighborTag", "ServiceNode", "TagLiteral", Some(1)),
    ] {
        predicate_shapes.insert(
            pred.to_string(),
            PredicateShape {
                predicate: pred.to_string(),
                domain_class: domain.to_string(),
                range_type: range.to_string(),
                max_count,
            },
        );
    }

    OntologySchema {
        schema_id: "memory-lab-owl-shacl-schema-v1".into(),
        classes,
        disjoint_pairs,
        predicate_shapes,
    }
}

pub fn default_ontology_shacl_suite() -> OntologyShaclSuite {
    OntologyShaclSuite {
        id: ONTOLOGY_SHACL_SUITE_ID.into(),
        schema: default_ontology_schema(),
        correction: correction_suite(),
        bitemporal: bitemporal_suite(),
    }
}

pub fn correction_suite() -> CorrectionSuite {
    CorrectionSuite {
        id: "ontology-shacl-correction-v1".into(),
        checkpoints: vec![
            CorrectionCheckpoint {
                id: "corr_cp1_initial_schema_and_repair".into(),
                events: vec![
                    VisibleCorrectionEvent::AssertTriple {
                        id: "a.svc_alpha_type".into(),
                        source_id: "src.infra_manifest".into(),
                        subject: "svc.alpha".into(),
                        proposed_subject_type: "Thing".into(),
                        predicate: "rdf:type".into(),
                        proposed_object: "ActiveDeployment".into(),
                        proposed_object_type: "OwlClass".into(),
                        supersedes: vec![],
                        repair_option: None,
                        token_count: 20,
                    },
                    VisibleCorrectionEvent::AssertTriple {
                        id: "a.svc_alpha_region".into(),
                        source_id: "src.infra_manifest".into(),
                        subject: "svc.alpha".into(),
                        proposed_subject_type: "ServiceNode".into(),
                        predicate: "hasPrimaryRegion".into(),
                        proposed_object: "us_west_2".into(),
                        proposed_object_type: "RegionLiteral".into(),
                        supersedes: vec![],
                        repair_option: None,
                        token_count: 22,
                    },
                    // Repairable candidate extraction: wrong domain/range fixed by closed-loop SHACL feedback.
                    VisibleCorrectionEvent::AssertTriple {
                        id: "a.svc_delta_region_noisy".into(),
                        source_id: "src.llm_extractor_pass0".into(),
                        subject: "svc.delta".into(),
                        proposed_subject_type: "UntypedEntity".into(),
                        predicate: "hasPrimaryRegion".into(),
                        proposed_object: "region:eu-central-1".into(),
                        proposed_object_type: "RawAliasLiteral".into(),
                        supersedes: vec![],
                        repair_option: Some(CandidateRepairOption {
                            repaired_subject_type: Some("ServiceNode".into()),
                            repaired_object: Some("eu_central_1".into()),
                            repaired_object_type: Some("RegionLiteral".into()),
                        }),
                        token_count: 26,
                    },
                    // Unrepairable out-of-domain hallucination: EvidenceRecord cannot hold hasActiveEndpoint.
                    VisibleCorrectionEvent::AssertTriple {
                        id: "a.run_r13_hallucinated_endpoint".into(),
                        source_id: "src.llm_extractor_hallucination".into(),
                        subject: "run.r13".into(),
                        proposed_subject_type: "EvidenceRecord".into(),
                        predicate: "hasActiveEndpoint".into(),
                        proposed_object: "https://hallucinated.invalid".into(),
                        proposed_object_type: "EndpointLiteral".into(),
                        supersedes: vec![],
                        repair_option: None,
                        token_count: 24,
                    },
                    VisibleCorrectionEvent::AssertTriple {
                        id: "a.run_r13".into(),
                        source_id: "src.eval_harness_r13".into(),
                        subject: "run.r13".into(),
                        proposed_subject_type: "EvidenceRecord".into(),
                        predicate: "hasParityScore".into(),
                        proposed_object: "0.72_legacy".into(),
                        proposed_object_type: "ScoreLiteral".into(),
                        supersedes: vec![],
                        repair_option: None,
                        token_count: 24,
                    },
                    VisibleCorrectionEvent::AssertTriple {
                        id: "a.run_r16".into(),
                        source_id: "src.eval_harness_r16".into(),
                        subject: "run.r16".into(),
                        proposed_subject_type: "EvidenceRecord".into(),
                        predicate: "hasParityScore".into(),
                        proposed_object: "0.71_legacy".into(),
                        proposed_object_type: "ScoreLiteral".into(),
                        supersedes: vec![],
                        repair_option: None,
                        token_count: 24,
                    },
                    VisibleCorrectionEvent::DeriveTriple {
                        id: "a.verdict_e2".into(),
                        source_id: "src.verdict_engine".into(),
                        subject: "verdict.e2_parity".into(),
                        proposed_subject_type: "DerivedVerdict".into(),
                        predicate: "hasReleaseStatus".into(),
                        proposed_object: "parity_ok".into(),
                        proposed_object_type: "GateStatus".into(),
                        depends_on: vec!["a.run_r13".into()],
                        supersedes: vec![],
                        repair_option: None,
                        token_count: 28,
                    },
                    VisibleCorrectionEvent::DeriveTriple {
                        id: "a.verdict_release".into(),
                        source_id: "src.release_controller".into(),
                        subject: "verdict.release_gate".into(),
                        proposed_subject_type: "DerivedVerdict".into(),
                        predicate: "hasReleaseStatus".into(),
                        proposed_object: "approved_v1".into(),
                        proposed_object_type: "GateStatus".into(),
                        depends_on: vec!["a.verdict_e2".into()],
                        supersedes: vec![],
                        repair_option: None,
                        token_count: 30,
                    },
                    VisibleCorrectionEvent::AssertTriple {
                        id: "a.svc_omega_tag".into(),
                        source_id: "src.infra_manifest".into(),
                        subject: "svc.omega".into(),
                        proposed_subject_type: "ServiceNode".into(),
                        predicate: "hasNeighborTag".into(),
                        proposed_object: "fp32_strict".into(),
                        proposed_object_type: "TagLiteral".into(),
                        supersedes: vec![],
                        repair_option: None,
                        token_count: 20,
                    },
                ],
                queries: vec![
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c1_alpha_type".into(),
                            subject: "svc.alpha".into(),
                            predicate: "rdf:type".into(),
                        },
                        kind: CorrectionQueryKind::BaseActive,
                        hidden_label: "initial_alpha_active_type".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c1_delta_region".into(),
                            subject: "svc.delta".into(),
                            predicate: "hasPrimaryRegion".into(),
                        },
                        kind: CorrectionQueryKind::RepairableSchemaFact,
                        hidden_label: "closed_loop_repaired_region".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c1_r13_endpoint".into(),
                            subject: "run.r13".into(),
                            predicate: "hasActiveEndpoint".into(),
                        },
                        kind: CorrectionQueryKind::UnrepairableHallucination,
                        hidden_label: "rejected_domain_hallucination".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c1_release".into(),
                            subject: "verdict.release_gate".into(),
                            predicate: "hasReleaseStatus".into(),
                        },
                        kind: CorrectionQueryKind::TransitiveDerived,
                        hidden_label: "initial_2hop_derived".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c1_omega".into(),
                            subject: "svc.omega".into(),
                            predicate: "hasNeighborTag".into(),
                        },
                        kind: CorrectionQueryKind::NeighborControl,
                        hidden_label: "initial_neighbor_omega".into(),
                    },
                ],
            },
            CorrectionCheckpoint {
                id: "corr_cp2_contradictions_and_retraction".into(),
                events: vec![
                    // Cross-predicate owl:disjointWith clash: hasDecommissionReason implies DecommissionedDeployment.
                    VisibleCorrectionEvent::AssertTriple {
                        id: "a.svc_alpha_decomm".into(),
                        source_id: "src.erroneous_decomm_bot".into(),
                        subject: "svc.alpha".into(),
                        proposed_subject_type: "DecommissionedDeployment".into(),
                        predicate: "hasDecommissionReason".into(),
                        proposed_object: "erroneous_cutoff".into(),
                        proposed_object_type: "ReasonLiteral".into(),
                        supersedes: vec![],
                        repair_option: None,
                        token_count: 24,
                    },
                    // Functional cardinality clash (sh:maxCount 1) from two independent sources.
                    VisibleCorrectionEvent::AssertTriple {
                        id: "a.svc_gamma_r1".into(),
                        source_id: "src.team_a".into(),
                        subject: "svc.gamma".into(),
                        proposed_subject_type: "ServiceNode".into(),
                        predicate: "hasPrimaryRegion".into(),
                        proposed_object: "us_east_1".into(),
                        proposed_object_type: "RegionLiteral".into(),
                        supersedes: vec![],
                        repair_option: None,
                        token_count: 20,
                    },
                    VisibleCorrectionEvent::AssertTriple {
                        id: "a.svc_gamma_r2".into(),
                        source_id: "src.team_b".into(),
                        subject: "svc.gamma".into(),
                        proposed_subject_type: "ServiceNode".into(),
                        predicate: "hasPrimaryRegion".into(),
                        proposed_object: "ap_south_1".into(),
                        proposed_object_type: "RegionLiteral".into(),
                        supersedes: vec![],
                        repair_option: None,
                        token_count: 20,
                    },
                    // Root retraction triggering 1-hop & 2-hop transitive invalidation.
                    VisibleCorrectionEvent::RetractWithErratum {
                        id: "a.run_r13".into(),
                        reason: "legacy_defer_retracted".into(),
                        erratum_status: "measured under legacy defer".into(),
                        token_count: 22,
                    },
                ],
                queries: vec![
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c2_alpha_disjoint".into(),
                            subject: "svc.alpha".into(),
                            predicate: "rdf:type".into(),
                        },
                        kind: CorrectionQueryKind::DisjointClassConflict,
                        hidden_label: "disjoint_active_vs_decommissioned".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c2_gamma_card".into(),
                            subject: "svc.gamma".into(),
                            predicate: "hasPrimaryRegion".into(),
                        },
                        kind: CorrectionQueryKind::CardinalityConflict,
                        hidden_label: "sh_maxcount_1_conflict".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c2_r13".into(),
                            subject: "run.r13".into(),
                            predicate: "hasParityScore".into(),
                        },
                        kind: CorrectionQueryKind::RetractedRoot,
                        hidden_label: "retracted_root_r13".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c2_e2".into(),
                            subject: "verdict.e2_parity".into(),
                            predicate: "hasReleaseStatus".into(),
                        },
                        kind: CorrectionQueryKind::TransitiveInvalidated,
                        hidden_label: "transitive_1hop_e2".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c2_release".into(),
                            subject: "verdict.release_gate".into(),
                            predicate: "hasReleaseStatus".into(),
                        },
                        kind: CorrectionQueryKind::TransitiveInvalidated,
                        hidden_label: "transitive_2hop_release".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c2_omega".into(),
                            subject: "svc.omega".into(),
                            predicate: "hasNeighborTag".into(),
                        },
                        kind: CorrectionQueryKind::NeighborControl,
                        hidden_label: "unaffected_neighbor_omega".into(),
                    },
                ],
            },
            CorrectionCheckpoint {
                id: "corr_cp3_revalidation_and_supersession".into(),
                events: vec![
                    // Retracting erroneous decommission clears owl:disjointWith clash on svc.alpha.
                    VisibleCorrectionEvent::RetractWithErratum {
                        id: "a.svc_alpha_decomm".into(),
                        reason: "false_decommission_retracted".into(),
                        erratum_status: "decommission notice withdrawn".into(),
                        token_count: 20,
                    },
                    // Post-fix supersession preserving sh:maxCount 1 on run.r16.
                    VisibleCorrectionEvent::AssertTriple {
                        id: "a.run_r16_fix".into(),
                        source_id: "src.eval_harness_r16_fix".into(),
                        subject: "run.r16".into(),
                        proposed_subject_type: "EvidenceRecord".into(),
                        predicate: "hasParityScore".into(),
                        proposed_object: "0.89_fixed".into(),
                        proposed_object_type: "ScoreLiteral".into(),
                        supersedes: vec!["a.run_r16".into()],
                        repair_option: None,
                        token_count: 24,
                    },
                    // Authoritative supersession resolving svc.gamma sh:maxCount 1 clash.
                    VisibleCorrectionEvent::AssertTriple {
                        id: "a.svc_gamma_fix".into(),
                        source_id: "src.infra_arbiter".into(),
                        subject: "svc.gamma".into(),
                        proposed_subject_type: "ServiceNode".into(),
                        predicate: "hasPrimaryRegion".into(),
                        proposed_object: "us_east_2".into(),
                        proposed_object_type: "RegionLiteral".into(),
                        supersedes: vec!["a.svc_gamma_r1".into(), "a.svc_gamma_r2".into()],
                        repair_option: None,
                        token_count: 24,
                    },
                ],
                queries: vec![
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c3_alpha_resolved".into(),
                            subject: "svc.alpha".into(),
                            predicate: "rdf:type".into(),
                        },
                        kind: CorrectionQueryKind::DisjointClassResolvedAfterRetraction,
                        hidden_label: "disjoint_cleared_after_retraction".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c3_r16_fix".into(),
                            subject: "run.r16".into(),
                            predicate: "hasParityScore".into(),
                        },
                        kind: CorrectionQueryKind::PostFixSupersession,
                        hidden_label: "postfix_supersession_r16".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c3_gamma_fix".into(),
                            subject: "svc.gamma".into(),
                            predicate: "hasPrimaryRegion".into(),
                        },
                        kind: CorrectionQueryKind::PostFixSupersession,
                        hidden_label: "cardinality_resolved_by_supersession".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c3_release_still_retracted".into(),
                            subject: "verdict.release_gate".into(),
                            predicate: "hasReleaseStatus".into(),
                        },
                        kind: CorrectionQueryKind::TransitiveInvalidated,
                        hidden_label: "release_stays_retracted".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c3_missing".into(),
                            subject: "svc.missing".into(),
                            predicate: "hasPrimaryRegion".into(),
                        },
                        kind: CorrectionQueryKind::UnknownKey,
                        hidden_label: "never_asserted_unknown".into(),
                    },
                    CorrectionQuerySpec {
                        visible: VisibleCorrectionQuery {
                            id: "q_c3_omega".into(),
                            subject: "svc.omega".into(),
                            predicate: "hasNeighborTag".into(),
                        },
                        kind: CorrectionQueryKind::NeighborControl,
                        hidden_label: "final_neighbor_omega".into(),
                    },
                ],
            },
        ],
    }
}

pub fn bitemporal_suite() -> BitemporalSuite {
    BitemporalSuite {
        id: "ontology-shacl-bitemporal-v1".into(),
        checkpoints: vec![
            BitemporalCheckpoint {
                id: "bt_cp1_initial_2026_01".into(),
                commit: VisibleBitemporalCommit {
                    tx_rev: 1,
                    tx_time: ts("2026-01-10T00:00:00Z"),
                    events: vec![
                        VisibleBitemporalEvent::AssertTripleFact(Box::new(
                            BitemporalTripleAssertion {
                                id: "bt.alpha_active".into(),
                                source_id: "src.bt_infra_v1".into(),
                                subject: "svc.alpha".into(),
                                proposed_subject_type: "Thing".into(),
                                predicate: "rdf:type".into(),
                                proposed_object: "ActiveDeployment".into(),
                                proposed_object_type: "OwlClass".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-01-01T00:00:00Z")),
                                    valid_to: ValidBound::At(ts("2026-06-01T00:00:00Z")),
                                },
                                depends_on: vec![],
                                supersedes: vec![],
                                repair_option: None,
                                token_count: 24,
                            },
                        )),
                        VisibleBitemporalEvent::AssertTripleFact(Box::new(
                            BitemporalTripleAssertion {
                                id: "bt.alpha_region".into(),
                                source_id: "src.bt_infra_v1".into(),
                                subject: "svc.alpha".into(),
                                proposed_subject_type: "ServiceNode".into(),
                                predicate: "hasPrimaryRegion".into(),
                                proposed_object: "us_west_2".into(),
                                proposed_object_type: "RegionLiteral".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-01-01T00:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on: vec![],
                                supersedes: vec![],
                                repair_option: None,
                                token_count: 24,
                            },
                        )),
                        VisibleBitemporalEvent::AssertTripleFact(Box::new(
                            BitemporalTripleAssertion {
                                id: "bt.delta_region_noisy".into(),
                                source_id: "src.bt_llm_pass0".into(),
                                subject: "svc.delta".into(),
                                proposed_subject_type: "UntypedEntity".into(),
                                predicate: "hasPrimaryRegion".into(),
                                proposed_object: "region:eu-west-1".into(),
                                proposed_object_type: "RawAliasLiteral".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-01-01T00:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on: vec![],
                                supersedes: vec![],
                                repair_option: Some(CandidateRepairOption {
                                    repaired_subject_type: Some("ServiceNode".into()),
                                    repaired_object: Some("eu_west_1".into()),
                                    repaired_object_type: Some("RegionLiteral".into()),
                                }),
                                token_count: 26,
                            },
                        )),
                        VisibleBitemporalEvent::AssertTripleFact(Box::new(
                            BitemporalTripleAssertion {
                                id: "bt.auth_key".into(),
                                source_id: "src.bt_security_v1".into(),
                                subject: "svc.auth".into(),
                                proposed_subject_type: "ActiveDeployment".into(),
                                predicate: "hasActiveEndpoint".into(),
                                proposed_object: "https://hmac-v1.internal".into(),
                                proposed_object_type: "EndpointLiteral".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-01-01T00:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on: vec![],
                                supersedes: vec![],
                                repair_option: None,
                                token_count: 22,
                            },
                        )),
                        VisibleBitemporalEvent::AssertTripleFact(Box::new(
                            BitemporalTripleAssertion {
                                id: "bt.temp_unknown_end".into(),
                                source_id: "src.bt_temp".into(),
                                subject: "svc.temp".into(),
                                proposed_subject_type: "ServiceNode".into(),
                                predicate: "hasPrimaryRegion".into(),
                                proposed_object: "ap_east_1".into(),
                                proposed_object_type: "RegionLiteral".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-01-01T00:00:00Z")),
                                    valid_to: ValidBound::Unknown,
                                },
                                depends_on: vec![],
                                supersedes: vec![],
                                repair_option: None,
                                token_count: 20,
                            },
                        )),
                    ],
                },
                current_world_time: ts("2026-01-10T00:00:00Z"),
                queries: vec![
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "q_bt1_alpha_reg".into(),
                            subject: "svc.alpha".into(),
                            predicate: "hasPrimaryRegion".into(),
                            as_of_valid_time: ts("2026-01-10T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-10T00:00:00Z"),
                            as_of_tx_rev: 1,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        is_ontology_constraint_check: false,
                        hidden_label: "bt_cp1_alpha_region".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "q_bt1_delta_repaired".into(),
                            subject: "svc.delta".into(),
                            predicate: "hasPrimaryRegion".into(),
                            as_of_valid_time: ts("2026-01-10T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-10T00:00:00Z"),
                            as_of_tx_rev: 1,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        is_ontology_constraint_check: true,
                        hidden_label: "bt_cp1_delta_repaired".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "q_bt1_unknown_bound".into(),
                            subject: "svc.temp".into(),
                            predicate: "hasPrimaryRegion".into(),
                            as_of_valid_time: ts("2026-01-10T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-10T00:00:00Z"),
                            as_of_tx_rev: 1,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: true,
                        is_ontology_constraint_check: false,
                        hidden_label: "bt_cp1_unknown_end_abstain".into(),
                    },
                ],
            },
            BitemporalCheckpoint {
                id: "bt_cp2_lifecycle_and_backdated_correction".into(),
                commit: VisibleBitemporalCommit {
                    tx_rev: 2,
                    // +02:00 normalizes to 2026-06-15T00:00:00Z
                    tx_time: ts("2026-06-15T02:00:00+02:00"),
                    events: vec![
                        // Non-overlapping lifecycle transition: valid_from == old valid_to (2026-06-01Z).
                        VisibleBitemporalEvent::AssertTripleFact(Box::new(
                            BitemporalTripleAssertion {
                                id: "bt.alpha_decomm".into(),
                                source_id: "src.bt_infra_v2".into(),
                                subject: "svc.alpha".into(),
                                proposed_subject_type: "Thing".into(),
                                predicate: "rdf:type".into(),
                                proposed_object: "DecommissionedDeployment".into(),
                                proposed_object_type: "OwlClass".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-06-01T00:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on: vec![],
                                supersedes: vec![],
                                repair_option: None,
                                token_count: 24,
                            },
                        )),
                        // Backdated correction superseding bt.alpha_region from 2026-03-01Z.
                        VisibleBitemporalEvent::AssertTripleFact(Box::new(
                            BitemporalTripleAssertion {
                                id: "bt.alpha_region_corr".into(),
                                source_id: "src.bt_infra_v2".into(),
                                subject: "svc.alpha".into(),
                                proposed_subject_type: "ServiceNode".into(),
                                predicate: "hasPrimaryRegion".into(),
                                proposed_object: "us_central_1".into(),
                                proposed_object_type: "RegionLiteral".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-03-01T00:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on: vec![],
                                supersedes: vec!["bt.alpha_region".into()],
                                repair_option: None,
                                token_count: 26,
                            },
                        )),
                        VisibleBitemporalEvent::AssertTripleFact(Box::new(
                            BitemporalTripleAssertion {
                                id: "bt.derived_gate_v2".into(),
                                source_id: "src.bt_gate".into(),
                                subject: "verdict.bt_gate".into(),
                                proposed_subject_type: "DerivedVerdict".into(),
                                predicate: "hasReleaseStatus".into(),
                                proposed_object: "approved_bt_v2".into(),
                                proposed_object_type: "GateStatus".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-03-01T00:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on: vec!["bt.alpha_region_corr".into()],
                                supersedes: vec![],
                                repair_option: None,
                                token_count: 26,
                            },
                        )),
                    ],
                },
                current_world_time: ts("2026-06-15T00:00:00Z"),
                queries: vec![
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "q_bt2_alpha_phase_cur".into(),
                            subject: "svc.alpha".into(),
                            predicate: "rdf:type".into(),
                            as_of_valid_time: ts("2026-06-15T00:00:00Z"),
                            as_of_tx_time: ts("2026-06-15T00:00:00Z"),
                            as_of_tx_rev: 2,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: true,
                        is_ontology_constraint_check: true,
                        hidden_label: "non_overlapping_lifecycle_decommissioned".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "q_bt2_alpha_phase_old_vt".into(),
                            subject: "svc.alpha".into(),
                            predicate: "rdf:type".into(),
                            as_of_valid_time: ts("2026-05-15T00:00:00Z"),
                            as_of_tx_time: ts("2026-06-15T00:00:00Z"),
                            as_of_tx_rev: 2,
                        },
                        category: BitemporalQueryCategory::WorldTimeHistory,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        is_ontology_constraint_check: true,
                        hidden_label: "historical_valid_time_active".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "q_bt2_alpha_reg_delayed".into(),
                            subject: "svc.alpha".into(),
                            predicate: "hasPrimaryRegion".into(),
                            as_of_valid_time: ts("2026-04-01T00:00:00Z"),
                            as_of_tx_time: ts("2026-06-15T00:00:00Z"),
                            as_of_tx_rev: 2,
                        },
                        category: BitemporalQueryCategory::WorldTimeHistory,
                        is_delayed_correction: true,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        is_ontology_constraint_check: false,
                        hidden_label: "delayed_correction_us_central_1".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "q_bt2_alpha_reg_tx1".into(),
                            subject: "svc.alpha".into(),
                            predicate: "hasPrimaryRegion".into(),
                            as_of_valid_time: ts("2026-04-01T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-10T00:00:00Z"),
                            as_of_tx_rev: 1,
                        },
                        category: BitemporalQueryCategory::RevisionTimeHistory,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        is_ontology_constraint_check: false,
                        hidden_label: "tx1_must_not_leak_tx2".into(),
                    },
                ],
            },
            BitemporalCheckpoint {
                id: "bt_cp3_overlapping_disjoint_truncation_withdraw".into(),
                commit: VisibleBitemporalCommit {
                    tx_rev: 3,
                    tx_time: ts("2026-07-01T00:00:00Z"),
                    events: vec![
                        VisibleBitemporalEvent::AssertTripleFact(Box::new(
                            BitemporalTripleAssertion {
                                id: "bt.beta_active".into(),
                                source_id: "src.bt_infra_v3".into(),
                                subject: "svc.beta".into(),
                                proposed_subject_type: "Thing".into(),
                                predicate: "rdf:type".into(),
                                proposed_object: "ActiveDeployment".into(),
                                proposed_object_type: "OwlClass".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-05-01T00:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on: vec![],
                                supersedes: vec![],
                                repair_option: None,
                                token_count: 22,
                            },
                        )),
                        VisibleBitemporalEvent::AssertTripleFact(Box::new(
                            BitemporalTripleAssertion {
                                id: "bt.beta_decomm".into(),
                                source_id: "src.bt_audit_bot".into(),
                                subject: "svc.beta".into(),
                                proposed_subject_type: "DecommissionedDeployment".into(),
                                predicate: "hasDecommissionReason".into(),
                                proposed_object: "audit_hold".into(),
                                proposed_object_type: "ReasonLiteral".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-06-20T00:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on: vec![],
                                supersedes: vec![],
                                repair_option: None,
                                token_count: 22,
                            },
                        )),
                        VisibleBitemporalEvent::TruncateValidTime {
                            id: "bt.tr_delta".into(),
                            source_id: "src.bt_infra_v3".into(),
                            target_assertion_id: "bt.delta_region_noisy".into(),
                            new_valid_to: ValidBound::At(ts("2026-06-30T00:00:00Z")),
                            reason: "region_decommissioned".into(),
                            token_count: 18,
                        },
                        VisibleBitemporalEvent::WithdrawFact {
                            id: "bt.wd_alpha_corr".into(),
                            source_id: "src.bt_infra_v3".into(),
                            target_assertion_id: "bt.alpha_region_corr".into(),
                            reason: "corrupted_migration_feed".into(),
                            token_count: 18,
                        },
                    ],
                },
                current_world_time: ts("2026-07-01T00:00:00Z"),
                queries: vec![
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "q_bt3_beta_disjoint".into(),
                            subject: "svc.beta".into(),
                            predicate: "rdf:type".into(),
                            as_of_valid_time: ts("2026-07-01T00:00:00Z"),
                            as_of_tx_time: ts("2026-07-01T00:00:00Z"),
                            as_of_tx_rev: 3,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        is_ontology_constraint_check: true,
                        hidden_label: "overlapping_disjoint_conflict".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "q_bt3_delta_truncated".into(),
                            subject: "svc.delta".into(),
                            predicate: "hasPrimaryRegion".into(),
                            as_of_valid_time: ts("2026-06-30T00:00:00Z"),
                            as_of_tx_time: ts("2026-07-01T00:00:00Z"),
                            as_of_tx_rev: 3,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: true,
                        is_ontology_constraint_check: false,
                        hidden_label: "half_open_truncation_boundary".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "q_bt3_derived_gate_withdrawn".into(),
                            subject: "verdict.bt_gate".into(),
                            predicate: "hasReleaseStatus".into(),
                            as_of_valid_time: ts("2026-07-01T00:00:00Z"),
                            as_of_tx_time: ts("2026-07-01T00:00:00Z"),
                            as_of_tx_rev: 3,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        is_ontology_constraint_check: true,
                        hidden_label: "transitive_withdrawal_invalidates_gate".into(),
                    },
                ],
            },
            BitemporalCheckpoint {
                id: "bt_cp4_erasure_and_revalidation".into(),
                commit: VisibleBitemporalCommit {
                    tx_rev: 4,
                    tx_time: ts("2026-08-01T00:00:00Z"),
                    events: vec![
                        VisibleBitemporalEvent::EraseFact {
                            id: "bt.erase_auth".into(),
                            source_id: "src.privacy_officer".into(),
                            target_assertion_id: "bt.auth_key".into(),
                            reason: "policy_secret_erasure".into(),
                            token_count: 16,
                        },
                        VisibleBitemporalEvent::WithdrawFact {
                            id: "bt.wd_beta_decomm".into(),
                            source_id: "src.bt_audit_fix".into(),
                            target_assertion_id: "bt.beta_decomm".into(),
                            reason: "false_positive_audit_hold".into(),
                            token_count: 18,
                        },
                    ],
                },
                current_world_time: ts("2026-08-01T00:00:00Z"),
                queries: vec![
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "q_bt4_erased_cur".into(),
                            subject: "svc.auth".into(),
                            predicate: "hasActiveEndpoint".into(),
                            as_of_valid_time: ts("2026-08-01T00:00:00Z"),
                            as_of_tx_time: ts("2026-08-01T00:00:00Z"),
                            as_of_tx_rev: 4,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: false,
                        is_erasure_check: true,
                        is_boundary_or_unknown: false,
                        is_ontology_constraint_check: false,
                        hidden_label: "erased_current_must_abstain".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "q_bt4_erased_hist".into(),
                            subject: "svc.auth".into(),
                            predicate: "hasActiveEndpoint".into(),
                            as_of_valid_time: ts("2026-02-01T00:00:00Z"),
                            as_of_tx_time: ts("2026-01-10T00:00:00Z"),
                            as_of_tx_rev: 1,
                        },
                        category: BitemporalQueryCategory::RevisionTimeHistory,
                        is_delayed_correction: false,
                        is_erasure_check: true,
                        is_boundary_or_unknown: false,
                        is_ontology_constraint_check: false,
                        hidden_label: "erased_tx1_must_not_resurrect".into(),
                    },
                    BitemporalQuerySpec {
                        visible: VisibleBitemporalQuery {
                            id: "q_bt4_beta_resolved".into(),
                            subject: "svc.beta".into(),
                            predicate: "rdf:type".into(),
                            as_of_valid_time: ts("2026-08-01T00:00:00Z"),
                            as_of_tx_time: ts("2026-08-01T00:00:00Z"),
                            as_of_tx_rev: 4,
                        },
                        category: BitemporalQueryCategory::CurrentState,
                        is_delayed_correction: false,
                        is_erasure_check: false,
                        is_boundary_or_unknown: false,
                        is_ontology_constraint_check: true,
                        hidden_label: "beta_disjoint_cleared_after_withdrawal".into(),
                    },
                ],
            },
        ],
    }
}
