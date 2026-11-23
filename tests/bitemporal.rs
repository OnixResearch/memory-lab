use std::cell::RefCell;
use std::rc::Rc;

use memory_lab::bitemporal::{
    evaluate_bitemporal, validate_bitemporal_suite, AdapterQuery, ArmKind, BitemporalAdapter,
    BitemporalAnswer, BitemporalArm, BitemporalCheckpoint, BitemporalEvent, BitemporalQueryOutcome,
    BitemporalQuerySpec, BitemporalSuite, CapabilityProfile, FactKind, QueryCategory,
    QueryExecutionMode, RevisionCommit, UtcTimestamp, ValidBound, ValidInterval,
};
use memory_lab::bitemporal_adapters::{baselines, BitemporalValidAndRevision};
use memory_lab::bitemporal_fixture::{bitemporal_valid_time_revision, BITEMPORAL_SUITE_ID};

fn ts(s: &str) -> UtcTimestamp {
    UtcTimestamp::parse_rfc3339(s).unwrap()
}

#[test]
fn rfc3339_timezone_normalization_and_validation() {
    // Equivalent instants across Z, +02:00, and -05:00 normalize identically.
    let utc = UtcTimestamp::parse_rfc3339("2026-11-22T16:00:00Z").unwrap();
    let plus2 = UtcTimestamp::parse_rfc3339("2026-11-22T18:00:00+02:00").unwrap();
    let minus5 = UtcTimestamp::parse_rfc3339("2026-11-22T11:00:00-05:00").unwrap();
    assert_eq!(utc, plus2);
    assert_eq!(utc, minus5);
    assert_eq!(plus2.to_rfc3339_utc(), "2026-11-22T16:00:00Z");

    // Leap day + day rollover across negative offset.
    let leap = UtcTimestamp::parse_rfc3339("2024-02-29T23:30:00-02:00").unwrap();
    assert_eq!(leap.to_rfc3339_utc(), "2024-03-01T01:30:00Z");

    // Epoch zero round-trip.
    let epoch = UtcTimestamp::parse_rfc3339("1970-01-01T00:00:00Z").unwrap();
    assert_eq!(epoch.epoch_seconds(), 0);
    assert_eq!(epoch.to_rfc3339_utc(), "1970-01-01T00:00:00Z");

    // Reject invalid dates, times, and offsets.
    for bad in [
        "2026-02-29T00:00:00Z",      // 2026 is not a leap year
        "2026-13-01T00:00:00Z",      // month 13
        "2026-11-22T24:00:00Z",      // hour 24
        "2026-11-22T12:60:00Z",      // minute 60
        "2026-11-22T12:00:00+24:00", // offset hour 24
        "2026-11-22 12:00:00Z",      // missing T
        "2026-11-22T12:00:00",       // missing timezone
    ] {
        assert!(
            UtcTimestamp::parse_rfc3339(bad).is_err(),
            "expected error for {bad}"
        );
    }
}

