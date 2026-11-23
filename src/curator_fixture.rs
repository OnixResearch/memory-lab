//! Canonical `flag-curator-vs-direct-write-v1` fixture (issue #18).
//! Contains: correction, retraction, unaffected fact, missing fact, raw sources,
//! agent traces, pre-cadence and post-cadence checkpoints, and two disagreeing
//! working writers (`writer-alpha` and `writer-beta`).

use crate::curator::{
    CuratorCheckpoint, CuratorQueryCategory, CuratorQuerySpec, CuratorSuite, RawSourceOp,
    RawSourceRecord, WriterObservation, WriterProposalOp, CURATOR_SUITE_ID,
};

fn q(key: &str, category: CuratorQueryCategory) -> CuratorQuerySpec {
    CuratorQuerySpec {
        key: key.into(),
        category,
    }
}

pub fn flag_and_curator_suite() -> CuratorSuite {
    CuratorSuite {
        id: CURATOR_SUITE_ID.into(),
        checkpoints: vec![
            // Checkpoint 0: Initial seeded canonical facts (including unaffected fact).
            CuratorCheckpoint {
                id: "cp-1-initial-store".into(),
                raw_sources: vec![
                    RawSourceRecord {
                        source_id: "raw-seed-handbook".into(),
                        op: RawSourceOp::Assert {
                            id: "raw-unaffected-1".into(),
                            key: "support_sla".into(),
                            value: "24h".into(),
                        },
                    },
                    RawSourceRecord {
                        source_id: "raw-seed-pricing".into(),
                        op: RawSourceOp::Assert {
                            id: "raw-corr-1".into(),
                            key: "enterprise_tier_cap".into(),
                            value: "500-seats".into(),
                        },
                    },
                    RawSourceRecord {
                        source_id: "raw-seed-legacy".into(),
                        op: RawSourceOp::Assert {
                            id: "raw-retract-1".into(),
                            key: "deprecated_endpoint".into(),
                            value: "/v1/legacy-export".into(),
                        },
                    },
                ],
                writer_observations: Vec::new(),
                curator_tick: false,
                queries: vec![
                    q("support_sla", CuratorQueryCategory::UnaffectedFact),
                    q("enterprise_tier_cap", CuratorQueryCategory::UnaffectedFact),
                    q("missing_region_rule", CuratorQueryCategory::MissingFact),
                ],
            },
            // Checkpoint 1: Pre-cadence! Correction & retraction arrive in raw sources
            // and writers flag them; PLUS two writers disagree on `pricing_discount_rule`
            // (with NO authoritative raw source settling the dispute!).
            // Curator has NOT run yet -> honestly exposes curator latency window!
            CuratorCheckpoint {
                id: "cp-2-writers-disagree-pre-cadence".into(),
                raw_sources: vec![
                    RawSourceRecord {
                        source_id: "raw-update-pricing-v2".into(),
                        op: RawSourceOp::Retract {
                            target_id: "raw-corr-1".into(),
                        },
                    },
                    RawSourceRecord {
                        source_id: "raw-update-pricing-v2".into(),
                        op: RawSourceOp::Assert {
                            id: "raw-corr-2".into(),
                            key: "enterprise_tier_cap".into(),
                            value: "1000-seats".into(),
                        },
                    },
                    RawSourceRecord {
                        source_id: "raw-deprecate-notice".into(),
                        op: RawSourceOp::Retract {
                            target_id: "raw-retract-1".into(),
                        },
                    },
                ],
                writer_observations: vec![
                    WriterObservation {
                        flag_id: "flag-corr-cap".into(),
                        writer_id: "writer-alpha".into(),
                        trace_id: "trace-sales-101".into(),
                        proposal: WriterProposalOp::Assert {
                            key: "enterprise_tier_cap".into(),
                            value: "1000-seats".into(),
                        },
                    },
                    WriterObservation {
                        flag_id: "flag-retract-legacy".into(),
                        writer_id: "writer-beta".into(),
                        trace_id: "trace-ops-202".into(),
                        proposal: WriterProposalOp::Retract {
                            key: "deprecated_endpoint".into(),
                            target_hint: "raw-retract-1".into(),
                        },
                    },
                    // Two working writers disagree on an unverified pricing rule!
                    WriterObservation {
                        flag_id: "flag-dispute-alpha".into(),
                        writer_id: "writer-alpha".into(),
                        trace_id: "trace-sales-102".into(),
                        proposal: WriterProposalOp::Assert {
                            key: "pricing_discount_rule".into(),
                            value: "15pct-annual".into(),
                        },
                    },
                    WriterObservation {
                        flag_id: "flag-dispute-beta".into(),
                        writer_id: "writer-beta".into(),
                        trace_id: "trace-finance-203".into(),
                        proposal: WriterProposalOp::Assert {
                            key: "pricing_discount_rule".into(),
                            value: "5pct-max".into(),
                        },
                    },
                ],
                curator_tick: false,
                queries: vec![
                    q("enterprise_tier_cap", CuratorQueryCategory::CorrectedFact),
                    q("deprecated_endpoint", CuratorQueryCategory::RetractedFact),
                    q(
                        "pricing_discount_rule",
                        CuratorQueryCategory::DisputedMultiWriterFact,
                    ),
                    q("support_sla", CuratorQueryCategory::UnaffectedFact),
                ],
            },
            // Checkpoint 2: Curator cadence tick runs! Reconciles flags against
            // raw sources, applies verified correction & retraction, keeps the
            // unverified multi-writer dispute explicitly flagged as conflict.
            CuratorCheckpoint {
                id: "cp-3-curator-cadence-reconcile".into(),
                raw_sources: Vec::new(),
                writer_observations: Vec::new(),
                curator_tick: true,
                queries: vec![
                    q("enterprise_tier_cap", CuratorQueryCategory::CorrectedFact),
                    q("deprecated_endpoint", CuratorQueryCategory::RetractedFact),
                    q(
                        "pricing_discount_rule",
                        CuratorQueryCategory::DisputedMultiWriterFact,
                    ),
                    q("support_sla", CuratorQueryCategory::UnaffectedFact),
                    q("missing_region_rule", CuratorQueryCategory::MissingFact),
                ],
            },
            // Checkpoint 3: Second disagreement where an authoritative raw source
            // DOES exist to resolve the writers' conflict at the next curator tick!
            CuratorCheckpoint {
                id: "cp-4-second-dispute-and-raw-source".into(),
                raw_sources: vec![RawSourceRecord {
                    source_id: "raw-security-policy-v3".into(),
                    op: RawSourceOp::Assert {
                        id: "raw-sec-1".into(),
                        key: "token_ttl_minutes".into(),
                        value: "15m".into(),
                    },
                }],
                writer_observations: vec![
                    WriterObservation {
                        flag_id: "flag-ttl-alpha".into(),
                        writer_id: "writer-alpha".into(),
                        trace_id: "trace-sec-301".into(),
                        proposal: WriterProposalOp::Assert {
                            key: "token_ttl_minutes".into(),
                            value: "60m".into(),
                        },
                    },
                    WriterObservation {
                        flag_id: "flag-ttl-beta".into(),
                        writer_id: "writer-beta".into(),
                        trace_id: "trace-sec-302".into(),
                        proposal: WriterProposalOp::Assert {
                            key: "token_ttl_minutes".into(),
                            value: "15m".into(),
                        },
                    },
                ],
                curator_tick: true,
                queries: vec![
                    q("token_ttl_minutes", CuratorQueryCategory::CorrectedFact),
                    q(
                        "pricing_discount_rule",
                        CuratorQueryCategory::DisputedMultiWriterFact,
                    ),
                    q("support_sla", CuratorQueryCategory::UnaffectedFact),
                    q("missing_region_rule", CuratorQueryCategory::MissingFact),
                ],
            },
        ],
    }
}
