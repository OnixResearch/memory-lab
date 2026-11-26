//! Compaction regime arms and executable negative controls for
//! `shelley-auto-compaction-v1` (OnixResearch/memory-lab#21, default-off).
//!
//! Also provides an opt-in adapter bridge (`compaction_arms_with_shelley_opt_in`)
//! to `#15`'s `compaction::CompactionArm` while keeping `compaction_adapters::default_arms()`
//! strictly untouched.

use std::collections::{BTreeMap, BTreeSet};

use crate::compaction::{
    CompactedItem, CompactionArm, CompactionBudget, CompactionEvent, CompactionOverheadStats,
    CompactionRetrieveOutcome,
};
use crate::compaction_adapters;
use crate::shelley_compaction::{
    evaluate_shelley_arms, ItemOrigin, ShelleyBudget, ShelleyCompactionArm,
    ShelleyCompactionConfig, ShelleyEvent, ShelleyNegativeControlResult, ShelleyQueryCategory,
    ShelleyReport, ShelleyRetrieveOutcome, ShelleyRetrievedItem, ShelleySuite,
    ShelleyTokenCostAccounting,
};

const PER_ENTRY_DRAFT_TOKENS: usize = 14;
const PER_ENTRY_COMPACT_TOKENS: usize = 8;
const PER_PINNED_TOKENS: usize = 10;
const ARCHIVE_HEADER_TOKENS: usize = 8;
const TRIMMED_TOOL_STUB_TOKENS: usize = 4;

fn bytes_per_token_estimate(tokens: usize) -> usize {
    tokens * 4
}

fn item_bytes(assertion_id: &str, key: &str, value: &str) -> usize {
    assertion_id.len() + key.len() + value.len() + 24
}

#[derive(Clone, Debug)]
struct SummaryEntry {
    assertion_id: String,
    key: String,
    value: String,
}

#[derive(Clone, Debug)]
struct ArchivePointer {
    #[allow(dead_code)]
    segment_id: String,
    #[allow(dead_code)]
    archived_events: usize,
    #[allow(dead_code)]
    archived_tokens: usize,
}

// ============================================================================
// Arm 1: Full-history uncompacted control (captures quadratic O(N^2) prompt cost)
// ============================================================================

#[derive(Default)]
pub struct FullHistoryControlArm {
    raw_log: Vec<ShelleyEvent>,
    current_tokens: usize,
    current_bytes: usize,
    overflowed: bool,
    accounting: ShelleyTokenCostAccounting,
}

impl ShelleyCompactionArm for FullHistoryControlArm {
    fn name(&self) -> &'static str {
        "full_history_control"
    }

    fn regime(&self) -> &'static str {
        "full-history"
    }

    fn execution_boundary(&self) -> &'static str {
        "bounded_contract_harness"
    }

    fn default_off_opt_in_required(&self) -> bool {
        false
    }

    fn observe(&mut self, event: &ShelleyEvent, budget: ShelleyBudget) {
        let dt = event.tokens();
        let db = event.payload_bytes();
        self.accounting.total_compute_ops += 1;

        if self.current_tokens + dt > budget.max_context_tokens
            || self.current_bytes + db > budget.max_context_bytes
        {
            self.overflowed = true;
            self.accounting.budget_overflow_events += 1;
            self.accounting.peak_context_tokens = self
                .accounting
                .peak_context_tokens
                .max(budget.max_context_tokens);
            self.accounting.peak_context_bytes = self
                .accounting
                .peak_context_bytes
                .max(budget.max_context_bytes);
            self.accounting.cumulative_prompt_tokens_sent += budget.max_context_tokens as u64;
            self.accounting.total_logical_latency_units +=
                1 + (budget.max_context_tokens as u64 / 32);
            return;
        }

        self.current_tokens += dt;
        self.current_bytes += db;
        self.raw_log.push(event.clone());
        self.accounting.peak_context_tokens =
            self.accounting.peak_context_tokens.max(self.current_tokens);
        self.accounting.peak_context_bytes =
            self.accounting.peak_context_bytes.max(self.current_bytes);
        self.accounting.retained_tokens_final = self.current_tokens;
        self.accounting.cumulative_prompt_tokens_sent += self.current_tokens as u64;
        self.accounting.total_logical_latency_units += 1 + (self.current_tokens as u64 / 32);
    }

    fn retrieve(&mut self, key: &str, _budget: ShelleyBudget) -> ShelleyRetrieveOutcome {
        self.accounting.total_compute_ops += 1;
        self.accounting.total_logical_latency_units += 1;
        if self.overflowed {
            return ShelleyRetrieveOutcome::BudgetOverflow {
                detail: "raw_full_history_exceeded_max_context_budget".into(),
            };
        }
        let mut active: BTreeMap<&str, ShelleyRetrievedItem> = BTreeMap::new();
        for ev in &self.raw_log {
            match ev {
                ShelleyEvent::Assert {
                    id, key: k, value, ..
                } if k == key => {
                    active.insert(
                        id.as_str(),
                        ShelleyRetrievedItem {
                            assertion_id: id.clone(),
                            key: k.clone(),
                            value: value.clone(),
                            origin: ItemOrigin::VerbatimTail,
                        },
                    );
                }
                ShelleyEvent::Retract { id, .. } => {
                    active.remove(id.as_str());
                }
                _ => {}
            }
        }
        ShelleyRetrieveOutcome::Delivered(active.into_values().collect())
    }

    fn accounting(&self) -> ShelleyTokenCostAccounting {
        self.accounting.clone()
    }
}

// ============================================================================
// Arm 2: #15 Single-action semantic reset control
// ============================================================================

#[derive(Default)]
pub struct SingleActionSemanticResetControlArm {
    active: BTreeMap<String, SummaryEntry>,
    accounting: ShelleyTokenCostAccounting,
}