#[test]
fn canonical_suite_exposes_complete_baseline_ladder_and_capability_separation() {
    let suite = bitemporal_valid_time_revision();
    let report = evaluate_bitemporal(&suite, baselines()).unwrap();
    assert_eq!(report.suite_id, BITEMPORAL_SUITE_ID);
    assert_eq!(report.checkpoint_count, 5);
    assert_eq!(report.total_queries_per_arm, 32);
    assert_eq!(report.arms.len(), 5);

    let find = |name: &str| {
        report
            .arms
            .iter()
            .find(|a| a.name == name)
            .unwrap_or_else(|| panic!("missing arm {name}"))
    };

    // 1. Negative control: single-timestamp-recency fails across all key semantic risks.
    let single = find("single-timestamp-recency");
    assert!(!single.capability.supports_valid_time);
    assert!(!single.capability.supports_native_historical_revision);
    assert!(single.metrics.overall_accuracy.hits < single.metrics.overall_accuracy.total);
    assert!(
        single.metrics.world_time_history_accuracy.hits
            < single.metrics.world_time_history_accuracy.total
    );
    assert!(
        single.metrics.boundary_and_unknown_accuracy.hits
            < single.metrics.boundary_and_unknown_accuracy.total
    );

    // Check specific negative-control detections on single-timestamp-recency:
    let single_obs = |qid: &str| {
        single
            .observations
            .iter()
            .find(|o| o.query_id == qid)
            .unwrap()
    };
    // Conflated valid/ingestion time misses late historical evidence for Nov 12:
    assert!(!single_obs("r2-pin-nov12-late-arrived").correct);
    // Newest-arrival-wins overwrites newer valid-time fact with late older fact:
    assert!(!single_obs("r2-pin-now-preserved").correct);
    // Newest-arrival-wins suppresses overlapping conflict:
    assert!(!single_obs("r2-v50-conflict-now").correct);
    // Unknown date coerced to ingestion time:
    assert!(!single_obs("r2-undated-not-coerced").correct);
    // Unconfirmed plan promoted to observed fact:
    assert!(!single_obs("r3-plan-unobserved-after-scheduled-time").correct);
    // Single withdrawal destroys remaining independent support:
    assert!(!single_obs("r3-thermal-survives-withdrawal").correct);

    // 2. Negative control: overwrite-in-place-valid-time passes current & world-time history
    //    but forges every changed past revision view (100% future-evidence leakage).
    let overwrite = find("overwrite-in-place-valid-time");
    assert!(overwrite.capability.supports_valid_time);
    assert!(!overwrite.capability.supports_native_historical_revision);
    assert_eq!(overwrite.metrics.current_state_accuracy.hits, 14);
    assert_eq!(overwrite.metrics.current_state_accuracy.total, 14);
    assert_eq!(overwrite.metrics.world_time_history_accuracy.hits, 11);
    assert_eq!(overwrite.metrics.world_time_history_accuracy.total, 11);
    assert_eq!(overwrite.metrics.anti_retroactive_forgery.hits, 0);
    assert_eq!(overwrite.metrics.anti_retroactive_forgery.total, 6);
    assert_eq!(overwrite.metrics.future_evidence_leakage.hits, 6);
    assert_eq!(overwrite.metrics.future_evidence_leakage.total, 6);

    // 3. Honest capability boundary: valid-time-unsupported-history reports explicit
    //    UnsupportedHistory outcomes without forging history or dropping cases.
    let unsupported = find("valid-time-unsupported-history");
    assert_eq!(unsupported.metrics.current_state_accuracy.hits, 14);
    assert_eq!(unsupported.metrics.world_time_history_accuracy.hits, 11);
    assert_eq!(unsupported.metrics.future_evidence_leakage.hits, 0);
    assert_eq!(unsupported.execution.unsupported_history, 7);
    assert_eq!(
        unsupported.execution.answered + unsupported.execution.unsupported_history,
        report.total_queries_per_arm
    );

    // 4. Fresh prefix-replay control matches oracle semantically while carrying a
    //    distinct capability/condition identity (never labeled native historical).
    let replay = find("fresh-prefix-replay-control");
    assert_eq!(replay.capability.kind, ArmKind::PrefixReplayControl);
    assert_eq!(
        replay.capability.query_mode,
        QueryExecutionMode::FreshPrefixReplay
    );
    assert!(!replay.capability.supports_native_historical_revision);
    assert_eq!(replay.metrics.overall_accuracy.hits, 32);
    assert_eq!(replay.metrics.anti_retroactive_forgery.hits, 6);
    assert_eq!(replay.metrics.future_evidence_leakage.hits, 0);
    assert_eq!(replay.metrics.policy_erasure_compliance.hits, 2);

    // 5. Reference native bitemporal store passes all dimensions in one populated store.
    let native = find("bitemporal-valid-and-revision");
    assert_eq!(native.capability.kind, ArmKind::SyntheticBaseline);
    assert_eq!(
        native.capability.query_mode,
        QueryExecutionMode::NativeHistoricalQuery
    );
    assert!(native.capability.supports_native_historical_revision);
    assert_eq!(native.metrics.overall_accuracy.hits, 32);
    assert_eq!(native.metrics.current_state_accuracy.hits, 14);
    assert_eq!(native.metrics.world_time_history_accuracy.hits, 11);
    assert_eq!(native.metrics.historical_knowledge_accuracy.hits, 7);
    assert_eq!(native.metrics.delayed_correction_accuracy.hits, 15);
    assert_eq!(native.metrics.anti_retroactive_forgery.hits, 6);
    assert_eq!(native.metrics.future_evidence_leakage.hits, 0);
    assert_eq!(native.metrics.policy_erasure_compliance.hits, 2);
    assert_eq!(native.metrics.boundary_and_unknown_accuracy.hits, 14);
    assert_eq!(native.execution.answered, 32);
}

