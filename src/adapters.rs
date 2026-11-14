//! Synthetic baselines, neither of which represents Mneme or Memory IR.

use std::collections::{BTreeMap, BTreeSet};

use crate::{Answer, Event, MemoryAdapter};

/// Deliberately weak negative control: stores the last asserted value and
/// ignores withdrawal and competing evidence.
#[derive(Default)]
pub struct LatestAssertion {
    values: BTreeMap<String, String>,
}

impl MemoryAdapter for LatestAssertion {
    fn name(&self) -> &'static str {
        "latest-assertion"
    }

    fn observe(&mut self, event: &Event) {
        if let Event::Assert { key, value, .. } = event {
            self.values.insert(key.clone(), value.clone());
        }
    }

    fn query(&self, key: &str) -> Answer {
        self.values
            .get(key)
            .map_or(Answer::Unknown, |v| Answer::Value(v.clone()))
    }
}

/// Maintains active assertion identities incrementally. A second assertion of
/// the same value is independent support; only distinct values conflict.
#[derive(Default)]
pub struct ActiveRecords {
    records: BTreeMap<String, (String, String)>,
}

impl MemoryAdapter for ActiveRecords {
    fn name(&self) -> &'static str {
        "active-records"
    }

    fn observe(&mut self, event: &Event) {
        match event {
            Event::Assert { id, key, value } => {
                self.records
                    .insert(id.clone(), (key.clone(), value.clone()));
            }
            Event::Retract { id } => {
                self.records.remove(id);
            }
        }
    }

    fn query(&self, key: &str) -> Answer {
        let values: BTreeSet<_> = self
            .records
            .values()
            .filter(|(stored_key, _)| stored_key == key)
            .map(|(_, value)| value.clone())
            .collect();
        if values.is_empty() {
            Answer::Unknown
        } else if values.len() == 1 {
            Answer::Value(values.into_iter().next().expect("one active value"))
        } else {
            Answer::Conflict(values.into_iter().collect())
        }
    }
}

pub fn baselines() -> Vec<Box<dyn MemoryAdapter>> {
    vec![
        Box::<LatestAssertion>::default(),
        Box::<ActiveRecords>::default(),
    ]
}