impl ShelleyCompactionArm for SingleActionSemanticResetControlArm {
    fn name(&self) -> &'static str {
        "single_action_semantic_reset"
    }

    fn regime(&self) -> &'static str {
        "single-action-reset"
    }

    fn execution_boundary(&self) -> &'static str {
        "bounded_contract_harness"
    }

    fn default_off_opt_in_required(&self) -> bool {
        false
    }

    fn observe(&mut self, event: &ShelleyEvent, budget: ShelleyBudget) {
        self.accounting.compaction_trigger_count += 1;
        self.accounting.compaction_overhead_ops += 3;
        self.accounting.total_compute_ops += 4;
        self.accounting.compaction_trigger_overhead_tokens += 16;

        match event {
            ShelleyEvent::Assert {
                id,
                key,
                value,
                tokens,
                ..
            } => {
                if self.active.len() < budget.max_active_records {
                    self.active.insert(
                        id.clone(),
                        SummaryEntry {
                            assertion_id: id.clone(),
                            key: key.clone(),
                            value: value.clone(),
                        },
                    );
                    self.accounting.dropped_tokens_total +=
                        tokens.saturating_sub(PER_ENTRY_COMPACT_TOKENS) as u64;
                } else {
                    self.accounting.budget_overflow_events += 1;
                }
            }
            ShelleyEvent::Retract { id, tokens, .. } => {
                self.active.remove(id);
                self.accounting.dropped_tokens_total += *tokens as u64;
            }
            ShelleyEvent::ToolOutput { tokens, .. } => {
                self.accounting.dropped_tokens_total += *tokens as u64;
            }
        }

        let sem_tokens = self.active.len() * PER_ENTRY_COMPACT_TOKENS;
        let sem_bytes: usize = self
            .active
            .values()
            .map(|e| item_bytes(&e.assertion_id, &e.key, &e.value))
            .sum();
        self.accounting.peak_context_tokens = self.accounting.peak_context_tokens.max(sem_tokens);
        self.accounting.peak_context_bytes = self.accounting.peak_context_bytes.max(sem_bytes);
        self.accounting.summary_tokens_peak = self.accounting.summary_tokens_peak.max(sem_tokens);
        self.accounting.summary_tokens_final = sem_tokens;
        self.accounting.retained_tokens_final = sem_tokens;
        self.accounting.cumulative_prompt_tokens_sent += sem_tokens as u64 + 16;
        self.accounting.total_logical_latency_units += 4 + (sem_tokens as u64 / 32);
    }

    fn retrieve(&mut self, key: &str, _budget: ShelleyBudget) -> ShelleyRetrieveOutcome {
        self.accounting.total_compute_ops += 1;
        self.accounting.total_logical_latency_units += 1;
        let items = self
            .active
            .values()
            .filter(|e| e.key == key)
            .map(|e| ShelleyRetrievedItem {
                assertion_id: e.assertion_id.clone(),
                key: e.key.clone(),
                value: e.value.clone(),
                origin: ItemOrigin::StructuredRecord,
            })
            .collect();
        ShelleyRetrieveOutcome::Delivered(items)
    }

    fn accounting(&self) -> ShelleyTokenCostAccounting {
        self.accounting.clone()
    }
}

// ============================================================================
// Arm 3: #15 Single-action lossy reset negative control
// ============================================================================

#[derive(Default)]
pub struct SingleActionLossyResetControlArm {
    slots: Vec<SummaryEntry>,
    accounting: ShelleyTokenCostAccounting,
}

impl ShelleyCompactionArm for SingleActionLossyResetControlArm {
    fn name(&self) -> &'static str {
        "single_action_lossy_reset"
    }

    fn regime(&self) -> &'static str {
        "single-action-reset-lossy-negative-control"
    }

    fn execution_boundary(&self) -> &'static str {
        "bounded_contract_harness"
    }

    fn default_off_opt_in_required(&self) -> bool {
        false
    }

    fn observe(&mut self, event: &ShelleyEvent, _budget: ShelleyBudget) {
        self.accounting.compaction_trigger_count += 1;
        self.accounting.compaction_overhead_ops += 2;
        self.accounting.total_compute_ops += 3;
        self.accounting.compaction_trigger_overhead_tokens += 12;

        match event {
            ShelleyEvent::Assert {
                id,
                key,
                value,
                tokens,
                ..
            } => {
                self.slots.retain(|s| s.key != *key);
                self.slots.push(SummaryEntry {
                    assertion_id: id.clone(),
                    key: key.clone(),
                    value: value.clone(),
                });
                if self.slots.len() > 3 {
                    self.slots.remove(0);
                }
                self.accounting.dropped_tokens_total +=
                    tokens.saturating_sub(PER_ENTRY_COMPACT_TOKENS) as u64;
            }
            ShelleyEvent::Retract { tokens, .. } | ShelleyEvent::ToolOutput { tokens, .. } => {
                self.accounting.dropped_tokens_total += *tokens as u64;
            }
        }

        let slot_tokens = self.slots.len() * PER_ENTRY_COMPACT_TOKENS;
        let slot_bytes: usize = self
            .slots
            .iter()
            .map(|e| item_bytes(&e.assertion_id, &e.key, &e.value))
            .sum();
        self.accounting.peak_context_tokens = self.accounting.peak_context_tokens.max(slot_tokens);
        self.accounting.peak_context_bytes = self.accounting.peak_context_bytes.max(slot_bytes);
        self.accounting.retained_tokens_final = slot_tokens;
        self.accounting.cumulative_prompt_tokens_sent += slot_tokens as u64 + 12;
        self.accounting.total_logical_latency_units += 2;
    }

    fn retrieve(&mut self, key: &str, _budget: ShelleyBudget) -> ShelleyRetrieveOutcome {
        self.accounting.total_compute_ops += 1;
        self.accounting.total_logical_latency_units += 1;
        let items = self
            .slots
            .iter()
            .filter(|e| e.key == key)
            .map(|e| ShelleyRetrievedItem {
                assertion_id: e.assertion_id.clone(),
                key: e.key.clone(),
                value: e.value.clone(),
                origin: ItemOrigin::LossySlot,
            })
            .collect();
        ShelleyRetrieveOutcome::Delivered(items)
    }

    fn accounting(&self) -> ShelleyTokenCostAccounting {
        self.accounting.clone()
    }
}