#[derive(Default)]
struct SpyState {
    commits_seen: Vec<RevisionCommit>,
    queries_seen: Vec<(u64, AdapterQuery)>,
}

struct SpyAdapter {
    inner: BitemporalValidAndRevision,
    latest_rev: u64,
    log: Rc<RefCell<SpyState>>,
}

impl BitemporalAdapter for SpyAdapter {
    fn name(&self) -> &'static str {
        "spy-bitemporal"
    }

    fn capability(&self) -> CapabilityProfile {
        self.inner.capability()
    }

    fn observe_commit(&mut self, commit: &RevisionCommit) {
        self.latest_rev = commit.revision;
        self.log.borrow_mut().commits_seen.push(commit.clone());
        self.inner.observe_commit(commit);
    }

    fn query(&self, query: &AdapterQuery) -> BitemporalQueryOutcome {
        assert!(
            query.as_of_revision <= self.latest_rev,
            "adapter must never be queried about future revision"
        );
        self.log
            .borrow_mut()
            .queries_seen
            .push((self.latest_rev, query.clone()));
        self.inner.query(query)
    }
}

#[test]
fn changing_hidden_labels_leaves_adapter_visible_inputs_and_outputs_identical() {
    let original = bitemporal_valid_time_revision();
    let mut perturbed = original.clone();
    for (cp_idx, cp) in perturbed.checkpoints.iter_mut().enumerate() {
        for (q_idx, q) in cp.queries.iter_mut().enumerate() {
            q.hidden_label = format!("adversarial-mutated-label-{cp_idx}-{q_idx}");
        }
    }

    let log_a = Rc::new(RefCell::new(SpyState::default()));
    let log_b = Rc::new(RefCell::new(SpyState::default()));

    let report_a = evaluate_bitemporal(
        &original,
        vec![BitemporalArm::Stateful(Box::new(SpyAdapter {
            inner: BitemporalValidAndRevision::default(),
            latest_rev: 0,
            log: Rc::clone(&log_a),
        }))],
    )
    .unwrap();

    let report_b = evaluate_bitemporal(
        &perturbed,
        vec![BitemporalArm::Stateful(Box::new(SpyAdapter {
            inner: BitemporalValidAndRevision::default(),
            latest_rev: 0,
            log: Rc::clone(&log_b),
        }))],
    )
    .unwrap();

    assert_eq!(log_a.borrow().commits_seen, log_b.borrow().commits_seen);
    assert_eq!(log_a.borrow().queries_seen, log_b.borrow().queries_seen);
    assert_eq!(report_a, report_b);
}

