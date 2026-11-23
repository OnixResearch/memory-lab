//! Four evaluation arms for issue #18:
//! - Arm A1 (`direct-write-overwrite`): working writers immediately overwrite the store
//! - Arm A2 (`direct-write-append`): working writers immediately append to the store
//! - Arm B (`flag-and-curator`): working writers emit flags only; background curator reconciles on cadence
//! - Control (`unavailable-model-curator`): explicit unavailable optional model curator

use std::collections::{BTreeMap, BTreeSet};

use crate::curator::{
    CuratorAnswer, CuratorArm, CuratorArmStats, CuratorQueryOutcome, RawSourceOp, RawSourceRecord,
    WriterObservation, WriterProposalOp,
};

/// Arm A1: working writers immediately overwrite canonical keys in place.
/// Zero curator latency, but silently overwrites multi-writer disagreements into
/// false consensus (last writer wins!).
#[derive(Default)]
pub struct DirectWriteOverwriteArm {
    store: BTreeMap<String, String>,
    stats: CuratorArmStats,
}

impl CuratorArm for DirectWriteOverwriteArm {
    fn name(&self) -> &'static str {
        "direct-write-overwrite"
    }

    fn architecture_arm(&self) -> &'static str {
        "arm-a-working-writer-overwrite"
    }

    fn ingest_initial_seed(&mut self, record: &RawSourceRecord) {
        if let RawSourceOp::Assert { key, value, .. } = &record.op {
            self.store.insert(key.clone(), value.clone());
        }
    }

    fn observe_writer(&mut self, _checkpoint_idx: usize, obs: &WriterObservation) {
        self.stats.writer_ops_cost += 1;
        match &obs.proposal {
            WriterProposalOp::Assert { key, value } => {
                // Last writer silently overwrites any competing writer claim!
                self.store.insert(key.clone(), value.clone());
            }
            WriterProposalOp::Retract { key, .. } => {
                self.store.remove(key);
            }
        }
    }

    fn run_curator_tick(
        &mut self,
        _checkpoint_idx: usize,
        _raw_sources_up_to_now: &[RawSourceRecord],
    ) {
        // Direct-write arm has no separate curator.
    }

    fn query(&self, key: &str) -> CuratorQueryOutcome {
        match self.store.get(key) {
            Some(v) => CuratorQueryOutcome::Answered(CuratorAnswer::SettledValue(v.clone())),
            None => CuratorQueryOutcome::Answered(CuratorAnswer::Unknown),
        }
    }

    fn store_contradiction_count(&self) -> usize {
        // Overwrite hides contradictions rather than storing multiple values.
        0
    }

    fn stats(&self) -> CuratorArmStats {
        self.stats.clone()
    }
}

/// Arm A2: working writers immediately append to the store without reconciling
/// previous values or competing writers, accumulating store contradictions.
#[derive(Default)]
pub struct DirectWriteAppendArm {
    store: BTreeMap<String, BTreeSet<String>>,
    stats: CuratorArmStats,
}

impl CuratorArm for DirectWriteAppendArm {
    fn name(&self) -> &'static str {
        "direct-write-append"
    }

    fn architecture_arm(&self) -> &'static str {
        "arm-a-working-writer-append"
    }

    fn ingest_initial_seed(&mut self, record: &RawSourceRecord) {
        if let RawSourceOp::Assert { key, value, .. } = &record.op {
            self.store
                .entry(key.clone())
                .or_default()
                .insert(value.clone());
        }
    }

    fn observe_writer(&mut self, _checkpoint_idx: usize, obs: &WriterObservation) {
        self.stats.writer_ops_cost += 1;
        match &obs.proposal {
            WriterProposalOp::Assert { key, value } => {
                // Appends alongside old/competing assertions without removing stale values!
                self.store
                    .entry(key.clone())
                    .or_default()
                    .insert(value.clone());
            }
            WriterProposalOp::Retract { key, .. } => {
                self.store.remove(key);
            }
        }
    }

    fn run_curator_tick(
        &mut self,
        _checkpoint_idx: usize,
        _raw_sources_up_to_now: &[RawSourceRecord],
    ) {
        // Direct-write arm has no separate curator.
    }

    fn query(&self, key: &str) -> CuratorQueryOutcome {
        match self.store.get(key) {
            None => CuratorQueryOutcome::Answered(CuratorAnswer::Unknown),
            Some(vals) if vals.is_empty() => CuratorQueryOutcome::Answered(CuratorAnswer::Unknown),
            Some(vals) if vals.len() == 1 => CuratorQueryOutcome::Answered(
                CuratorAnswer::SettledValue(vals.iter().next().unwrap().clone()),
            ),
            Some(vals) => CuratorQueryOutcome::Answered(CuratorAnswer::ExplicitConflict {
                values: vals.iter().cloned().collect(),
                flagged: false,
            }),
        }
    }

    fn store_contradiction_count(&self) -> usize {
        self.store.values().filter(|vals| vals.len() >= 2).count()
    }

    fn stats(&self) -> CuratorArmStats {
        self.stats.clone()
    }
}

