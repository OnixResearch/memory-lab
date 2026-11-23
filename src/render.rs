//! Deterministic JSON and Markdown renderers for RSI parity-bug erratum
//! benchmark and external-adapter transcript validation reports.

use std::fmt::Write as FmtWrite;

use memory_lab::bitemporal::{
    BitemporalAnswer, BitemporalEvent, BitemporalMetrics, BitemporalQueryOutcome, BitemporalReport,
    BitemporalSuite, CapabilityProfile, ExecutionOutcomeCounts, ValidBound,
};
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

fn valid_bound_json(bound: ValidBound) -> String {
    match bound {
        ValidBound::At(ts) => format!(
            "{{\"kind\":\"at\",\"utc\":{}}}",
            quoted(&ts.to_rfc3339_utc())
        ),
        ValidBound::Unbounded => "{\"kind\":\"unbounded\"}".into(),
        ValidBound::Unknown => "{\"kind\":\"unknown\"}".into(),
    }
}

fn bitemporal_answer_json(answer: &BitemporalAnswer) -> String {
    match answer {
        BitemporalAnswer::Unknown => "{\"status\":\"unknown\"}".into(),
        BitemporalAnswer::Value {
            value,
            supporting_assertion_ids,
            supporting_source_ids,
        } => format!(
            "{{\"status\":\"value\",\"value\":{},\"supporting_assertion_ids\":{},\"supporting_source_ids\":{}}}",
            quoted(value),
            quoted_list(supporting_assertion_ids),
            quoted_list(supporting_source_ids)
        ),
        BitemporalAnswer::Conflicting {
            values,
            supporting_assertion_ids,
            supporting_source_ids,
        } => format!(
            "{{\"status\":\"conflicting\",\"values\":{},\"supporting_assertion_ids\":{},\"supporting_source_ids\":{}}}",
            quoted_list(values),
            quoted_list(supporting_assertion_ids),
            quoted_list(supporting_source_ids)
        ),
    }
}

fn bitemporal_outcome_json(outcome: &BitemporalQueryOutcome) -> String {
    match outcome {
        BitemporalQueryOutcome::Answered(answer) => format!(
            "{{\"outcome\":\"answered\",\"answer\":{}}}",
            bitemporal_answer_json(answer)
        ),
        BitemporalQueryOutcome::UnsupportedHistory { detail } => format!(
            "{{\"outcome\":\"unsupported_history\",\"answer\":null,\"detail\":{}}}",
            quoted(detail)
        ),
        BitemporalQueryOutcome::Unavailable { detail } => format!(
            "{{\"outcome\":\"unavailable\",\"answer\":null,\"detail\":{}}}",
            quoted(detail)
        ),
        BitemporalQueryOutcome::Timeout { detail } => format!(
            "{{\"outcome\":\"timeout\",\"answer\":null,\"detail\":{}}}",
            quoted(detail)
        ),
        BitemporalQueryOutcome::Error { detail } => format!(
            "{{\"outcome\":\"error\",\"answer\":null,\"detail\":{}}}",
            quoted(detail)
        ),
    }
}

fn capability_json(cap: &CapabilityProfile) -> String {
    format!(
        "{{\"kind\":{},\"query_mode\":{},\"supports_valid_time\":{},\"supports_native_historical_revision\":{},\"backend_revision\":{}}}",
        quoted(cap.kind.as_str()),
        quoted(cap.query_mode.as_str()),
        cap.supports_valid_time,
        cap.supports_native_historical_revision,
        quoted(&cap.backend_revision)
    )
}

fn execution_counts_json(exec: &ExecutionOutcomeCounts) -> String {
    format!(
        "{{\"answered\":{},\"unsupported_history\":{},\"unavailable\":{},\"timeout\":{},\"error\":{},\"incomplete\":{}}}",
        exec.answered,
        exec.unsupported_history,
        exec.unavailable,
        exec.timeout,
        exec.error,
        exec.incomplete
    )
}

fn bitemporal_metrics_json(m: &BitemporalMetrics) -> String {
    format!(
        "{{\"overall_accuracy\":{},\"current_state_accuracy\":{},\"world_time_history_accuracy\":{},\"historical_knowledge_accuracy\":{},\"delayed_correction_accuracy\":{},\"anti_retroactive_forgery\":{},\"future_evidence_leakage\":{},\"policy_erasure_compliance\":{},\"boundary_and_unknown_accuracy\":{}}}",
        count_json(&m.overall_accuracy),
        count_json(&m.current_state_accuracy),
        count_json(&m.world_time_history_accuracy),
        count_json(&m.historical_knowledge_accuracy),
        count_json(&m.delayed_correction_accuracy),
        count_json(&m.anti_retroactive_forgery),
        count_json(&m.future_evidence_leakage),
        count_json(&m.policy_erasure_compliance),
        count_json(&m.boundary_and_unknown_accuracy)
    )
}

