//! Deterministic JSON and Markdown renderers for RSI parity-bug erratum
//! benchmark and external-adapter transcript validation reports.

use std::fmt::Write as FmtWrite;

use memory_lab::erratum::{
    ErratumAnswer, ErratumEvent, ErratumMetrics, ErratumReport, ErratumSuite,
};
use memory_lab::transcript::{AdapterDescriptor, TranscriptOutcome, TranscriptReport};
use memory_lab::Count;

use crate::json_codec::quoted;

fn quoted_list(items: &[String]) -> String {
    let inner: Vec<_> = items.iter().map(|item| quoted(item)).collect();
    format!("[{}]", inner.join(","))
}

fn count_json(count: &Count) -> String {
    format!("{{\"hits\":{},\"total\":{}}}", count.hits, count.total)
}

fn fraction(count: &Count) -> String {
    if count.total == 0 {
        "n/a (0 eligible)".into()
    } else {
        format!("{}/{}", count.hits, count.total)
    }
}

pub fn erratum_answer_json(answer: &ErratumAnswer) -> String {
    match answer {
        ErratumAnswer::Unknown => "{\"status\":\"unknown\"}".into(),
        ErratumAnswer::Active { value, provenance } => format!(
            "{{\"status\":\"active\",\"value\":{},\"provenance\":{}}}",
            quoted(value),
            quoted_list(provenance)
        ),
        ErratumAnswer::RetractedAbstain {
            erratum_status,
            retracted_ids,
        } => format!(
            "{{\"status\":\"retracted_abstain\",\"erratum_status\":{},\"retracted_ids\":{}}}",
            quoted(erratum_status),
            quoted_list(retracted_ids)
        ),
        ErratumAnswer::Conflict { values, provenance } => format!(
            "{{\"status\":\"conflict\",\"values\":{},\"provenance\":{}}}",
            quoted_list(values),
            quoted_list(provenance)
        ),
    }
}

fn erratum_metrics_json(metrics: &ErratumMetrics) -> String {
    format!(
        "{{\"accuracy\":{},\"stale_verdict_leakage\":{},\"transitive_retraction\":{},\"erratum_citation\":{},\"abstention_without_replacement\":{},\"postfix_supersession_adoption\":{},\"retracted_resurrection\":{},\"preservation\":{}}}",
        count_json(&metrics.accuracy),
        count_json(&metrics.stale_verdict_leakage),
        count_json(&metrics.transitive_retraction),
        count_json(&metrics.erratum_citation),
        count_json(&metrics.abstention_without_replacement),
        count_json(&metrics.postfix_supersession_adoption),
        count_json(&metrics.retracted_resurrection),
        count_json(&metrics.preservation)
    )
}

fn erratum_checkpoints_json(suite: &ErratumSuite) -> String {
    let checkpoints: Vec<_> = suite
        .checkpoints
        .iter()
        .map(|checkpoint| {
            let events: Vec<_> = checkpoint
                .events
                .iter()
                .map(|event| match event {
                    ErratumEvent::Assert {
                        id,
                        key,
                        value,
                        provenance_tag,
                        supersedes,
                    } => format!(
                        "{{\"op\":\"assert\",\"id\":{},\"key\":{},\"value\":{},\"provenance_tag\":{},\"supersedes\":{}}}",
                        quoted(id),
                        quoted(key),
                        quoted(value),
                        quoted(provenance_tag),
                        quoted_list(supersedes)
                    ),
                    ErratumEvent::Derive {
                        id,
                        key,
                        value,
                        depends_on,
                        supersedes,
                    } => format!(
                        "{{\"op\":\"derive\",\"id\":{},\"key\":{},\"value\":{},\"depends_on\":{},\"supersedes\":{}}}",
                        quoted(id),
                        quoted(key),
                        quoted(value),
                        quoted_list(depends_on),
                        quoted_list(supersedes)
                    ),
                    ErratumEvent::RetractWithErratum {
                        id,
                        reason,
                        erratum_status,
                    } => format!(
                        "{{\"op\":\"retract_with_erratum\",\"id\":{},\"reason\":{},\"erratum_status\":{}}}",
                        quoted(id),
                        quoted(reason),
                        quoted(erratum_status)
                    ),
                })
                .collect();
            format!(
                "{{\"id\":{},\"events\":[{}],\"queries\":{}}}",
                quoted(&checkpoint.id),
                events.join(","),
                quoted_list(&checkpoint.queries)
            )
        })
        .collect();
    format!("[{}]", checkpoints.join(",\n"))
}