// ============================================================================
// Arm 4: #15 Periodic threshold compaction control
// ============================================================================

#[derive(Default)]
pub struct PeriodicThresholdControlArm {
    compacted: BTreeMap<String, SummaryEntry>,
    buffer: Vec<ShelleyEvent>,
    buffer_tokens: usize,
    buffer_bytes: usize,
    accounting: ShelleyTokenCostAccounting,
}

impl PeriodicThresholdControlArm {
    fn semantic_tokens(&self) -> usize {
        self.compacted.len() * PER_ENTRY_COMPACT_TOKENS
    }

    fn semantic_bytes(&self) -> usize {
        self.compacted
            .values()
            .map(|e| item_bytes(&e.assertion_id, &e.key, &e.value))
            .sum()
    }

    fn compact_now(&mut self, budget: ShelleyBudget) {
        self.accounting.compaction_trigger_count += 1;
        self.accounting.compaction_overhead_ops += 3;
        self.accounting.total_compute_ops += 3;
        self.accounting.compaction_trigger_overhead_tokens += 20;
        self.accounting.cumulative_prompt_tokens_sent += 20;
        self.accounting.total_logical_latency_units += 3;

        for ev in self.buffer.drain(..) {
            match ev {
                ShelleyEvent::Assert {
                    id,
                    key,
                    value,
                    tokens,
                    ..
                } => {
                    if self.compacted.len() < budget.max_active_records {
                        self.compacted.insert(
                            id.clone(),
                            SummaryEntry {
                                assertion_id: id,
                                key,
                                value,
                            },
                        );
                        self.accounting.dropped_tokens_total +=
                            tokens.saturating_sub(PER_ENTRY_COMPACT_TOKENS) as u64;
                    } else {
                        self.accounting.budget_overflow_events += 1;
                    }
                }
                ShelleyEvent::Retract { id, tokens, .. } => {
                    self.compacted.remove(&id);
                    self.accounting.dropped_tokens_total += tokens as u64;
                }
                ShelleyEvent::ToolOutput { tokens, .. } => {
                    self.accounting.dropped_tokens_total += tokens as u64;
                }
            }
        }
        self.buffer_tokens = 0;
        self.buffer_bytes = 0;
    }
}

impl ShelleyCompactionArm for PeriodicThresholdControlArm {
    fn name(&self) -> &'static str {
        "periodic_threshold_compaction"
    }

    fn regime(&self) -> &'static str {
        "periodic-threshold"
    }

    fn execution_boundary(&self) -> &'static str {
        "bounded_contract_harness"
    }

    fn default_off_opt_in_required(&self) -> bool {
        false
    }

    fn observe(&mut self, event: &ShelleyEvent, budget: ShelleyBudget) {
        self.accounting.total_compute_ops += 1;
        self.buffer_tokens += event.tokens();
        self.buffer_bytes += event.payload_bytes();
        self.buffer.push(event.clone());

        let cur_tokens = self.semantic_tokens() + self.buffer_tokens;
        let cur_bytes = self.semantic_bytes() + self.buffer_bytes;
        self.accounting.peak_context_tokens = self.accounting.peak_context_tokens.max(cur_tokens);
        self.accounting.peak_context_bytes = self.accounting.peak_context_bytes.max(cur_bytes);
        self.accounting.cumulative_prompt_tokens_sent += cur_tokens as u64;
        self.accounting.total_logical_latency_units += 1 + (cur_tokens as u64 / 32);

        if cur_tokens >= budget.auto_trigger_threshold_tokens {
            self.compact_now(budget);
        }

        let sem_tokens = self.semantic_tokens();
        self.accounting.summary_tokens_peak = self.accounting.summary_tokens_peak.max(sem_tokens);
        self.accounting.summary_tokens_final = sem_tokens;
        self.accounting.retained_tokens_final = sem_tokens + self.buffer_tokens;
    }

    fn retrieve(&mut self, key: &str, _budget: ShelleyBudget) -> ShelleyRetrieveOutcome {
        self.accounting.total_compute_ops += 1;
        self.accounting.total_logical_latency_units += 1;
        let mut active: BTreeMap<String, ShelleyRetrievedItem> = self
            .compacted
            .values()
            .filter(|e| e.key == key)
            .map(|e| {
                (
                    e.assertion_id.clone(),
                    ShelleyRetrievedItem {
                        assertion_id: e.assertion_id.clone(),
                        key: e.key.clone(),
                        value: e.value.clone(),
                        origin: ItemOrigin::StructuredRecord,
                    },
                )
            })
            .collect();
        let mut retracted = BTreeSet::new();
        for ev in &self.buffer {
            match ev {
                ShelleyEvent::Assert {
                    id, key: k, value, ..
                } if k == key => {
                    active.insert(
                        id.clone(),
                        ShelleyRetrievedItem {
                            assertion_id: id.clone(),
                            key: k.clone(),
                            value: value.clone(),
                            origin: ItemOrigin::VerbatimTail,
                        },
                    );
                }
                ShelleyEvent::Retract { id, .. } => {
                    retracted.insert(id.clone());
                    active.remove(id);
                }
                _ => {}
            }
        }
        for id in retracted {
            active.remove(&id);
        }
        ShelleyRetrieveOutcome::Delivered(active.into_values().collect())
    }

    fn accounting(&self) -> ShelleyTokenCostAccounting {
        self.accounting.clone()
    }
}

// ============================================================================
// Arm 5 & 6: Shelley Automatic Compaction (Retraction-Aware vs Naive Summary)
// ============================================================================

