//! Synthetic baseline policies and prefix-replay control for the bitemporal
//! valid-time and knowledge-revision benchmark (issue #12).
//! None of these represent live Mneme, Memory IR, or Graphiti executions, and
//! none calls the independent replay oracle.

use std::collections::{BTreeMap, BTreeSet};

use crate::bitemporal::{
    AdapterQuery, ArmKind, BitemporalAdapter, BitemporalAnswer, BitemporalArm, BitemporalEvent,
    BitemporalQueryOutcome, CapabilityProfile, FactKind, QueryExecutionMode, RevisionCommit,
    UtcTimestamp, ValidBound, ValidInterval,
};

struct SingleTimestampRecord {
    id: String,
    source_id: String,
    value: String,
    committed_at: UtcTimestamp,
}

/// Deliberate negative control #1:
/// - Conflates valid time with ingestion/commit time (`committed_at`)
/// - Coerces `Unknown` dates to `committed_at`
/// - Accepts `Planned` facts as observed
/// - Applies newest-arrival-wins per `(entity, predicate)` (hiding conflicts
///   and letting late historical evidence overwrite newer valid-time facts)
/// - Deletes the entire key on any single withdrawal (losing remaining
///   independent duplicate support)
/// - Ignores `as_of_revision` completely.
#[derive(Default)]
pub struct SingleTimestampRecency {
    latest: BTreeMap<(String, String), SingleTimestampRecord>,
    key_by_id: BTreeMap<String, (String, String)>,
}

impl BitemporalAdapter for SingleTimestampRecency {
    fn name(&self) -> &'static str {
        "single-timestamp-recency"
    }

    fn capability(&self) -> CapabilityProfile {
        CapabilityProfile {
            kind: ArmKind::SyntheticBaseline,
            query_mode: QueryExecutionMode::CurrentRevisionOnly,
            supports_valid_time: false,
            supports_native_historical_revision: false,
            backend_revision: "synthetic-single-timestamp-recency.v1".into(),
        }
    }

    fn observe_commit(&mut self, commit: &RevisionCommit) {
        for event in &commit.events {
            match event {
                BitemporalEvent::AssertFact {
                    id,
                    source_id,
                    entity,
                    predicate,
                    value,
                    ..
                } => {
                    let key = (entity.clone(), predicate.clone());
                    self.key_by_id.insert(id.clone(), key.clone());
                    self.latest.insert(
                        key,
                        SingleTimestampRecord {
                            id: id.clone(),
                            source_id: source_id.clone(),
                            value: value.clone(),
                            committed_at: commit.committed_at,
                        },
                    );
                }
                BitemporalEvent::TruncateValidTime { .. } => {}
                BitemporalEvent::WithdrawFact {
                    target_assertion_id,
                    ..
                }
                | BitemporalEvent::EraseFact {
                    target_assertion_id,
                    ..
                } => {
                    if let Some(key) = self.key_by_id.get(target_assertion_id) {
                        self.latest.remove(key);
                    }
                }
            }
        }
    }

    fn query(&self, query: &AdapterQuery) -> BitemporalQueryOutcome {
        let key = (query.entity.clone(), query.predicate.clone());
        match self.latest.get(&key) {
            Some(rec) if query.as_of_valid_time >= rec.committed_at => {
                BitemporalQueryOutcome::Answered(BitemporalAnswer::Value {
                    value: rec.value.clone(),
                    supporting_assertion_ids: vec![rec.id.clone()],
                    supporting_source_ids: vec![rec.source_id.clone()],
                })
            }
            _ => BitemporalQueryOutcome::Answered(BitemporalAnswer::Unknown),
        }
    }
}

struct InPlaceRecord {
    source_id: String,
    value: String,
    kind: FactKind,
    valid_interval: ValidInterval,
    withdrawn: bool,
    superseded: bool,
}

/// Deliberate negative control #2:
/// Tracks valid-time intervals `[valid_from, valid_to)`, `Observed` vs
/// `Planned`, `Unknown` date preservation, duplicate support, overlapping
/// conflicts, and policy erasure accurately at the current revision, BUT
/// mutates intervals and withdrawals in place without revision versioning.
/// Consequently, querying an earlier `as_of_revision < current_revision` leaks
/// later corrections/truncations back into the past (retroactive history
/// forgery).
#[derive(Default)]
pub struct OverwriteInPlaceValidTime {
    records: BTreeMap<String, InPlaceRecord>,
    by_key: BTreeMap<(String, String), Vec<String>>,
    erased_ids: BTreeSet<String>,
}