pub fn erratum_inputs_json(suite: &ErratumSuite) -> String {
    format!(
        "{{\"schema\":\"memory-lab.rsi-erratum-inputs.v1\",\"suite_id\":{},\"checkpoints\":{}}}\n",
        quoted(&suite.id),
        erratum_checkpoints_json(suite)
    )
}

pub fn erratum_report_json(report: &ErratumReport) -> String {
    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|arm| {
            let rows: Vec<_> = arm
                .observations
                .iter()
                .map(|row| {
                    format!(
                        "{{\"checkpoint\":{},\"query\":{},\"expected\":{},\"observed\":{},\"correct\":{}}}",
                        quoted(&row.checkpoint),
                        quoted(&row.query),
                        erratum_answer_json(&row.expected),
                        erratum_answer_json(&row.observed),
                        row.correct
                    )
                })
                .collect();
            format!(
                "{{\"name\":{},\"kind\":\"synthetic-baseline\",\"metrics\":{},\"observations\":[{}]}}",
                quoted(&arm.name),
                erratum_metrics_json(&arm.metrics),
                rows.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.rsi-erratum-report.v1\",\"suite_id\":{},\"checkpoint_count\":{},\"affected_pre_fix_run_count\":{},\"package_version\":{},\"source_revision\":null,\"source_revision_status\":\"not_recorded\",\"measurement_scope\":\"synthetic logical erratum-retraction correctness only\",\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        report.checkpoint_count,
        report.affected_pre_fix_run_count,
        quoted(env!("CARGO_PKG_VERSION")),
        arms.join(",\n")
    )
}

pub fn erratum_summary_markdown(report: &ErratumReport) -> String {
    let mut text = format!(
        "# Memory Lab RSI parity-bug erratum report\n\nSuite: `{}`; {} checkpoints; {} retracted pre-`89d562c7` runs.\n\n| Arm | Accuracy | Stale leakage | Transitive retraction | Erratum citation | Abstention | Post-fix adoption | Resurrection | Preservation |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id, report.checkpoint_count, report.affected_pre_fix_run_count
    );
    for arm in &report.arms {
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            arm.name,
            fraction(&arm.metrics.accuracy),
            fraction(&arm.metrics.stale_verdict_leakage),
            fraction(&arm.metrics.transitive_retraction),
            fraction(&arm.metrics.erratum_citation),
            fraction(&arm.metrics.abstention_without_replacement),
            fraction(&arm.metrics.postfix_supersession_adoption),
            fraction(&arm.metrics.retracted_resurrection),
            fraction(&arm.metrics.preservation),
        )
        .expect("String write");
    }
    text.push_str("\nLower is better for Stale leakage and Resurrection (`0/N` required). Higher is better for Accuracy, Transitive retraction, Erratum citation, Abstention, Post-fix adoption, and Preservation. Zero denominators are reported as `n/a (0 eligible)`, never 100%.\n\nThese are synthetic baseline controls over the authored `rsi-parity-erratum-v1` fixture, not live Mneme or Memory IR executions. No physical latency, memory, storage, token, energy, or agent-task performance is measured. `inputs.json` contains the exact fixture; `results.json` retains every observation. A run is complete only when `COMPLETE` is present.\n");
    text
}

fn adapter_descriptor_json(adapter: &AdapterDescriptor) -> String {
    let reason = match &adapter.availability_reason {
        Some(text) => quoted(text),
        None => "null".into(),
    };
    format!(
        "{{\"name\":{},\"backend\":{},\"adapter_revision\":{},\"backend_revision\":{},\"availability\":{},\"availability_reason\":{},\"capabilities\":{},\"bounds\":{{\"max_items\":{},\"max_context_bytes\":{},\"max_time_ms\":{}}}}}",
        quoted(&adapter.name),
        quoted(&adapter.backend),
        quoted(&adapter.adapter_revision),
        quoted(&adapter.backend_revision),
        quoted(adapter.availability.as_str()),
        reason,
        quoted_list(&adapter.capabilities),
        adapter.bounds.max_items,
        adapter.bounds.max_context_bytes,
        adapter.bounds.max_time_ms
    )
}

