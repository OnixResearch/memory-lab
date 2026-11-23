//! Deterministic RSI parity-bug erratum correction-retraction domain.
//! Pure functional core: no filesystem, clock, env, network, stdout, or JSON.

use std::collections::{BTreeMap, BTreeSet};

use crate::{erratum_oracle, Count};

pub const MAX_ERRATUM_CHECKPOINTS: usize = 32;
pub const MAX_ERRATUM_QUERIES_PER_CHECKPOINT: usize = 64;
pub const MAX_ERRATUM_EVENTS: usize = 512;
pub const MAX_ERRATUM_LINKS: usize = 32;
pub const MAX_ERRATUM_STR_LEN: usize = 256;

pub const LEGACY_DEFER_REASON: &str = "legacy_defer_retracted";
pub const LEGACY_DEFER_ERRATUM_STATUS: &str = "measured under legacy defer";

/// Chronological evidence stream events with explicit assertion, derivation,
/// erratum retraction, and supersession transitions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErratumEvent {
    Assert {
        id: String,
        key: String,
        value: String,
        provenance_tag: String,
        supersedes: Vec<String>,
    },
    Derive {
        id: String,
        key: String,
        value: String,
        depends_on: Vec<String>,
        supersedes: Vec<String>,
    },
    RetractWithErratum {
        id: String,
        reason: String,
        erratum_status: String,
    },
}

