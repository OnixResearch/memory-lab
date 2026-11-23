//! Independent stateless history-prefix replay oracle for bitemporal valid-time
//! and knowledge-revision suites. Recomputes every answer from scratch over the
//! permitted revision prefix plus current-store retention policy erasures.
//! Never calls any candidate adapter or shares mutable candidate state.

use std::collections::{BTreeMap, BTreeSet};

use crate::bitemporal::{
    AdapterQuery, BitemporalAnswer, BitemporalEvent, FactKind, RevisionCommit, UtcTimestamp,
    ValidBound, ValidInterval,
};

struct ReplayAssertion<'a> {
    source_id: &'a str,
    entity: &'a str,
    predicate: &'a str,
    value: &'a str,
    kind: FactKind,
    valid_interval: ValidInterval,
}

fn tighten_valid_to(current: ValidBound, proposed: ValidBound) -> ValidBound {
    match (current, proposed) {
        (ValidBound::At(cur), ValidBound::At(new_end)) => {
            ValidBound::At(if new_end < cur { new_end } else { cur })
        }
        (ValidBound::Unbounded, ValidBound::At(new_end)) => ValidBound::At(new_end),
        _ => current,
    }
}

/// Recompute the exact expected answer for `query` given all commits up to the
/// current revision (`commits_up_to_current`).
///
/// Epistemic events (`AssertFact`, `TruncateValidTime`, `WithdrawFact`) are
/// filtered strictly to `commit.revision <= query.as_of_revision`.
/// Policy erasures (`EraseFact`) from anywhere in `commits_up_to_current`
/// remain enforced so historical queries never revive erased evidence.
pub(crate) fn answer(
    commits_up_to_current: &[RevisionCommit],
    query: &AdapterQuery,
) -> BitemporalAnswer {
    // Step 1: Collect currently erased assertion IDs from the store's current
    // retention/access policy (all commits up to current_revision).
    let mut currently_erased: BTreeSet<&str> = BTreeSet::new();
    for commit in commits_up_to_current {
        for event in &commit.events {
            if let BitemporalEvent::EraseFact {
                target_assertion_id,
                ..
            } = event
            {
                currently_erased.insert(target_assertion_id.as_str());
            }
        }
    }

    // Step 2: Reconstruct epistemic state strictly from commits <= as_of_revision.
    let mut assertions: BTreeMap<&str, ReplayAssertion<'_>> = BTreeMap::new();
    let mut withdrawn: BTreeSet<&str> = BTreeSet::new();
    let mut superseded: BTreeSet<&str> = BTreeSet::new();
    let mut truncations: BTreeMap<&str, ValidBound> = BTreeMap::new();

    for commit in commits_up_to_current {
        if commit.revision > query.as_of_revision {
            continue;
        }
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
                        superseded.insert(target.as_str());
                    }
                    assertions.insert(
                        id.as_str(),
                        ReplayAssertion {
                            source_id: source_id.as_str(),
                            entity: entity.as_str(),
                            predicate: predicate.as_str(),
                            value: value.as_str(),
                            kind: *kind,
                            valid_interval: *valid_interval,
                        },
                    );
                }
                BitemporalEvent::TruncateValidTime {
                    target_assertion_id,
                    new_valid_to,
                    ..
                } => {
                    truncations
                        .entry(target_assertion_id.as_str())
                        .and_modify(|existing| {
                            *existing = tighten_valid_to(*existing, *new_valid_to);
                        })
                        .or_insert(*new_valid_to);
                }
                BitemporalEvent::WithdrawFact {
                    target_assertion_id,
                    ..
                } => {
                    withdrawn.insert(target_assertion_id.as_str());
                }
                BitemporalEvent::EraseFact { .. } => {}
            }
        }
    }

    // Step 3: Filter active Observed assertions covering `query.as_of_valid_time`.
    let mut active_values: BTreeSet<String> = BTreeSet::new();
    let mut supporting_assertion_ids: BTreeSet<String> = BTreeSet::new();
    let mut supporting_source_ids: BTreeSet<String> = BTreeSet::new();

    for (id, assertion) in &assertions {
        if assertion.entity != query.entity || assertion.predicate != query.predicate {
            continue;
        }
        if assertion.kind != FactKind::Observed {
            continue;
        }
        if currently_erased.contains(id) || withdrawn.contains(id) || superseded.contains(id) {
            continue;
        }
        let effective_valid_to = match truncations.get(id) {
            Some(trunc) => tighten_valid_to(assertion.valid_interval.valid_to, *trunc),
            None => assertion.valid_interval.valid_to,
        };
        let effective_interval = ValidInterval {
            valid_from: assertion.valid_interval.valid_from,
            valid_to: effective_valid_to,
        };
        if covers_half_open(effective_interval, query.as_of_valid_time) {
            active_values.insert(assertion.value.to_string());
            supporting_assertion_ids.insert((*id).to_string());
            supporting_source_ids.insert(assertion.source_id.to_string());
        }
    }

    if active_values.is_empty() {
        return BitemporalAnswer::Unknown;
    }

    let mut values: Vec<String> = active_values.into_iter().collect();
    let assertion_ids: Vec<String> = supporting_assertion_ids.into_iter().collect();
    let source_ids: Vec<String> = supporting_source_ids.into_iter().collect();

    if values.len() == 1 {
        BitemporalAnswer::Value {
            value: values.remove(0),
            supporting_assertion_ids: assertion_ids,
            supporting_source_ids: source_ids,
        }
    } else {
        BitemporalAnswer::Conflicting {
            values,
            supporting_assertion_ids: assertion_ids,
            supporting_source_ids: source_ids,
        }
    }
}

fn covers_half_open(interval: ValidInterval, t: UtcTimestamp) -> bool {
    interval.covers(t)
}
