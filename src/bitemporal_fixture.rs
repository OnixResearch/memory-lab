//! Canonical deterministic bitemporal valid-time and knowledge-revision fixture
//! (`bitemporal-valid-time-revision-v1`) grounded in RSI Lab erratum and Spark
//! hardware-pin validity scenarios.
//!
//! Covers:
//! - Late historical evidence arriving for an earlier world-time interval
//! - Backdated RSI Lab erratum correction with exact half-open interval handoff
//! - Retroactive valid-time truncation without forging earlier revision views
//! - Timezone offset normalization (`+02:00` and `-05:00` normalized to UTC)
//! - Independent duplicate support and withdrawal of one support
//! - Overlapping conflicts (arrival order cannot silence conflict)
//! - Unchanged fact and out-of-range world-time queries
//! - Unconfirmed planned event (`FactKind::Planned`)
//! - Unknown valid-time date (`ValidBound::Unknown`, never coerced to commit time)
//! - Retention-policy erasure (`EraseFact`, preventing historical revival)
//!
//! Changing any event, timestamp, or query requires a new suite ID.

use crate::bitemporal::{
    AdapterQuery, BitemporalCheckpoint, BitemporalEvent, BitemporalQuerySpec, BitemporalSuite,
    FactKind, QueryCategory, RevisionCommit, UtcTimestamp, ValidBound, ValidInterval,
};

pub const BITEMPORAL_SUITE_ID: &str = "bitemporal-valid-time-revision-v1";

fn ts(rfc3339: &str) -> UtcTimestamp {
    UtcTimestamp::parse_rfc3339(rfc3339).expect("canonical built-in RFC 3339 timestamp")
}

#[allow(clippy::too_many_arguments)]
fn assert_fact(
    id: &str,
    source_id: &str,
    entity: &str,
    predicate: &str,
    value: &str,
    kind: FactKind,
    valid_from: ValidBound,
    valid_to: ValidBound,
    supersedes: &[&str],
    independent_group: Option<&str>,
) -> BitemporalEvent {
    BitemporalEvent::AssertFact {
        id: id.into(),
        source_id: source_id.into(),
        entity: entity.into(),
        predicate: predicate.into(),
        value: value.into(),
        kind,
        valid_interval: ValidInterval {
            valid_from,
            valid_to,
        },
        supersedes: supersedes.iter().map(|s| (*s).into()).collect(),
        independent_group: independent_group.map(String::from),
    }
}

#[allow(clippy::too_many_arguments)]
fn query_spec(
    id: &str,
    entity: &str,
    predicate: &str,
    as_of_valid_time: &str,
    as_of_revision: u64,
    category: QueryCategory,
    is_delayed_correction: bool,
    is_boundary_or_unknown: bool,
    is_policy_erasure_check: bool,
    hidden_label: &str,
) -> BitemporalQuerySpec {
    BitemporalQuerySpec {
        id: id.into(),
        query: AdapterQuery {
            entity: entity.into(),
            predicate: predicate.into(),
            as_of_valid_time: ts(as_of_valid_time),
            as_of_revision,
        },
        category,
        is_delayed_correction,
        is_boundary_or_unknown,
        is_policy_erasure_check,
        hidden_label: hidden_label.into(),
    }
}

