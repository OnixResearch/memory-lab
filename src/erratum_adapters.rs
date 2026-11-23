//! Synthetic baseline policies for the RSI parity-bug erratum benchmark.
//! Neither represents live Mneme or Memory IR execution.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::erratum::{ErratumAnswer, ErratumEvent, ErratumMemoryAdapter};

/// Deliberately weak negative control: keeps the most recent asserted/derived
/// value per key and completely ignores erratum retractions and lineage edges.
#[derive(Default)]
pub struct NaiveAppendRecency {
    latest: BTreeMap<String, (String, String)>,
}

impl ErratumMemoryAdapter for NaiveAppendRecency {
    fn name(&self) -> &'static str {
        "naive-append-recency"
    }

    fn observe(&mut self, event: &ErratumEvent) {
        match event {
            ErratumEvent::Assert { id, key, value, .. }
            | ErratumEvent::Derive { id, key, value, .. } => {
                self.latest.insert(key.clone(), (value.clone(), id.clone()));
            }
            ErratumEvent::RetractWithErratum { .. } => {}
        }
    }

    fn query(&self, key: &str) -> ErratumAnswer {
        match self.latest.get(key) {
            Some((value, id)) => ErratumAnswer::Active {
                value: value.clone(),
                provenance: vec![id.clone()],
            },
            None => ErratumAnswer::Unknown,
        }
    }
}

struct DirectRecord {
    key: String,
    value: String,
    superseded: bool,
    retracted_status: Option<String>,
}

/// Partial baseline: handles direct retractions and supersession on keyed records,
/// but ignores `depends_on` lineage edges and therefore fails to transitively
/// invalidate derived verdicts resting on retracted base runs.
#[derive(Default)]
pub struct DirectRetractionOnly {
    records: BTreeMap<String, DirectRecord>,
    by_key: BTreeMap<String, Vec<String>>,
}

