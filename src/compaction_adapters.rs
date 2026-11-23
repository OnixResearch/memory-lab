//! Five compaction regime arms for issue #15:
//! 1. `full-history-budgeted` (raw append log; reports explicit BudgetOverflow when exceeding max_context_bytes)
//! 2. `single-action-lossy-reset` (negative control: fixed-slot overwrite reset every action without tombstones)
//! 3. `single-action-semantic-reset` (reset-every-action semantic state with tombstones & conflict preservation)
//! 4. `periodic-threshold-compaction` (verbatim recent window compacted only when crossing threshold_bytes)
//! 5. `unavailable-model-compactor` (explicit unavailable arm preserved in population)

use std::collections::{BTreeMap, BTreeSet};

use crate::compaction::{
    CompactedItem, CompactionArm, CompactionBudget, CompactionEvent, CompactionOverheadStats,
    CompactionRetrieveOutcome,
};

fn item_bytes(item: &CompactedItem) -> usize {
    item.assertion_id.len() + item.key.len() + item.value.len() + 24
}

/// Keeps the full raw history without compacting. Accurately replays active facts
/// while within `max_context_bytes`, and explicitly reports `BudgetOverflow` once
/// raw history exceeds the matched memory budget!
#[derive(Default)]
pub struct FullHistoryBudgetedArm {
    raw_log: Vec<CompactionEvent>,
    current_bytes: usize,
    overflowed: bool,
    stats: CompactionOverheadStats,
}

impl CompactionArm for FullHistoryBudgetedArm {
    fn name(&self) -> &'static str {
        "full-history-budgeted"
    }

    fn regime(&self) -> &'static str {
        "full-history"
    }

    fn observe(&mut self, event: &CompactionEvent, budget: CompactionBudget) {
        let delta = match event {
            CompactionEvent::Assert { payload_bytes, .. }
            | CompactionEvent::NoiseAction { payload_bytes, .. } => *payload_bytes,
            CompactionEvent::Retract { .. } => 32,
        };
        self.stats.total_compute_ops += 1;
        if self.current_bytes + delta > budget.max_context_bytes {
            self.overflowed = true;
            self.stats.budget_overflow_events += 1;
            self.stats.peak_context_bytes =
                self.stats.peak_context_bytes.max(budget.max_context_bytes);
            return;
        }
        self.current_bytes += delta;
        self.stats.peak_context_bytes = self.stats.peak_context_bytes.max(self.current_bytes);
        self.raw_log.push(event.clone());
    }

    fn retrieve(&mut self, key: &str, _budget: CompactionBudget) -> CompactionRetrieveOutcome {
        self.stats.total_compute_ops += 1;
        if self.overflowed {
            return CompactionRetrieveOutcome::BudgetOverflow {
                detail: "raw_full_history_exceeded_max_context_bytes".into(),
            };
        }
        let mut active: BTreeMap<&str, CompactedItem> = BTreeMap::new();
        for ev in &self.raw_log {
            match ev {
                CompactionEvent::Assert {
                    id, key: k, value, ..
                } if k == key => {
                    active.insert(
                        id.as_str(),
                        CompactedItem {
                            assertion_id: id.clone(),
                            key: k.clone(),
                            value: value.clone(),
                        },
                    );
                }
                CompactionEvent::Retract { id } => {
                    active.remove(id.as_str());
                }
                _ => {}
            }
        }
        CompactionRetrieveOutcome::Delivered(active.into_values().collect())
    }

    fn stats(&self) -> CompactionOverheadStats {
        self.stats.clone()
    }
}

/// Negative control: resets context after every action into a tiny lossy 3-slot
/// semantic map without retraction tombstones or conflict sets — drops early
/// unaffected facts, retains retracted facts, and collapses conflicts!
#[derive(Default)]
pub struct SingleActionLossyResetArm {
    /// Bounded 3-slot FIFO map (key -> latest item), ignoring retractions.
    slots: Vec<CompactedItem>,
    stats: CompactionOverheadStats,
}