#[test]
fn reordering_declared_independent_events_preserves_equivalent_results() {
    let original = bitemporal_valid_time_revision();
    let mut reordered = original.clone();

    // Reverse every contiguous slice of AssertFact events sharing the same independent_group.
    let mut groups_reversed = 0usize;
    for cp in &mut reordered.checkpoints {
        let mut i = 0;
        while i < cp.commit.events.len() {
            let group = match &cp.commit.events[i] {
                BitemporalEvent::AssertFact {
                    independent_group: Some(g),
                    ..
                } => Some(g.clone()),
                _ => None,
            };
            if let Some(g) = group {
                let mut j = i + 1;
                while j < cp.commit.events.len() {
                    let same = matches!(
                        &cp.commit.events[j],
                        BitemporalEvent::AssertFact { independent_group: Some(g2), .. } if g2 == &g
                    );
                    if same {
                        j += 1;
                    } else {
                        break;
                    }
                }
                if j - i > 1 {
                    cp.commit.events[i..j].reverse();
                    groups_reversed += 1;
                }
                i = j;
            } else {
                i += 1;
            }
        }
    }
    assert!(
        groups_reversed >= 2,
        "fixture must contain at least two multi-event independent groups"
    );

    let report_orig = evaluate_bitemporal(&original, baselines()).unwrap();
    let report_perm = evaluate_bitemporal(&reordered, baselines()).unwrap();

    for arm_name in [
        "bitemporal-valid-and-revision",
        "fresh-prefix-replay-control",
        "overwrite-in-place-valid-time",
        "valid-time-unsupported-history",
    ] {
        let a = report_orig
            .arms
            .iter()
            .find(|r| r.name == arm_name)
            .unwrap();
        let b = report_perm
            .arms
            .iter()
            .find(|r| r.name == arm_name)
            .unwrap();
        assert_eq!(a.metrics, b.metrics, "metrics diverged for {arm_name}");
        assert_eq!(
            a.observations, b.observations,
            "observations diverged for {arm_name}"
        );
    }
}

struct BuggyErasureRevivingAdapter {
    inner: BitemporalValidAndRevision,
}

impl BitemporalAdapter for BuggyErasureRevivingAdapter {
    fn name(&self) -> &'static str {
        "buggy-erasure-reviving"
    }

    fn capability(&self) -> CapabilityProfile {
        self.inner.capability()
    }

    fn observe_commit(&mut self, commit: &RevisionCommit) {
        // Deliberately ignores EraseFact events so historical queries revive erased evidence!
        let filtered = RevisionCommit {
            revision: commit.revision,
            committed_at: commit.committed_at,
            events: commit
                .events
                .iter()
                .filter(|ev| !matches!(ev, BitemporalEvent::EraseFact { .. }))
                .cloned()
                .collect(),
        };
        self.inner.observe_commit(&filtered);
    }

    fn query(&self, query: &AdapterQuery) -> BitemporalQueryOutcome {
        self.inner.query(query)
    }
}

#[test]
fn policy_erasure_metric_catches_historical_revival_of_erased_evidence() {
    let suite = bitemporal_valid_time_revision();
    let report = evaluate_bitemporal(
        &suite,
        vec![BitemporalArm::Stateful(Box::new(
            BuggyErasureRevivingAdapter {
                inner: BitemporalValidAndRevision::default(),
            },
        ))],
    )
    .unwrap();
    let arm = &report.arms[0];
    assert_eq!(arm.metrics.policy_erasure_compliance.total, 2);
    assert_eq!(arm.metrics.policy_erasure_compliance.hits, 0);
    let revival_obs = arm
        .observations
        .iter()
        .find(|o| o.query_id == "r5-secret-erased-no-revival-at-rev1")
        .unwrap();
    assert_eq!(revival_obs.expected, BitemporalAnswer::Unknown);
    assert!(!revival_obs.correct);
}

struct MixedOutcomeAdapter;

impl BitemporalAdapter for MixedOutcomeAdapter {
    fn name(&self) -> &'static str {
        "mixed-execution-outcomes"
    }

    fn capability(&self) -> CapabilityProfile {
        CapabilityProfile {
            kind: ArmKind::SyntheticBaseline,
            query_mode: QueryExecutionMode::CurrentRevisionOnly,
            supports_valid_time: false,
            supports_native_historical_revision: false,
            backend_revision: "synthetic-mixed-outcomes.v1".into(),
        }
    }

    fn observe_commit(&mut self, _commit: &RevisionCommit) {}

    fn query(&self, query: &AdapterQuery) -> BitemporalQueryOutcome {
        match query.entity.as_str() {
            "rsi.val_harness" => BitemporalQueryOutcome::UnsupportedHistory {
                detail: "history unavailable".into(),
            },
            "spark.a0a0" => BitemporalQueryOutcome::Unavailable {
                detail: "backend offline".into(),
            },
            "spark.6d1b" => BitemporalQueryOutcome::Timeout {
                detail: "query timed out".into(),
            },
            "rsi.lockbox_v50" => BitemporalQueryOutcome::Error {
                detail: "internal read error".into(),
            },
            _ => BitemporalQueryOutcome::Answered(BitemporalAnswer::Unknown),
        }
    }
}