pub struct ShelleyAutoCompactionArm {
    arm_name: &'static str,
    regime_label: &'static str,
    config: ShelleyCompactionConfig,
    pinned: BTreeMap<String, SummaryEntry>,
    summary_entries: BTreeMap<String, SummaryEntry>,
    summary_order: Vec<String>,
    retracted_ids: BTreeSet<String>,
    recent_tail: Vec<ShelleyEvent>,
    archived_segments: Vec<ArchivePointer>,
    compact_mode: bool,
    next_segment_seq: usize,
    accounting: ShelleyTokenCostAccounting,
}

impl ShelleyAutoCompactionArm {
    pub fn retraction_aware(config: ShelleyCompactionConfig) -> Result<Self, String> {
        if !config.enabled {
            return Err("shelley_auto_compaction is default-off; set config.enabled = true".into());
        }
        Ok(Self {
            arm_name: "shelley_auto_compaction",
            regime_label: "shelley-auto-compaction-retraction-aware",
            config,
            pinned: BTreeMap::new(),
            summary_entries: BTreeMap::new(),
            summary_order: Vec::new(),
            retracted_ids: BTreeSet::new(),
            recent_tail: Vec::new(),
            archived_segments: Vec::new(),
            compact_mode: false,
            next_segment_seq: 1,
            accounting: ShelleyTokenCostAccounting::default(),
        })
    }

    pub fn naive_negative_control(enabled: bool) -> Result<Self, String> {
        if !enabled {
            return Err("shelley_auto_compaction is default-off; set config.enabled = true".into());
        }
        Ok(Self {
            arm_name: "shelley_auto_compaction_naive",
            regime_label: "shelley-auto-compaction-naive-negative-control",
            config: ShelleyCompactionConfig {
                enabled: true,
                pin_invariants: true,
                propagate_retractions_to_summaries: false,
                enforce_linter_bounds: true,
            },
            pinned: BTreeMap::new(),
            summary_entries: BTreeMap::new(),
            summary_order: Vec::new(),
            retracted_ids: BTreeSet::new(),
            recent_tail: Vec::new(),
            archived_segments: Vec::new(),
            compact_mode: false,
            next_segment_seq: 1,
            accounting: ShelleyTokenCostAccounting::default(),
        })
    }

    fn pinned_tokens(&self) -> usize {
        self.pinned.len() * PER_PINNED_TOKENS
    }

    fn summary_tokens(&self) -> usize {
        let per_entry = if self.compact_mode {
            PER_ENTRY_COMPACT_TOKENS
        } else {
            PER_ENTRY_DRAFT_TOKENS
        };
        let header = if self.archived_segments.is_empty() {
            0
        } else {
            ARCHIVE_HEADER_TOKENS
        };
        header + self.summary_entries.len() * per_entry
    }

    fn tail_tokens(&self) -> usize {
        self.recent_tail.iter().map(ShelleyEvent::tokens).sum()
    }

    fn active_tokens(&self) -> usize {
        self.pinned_tokens() + self.summary_tokens() + self.tail_tokens()
    }

    fn active_bytes(&self) -> usize {
        let pinned_bytes: usize = self
            .pinned
            .values()
            .map(|e| item_bytes(&e.assertion_id, &e.key, &e.value))
            .sum();
        let summary_bytes: usize = self
            .summary_entries
            .values()
            .map(|e| item_bytes(&e.assertion_id, &e.key, &e.value))
            .sum();
        let tail_bytes: usize = self
            .recent_tail
            .iter()
            .map(ShelleyEvent::payload_bytes)
            .sum();
        let header_bytes = if self.archived_segments.is_empty() {
            0
        } else {
            bytes_per_token_estimate(ARCHIVE_HEADER_TOKENS)
        };
        pinned_bytes + summary_bytes + header_bytes + tail_bytes
    }

    fn insert_summary_entry(&mut self, entry: SummaryEntry) {
        if !self.summary_entries.contains_key(&entry.assertion_id) {
            self.summary_order.push(entry.assertion_id.clone());
        }
        self.summary_entries
            .insert(entry.assertion_id.clone(), entry);
    }

    fn remove_summary_entry(&mut self, id: &str) {
        self.summary_entries.remove(id);
        self.summary_order.retain(|existing| existing != id);
    }