#[derive(Clone)]
struct PendingFlag {
    emitted_at_cp: usize,
    obs: WriterObservation,
}

/// Arm B: working writers ONLY emit flags/proposals and NEVER mutate the store.
/// A separate curator process runs on declared cadence checkpoints with access
/// to pending flags, traces, and raw sources, applying verified corrections and
/// retractions while surfacing unverified multi-writer disputes as explicit
/// flagged conflicts (suppressing false consensus).
#[derive(Default)]
pub struct FlagAndCuratorArm {
    canonical_store: BTreeMap<String, String>,
    explicit_conflicts: BTreeMap<String, Vec<String>>,
    pending_flags: Vec<PendingFlag>,
    stats: CuratorArmStats,
}

impl CuratorArm for FlagAndCuratorArm {
    fn name(&self) -> &'static str {
        "flag-and-curator"
    }

    fn architecture_arm(&self) -> &'static str {
        "arm-b-flag-and-background-curator"
    }

    fn ingest_initial_seed(&mut self, record: &RawSourceRecord) {
        if let RawSourceOp::Assert { key, value, .. } = &record.op {
            self.canonical_store.insert(key.clone(), value.clone());
        }
    }

    fn observe_writer(&mut self, checkpoint_idx: usize, obs: &WriterObservation) {
        // Working writers only emit flags — canonical store is NEVER mutated here!
        self.stats.writer_ops_cost += 1;
        self.stats.flags_emitted += 1;
        self.pending_flags.push(PendingFlag {
            emitted_at_cp: checkpoint_idx,
            obs: obs.clone(),
        });
    }

    fn run_curator_tick(
        &mut self,
        checkpoint_idx: usize,
        raw_sources_up_to_now: &[RawSourceRecord],
    ) {
        self.stats.curator_runs += 1;
        if self.pending_flags.is_empty() {
            return;
        }

        // Recompute authoritative active raw-source state per key.
        let mut active_raw_by_id: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
        for rec in raw_sources_up_to_now {
            match &rec.op {
                RawSourceOp::Assert { id, key, value } => {
                    active_raw_by_id.insert(id.as_str(), (key.as_str(), value.as_str()));
                }
                RawSourceOp::Retract { target_id } => {
                    active_raw_by_id.remove(target_id.as_str());
                }
            }
        }
        let mut raw_by_key: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for (k, v) in active_raw_by_id.values() {
            raw_by_key.entry(*k).or_default().insert(*v);
        }

        // Group pending flags by key.
        let mut flags_by_key: BTreeMap<String, Vec<PendingFlag>> = BTreeMap::new();
        for pf in self.pending_flags.drain(..) {
            let key = match &pf.obs.proposal {
                WriterProposalOp::Assert { key, .. } | WriterProposalOp::Retract { key, .. } => {
                    key.clone()
                }
            };
            flags_by_key.entry(key).or_default().push(pf);
        }

        for (key, flags) in flags_by_key {
            self.stats.curator_ops_cost += (flags.len() as u64) + 2;
            for pf in &flags {
                self.stats.flags_resolved += 1;
                self.stats.total_resolution_latency_checkpoints +=
                    checkpoint_idx.saturating_sub(pf.emitted_at_cp) as u64;
            }

            if let Some(raw_vals) = raw_by_key.get(key.as_str()) {
                if raw_vals.len() == 1 {
                    let verified = (*raw_vals.iter().next().unwrap()).to_string();
                    self.explicit_conflicts.remove(&key);
                    self.canonical_store.insert(key, verified);
                } else {
                    self.canonical_store.remove(&key);
                    self.explicit_conflicts
                        .insert(key, raw_vals.iter().map(|v| (*v).to_string()).collect());
                }
            } else {
                // No active raw source supports this key. Check whether it is a verified
                // retraction or an unverified multi-writer disagreement!
                let any_retract = flags
                    .iter()
                    .any(|f| matches!(f.obs.proposal, WriterProposalOp::Retract { .. }));
                let mut proposed_vals: BTreeSet<String> = BTreeSet::new();
                let mut writers: BTreeSet<&str> = BTreeSet::new();
                for f in &flags {
                    if let WriterProposalOp::Assert { value, .. } = &f.obs.proposal {
                        proposed_vals.insert(value.clone());
                        writers.insert(f.obs.writer_id.as_str());
                    }
                }
                if any_retract && proposed_vals.is_empty() {
                    self.canonical_store.remove(&key);
                    self.explicit_conflicts.remove(&key);
                } else if writers.len() >= 2 && proposed_vals.len() >= 2 {
                    self.canonical_store.remove(&key);
                    self.explicit_conflicts
                        .insert(key, proposed_vals.into_iter().collect());
                }
            }
        }
    }

    fn query(&self, key: &str) -> CuratorQueryOutcome {
        let pending_for_key: Vec<String> = self
            .pending_flags
            .iter()
            .filter(|pf| match &pf.obs.proposal {
                WriterProposalOp::Assert { key: k, .. }
                | WriterProposalOp::Retract { key: k, .. } => k == key,
            })
            .map(|pf| pf.obs.flag_id.clone())
            .collect();

        if !pending_for_key.is_empty() {
            return CuratorQueryOutcome::Answered(CuratorAnswer::PendingFlagged {
                prior_value: self.canonical_store.get(key).cloned(),
                flag_ids: pending_for_key,
            });
        }
        if let Some(vals) = self.explicit_conflicts.get(key) {
            return CuratorQueryOutcome::Answered(CuratorAnswer::ExplicitConflict {
                values: vals.clone(),
                flagged: true,
            });
        }
        match self.canonical_store.get(key) {
            Some(v) => CuratorQueryOutcome::Answered(CuratorAnswer::SettledValue(v.clone())),
            None => CuratorQueryOutcome::Answered(CuratorAnswer::Unknown),
        }
    }

    fn store_contradiction_count(&self) -> usize {
        // Canonical store holds only reconciled singletons; unresolved disputes live
        // in explicit flagged conflicts rather than silent store contradictions.
        0
    }

    fn stats(&self) -> CuratorArmStats {
        self.stats.clone()
    }
}

