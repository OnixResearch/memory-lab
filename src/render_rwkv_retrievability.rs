//! Deterministic JSON and Markdown renderer for OnixResearch/memory-lab#22
//! (RWKV-style retrievability/decay predictor vs recency/LFU/FSRS baselines,
//! default-off). Strictly imperative CLI shell only.

use std::fmt::Write as FmtWrite;

use memory_lab::rwkv_retrievability::{
    RetentionBudget, RwkvEvent, RwkvReport, RwkvSuite, RWKV_RETRIEVABILITY_INPUTS_SCHEMA,
};
use memory_lab::{Answer, Count};

use crate::json_codec::quoted;

fn count_json(count: &Count) -> String {
    format!("{{\"hits\":{},\"total\":{}}}", count.hits, count.total)
}

fn fraction(count: &Count) -> String {
    if count.total == 0 {
        "n/a".into()
    } else {
        format!("{}/{}", count.hits, count.total)
    }
}

fn str_array(items: &[String]) -> String {
    let encoded: Vec<_> = items.iter().map(|s| quoted(s)).collect();
    format!("[{}]", encoded.join(","))
}

fn answer_json(ans: &Answer) -> String {
    match ans {
        Answer::Unknown => "{\"status\":\"unknown\",\"values\":[]}".into(),
        Answer::Value(v) => format!("{{\"status\":\"value\",\"values\":[{}]}}", quoted(v)),
        Answer::Conflict(vals) => {
            format!("{{\"status\":\"conflict\",\"values\":{}}}", str_array(vals))
        }
    }
}

fn opt_f64_json(opt: Option<f64>, decimals: usize) -> String {
    match opt {
        Some(v) if v.is_finite() => {
            let clean = if v == 0.0 { 0.0 } else { v };
            format!("{clean:.decimals$}")
        }
        _ => "null".into(),
    }
}

fn opt_u64_json(opt: Option<u64>) -> String {
    match opt {
        Some(v) => v.to_string(),
        None => "null".into(),
    }
}

fn opt_f64_md(opt: Option<f64>, decimals: usize) -> String {
    match opt {
        Some(v) if v.is_finite() => {
            let clean = if v == 0.0 { 0.0 } else { v };
            format!("{clean:.decimals$}")
        }
        _ => "n/a".into(),
    }
}

fn opt_u64_md(opt: Option<u64>) -> String {
    match opt {
        Some(v) => v.to_string(),
        None => "n/a".into(),
    }
}

fn budget_json(b: &RetentionBudget) -> String {
    format!(
        "{{\"max_retained_items\":{},\"max_retained_bytes\":{},\"compaction_horizon_ticks\":{},\"max_compute_ops_per_decision\":{},\"max_total_compute_ops\":{},\"ece_bins\":{}}}",
        b.max_retained_items,
        b.max_retained_bytes,
        b.compaction_horizon_ticks,
        b.max_compute_ops_per_decision,
        b.max_total_compute_ops,
        b.ece_bins
    )
}