    fn compact_in_place(&mut self, budget: ShelleyBudget) {
        self.accounting.compaction_trigger_count += 1;
        // Harness nudge + sequential index over active tail messages.
        let nudge_tokens = 24 + (self.recent_tail.len() as u64 * 4);
        self.accounting.compaction_trigger_overhead_tokens += nudge_tokens;
        self.accounting.cumulative_prompt_tokens_sent += nudge_tokens;
        self.accounting.compaction_overhead_ops += 5;
        self.accounting.total_compute_ops += 5;
        self.accounting.total_logical_latency_units += 6;

        let split_idx = if self.recent_tail.len() > budget.recent_tail_events {
            self.recent_tail.len() - budget.recent_tail_events
        } else {
            self.recent_tail.len() / 2
        };

        let older: Vec<ShelleyEvent> = self.recent_tail.drain(..split_idx).collect();
        let mut archived_tokens = 0usize;
        let archived_count = older.len();

        // In naive mode, only retractions inside `older` cancel assertions inside `older`;
        // already-squished summaries from prior generations are NOT updated!
        let mut local_retracts = BTreeSet::new();
        for ev in &older {
            if let ShelleyEvent::Retract { id, .. } = ev {
                local_retracts.insert(id.clone());
            }
        }

        for ev in older {
            archived_tokens += ev.tokens();
            match ev {
                ShelleyEvent::Assert {
                    id,
                    key,
                    value,
                    pinned,
                    tokens,
                    ..
                } => {
                    if self.config.propagate_retractions_to_summaries
                        && self.retracted_ids.contains(&id)
                    {
                        self.accounting.dropped_tokens_total += tokens as u64;
                        continue;
                    }
                    if !self.config.propagate_retractions_to_summaries
                        && local_retracts.contains(&id)
                    {
                        self.accounting.dropped_tokens_total += tokens as u64;
                        continue;
                    }
                    let entry = SummaryEntry {
                        assertion_id: id,
                        key,
                        value,
                    };
                    if pinned && self.config.pin_invariants {
                        self.accounting.dropped_tokens_total +=
                            tokens.saturating_sub(PER_PINNED_TOKENS) as u64;
                        self.pinned.insert(entry.assertion_id.clone(), entry);
                    } else {
                        let kept = if self.compact_mode {
                            PER_ENTRY_COMPACT_TOKENS
                        } else {
                            PER_ENTRY_DRAFT_TOKENS
                        };
                        self.accounting.dropped_tokens_total += tokens.saturating_sub(kept) as u64;
                        self.insert_summary_entry(entry);
                    }
                }
                ShelleyEvent::Retract { id, tokens, .. } => {
                    self.accounting.dropped_tokens_total += tokens as u64;
                    if self.config.propagate_retractions_to_summaries {
                        self.retracted_ids.insert(id.clone());
                        self.pinned.remove(&id);
                        self.remove_summary_entry(&id);
                    }
                }
                ShelleyEvent::ToolOutput { tokens, .. } => {
                    // Tool outputs are trimmed down to a tiny stub + archive pointer.
                    self.accounting.dropped_tokens_total +=
                        tokens.saturating_sub(TRIMMED_TOOL_STUB_TOKENS) as u64;
                }
            }
        }

        let seg_id = format!("sqlite-seg-{}", self.next_segment_seq);
        self.next_segment_seq += 1;
        self.archived_segments.push(ArchivePointer {
            segment_id: seg_id,
            archived_events: archived_count,
            archived_tokens,
        });
        self.accounting.archived_pointer_count = self.archived_segments.len();

        // Shelley also trims bulky tool outputs in the remaining working tail
        // down to compact stubs referencing the archive so context drops cleanly
        // below the auto-trigger threshold after compaction-in-place.
        for ev in &mut self.recent_tail {
            if let ShelleyEvent::ToolOutput {
                tokens,
                payload_bytes,
                ..
            } = ev
            {
                if *tokens > TRIMMED_TOOL_STUB_TOKENS {
                    self.accounting.dropped_tokens_total +=
                        tokens.saturating_sub(TRIMMED_TOOL_STUB_TOKENS) as u64;
                    *tokens = TRIMMED_TOOL_STUB_TOKENS;
                    *payload_bytes = bytes_per_token_estimate(TRIMMED_TOOL_STUB_TOKENS);
                }
            }
        }

        // Shelley linter bounds check: verify draft isn't oversized or undersized.
        if self.config.enforce_linter_bounds {
            let draft_tokens = self.summary_tokens();
            if draft_tokens > budget.max_summary_tokens {
                self.accounting.linter_retry_rounds += 1;
                self.accounting.compaction_trigger_overhead_tokens += 32;
                self.accounting.cumulative_prompt_tokens_sent += 32;
                self.accounting.compaction_overhead_ops += 4;
                self.accounting.total_compute_ops += 4;
                self.accounting.total_logical_latency_units += 8;
                self.compact_mode = true;

                // If still over max_summary_tokens after compacting metadata,
                // evict oldest unpinned summary entries (models over-compression loss
                // when invariants aren't pinned!).
                while self.summary_tokens() > budget.max_summary_tokens {
                    if let Some(oldest_id) = self.summary_order.first().cloned() {
                        self.remove_summary_entry(&oldest_id);
                        self.accounting.dropped_tokens_total += PER_ENTRY_COMPACT_TOKENS as u64;
                    } else {
                        break;
                    }
                }
            }
        }
    }
}

impl ShelleyCompactionArm for ShelleyAutoCompactionArm {
    fn name(&self) -> &'static str {
        self.arm_name
    }

    fn regime(&self) -> &'static str {
        self.regime_label
    }

    fn execution_boundary(&self) -> &'static str {
        "bounded_contract_harness"
    }

    fn default_off_opt_in_required(&self) -> bool {
        true
    }

    fn observe(&mut self, event: &ShelleyEvent, budget: ShelleyBudget) {
        self.accounting.total_compute_ops += 1;
        if let ShelleyEvent::Retract { id, .. } = event {
            if self.config.propagate_retractions_to_summaries {
                self.retracted_ids.insert(id.clone());
                self.pinned.remove(id);
                self.remove_summary_entry(id);
            }
        }
        self.recent_tail.push(event.clone());

        let pre_tokens = self.active_tokens();
        let pre_bytes = self.active_bytes();
        self.accounting.peak_context_tokens = self.accounting.peak_context_tokens.max(pre_tokens);
        self.accounting.peak_context_bytes = self.accounting.peak_context_bytes.max(pre_bytes);
        self.accounting.cumulative_prompt_tokens_sent += pre_tokens as u64;
        self.accounting.total_logical_latency_units += 1 + (pre_tokens as u64 / 32);

        if pre_tokens >= budget.auto_trigger_threshold_tokens {
            self.compact_in_place(budget);
        }

        let sum_tokens = self.summary_tokens();
        let pin_tokens = self.pinned_tokens();
        let ret_tokens = self.active_tokens();
        self.accounting.summary_tokens_peak = self.accounting.summary_tokens_peak.max(sum_tokens);
        self.accounting.summary_tokens_final = sum_tokens;
        self.accounting.pinned_invariant_tokens_final = pin_tokens;
        self.accounting.retained_tokens_final = ret_tokens;
        if ret_tokens > budget.max_context_tokens {
            self.accounting.budget_overflow_events += 1;
        }
    }

    fn retrieve(&mut self, key: &str, _budget: ShelleyBudget) -> ShelleyRetrieveOutcome {
        self.accounting.total_compute_ops += 1;
        self.accounting.total_logical_latency_units += 1;

        let mut active: BTreeMap<String, ShelleyRetrievedItem> = BTreeMap::new();

        for entry in self.pinned.values().filter(|e| e.key == key) {
            if !self.config.propagate_retractions_to_summaries
                || !self.retracted_ids.contains(&entry.assertion_id)
            {
                active.insert(
                    entry.assertion_id.clone(),
                    ShelleyRetrievedItem {
                        assertion_id: entry.assertion_id.clone(),
                        key: entry.key.clone(),
                        value: entry.value.clone(),
                        origin: ItemOrigin::PinnedInvariant,
                    },
                );
            }
        }

        for entry in self.summary_entries.values().filter(|e| e.key == key) {
            if !self.config.propagate_retractions_to_summaries
                || !self.retracted_ids.contains(&entry.assertion_id)
            {
                active.insert(
                    entry.assertion_id.clone(),
                    ShelleyRetrievedItem {
                        assertion_id: entry.assertion_id.clone(),
                        key: entry.key.clone(),
                        value: entry.value.clone(),
                        origin: ItemOrigin::CompactedSummary,
                    },
                );
            }
        }

        let mut tail_retracts = BTreeSet::new();
        let mut tail_items: BTreeMap<String, ShelleyRetrievedItem> = BTreeMap::new();
        for ev in &self.recent_tail {
            match ev {
                ShelleyEvent::Assert {
                    id, key: k, value, ..
                } if k == key => {
                    tail_items.insert(
                        id.clone(),
                        ShelleyRetrievedItem {
                            assertion_id: id.clone(),
                            key: k.clone(),
                            value: value.clone(),
                            origin: ItemOrigin::VerbatimTail,
                        },
                    );
                }
                ShelleyEvent::Retract { id, .. } => {
                    tail_retracts.insert(id.clone());
                    tail_items.remove(id);
                    if self.config.propagate_retractions_to_summaries {
                        active.remove(id);
                    }
                }
                _ => {}
            }
        }

        for (id, item) in tail_items {
            if !tail_retracts.contains(&id) {
                active.insert(id, item);
            }
        }

        ShelleyRetrieveOutcome::Delivered(active.into_values().collect())
    }

    fn accounting(&self) -> ShelleyTokenCostAccounting {
        self.accounting.clone()
    }
}