pub fn transcript_inputs_json(suite: &ErratumSuite, adapter: &AdapterDescriptor) -> String {
    format!(
        "{{\"schema\":\"memory-lab.adapter-validation-inputs.v1\",\"suite_id\":{},\"adapter\":{},\"checkpoints\":{}}}\n",
        quoted(&suite.id),
        adapter_descriptor_json(adapter),
        erratum_checkpoints_json(suite)
    )
}

fn transcript_outcome_json(outcome: &TranscriptOutcome) -> String {
    match outcome {
        TranscriptOutcome::Answered(answer) => {
            format!(
                "{{\"outcome\":\"answered\",\"answer\":{}}}",
                erratum_answer_json(answer)
            )
        }
        TranscriptOutcome::ExecutionFailure { kind, detail } => format!(
            "{{\"outcome\":{},\"answer\":null,\"detail\":{}}}",
            quoted(kind.as_str()),
            quoted(detail)
        ),
    }
}

pub fn transcript_report_json(report: &TranscriptReport) -> String {
    let gates: Vec<_> = report
        .gates
        .iter()
        .map(|gate| {
            format!(
                "{{\"name\":{},\"passed\":{},\"detail\":{}}}",
                quoted(&gate.name),
                gate.passed,
                quoted(&gate.detail)
            )
        })
        .collect();
    let rows: Vec<_> = report
        .observations
        .iter()
        .map(|row| {
            format!(
                "{{\"checkpoint\":{},\"query\":{},\"expected\":{},\"observed\":{},\"correct\":{}}}",
                quoted(&row.checkpoint),
                quoted(&row.query),
                erratum_answer_json(&row.expected),
                transcript_outcome_json(&row.observed),
                row.correct
            )
        })
        .collect();
    format!(
        "{{\"schema\":{},\"suite_id\":{},\"package_version\":{},\"adapter\":{},\"qualification_verdict\":{},\"execution\":{{\"answered\":{},\"unsupported\":{},\"error\":{},\"timeout\":{}}},\"metrics\":{},\"gates\":[{}],\"observations\":[{}]}}\n",
        quoted(&report.schema),
        quoted(&report.suite_id),
        quoted(env!("CARGO_PKG_VERSION")),
        adapter_descriptor_json(&report.adapter),
        quoted(report.verdict.as_str()),
        report.execution.answered,
        report.execution.unsupported,
        report.execution.error,
        report.execution.timeout,
        erratum_metrics_json(&report.metrics),
        gates.join(",\n"),
        rows.join(",\n")
    )
}

pub fn transcript_summary_markdown(report: &TranscriptReport) -> String {
    let mut text = format!(
        "# Memory Lab adapter transcript qualification report\n\nSuite: `{}`\nAdapter: `{}` (backend: `{}`, adapter_revision: `{}`, backend_revision: `{}`)\nAvailability: `{}`\nQualification verdict: **`{}`**\n\n## Execution outcomes\n\n- Answered: `{}`\n- Unsupported: `{}`\n- Error: `{}`\n- Timeout: `{}`\n\n## Metrics\n\n| Accuracy | Stale leakage | Transitive retraction | Erratum citation | Abstention | Post-fix adoption | Resurrection | Preservation |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n| {} | {} | {} | {} | {} | {} | {} | {} |\n\n## Qualification gates\n\n| Gate | Passed | Detail |\n| --- | --- | --- |\n",
        report.suite_id,
        report.adapter.name,
        report.adapter.backend,
        report.adapter.adapter_revision,
        report.adapter.backend_revision,
        report.adapter.availability.as_str(),
        report.verdict.as_str(),
        report.execution.answered,
        report.execution.unsupported,
        report.execution.error,
        report.execution.timeout,
        fraction(&report.metrics.accuracy),
        fraction(&report.metrics.stale_verdict_leakage),
        fraction(&report.metrics.transitive_retraction),
        fraction(&report.metrics.erratum_citation),
        fraction(&report.metrics.abstention_without_replacement),
        fraction(&report.metrics.postfix_supersession_adoption),
        fraction(&report.metrics.retracted_resurrection),
        fraction(&report.metrics.preservation),
    );
    for gate in &report.gates {
        writeln!(
            text,
            "| {} | {} | {} |",
            gate.name, gate.passed, gate.detail
        )
        .expect("String write");
    }
    text.push_str("\nThis report validates an input transcript against the independent `rsi-parity-erratum-v1` replay oracle. It does not execute an external memory backend in-process and is evidence of live Mneme execution only when the pinned Mneme revision actually produced the submitted transcript. A run is complete only when `COMPLETE` is present.\n");
    text
}