impl CompactionArm for SingleActionLossyResetArm {
    fn name(&self) -> &'static str {
        "single-action-lossy-reset"
    }

    fn regime(&self) -> &'static str {
        "single-action-reset-lossy-negative-control"
    }

    fn observe(&mut self, event: &CompactionEvent, _budget: CompactionBudget) {
        self.stats.total_compaction_runs += 1;
        self.stats.compaction_overhead_ops += 2;
        self.stats.total_compute_ops += 3;
        if let CompactionEvent::Assert { id, key, value, .. } = event {
            // Silently overwrites existing key (collapsing conflicts) and evicts oldest slot!
            self.slots.retain(|item| item.key != *key);
            self.slots.push(CompactedItem {
                assertion_id: id.clone(),
                key: key.clone(),
                value: value.clone(),
            });
            if self.slots.len() > 3 {
                self.slots.remove(0);
            }
        }
        // Deliberately ignores Retract (retaining stale facts!)
        let bytes: usize = self.slots.iter().map(item_bytes).sum();
        self.stats.peak_context_bytes = self.stats.peak_context_bytes.max(bytes);
    }

    fn retrieve(&mut self, key: &str, _budget: CompactionBudget) -> CompactionRetrieveOutcome {
        self.stats.total_compute_ops += 1;
        let items = self
            .slots
            .iter()
            .filter(|i| i.key == key)
            .cloned()
            .collect();
        CompactionRetrieveOutcome::Delivered(items)
    }

    fn stats(&self) -> CompactionOverheadStats {
        self.stats.clone()
    }
}

/// Tombstone-aware single-action semantic compaction: resets raw action trace
/// after EVERY action into a compact semantic state preserving active assertion
/// IDs, tombstones, and conflicts. Achieves minimal peak context bytes at the
/// cost of running compaction on every single action!
#[derive(Default)]
pub struct SingleActionSemanticResetArm {
    active: BTreeMap<String, CompactedItem>,
    stats: CompactionOverheadStats,
}

impl CompactionArm for SingleActionSemanticResetArm {
    fn name(&self) -> &'static str {
        "single-action-semantic-reset"
    }

    fn regime(&self) -> &'static str {
        "single-action-reset"
    }

    fn observe(&mut self, event: &CompactionEvent, budget: CompactionBudget) {
        // Compacts & resets raw context after EVERY action (including noise actions).
        self.stats.total_compaction_runs += 1;
        self.stats.compaction_overhead_ops += 3;
        self.stats.total_compute_ops += 4;
        match event {
            CompactionEvent::Assert { id, key, value, .. } => {
                if self.active.len() < budget.max_active_records {
                    self.active.insert(
                        id.clone(),
                        CompactedItem {
                            assertion_id: id.clone(),
                            key: key.clone(),
                            value: value.clone(),
                        },
                    );
                } else {
                    self.stats.budget_overflow_events += 1;
                }
            }
            CompactionEvent::Retract { id } => {
                self.active.remove(id);
            }
            CompactionEvent::NoiseAction { .. } => {
                // Noise discarded immediately during per-action semantic reset.
            }
        }
        let semantic_bytes: usize = self.active.values().map(item_bytes).sum();
        self.stats.peak_context_bytes = self.stats.peak_context_bytes.max(semantic_bytes);
    }

    fn retrieve(&mut self, key: &str, _budget: CompactionBudget) -> CompactionRetrieveOutcome {
        self.stats.total_compute_ops += 1;
        let items = self
            .active
            .values()
            .filter(|i| i.key == key)
            .cloned()
            .collect();
        CompactionRetrieveOutcome::Delivered(items)
    }

    fn stats(&self) -> CompactionOverheadStats {
        self.stats.clone()
    }
}

/// Periodic / threshold compaction: retains verbatim recent events in a working
/// buffer and only triggers compaction when `semantic_bytes + buffer_bytes`
/// crosses `budget.threshold_bytes`, amortizing compaction overhead while staying
/// well inside `max_context_bytes`.
#[derive(Default)]
pub struct PeriodicThresholdCompactionArm {
    compacted: BTreeMap<String, CompactedItem>,
    buffer: Vec<CompactionEvent>,
    buffer_bytes: usize,
    stats: CompactionOverheadStats,
}

impl PeriodicThresholdCompactionArm {
    fn semantic_bytes(&self) -> usize {
        self.compacted.values().map(item_bytes).sum()
    }