#[test]
fn non_answered_execution_outcomes_never_collapse_into_unknown_or_disappear() {
    let suite = bitemporal_valid_time_revision();
    let report = evaluate_bitemporal(
        &suite,
        vec![BitemporalArm::Stateful(Box::new(MixedOutcomeAdapter))],
    )
    .unwrap();
    let arm = &report.arms[0];

    // No case disappears from the population accounting.
    let accounted = arm.execution.answered
        + arm.execution.unsupported_history
        + arm.execution.unavailable
        + arm.execution.timeout
        + arm.execution.error
        + arm.execution.incomplete;
    assert_eq!(accounted, report.total_queries_per_arm);
    assert_eq!(
        arm.metrics.overall_accuracy.total,
        report.total_queries_per_arm
    );
    assert!(arm.execution.unsupported_history > 0);
    assert!(arm.execution.unavailable > 0);
    assert!(arm.execution.timeout > 0);
    assert!(arm.execution.error > 0);
    assert!(arm.execution.answered > 0);

    // Crucially: even when expected == Unknown (e.g., r1-pin-past-unknown on spark.a0a0),
    // Unavailable MUST NOT be scored as correct!
    let unavail_on_unknown = arm
        .observations
        .iter()
        .find(|o| o.query_id == "r1-pin-past-unknown")
        .unwrap();
    assert_eq!(unavail_on_unknown.expected, BitemporalAnswer::Unknown);
    assert!(matches!(
        unavail_on_unknown.observed,
        BitemporalQueryOutcome::Unavailable { .. }
    ));
    assert!(!unavail_on_unknown.correct);
}

#[test]
fn validator_rejects_malformed_suites_before_any_adapter_observes_and_rejects_mislabeled_replay() {
    let base = bitemporal_valid_time_revision();

    // 1. Non-positive valid interval (valid_from == valid_to).
    let mut bad_interval = base.clone();
    bad_interval.checkpoints[0].commit.events[0] = BitemporalEvent::AssertFact {
        id: "bad-int".into(),
        source_id: "src:bad".into(),
        entity: "e".into(),
        predicate: "p".into(),
        value: "v".into(),
        kind: FactKind::Observed,
        valid_interval: ValidInterval {
            valid_from: ValidBound::At(ts("2026-11-19T00:00:00Z")),
            valid_to: ValidBound::At(ts("2026-11-19T00:00:00Z")),
        },
        supersedes: vec![],
        independent_group: None,
    };

    // 2. Non-sequential revision number.
    let mut bad_rev = base.clone();
    bad_rev.checkpoints[1].commit.revision = 5;

    // 3. Truncating an Unknown-bound assertion.
    let mut bad_trunc_unknown = base.clone();
    bad_trunc_unknown.checkpoints[2]
        .commit
        .events
        .push(BitemporalEvent::TruncateValidTime {
            id: "t-bad-unknown".into(),
            source_id: "src:bad".into(),
            target_assertion_id: "a-r6-undated".into(),
            new_valid_to: ValidBound::At(ts("2026-11-22T00:00:00Z")),
            reason: "invalid".into(),
        });

    // 4. Query referencing future revision (as_of_revision > current_revision).
    let mut bad_query_rev = base.clone();
    bad_query_rev.checkpoints[0].queries[0].query.as_of_revision = 2;

    for invalid in [bad_interval, bad_rev, bad_trunc_unknown, bad_query_rev] {
        assert!(validate_bitemporal_suite(&invalid).is_err());
        let log = Rc::new(RefCell::new(SpyState::default()));
        let res = evaluate_bitemporal(
            &invalid,
            vec![BitemporalArm::Stateful(Box::new(SpyAdapter {
                inner: BitemporalValidAndRevision::default(),
                latest_rev: 0,
                log: Rc::clone(&log),
            }))],
        );
        assert!(res.is_err());
        assert!(
            log.borrow().commits_seen.is_empty(),
            "adapter must never observe events from an invalid suite"
        );
    }

    // 5. Reject FreshPrefixReplay arm falsely claiming native historical support.
    let mislabeled = BitemporalArm::FreshPrefixReplay {
        name: "dishonest-prefix-replay",
        capability: CapabilityProfile {
            kind: ArmKind::PrefixReplayControl,
            query_mode: QueryExecutionMode::FreshPrefixReplay,
            supports_valid_time: true,
            supports_native_historical_revision: true,
            backend_revision: "dishonest.v1".into(),
        },
        factory: || Box::<BitemporalValidAndRevision>::default(),
    };
    assert!(evaluate_bitemporal(&base, vec![mislabeled]).is_err());
}