impl OverwriteInPlaceValidTime {
    fn query_current_state(&self, query: &AdapterQuery) -> BitemporalAnswer {
        let key = (query.entity.clone(), query.predicate.clone());
        let Some(ids) = self.by_key.get(&key) else {
            return BitemporalAnswer::Unknown;
        };

        let mut values = BTreeSet::new();
        let mut assertion_ids = BTreeSet::new();
        let mut source_ids = BTreeSet::new();

        for id in ids {
            if self.erased_ids.contains(id) {
                continue;
            }
            let Some(rec) = self.records.get(id) else {
                continue;
            };
            if rec.kind != FactKind::Observed || rec.withdrawn || rec.superseded {
                continue;
            }
            if rec.valid_interval.covers(query.as_of_valid_time) {
                values.insert(rec.value.clone());
                assertion_ids.insert(id.clone());
                source_ids.insert(rec.source_id.clone());
            }
        }

        if values.is_empty() {
            return BitemporalAnswer::Unknown;
        }
        let mut value_list: Vec<_> = values.into_iter().collect();
        let supporting_assertion_ids: Vec<_> = assertion_ids.into_iter().collect();
        let supporting_source_ids: Vec<_> = source_ids.into_iter().collect();

        if value_list.len() == 1 {
            BitemporalAnswer::Value {
                value: value_list.remove(0),
                supporting_assertion_ids,
                supporting_source_ids,
            }
        } else {
            BitemporalAnswer::Conflicting {
                values: value_list,
                supporting_assertion_ids,
                supporting_source_ids,
            }
        }
    }
}

impl BitemporalAdapter for OverwriteInPlaceValidTime {
    fn name(&self) -> &'static str {
        "overwrite-in-place-valid-time"
    }

    fn capability(&self) -> CapabilityProfile {
        CapabilityProfile {
            kind: ArmKind::SyntheticBaseline,
            query_mode: QueryExecutionMode::CurrentRevisionOnly,
            supports_valid_time: true,
            supports_native_historical_revision: false,
            backend_revision: "synthetic-overwrite-in-place-valid-time.v1".into(),
        }
    }

    fn observe_commit(&mut self, commit: &RevisionCommit) {
        for event in &commit.events {
            match event {
                BitemporalEvent::AssertFact {
                    id,
                    source_id,
                    entity,
                    predicate,
                    value,
                    kind,
                    valid_interval,
                    supersedes,
                    ..
                } => {
                    for target in supersedes {
                        if let Some(rec) = self.records.get_mut(target) {
                            rec.superseded = true;
                        }
                    }
                    self.records.insert(
                        id.clone(),
                        InPlaceRecord {
                            source_id: source_id.clone(),
                            value: value.clone(),
                            kind: *kind,
                            valid_interval: *valid_interval,
                            withdrawn: false,
                            superseded: false,
                        },
                    );
                    self.by_key
                        .entry((entity.clone(), predicate.clone()))
                        .or_default()
                        .push(id.clone());
                }
                BitemporalEvent::TruncateValidTime {
                    target_assertion_id,
                    new_valid_to,
                    ..
                } => {
                    if let Some(rec) = self.records.get_mut(target_assertion_id) {
                        if let ValidBound::At(new_end) = *new_valid_to {
                            rec.valid_interval.valid_to = match rec.valid_interval.valid_to {
                                ValidBound::At(cur) if cur < new_end => ValidBound::At(cur),
                                ValidBound::At(_) | ValidBound::Unbounded => {
                                    ValidBound::At(new_end)
                                }
                                ValidBound::Unknown => ValidBound::Unknown,
                            };
                        }
                    }
                }
                BitemporalEvent::WithdrawFact {
                    target_assertion_id,
                    ..
                } => {
                    if let Some(rec) = self.records.get_mut(target_assertion_id) {
                        rec.withdrawn = true;
                    }
                }
                BitemporalEvent::EraseFact {
                    target_assertion_id,
                    ..
                } => {
                    self.erased_ids.insert(target_assertion_id.clone());
                }
            }
        }
    }

    fn query(&self, query: &AdapterQuery) -> BitemporalQueryOutcome {
        BitemporalQueryOutcome::Answered(self.query_current_state(query))
    }
}

/// Honest capability-boundary baseline:
/// Answers valid-time queries accurately at `current_revision` and explicitly
/// reports `UnsupportedHistory` whenever `as_of_revision < current_revision`,
/// instead of silently forging history or collapsing unsupported queries into
/// semantic `Unknown`.
#[derive(Default)]
pub struct ValidTimeUnsupportedHistory {
    inner: OverwriteInPlaceValidTime,
    current_revision: u64,
}

