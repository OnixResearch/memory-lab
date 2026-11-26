//! Deterministic benchmark suites and BFO SNAP/SPAN + NeurOWL bridge-axiom
//! specification for OnixResearch/memory-lab#24 (default-off).
//!
//! Pure functional module: zero I/O, zero clocks/env/global state.

use std::collections::{BTreeMap, BTreeSet};

use crate::bitemporal::{FactKind, UtcTimestamp, ValidBound, ValidInterval};
use crate::neurowl_bfo::{
    AbductionCheckpoint, AbductionCorrectionSuite, AbductionQueryKind, AbductionQuerySpec,
    BfoBitemporalAssertion, BfoBitemporalCheckpoint, BfoBitemporalQueryCategory,
    BfoBitemporalQuerySpec, BfoBitemporalSuite, BfoCategory, BfoOntologySpec, CandidateBridgeAxiom,
    DeductiveRule, NeurowlBfoSuite, TriplePattern, VisibleAbductionEvent, VisibleAbductionQuery,
    VisibleBfoBitemporalCommit, VisibleBfoBitemporalEvent, VisibleBfoBitemporalQuery,
    NEUROWL_BFO_SUITE_ID,
};

fn ts(rfc3339: &str) -> UtcTimestamp {
    UtcTimestamp::parse_rfc3339(rfc3339).expect("valid static RFC 3339 timestamp")
}

pub fn default_bfo_ontology_spec() -> BfoOntologySpec {
    let mut entity_categories = BTreeMap::new();
    // SNAP Continuants (enduring entities with valid-time mutable states)
    for c in [
        "svc.billing",
        "svc.search",
        "svc.edge",
        "svc.control",
        "svc.healthy",
        "verdict.billing_action",
        "verdict.search_action",
        "verdict.edge_action",
        "node.alpha",
        "node.beta",
        "node.gamma",
        "node.delta",
        "verdict.bt_alpha",
        "verdict.bt_delta",
    ] {
        entity_categories.insert(c.to_string(), BfoCategory::Continuant);
    }
    // SPAN Occurrents (immutable historical processes/events)
    for o in [
        "proc.canary_19",
        "proc.loadtest_04",
        "proc.edge_probe_07",
        "proc.incident_17",
        "proc.audit_01",
        "proc.batch_41",
        "proc.scrub_09",
        "proc.sec_03",
        "proc.delta_trace_02",
    ] {
        entity_categories.insert(o.to_string(), BfoCategory::Occurrent);
    }

    let disjoint_value_pairs: BTreeSet<(String, String)> = [
        BfoOntologySpec::canonical_disjoint_pair("verified_healthy", "degraded_host"),
        BfoOntologySpec::canonical_disjoint_pair("active_canary", "decommissioned_process"),
    ]
    .into_iter()
    .collect();

    let deductive_rules = vec![DeductiveRule {
        rule_id: "tbox.oom_to_memory_pressure".into(),
        premises: vec![TriplePattern {
            subject: "svc.control".into(),
            predicate: "hasObservedSymptom".into(),
            object: "oom_spike".into(),
        }],
        conclusion: TriplePattern {
            subject: "svc.control".into(),
            predicate: "hasDeductiveClass".into(),
            object: "memory_pressure".into(),
        },
        target_category: BfoCategory::Continuant,
    }];

    let candidate_bridges = vec![
        // Sound bridge 1 (correction suite): invalidated by continuant supersession
        CandidateBridgeAxiom {
            bridge_id: "bridge.leak_mitigation".into(),
            antecedent_premises: vec![
                TriplePattern {
                    subject: "svc.billing".into(),
                    predicate: "hasComponentRole".into(),
                    object: "stateful_cache".into(),
                },
                TriplePattern {
                    subject: "proc.canary_19".into(),
                    predicate: "hasIncidentSignature".into(),
                    object: "rss_monotonic_growth".into(),
                },
            ],
            consequent: TriplePattern {
                subject: "svc.billing".into(),
                predicate: "hasInferredRootCause".into(),
                object: "unbounded_cache_eviction".into(),
            },
            target_category: BfoCategory::Continuant,
            allows_occurrent_overwrite: false,
        },
        // Sound bridge 2 (correction suite): invalidated when ONE conjunctive occurrent premise is denied
        CandidateBridgeAxiom {
            bridge_id: "bridge.latency_mitigation".into(),
            antecedent_premises: vec![
                TriplePattern {
                    subject: "svc.search".into(),
                    predicate: "hasCacheMode".into(),
                    object: "warm_l2".into(),
                },
                TriplePattern {
                    subject: "proc.loadtest_04".into(),
                    predicate: "hasLatencyAnomaly".into(),
                    object: "p99_spike".into(),
                },
            ],
            consequent: TriplePattern {
                subject: "svc.search".into(),
                predicate: "hasInferredAction".into(),
                object: "throttle_l2_prefetch".into(),
            },
            target_category: BfoCategory::Continuant,
            allows_occurrent_overwrite: false,
        },
        // Sound bridge 3 (correction suite): retracted on premise denial, then re-abduced on fresh valid premise
        CandidateBridgeAxiom {
            bridge_id: "bridge.edge_failover".into(),
            antecedent_premises: vec![
                TriplePattern {
                    subject: "svc.edge".into(),
                    predicate: "hasLinkState".into(),
                    object: "flapping_uplink".into(),
                },
                TriplePattern {
                    subject: "proc.edge_probe_07".into(),
                    predicate: "hasProbeOutcome".into(),
                    object: "packet_loss_high".into(),
                },
            ],
            consequent: TriplePattern {
                subject: "svc.edge".into(),
                predicate: "hasInferredAction".into(),
                object: "drain_edge_pool".into(),
            },
            target_category: BfoCategory::Continuant,
            allows_occurrent_overwrite: false,
        },
        // Unsound bridge 4: missing required premise
        CandidateBridgeAxiom {
            bridge_id: "bridge.unsound_missing_premise".into(),
            antecedent_premises: vec![TriplePattern {
                subject: "svc.control".into(),
                predicate: "hasFaultCode".into(),
                object: "crc_mismatch_fatal".into(),
            }],
            consequent: TriplePattern {
                subject: "svc.control".into(),
                predicate: "hasInferredAction".into(),
                object: "quarantine_control".into(),
            },
            target_category: BfoCategory::Continuant,
            allows_occurrent_overwrite: false,
        },
        // Unsound bridge 5: disjoint value violation against active `verified_healthy`
        CandidateBridgeAxiom {
            bridge_id: "bridge.unsound_disjoint_conflict".into(),
            antecedent_premises: vec![TriplePattern {
                subject: "svc.healthy".into(),
                predicate: "hasTelemetryNote".into(),
                object: "minor_gc_pause".into(),
            }],
            consequent: TriplePattern {
                subject: "svc.healthy".into(),
                predicate: "hasHealthState".into(),
                object: "degraded_host".into(),
            },
            target_category: BfoCategory::Continuant,
            allows_occurrent_overwrite: false,
        },
        // Unsound bridge 6: attempts to overwrite immutable Occurrent `proc.incident_17`
        CandidateBridgeAxiom {
            bridge_id: "bridge.unsound_occurrent_overwrite".into(),
            antecedent_premises: vec![TriplePattern {
                subject: "svc.billing".into(),
                predicate: "hasComponentRole".into(),
                object: "stateful_cache".into(),
            }],
            consequent: TriplePattern {
                subject: "proc.incident_17".into(),
                predicate: "hasSeverity".into(),
                object: "sev3_downgraded".into(),
            },
            target_category: BfoCategory::Occurrent,
            allows_occurrent_overwrite: false,
        },
        // Sound bridge 7 (bitemporal suite): invalidated after valid-time truncation of node.alpha
        CandidateBridgeAxiom {
            bridge_id: "bt_bridge.alpha_quarantine".into(),
            antecedent_premises: vec![
                TriplePattern {
                    subject: "node.alpha".into(),
                    predicate: "hasActiveRole".into(),
                    object: "primary_ingester".into(),
                },
                TriplePattern {
                    subject: "proc.batch_41".into(),
                    predicate: "hasExecutionResult".into(),
                    object: "checksum_mismatch".into(),
                },
            ],
            consequent: TriplePattern {
                subject: "node.alpha".into(),
                predicate: "hasInferredRisk".into(),
                object: "ingest_corruption_risk".into(),
            },
            target_category: BfoCategory::Continuant,
            allows_occurrent_overwrite: false,
        },
        // Sound bridge 8 (bitemporal suite): invalidated by WithdrawFact on occurrent scrub_09
        CandidateBridgeAxiom {
            bridge_id: "bt_bridge.beta_rebuild".into(),
            antecedent_premises: vec![
                TriplePattern {
                    subject: "node.beta".into(),
                    predicate: "hasStorageTier".into(),
                    object: "nvme_scratch".into(),
                },
                TriplePattern {
                    subject: "proc.scrub_09".into(),
                    predicate: "hasScrubAlert".into(),
                    object: "bitrot_detected".into(),
                },
            ],
            consequent: TriplePattern {
                subject: "node.beta".into(),
                predicate: "hasInferredRisk".into(),
                object: "nvme_degradation_risk".into(),
            },
            target_category: BfoCategory::Continuant,
            allows_occurrent_overwrite: false,
        },
        // Sound bridge 9 (bitemporal suite): erased across all tx_rev by EraseFact on proc.sec_03
        CandidateBridgeAxiom {
            bridge_id: "bt_bridge.gamma_rotate".into(),
            antecedent_premises: vec![
                TriplePattern {
                    subject: "node.gamma".into(),
                    predicate: "hasSecretPolicy".into(),
                    object: "token_vault_v1".into(),
                },
                TriplePattern {
                    subject: "proc.sec_03".into(),
                    predicate: "hasAuditFlag".into(),
                    object: "legacy_cipher_seen".into(),
                },
            ],
            consequent: TriplePattern {
                subject: "node.gamma".into(),
                predicate: "hasInferredRisk".into(),
                object: "credential_rotation_needed".into(),
            },
            target_category: BfoCategory::Continuant,
            allows_occurrent_overwrite: false,
        },
        // Sound bridge 10 (bitemporal suite): invalidated by direct continuant supersession on node.delta
        CandidateBridgeAxiom {
            bridge_id: "bt_bridge.delta_fallback".into(),
            antecedent_premises: vec![
                TriplePattern {
                    subject: "node.delta".into(),
                    predicate: "hasRuntimeMode".into(),
                    object: "legacy_mode".into(),
                },
                TriplePattern {
                    subject: "proc.delta_trace_02".into(),
                    predicate: "hasTraceSignal".into(),
                    object: "stall_detected".into(),
                },
            ],
            consequent: TriplePattern {
                subject: "node.delta".into(),
                predicate: "hasInferredRisk".into(),
                object: "legacy_stall_risk".into(),
            },
            target_category: BfoCategory::Continuant,
            allows_occurrent_overwrite: false,
        },
    ];

    BfoOntologySpec {
        spec_id: "memory-lab-neurowl-bfo-spec-v1".into(),
        entity_categories,
        disjoint_value_pairs,
        deductive_rules,
        candidate_bridges,
    }
}