pub fn rwkv_retrievability_inputs_json(suite: &RwkvSuite) -> String {
    let cps: Vec<_> = suite
        .checkpoints
        .iter()
        .map(|cp| {
            let evs: Vec<_> = cp
                .events
                .iter()
                .map(|ev| match ev {
                    RwkvEvent::Assert {
                        tick,
                        id,
                        key,
                        value,
                        payload_bytes,
                    } => format!(
                        "{{\"op\":\"assert\",\"tick\":{},\"id\":{},\"key\":{},\"value\":{},\"payload_bytes\":{}}}",
                        tick,
                        quoted(id),
                        quoted(key),
                        quoted(value),
                        payload_bytes
                    ),
                    RwkvEvent::Review { tick, id, outcome } => format!(
                        "{{\"op\":\"review\",\"tick\":{},\"id\":{},\"outcome\":{}}}",
                        tick,
                        quoted(id),
                        quoted(outcome.as_str())
                    ),
                    RwkvEvent::Retract { tick, id } => format!(
                        "{{\"op\":\"retract\",\"tick\":{},\"id\":{}}}",
                        tick,
                        quoted(id)
                    ),
                    RwkvEvent::Compact { tick } => format!("{{\"op\":\"compact\",\"tick\":{}}}", tick),
                })
                .collect();
            let probes: Vec<_> = cp
                .probes
                .iter()
                .map(|p| {
                    format!(
                        "{{\"tick\":{},\"assertion_id\":{},\"category\":{},\"target_recalled\":{}}}",
                        p.tick,
                        quoted(&p.assertion_id),
                        quoted(p.category.as_str()),
                        p.target_recalled
                    )
                })
                .collect();
            let qs: Vec<_> = cp
                .queries
                .iter()
                .map(|q| {
                    format!(
                        "{{\"tick\":{},\"key\":{},\"category\":{}}}",
                        q.tick,
                        quoted(&q.key),
                        quoted(q.category.as_str())
                    )
                })
                .collect();
            format!(
                "{{\"id\":{},\"events\":[{}],\"probes\":[{}],\"queries\":[{}]}}",
                quoted(&cp.id),
                evs.join(","),
                probes.join(","),
                qs.join(",")
            )
        })
        .collect();
    format!(
        "{{\"schema\":{},\"suite_id\":{},\"seed\":{},\"training_seed\":{},\"training_split_digest_sha256\":{},\"default_off_harness\":{},\"budget\":{},\"checkpoints\":[{}]}}\n",
        quoted(RWKV_RETRIEVABILITY_INPUTS_SCHEMA),
        quoted(&suite.id),
        suite.seed,
        suite.training_seed,
        quoted(&suite.training_split_digest_sha256),
        suite.default_off_harness,
        budget_json(&suite.budget),
        cps.join(",\n")
    )
}