pub fn bitemporal_inputs_json(suite: &BitemporalSuite) -> String {
    let checkpoints: Vec<_> = suite
        .checkpoints
        .iter()
        .map(|cp| {
            let events: Vec<_> = cp
                .commit
                .events
                .iter()
                .map(|event| match event {
                    BitemporalEvent::AssertFact {
                        id,
                        source_id,
                        entity,
                        predicate,
                        value,
                        kind,
                        valid_interval,
                        supersedes,
                        independent_group,
                    } => {
                        let group = match independent_group {
                            Some(g) => quoted(g),
                            None => "null".into(),
                        };
                        format!(
                            "{{\"op\":\"assert_fact\",\"id\":{},\"source_id\":{},\"entity\":{},\"predicate\":{},\"value\":{},\"kind\":{},\"valid_from\":{},\"valid_to\":{},\"supersedes\":{},\"independent_group\":{}}}",
                            quoted(id),
                            quoted(source_id),
                            quoted(entity),
                            quoted(predicate),
                            quoted(value),
                            quoted(kind.as_str()),
                            valid_bound_json(valid_interval.valid_from),
                            valid_bound_json(valid_interval.valid_to),
                            quoted_list(supersedes),
                            group
                        )
                    }
                    BitemporalEvent::TruncateValidTime {
                        id,
                        source_id,
                        target_assertion_id,
                        new_valid_to,
                        reason,
                    } => format!(
                        "{{\"op\":\"truncate_valid_time\",\"id\":{},\"source_id\":{},\"target_assertion_id\":{},\"new_valid_to\":{},\"reason\":{}}}",
                        quoted(id),
                        quoted(source_id),
                        quoted(target_assertion_id),
                        valid_bound_json(*new_valid_to),
                        quoted(reason)
                    ),
                    BitemporalEvent::WithdrawFact {
                        id,
                        source_id,
                        target_assertion_id,
                        reason,
                    } => format!(
                        "{{\"op\":\"withdraw_fact\",\"id\":{},\"source_id\":{},\"target_assertion_id\":{},\"reason\":{}}}",
                        quoted(id),
                        quoted(source_id),
                        quoted(target_assertion_id),
                        quoted(reason)
                    ),
                    BitemporalEvent::EraseFact {
                        id,
                        source_id,
                        target_assertion_id,
                        reason,
                    } => format!(
                        "{{\"op\":\"erase_fact\",\"id\":{},\"source_id\":{},\"target_assertion_id\":{},\"reason\":{}}}",
                        quoted(id),
                        quoted(source_id),
                        quoted(target_assertion_id),
                        quoted(reason)
                    ),
                })
                .collect();
            let queries: Vec<_> = cp
                .queries
                .iter()
                .map(|q| {
                    // Intentionally omit `hidden_label` so adapter-visible inputs remain invariant.
                    format!(
                        "{{\"id\":{},\"entity\":{},\"predicate\":{},\"as_of_valid_time\":{},\"as_of_revision\":{},\"category\":{}}}",
                        quoted(&q.id),
                        quoted(&q.query.entity),
                        quoted(&q.query.predicate),
                        quoted(&q.query.as_of_valid_time.to_rfc3339_utc()),
                        q.query.as_of_revision,
                        quoted(q.category.as_str())
                    )
                })
                .collect();
            format!(
                "{{\"id\":{},\"revision\":{},\"committed_at\":{},\"current_world_time\":{},\"events\":[{}],\"queries\":[{}]}}",
                quoted(&cp.id),
                cp.commit.revision,
                quoted(&cp.commit.committed_at.to_rfc3339_utc()),
                quoted(&cp.current_world_time.to_rfc3339_utc()),
                events.join(","),
                queries.join(",")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.bitemporal-inputs.v1\",\"suite_id\":{},\"checkpoints\":[{}]}}\n",
        quoted(&suite.id),
        checkpoints.join(",\n")
    )
}

pub fn bitemporal_report_json(report: &BitemporalReport) -> String {
    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|arm| {
            let rows: Vec<_> = arm
                .observations
                .iter()
                .map(|row| {
                    format!(
                        "{{\"checkpoint_id\":{},\"current_revision\":{},\"current_world_time\":{},\"query_id\":{},\"entity\":{},\"predicate\":{},\"as_of_valid_time\":{},\"as_of_revision\":{},\"category\":{},\"is_delayed_correction\":{},\"is_boundary_or_unknown\":{},\"is_policy_erasure_check\":{},\"expected\":{},\"observed\":{},\"correct\":{}}}",
                        quoted(&row.checkpoint_id),
                        row.current_revision,
                        quoted(&row.current_world_time.to_rfc3339_utc()),
                        quoted(&row.query_id),
                        quoted(&row.query.entity),
                        quoted(&row.query.predicate),
                        quoted(&row.query.as_of_valid_time.to_rfc3339_utc()),
                        row.query.as_of_revision,
                        quoted(row.category.as_str()),
                        row.is_delayed_correction,
                        row.is_boundary_or_unknown,
                        row.is_policy_erasure_check,
                        bitemporal_answer_json(&row.expected),
                        bitemporal_outcome_json(&row.observed),
                        row.correct
                    )
                })
                .collect();
            format!(
                "{{\"name\":{},\"capability\":{},\"execution\":{},\"metrics\":{},\"observations\":[{}]}}",
                quoted(&arm.name),
                capability_json(&arm.capability),
                execution_counts_json(&arm.execution),
                bitemporal_metrics_json(&arm.metrics),
                rows.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.bitemporal-report.v1\",\"suite_id\":{},\"oracle_version\":{},\"checkpoint_count\":{},\"total_queries_per_arm\":{},\"package_version\":{},\"source_revision\":null,\"source_revision_status\":\"not_recorded\",\"measurement_scope\":\"synthetic logical bitemporal valid-time and knowledge-revision correctness only\",\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        quoted(&report.oracle_version),
        report.checkpoint_count,
        report.total_queries_per_arm,
        quoted(env!("CARGO_PKG_VERSION")),
        arms.join(",\n")
    )
}

pub fn bitemporal_summary_markdown(report: &BitemporalReport) -> String {
    let mut text = format!(
        "# Memory Lab bitemporal valid-time and knowledge-revision report\n\nSuite: `{}`; Oracle: `{}`; {} checkpoints; {} queries per arm.\n\n| Arm | Kind | Query mode | Native history | Overall | Current state | World-time history | Historical knowledge | Delayed correction | Anti-forgery | Future leakage | Policy erasure | Boundary/Unknown | Unsupported |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.oracle_version,
        report.checkpoint_count,
        report.total_queries_per_arm
    );
    for arm in &report.arms {
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            arm.name,
            arm.capability.kind.as_str(),
            arm.capability.query_mode.as_str(),
            arm.capability.supports_native_historical_revision,
            fraction(&arm.metrics.overall_accuracy),
            fraction(&arm.metrics.current_state_accuracy),
            fraction(&arm.metrics.world_time_history_accuracy),
            fraction(&arm.metrics.historical_knowledge_accuracy),
            fraction(&arm.metrics.delayed_correction_accuracy),
            fraction(&arm.metrics.anti_retroactive_forgery),
            fraction(&arm.metrics.future_evidence_leakage),
            fraction(&arm.metrics.policy_erasure_compliance),
            fraction(&arm.metrics.boundary_and_unknown_accuracy),
            arm.execution.unsupported_history,
        )
        .expect("String write");
    }
    text.push_str("\nLower is better for Future leakage (`0/N` required). Higher is better for all accuracy, anti-forgery, policy-erasure, and boundary/unknown dimensions. Zero denominators are reported as `n/a (0 eligible)`, never 100%. `Unsupported` counts explicit `UnsupportedHistory` capability outcomes, which are never collapsed into semantic `Unknown` and never dropped from denominators.\n\n`fresh-prefix-replay-control` reconstructs a fresh store from commits `1..=as_of_revision` plus current-store retention erasures; it is explicitly labeled `prefix-replay-control` (`supports_native_historical_revision = false`) and does not establish native historical-query support.\n\nThese are synthetic development controls over the authored `bitemporal-valid-time-revision-v1` fixture, not live Mneme, Memory IR, or Graphiti executions. No physical latency, memory, storage, token, energy, or agent-task performance is measured. Effectiveness claims require separately frozen evaluation families. `inputs.json` contains the exact adapter-visible fixture; `results.json` retains every observation, timestamp, revision cutoff, provenance ID, and backend revision. A run is complete only when `COMPLETE` is present.\n");
    text
}