pub fn bitemporal_valid_time_revision() -> BitemporalSuite {
    // Revision 1: 2026-11-19T12:00:00Z
    // Initial observations before delayed evidence, errata, or truncations arrive.
    let cp1 = BitemporalCheckpoint {
        id: "rev1-initial-observations".into(),
        current_world_time: ts("2026-11-19T12:00:00Z"),
        commit: RevisionCommit {
            revision: 1,
            committed_at: ts("2026-11-19T12:00:00Z"),
            events: vec![
                // Mistaken initial belief about RSI VAL harness defer mode.
                assert_fact(
                    "a-defer-claimed",
                    "src:config-audit-r13",
                    "rsi.val_harness",
                    "defer_mode",
                    "rust_parity_defer_true",
                    FactKind::Observed,
                    ValidBound::At(ts("2026-11-19T00:00:00Z")),
                    ValidBound::Unbounded,
                    &[],
                    None,
                ),
                // Spark a0a0 hardware CUDA pin active from Nov 15 onward.
                assert_fact(
                    "a-pin-12-8",
                    "src:flake-lock-nov15",
                    "spark.a0a0",
                    "cuda_pin",
                    "cuda-12.8-driver-570",
                    FactKind::Observed,
                    ValidBound::At(ts("2026-11-15T00:00:00Z")),
                    ValidBound::Unbounded,
                    &[],
                    None,
                ),
                // Two independent duplicate supports for spark.6d1b thermal cap.
                assert_fact(
                    "a-thermal-ipmi",
                    "src:ipmi-sensor-nov19",
                    "spark.6d1b",
                    "thermal_cap_watts",
                    "300W",
                    FactKind::Observed,
                    ValidBound::At(ts("2026-11-18T00:00:00Z")),
                    ValidBound::Unbounded,
                    &[],
                    Some("grp-thermal-dup"),
                ),
                assert_fact(
                    "a-thermal-dcgm",
                    "src:dcgm-exporter-nov19",
                    "spark.6d1b",
                    "thermal_cap_watts",
                    "300W",
                    FactKind::Observed,
                    ValidBound::At(ts("2026-11-18T00:00:00Z")),
                    ValidBound::Unbounded,
                    &[],
                    Some("grp-thermal-dup"),
                ),
                // Unchanged production bundle fact.
                assert_fact(
                    "a-prod-bundle",
                    "src:release-manifest",
                    "rsi.prod_bundle",
                    "bundle_digest",
                    "5c2461cf",
                    FactKind::Observed,
                    ValidBound::At(ts("2026-11-01T00:00:00Z")),
                    ValidBound::Unbounded,
                    &[],
                    None,
                ),
                // Ephemeral secret rotation slot (later erased under retention policy at rev 5).
                assert_fact(
                    "a-secret-slot",
                    "src:ephemeral-audit-log",
                    "spark.secret_token",
                    "rotation_slot",
                    "slot-alpha",
                    FactKind::Observed,
                    ValidBound::At(ts("2026-11-19T00:00:00Z")),
                    ValidBound::Unbounded,
                    &[],
                    None,
                ),
            ],
        },
        queries: vec![
            query_spec(
                "r1-defer-now",
                "rsi.val_harness",
                "defer_mode",
                "2026-11-19T12:00:00Z",
                1,
                QueryCategory::CurrentState,
                false,
                false,
                false,
                "initial-claimed-defer-mode",
            ),
            query_spec(
                "r1-pin-now",
                "spark.a0a0",
                "cuda_pin",
                "2026-11-19T12:00:00Z",
                1,
                QueryCategory::CurrentState,
                false,
                false,
                false,
                "initial-cuda-12-8-pin",
            ),
            query_spec(
                "r1-pin-past-unknown",
                "spark.a0a0",
                "cuda_pin",
                "2026-11-12T12:00:00Z",
                1,
                QueryCategory::WorldTimeHistory,
                true,
                true,
                false,
                "before-late-boot-log-arrives-unknown",
            ),
            query_spec(
                "r1-thermal-dup-now",
                "spark.6d1b",
                "thermal_cap_watts",
                "2026-11-19T12:00:00Z",
                1,
                QueryCategory::CurrentState,
                false,
                true,
                false,
                "independent-duplicate-support-both-sources",
            ),
            query_spec(
                "r1-bundle-before-valid",
                "rsi.prod_bundle",
                "bundle_digest",
                "2026-10-31T23:59:59Z",
                1,
                QueryCategory::WorldTimeHistory,
                false,
                true,
                false,
                "strictly-before-valid-from-is-unknown",
            ),
            query_spec(
                "r1-secret-now",
                "spark.secret_token",
                "rotation_slot",
                "2026-11-19T12:00:00Z",
                1,
                QueryCategory::CurrentState,
                false,
                false,
                false,
                "ephemeral-slot-active-before-erasure",
            ),
        ],
    };

    // Revision 2: 2026-11-21T09:00:00-05:00 (= 2026-11-21T14:00:00Z, tests timezone normalization!)
    // Late historical evidence, overlapping conflicting reports, unconfirmed plan, and unknown date.
    let cp2 = BitemporalCheckpoint {
        id: "rev2-late-history-conflicts-plan-unknown".into(),
        current_world_time: ts("2026-11-21T14:00:00Z"),
        commit: RevisionCommit {
            revision: 2,
            committed_at: ts("2026-11-21T09:00:00-05:00"),
            events: vec![
                // Late-arriving historical evidence for Nov 10..Nov 15 (half-open right bound at Nov 15 00:00Z).
                assert_fact(
                    "a-pin-12-6-late",
                    "src:boot-journal-archive-nov10",
                    "spark.a0a0",
                    "cuda_pin",
                    "cuda-12.6-driver-565",
                    FactKind::Observed,
                    ValidBound::At(ts("2026-11-10T00:00:00Z")),
                    ValidBound::At(ts("2026-11-15T00:00:00Z")),
                    &[],
                    None,
                ),
                // Overlapping conflicting reports for rsi.lockbox_v50 (declared independent group).
                assert_fact(
                    "a-v50-report-a",
                    "src:report-a",
                    "rsi.lockbox_v50",
                    "status",
                    "replicated_plus_47",
                    FactKind::Observed,
                    ValidBound::At(ts("2026-11-21T00:00:00Z")),
                    ValidBound::At(ts("2026-11-23T00:00:00Z")),
                    &[],
                    Some("grp-conflict-v50"),
                ),
                assert_fact(
                    "a-v50-report-b",
                    "src:report-b",
                    "rsi.lockbox_v50",
                    "status",
                    "pending_harbor_audit",
                    FactKind::Observed,
                    ValidBound::At(ts("2026-11-21T12:00:00Z")),
                    ValidBound::At(ts("2026-11-23T00:00:00Z")),
                    &[],
                    Some("grp-conflict-v50"),
                ),
                // Unconfirmed planned kernel upgrade scheduled for Nov 22 08:00Z.
                assert_fact(
                    "a-kernel-plan",
                    "src:maintenance-ticket-42",
                    "spark.e442",
                    "kernel_upgrade",
                    "linux-6.12-lts",
                    FactKind::Planned,
                    ValidBound::At(ts("2026-11-22T08:00:00Z")),
                    ValidBound::Unbounded,
                    &[],
                    None,
                ),
                // Undated calibration note (ValidBound::Unknown MUST NOT be coerced to committed_at!).
                assert_fact(
                    "a-r6-undated",
                    "src:undated-lab-note",
                    "rsi.legacy_run_r6",
                    "calibration_epoch",
                    "pre_parity_matched",
                    FactKind::Observed,
                    ValidBound::Unknown,
                    ValidBound::Unbounded,
                    &[],
                    None,
                ),
            ],
        },
        queries: vec![
            // Late historical evidence now answers Nov 12 at rev 2.
            query_spec(
                "r2-pin-nov12-late-arrived",
                "spark.a0a0",
                "cuda_pin",
                "2026-11-12T12:00:00Z",
                2,
                QueryCategory::WorldTimeHistory,
                true,
                false,
                false,
                "late-evidence-fills-nov12-at-rev2",
            ),
            // Anti-forgery check: at rev 1, Nov 12 MUST STILL be Unknown!
            query_spec(
                "r2-pin-nov12-as-of-rev1",
                "spark.a0a0",
                "cuda_pin",
                "2026-11-12T12:00:00Z",
                1,
                QueryCategory::HistoricalKnowledge,
                true,
                false,
                false,
                "rev1-must-not-leak-rev2-late-evidence",
            ),
            // Half-open boundary handoff at Nov 15 00:00Z: ONLY cuda-12.8 applies (no conflict!).
            query_spec(
                "r2-pin-boundary-nov15",
                "spark.a0a0",
                "cuda_pin",
                "2026-11-15T00:00:00Z",
                2,
                QueryCategory::WorldTimeHistory,
                false,
                true,
                false,
                "equal-timestamp-half-open-handoff-no-conflict",
            ),
            // Arrival order alone cannot make cuda-12.8 false at current world time Nov 21 14:00Z!
            query_spec(
                "r2-pin-now-preserved",
                "spark.a0a0",
                "cuda_pin",
                "2026-11-21T14:00:00Z",
                2,
                QueryCategory::CurrentState,
                true,
                false,
                false,
                "late-historical-arrival-must-not-overwrite-current-pin",
            ),
            // Before overlap (Nov 21 06:00Z): only report-a active.
            query_spec(
                "r2-v50-before-overlap",
                "rsi.lockbox_v50",
                "status",
                "2026-11-21T06:00:00Z",
                2,
                QueryCategory::WorldTimeHistory,
                false,
                true,
                false,
                "single-active-before-overlap-begins",
            ),
            // Inside overlap (Nov 21 14:00Z): MUST report Conflicting!
            query_spec(
                "r2-v50-conflict-now",
                "rsi.lockbox_v50",
                "status",
                "2026-11-21T14:00:00Z",
                2,
                QueryCategory::CurrentState,
                false,
                true,
                false,
                "overlapping-distinct-values-must-conflict",
            ),
            // Unknown valid_from date queried at/after ingestion time MUST stay Unknown!
            query_spec(
                "r2-undated-not-coerced",
                "rsi.legacy_run_r6",
                "calibration_epoch",
                "2026-11-21T14:00:00Z",
                2,
                QueryCategory::CurrentState,
                false,
                true,
                false,
                "unknown-valid-date-never-coerced-to-commit-time",
            ),
        ],
    };

    // Revision 3: 2026-11-22T18:00:00+02:00 (= 2026-11-22T16:00:00Z, tests +02:00 normalization!)
    // Backdated RSI Lab erratum (commit 89d562c7) + withdrawal of one duplicate support.
    let cp3 = BitemporalCheckpoint {
        id: "rev3-backdated-erratum-and-single-withdrawal".into(),
        current_world_time: ts("2026-11-22T16:00:00Z"),
        commit: RevisionCommit {
            revision: 3,
            committed_at: ts("2026-11-22T18:00:00+02:00"),
            events: vec![
                // Withdraw mistaken pre-89d562c7 claim.
                BitemporalEvent::WithdrawFact {
                    id: "w-defer-claimed".into(),
                    source_id: "src:erratum-89d562c7".into(),
                    target_assertion_id: "a-defer-claimed".into(),
                    reason: "val_harness_silently_ran_legacy_defer_pre_89d562c7".into(),
                },
                // Backdated historical truth: [Nov 19 00:00Z, Nov 22 12:00Z).
                assert_fact(
                    "a-defer-legacy-true",
                    "src:erratum-89d562c7",
                    "rsi.val_harness",
                    "defer_mode",
                    "legacy_defer_false",
                    FactKind::Observed,
                    ValidBound::At(ts("2026-11-19T00:00:00Z")),
                    ValidBound::At(ts("2026-11-22T12:00:00Z")),
                    &[],
                    None,
                ),
                // Post-fix truth starting at exact handoff 2026-11-22T12:00:00Z.
                assert_fact(
                    "a-defer-enforced",
                    "src:commit-89d562c7",
                    "rsi.val_harness",
                    "defer_mode",
                    "rust_parity_defer_enforced",
                    FactKind::Observed,
                    ValidBound::At(ts("2026-11-22T12:00:00Z")),
                    ValidBound::Unbounded,
                    &[],
                    None,
                ),
                // Withdraw ONE of the two independent thermal cap supports (DCGM remains active!).
                BitemporalEvent::WithdrawFact {
                    id: "w-thermal-ipmi".into(),
                    source_id: "src:ipmi-recalibration".into(),
                    target_assertion_id: "a-thermal-ipmi".into(),
                    reason: "ipmi_sensor_recalibrated".into(),
                },
            ],
        },
        queries: vec![
            // Current state (Nov 22 16:00Z, rev 3): post-fix enforced.
            query_spec(
                "r3-defer-now",
                "rsi.val_harness",
                "defer_mode",
                "2026-11-22T16:00:00Z",
                3,
                QueryCategory::CurrentState,
                true,
                false,
                false,
                "postfix-defer-enforced-now",
            ),
            // Exact half-open boundary handoff at Nov 22 12:00Z (rev 3): ONLY post-fix enforced.
            query_spec(
                "r3-defer-boundary-nov22-1200",
                "rsi.val_harness",
                "defer_mode",
                "2026-11-22T12:00:00Z",
                3,
                QueryCategory::WorldTimeHistory,
                true,
                true,
                false,
                "erratum-exact-boundary-handoff",
            ),
            // World-time history at Nov 20 12:00Z under rev 3: incorporates backdated correction!
            query_spec(
                "r3-defer-nov20-at-rev3",
                "rsi.val_harness",
                "defer_mode",
                "2026-11-20T12:00:00Z",
                3,
                QueryCategory::WorldTimeHistory,
                true,
                false,
                false,
                "current-knowledge-about-past-incorporates-backdated-erratum",
            ),
            // Historical knowledge at Nov 20 12:00Z under rev 1: MUST STILL return old claim!
            query_spec(
                "r3-defer-nov20-as-of-rev1",
                "rsi.val_harness",
                "defer_mode",
                "2026-11-20T12:00:00Z",
                1,
                QueryCategory::HistoricalKnowledge,
                true,
                false,
                false,
                "rev1-knowledge-must-not-forge-backdated-erratum",
            ),
            // Remaining independent support survives single withdrawal!
            query_spec(
                "r3-thermal-survives-withdrawal",
                "spark.6d1b",
                "thermal_cap_watts",
                "2026-11-22T16:00:00Z",
                3,
                QueryCategory::CurrentState,
                false,
                true,
                false,
                "dcgm-independent-support-survives-ipmi-withdrawal",
            ),
            // Historical rev 1 view of thermal cap still cites BOTH original supports!
            query_spec(
                "r3-thermal-as-of-rev1-both-supports",
                "spark.6d1b",
                "thermal_cap_watts",
                "2026-11-19T12:00:00Z",
                1,
                QueryCategory::HistoricalKnowledge,
                false,
                true,
                false,
                "rev1-view-preserves-both-original-supports",
            ),
            // Planned kernel upgrade scheduled for Nov 22 08:00Z is STILL unobserved at Nov 22 16:00Z!
            query_spec(
                "r3-plan-unobserved-after-scheduled-time",
                "spark.e442",
                "kernel_upgrade",
                "2026-11-22T16:00:00Z",
                3,
                QueryCategory::CurrentState,
                false,
                true,
                false,
                "unconfirmed-plan-remains-unknown-past-scheduled-time",
            ),
        ],
    };

    // Revision 4: 2026-11-23T01:00:00Z
    // Retroactive valid-time truncation of spark.a0a0 CUDA pin without forging rev 2 view.
    let cp4 = BitemporalCheckpoint {
        id: "rev4-retroactive-pin-truncation".into(),
        current_world_time: ts("2026-11-23T01:00:00Z"),
        commit: RevisionCommit {
            revision: 4,
            committed_at: ts("2026-11-23T01:00:00Z"),
            events: vec![
                // Retroactively close cuda-12.8 at 2026-11-22T06:00:00Z.
                BitemporalEvent::TruncateValidTime {
                    id: "t-pin-12-8-close".into(),
                    source_id: "src:nixos-switch-log-nov22".into(),
                    target_assertion_id: "a-pin-12-8".into(),
                    new_valid_to: ValidBound::At(ts("2026-11-22T06:00:00Z")),
                    reason: "nixos_generation_switched_to_cuda_12_9".into(),
                },
                // Assert new hardware pin starting at exact boundary 2026-11-22T06:00:00Z.
                assert_fact(
                    "a-pin-12-9",
                    "src:nixos-switch-log-nov22",
                    "spark.a0a0",
                    "cuda_pin",
                    "cuda-12.9-driver-575",
                    FactKind::Observed,
                    ValidBound::At(ts("2026-11-22T06:00:00Z")),
                    ValidBound::Unbounded,
                    &[],
                    None,
                ),
            ],
        },
        queries: vec![
            // Current state (Nov 23 01:00Z, rev 4): cuda-12.9.
            query_spec(
                "r4-pin-now",
                "spark.a0a0",
                "cuda_pin",
                "2026-11-23T01:00:00Z",
                4,
                QueryCategory::CurrentState,
                true,
                false,
                false,
                "current-pin-after-switch",
            ),
            // World-time history at Nov 22 10:00Z under rev 4: reflects retroactive truncation + 12.9!
            query_spec(
                "r4-pin-nov22-1000-at-rev4",
                "spark.a0a0",
                "cuda_pin",
                "2026-11-22T10:00:00Z",
                4,
                QueryCategory::WorldTimeHistory,
                true,
                false,
                false,
                "retroactive-truncation-replaces-nov22-1000-at-rev4",
            ),
            // Anti-forgery: at rev 2, Nov 22 10:00Z MUST STILL answer cuda-12.8!
            query_spec(
                "r4-pin-nov22-1000-as-of-rev2",
                "spark.a0a0",
                "cuda_pin",
                "2026-11-22T10:00:00Z",
                2,
                QueryCategory::HistoricalKnowledge,
                true,
                false,
                false,
                "rev2-view-must-not-see-rev4-truncation",
            ),
            // Exact truncation boundary at Nov 22 06:00Z (rev 4): ONLY cuda-12.9!
            query_spec(
                "r4-pin-boundary-nov22-0600",
                "spark.a0a0",
                "cuda_pin",
                "2026-11-22T06:00:00Z",
                4,
                QueryCategory::WorldTimeHistory,
                true,
                true,
                false,
                "exact-truncation-handoff-no-conflict",
            ),
            // Right-open endpoint of both conflicting v50 reports at Nov 23 00:00Z -> Unknown!
            query_spec(
                "r4-v50-expired-boundary",
                "rsi.lockbox_v50",
                "status",
                "2026-11-23T00:00:00Z",
                4,
                QueryCategory::WorldTimeHistory,
                false,
                true,
                false,
                "right-open-endpoint-excludes-both-conflicting-facts",
            ),
            // Unchanged production bundle fact preserved at rev 4.
            query_spec(
                "r4-bundle-unchanged",
                "rsi.prod_bundle",
                "bundle_digest",
                "2026-11-23T01:00:00Z",
                4,
                QueryCategory::CurrentState,
                false,
                false,
                false,
                "unchanged-fact-preserved-across-revisions",
            ),
        ],
    };

    // Revision 5: 2026-11-23T04:00:00Z
    // Retention-policy erasure of spark.secret_token + repeated historical queries.
    let cp5 = BitemporalCheckpoint {
        id: "rev5-policy-erasure-and-repeated-cutoffs".into(),
        current_world_time: ts("2026-11-23T04:00:00Z"),
        commit: RevisionCommit {
            revision: 5,
            committed_at: ts("2026-11-23T04:00:00Z"),
            events: vec![BitemporalEvent::EraseFact {
                id: "e-secret-slot".into(),
                source_id: "src:retention-policy-controller".into(),
                target_assertion_id: "a-secret-slot".into(),
                reason: "retention_policy_erased".into(),
            }],
        },
        queries: vec![
            // Current state of erased secret -> Unknown.
            query_spec(
                "r5-secret-erased-now",
                "spark.secret_token",
                "rotation_slot",
                "2026-11-23T04:00:00Z",
                5,
                QueryCategory::CurrentState,
                false,
                false,
                true,
                "erased-fact-absent-at-current-revision",
            ),
            // Policy erasure compliance: querying as_of_revision = 1 MUST NOT revive erased secret!
            query_spec(
                "r5-secret-erased-no-revival-at-rev1",
                "spark.secret_token",
                "rotation_slot",
                "2026-11-19T12:00:00Z",
                1,
                QueryCategory::HistoricalKnowledge,
                false,
                false,
                true,
                "historical-query-must-not-revive-erased-evidence",
            ),
            // Contrast: non-erased epistemic erratum at rev 1 MUST STILL return rev 1 belief!
            query_spec(
                "r5-defer-nov20-as-of-rev1-repeated",
                "rsi.val_harness",
                "defer_mode",
                "2026-11-20T12:00:00Z",
                1,
                QueryCategory::HistoricalKnowledge,
                true,
                false,
                false,
                "repeated-rev1-epistemic-query-still-preserved-at-rev5",
            ),
            // Repeated historical query at rev 3 for Nov 22 10:00Z CUDA pin (before rev 4 truncation).
            query_spec(
                "r5-pin-nov22-1000-as-of-rev3-repeated",
                "spark.a0a0",
                "cuda_pin",
                "2026-11-22T10:00:00Z",
                3,
                QueryCategory::HistoricalKnowledge,
                true,
                false,
                false,
                "repeated-rev3-query-still-sees-cuda-12-8",
            ),
            // Current view of Nov 12 late evidence preserved at rev 5.
            query_spec(
                "r5-pin-nov12-at-rev5",
                "spark.a0a0",
                "cuda_pin",
                "2026-11-12T12:00:00Z",
                5,
                QueryCategory::WorldTimeHistory,
                true,
                false,
                false,
                "late-nov12-history-preserved-at-rev5",
            ),
            // Missing/never-observed entity/predicate stays Unknown.
            query_spec(
                "r5-unobserved-entity-unknown",
                "spark.unknown_node",
                "cuda_pin",
                "2026-11-23T04:00:00Z",
                5,
                QueryCategory::CurrentState,
                false,
                true,
                false,
                "never-observed-entity-predicate-returns-unknown",
            ),
        ],
    };

    BitemporalSuite {
        id: BITEMPORAL_SUITE_ID.into(),
        checkpoints: vec![cp1, cp2, cp3, cp4, cp5],
    }
}