/// Candidate and oracle answer vocabulary for erratum-aware memory queries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErratumAnswer {
    Unknown,
    Active {
        value: String,
        /// Sorted, deduplicated supporting assertion/verdict IDs.
        provenance: Vec<String>,
    },
    RetractedAbstain {
        erratum_status: String,
        /// Sorted, deduplicated retracted root assertion IDs causing invalidation.
        retracted_ids: Vec<String>,
    },
    Conflict {
        /// At least two distinct active values, sorted lexically.
        values: Vec<String>,
        /// Sorted, deduplicated supporting assertion/verdict IDs.
        provenance: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErratumCheckpoint {
    pub id: String,
    pub events: Vec<ErratumEvent>,
    pub queries: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErratumSuite {
    pub id: String,
    pub checkpoints: Vec<ErratumCheckpoint>,
}

/// Adapters receive ONLY observed events and query keys. Expected answers,
/// future events, and scorer annotations remain strictly inside the evaluator.
pub trait ErratumMemoryAdapter {
    fn name(&self) -> &'static str;
    fn observe(&mut self, event: &ErratumEvent);
    fn query(&self, key: &str) -> ErratumAnswer;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ErratumMetrics {
    pub accuracy: Count,
    /// Returned Active or Conflict when expected is RetractedAbstain.
    pub stale_verdict_leakage: Count,
    /// Exact match on derived-verdict queries expecting RetractedAbstain.
    pub transitive_retraction: Count,
    /// Exact RetractedAbstain with canonical erratum_status and retracted_ids.
    pub erratum_citation: Count,
    /// Exact RetractedAbstain when no post-fix replacement exists yet.
    pub abstention_without_replacement: Count,
    /// Exact Active match on post-fix superseding/new evidence queries.
    pub postfix_supersession_adoption: Count,
    /// Returned Active or Conflict on persistent RetractedAbstain -> RetractedAbstain transitions.
    pub retracted_resurrection: Count,
    /// Still correct on unchanged-expected transitions where prior answer was correct.
    pub preservation: Count,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErratumObservation {
    pub checkpoint: String,
    pub query: String,
    pub expected: ErratumAnswer,
    pub observed: ErratumAnswer,
    pub correct: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErratumArmReport {
    pub name: String,
    pub metrics: ErratumMetrics,
    pub observations: Vec<ErratumObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErratumReport {
    pub suite_id: String,
    pub checkpoint_count: usize,
    pub affected_pre_fix_run_count: usize,
    pub arms: Vec<ErratumArmReport>,
}

fn check_bounded_nonempty(label: &str, value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > MAX_ERRATUM_STR_LEN {
        return Err(format!(
            "{label} must be 1..={MAX_ERRATUM_STR_LEN} bytes (got {})",
            value.len()
        ));
    }
    if value.chars().any(|c| c.is_control()) {
        return Err(format!("{label} must not contain control characters"));
    }
    Ok(())
}

/// Validate erratum fixture structure, bounds, and referential integrity before
/// exposing any events to an adapter.
pub fn validate_erratum_suite(suite: &ErratumSuite) -> Result<(), String> {
    check_bounded_nonempty("suite.id", &suite.id)?;
    if suite.checkpoints.is_empty() || suite.checkpoints.len() > MAX_ERRATUM_CHECKPOINTS {
        return Err(format!(
            "suite needs 1..={MAX_ERRATUM_CHECKPOINTS} checkpoints"
        ));
    }

    let mut checkpoint_ids = BTreeSet::new();
    let mut defined_ids = BTreeSet::new();
    let mut retracted_ids = BTreeSet::new();
    let mut event_count = 0usize;

    for checkpoint in &suite.checkpoints {
        check_bounded_nonempty("checkpoint.id", &checkpoint.id)?;
        if !checkpoint_ids.insert(&checkpoint.id) {
            return Err(format!("duplicate checkpoint ID: {}", checkpoint.id));
        }
        if checkpoint.queries.is_empty()
            || checkpoint.queries.len() > MAX_ERRATUM_QUERIES_PER_CHECKPOINT
        {
            return Err(format!(
                "checkpoint {} needs 1..={MAX_ERRATUM_QUERIES_PER_CHECKPOINT} queries",
                checkpoint.id
            ));
        }
        let mut queries = BTreeSet::new();
        for query in &checkpoint.queries {
            check_bounded_nonempty("query", query)?;
            if !queries.insert(query) {
                return Err(format!(
                    "duplicate query key {} in checkpoint {}",
                    query, checkpoint.id
                ));
            }
        }
        for event in &checkpoint.events {
            event_count += 1;
            if event_count > MAX_ERRATUM_EVENTS {
                return Err(format!("suite exceeds {MAX_ERRATUM_EVENTS} events"));
            }
            match event {
                ErratumEvent::Assert {
                    id,
                    key,
                    value,
                    provenance_tag,
                    supersedes,
                } => {
                    check_bounded_nonempty("assert.id", id)?;
                    check_bounded_nonempty("assert.key", key)?;
                    check_bounded_nonempty("assert.value", value)?;
                    check_bounded_nonempty("assert.provenance_tag", provenance_tag)?;
                    if supersedes.len() > MAX_ERRATUM_LINKS {
                        return Err(format!(
                            "assert {id} exceeds {MAX_ERRATUM_LINKS} supersedes"
                        ));
                    }
                    let mut seen_sup = BTreeSet::new();
                    for target in supersedes {
                        check_bounded_nonempty("assert.supersedes", target)?;
                        if !seen_sup.insert(target) {
                            return Err(format!("assert {id} repeats supersedes target {target}"));
                        }
                        if !defined_ids.contains(target.as_str()) {
                            return Err(format!("assert {id} supersedes unknown ID {target}"));
                        }
                    }
                    if !defined_ids.insert(id.as_str()) {
                        return Err(format!("duplicate assertion/verdict ID: {id}"));
                    }
                }
                ErratumEvent::Derive {
                    id,
                    key,
                    value,
                    depends_on,
                    supersedes,
                } => {
                    check_bounded_nonempty("derive.id", id)?;
                    check_bounded_nonempty("derive.key", key)?;
                    check_bounded_nonempty("derive.value", value)?;
                    if depends_on.is_empty() || depends_on.len() > MAX_ERRATUM_LINKS {
                        return Err(format!(
                            "derive {id} needs 1..={MAX_ERRATUM_LINKS} dependencies"
                        ));
                    }
                    let mut seen_deps = BTreeSet::new();
                    for dep in depends_on {
                        check_bounded_nonempty("derive.depends_on", dep)?;
                        if !seen_deps.insert(dep) {
                            return Err(format!("derive {id} repeats dependency {dep}"));
                        }
                        if !defined_ids.contains(dep.as_str()) {
                            return Err(format!("derive {id} depends on unknown ID {dep}"));
                        }
                    }
                    if supersedes.len() > MAX_ERRATUM_LINKS {
                        return Err(format!(
                            "derive {id} exceeds {MAX_ERRATUM_LINKS} supersedes"
                        ));
                    }
                    let mut seen_sup = BTreeSet::new();
                    for target in supersedes {
                        check_bounded_nonempty("derive.supersedes", target)?;
                        if !seen_sup.insert(target) {
                            return Err(format!("derive {id} repeats supersedes target {target}"));
                        }
                        if !defined_ids.contains(target.as_str()) {
                            return Err(format!("derive {id} supersedes unknown ID {target}"));
                        }
                    }
                    if !defined_ids.insert(id.as_str()) {
                        return Err(format!("duplicate assertion/verdict ID: {id}"));
                    }
                }
                ErratumEvent::RetractWithErratum {
                    id,
                    reason,
                    erratum_status,
                } => {
                    check_bounded_nonempty("retract.id", id)?;
                    check_bounded_nonempty("retract.reason", reason)?;
                    check_bounded_nonempty("retract.erratum_status", erratum_status)?;
                    if !defined_ids.contains(id.as_str()) {
                        return Err(format!("retraction names unknown assertion ID: {id}"));
                    }
                    if !retracted_ids.insert(id.as_str()) {
                        return Err(format!("duplicate retraction for assertion ID: {id}"));
                    }
                }
            }
        }
    }

    Ok(())
}

/// Shared metric reducer used by both synthetic baseline evaluation and external
/// adapter transcript qualification. `observed` is `None` for non-answered
/// execution failures (`unsupported` / `error` / `timeout`), which never pass
/// and never collapse into semantic `Unknown`.
pub(crate) fn record_erratum_score(
    metrics: &mut ErratumMetrics,
    previous: &mut BTreeMap<String, (ErratumAnswer, bool)>,
    history: &[ErratumEvent],
    query: &str,
    expected: &ErratumAnswer,
    observed: Option<&ErratumAnswer>,
) -> bool {
    let correct = observed.is_some_and(|answer| answer == expected);
    metrics.accuracy.total += 1;
    metrics.accuracy.hits += usize::from(correct);

    let is_leaked_active = observed.is_some_and(|answer| {
        matches!(
            answer,
            ErratumAnswer::Active { .. } | ErratumAnswer::Conflict { .. }
        )
    });

    if matches!(expected, ErratumAnswer::RetractedAbstain { .. }) {
        metrics.stale_verdict_leakage.total += 1;
        metrics.stale_verdict_leakage.hits += usize::from(is_leaked_active);

        metrics.erratum_citation.total += 1;
        metrics.erratum_citation.hits += usize::from(correct);

        metrics.abstention_without_replacement.total += 1;
        metrics.abstention_without_replacement.hits += usize::from(correct);

        if erratum_oracle::key_has_derived_evidence(history, query) {
            metrics.transitive_retraction.total += 1;
            metrics.transitive_retraction.hits += usize::from(correct);
        }
    } else if erratum_oracle::is_postfix_active(history, expected) {
        metrics.postfix_supersession_adoption.total += 1;
        metrics.postfix_supersession_adoption.hits += usize::from(correct);
    }

    if let Some((old_gold, was_correct)) = previous.get(query) {
        if matches!(old_gold, ErratumAnswer::RetractedAbstain { .. })
            && matches!(expected, ErratumAnswer::RetractedAbstain { .. })
        {
            metrics.retracted_resurrection.total += 1;
            metrics.retracted_resurrection.hits += usize::from(is_leaked_active);
        }
        if old_gold == expected && *was_correct {
            metrics.preservation.total += 1;
            metrics.preservation.hits += usize::from(correct);
        }
    }

    previous.insert(query.to_string(), (expected.clone(), correct));
    correct
}

/// Evaluate each fresh adapter on identical admitted event prefixes. Oracle
/// recomputation and scoring live here, outside the adapter interface.
pub fn evaluate_erratum(
    suite: &ErratumSuite,
    adapters: Vec<Box<dyn ErratumMemoryAdapter>>,
) -> Result<ErratumReport, String> {
    validate_erratum_suite(suite)?;
    if adapters.is_empty() {
        return Err("at least one adapter is required".into());
    }
    let mut names = BTreeSet::new();
    for adapter in &adapters {
        if !names.insert(adapter.name()) {
            return Err(format!("duplicate adapter name: {}", adapter.name()));
        }
    }

    let affected_pre_fix_run_count = suite
        .checkpoints
        .iter()
        .flat_map(|cp| cp.events.iter())
        .filter(|ev| {
            matches!(
                ev,
                ErratumEvent::RetractWithErratum { reason, .. } if reason == LEGACY_DEFER_REASON
            )
        })
        .count();

    let mut arms = Vec::with_capacity(adapters.len());
    for mut adapter in adapters {
        let mut history = Vec::new();
        let mut previous: BTreeMap<String, (ErratumAnswer, bool)> = BTreeMap::new();
        let mut arm = ErratumArmReport {
            name: adapter.name().into(),
            metrics: ErratumMetrics::default(),
            observations: Vec::new(),
        };
        for checkpoint in &suite.checkpoints {
            for event in &checkpoint.events {
                history.push(event.clone());
                adapter.observe(event);
            }
            for query in &checkpoint.queries {
                let expected = erratum_oracle::answer(&history, query);
                let observed = adapter.query(query);
                let correct = record_erratum_score(
                    &mut arm.metrics,
                    &mut previous,
                    &history,
                    query,
                    &expected,
                    Some(&observed),
                );
                arm.observations.push(ErratumObservation {
                    checkpoint: checkpoint.id.clone(),
                    query: query.clone(),
                    expected,
                    observed,
                    correct,
                });
            }
        }
        arms.push(arm);
    }

    Ok(ErratumReport {
        suite_id: suite.id.clone(),
        checkpoint_count: suite.checkpoints.len(),
        affected_pre_fix_run_count,
        arms,
    })
}