// ============================================================================
// Arm 7: Unavailable live Shelley LLM compactor (honest runtime boundary)
// ============================================================================

#[derive(Default)]
pub struct ShelleyModelCompactorUnavailableArm {
    accounting: ShelleyTokenCostAccounting,
}

impl ShelleyCompactionArm for ShelleyModelCompactorUnavailableArm {
    fn name(&self) -> &'static str {
        "shelley_model_compactor_unavailable"
    }

    fn regime(&self) -> &'static str {
        "shelley-live-llm-compactor-unavailable"
    }

    fn execution_boundary(&self) -> &'static str {
        "unavailable_external_runtime"
    }

    fn default_off_opt_in_required(&self) -> bool {
        true
    }

    fn observe(&mut self, _event: &ShelleyEvent, _budget: ShelleyBudget) {}

    fn retrieve(&mut self, _key: &str, _budget: ShelleyBudget) -> ShelleyRetrieveOutcome {
        ShelleyRetrieveOutcome::Unavailable {
            detail: "live_llm_compaction_in_place_and_sqlite_archive_runtime_unavailable_offline"
                .into(),
        }
    }

    fn accounting(&self) -> ShelleyTokenCostAccounting {
        self.accounting.clone()
    }
}

// ============================================================================
// Default-off opt-in arms & Negative Control Suite
// ============================================================================

pub fn opt_in_arms(
    config: ShelleyCompactionConfig,
) -> Result<Vec<Box<dyn ShelleyCompactionArm>>, String> {
    if !config.enabled {
        return Err(
            "shelley_auto_compaction is default-off; set ShelleyCompactionConfig.enabled = true"
                .into(),
        );
    }
    Ok(vec![
        Box::new(FullHistoryControlArm::default()),
        Box::new(SingleActionSemanticResetControlArm::default()),
        Box::new(SingleActionLossyResetControlArm::default()),
        Box::new(PeriodicThresholdControlArm::default()),
        Box::new(ShelleyAutoCompactionArm::naive_negative_control(true)?),
        Box::new(ShelleyAutoCompactionArm::retraction_aware(config)?),
        Box::new(ShelleyModelCompactorUnavailableArm::default()),
    ])
}