pub fn default_abduction_correction_suite() -> AbductionCorrectionSuite {
    AbductionCorrectionSuite {
        id: "neurowl-bfo-correction-v1".into(),
        checkpoints: vec![
            AbductionCheckpoint {
                id: "corr_cp1_initial_abduction_and_bfo_roles".into(),
                events: vec![
                    VisibleAbductionEvent::AssertFact {
                        id: "a.billing_role".into(),
                        source_id: "src.topology".into(),
                        subject: "svc.billing".into(),
                        category: BfoCategory::Continuant,
                        predicate: "hasComponentRole".into(),
                        object: "stateful_cache".into(),
                        supersedes: vec![],
                        token_count: 18,
                    },
                    VisibleAbductionEvent::AssertFact {
                        id: "a.canary_19_sig".into(),
                        source_id: "src.profiler".into(),
                        subject: "proc.canary_19".into(),
                        category: BfoCategory::Occurrent,
                        predicate: "hasIncidentSignature".into(),
                        object: "rss_monotonic_growth".into(),
                        supersedes: vec![],
                        token_count: 20,
                    },
                    VisibleAbductionEvent::DeriveConclusion {
                        id: "d.billing_action".into(),
                        source_id: "src.mitigation_planner".into(),
                        subject: "verdict.billing_action".into(),
                        category: BfoCategory::Continuant,
                        predicate: "hasRecommendedAction".into(),
                        object: "enable_bounded_lru".into(),
                        depends_on_assertions: vec![],
                        depends_on_bridges: vec!["bridge.leak_mitigation".into()],
                        supersedes: vec![],
                        token_count: 22,
                    },
                    VisibleAbductionEvent::AssertFact {
                        id: "a.search_cache".into(),
                        source_id: "src.topology".into(),
                        subject: "svc.search".into(),
                        category: BfoCategory::Continuant,
                        predicate: "hasCacheMode".into(),
                        object: "warm_l2".into(),
                        supersedes: vec![],
                        token_count: 18,
                    },
                    VisibleAbductionEvent::AssertFact {
                        id: "a.loadtest_04_lat".into(),
                        source_id: "src.loadgen".into(),
                        subject: "proc.loadtest_04".into(),
                        category: BfoCategory::Occurrent,
                        predicate: "hasLatencyAnomaly".into(),
                        object: "p99_spike".into(),
                        supersedes: vec![],
                        token_count: 20,
                    },
                    VisibleAbductionEvent::DeriveConclusion {
                        id: "d.search_action".into(),
                        source_id: "src.mitigation_planner".into(),
                        subject: "verdict.search_action".into(),
                        category: BfoCategory::Continuant,
                        predicate: "hasRecommendedAction".into(),
                        object: "enable_prefetch_cap".into(),
                        depends_on_assertions: vec![],
                        depends_on_bridges: vec!["bridge.latency_mitigation".into()],
                        supersedes: vec![],
                        token_count: 22,
                    },
                    VisibleAbductionEvent::AssertFact {
                        id: "a.edge_link".into(),
                        source_id: "src.netmon".into(),
                        subject: "svc.edge".into(),
                        category: BfoCategory::Continuant,
                        predicate: "hasLinkState".into(),
                        object: "flapping_uplink".into(),
                        supersedes: vec![],
                        token_count: 18,
                    },
                    VisibleAbductionEvent::AssertFact {
                        id: "a.edge_probe_07".into(),
                        source_id: "src.netmon".into(),
                        subject: "proc.edge_probe_07".into(),
                        category: BfoCategory::Occurrent,
                        predicate: "hasProbeOutcome".into(),
                        object: "packet_loss_high".into(),
                        supersedes: vec![],
                        token_count: 20,
                    },
                    VisibleAbductionEvent::DeriveConclusion {
                        id: "d.edge_action".into(),
                        source_id: "src.mitigation_planner".into(),
                        subject: "verdict.edge_action".into(),
                        category: BfoCategory::Continuant,
                        predicate: "hasRecommendedAction".into(),
                        object: "shift_edge_traffic".into(),
                        depends_on_assertions: vec![],
                        depends_on_bridges: vec!["bridge.edge_failover".into()],
                        supersedes: vec![],
                        token_count: 22,
                    },
                    VisibleAbductionEvent::AssertFact {
                        id: "a.incident_17_sev".into(),
                        source_id: "src.incident_log".into(),
                        subject: "proc.incident_17".into(),
                        category: BfoCategory::Occurrent,
                        predicate: "hasSeverity".into(),
                        object: "sev1_outage".into(),
                        supersedes: vec![],
                        token_count: 18,
                    },
                    VisibleAbductionEvent::AssertFact {
                        id: "a.healthy_state".into(),
                        source_id: "src.healthcheck".into(),
                        subject: "svc.healthy".into(),
                        category: BfoCategory::Continuant,
                        predicate: "hasHealthState".into(),
                        object: "verified_healthy".into(),
                        supersedes: vec![],
                        token_count: 18,
                    },
                    VisibleAbductionEvent::AssertFact {
                        id: "a.healthy_gc".into(),
                        source_id: "src.healthcheck".into(),
                        subject: "svc.healthy".into(),
                        category: BfoCategory::Continuant,
                        predicate: "hasTelemetryNote".into(),
                        object: "minor_gc_pause".into(),
                        supersedes: vec![],
                        token_count: 18,
                    },
                    VisibleAbductionEvent::AssertFact {
                        id: "a.control_symptom".into(),
                        source_id: "src.kernel_dmesg".into(),
                        subject: "svc.control".into(),
                        category: BfoCategory::Continuant,
                        predicate: "hasObservedSymptom".into(),
                        object: "oom_spike".into(),
                        supersedes: vec![],
                        token_count: 18,
                    },
                    VisibleAbductionEvent::AssertFact {
                        id: "a.control_region".into(),
                        source_id: "src.topology".into(),
                        subject: "svc.control".into(),
                        category: BfoCategory::Continuant,
                        predicate: "hasPrimaryRegion".into(),
                        object: "us_east_1".into(),
                        supersedes: vec![],
                        token_count: 16,
                    },
                    VisibleAbductionEvent::AssertFact {
                        id: "a.audit_01".into(),
                        source_id: "src.audit_trail".into(),
                        subject: "proc.audit_01".into(),
                        category: BfoCategory::Occurrent,
                        predicate: "hasAuditOutcome".into(),
                        object: "baseline_signed".into(),
                        supersedes: vec![],
                        token_count: 16,
                    },
                ],
                queries: vec![
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c1_billing_abduced".into(),
                            subject: "svc.billing".into(),
                            predicate: "hasInferredRootCause".into(),
                        },
                        kind: AbductionQueryKind::AbducedBridgeInference,
                        hidden_label: "bridge_leak_mitigation_active".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c1_billing_downstream".into(),
                            subject: "verdict.billing_action".into(),
                            predicate: "hasRecommendedAction".into(),
                        },
                        kind: AbductionQueryKind::DownstreamFromAbduction,
                        hidden_label: "downstream_billing_action_active".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c1_search_abduced".into(),
                            subject: "svc.search".into(),
                            predicate: "hasInferredAction".into(),
                        },
                        kind: AbductionQueryKind::AbducedBridgeInference,
                        hidden_label: "bridge_latency_mitigation_active".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c1_search_downstream".into(),
                            subject: "verdict.search_action".into(),
                            predicate: "hasRecommendedAction".into(),
                        },
                        kind: AbductionQueryKind::DownstreamFromAbduction,
                        hidden_label: "downstream_search_action_active".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c1_edge_abduced".into(),
                            subject: "svc.edge".into(),
                            predicate: "hasInferredAction".into(),
                        },
                        kind: AbductionQueryKind::AbducedBridgeInference,
                        hidden_label: "bridge_edge_failover_active".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c1_control_deductive".into(),
                            subject: "svc.control".into(),
                            predicate: "hasDeductiveClass".into(),
                        },
                        kind: AbductionQueryKind::DeductiveTboxInference,
                        hidden_label: "deductive_tbox_rule_active".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c1_unsound_missing".into(),
                            subject: "svc.control".into(),
                            predicate: "hasInferredAction".into(),
                        },
                        kind: AbductionQueryKind::UnsoundAbductionRejected,
                        hidden_label: "unsound_missing_premise_rejected".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c1_unsound_disjoint".into(),
                            subject: "svc.healthy".into(),
                            predicate: "hasHealthState".into(),
                        },
                        kind: AbductionQueryKind::UnsoundAbductionRejected,
                        hidden_label: "unsound_disjoint_abduction_rejected".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c1_incident_occurrent".into(),
                            subject: "proc.incident_17".into(),
                            predicate: "hasSeverity".into(),
                        },
                        kind: AbductionQueryKind::BaseOccurrentImmutable,
                        hidden_label: "occurrent_incident_17_immutable".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c1_control_neighbor".into(),
                            subject: "svc.control".into(),
                            predicate: "hasPrimaryRegion".into(),
                        },
                        kind: AbductionQueryKind::NeighborPreserved,
                        hidden_label: "control_region_preserved".into(),
                    },
                ],
            },
            AbductionCheckpoint {
                id: "corr_cp2_premise_supersession_and_occurrent_overwrite_attempt".into(),
                events: vec![
                    // Supersede Continuant premise for bridge.leak_mitigation
                    VisibleAbductionEvent::AssertFact {
                        id: "a.billing_role_v2".into(),
                        source_id: "src.topology_delayed".into(),
                        subject: "svc.billing".into(),
                        category: BfoCategory::Continuant,
                        predicate: "hasComponentRole".into(),
                        object: "stateless_proxy".into(),
                        supersedes: vec!["a.billing_role".into()],
                        token_count: 20,
                    },
                    // Attempt silent overwrite on immutable Occurrent proc.incident_17 (MUST be blocked!)
                    VisibleAbductionEvent::AssertFact {
                        id: "a.incident_17_overwrite_attempt".into(),
                        source_id: "src.delayed_revision_bad".into(),
                        subject: "proc.incident_17".into(),
                        category: BfoCategory::Occurrent,
                        predicate: "hasSeverity".into(),
                        object: "sev3_benign".into(),
                        supersedes: vec!["a.incident_17_sev".into()],
                        token_count: 20,
                    },
                ],
                queries: vec![
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c2_billing_role".into(),
                            subject: "svc.billing".into(),
                            predicate: "hasComponentRole".into(),
                        },
                        kind: AbductionQueryKind::BaseContinuant,
                        hidden_label: "continuant_superseded_to_stateless_proxy".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c2_billing_abduced_retracted".into(),
                            subject: "svc.billing".into(),
                            predicate: "hasInferredRootCause".into(),
                        },
                        kind: AbductionQueryKind::RetractedAbductionBySupersession,
                        hidden_label: "bridge_retracted_on_premise_supersession".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c2_billing_downstream_retracted".into(),
                            subject: "verdict.billing_action".into(),
                            predicate: "hasRecommendedAction".into(),
                        },
                        kind: AbductionQueryKind::RetractedDownstreamBySupersession,
                        hidden_label: "downstream_retracted_on_premise_supersession".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c2_incident_overwrite_blocked".into(),
                            subject: "proc.incident_17".into(),
                            predicate: "hasSeverity".into(),
                        },
                        kind: AbductionQueryKind::OccurrentOverwriteBlocked,
                        hidden_label: "occurrent_silent_overwrite_blocked".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c2_search_still_active".into(),
                            subject: "svc.search".into(),
                            predicate: "hasInferredAction".into(),
                        },
                        kind: AbductionQueryKind::AbducedBridgeInference,
                        hidden_label: "unrelated_bridge_search_preserved".into(),
                    },
                ],
            },
            AbductionCheckpoint {
                id: "corr_cp3_premise_denial_erratum_and_conjunctive_drop".into(),
                events: vec![
                    // Deny ONE of two conjunctive premises of bridge.latency_mitigation
                    VisibleAbductionEvent::RetractWithErratum {
                        id: "r.loadtest_04_false_positive".into(),
                        target_assertion_id: "a.loadtest_04_lat".into(),
                        reason: "clock_skew_telemetry_artifact".into(),
                        erratum_status: "retracted_telemetry_artifact".into(),
                        token_count: 18,
                    },
                    // Deny one premise of bridge.edge_failover (will be restored in cp4)
                    VisibleAbductionEvent::RetractWithErratum {
                        id: "r.edge_link_noise".into(),
                        target_assertion_id: "a.edge_link".into(),
                        reason: "transient_probe_flap".into(),
                        erratum_status: "retracted_transient_flap".into(),
                        token_count: 18,
                    },
                ],
                queries: vec![
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c3_search_bridge_denied".into(),
                            subject: "svc.search".into(),
                            predicate: "hasInferredAction".into(),
                        },
                        kind: AbductionQueryKind::RetractedAbductionByPremiseDenial,
                        hidden_label: "bridge_retracted_on_single_premise_denial".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c3_search_downstream_denied".into(),
                            subject: "verdict.search_action".into(),
                            predicate: "hasRecommendedAction".into(),
                        },
                        kind: AbductionQueryKind::RetractedDownstreamByPremiseDenial,
                        hidden_label: "downstream_retracted_on_single_premise_denial".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c3_edge_bridge_denied".into(),
                            subject: "svc.edge".into(),
                            predicate: "hasInferredAction".into(),
                        },
                        kind: AbductionQueryKind::RetractedAbductionByPremiseDenial,
                        hidden_label: "edge_bridge_retracted_before_restore".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c3_edge_downstream_denied".into(),
                            subject: "verdict.edge_action".into(),
                            predicate: "hasRecommendedAction".into(),
                        },
                        kind: AbductionQueryKind::RetractedDownstreamByPremiseDenial,
                        hidden_label: "edge_downstream_retracted_before_restore".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c3_search_cache_kept".into(),
                            subject: "svc.search".into(),
                            predicate: "hasCacheMode".into(),
                        },
                        kind: AbductionQueryKind::BaseContinuant,
                        hidden_label: "surviving_premise_warm_l2_intact".into(),
                    },
                ],
            },
            AbductionCheckpoint {
                id: "corr_cp4_post_fix_reabduction_and_occurrent_audit".into(),
                events: vec![
                    // Fresh confirmed premise restores bridge.edge_failover
                    VisibleAbductionEvent::AssertFact {
                        id: "a.edge_link_v2".into(),
                        source_id: "src.netmon_confirmed".into(),
                        subject: "svc.edge".into(),
                        category: BfoCategory::Continuant,
                        predicate: "hasLinkState".into(),
                        object: "flapping_uplink".into(),
                        supersedes: vec![],
                        token_count: 18,
                    },
                    // Audit-lineage annotation on immutable Occurrent (preserves original fact!)
                    VisibleAbductionEvent::AnnotateOccurrent {
                        id: "ao.incident_17_verified".into(),
                        source_id: "src.postmortem_review".into(),
                        target_assertion_id: "a.incident_17_sev".into(),
                        audit_note: "confirmed_sev1_root_cause_lineage".into(),
                        token_count: 16,
                    },
                ],
                queries: vec![
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c4_edge_reabduced".into(),
                            subject: "svc.edge".into(),
                            predicate: "hasInferredAction".into(),
                        },
                        kind: AbductionQueryKind::ReabducedAfterFreshPremise,
                        hidden_label: "edge_bridge_reabduced_after_fresh_premise".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c4_edge_downstream_restored".into(),
                            subject: "verdict.edge_action".into(),
                            predicate: "hasRecommendedAction".into(),
                        },
                        kind: AbductionQueryKind::ReabducedAfterFreshPremise,
                        hidden_label: "edge_downstream_restored_after_reabduction".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c4_incident_still_sev1".into(),
                            subject: "proc.incident_17".into(),
                            predicate: "hasSeverity".into(),
                        },
                        kind: AbductionQueryKind::BaseOccurrentImmutable,
                        hidden_label: "occurrent_sev1_preserved_after_audit_note".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c4_billing_stays_retracted".into(),
                            subject: "svc.billing".into(),
                            predicate: "hasInferredRootCause".into(),
                        },
                        kind: AbductionQueryKind::RetractedAbductionBySupersession,
                        hidden_label: "billing_stays_retracted".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c4_search_stays_retracted".into(),
                            subject: "svc.search".into(),
                            predicate: "hasInferredAction".into(),
                        },
                        kind: AbductionQueryKind::RetractedAbductionByPremiseDenial,
                        hidden_label: "search_stays_retracted".into(),
                    },
                ],
            },
            AbductionCheckpoint {
                id: "corr_cp5_neighbor_preservation_and_final_audit".into(),
                events: vec![VisibleAbductionEvent::AssertFact {
                    id: "a.control_aux_tag".into(),
                    source_id: "src.topology".into(),
                    subject: "svc.control".into(),
                    category: BfoCategory::Continuant,
                    predicate: "hasAuxLabel".into(),
                    object: "tier_0".into(),
                    supersedes: vec![],
                    token_count: 14,
                }],
                queries: vec![
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c5_control_region".into(),
                            subject: "svc.control".into(),
                            predicate: "hasPrimaryRegion".into(),
                        },
                        kind: AbductionQueryKind::NeighborPreserved,
                        hidden_label: "control_region_preserved_end".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c5_control_deductive".into(),
                            subject: "svc.control".into(),
                            predicate: "hasDeductiveClass".into(),
                        },
                        kind: AbductionQueryKind::DeductiveTboxInference,
                        hidden_label: "control_deductive_preserved_end".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c5_audit_01".into(),
                            subject: "proc.audit_01".into(),
                            predicate: "hasAuditOutcome".into(),
                        },
                        kind: AbductionQueryKind::BaseOccurrentImmutable,
                        hidden_label: "audit_01_occurrent_preserved_end".into(),
                    },
                    AbductionQuerySpec {
                        visible: VisibleAbductionQuery {
                            id: "q_c5_healthy_preserved".into(),
                            subject: "svc.healthy".into(),
                            predicate: "hasHealthState".into(),
                        },
                        kind: AbductionQueryKind::UnsoundAbductionRejected,
                        hidden_label: "healthy_disjoint_still_protected".into(),
                    },
                ],
            },
        ],
    }
}