impl ErratumMemoryAdapter for DirectRetractionOnly {
    fn name(&self) -> &'static str {
        "direct-retraction-only"
    }

    fn observe(&mut self, event: &ErratumEvent) {
        match event {
            ErratumEvent::Assert {
                id,
                key,
                value,
                supersedes,
                ..
            }
            | ErratumEvent::Derive {
                id,
                key,
                value,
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
                    DirectRecord {
                        key: key.clone(),
                        value: value.clone(),
                        superseded: false,
                        retracted_status: None,
                    },
                );
                self.by_key.entry(key.clone()).or_default().push(id.clone());
            }
            ErratumEvent::RetractWithErratum {
                id, erratum_status, ..
            } => {
                if let Some(rec) = self.records.get_mut(id) {
                    rec.retracted_status = Some(erratum_status.clone());
                }
            }
        }
    }

    fn query(&self, key: &str) -> ErratumAnswer {
        let Some(ids) = self.by_key.get(key) else {
            return ErratumAnswer::Unknown;
        };
        let mut active_values = BTreeSet::new();
        let mut active_ids = BTreeSet::new();
        let mut retracted_ids = BTreeSet::new();
        let mut statuses = BTreeSet::new();
        for id in ids {
            let Some(rec) = self.records.get(id) else {
                continue;
            };
            if rec.key != key {
                continue;
            }
            if rec.retracted_status.is_none() && !rec.superseded {
                active_values.insert(rec.value.clone());
                active_ids.insert(id.clone());
            } else if let Some(status) = &rec.retracted_status {
                retracted_ids.insert(id.clone());
                statuses.insert(status.clone());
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
        if !retracted_ids.is_empty() {
            let status_list: Vec<_> = statuses.into_iter().collect();
            return ErratumAnswer::RetractedAbstain {
                erratum_status: status_list.join("; "),
                retracted_ids: retracted_ids.into_iter().collect(),
            };
        }
        ErratumAnswer::Unknown
    }
}

struct LineageNode {
    value: String,
    superseded_or_dep_superseded: bool,
    retracted_roots: BTreeSet<String>,
    erratum_statuses: BTreeSet<String>,
}

/// Incremental lineage-tracking reference baseline: maintains reverse dependency
/// adjacency and propagates erratum retractions and supersession via a
/// deterministic BFS worklist without calling the stateless replay oracle.
#[derive(Default)]
pub struct LineageRetractionSupersession {
    nodes: BTreeMap<String, LineageNode>,
    by_key: BTreeMap<String, Vec<String>>,
    dependents: BTreeMap<String, Vec<String>>,
}

impl LineageRetractionSupersession {
    fn mark_superseded_and_propagate(&mut self, targets: &[String]) {
        let mut queue = VecDeque::new();
        for target in targets {
            if let Some(node) = self.nodes.get_mut(target) {
                if !node.superseded_or_dep_superseded {
                    node.superseded_or_dep_superseded = true;
                    queue.push_back(target.clone());
                }
            }
        }
        while let Some(current) = queue.pop_front() {
            if let Some(children) = self.dependents.get(&current).cloned() {
                for child in children {
                    if let Some(node) = self.nodes.get_mut(&child) {
                        if !node.superseded_or_dep_superseded {
                            node.superseded_or_dep_superseded = true;
                            queue.push_back(child);
                        }
                    }
                }
            }
        }
    }

    fn propagate_retraction(&mut self, root_id: &str, erratum_status: &str) {
        let mut queue = VecDeque::new();
        if let Some(node) = self.nodes.get_mut(root_id) {
            let added_root = node.retracted_roots.insert(root_id.to_string());
            let added_status = node.erratum_statuses.insert(erratum_status.to_string());
            if added_root || added_status {
                queue.push_back(root_id.to_string());
            }
        }
        while let Some(current) = queue.pop_front() {
            if let Some(children) = self.dependents.get(&current).cloned() {
                for child in children {
                    if let Some(node) = self.nodes.get_mut(&child) {
                        let added_root = node.retracted_roots.insert(root_id.to_string());
                        let added_status = node.erratum_statuses.insert(erratum_status.to_string());
                        if added_root || added_status {
                            queue.push_back(child);
                        }
                    }
                }
            }
        }
    }
}

impl ErratumMemoryAdapter for LineageRetractionSupersession {
    fn name(&self) -> &'static str {
        "lineage-retraction-supersession"
    }

    fn observe(&mut self, event: &ErratumEvent) {
        match event {
            ErratumEvent::Assert {
                id,
                key,
                value,
                supersedes,
                ..
            } => {
                self.mark_superseded_and_propagate(supersedes);
                self.nodes.insert(
                    id.clone(),
                    LineageNode {
                        value: value.clone(),
                        superseded_or_dep_superseded: false,
                        retracted_roots: BTreeSet::new(),
                        erratum_statuses: BTreeSet::new(),
                    },
                );
                self.by_key.entry(key.clone()).or_default().push(id.clone());
            }
            ErratumEvent::Derive {
                id,
                key,
                value,
                depends_on,
                supersedes,
            } => {
                self.mark_superseded_and_propagate(supersedes);
                let mut retracted_roots = BTreeSet::new();
                let mut erratum_statuses = BTreeSet::new();
                let mut dep_superseded = false;
                for dep in depends_on {
                    if let Some(parent) = self.nodes.get(dep) {
                        retracted_roots.extend(parent.retracted_roots.iter().cloned());
                        erratum_statuses.extend(parent.erratum_statuses.iter().cloned());
                        if parent.superseded_or_dep_superseded {
                            dep_superseded = true;
                        }
                    }
                    self.dependents
                        .entry(dep.clone())
                        .or_default()
                        .push(id.clone());
                }
                self.nodes.insert(
                    id.clone(),
                    LineageNode {
                        value: value.clone(),
                        superseded_or_dep_superseded: dep_superseded,
                        retracted_roots,
                        erratum_statuses,
                    },
                );
                self.by_key.entry(key.clone()).or_default().push(id.clone());
            }
            ErratumEvent::RetractWithErratum {
                id, erratum_status, ..
            } => {
                self.propagate_retraction(id, erratum_status);
            }
        }
    }

    fn query(&self, key: &str) -> ErratumAnswer {
        let Some(ids) = self.by_key.get(key) else {
            return ErratumAnswer::Unknown;
        };
        let mut active_values = BTreeSet::new();
        let mut active_ids = BTreeSet::new();
        let mut non_superseded_roots = BTreeSet::new();
        let mut non_superseded_statuses = BTreeSet::new();
        let mut any_roots = BTreeSet::new();
        let mut any_statuses = BTreeSet::new();

        for id in ids {
            let Some(node) = self.nodes.get(id) else {
                continue;
            };
            if node.retracted_roots.is_empty() && !node.superseded_or_dep_superseded {
                active_values.insert(node.value.clone());
                active_ids.insert(id.clone());
            } else if !node.retracted_roots.is_empty() {
                any_roots.extend(node.retracted_roots.iter().cloned());
                any_statuses.extend(node.erratum_statuses.iter().cloned());
                if !node.superseded_or_dep_superseded {
                    non_superseded_roots.extend(node.retracted_roots.iter().cloned());
                    non_superseded_statuses.extend(node.erratum_statuses.iter().cloned());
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

        let (roots, statuses) = if !non_superseded_roots.is_empty() {
            (non_superseded_roots, non_superseded_statuses)
        } else {
            (any_roots, any_statuses)
        };
        if !roots.is_empty() {
            let status_list: Vec<_> = statuses.into_iter().collect();
            return ErratumAnswer::RetractedAbstain {
                erratum_status: status_list.join("; "),
                retracted_ids: roots.into_iter().collect(),
            };
        }
        ErratumAnswer::Unknown
    }
}

pub fn baselines() -> Vec<Box<dyn ErratumMemoryAdapter>> {
    vec![
        Box::<NaiveAppendRecency>::default(),
        Box::<DirectRetractionOnly>::default(),
        Box::<LineageRetractionSupersession>::default(),
    ]
}