/// Optional model-backed curator arm: explicitly reports Unavailable without
/// requiring any LangSmith, Notion, Slack, or paid model account.
#[derive(Default)]
pub struct UnavailableModelCuratorArm {
    stats: CuratorArmStats,
}

impl CuratorArm for UnavailableModelCuratorArm {
    fn name(&self) -> &'static str {
        "unavailable-model-curator"
    }

    fn architecture_arm(&self) -> &'static str {
        "optional-model-curator-unavailable"
    }

    fn ingest_initial_seed(&mut self, _record: &RawSourceRecord) {}
    fn observe_writer(&mut self, _checkpoint_idx: usize, _obs: &WriterObservation) {}
    fn run_curator_tick(
        &mut self,
        _checkpoint_idx: usize,
        _raw_sources_up_to_now: &[RawSourceRecord],
    ) {
    }

    fn query(&self, _key: &str) -> CuratorQueryOutcome {
        CuratorQueryOutcome::Unavailable {
            detail: "optional_model_curator_not_configured".into(),
        }
    }

    fn store_contradiction_count(&self) -> usize {
        0
    }

    fn stats(&self) -> CuratorArmStats {
        self.stats.clone()
    }
}

pub fn default_arms() -> Vec<Box<dyn CuratorArm>> {
    vec![
        Box::new(DirectWriteOverwriteArm::default()),
        Box::new(DirectWriteAppendArm::default()),
        Box::new(FlagAndCuratorArm::default()),
        Box::new(UnavailableModelCuratorArm::default()),
    ]
}
