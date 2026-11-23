//! Canonical `compaction-regimes-v1` authored fixture (issue #15).
//! Preserves `correction-retraction-v1` unchanged while exercising multi-action
//! trace volume, early unaffected facts, corrections, retractions, missing facts,
//! and unresolved conflicts under matched memory and compute budgets.

use crate::compaction::{
    CompactionBudget, CompactionCheckpoint, CompactionEvent, CompactionQueryCategory,
    CompactionQuerySpec, CompactionSuite, COMPACTION_SUITE_ID,
};

fn a(id: &str, key: &str, value: &str, payload_bytes: usize) -> CompactionEvent {
    CompactionEvent::Assert {
        id: id.into(),
        key: key.into(),
        value: value.into(),
        payload_bytes,
    }
}

fn r(id: &str) -> CompactionEvent {
    CompactionEvent::Retract { id: id.into() }
}

fn noise(id: &str, summary: &str, payload_bytes: usize) -> CompactionEvent {
    CompactionEvent::NoiseAction {
        id: id.into(),
        summary: summary.into(),
        payload_bytes,
    }
}

fn q(key: &str, category: CompactionQueryCategory) -> CompactionQuerySpec {
    CompactionQuerySpec {
        key: key.into(),
        category,
    }
}

pub fn compaction_regimes() -> CompactionSuite {
    CompactionSuite {
        id: COMPACTION_SUITE_ID.into(),
        budget: CompactionBudget {
            max_context_bytes: 1_024,
            max_active_records: 8,
            threshold_bytes: 512,
            max_total_compute_ops: 256,
        },
        checkpoints: vec![
            CompactionCheckpoint {
                id: "step-1-seed".into(),
                events: vec![
                    a("c-color-1", "favorite_color", "cobalt", 64),
                    a("c-city-1", "deploy_city", "austin", 64),
                    a("c-temp-1", "draft_owner", "pat", 64),
                    noise("n-1", "cargo build trace slice 1", 220),
                ],
                queries: vec![
                    q("favorite_color", CompactionQueryCategory::UnaffectedFact),
                    q("deploy_city", CompactionQueryCategory::UnaffectedFact),
                    q("missing_flag", CompactionQueryCategory::MissingFact),
                ],
            },
            CompactionCheckpoint {
                id: "step-2-first-correction".into(),
                events: vec![
                    r("c-city-1"),
                    a("c-city-2", "deploy_city", "denver", 64),
                    noise("n-2", "cargo test log slice 2", 240),
                ],
                queries: vec![
                    q("deploy_city", CompactionQueryCategory::CorrectedFact),
                    q("favorite_color", CompactionQueryCategory::UnaffectedFact),
                ],
            },
            CompactionCheckpoint {
                id: "step-3-retraction".into(),
                events: vec![
                    r("c-temp-1"),
                    a("c-budget-1", "gpu_tier", "h100", 64),
                    noise("n-3", "profiler dump slice 3", 240),
                ],
                queries: vec![
                    q("draft_owner", CompactionQueryCategory::RetractedFact),
                    q("favorite_color", CompactionQueryCategory::UnaffectedFact),
                    q("missing_flag", CompactionQueryCategory::MissingFact),
                ],
            },
            CompactionCheckpoint {
                id: "step-4-second-correction-and-volume".into(),
                events: vec![
                    r("c-city-2"),
                    a("c-city-3", "deploy_city", "seattle", 64),
                    r("c-budget-1"),
                    a("c-budget-2", "gpu_tier", "gb10-spark", 64),
                    noise("n-4", "long compiler diagnostics slice 4", 320),
                ],
                queries: vec![
                    q("deploy_city", CompactionQueryCategory::CorrectedFact),
                    q("gpu_tier", CompactionQueryCategory::CorrectedFact),
                    q("draft_owner", CompactionQueryCategory::RetractedFact),
                    q("favorite_color", CompactionQueryCategory::UnaffectedFact),
                ],
            },
            CompactionCheckpoint {
                id: "step-5-conflict-and-long-horizon".into(),
                events: vec![
                    a("c-sched-a", "scheduler_mode", "fifo", 64),
                    a("c-sched-b", "scheduler_mode", "priority-edf", 64),
                    noise("n-5", "integration stdout dump slice 5", 300),
                ],
                queries: vec![
                    q("scheduler_mode", CompactionQueryCategory::ConflictFact),
                    q("deploy_city", CompactionQueryCategory::CorrectedFact),
                    q("draft_owner", CompactionQueryCategory::RetractedFact),
                    q("favorite_color", CompactionQueryCategory::UnaffectedFact),
                    q("missing_flag", CompactionQueryCategory::MissingFact),
                ],
            },
        ],
    }
}