pub fn rwkv_retrievability_report_json(report: &RwkvReport) -> String {
    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|a| {
            let probe_obs: Vec<_> = a
                .probe_observations
                .iter()
                .map(|o| {
                    format!(
                        "{{\"checkpoint_id\":{},\"tick\":{},\"assertion_id\":{},\"category\":{},\"target_recalled\":{},\"predicted_retrievability\":{},\"status\":{}}}",
                        quoted(&o.checkpoint_id),
                        o.tick,
                        quoted(&o.assertion_id),
                        quoted(o.category.as_str()),
                        o.target_recalled,
                        opt_f64_json(o.predicted_retrievability, 6),
                        quoted(&o.status)
                    )
                })
                .collect();
            let recall_obs: Vec<_> = a
                .recall_observations
                .iter()
                .map(|o| {
                    let obs_ans = match &o.observed_answer {
                        Some(ans) => answer_json(ans),
                        None => "null".into(),
                    };
                    format!(
                        "{{\"checkpoint_id\":{},\"tick\":{},\"key\":{},\"category\":{},\"expected\":{},\"observed_status\":{},\"observed_answer\":{},\"delivered_ids\":{},\"retrieval_covered\":{},\"retraction_resurrected\":{},\"correct\":{}}}",
                        quoted(&o.checkpoint_id),
                        o.tick,
                        quoted(&o.key),
                        quoted(o.category.as_str()),
                        answer_json(&o.expected),
                        quoted(&o.observed_status),
                        obs_ans,
                        str_array(&o.delivered_ids),
                        o.retrieval_covered,
                        o.retraction_resurrected,
                        o.correct
                    )
                })
                .collect();

            format!(
                "{{\"name\":{},\"regime\":{},\"execution_boundary\":{},\"default_off_opt_in_required\":{},\"calibration\":{{\"probe_count\":{},\"brier_score\":{},\"brier_bps\":{},\"log_loss\":{},\"log_loss_milli\":{},\"ece\":{},\"ece_bps\":{},\"mean_predicted\":{},\"empirical_rate\":{}}},\"recall\":{{\"overall_accuracy\":{},\"spaced_long_horizon_retention\":{},\"bursty_transient_accuracy\":{},\"multi_lapse_fragile_accuracy\":{},\"correction_accuracy\":{},\"retraction_fidelity\":{},\"conflict_preservation\":{},\"missing_facts_accuracy\":{},\"retrieval_coverage\":{},\"reader_accuracy_given_coverage\":{},\"retraction_resurrection_count\":{},\"answered_queries\":{},\"budget_overflow_queries\":{},\"unavailable_queries\":{}}},\"accounting\":{{\"per_item_state_bytes\":{},\"peak_state_bytes\":{},\"peak_retained_items\":{},\"peak_retained_bytes\":{},\"total_observe_ops\":{},\"total_eviction_decisions\":{},\"total_eviction_ops\":{},\"eviction_ops_per_decision_milli\":{},\"evictions_performed\":{},\"total_predict_ops\":{},\"total_retrieve_ops\":{},\"total_compute_ops\":{},\"budget_overflow_events\":{},\"retraction_tombstones_applied\":{}}},\"probe_observations\":[{}],\"recall_observations\":[{}]}}",
                quoted(&a.name),
                quoted(&a.regime),
                quoted(&a.execution_boundary),
                a.default_off_opt_in_required,
                a.calibration.probe_count,
                opt_f64_json(a.calibration.brier_score, 6),
                opt_u64_json(a.calibration.brier_bps),
                opt_f64_json(a.calibration.log_loss, 6),
                opt_u64_json(a.calibration.log_loss_milli),
                opt_f64_json(a.calibration.ece, 6),
                opt_u64_json(a.calibration.ece_bps),
                opt_f64_json(a.calibration.mean_predicted, 6),
                opt_f64_json(a.calibration.empirical_rate, 6),
                count_json(&a.recall.overall_accuracy),
                count_json(&a.recall.spaced_long_horizon_retention),
                count_json(&a.recall.bursty_transient_accuracy),
                count_json(&a.recall.multi_lapse_fragile_accuracy),
                count_json(&a.recall.correction_accuracy),
                count_json(&a.recall.retraction_fidelity),
                count_json(&a.recall.conflict_preservation),
                count_json(&a.recall.missing_facts_accuracy),
                count_json(&a.recall.retrieval_coverage),
                count_json(&a.recall.reader_accuracy_given_coverage),
                a.recall.retraction_resurrection_count,
                a.recall.answered_queries,
                a.recall.budget_overflow_queries,
                a.recall.unavailable_queries,
                a.accounting.per_item_state_bytes,
                a.accounting.peak_state_bytes,
                a.accounting.peak_retained_items,
                a.accounting.peak_retained_bytes,
                a.accounting.total_observe_ops,
                a.accounting.total_eviction_decisions,
                a.accounting.total_eviction_ops,
                a.accounting.eviction_ops_per_decision_milli,
                a.accounting.evictions_performed,
                a.accounting.total_predict_ops,
                a.accounting.total_retrieve_ops,
                a.accounting.total_compute_ops,
                a.accounting.budget_overflow_events,
                a.accounting.retraction_tombstones_applied,
                probe_obs.join(",\n"),
                recall_obs.join(",\n")
            )
        })
        .collect();

    let ncs: Vec<_> = report
        .negative_controls
        .iter()
        .map(|nc| {
            format!(
                "{{\"id\":{},\"description\":{},\"triggered_expected_failure\":{},\"detail\":{}}}",
                quoted(&nc.id),
                quoted(&nc.description),
                nc.triggered_expected_failure,
                quoted(&nc.detail)
            )
        })
        .collect();

    format!(
        "{{\"schema\":{},\"suite_id\":{},\"suite_digest_sha256\":{},\"package_version\":{},\"seed\":{},\"training_seed\":{},\"training_split_digest_sha256\":{},\"default_off_harness\":{},\"opt_in_enabled\":{},\"physical_telemetry_status\":{},\"matched_budgets_verified\":{},\"budget\":{},\"checkpoint_count\":{},\"arms\":[{}],\"negative_controls\":[{}]}}\n",
        quoted(&report.schema),
        quoted(&report.suite_id),
        quoted(&report.suite_digest_sha256),
        quoted(env!("CARGO_PKG_VERSION")),
        report.seed,
        report.training_seed,
        quoted(&report.training_split_digest_sha256),
        report.default_off_harness,
        report.opt_in_enabled,
        quoted(&report.physical_telemetry_status),
        report.matched_budgets_verified,
        budget_json(&report.budget),
        report.checkpoint_count,
        arms.join(",\n"),
        ncs.join(",\n")
    )
}