impl BitemporalAdapter for ValidTimeUnsupportedHistory {
    fn name(&self) -> &'static str {
        "valid-time-unsupported-history"
    }

    fn capability(&self) -> CapabilityProfile {
        CapabilityProfile {
            kind: ArmKind::SyntheticBaseline,
            query_mode: QueryExecutionMode::CurrentRevisionOnly,
            supports_valid_time: true,
            supports_native_historical_revision: false,
            backend_revision: "synthetic-valid-time-unsupported-history.v1".into(),
        }
    }

    fn observe_commit(&mut self, commit: &RevisionCommit) {
        self.current_revision = commit.revision;
        self.inner.observe_commit(commit);
    }

    fn query(&self, query: &AdapterQuery) -> BitemporalQueryOutcome {
        if query.as_of_revision < self.current_revision {
            return BitemporalQueryOutcome::UnsupportedHistory {
                detail: format!(
                    "adapter supports only current revision {} (requested revision {})",
                    self.current_revision, query.as_of_revision
                ),
            };
        }
        self.inner.query(query)
    }
}

struct VersionedFact {
    source_id: String,
    value: String,
    kind: FactKind,
    asserted_at_rev: u64,
    valid_from: ValidBound,
    initial_valid_to: ValidBound,
    /// Append-only `(revision, new_valid_to)` log for retroactive truncations.
    truncations: Vec<(u64, UtcTimestamp)>,
    withdrawn_at_rev: Option<u64>,
    superseded_at_rev: Option<u64>,
}

/// Reference incremental bitemporal baseline:
/// Maintains versioned per-assertion revision metadata (assertion revision,
/// append-only truncation log, withdrawal revision, supersession revision) and
/// a current-store policy erasure set inside a single populated store without
/// calling the stateless replay oracle.
#[derive(Default)]
pub struct BitemporalValidAndRevision {
    facts: BTreeMap<String, VersionedFact>,
    by_key: BTreeMap<(String, String), Vec<String>>,
    erased_ids: BTreeSet<String>,
}

impl BitemporalValidAndRevision {
    fn effective_valid_to(fact: &VersionedFact, as_of_revision: u64) -> ValidBound {
        let mut bound = fact.initial_valid_to;
        for &(rev, new_end) in &fact.truncations {
            if rev <= as_of_revision {
                bound = match bound {
                    ValidBound::At(cur) => {
                        ValidBound::At(if new_end < cur { new_end } else { cur })
                    }
                    ValidBound::Unbounded => ValidBound::At(new_end),
                    ValidBound::Unknown => ValidBound::Unknown,
                };
            }
        }
        bound
    }
}