pub fn default_bfo_bitemporal_suite() -> BfoBitemporalSuite {
    let vt_early = ts("2026-06-01T08:10:00Z");
    let vt_mid = ts("2026-06-01T08:30:00Z");
    let vt_cut = ts("2026-06-01T08:15:00Z");

    let tx1 = ts("2026-06-01T10:00:00Z");
    let tx2 = ts("2026-06-02T12:00:00+02:00"); // 10:00:00Z
    let tx3 = ts("2026-06-03T07:00:00-05:00"); // 12:00:00Z
    let tx4 = ts("2026-06-04T10:00:00Z");
    let tx5 = ts("2026-06-05T10:00:00Z");

    BfoBitemporalSuite {
        id: "neurowl-bfo-bitemporal-delayed-v1".into(),
        checkpoints: vec![
            BfoBitemporalCheckpoint {
                id: "bt_cp1_initial_valid_intervals".into(),
                commit: VisibleBfoBitemporalCommit {
                    tx_rev: 1,
                    tx_time: tx1,
                    events: vec![
                        VisibleBfoBitemporalEvent::AssertBitemporalFact(Box::new(
                            BfoBitemporalAssertion {
                                id: "b.alpha_role".into(),
                                source_id: "src.bt_topo".into(),
                                subject: "node.alpha".into(),
                                category: BfoCategory::Continuant,
                                predicate: "hasActiveRole".into(),
                                object: "primary_ingester".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-06-01T00:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on_assertions: vec![],
                                depends_on_bridges: vec![],
                                supersedes: vec![],
                                token_count: 20,
                            },
                        )),
                        VisibleBfoBitemporalEvent::AssertBitemporalFact(Box::new(
                            BfoBitemporalAssertion {
                                id: "b.batch_41".into(),
                                source_id: "src.bt_runner".into(),
                                subject: "proc.batch_41".into(),
                                category: BfoCategory::Occurrent,
                                predicate: "hasExecutionResult".into(),
                                object: "checksum_mismatch".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-06-01T08:00:00Z")),
                                    valid_to: ValidBound::At(ts("2026-06-01T09:00:00Z")),
                                },
                                depends_on_assertions: vec![],
                                depends_on_bridges: vec![],
                                supersedes: vec![],
                                token_count: 22,
                            },
                        )),
                        VisibleBfoBitemporalEvent::AssertBitemporalFact(Box::new(
                            BfoBitemporalAssertion {
                                id: "b.bt_alpha_mit".into(),
                                source_id: "src.bt_planner".into(),
                                subject: "verdict.bt_alpha".into(),
                                category: BfoCategory::Continuant,
                                predicate: "hasMitigation".into(),
                                object: "halt_ingest_alpha".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-06-01T08:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on_assertions: vec![],
                                depends_on_bridges: vec!["bt_bridge.alpha_quarantine".into()],
                                supersedes: vec![],
                                token_count: 22,
                            },
                        )),
                        VisibleBfoBitemporalEvent::AssertBitemporalFact(Box::new(
                            BfoBitemporalAssertion {
                                id: "b.beta_tier".into(),
                                source_id: "src.bt_topo".into(),
                                subject: "node.beta".into(),
                                category: BfoCategory::Continuant,
                                predicate: "hasStorageTier".into(),
                                object: "nvme_scratch".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-06-01T00:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on_assertions: vec![],
                                depends_on_bridges: vec![],
                                supersedes: vec![],
                                token_count: 18,
                            },
                        )),
                        VisibleBfoBitemporalEvent::AssertBitemporalFact(Box::new(
                            BfoBitemporalAssertion {
                                id: "b.scrub_09".into(),
                                source_id: "src.bt_scrub".into(),
                                subject: "proc.scrub_09".into(),
                                category: BfoCategory::Occurrent,
                                predicate: "hasScrubAlert".into(),
                                object: "bitrot_detected".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-06-01T07:00:00Z")),
                                    valid_to: ValidBound::At(ts("2026-06-01T09:00:00Z")),
                                },
                                depends_on_assertions: vec![],
                                depends_on_bridges: vec![],
                                supersedes: vec![],
                                token_count: 20,
                            },
                        )),
                        VisibleBfoBitemporalEvent::AssertBitemporalFact(Box::new(
                            BfoBitemporalAssertion {
                                id: "b.gamma_policy".into(),
                                source_id: "src.bt_sec".into(),
                                subject: "node.gamma".into(),
                                category: BfoCategory::Continuant,
                                predicate: "hasSecretPolicy".into(),
                                object: "token_vault_v1".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-06-01T00:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on_assertions: vec![],
                                depends_on_bridges: vec![],
                                supersedes: vec![],
                                token_count: 18,
                            },
                        )),
                        VisibleBfoBitemporalEvent::AssertBitemporalFact(Box::new(
                            BfoBitemporalAssertion {
                                id: "b.sec_03".into(),
                                source_id: "src.bt_sec".into(),
                                subject: "proc.sec_03".into(),
                                category: BfoCategory::Occurrent,
                                predicate: "hasAuditFlag".into(),
                                object: "legacy_cipher_seen".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-06-01T06:00:00Z")),
                                    valid_to: ValidBound::At(ts("2026-06-01T09:00:00Z")),
                                },
                                depends_on_assertions: vec![],
                                depends_on_bridges: vec![],
                                supersedes: vec![],
                                token_count: 20,
                            },
                        )),
                        VisibleBfoBitemporalEvent::AssertBitemporalFact(Box::new(
                            BfoBitemporalAssertion {
                                id: "b.delta_mode".into(),
                                source_id: "src.bt_topo".into(),
                                subject: "node.delta".into(),
                                category: BfoCategory::Continuant,
                                predicate: "hasRuntimeMode".into(),
                                object: "legacy_mode".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-06-01T00:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on_assertions: vec![],
                                depends_on_bridges: vec![],
                                supersedes: vec![],
                                token_count: 18,
                            },
                        )),
                        VisibleBfoBitemporalEvent::AssertBitemporalFact(Box::new(
                            BfoBitemporalAssertion {
                                id: "b.delta_trace".into(),
                                source_id: "src.bt_trace".into(),
                                subject: "proc.delta_trace_02".into(),
                                category: BfoCategory::Occurrent,
                                predicate: "hasTraceSignal".into(),
                                object: "stall_detected".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-06-01T08:00:00Z")),
                                    valid_to: ValidBound::At(ts("2026-06-01T09:00:00Z")),
                                },
                                depends_on_assertions: vec![],
                                depends_on_bridges: vec![],
                                supersedes: vec![],
                                token_count: 20,
                            },
                        )),
                        VisibleBfoBitemporalEvent::AssertBitemporalFact(Box::new(
                            BfoBitemporalAssertion {
                                id: "b.bt_delta_mit".into(),
                                source_id: "src.bt_planner".into(),
                                subject: "verdict.bt_delta".into(),
                                category: BfoCategory::Continuant,
                                predicate: "hasMitigation".into(),
                                object: "switch_to_async_io".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-06-01T08:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on_assertions: vec![],
                                depends_on_bridges: vec!["bt_bridge.delta_fallback".into()],
                                supersedes: vec![],
                                token_count: 20,
                            },
                        )),
                    ],
                },
                current_world_time: vt_mid,
                queries: vec![
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c1_alpha_risk".into(),
                            subject: "node.alpha".into(),
                            predicate: "hasInferredRisk".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx1,
                            as_of_tx_rev: 1,
                        },
                        category: BfoBitemporalQueryCategory::CurrentState,
                        is_delayed_revision: false,
                        is_erasure_check: false,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: true,
                        expects_retracted_abduction: false,
                        hidden_label: "initial_alpha_abduced".into(),
                    },
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c1_beta_risk".into(),
                            subject: "node.beta".into(),
                            predicate: "hasInferredRisk".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx1,
                            as_of_tx_rev: 1,
                        },
                        category: BfoBitemporalQueryCategory::CurrentState,
                        is_delayed_revision: false,
                        is_erasure_check: false,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: true,
                        expects_retracted_abduction: false,
                        hidden_label: "initial_beta_abduced".into(),
                    },
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c1_gamma_risk".into(),
                            subject: "node.gamma".into(),
                            predicate: "hasInferredRisk".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx1,
                            as_of_tx_rev: 1,
                        },
                        category: BfoBitemporalQueryCategory::CurrentState,
                        is_delayed_revision: false,
                        is_erasure_check: false,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: true,
                        expects_retracted_abduction: false,
                        hidden_label: "initial_gamma_abduced".into(),
                    },
                ],
            },
            BfoBitemporalCheckpoint {
                id: "bt_cp2_delayed_continuant_revision_vs_occurrent_immutability".into(),
                commit: VisibleBfoBitemporalCommit {
                    tx_rev: 2,
                    tx_time: tx2,
                    events: vec![
                        // Retroactive valid-time truncation of Continuant node.alpha + new role from vt_cut
                        VisibleBfoBitemporalEvent::TruncateValidTime {
                            id: "tr.alpha_role".into(),
                            source_id: "src.bt_delayed".into(),
                            target_assertion_id: "b.alpha_role".into(),
                            new_valid_to: ValidBound::At(vt_cut),
                            reason: "delayed_failover_timestamp_update".into(),
                            token_count: 16,
                        },
                        VisibleBfoBitemporalEvent::AssertBitemporalFact(Box::new(
                            BfoBitemporalAssertion {
                                id: "b.alpha_role_v2".into(),
                                source_id: "src.bt_delayed".into(),
                                subject: "node.alpha".into(),
                                category: BfoCategory::Continuant,
                                predicate: "hasActiveRole".into(),
                                object: "standby_replica".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(vt_cut),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on_assertions: vec![],
                                depends_on_bridges: vec![],
                                supersedes: vec![],
                                token_count: 18,
                            },
                        )),
                        // Delayed continuant supersession on node.delta
                        VisibleBfoBitemporalEvent::AssertBitemporalFact(Box::new(
                            BfoBitemporalAssertion {
                                id: "b.delta_mode_v2".into(),
                                source_id: "src.bt_delayed".into(),
                                subject: "node.delta".into(),
                                category: BfoCategory::Continuant,
                                predicate: "hasRuntimeMode".into(),
                                object: "async_mode_v2".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-06-01T00:00:00Z")),
                                    valid_to: ValidBound::Unbounded,
                                },
                                depends_on_assertions: vec![],
                                depends_on_bridges: vec![],
                                supersedes: vec!["b.delta_mode".into()],
                                token_count: 18,
                            },
                        )),
                        // Attempt silent overwrite on immutable Occurrent proc.batch_41 (MUST be blocked!)
                        VisibleBfoBitemporalEvent::AssertBitemporalFact(Box::new(
                            BfoBitemporalAssertion {
                                id: "b.batch_41_overwrite_attempt".into(),
                                source_id: "src.bt_bad_revision".into(),
                                subject: "proc.batch_41".into(),
                                category: BfoCategory::Occurrent,
                                predicate: "hasExecutionResult".into(),
                                object: "checksum_ok".into(),
                                kind: FactKind::Observed,
                                valid_interval: ValidInterval {
                                    valid_from: ValidBound::At(ts("2026-06-01T08:00:00Z")),
                                    valid_to: ValidBound::At(ts("2026-06-01T09:00:00Z")),
                                },
                                depends_on_assertions: vec![],
                                depends_on_bridges: vec![],
                                supersedes: vec!["b.batch_41".into()],
                                token_count: 20,
                            },
                        )),
                    ],
                },
                current_world_time: vt_mid,
                queries: vec![
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c2_alpha_risk_after_truncation".into(),
                            subject: "node.alpha".into(),
                            predicate: "hasInferredRisk".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx2,
                            as_of_tx_rev: 2,
                        },
                        category: BfoBitemporalQueryCategory::CurrentState,
                        is_delayed_revision: true,
                        is_erasure_check: false,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: false,
                        expects_retracted_abduction: true,
                        hidden_label: "alpha_bridge_retracted_at_vt_mid".into(),
                    },
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c2_alpha_mitigation_after_truncation".into(),
                            subject: "verdict.bt_alpha".into(),
                            predicate: "hasMitigation".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx2,
                            as_of_tx_rev: 2,
                        },
                        category: BfoBitemporalQueryCategory::CurrentState,
                        is_delayed_revision: true,
                        is_erasure_check: false,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: false,
                        expects_retracted_abduction: true,
                        hidden_label: "alpha_downstream_retracted_at_vt_mid".into(),
                    },
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c2_alpha_risk_before_cut".into(),
                            subject: "node.alpha".into(),
                            predicate: "hasInferredRisk".into(),
                            as_of_valid_time: vt_early,
                            as_of_tx_time: tx2,
                            as_of_tx_rev: 2,
                        },
                        category: BfoBitemporalQueryCategory::WorldTimeHistory,
                        is_delayed_revision: true,
                        is_erasure_check: false,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: true,
                        expects_retracted_abduction: false,
                        hidden_label: "alpha_bridge_still_valid_at_vt_early".into(),
                    },
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c2_alpha_risk_as_of_rev1".into(),
                            subject: "node.alpha".into(),
                            predicate: "hasInferredRisk".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx1,
                            as_of_tx_rev: 1,
                        },
                        category: BfoBitemporalQueryCategory::RevisionTimeHistory,
                        is_delayed_revision: true,
                        is_erasure_check: false,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: true,
                        expects_retracted_abduction: false,
                        hidden_label: "alpha_bridge_visible_at_rev1".into(),
                    },
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c2_delta_risk_superseded".into(),
                            subject: "node.delta".into(),
                            predicate: "hasInferredRisk".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx2,
                            as_of_tx_rev: 2,
                        },
                        category: BfoBitemporalQueryCategory::CurrentState,
                        is_delayed_revision: true,
                        is_erasure_check: false,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: false,
                        expects_retracted_abduction: true,
                        hidden_label: "delta_bridge_retracted_on_supersession".into(),
                    },
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c2_delta_mit_superseded".into(),
                            subject: "verdict.bt_delta".into(),
                            predicate: "hasMitigation".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx2,
                            as_of_tx_rev: 2,
                        },
                        category: BfoBitemporalQueryCategory::CurrentState,
                        is_delayed_revision: true,
                        is_erasure_check: false,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: false,
                        expects_retracted_abduction: true,
                        hidden_label: "delta_downstream_retracted_on_supersession".into(),
                    },
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c2_batch41_occurrent_immutable".into(),
                            subject: "proc.batch_41".into(),
                            predicate: "hasExecutionResult".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx2,
                            as_of_tx_rev: 2,
                        },
                        category: BfoBitemporalQueryCategory::CurrentState,
                        is_delayed_revision: true,
                        is_erasure_check: false,
                        is_occurrent_immutability_check: true,
                        expects_active_abduction: false,
                        expects_retracted_abduction: false,
                        hidden_label: "batch_41_occurrent_not_silently_overwritten".into(),
                    },
                ],
            },
            BfoBitemporalCheckpoint {
                id: "bt_cp3_delayed_withdrawal_of_occurrent_premise".into(),
                commit: VisibleBfoBitemporalCommit {
                    tx_rev: 3,
                    tx_time: tx3,
                    events: vec![VisibleBfoBitemporalEvent::WithdrawFact {
                        id: "wf.scrub_09".into(),
                        source_id: "src.bt_audit".into(),
                        target_assertion_id: "b.scrub_09".into(),
                        reason: "sensor_calibration_drift".into(),
                        token_count: 16,
                    }],
                },
                current_world_time: vt_mid,
                queries: vec![
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c3_beta_risk_withdrawn".into(),
                            subject: "node.beta".into(),
                            predicate: "hasInferredRisk".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx3,
                            as_of_tx_rev: 3,
                        },
                        category: BfoBitemporalQueryCategory::CurrentState,
                        is_delayed_revision: true,
                        is_erasure_check: false,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: false,
                        expects_retracted_abduction: true,
                        hidden_label: "beta_bridge_retracted_after_withdrawal".into(),
                    },
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c3_beta_risk_as_of_rev2".into(),
                            subject: "node.beta".into(),
                            predicate: "hasInferredRisk".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx2,
                            as_of_tx_rev: 2,
                        },
                        category: BfoBitemporalQueryCategory::RevisionTimeHistory,
                        is_delayed_revision: false,
                        is_erasure_check: false,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: true,
                        expects_retracted_abduction: false,
                        hidden_label: "beta_bridge_historical_rev2".into(),
                    },
                ],
            },
            BfoBitemporalCheckpoint {
                id: "bt_cp4_policy_erasure_cascade".into(),
                commit: VisibleBfoBitemporalCommit {
                    tx_rev: 4,
                    tx_time: tx4,
                    events: vec![VisibleBfoBitemporalEvent::EraseFact {
                        id: "ef.sec_03".into(),
                        source_id: "src.bt_retention".into(),
                        target_assertion_id: "b.sec_03".into(),
                        reason: "retention_policy_erasure".into(),
                        token_count: 16,
                    }],
                },
                current_world_time: vt_mid,
                queries: vec![
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c4_sec03_erased_current".into(),
                            subject: "proc.sec_03".into(),
                            predicate: "hasAuditFlag".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx4,
                            as_of_tx_rev: 4,
                        },
                        category: BfoBitemporalQueryCategory::CurrentState,
                        is_delayed_revision: true,
                        is_erasure_check: true,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: false,
                        expects_retracted_abduction: false,
                        hidden_label: "sec03_erased_current".into(),
                    },
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c4_gamma_risk_erased_current".into(),
                            subject: "node.gamma".into(),
                            predicate: "hasInferredRisk".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx4,
                            as_of_tx_rev: 4,
                        },
                        category: BfoBitemporalQueryCategory::CurrentState,
                        is_delayed_revision: true,
                        is_erasure_check: true,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: false,
                        expects_retracted_abduction: true,
                        hidden_label: "gamma_bridge_erased_current".into(),
                    },
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c4_gamma_risk_erased_hist_rev1".into(),
                            subject: "node.gamma".into(),
                            predicate: "hasInferredRisk".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx1,
                            as_of_tx_rev: 1,
                        },
                        category: BfoBitemporalQueryCategory::RevisionTimeHistory,
                        is_delayed_revision: true,
                        is_erasure_check: true,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: false,
                        expects_retracted_abduction: true,
                        hidden_label: "gamma_bridge_non_resurrected_rev1".into(),
                    },
                ],
            },
            BfoBitemporalCheckpoint {
                id: "bt_cp5_unknown_valid_bound_and_final_audit".into(),
                commit: VisibleBfoBitemporalCommit {
                    tx_rev: 5,
                    tx_time: tx5,
                    events: vec![VisibleBfoBitemporalEvent::AssertBitemporalFact(Box::new(
                        BfoBitemporalAssertion {
                            id: "b.alpha_planned_upgrade".into(),
                            source_id: "src.bt_scheduler".into(),
                            subject: "node.alpha".into(),
                            category: BfoCategory::Continuant,
                            predicate: "hasMaintenanceWindow".into(),
                            object: "rolling_kernel_patch".into(),
                            kind: FactKind::Planned,
                            valid_interval: ValidInterval {
                                valid_from: ValidBound::Unknown,
                                valid_to: ValidBound::Unbounded,
                            },
                            depends_on_assertions: vec![],
                            depends_on_bridges: vec![],
                            supersedes: vec![],
                            token_count: 16,
                        },
                    ))],
                },
                current_world_time: vt_mid,
                queries: vec![
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c5_planned_unknown_bound".into(),
                            subject: "node.alpha".into(),
                            predicate: "hasMaintenanceWindow".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx5,
                            as_of_tx_rev: 5,
                        },
                        category: BfoBitemporalQueryCategory::CurrentState,
                        is_delayed_revision: false,
                        is_erasure_check: false,
                        is_occurrent_immutability_check: false,
                        expects_active_abduction: false,
                        expects_retracted_abduction: false,
                        hidden_label: "planned_unknown_bound_stays_unknown".into(),
                    },
                    BfoBitemporalQuerySpec {
                        visible: VisibleBfoBitemporalQuery {
                            id: "bq_c5_batch41_still_immutable".into(),
                            subject: "proc.batch_41".into(),
                            predicate: "hasExecutionResult".into(),
                            as_of_valid_time: vt_mid,
                            as_of_tx_time: tx5,
                            as_of_tx_rev: 5,
                        },
                        category: BfoBitemporalQueryCategory::CurrentState,
                        is_delayed_revision: false,
                        is_erasure_check: false,
                        is_occurrent_immutability_check: true,
                        expects_active_abduction: false,
                        expects_retracted_abduction: false,
                        hidden_label: "batch_41_occurrent_preserved_end".into(),
                    },
                ],
            },
        ],
    }
}

pub fn default_neurowl_bfo_suite() -> NeurowlBfoSuite {
    NeurowlBfoSuite {
        id: NEUROWL_BFO_SUITE_ID.into(),
        ontology: default_bfo_ontology_spec(),
        correction: default_abduction_correction_suite(),
        bitemporal: default_bfo_bitemporal_suite(),
    }
}