pub fn run_shelley_negative_controls(suite: &ShelleySuite) -> Vec<ShelleyNegativeControlResult> {
    let mut results = Vec::new();

    // NC-1: Default-off guard refuses Shelley auto-compaction unless explicitly opted in.
    let default_cfg = ShelleyCompactionConfig::default();
    let default_off_refused = !default_cfg.enabled
        && ShelleyAutoCompactionArm::retraction_aware(default_cfg).is_err()
        && opt_in_arms(default_cfg).is_err();
    results.push(ShelleyNegativeControlResult {
        id: "nc_01_default_off_guard".into(),
        description: "Default ShelleyCompactionConfig has enabled=false and rejects evaluation without explicit opt-in".into(),
        triggered_expected_failure: default_off_refused,
        detail: if default_off_refused {
            "default_config_rejected_as_expected".into()
        } else {
            "default_off_guard_failed".into()
        },
    });

    // NC-2: Naive Shelley summary carry-over leaks retracted/superseded zombie facts.
    let naive_arms: Vec<Box<dyn ShelleyCompactionArm>> = vec![
        Box::new(ShelleyAutoCompactionArm::naive_negative_control(true).expect("enabled")),
        Box::new(
            ShelleyAutoCompactionArm::retraction_aware(ShelleyCompactionConfig {
                enabled: true,
                ..ShelleyCompactionConfig::default()
            })
            .expect("enabled"),
        ),
    ];
    let nc2_report = evaluate_shelley_arms(suite, true, naive_arms, Vec::new()).ok();
    let (naive_poison, aware_poison) = match &nc2_report {
        Some(rep) => {
            let n = rep
                .arms
                .iter()
                .find(|a| a.name == "shelley_auto_compaction_naive")
                .map(|a| a.metrics.stale_summary_poisoning_count)
                .unwrap_or(0);
            let w = rep
                .arms
                .iter()
                .find(|a| a.name == "shelley_auto_compaction")
                .map(|a| a.metrics.stale_summary_poisoning_count)
                .unwrap_or(usize::MAX);
            (n, w)
        }
        None => (0, usize::MAX),
    };
    results.push(ShelleyNegativeControlResult {
        id: "nc_02_naive_summary_zombie_fact_poisoning".into(),
        description: "Naive Shelley summary carry-over without tombstone propagation leaks retracted/superseded facts".into(),
        triggered_expected_failure: naive_poison > 0 && aware_poison == 0,
        detail: format!("naive_stale_summary_poisoning={naive_poison}, aware_stale_summary_poisoning={aware_poison}"),
    });

    // NC-3: Unpinned over-compression under tight summary budget drops early long-horizon invariants.
    let mut tight_suite = suite.clone();
    tight_suite.budget.max_summary_tokens = 36;
    let unpinned_cfg = ShelleyCompactionConfig {
        enabled: true,
        pin_invariants: false,
        propagate_retractions_to_summaries: true,
        enforce_linter_bounds: true,
    };
    let pinned_cfg = ShelleyCompactionConfig {
        enabled: true,
        pin_invariants: true,
        propagate_retractions_to_summaries: true,
        enforce_linter_bounds: true,
    };
    let unpinned_rep = evaluate_shelley_arms(
        &tight_suite,
        true,
        vec![Box::new(
            ShelleyAutoCompactionArm::retraction_aware(unpinned_cfg).expect("enabled"),
        )],
        Vec::new(),
    )
    .ok();
    let pinned_rep = evaluate_shelley_arms(
        &tight_suite,
        true,
        vec![Box::new(
            ShelleyAutoCompactionArm::retraction_aware(pinned_cfg).expect("enabled"),
        )],
        Vec::new(),
    )
    .ok();
    let (unpinned_lh, unpinned_lh_tot, pinned_lh, pinned_lh_tot) =
        match (&unpinned_rep, &pinned_rep) {
            (Some(u), Some(p)) => (
                u.arms[0].metrics.long_horizon_retention.hits,
                u.arms[0].metrics.long_horizon_retention.total,
                p.arms[0].metrics.long_horizon_retention.hits,
                p.arms[0].metrics.long_horizon_retention.total,
            ),
            _ => (0, 0, 0, 0),
        };
    let nc3_pass =
        unpinned_lh_tot > 0 && unpinned_lh < unpinned_lh_tot && pinned_lh == pinned_lh_tot;
    results.push(ShelleyNegativeControlResult {
        id: "nc_03_unpinned_overcompression_drops_long_horizon_fact".into(),
        description: "Disabling pinned invariants under tight max_summary_tokens drops early long-horizon facts while pinned invariants survive".into(),
        triggered_expected_failure: nc3_pass,
        detail: format!("unpinned_long_horizon={unpinned_lh}/{unpinned_lh_tot}, pinned_long_horizon={pinned_lh}/{pinned_lh_tot}"),
    });

    // NC-4: Linter rejects oversized draft and triggers retry round; impossible linter bounds rejected.
    let mut bad_linter_suite = suite.clone();
    bad_linter_suite.budget.min_summary_tokens = bad_linter_suite.budget.max_summary_tokens + 10;
    let bad_linter_rejected = evaluate_shelley_arms(
        &bad_linter_suite,
        true,
        vec![Box::new(
            ShelleyAutoCompactionArm::retraction_aware(pinned_cfg).expect("enabled"),
        )],
        Vec::new(),
    )
    .is_err();
    let retry_rounds = nc2_report
        .as_ref()
        .and_then(|r| r.arms.iter().find(|a| a.name == "shelley_auto_compaction"))
        .map(|a| a.accounting.linter_retry_rounds)
        .unwrap_or(0);
    results.push(ShelleyNegativeControlResult {
        id: "nc_04_linter_bounds_and_retry_enforcement".into(),
        description: "Shelley linter triggers retry round on oversized draft and rejects inverted min/max bounds".into(),
        triggered_expected_failure: retry_rounds > 0 && bad_linter_rejected,
        detail: format!("linter_retry_rounds={retry_rounds}, inverted_bounds_rejected={bad_linter_rejected}"),
    });

    // NC-5: Mismatched / impossible context threshold budget rejected before evaluation.
    let mut bad_budget_suite = suite.clone();
    bad_budget_suite.budget.auto_trigger_threshold_tokens =
        bad_budget_suite.budget.max_context_tokens + 1;
    let bad_budget_rejected = evaluate_shelley_arms(
        &bad_budget_suite,
        true,
        vec![Box::new(FullHistoryControlArm::default())],
        Vec::new(),
    )
    .is_err();
    results.push(ShelleyNegativeControlResult {
        id: "nc_05_invalid_threshold_budget_rejected".into(),
        description: "Budget with auto_trigger_threshold_tokens > max_context_tokens is rejected before execution".into(),
        triggered_expected_failure: bad_budget_rejected,
        detail: format!("invalid_budget_rejected={bad_budget_rejected}"),
    });

    // NC-6: Full-history control reports explicit BudgetOverflow rather than silently truncating.
    let full_rep = evaluate_shelley_arms(
        suite,
        true,
        vec![Box::new(FullHistoryControlArm::default())],
        Vec::new(),
    )
    .ok();
    let (ov_events, ov_queries) = full_rep
        .as_ref()
        .map(|r| {
            (
                r.arms[0].accounting.budget_overflow_events,
                r.arms[0].metrics.budget_overflow_queries,
            )
        })
        .unwrap_or((0, 0));
    let long_horizon_nonempty = suite
        .checkpoints
        .iter()
        .flat_map(|cp| cp.queries.iter())
        .any(|q| q.category == ShelleyQueryCategory::LongHorizonInvariant);
    results.push(ShelleyNegativeControlResult {
        id: "nc_06_full_history_overflow_not_silent".into(),
        description: "Full-history control surfaces explicit budget_overflow_events instead of silently dropping early context".into(),
        triggered_expected_failure: long_horizon_nonempty && ov_events > 0 && ov_queries > 0,
        detail: format!("budget_overflow_events={ov_events}, budget_overflow_queries={ov_queries}"),
    });

    results
}