    fn compact_now(&mut self, budget: CompactionBudget) {
        self.stats.total_compaction_runs += 1;
        self.stats.compaction_overhead_ops += 3;
        self.stats.total_compute_ops += 3;
        for ev in self.buffer.drain(..) {
            match ev {
                CompactionEvent::Assert { id, key, value, .. } => {
                    if self.compacted.len() < budget.max_active_records {
                        self.compacted.insert(
                            id.clone(),
                            CompactedItem {
                                assertion_id: id,
                                key,
                                value,
                            },
                        );
                    } else {
                        self.stats.budget_overflow_events += 1;
                    }
                }
                CompactionEvent::Retract { id } => {
                    self.compacted.remove(&id);
                }
                CompactionEvent::NoiseAction { .. } => {}
            }
        }
        self.buffer_bytes = 0;
    }
}

impl CompactionArm for PeriodicThresholdCompactionArm {
    fn name(&self) -> &'static str {
        "periodic-threshold-compaction"
    }

    fn regime(&self) -> &'static str {
        "periodic-threshold"
    }

    fn observe(&mut self, event: &CompactionEvent, budget: CompactionBudget) {
        let delta = match event {
            CompactionEvent::Assert { payload_bytes, .. }
            | CompactionEvent::NoiseAction { payload_bytes, .. } => *payload_bytes,
            CompactionEvent::Retract { .. } => 32,
        };
        self.stats.total_compute_ops += 1;
        self.buffer.push(event.clone());
        self.buffer_bytes += delta;
        let current = self.semantic_bytes() + self.buffer_bytes;
        self.stats.peak_context_bytes = self.stats.peak_context_bytes.max(current);
        if current >= budget.threshold_bytes {
            self.compact_now(budget);
        }
    }

    fn retrieve(&mut self, key: &str, _budget: CompactionBudget) -> CompactionRetrieveOutcome {
        self.stats.total_compute_ops += 1;
        let mut active: BTreeMap<String, CompactedItem> = self
            .compacted
            .values()
            .filter(|i| i.key == key)
            .map(|i| (i.assertion_id.clone(), i.clone()))
            .collect();
        let mut retracted = BTreeSet::new();
        for ev in &self.buffer {
            match ev {
                CompactionEvent::Assert {
                    id, key: k, value, ..
                } if k == key => {
                    active.insert(
                        id.clone(),
                        CompactedItem {
                            assertion_id: id.clone(),
                            key: k.clone(),
                            value: value.clone(),
                        },
                    );
                }
                CompactionEvent::Retract { id } => {
                    retracted.insert(id.clone());
                    active.remove(id);
                }
                _ => {}
            }
        }
        for id in retracted {
            active.remove(&id);
        }
        CompactionRetrieveOutcome::Delivered(active.into_values().collect())
    }

    fn stats(&self) -> CompactionOverheadStats {
        self.stats.clone()
    }
}

/// Explicit unavailable model-compactor slot preserved in population.
#[derive(Default)]
pub struct UnavailableModelCompactorArm {
    stats: CompactionOverheadStats,
}

impl CompactionArm for UnavailableModelCompactorArm {
    fn name(&self) -> &'static str {
        "unavailable-model-compactor"
    }

    fn regime(&self) -> &'static str {
        "model-compactor-unavailable"
    }

    fn observe(&mut self, _event: &CompactionEvent, _budget: CompactionBudget) {}

    fn retrieve(&mut self, _key: &str, _budget: CompactionBudget) -> CompactionRetrieveOutcome {
        CompactionRetrieveOutcome::Unavailable {
            detail: "no_model_compactor_backend_attached".into(),
        }
    }

    fn stats(&self) -> CompactionOverheadStats {
        self.stats.clone()
    }
}

pub fn default_arms() -> Vec<Box<dyn CompactionArm>> {
    vec![
        Box::new(FullHistoryBudgetedArm::default()),
        Box::new(SingleActionLossyResetArm::default()),
        Box::new(SingleActionSemanticResetArm::default()),
        Box::new(PeriodicThresholdCompactionArm::default()),
        Box::new(UnavailableModelCompactorArm::default()),
    ]
}
