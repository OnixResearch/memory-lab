//! Independent reference oracle for erratum correction-retraction suites.
//! Recomputes every answer from scratch over the complete admitted prefix.
//! Never calls any baseline adapter or shares mutable candidate state.

use std::collections::{BTreeMap, BTreeSet};

use crate::erratum::{ErratumAnswer, ErratumEvent};

struct ReplayNode<'a> {
    key: &'a str,
    value: &'a str,
    superseded_or_dep_superseded: bool,
    retracted_roots: BTreeSet<&'a str>,
    erratum_statuses: BTreeSet<&'a str>,
}

pub(crate) fn answer(history: &[ErratumEvent], query_key: &str) -> ErratumAnswer {
    let mut direct_retractions: BTreeMap<&str, &str> = BTreeMap::new();
    let mut superseded_ids: BTreeSet<&str> = BTreeSet::new();

    for event in history {
        match event {
            ErratumEvent::Assert { supersedes, .. } | ErratumEvent::Derive { supersedes, .. } => {
                for target in supersedes {
                    superseded_ids.insert(target.as_str());
                }
            }
            ErratumEvent::RetractWithErratum {
                id, erratum_status, ..
            } => {
                direct_retractions.insert(id.as_str(), erratum_status.as_str());
            }
        }
    }

    let mut nodes: BTreeMap<&str, ReplayNode<'_>> = BTreeMap::new();
    for event in history {
        match event {
            ErratumEvent::Assert { id, key, value, .. } => {
                let mut retracted_roots = BTreeSet::new();
                let mut erratum_statuses = BTreeSet::new();
                if let Some(status) = direct_retractions.get(id.as_str()) {
                    retracted_roots.insert(id.as_str());
                    erratum_statuses.insert(*status);
                }
                nodes.insert(
                    id.as_str(),
                    ReplayNode {
                        key: key.as_str(),
                        value: value.as_str(),
                        superseded_or_dep_superseded: superseded_ids.contains(id.as_str()),
                        retracted_roots,
                        erratum_statuses,
                    },
                );
            }
            ErratumEvent::Derive {
                id,
                key,
                value,
                depends_on,
                ..
            } => {
                let mut retracted_roots = BTreeSet::new();
                let mut erratum_statuses = BTreeSet::new();
                let mut superseded = superseded_ids.contains(id.as_str());
                if let Some(status) = direct_retractions.get(id.as_str()) {
                    retracted_roots.insert(id.as_str());
                    erratum_statuses.insert(*status);
                }
                for dep in depends_on {
                    if let Some(parent) = nodes.get(dep.as_str()) {
                        retracted_roots.extend(parent.retracted_roots.iter().copied());
                        erratum_statuses.extend(parent.erratum_statuses.iter().copied());
                        if parent.superseded_or_dep_superseded {
                            superseded = true;
                        }
                    }
                }
                nodes.insert(
                    id.as_str(),
                    ReplayNode {
                        key: key.as_str(),
                        value: value.as_str(),
                        superseded_or_dep_superseded: superseded,
                        retracted_roots,
                        erratum_statuses,
                    },
                );
            }
            ErratumEvent::RetractWithErratum { .. } => {}
        }
    }

    let mut active_values: BTreeSet<String> = BTreeSet::new();
    let mut active_ids: BTreeSet<String> = BTreeSet::new();
    let mut non_superseded_retracted_roots: BTreeSet<String> = BTreeSet::new();
    let mut non_superseded_statuses: BTreeSet<String> = BTreeSet::new();
    let mut any_retracted_roots: BTreeSet<String> = BTreeSet::new();
    let mut any_statuses: BTreeSet<String> = BTreeSet::new();

    for (id, node) in &nodes {
        if node.key != query_key {
            continue;
        }
        if node.retracted_roots.is_empty() && !node.superseded_or_dep_superseded {
            active_values.insert(node.value.to_string());
            active_ids.insert((*id).to_string());
        } else if !node.retracted_roots.is_empty() {
            for root in &node.retracted_roots {
                any_retracted_roots.insert((*root).to_string());
                if !node.superseded_or_dep_superseded {
                    non_superseded_retracted_roots.insert((*root).to_string());
                }
            }
            for status in &node.erratum_statuses {
                any_statuses.insert((*status).to_string());
                if !node.superseded_or_dep_superseded {
                    non_superseded_statuses.insert((*status).to_string());
                }
            }
        }
    }

    if !active_values.is_empty() {
        let mut values: Vec<_> = active_values.into_iter().collect();
        let provenance: Vec<_> = active_ids.into_iter().collect();
        return if values.len() == 1 {
            ErratumAnswer::Active {
                value: values.remove(0),
                provenance,
            }
        } else {
            ErratumAnswer::Conflict { values, provenance }
        };
    }

    let (retracted_roots, statuses) = if !non_superseded_retracted_roots.is_empty() {
        (non_superseded_retracted_roots, non_superseded_statuses)
    } else {
        (any_retracted_roots, any_statuses)
    };

    if !retracted_roots.is_empty() {
        let status_list: Vec<_> = statuses.into_iter().collect();
        return ErratumAnswer::RetractedAbstain {
            erratum_status: status_list.join("; "),
            retracted_ids: retracted_roots.into_iter().collect(),
        };
    }

    ErratumAnswer::Unknown
}

/// True iff the admitted prefix contains at least one `Derive` event for `query_key`.
pub(crate) fn key_has_derived_evidence(history: &[ErratumEvent], query_key: &str) -> bool {
    history
        .iter()
        .any(|event| matches!(event, ErratumEvent::Derive { key, .. } if key == query_key))
}

/// True iff `expected` is an `Active` answer whose supporting assertion/verdict IDs
/// were introduced strictly after the first `RetractWithErratum` event in `history`.
pub(crate) fn is_postfix_active(history: &[ErratumEvent], expected: &ErratumAnswer) -> bool {
    let ErratumAnswer::Active { provenance, .. } = expected else {
        return false;
    };
    let Some(first_retract_idx) = history
        .iter()
        .position(|event| matches!(event, ErratumEvent::RetractWithErratum { .. }))
    else {
        return false;
    };
    let mut created_at: BTreeMap<&str, usize> = BTreeMap::new();
    for (idx, event) in history.iter().enumerate() {
        match event {
            ErratumEvent::Assert { id, .. } | ErratumEvent::Derive { id, .. } => {
                created_at.insert(id.as_str(), idx);
            }
            ErratumEvent::RetractWithErratum { .. } => {}
        }
    }
    !provenance.is_empty()
        && provenance.iter().all(|id| {
            created_at
                .get(id.as_str())
                .is_some_and(|&idx| idx > first_retract_idx)
        })
}