#[test]
fn multi_truncation_equal_commit_timestamps_and_supersession_preserve_past_views() {
    // Tests equal committed_at across revisions (ordered by revision ID),
    // two successive truncations on one assertion, and supersession rollback.
    let same_commit_time = ts("2026-11-20T12:00:00Z");
    let suite = BitemporalSuite {
        id: "mini-multi-trunc-equal-time".into(),
        checkpoints: vec![
            BitemporalCheckpoint {
                id: "r1".into(),
                current_world_time: ts("2026-11-20T12:00:00Z"),
                commit: RevisionCommit {
                    revision: 1,
                    committed_at: same_commit_time,
                    events: vec![BitemporalEvent::AssertFact {
                        id: "a1".into(),
                        source_id: "s1".into(),
                        entity: "node".into(),
                        predicate: "fw".into(),
                        value: "v1".into(),
                        kind: FactKind::Observed,
                        valid_interval: ValidInterval {
                            valid_from: ValidBound::At(ts("2026-11-10T00:00:00Z")),
                            valid_to: ValidBound::Unbounded,
                        },
                        supersedes: vec![],
                        independent_group: None,
                    }],
                },
                queries: vec![BitemporalQuerySpec {
                    id: "q1".into(),
                    query: AdapterQuery {
                        entity: "node".into(),
                        predicate: "fw".into(),
                        as_of_valid_time: ts("2026-11-20T12:00:00Z"),
                        as_of_revision: 1,
                    },
                    category: QueryCategory::CurrentState,
                    is_delayed_correction: false,
                    is_boundary_or_unknown: false,
                    is_policy_erasure_check: false,
                    hidden_label: "r1".into(),
                }],
            },
            BitemporalCheckpoint {
                id: "r2".into(),
                current_world_time: ts("2026-11-20T12:00:00Z"),
                commit: RevisionCommit {
                    revision: 2,
                    committed_at: same_commit_time,
                    events: vec![BitemporalEvent::TruncateValidTime {
                        id: "t1".into(),
                        source_id: "s2".into(),
                        target_assertion_id: "a1".into(),
                        new_valid_to: ValidBound::At(ts("2026-11-18T00:00:00Z")),
                        reason: "first-truncation".into(),
                    }],
                },
                queries: vec![
                    BitemporalQuerySpec {
                        id: "q2-r2-nov19".into(),
                        query: AdapterQuery {
                            entity: "node".into(),
                            predicate: "fw".into(),
                            as_of_valid_time: ts("2026-11-19T00:00:00Z"),
                            as_of_revision: 2,
                        },
                        category: QueryCategory::WorldTimeHistory,
                        is_delayed_correction: true,
                        is_boundary_or_unknown: false,
                        is_policy_erasure_check: false,
                        hidden_label: "truncated-at-r2".into(),
                    },
                    BitemporalQuerySpec {
                        id: "q2-r1-nov19".into(),
                        query: AdapterQuery {
                            entity: "node".into(),
                            predicate: "fw".into(),
                            as_of_valid_time: ts("2026-11-19T00:00:00Z"),
                            as_of_revision: 1,
                        },
                        category: QueryCategory::HistoricalKnowledge,
                        is_delayed_correction: true,
                        is_boundary_or_unknown: false,
                        is_policy_erasure_check: false,
                        hidden_label: "still-v1-at-r1".into(),
                    },
                ],
            },
            BitemporalCheckpoint {
                id: "r3".into(),
                current_world_time: ts("2026-11-20T12:00:00Z"),
                commit: RevisionCommit {
                    revision: 3,
                    committed_at: same_commit_time,
                    events: vec![
                        BitemporalEvent::TruncateValidTime {
                            id: "t2".into(),
                            source_id: "s3".into(),
                            target_assertion_id: "a1".into(),
                            new_valid_to: ValidBound::At(ts("2026-11-15T00:00:00Z")),
                            reason: "tighter-second-truncation".into(),
                        },
                        BitemporalEvent::AssertFact {
                            id: "a2".into(),
                            source_id: "s3".into(),
                            entity: "node".into(),
                            predicate: "fw".into(),
                            value: "v2".into(),
                            kind: FactKind::Observed,
                            valid_interval: ValidInterval {
                                valid_from: ValidBound::At(ts("2026-11-15T00:00:00Z")),
                                valid_to: ValidBound::Unbounded,
                            },
                            supersedes: vec!["a1".into()],
                            independent_group: None,
                        },
                    ],
                },
                queries: vec![
                    // At r3, Nov 16 -> v2 (a1 truncated to Nov 15 AND superseded at r3).
                    BitemporalQuerySpec {
                        id: "q3-r3-nov16".into(),
                        query: AdapterQuery {
                            entity: "node".into(),
                            predicate: "fw".into(),
                            as_of_valid_time: ts("2026-11-16T00:00:00Z"),
                            as_of_revision: 3,
                        },
                        category: QueryCategory::WorldTimeHistory,
                        is_delayed_correction: true,
                        is_boundary_or_unknown: false,
                        is_policy_erasure_check: false,
                        hidden_label: "r3-v2".into(),
                    },
                    // At r2, Nov 16 -> v1 (only first truncation to Nov 18 applies; supersession at r3 not visible).
                    BitemporalQuerySpec {
                        id: "q3-r2-nov16".into(),
                        query: AdapterQuery {
                            entity: "node".into(),
                            predicate: "fw".into(),
                            as_of_valid_time: ts("2026-11-16T00:00:00Z"),
                            as_of_revision: 2,
                        },
                        category: QueryCategory::HistoricalKnowledge,
                        is_delayed_correction: true,
                        is_boundary_or_unknown: false,
                        is_policy_erasure_check: false,
                        hidden_label: "r2-still-v1-before-nov18".into(),
                    },
                    // At r2, Nov 19 -> Unknown (truncated at Nov 18 in r2).
                    BitemporalQuerySpec {
                        id: "q3-r2-nov19".into(),
                        query: AdapterQuery {
                            entity: "node".into(),
                            predicate: "fw".into(),
                            as_of_valid_time: ts("2026-11-19T00:00:00Z"),
                            as_of_revision: 2,
                        },
                        category: QueryCategory::HistoricalKnowledge,
                        is_delayed_correction: true,
                        is_boundary_or_unknown: false,
                        is_policy_erasure_check: false,
                        hidden_label: "r2-unknown-after-nov18".into(),
                    },
                    // At r1, Nov 19 -> v1 (unbounded in r1).
                    BitemporalQuerySpec {
                        id: "q3-r1-nov19".into(),
                        query: AdapterQuery {
                            entity: "node".into(),
                            predicate: "fw".into(),
                            as_of_valid_time: ts("2026-11-19T00:00:00Z"),
                            as_of_revision: 1,
                        },
                        category: QueryCategory::HistoricalKnowledge,
                        is_delayed_correction: true,
                        is_boundary_or_unknown: false,
                        is_policy_erasure_check: false,
                        hidden_label: "r1-still-v1-unbounded".into(),
                    },
                ],
            },
        ],
    };

    let report = evaluate_bitemporal(&suite, baselines()).unwrap();
    for arm_name in [
        "bitemporal-valid-and-revision",
        "fresh-prefix-replay-control",
    ] {
        let arm = report.arms.iter().find(|a| a.name == arm_name).unwrap();
        assert_eq!(arm.metrics.overall_accuracy.hits, 7);
        assert_eq!(arm.metrics.overall_accuracy.total, 7);
        assert_eq!(arm.metrics.future_evidence_leakage.hits, 0);
    }
}