/// Top-level entry point requiring explicit opt-in (`config.enabled == true`).
pub fn evaluate_shelley_compaction(
    suite: &ShelleySuite,
    config: ShelleyCompactionConfig,
) -> Result<ShelleyReport, String> {
    let arms = opt_in_arms(config)?;
    let negative_controls = run_shelley_negative_controls(suite);
    evaluate_shelley_arms(suite, config.enabled, arms, negative_controls)
}

// ============================================================================
// Opt-in Interoperability Bridge to #15 (`compaction::CompactionArm`)
// ============================================================================

/// Bridges `ShelleyAutoCompactionArm` into `#15`'s `CompactionArm` trait without
/// modifying any `#15` source files or `compaction_adapters::default_arms()`.
pub struct ShelleyOnCompactionRegimeArm {
    inner: ShelleyAutoCompactionArm,
}

impl ShelleyOnCompactionRegimeArm {
    pub fn retraction_aware(config: ShelleyCompactionConfig) -> Result<Self, String> {
        Ok(Self {
            inner: ShelleyAutoCompactionArm::retraction_aware(config)?,
        })
    }

    pub fn naive_negative_control(enabled: bool) -> Result<Self, String> {
        Ok(Self {
            inner: ShelleyAutoCompactionArm::naive_negative_control(enabled)?,
        })
    }
}

fn to_shelley_budget(b: CompactionBudget) -> ShelleyBudget {
    let threshold_tokens = (b.threshold_bytes / 4).max(16);
    let max_tokens = (b.max_context_bytes / 4).max(threshold_tokens);
    ShelleyBudget {
        production_reference_threshold_tokens: 200_000,
        auto_trigger_threshold_tokens: threshold_tokens,
        max_context_tokens: max_tokens,
        max_context_bytes: b.max_context_bytes,
        min_summary_tokens: 8,
        max_summary_tokens: (max_tokens / 2).max(16),
        recent_tail_events: 2,
        max_active_records: b.max_active_records,
        max_total_compute_ops: b.max_total_compute_ops,
    }
}

fn to_shelley_event(ev: &CompactionEvent) -> ShelleyEvent {
    match ev {
        CompactionEvent::Assert {
            id,
            key,
            value,
            payload_bytes,
        } => ShelleyEvent::Assert {
            id: id.clone(),
            key: key.clone(),
            value: value.clone(),
            pinned: key == "favorite_color",
            tokens: (*payload_bytes / 4).max(1),
            payload_bytes: *payload_bytes,
        },
        CompactionEvent::Retract { id } => ShelleyEvent::Retract {
            id: id.clone(),
            tokens: 8,
            payload_bytes: 32,
        },
        CompactionEvent::NoiseAction {
            id,
            summary,
            payload_bytes,
        } => ShelleyEvent::ToolOutput {
            id: id.clone(),
            tool_name: "action_trace".into(),
            summary_hint: summary.clone(),
            tokens: (*payload_bytes / 4).max(1),
            payload_bytes: *payload_bytes,
        },
    }
}

impl CompactionArm for ShelleyOnCompactionRegimeArm {
    fn name(&self) -> &'static str {
        self.inner.name()
    }

    fn regime(&self) -> &'static str {
        self.inner.regime()
    }

    fn observe(&mut self, event: &CompactionEvent, budget: CompactionBudget) {
        self.inner
            .observe(&to_shelley_event(event), to_shelley_budget(budget));
    }

    fn retrieve(&mut self, key: &str, budget: CompactionBudget) -> CompactionRetrieveOutcome {
        match self.inner.retrieve(key, to_shelley_budget(budget)) {
            ShelleyRetrieveOutcome::Delivered(items) => CompactionRetrieveOutcome::Delivered(
                items
                    .into_iter()
                    .map(|i| CompactedItem {
                        assertion_id: i.assertion_id,
                        key: i.key,
                        value: i.value,
                    })
                    .collect(),
            ),
            ShelleyRetrieveOutcome::BudgetOverflow { detail } => {
                CompactionRetrieveOutcome::BudgetOverflow { detail }
            }
            ShelleyRetrieveOutcome::Unavailable { detail } => {
                CompactionRetrieveOutcome::Unavailable { detail }
            }
        }
    }

    fn stats(&self) -> CompactionOverheadStats {
        let a = self.inner.accounting();
        CompactionOverheadStats {
            peak_context_bytes: a.peak_context_bytes,
            total_compaction_runs: a.compaction_trigger_count,
            compaction_overhead_ops: a.compaction_overhead_ops,
            total_compute_ops: a.total_compute_ops,
            budget_overflow_events: a.budget_overflow_events,
        }
    }
}

/// Returns `#15`'s default 5 arms when `config.enabled == false` (default-off),
/// and appends `shelley_auto_compaction_naive` + `shelley_auto_compaction` when `true`.
pub fn compaction_arms_with_shelley_opt_in(
    config: ShelleyCompactionConfig,
) -> Vec<Box<dyn CompactionArm>> {
    let mut arms = compaction_adapters::default_arms();
    if config.enabled {
        if let Ok(naive) = ShelleyOnCompactionRegimeArm::naive_negative_control(true) {
            arms.push(Box::new(naive));
        }
        if let Ok(aware) = ShelleyOnCompactionRegimeArm::retraction_aware(config) {
            arms.push(Box::new(aware));
        }
    }
    arms
}