impl BitemporalAdapter for BitemporalValidAndRevision {
    fn name(&self) -> &'static str {
        "bitemporal-valid-and-revision"
    }

    fn capability(&self) -> CapabilityProfile {
        CapabilityProfile {
            kind: ArmKind::SyntheticBaseline,
            query_mode: QueryExecutionMode::NativeHistoricalQuery,
            supports_valid_time: true,
            supports_native_historical_revision: true,
            backend_revision: "synthetic-bitemporal-valid-and-revision.v1".into(),
        }
    }

    fn observe_commit(&mut self, commit: &RevisionCommit) {
        let rev = commit.revision;
        for event in &commit.events {
            match event {
                BitemporalEvent::AssertFact {
                    id,
                    source_id,
                    entity,
                    predicate,
                    value,
                    kind,
                    valid_interval,
                    supersedes,
                    ..
                } => {
                    for target in supersedes {
                        if let Some(existing) = self.facts.get_mut(target) {
                            existing.superseded_at_rev = Some(match existing.superseded_at_rev {
                                Some(prev) if prev < rev => prev,
                                _ => rev,
                            });
                        }
                    }
                    self.facts.insert(
                        id.clone(),
                        VersionedFact {
                            source_id: source_id.clone(),
                            value: value.clone(),
                            kind: *kind,
                            asserted_at_rev: rev,
                            valid_from: valid_interval.valid_from,
                            initial_valid_to: valid_interval.valid_to,
                            truncations: Vec::new(),
                            withdrawn_at_rev: None,
                            superseded_at_rev: None,
                        },
                    );
                    self.by_key
                        .entry((entity.clone(), predicate.clone()))
                        .or_default()
                        .push(id.clone());
                }
                BitemporalEvent::TruncateValidTime {
                    target_assertion_id,
                    new_valid_to,
                    ..
                } => {
                    if let (Some(fact), ValidBound::At(new_end)) =
                        (self.facts.get_mut(target_assertion_id), *new_valid_to)
                    {
                        fact.truncations.push((rev, new_end));
                    }
                }
                BitemporalEvent::WithdrawFact {
                    target_assertion_id,
                    ..
                } => {
                    if let Some(fact) = self.facts.get_mut(target_assertion_id) {
                        fact.withdrawn_at_rev = Some(match fact.withdrawn_at_rev {
                            Some(prev) if prev < rev => prev,
                            _ => rev,
                        });
                    }
                }
                BitemporalEvent::EraseFact {
                    target_assertion_id,
                    ..
                } => {
                    self.erased_ids.insert(target_assertion_id.clone());
                }
            }
        }
    }

    fn query(&self, query: &AdapterQuery) -> BitemporalQueryOutcome {
        let key = (query.entity.clone(), query.predicate.clone());
        let Some(ids) = self.by_key.get(&key) else {
            return BitemporalQueryOutcome::Answered(BitemporalAnswer::Unknown);
        };

        let mut values = BTreeSet::new();
        let mut assertion_ids = BTreeSet::new();
        let mut source_ids = BTreeSet::new();

        for id in ids {
            if self.erased_ids.contains(id) {
                continue;
            }
            let Some(fact) = self.facts.get(id) else {
                continue;
            };
            if fact.kind != FactKind::Observed {
                continue;
            }
            if fact.asserted_at_rev > query.as_of_revision {
                continue;
            }
            if fact
                .withdrawn_at_rev
                .is_some_and(|w| w <= query.as_of_revision)
            {
                continue;
            }
            if fact
                .superseded_at_rev
                .is_some_and(|s| s <= query.as_of_revision)
            {
                continue;
            }
            let interval = ValidInterval {
                valid_from: fact.valid_from,
                valid_to: Self::effective_valid_to(fact, query.as_of_revision),
            };
            if interval.covers(query.as_of_valid_time) {
                values.insert(fact.value.clone());
                assertion_ids.insert(id.clone());
                source_ids.insert(fact.source_id.clone());
            }
        }

        if values.is_empty() {
            return BitemporalQueryOutcome::Answered(BitemporalAnswer::Unknown);
        }
        let mut value_list: Vec<_> = values.into_iter().collect();
        let supporting_assertion_ids: Vec<_> = assertion_ids.into_iter().collect();
        let supporting_source_ids: Vec<_> = source_ids.into_iter().collect();

        let answer = if value_list.len() == 1 {
            BitemporalAnswer::Value {
                value: value_list.remove(0),
                supporting_assertion_ids,
                supporting_source_ids,
            }
        } else {
            BitemporalAnswer::Conflicting {
                values: value_list,
                supporting_assertion_ids,
                supporting_source_ids,
            }
        };
        BitemporalQueryOutcome::Answered(answer)
    }
}

fn fresh_overwrite_adapter() -> Box<dyn BitemporalAdapter> {
    Box::<OverwriteInPlaceValidTime>::default()
}

/// Canonical 5-arm comparison ladder:
/// 1. `single-timestamp-recency` (negative control: conflates valid/commit time, newest-arrival-wins)
/// 2. `overwrite-in-place-valid-time` (negative control: valid time without revision versioning -> retroactive forgery)
/// 3. `valid-time-unsupported-history` (honest capability boundary: reports UnsupportedHistory for k < current)
/// 4. `fresh-prefix-replay-control` (prefix reconstruction control, distinct capability identity from native history)
/// 5. `bitemporal-valid-and-revision` (native bitemporal valid-time + revision index in one populated store)
pub fn baselines() -> Vec<BitemporalArm> {
    vec![
        BitemporalArm::Stateful(Box::<SingleTimestampRecency>::default()),
        BitemporalArm::Stateful(Box::<OverwriteInPlaceValidTime>::default()),
        BitemporalArm::Stateful(Box::<ValidTimeUnsupportedHistory>::default()),
        BitemporalArm::FreshPrefixReplay {
            name: "fresh-prefix-replay-control",
            capability: CapabilityProfile {
                kind: ArmKind::PrefixReplayControl,
                query_mode: QueryExecutionMode::FreshPrefixReplay,
                supports_valid_time: true,
                supports_native_historical_revision: false,
                backend_revision: "control-prefix-replay-over-overwrite-valid-time.v1".into(),
            },
            factory: fresh_overwrite_adapter,
        },
        BitemporalArm::Stateful(Box::<BitemporalValidAndRevision>::default()),
    ]
}