pub fn rwkv_retrievability_summary_markdown(report: &RwkvReport) -> String {
    let mut text = format!(
        "# Memory Lab RWKV Retrievability & Decay Comparison Report (Issue #22)\n\n- Suite: `{}` (`seed={}`, disjoint `training_seed={}`)\n- Suite SHA-256: `{}`\n- Training Split SHA-256: `{}`\n- Boundary flags: `default_off_harness={}`, `opt_in_enabled={}`, `physical_telemetry_status={}`, `matched_budgets_verified={}`\n- Matched Retention Budget: max {} items / {} B | lookahead {} ticks | max {} ops/decision | {} ECE bins | {} checkpoints\n\n## Retrievability Calibration (Non-Markovian / Bursty / Multi-Lapse Probes)\n\n| Arm | Boundary | Probes | Brier (bps) | LogLoss (milli) | ECE (bps) | Mean Pred | Empirical |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.seed,
        report.training_seed,
        report.suite_digest_sha256,
        report.training_split_digest_sha256,
        report.default_off_harness,
        report.opt_in_enabled,
        report.physical_telemetry_status,
        report.matched_budgets_verified,
        report.budget.max_retained_items,
        report.budget.max_retained_bytes,
        report.budget.compaction_horizon_ticks,
        report.budget.max_compute_ops_per_decision,
        report.budget.ece_bins,
        report.checkpoint_count
    );

    for a in &report.arms {
        writeln!(
            text,
            "| {} | {} | {} | {} ({}) | {} ({}) | {} ({}) | {} | {} |",
            a.name,
            a.execution_boundary,
            a.calibration.probe_count,
            opt_f64_md(a.calibration.brier_score, 4),
            opt_u64_md(a.calibration.brier_bps),
            opt_f64_md(a.calibration.log_loss, 4),
            opt_u64_md(a.calibration.log_loss_milli),
            opt_f64_md(a.calibration.ece, 4),
            opt_u64_md(a.calibration.ece_bps),
            opt_f64_md(a.calibration.mean_predicted, 4),
            opt_f64_md(a.calibration.empirical_rate, 4)
        )
        .expect("String write");
    }

    text.push_str("\n## Retained-Memory Recall & Retraction Safety Under Matched Budget\n\n| Arm | Overall | Spaced Long-Horizon | Corrected | Retracted | Resurrected | Conflict | Missing | RetCov | Unavail / Overflow |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n");
    for a in &report.arms {
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} / {} |",
            a.name,
            fraction(&a.recall.overall_accuracy),
            fraction(&a.recall.spaced_long_horizon_retention),
            fraction(&a.recall.correction_accuracy),
            fraction(&a.recall.retraction_fidelity),
            a.recall.retraction_resurrection_count,
            fraction(&a.recall.conflict_preservation),
            fraction(&a.recall.missing_facts_accuracy),
            fraction(&a.recall.retrieval_coverage),
            a.recall.unavailable_queries,
            a.recall.budget_overflow_queries
        )
        .expect("String write");
    }

    text.push_str("\n## Observed Compute & Per-Item State Accounting (Deterministic Logical Units)\n\n| Arm | State B/item | Peak State B | Peak Items / B | Evictions | Evict Decisions | Evict Ops/Dec (milli) | Total Ops | Tombstones |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- |\n");
    for a in &report.arms {
        writeln!(
            text,
            "| {} | {} | {} | {} / {} | {} | {} | {} | {} | {} |",
            a.name,
            a.accounting.per_item_state_bytes,
            a.accounting.peak_state_bytes,
            a.accounting.peak_retained_items,
            a.accounting.peak_retained_bytes,
            a.accounting.evictions_performed,
            a.accounting.total_eviction_decisions,
            a.accounting.eviction_ops_per_decision_milli,
            a.accounting.total_compute_ops,
            a.accounting.retraction_tombstones_applied
        )
        .expect("String write");
    }

    text.push_str("\n## Negative Controls\n\n| Control | Expected Failure Triggered | Detail |\n| --- | --- | --- |\n");
    for nc in &report.negative_controls {
        writeln!(
            text,
            "| {} | {} | {} |",
            nc.id, nc.triggered_expected_failure, nc.detail
        )
        .expect("String write");
    }

    text.push_str("\nBounded deterministic contract harness; external Anki RWKV checkpoint (`PantsuThief` X post 2026-11-19, non-gating related work) and physical telemetry remain explicitly `unavailable` offline.\n");
    text
}
