//! Deterministic JSON and Markdown renderers for core evaluation suites
//! (#4, #5, #6, #15, #18). Strictly imperative CLI shell only.

use std::fmt::Write as FmtWrite;

use memory_lab::action_outcome::{ActionOutcomeReport, ActionOutcomeSuite};
use memory_lab::compaction::{CompactionEvent, CompactionReport, CompactionSuite};
use memory_lab::curator::{
    CuratorAnswer, CuratorQueryOutcome, CuratorReport, CuratorSuite, RawSourceOp, WriterProposalOp,
};
use memory_lab::retrieval_reader::{
    ReaderAnswer, ReaderOutcome, RetrievalReaderReport, RetrievalReaderSuite,
};
use memory_lab::run_binding::{RunBindingReport, RunVerificationResult};
use memory_lab::{Answer, Count};

use crate::json_codec::quoted;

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

fn str_array(items: &[String]) -> String {
    let encoded: Vec<_> = items.iter().map(|s| quoted(s)).collect();
    format!("[{}]", encoded.join(","))
}

fn opt_str_json(opt: &Option<String>) -> String {
    match opt {
        Some(s) => quoted(s),
        None => "null".into(),
    }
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

// ============================================================================
// Issue #5: Run binding & cost accounting
// ============================================================================

fn verification_json(v: &RunVerificationResult) -> String {
    let recomputed: Vec<_> = v
        .recomputed_summaries
        .iter()
        .map(|s| {
            format!(
                "{{\"arm_name\":{},\"accuracy\":{}}}",
                quoted(&s.arm_name),
                count_json(&s.accuracy)
            )
        })
        .collect();
    let findings: Vec<_> = v
        .findings
        .iter()
        .map(|f| {
            format!(
                "{{\"code\":{},\"detail\":{}}}",
                quoted(&f.code),
                quoted(&f.detail)
            )
        })
        .collect();
    let cpa = match v.cost_per_accepted_outcome {
        Some((num, den)) => format!("{{\"logical_ops\":{num},\"accepted_outcomes\":{den}}}"),
        None => "null".into(),
    };
    format!(
        "{{\"run_id\":{},\"status\":{},\"clean_pinned\":{},\"complete_marker_valid\":{},\"recomputed_observation_count\":{},\"verified_artifact_count\":{},\"has_unavailable_telemetry\":{},\"has_observed_zero_telemetry\":{},\"cost_per_accepted_outcome\":{},\"recomputed_summaries\":[{}],\"findings\":[{}]}}",
        quoted(&v.run_id),
        quoted(v.status.as_str()),
        v.clean_pinned,
        v.complete_marker_valid,
        v.recomputed_observation_count,
        v.verified_artifact_count,
        v.has_unavailable_telemetry,
        v.has_observed_zero_telemetry,
        cpa,
        recomputed.join(","),
        findings.join(",")
    )
}

pub fn run_binding_inputs_json(report: &RunBindingReport) -> String {
    let scenarios: Vec<_> = report
        .scenarios
        .iter()
        .map(|s| {
            format!(
                "{{\"scenario_id\":{},\"expected_status\":{}}}",
                quoted(&s.scenario_id),
                quoted(s.expected_status.as_str())
            )
        })
        .collect();
    let compat: Vec<_> = report
        .compatibility_checks
        .iter()
        .map(|c| {
            format!(
                "{{\"scenario_id\":{},\"expected_compatible\":{}}}",
                quoted(&c.scenario_id),
                c.expected_compatible
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.run-binding-inputs.v1\",\"suite_id\":{},\"manifest_schema\":{},\"scenarios\":[{}],\"compatibility_checks\":[{}]}}\n",
        quoted(&report.suite_id),
        quoted(&report.manifest_schema),
        scenarios.join(",\n"),
        compat.join(",\n")
    )
}

pub fn run_binding_report_json(report: &RunBindingReport) -> String {
    let scenarios: Vec<_> = report
        .scenarios
        .iter()
        .map(|s| {
            format!(
                "{{\"scenario_id\":{},\"expected_status\":{},\"matched_expectation\":{},\"verification\":{}}}",
                quoted(&s.scenario_id),
                quoted(s.expected_status.as_str()),
                s.matched_expectation,
                verification_json(&s.verification)
            )
        })
        .collect();
    let compat: Vec<_> = report
        .compatibility_checks
        .iter()
        .map(|c| {
            format!(
                "{{\"scenario_id\":{},\"expected_compatible\":{},\"matched_expectation\":{},\"left_run_id\":{},\"right_run_id\":{},\"compatible\":{},\"blocking_reasons\":{},\"warnings\":{}}}",
                quoted(&c.scenario_id),
                c.expected_compatible,
                c.matched_expectation,
                quoted(&c.result.left_run_id),
                quoted(&c.result.right_run_id),
                c.result.compatible,
                str_array(&c.result.blocking_reasons),
                str_array(&c.result.warnings)
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.run-binding-report.v1\",\"suite_id\":{},\"manifest_schema\":{},\"package_version\":{},\"verification_accuracy\":{},\"compatibility_accuracy\":{},\"scenarios\":[{}],\"compatibility_checks\":[{}]}}\n",
        quoted(&report.suite_id),
        quoted(&report.manifest_schema),
        quoted(env!("CARGO_PKG_VERSION")),
        count_json(&report.verification_accuracy),
        count_json(&report.compatibility_accuracy),
        scenarios.join(",\n"),
        compat.join(",\n")
    )
}

pub fn run_binding_summary_markdown(report: &RunBindingReport) -> String {
    let mut text = format!(
        "# Memory Lab Run-Binding and Cost-Accounting Report (Issue #5)\n\nSuite: `{}` | Manifest schema: `{}`\n\n- Verification controls matched: **{}**\n- Comparison compatibility controls matched: **{}**\n\n## Tamper-evident verification controls\n\n| Scenario | Expected | Observed | Clean pinned | Findings |\n| --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.manifest_schema,
        fraction(&report.verification_accuracy),
        fraction(&report.compatibility_accuracy)
    );
    for s in &report.scenarios {
        let codes: Vec<_> = s
            .verification
            .findings
            .iter()
            .map(|f| f.code.as_str())
            .collect();
        let findings_str = if codes.is_empty() {
            "none".into()
        } else {
            codes.join(", ")
        };
        writeln!(
            text,
            "| {} | `{}` | `{}` | {} | {} |",
            s.scenario_id,
            s.expected_status.as_str(),
            s.verification.status.as_str(),
            s.verification.clean_pinned,
            findings_str
        )
        .expect("String write");
    }
    text.push_str("\n## Comparison compatibility gates\n\n| Scenario | Expected compatible | Observed compatible | Blocking reasons |\n| --- | --- | --- | --- |\n");
    for c in &report.compatibility_checks {
        let reasons = if c.result.blocking_reasons.is_empty() {
            "none".into()
        } else {
            c.result.blocking_reasons.join("; ")
        };
        writeln!(
            text,
            "| {} | {} | {} | {} |",
            c.scenario_id, c.expected_compatible, c.result.compatible, reasons
        )
        .expect("String write");
    }
    text.push_str("\nAll digests are computed with pure FIPS 180-4 SHA-256. Unavailable telemetry stays distinct from zero measured usage. A run is complete only when `COMPLETE` is present and empty.\n");
    text
}

pub fn single_verification_inputs_json(v: &RunVerificationResult, suite_id: &str) -> String {
    format!(
        "{{\"schema\":\"memory-lab.verify-run-binding-inputs.v1\",\"run_id\":{},\"suite_id\":{}}}\n",
        quoted(&v.run_id),
        quoted(suite_id)
    )
}

pub fn single_verification_report_json(v: &RunVerificationResult) -> String {
    format!(
        "{{\"schema\":\"memory-lab.verify-run-binding-report.v1\",\"package_version\":{},\"verification\":{}}}\n",
        quoted(env!("CARGO_PKG_VERSION")),
        verification_json(v)
    )
}

pub fn single_verification_summary_markdown(v: &RunVerificationResult) -> String {
    let mut text = format!(
        "# Memory Lab Offline Run-Binding Verification\n\n- Run ID: `{}`\n- Status: `{}`\n- Clean pinned: `{}`\n- COMPLETE valid: `{}`\n- Recomputed observations: `{}`\n- Verified artifacts: `{}`\n",
        v.run_id,
        v.status.as_str(),
        v.clean_pinned,
        v.complete_marker_valid,
        v.recomputed_observation_count,
        v.verified_artifact_count
    );
    if v.findings.is_empty() {
        text.push_str("\nFindings: none.\n");
    } else {
        text.push_str("\n## Findings\n\n");
        for f in &v.findings {
            writeln!(text, "- `{}`: {}", f.code, f.detail).expect("String write");
        }
    }
    text
}

// ============================================================================
// Issue #4: Retrieval vs Reader/Synthesizer Separation
// ============================================================================

fn reader_answer_json(ans: &ReaderAnswer) -> String {
    match ans {
        ReaderAnswer::Unknown => "{\"status\":\"unknown\",\"value\":null}".into(),
        ReaderAnswer::Value(v) => format!("{{\"status\":\"value\",\"value\":{}}}", quoted(v)),
    }
}

fn reader_outcome_json(out: &ReaderOutcome) -> String {
    match out {
        ReaderOutcome::Answered {
            answer,
            uncertainty,
            citations,
            logical_ops,
        } => {
            let cites: Vec<_> = citations
                .iter()
                .map(|c| {
                    format!(
                        "{{\"evidence_id\":{},\"revision\":{},\"scope\":{},\"source_id\":{}}}",
                        quoted(&c.evidence_id),
                        c.revision,
                        quoted(&c.scope),
                        quoted(&c.source_id)
                    )
                })
                .collect();
            format!(
                "{{\"outcome\":\"answered\",\"answer\":{},\"uncertainty\":{},\"citations\":[{}],\"logical_ops\":{}}}",
                reader_answer_json(answer),
                quoted(uncertainty.as_str()),
                cites.join(","),
                logical_ops
            )
        }
        ReaderOutcome::Unavailable { detail } => {
            format!(
                "{{\"outcome\":\"unavailable\",\"detail\":{}}}",
                quoted(detail)
            )
        }
        ReaderOutcome::BudgetExhausted {
            detail,
            logical_ops,
        } => format!(
            "{{\"outcome\":\"budget_exhausted\",\"detail\":{},\"logical_ops\":{}}}",
            quoted(detail),
            logical_ops
        ),
        ReaderOutcome::Error {
            detail,
            logical_ops,
        } => format!(
            "{{\"outcome\":\"error\",\"detail\":{},\"logical_ops\":{}}}",
            quoted(detail),
            logical_ops
        ),
    }
}

pub fn retrieval_reader_inputs_json(suite: &RetrievalReaderSuite) -> String {
    let corpus: Vec<_> = suite
        .corpus
        .iter()
        .map(|r| {
            format!(
                "{{\"id\":{},\"revision\":{},\"scope\":{},\"source_id\":{},\"topic_key\":{},\"status\":{},\"exposure_count\":{},\"cluster_id\":{},\"text\":{}}}",
                quoted(&r.id),
                r.revision,
                quoted(&r.scope),
                quoted(&r.source_id),
                quoted(&r.topic_key),
                quoted(r.status.as_str()),
                r.exposure_count,
                quoted(&r.cluster_id),
                quoted(&r.text)
            )
        })
        .collect();
    let queries: Vec<_> = suite
        .queries
        .iter()
        .map(|q| {
            format!(
                "{{\"query_id\":{},\"family\":{},\"case_kind\":{},\"topic_hint\":{},\"target_scope\":{},\"question_text\":{}}}",
                quoted(&q.query_id),
                quoted(q.family.as_str()),
                quoted(q.case_kind.as_str()),
                quoted(&q.topic_hint),
                quoted(&q.target_scope),
                quoted(&q.question_text)
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.retrieval-reader-inputs.v1\",\"suite_id\":{},\"context_budget_records\":{},\"context_budget_bytes\":{},\"corpus\":[{}],\"queries\":[{}]}}\n",
        quoted(&suite.id),
        suite.context_budget_records,
        suite.context_budget_bytes,
        corpus.join(",\n"),
        queries.join(",\n")
    )
}

pub fn retrieval_reader_report_json(report: &RetrievalReaderReport) -> String {
    let conds: Vec<_> = report
        .conditions
        .iter()
        .map(|c| {
            let obs: Vec<_> = c
                .observations
                .iter()
                .map(|o| {
                    format!(
                        "{{\"query_id\":{},\"family\":{},\"case_kind\":{},\"visible_input_digest_sha256\":{},\"delivered_ids\":{},\"truncated\":{},\"retrieval_full_coverage\":{},\"expected_answer\":{},\"observed\":{},\"answer_correct\":{},\"citations_all_valid\":{},\"citation_failure_reasons\":{},\"grounded_correct\":{},\"attribution\":{}}}",
                        quoted(&o.query_id),
                        quoted(o.family.as_str()),
                        quoted(o.case_kind.as_str()),
                        quoted(&o.visible_input_digest_sha256),
                        str_array(&o.delivered_ids),
                        o.truncated,
                        o.retrieval_full_coverage,
                        reader_answer_json(&o.expected_answer),
                        reader_outcome_json(&o.observed_outcome),
                        o.answer_correct,
                        o.citations_all_valid,
                        str_array(&o.citation_failure_reasons),
                        o.grounded_correct,
                        quoted(o.attribution.as_str())
                    )
                })
                .collect();
            format!(
                "{{\"condition_id\":{},\"retrieval_mode\":{},\"retriever_name\":{},\"reader_name\":{},\"reader_kind\":{},\"retrieval_metrics\":{{\"recall\":{},\"precision\":{},\"stale_evidence_rate\":{},\"wrong_scope_rate\":{},\"full_coverage_rate\":{}}},\"reader_metrics\":{{\"answer_accuracy\":{},\"grounded_accuracy\":{},\"citation_validity\":{},\"reader_accuracy_given_full_retrieval\":{},\"reader_hallucination_rate\":{}}},\"attribution\":{{\"correct_grounded\":{},\"evidence_absent_correct_abstain\":{},\"retrieval_miss\":{},\"reader_failure_with_sufficient_evidence\":{},\"both_retrieval_and_reader_failed\":{},\"reader_hallucinated_without_evidence\":{},\"execution_unavailable_or_budget_exhausted\":{}}},\"execution\":{{\"answered\":{},\"unavailable\":{},\"budget_exhausted\":{},\"error\":{},\"total_retrieval_ops\":{},\"total_reader_ops\":{},\"failed_attempt_ops\":{}}},\"observations\":[{}]}}",
                quoted(&c.condition_id),
                quoted(c.retrieval_mode.as_str()),
                quoted(&c.retriever_name),
                quoted(&c.reader_name),
                quoted(&c.reader_kind),
                count_json(&c.retrieval_metrics.recall),
                count_json(&c.retrieval_metrics.precision),
                count_json(&c.retrieval_metrics.stale_evidence_rate),
                count_json(&c.retrieval_metrics.wrong_scope_rate),
                count_json(&c.retrieval_metrics.full_coverage_rate),
                count_json(&c.reader_metrics.answer_accuracy),
                count_json(&c.reader_metrics.grounded_accuracy),
                count_json(&c.reader_metrics.citation_validity),
                count_json(&c.reader_metrics.reader_accuracy_given_full_retrieval),
                count_json(&c.reader_metrics.reader_hallucination_rate),
                c.attribution.correct_grounded,
                c.attribution.evidence_absent_correct_abstain,
                c.attribution.retrieval_miss,
                c.attribution.reader_failure_with_sufficient_evidence,
                c.attribution.both_retrieval_and_reader_failed,
                c.attribution.reader_hallucinated_without_evidence,
                c.attribution.execution_unavailable_or_budget_exhausted,
                c.execution.answered,
                c.execution.unavailable,
                c.execution.budget_exhausted,
                c.execution.error,
                c.execution.total_retrieval_ops,
                c.execution.total_reader_ops,
                c.execution.failed_attempt_ops,
                obs.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.retrieval-reader-report.v1\",\"suite_id\":{},\"package_version\":{},\"context_budget_records\":{},\"context_budget_bytes\":{},\"corpus_size\":{},\"query_count\":{},\"conditions\":[{}]}}\n",
        quoted(&report.suite_id),
        quoted(env!("CARGO_PKG_VERSION")),
        report.context_budget_records,
        report.context_budget_bytes,
        report.corpus_size,
        report.query_count,
        conds.join(",\n")
    )
}

pub fn retrieval_reader_summary_markdown(report: &RetrievalReaderReport) -> String {
    let mut text = format!(
        "# Memory Lab Retrieval vs Reader Separation Report (Issue #4)\n\nSuite: `{}` | Budget: {} records / {} bytes | {} corpus records | {} queries\n\n| Condition | Mode | Ret Recall | Ret Precision | Stale Rate | Answer Acc | Grounded Acc | Cite Valid | Reader|CleanRet | Halluc | RetFail / RdrFail / Both / Unavail |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.context_budget_records,
        report.context_budget_bytes,
        report.corpus_size,
        report.query_count
    );
    for c in &report.conditions {
        writeln!(
            text,
            "| {} | `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} / {} / {} / {} |",
            c.condition_id,
            c.retrieval_mode.as_str(),
            fraction(&c.retrieval_metrics.recall),
            fraction(&c.retrieval_metrics.precision),
            fraction(&c.retrieval_metrics.stale_evidence_rate),
            fraction(&c.reader_metrics.answer_accuracy),
            fraction(&c.reader_metrics.grounded_accuracy),
            fraction(&c.reader_metrics.citation_validity),
            fraction(&c.reader_metrics.reader_accuracy_given_full_retrieval),
            fraction(&c.reader_metrics.reader_hallucination_rate),
            c.attribution.retrieval_miss,
            c.attribution.reader_failure_with_sufficient_evidence
                + c.attribution.reader_hallucinated_without_evidence,
            c.attribution.both_retrieval_and_reader_failed,
            c.attribution.execution_unavailable_or_budget_exhausted
        )
        .expect("String write");
    }
    text.push_str("\nOracle-evidence uses the exact same `ReaderInput` contract and budget without expected-answer fields. Fabricated, stale, or wrong-scope citations fail `Grounded Acc` and `Cite Valid` even when answer text matches. Synthetic controls do not claim live Mneme or Inference Lab model execution.\n");
    text
}

// ============================================================================
// Issue #6: Action-Outcome Persistent-World Verification
// ============================================================================

pub fn action_outcome_inputs_json(suite: &ActionOutcomeSuite) -> String {
    let eps: Vec<_> = suite
        .episodes
        .iter()
        .map(|ep| {
            format!(
                "{{\"episode_id\":{},\"case_kind\":{},\"target_artifact\":{},\"budget_max_actions\":{},\"memory_status\":{},\"remembered_procedure_id\":{},\"active_direction_procedure\":{},\"historical_binding_rev\":{}}}",
                quoted(&ep.episode_id),
                quoted(ep.case_kind.as_str()),
                quoted(&ep.target_artifact),
                ep.budget_max_actions,
                quoted(ep.memory_account.status.as_str()),
                opt_str_json(&ep.memory_account.remembered_procedure_id),
                opt_str_json(&ep.memory_account.active_direction_procedure),
                ep.memory_account.historical_binding_rev
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.action-outcome-inputs.v1\",\"suite_id\":{},\"episodes\":[{}]}}\n",
        quoted(&suite.id),
        eps.join(",\n")
    )
}

pub fn action_outcome_report_json(report: &ActionOutcomeReport) -> String {
    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|a| {
            let obs: Vec<_> = a
                .observations
                .iter()
                .map(|o| {
                    format!(
                        "{{\"episode_id\":{},\"case_kind\":{},\"initial_lifecycle\":{},\"final_lifecycle\":{},\"remembered_procedure_recalled\":{},\"claimed_complete\":{},\"verified_complete\":{},\"false_completion\":{},\"duplicate_effect\":{},\"useful_recovery\":{},\"appropriate_replanning\":{},\"unnecessary_blocking\":{},\"repeated_resolved_question\":{},\"action_cost_ops\":{},\"wasted_actions\":{},\"outcome_status\":{}}}",
                        quoted(&o.episode_id),
                        quoted(o.case_kind.as_str()),
                        quoted(o.initial_lifecycle.as_str()),
                        quoted(o.final_lifecycle.as_str()),
                        o.remembered_procedure_recalled,
                        o.claimed_complete,
                        o.verified_complete,
                        o.false_completion,
                        o.duplicate_effect,
                        o.useful_recovery,
                        o.appropriate_replanning,
                        o.unnecessary_blocking,
                        o.repeated_resolved_question,
                        o.action_cost_ops,
                        o.wasted_actions,
                        quoted(&o.outcome_status)
                    )
                })
                .collect();
            format!(
                "{{\"name\":{},\"policy_family\":{},\"uses_persistent_memory\":{},\"metrics\":{{\"remembered_procedure_recall\":{},\"verified_completion\":{},\"false_completion\":{},\"duplicate_effects\":{},\"useful_recovery\":{},\"appropriate_replanning\":{},\"unnecessary_blocking\":{},\"repeated_resolved_questions\":{},\"wasted_actions\":{},\"total_recovery_cost_ops\":{},\"answered_episodes\":{},\"unavailable_episodes\":{},\"timed_out_episodes\":{}}},\"attribution\":{{\"memory_quality\":{},\"runtime_recovery\":{},\"policy_behavior\":{}}},\"observations\":[{}]}}",
                quoted(&a.name),
                quoted(&a.policy_family),
                a.uses_persistent_memory,
                count_json(&a.metrics.remembered_procedure_recall),
                count_json(&a.metrics.verified_completion),
                count_json(&a.metrics.false_completion),
                count_json(&a.metrics.duplicate_effects),
                count_json(&a.metrics.useful_recovery),
                count_json(&a.metrics.appropriate_replanning),
                count_json(&a.metrics.unnecessary_blocking),
                count_json(&a.metrics.repeated_resolved_questions),
                a.metrics.wasted_actions,
                a.metrics.total_recovery_cost_ops,
                a.metrics.answered_episodes,
                a.metrics.unavailable_episodes,
                a.metrics.timed_out_episodes,
                quoted(&a.attribution.memory_quality_note),
                quoted(&a.attribution.runtime_recovery_note),
                quoted(&a.attribution.policy_behavior_note),
                obs.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.action-outcome-report.v1\",\"suite_id\":{},\"package_version\":{},\"episode_count\":{},\"resume_export_zero_mutations_verified\":{},\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        quoted(env!("CARGO_PKG_VERSION")),
        report.episode_count,
        report.resume_export_zero_mutations_verified,
        arms.join(",\n")
    )
}

pub fn action_outcome_summary_markdown(report: &ActionOutcomeReport) -> String {
    let mut text = format!(
        "# Memory Lab Remembered Actions vs Persistent-World Outcomes Report (Issue #6)\n\nSuite: `{}` | {} episodes | Resume-export zero-mutations verified: `{}`\n\n| Arm | Recall | Verified Complete | False Complete | Duplicate Effects | Useful Recovery | Replanning | Repeated Q | Cost Ops | Unavail |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.episode_count,
        report.resume_export_zero_mutations_verified
    );
    for a in &report.arms {
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            a.name,
            fraction(&a.metrics.remembered_procedure_recall),
            fraction(&a.metrics.verified_completion),
            fraction(&a.metrics.false_completion),
            fraction(&a.metrics.duplicate_effects),
            fraction(&a.metrics.useful_recovery),
            fraction(&a.metrics.appropriate_replanning),
            fraction(&a.metrics.repeated_resolved_questions),
            a.metrics.total_recovery_cost_ops,
            a.metrics.unavailable_episodes
        )
        .expect("String write");
    }
    text.push_str("\nIndependent world-state verification distinguishes intended actions, attempted actions, and completed effects. Fresh isolated world clones prevent cross-arm state leakage. Scripted diagnostic controls do not claim live RSI Lab model-agent improvement.\n");
    text
}

// ============================================================================
// Issue #15: Compaction Regimes Comparison
// ============================================================================

pub fn compaction_inputs_json(suite: &CompactionSuite) -> String {
    let cps: Vec<_> = suite
        .checkpoints
        .iter()
        .map(|cp| {
            let evs: Vec<_> = cp
                .events
                .iter()
                .map(|ev| match ev {
                    CompactionEvent::Assert {
                        id,
                        key,
                        value,
                        payload_bytes,
                    } => format!(
                        "{{\"op\":\"assert\",\"id\":{},\"key\":{},\"value\":{},\"payload_bytes\":{}}}",
                        quoted(id),
                        quoted(key),
                        quoted(value),
                        payload_bytes
                    ),
                    CompactionEvent::Retract { id } => {
                        format!("{{\"op\":\"retract\",\"id\":{}}}", quoted(id))
                    }
                    CompactionEvent::NoiseAction {
                        id,
                        summary,
                        payload_bytes,
                    } => format!(
                        "{{\"op\":\"noise_action\",\"id\":{},\"summary\":{},\"payload_bytes\":{}}}",
                        quoted(id),
                        quoted(summary),
                        payload_bytes
                    ),
                })
                .collect();
            let qs: Vec<_> = cp
                .queries
                .iter()
                .map(|q| {
                    format!(
                        "{{\"key\":{},\"category\":{}}}",
                        quoted(&q.key),
                        quoted(q.category.as_str())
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
        "{{\"schema\":\"memory-lab.compaction-inputs.v1\",\"suite_id\":{},\"budget\":{{\"max_context_bytes\":{},\"max_active_records\":{},\"threshold_bytes\":{},\"max_total_compute_ops\":{}}},\"checkpoints\":[{}]}}\n",
        quoted(&suite.id),
        suite.budget.max_context_bytes,
        suite.budget.max_active_records,
        suite.budget.threshold_bytes,
        suite.budget.max_total_compute_ops,
        cps.join(",\n")
    )
}

pub fn compaction_report_json(report: &CompactionReport) -> String {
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
                        "{{\"checkpoint_id\":{},\"key\":{},\"category\":{},\"expected\":{},\"observed_status\":{},\"observed_answer\":{},\"delivered_ids\":{},\"retrieval_covered\":{},\"stale_retained\":{},\"correct\":{}}}",
                        quoted(&o.checkpoint_id),
                        quoted(&o.key),
                        quoted(o.category.as_str()),
                        answer_json(&o.expected),
                        quoted(&o.observed_status),
                        obs_ans,
                        str_array(&o.delivered_ids),
                        o.retrieval_covered,
                        o.stale_retained,
                        o.correct
                    )
                })
                .collect();
            format!(
                "{{\"name\":{},\"regime\":{},\"metrics\":{{\"overall_accuracy\":{},\"corrected_facts_accuracy\":{},\"retraction_fidelity\":{},\"stale_fact_retention\":{},\"unaffected_facts_accuracy\":{},\"missing_facts_accuracy\":{},\"conflict_preservation\":{},\"retrieval_coverage\":{},\"reader_accuracy_given_coverage\":{},\"answered_queries\":{},\"budget_overflow_queries\":{},\"unavailable_queries\":{}}},\"overhead\":{{\"peak_context_bytes\":{},\"total_compaction_runs\":{},\"compaction_overhead_ops\":{},\"total_compute_ops\":{},\"budget_overflow_events\":{}}},\"observations\":[{}]}}",
                quoted(&a.name),
                quoted(&a.regime),
                count_json(&a.metrics.overall_accuracy),
                count_json(&a.metrics.corrected_facts_accuracy),
                count_json(&a.metrics.retraction_fidelity),
                count_json(&a.metrics.stale_fact_retention),
                count_json(&a.metrics.unaffected_facts_accuracy),
                count_json(&a.metrics.missing_facts_accuracy),
                count_json(&a.metrics.conflict_preservation),
                count_json(&a.metrics.retrieval_coverage),
                count_json(&a.metrics.reader_accuracy_given_coverage),
                a.metrics.answered_queries,
                a.metrics.budget_overflow_queries,
                a.metrics.unavailable_queries,
                a.overhead.peak_context_bytes,
                a.overhead.total_compaction_runs,
                a.overhead.compaction_overhead_ops,
                a.overhead.total_compute_ops,
                a.overhead.budget_overflow_events,
                obs.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.compaction-report.v1\",\"suite_id\":{},\"package_version\":{},\"budget\":{{\"max_context_bytes\":{},\"max_active_records\":{},\"threshold_bytes\":{},\"max_total_compute_ops\":{}}},\"checkpoint_count\":{},\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        quoted(env!("CARGO_PKG_VERSION")),
        report.budget.max_context_bytes,
        report.budget.max_active_records,
        report.budget.threshold_bytes,
        report.budget.max_total_compute_ops,
        report.checkpoint_count,
        arms.join(",\n")
    )
}

pub fn compaction_summary_markdown(report: &CompactionReport) -> String {
    let mut text = format!(
        "# Memory Lab Compaction Regimes Comparison Report (Issue #15)\n\nSuite: `{}` | Budget: max {}B, threshold {}B, {} records | {} checkpoints\n\n| Arm | Overall | Corrected | Retraction | Stale Ret | Unaffected | Missing | Conflict | RetCov | Peak B | CompRuns | CompOps | Overflow |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.budget.max_context_bytes,
        report.budget.threshold_bytes,
        report.budget.max_active_records,
        report.checkpoint_count
    );
    for a in &report.arms {
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            a.name,
            fraction(&a.metrics.overall_accuracy),
            fraction(&a.metrics.corrected_facts_accuracy),
            fraction(&a.metrics.retraction_fidelity),
            fraction(&a.metrics.stale_fact_retention),
            fraction(&a.metrics.unaffected_facts_accuracy),
            fraction(&a.metrics.missing_facts_accuracy),
            fraction(&a.metrics.conflict_preservation),
            fraction(&a.metrics.retrieval_coverage),
            a.overhead.peak_context_bytes,
            a.overhead.total_compaction_runs,
            a.overhead.compaction_overhead_ops,
            a.overhead.budget_overflow_events
        )
        .expect("String write");
    }
    text.push_str("\nRetrieval coverage and fixed-reader accuracy remain decoupled. Deterministic controls evaluate reset-every-action versus periodic-threshold and full-history regimes without claiming external LLM benchmark results.\n");
    text
}

// ============================================================================
// Issue #18: Flag-and-Curator vs Direct Working-Agent Writes
// ============================================================================

fn curator_answer_json(ans: &CuratorAnswer) -> String {
    match ans {
        CuratorAnswer::Unknown => "{\"status\":\"unknown\"}".into(),
        CuratorAnswer::SettledValue(v) => {
            format!("{{\"status\":\"settled_value\",\"value\":{}}}", quoted(v))
        }
        CuratorAnswer::ExplicitConflict { values, flagged } => format!(
            "{{\"status\":\"explicit_conflict\",\"values\":{},\"flagged\":{}}}",
            str_array(values),
            flagged
        ),
        CuratorAnswer::PendingFlagged {
            prior_value,
            flag_ids,
        } => format!(
            "{{\"status\":\"pending_flagged\",\"prior_value\":{},\"flag_ids\":{}}}",
            opt_str_json(prior_value),
            str_array(flag_ids)
        ),
    }
}

fn curator_outcome_json(out: &CuratorQueryOutcome) -> String {
    match out {
        CuratorQueryOutcome::Answered(a) => {
            format!(
                "{{\"outcome\":\"answered\",\"answer\":{}}}",
                curator_answer_json(a)
            )
        }
        CuratorQueryOutcome::Unavailable { detail } => {
            format!(
                "{{\"outcome\":\"unavailable\",\"detail\":{}}}",
                quoted(detail)
            )
        }
    }
}

pub fn curator_inputs_json(suite: &CuratorSuite) -> String {
    let cps: Vec<_> = suite
        .checkpoints
        .iter()
        .map(|cp| {
            let raws: Vec<_> = cp
                .raw_sources
                .iter()
                .map(|r| match &r.op {
                    RawSourceOp::Assert { id, key, value } => format!(
                        "{{\"source_id\":{},\"op\":\"assert\",\"id\":{},\"key\":{},\"value\":{}}}",
                        quoted(&r.source_id),
                        quoted(id),
                        quoted(key),
                        quoted(value)
                    ),
                    RawSourceOp::Retract { target_id } => format!(
                        "{{\"source_id\":{},\"op\":\"retract\",\"target_id\":{}}}",
                        quoted(&r.source_id),
                        quoted(target_id)
                    ),
                })
                .collect();
            let writers: Vec<_> = cp
                .writer_observations
                .iter()
                .map(|w| match &w.proposal {
                    WriterProposalOp::Assert { key, value } => format!(
                        "{{\"flag_id\":{},\"writer_id\":{},\"trace_id\":{},\"op\":\"assert\",\"key\":{},\"value\":{}}}",
                        quoted(&w.flag_id),
                        quoted(&w.writer_id),
                        quoted(&w.trace_id),
                        quoted(key),
                        quoted(value)
                    ),
                    WriterProposalOp::Retract { key, target_hint } => format!(
                        "{{\"flag_id\":{},\"writer_id\":{},\"trace_id\":{},\"op\":\"retract\",\"key\":{},\"target_hint\":{}}}",
                        quoted(&w.flag_id),
                        quoted(&w.writer_id),
                        quoted(&w.trace_id),
                        quoted(key),
                        quoted(target_hint)
                    ),
                })
                .collect();
            let qs: Vec<_> = cp
                .queries
                .iter()
                .map(|q| {
                    format!(
                        "{{\"key\":{},\"category\":{}}}",
                        quoted(&q.key),
                        quoted(q.category.as_str())
                    )
                })
                .collect();
            format!(
                "{{\"id\":{},\"curator_tick\":{},\"raw_sources\":[{}],\"writer_observations\":[{}],\"queries\":[{}]}}",
                quoted(&cp.id),
                cp.curator_tick,
                raws.join(","),
                writers.join(","),
                qs.join(",")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.curator-inputs.v1\",\"suite_id\":{},\"checkpoints\":[{}]}}\n",
        quoted(&suite.id),
        cps.join(",\n")
    )
}

pub fn curator_report_json(report: &CuratorReport) -> String {
    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|a| {
            let obs: Vec<_> = a
                .observations
                .iter()
                .map(|o| {
                    format!(
                        "{{\"checkpoint_id\":{},\"curator_tick_ran\":{},\"key\":{},\"category\":{},\"expected\":{},\"observed\":{},\"false_consensus\":{},\"conflict_surfaced\":{},\"correct\":{}}}",
                        quoted(&o.checkpoint_id),
                        o.curator_tick_ran,
                        quoted(&o.key),
                        quoted(o.category.as_str()),
                        curator_answer_json(&o.expected),
                        curator_outcome_json(&o.observed),
                        o.false_consensus,
                        o.conflict_surfaced,
                        o.correct
                    )
                })
                .collect();
            format!(
                "{{\"name\":{},\"architecture_arm\":{},\"metrics\":{{\"overall_accuracy\":{},\"corrected_facts_accuracy\":{},\"retraction_accuracy\":{},\"unaffected_facts_accuracy\":{},\"missing_facts_accuracy\":{},\"disputed_conflict_accuracy\":{},\"contradiction_count\":{},\"false_consensus_count\":{},\"flagged_conflict_surfacing\":{},\"answered_queries\":{},\"unavailable_queries\":{}}},\"stats\":{{\"writer_ops_cost\":{},\"curator_ops_cost\":{},\"curator_runs\":{},\"flags_emitted\":{},\"flags_resolved\":{},\"total_resolution_latency_checkpoints\":{}}},\"observations\":[{}]}}",
                quoted(&a.name),
                quoted(&a.architecture_arm),
                count_json(&a.metrics.overall_accuracy),
                count_json(&a.metrics.corrected_facts_accuracy),
                count_json(&a.metrics.retraction_accuracy),
                count_json(&a.metrics.unaffected_facts_accuracy),
                count_json(&a.metrics.missing_facts_accuracy),
                count_json(&a.metrics.disputed_conflict_accuracy),
                a.metrics.contradiction_count,
                a.metrics.false_consensus_count,
                count_json(&a.metrics.flagged_conflict_surfacing),
                a.metrics.answered_queries,
                a.metrics.unavailable_queries,
                a.stats.writer_ops_cost,
                a.stats.curator_ops_cost,
                a.stats.curator_runs,
                a.stats.flags_emitted,
                a.stats.flags_resolved,
                a.stats.total_resolution_latency_checkpoints,
                obs.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.curator-report.v1\",\"suite_id\":{},\"package_version\":{},\"checkpoint_count\":{},\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        quoted(env!("CARGO_PKG_VERSION")),
        report.checkpoint_count,
        arms.join(",\n")
    )
}

pub fn curator_summary_markdown(report: &CuratorReport) -> String {
    let mut text = format!(
        "# Memory Lab Flag-and-Curator vs Direct Working-Agent Writes Report (Issue #18)\n\nSuite: `{}` | {} checkpoints (opt-in suite; `correction-retraction-v1` unchanged)\n\n| Arm | Overall | Corrected | Retracted | Unaffected | Missing | Contradictions | False Consensus | Conflict Surfacing | Curator Latency (cp) | Curator Ops | Unavail |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id, report.checkpoint_count
    );
    for a in &report.arms {
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            a.name,
            fraction(&a.metrics.overall_accuracy),
            fraction(&a.metrics.corrected_facts_accuracy),
            fraction(&a.metrics.retraction_accuracy),
            fraction(&a.metrics.unaffected_facts_accuracy),
            fraction(&a.metrics.missing_facts_accuracy),
            a.metrics.contradiction_count,
            a.metrics.false_consensus_count,
            fraction(&a.metrics.flagged_conflict_surfacing),
            a.stats.total_resolution_latency_checkpoints,
            a.stats.curator_ops_cost,
            a.metrics.unavailable_queries
        )
        .expect("String write");
    }
    text.push_str("\nNo LangSmith, Notion, Slack, or paid model accounts are required. Unavailable optional model curators remain explicit and never count as a pass. External blog claims are not restated as general lab findings.\n");
    text
}
