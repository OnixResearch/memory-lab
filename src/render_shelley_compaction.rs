//! Deterministic JSON and Markdown renderer for OnixResearch/memory-lab#21
//! (Shelley-style automatic compaction comparison, default-off).
//! Strictly imperative CLI shell only.

use std::fmt::Write as FmtWrite;

use memory_lab::shelley_compaction::{
    ShelleyBudget, ShelleyEvent, ShelleyReport, ShelleySuite, SHELLEY_COMPACTION_INPUTS_SCHEMA,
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

fn budget_json(b: &ShelleyBudget) -> String {
    format!(
        "{{\"production_reference_threshold_tokens\":{},\"auto_trigger_threshold_tokens\":{},\"max_context_tokens\":{},\"max_context_bytes\":{},\"min_summary_tokens\":{},\"max_summary_tokens\":{},\"recent_tail_events\":{},\"max_active_records\":{},\"max_total_compute_ops\":{}}}",
        b.production_reference_threshold_tokens,
        b.auto_trigger_threshold_tokens,
        b.max_context_tokens,
        b.max_context_bytes,
        b.min_summary_tokens,
        b.max_summary_tokens,
        b.recent_tail_events,
        b.max_active_records,
        b.max_total_compute_ops
    )
}

pub fn shelley_compaction_inputs_json(suite: &ShelleySuite) -> String {
    let cps: Vec<_> = suite
        .checkpoints
        .iter()
        .map(|cp| {
            let evs: Vec<_> = cp
                .events
                .iter()
                .map(|ev| match ev {
                    ShelleyEvent::Assert {
                        id,
                        key,
                        value,
                        pinned,
                        tokens,
                        payload_bytes,
                    } => format!(
                        "{{\"op\":\"assert\",\"id\":{},\"key\":{},\"value\":{},\"pinned\":{},\"tokens\":{},\"payload_bytes\":{}}}",
                        quoted(id),
                        quoted(key),
                        quoted(value),
                        pinned,
                        tokens,
                        payload_bytes
                    ),
                    ShelleyEvent::Retract {
                        id,
                        tokens,
                        payload_bytes,
                    } => format!(
                        "{{\"op\":\"retract\",\"id\":{},\"tokens\":{},\"payload_bytes\":{}}}",
                        quoted(id),
                        tokens,
                        payload_bytes
                    ),
                    ShelleyEvent::ToolOutput {
                        id,
                        tool_name,
                        summary_hint,
                        tokens,
                        payload_bytes,
                    } => format!(
                        "{{\"op\":\"tool_output\",\"id\":{},\"tool_name\":{},\"summary_hint\":{},\"tokens\":{},\"payload_bytes\":{}}}",
                        quoted(id),
                        quoted(tool_name),
                        quoted(summary_hint),
                        tokens,
                        payload_bytes
                    ),
                })
                .collect();
            let qs: Vec<_> = cp
                .queries
                .iter()
                .map(|q| {
                    format!(
                        "{{\"key\":{},\"category\":{},\"expects_post_compaction_survival\":{}}}",
                        quoted(&q.key),
                        quoted(q.category.as_str()),
                        q.expects_post_compaction_survival
                    )
                })
                .collect();
            format!(
                "{{\"id\":{},\"events\":[{}],\"queries\":[{}]}}",
                quoted(&cp.id),
                evs.join(","),
                qs.join(",")
            )
        })
        .collect();
    format!(
        "{{\"schema\":{},\"suite_id\":{},\"seed\":{},\"default_off_harness\":{},\"budget\":{},\"checkpoints\":[{}]}}\n",
        quoted(SHELLEY_COMPACTION_INPUTS_SCHEMA),
        quoted(&suite.id),
        suite.seed,
        suite.default_off_harness,
        budget_json(&suite.budget),
        cps.join(",\n")
    )
}

pub fn shelley_compaction_report_json(report: &ShelleyReport) -> String {
    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|a| {
            let obs: Vec<_> = a
                .observations
                .iter()
                .map(|o| {
                    let obs_ans = match &o.observed_answer {
                        Some(ans) => answer_json(ans),
                        None => "null".into(),
                    };
                    format!(
                        "{{\"checkpoint_id\":{},\"key\":{},\"category\":{},\"expected\":{},\"observed_status\":{},\"observed_answer\":{},\"delivered_ids\":{},\"delivered_origins\":{},\"retrieval_covered\":{},\"stale_retained\":{},\"summary_poisoned\":{},\"correct\":{}}}",
                        quoted(&o.checkpoint_id),
                        quoted(&o.key),
                        quoted(o.category.as_str()),
                        answer_json(&o.expected),
                        quoted(&o.observed_status),
                        obs_ans,
                        str_array(&o.delivered_ids),
                        str_array(&o.delivered_origins),
                        o.retrieval_covered,
                        o.stale_retained,
                        o.summary_poisoned,
                        o.correct
                    )
                })
                .collect();
            format!(
                "{{\"name\":{},\"regime\":{},\"execution_boundary\":{},\"default_off_opt_in_required\":{},\"metrics\":{{\"overall_accuracy\":{},\"correction_accuracy\":{},\"retraction_fidelity\":{},\"stale_fact_retention\":{},\"stale_summary_poisoning_count\":{},\"long_horizon_retention\":{},\"unaffected_facts_accuracy\":{},\"missing_facts_accuracy\":{},\"conflict_preservation\":{},\"retrieval_coverage\":{},\"reader_accuracy_given_coverage\":{},\"answered_queries\":{},\"budget_overflow_queries\":{},\"unavailable_queries\":{}}},\"accounting\":{{\"peak_context_tokens\":{},\"peak_context_bytes\":{},\"cumulative_prompt_tokens_sent\":{},\"compaction_trigger_count\":{},\"compaction_trigger_overhead_tokens\":{},\"compaction_overhead_ops\":{},\"linter_retry_rounds\":{},\"summary_tokens_peak\":{},\"summary_tokens_final\":{},\"pinned_invariant_tokens_final\":{},\"retained_tokens_final\":{},\"dropped_tokens_total\":{},\"archived_pointer_count\":{},\"total_compute_ops\":{},\"total_logical_latency_units\":{},\"budget_overflow_events\":{}}},\"observations\":[{}]}}",
                quoted(&a.name),
                quoted(&a.regime),
                quoted(&a.execution_boundary),
                a.default_off_opt_in_required,
                count_json(&a.metrics.overall_accuracy),
                count_json(&a.metrics.correction_accuracy),
                count_json(&a.metrics.retraction_fidelity),
                count_json(&a.metrics.stale_fact_retention),
                a.metrics.stale_summary_poisoning_count,
                count_json(&a.metrics.long_horizon_retention),
                count_json(&a.metrics.unaffected_facts_accuracy),
                count_json(&a.metrics.missing_facts_accuracy),
                count_json(&a.metrics.conflict_preservation),
                count_json(&a.metrics.retrieval_coverage),
                count_json(&a.metrics.reader_accuracy_given_coverage),
                a.metrics.answered_queries,
                a.metrics.budget_overflow_queries,
                a.metrics.unavailable_queries,
                a.accounting.peak_context_tokens,
                a.accounting.peak_context_bytes,
                a.accounting.cumulative_prompt_tokens_sent,
                a.accounting.compaction_trigger_count,
                a.accounting.compaction_trigger_overhead_tokens,
                a.accounting.compaction_overhead_ops,
                a.accounting.linter_retry_rounds,
                a.accounting.summary_tokens_peak,
                a.accounting.summary_tokens_final,
                a.accounting.pinned_invariant_tokens_final,
                a.accounting.retained_tokens_final,
                a.accounting.dropped_tokens_total,
                a.accounting.archived_pointer_count,
                a.accounting.total_compute_ops,
                a.accounting.total_logical_latency_units,
                a.accounting.budget_overflow_events,
                obs.join(",\n")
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
        "{{\"schema\":{},\"suite_id\":{},\"suite_digest_sha256\":{},\"package_version\":{},\"seed\":{},\"default_off_harness\":{},\"opt_in_enabled\":{},\"physical_telemetry_status\":{},\"matched_budgets_verified\":{},\"budget\":{},\"checkpoint_count\":{},\"arms\":[{}],\"negative_controls\":[{}]}}\n",
        quoted(&report.schema),
        quoted(&report.suite_id),
        quoted(&report.suite_digest_sha256),
        quoted(env!("CARGO_PKG_VERSION")),
        report.seed,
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

pub fn shelley_compaction_summary_markdown(report: &ShelleyReport) -> String {
    let mut text = format!(
        "# Memory Lab Shelley-Style Automatic Compaction Report (Issue #21)\n\n- Suite: `{}` (`seed={}`)\n- Suite SHA-256: `{}`\n- Boundary flags: `default_off_harness={}`, `opt_in_enabled={}`, `physical_telemetry_status={}`, `matched_budgets_verified={}`\n- Budget: trigger {} tok (prod ref {} tok) | max {} tok / {} B | summary {}..{} tok | tail {} events | {} checkpoints\n\n## Accuracy, Retraction, and Long-Horizon Retention\n\n| Arm | Boundary | Overall | Correct | Retract | Stale Poison | Long-Horizon | Unaff | Conflict | RetCov | Unavail / Overflow |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.seed,
        report.suite_digest_sha256,
        report.default_off_harness,
        report.opt_in_enabled,
        report.physical_telemetry_status,
        report.matched_budgets_verified,
        report.budget.auto_trigger_threshold_tokens,
        report.budget.production_reference_threshold_tokens,
        report.budget.max_context_tokens,
        report.budget.max_context_bytes,
        report.budget.min_summary_tokens,
        report.budget.max_summary_tokens,
        report.budget.recent_tail_events,
        report.checkpoint_count
    );
    for a in &report.arms {
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} / {} |",
            a.name,
            a.execution_boundary,
            fraction(&a.metrics.overall_accuracy),
            fraction(&a.metrics.correction_accuracy),
            fraction(&a.metrics.retraction_fidelity),
            a.metrics.stale_summary_poisoning_count,
            fraction(&a.metrics.long_horizon_retention),
            fraction(&a.metrics.unaffected_facts_accuracy),
            fraction(&a.metrics.conflict_preservation),
            fraction(&a.metrics.retrieval_coverage),
            a.metrics.unavailable_queries,
            a.metrics.budget_overflow_queries
        )
        .expect("String write");
    }

    text.push_str("\n## Observed Token, Byte, and Cost Accounting (Deterministic Logical Units)\n\n| Arm | Peak Tok / B | Cumul Prompt Tok | Comp Triggers | Trigger Ovh Tok | Linter Retries | Sum Tok (Peak/Final) | Retained / Dropped Tok | Ops / Latency |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- |\n");
    for a in &report.arms {
        writeln!(
            text,
            "| {} | {} / {} | {} | {} | {} | {} | {} / {} | {} / {} | {} / {} |",
            a.name,
            a.accounting.peak_context_tokens,
            a.accounting.peak_context_bytes,
            a.accounting.cumulative_prompt_tokens_sent,
            a.accounting.compaction_trigger_count,
            a.accounting.compaction_trigger_overhead_tokens,
            a.accounting.linter_retry_rounds,
            a.accounting.summary_tokens_peak,
            a.accounting.summary_tokens_final,
            a.accounting.retained_tokens_final,
            a.accounting.dropped_tokens_total,
            a.accounting.total_compute_ops,
            a.accounting.total_logical_latency_units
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

    text.push_str("\nBounded deterministic contract harness grounded in `blog.exe.dev/compaction`; live frontier-LLM compaction-in-place and physical telemetry remain `unavailable` offline.\n");
    text
}
