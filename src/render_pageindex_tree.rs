//! Deterministic JSON and Markdown renderer for OnixResearch/memory-lab#20
//! (pinned PageIndex hierarchical tree-navigation comparison, default-off).
//! Strictly imperative CLI shell only.

use std::fmt::Write as FmtWrite;

use memory_lab::pageindex_tree::{
    safe_ratio, ArmReport, CostMetrics, ExpectedAnswer, PageIndexReport, PageIndexSuite,
    QueryObservation, ReaderAnswer, ReaderOutcome, SuiteMetrics, VisibleTreeEvent,
    PAGEINDEX_INPUTS_SCHEMA,
};
use memory_lab::Count;

use crate::json_codec::quoted;

fn count_json(c: &Count) -> String {
    format!(
        "{{\"hits\":{},\"total\":{},\"rate\":{}}}",
        c.hits,
        c.total,
        opt_f64_json(safe_ratio(c.hits, c.total), 6)
    )
}

fn fraction(c: &Count) -> String {
    if c.total == 0 {
        "n/a (0 eligible)".into()
    } else {
        format!("{}/{}", c.hits, c.total)
    }
}

fn str_array(items: &[String]) -> String {
    let encoded: Vec<_> = items.iter().map(|s| quoted(s)).collect();
    format!("[{}]", encoded.join(","))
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

fn expected_json(e: &ExpectedAnswer) -> String {
    match e {
        ExpectedAnswer::Unknown => "{\"status\":\"unknown\"}".into(),
        ExpectedAnswer::RetractedAbstain {
            retracted_values,
            retracted_span_ids,
        } => format!(
            "{{\"status\":\"retracted_abstain\",\"retracted_values\":{},\"retracted_span_ids\":{}}}",
            str_array(retracted_values),
            str_array(retracted_span_ids)
        ),
        ExpectedAnswer::Value {
            value,
            valid_span_ids,
            superseded_values,
        } => format!(
            "{{\"status\":\"value\",\"value\":{},\"valid_span_ids\":{},\"superseded_values\":{}}}",
            quoted(value),
            str_array(valid_span_ids),
            str_array(superseded_values)
        ),
        ExpectedAnswer::Conflict {
            values,
            valid_span_ids,
        } => format!(
            "{{\"status\":\"conflict\",\"values\":{},\"valid_span_ids\":{}}}",
            str_array(values),
            str_array(valid_span_ids)
        ),
    }
}

fn outcome_json(o: &ReaderOutcome) -> String {
    match o {
        ReaderOutcome::Answered { answer, citations } => {
            let ans_json = match answer {
                ReaderAnswer::Unknown => "{\"status\":\"unknown\"}".into(),
                ReaderAnswer::RetractedAbstain => "{\"status\":\"retracted_abstain\"}".into(),
                ReaderAnswer::Value(v) => {
                    format!("{{\"status\":\"value\",\"value\":{}}}", quoted(v))
                }
                ReaderAnswer::Conflict(vs) => {
                    format!("{{\"status\":\"conflict\",\"values\":{}}}", str_array(vs))
                }
            };
            let cites: Vec<_> = citations
                .iter()
                .map(|c| {
                    format!(
                        "{{\"span_id\":{},\"revision\":{},\"scope\":{},\"source_id\":{}}}",
                        quoted(&c.span_id),
                        c.revision,
                        quoted(&c.scope),
                        quoted(&c.source_id)
                    )
                })
                .collect();
            format!(
                "{{\"outcome\":\"answered\",\"answer\":{},\"citations\":[{}]}}",
                ans_json,
                cites.join(",")
            )
        }
        ReaderOutcome::BudgetExhausted { detail } => format!(
            "{{\"outcome\":\"budget_exhausted\",\"detail\":{}}}",
            quoted(detail)
        ),
        ReaderOutcome::UnavailableExternalRuntime { detail } => format!(
            "{{\"outcome\":\"unavailable_external_runtime\",\"detail\":{}}}",
            quoted(detail)
        ),
    }
}

fn span_json(r: &memory_lab::pageindex_tree::DocumentSpanRecord) -> String {
    format!(
        "{{\"span_id\":{},\"doc_id\":{},\"chapter_id\":{},\"section_id\":{},\"revision\":{},\"scope\":{},\"topic_key\":{},\"tokens\":{},\"bytes\":{},\"status\":{},\"entities\":{},\"cross_ref_sections\":{},\"supersedes\":{},\"text\":{}}}",
        quoted(&r.span_id),
        quoted(&r.doc_id),
        quoted(&r.chapter_id),
        quoted(&r.section_id),
        r.revision,
        quoted(&r.scope),
        quoted(&r.topic_key),
        r.tokens,
        r.bytes,
        quoted(r.status.as_str()),
        str_array(&r.entities),
        str_array(&r.cross_ref_sections),
        str_array(&r.supersedes),
        quoted(&r.text)
    )
}

pub fn pageindex_tree_inputs_json(suite: &PageIndexSuite) -> String {
    let frozen_spans: Vec<_> = suite.frozen.corpus.iter().map(span_json).collect();
    let frozen_qs: Vec<_> = suite
        .frozen
        .queries
        .iter()
        .map(|q| {
            format!(
                "{{\"query_id\":{},\"case_kind\":{},\"topic_hint\":{},\"target_scope\":{},\"query_entities\":{},\"total_token_budget\":{},\"max_leaf_spans\":{},\"max_bytes\":{},\"question_text\":{}}}",
                quoted(&q.visible.query_id),
                quoted(q.case_kind.as_str()),
                quoted(&q.visible.topic_hint),
                quoted(&q.visible.target_scope),
                str_array(&q.visible.query_entities),
                q.visible.total_token_budget,
                q.visible.max_leaf_spans,
                q.visible.max_bytes,
                quoted(&q.visible.question_text)
            )
        })
        .collect();

    let changing_cps: Vec<_> = suite
        .changing
        .checkpoints
        .iter()
        .map(|cp| {
            let evs: Vec<_> = cp
                .events
                .iter()
                .map(|ev| match ev {
                    VisibleTreeEvent::InsertSpan(r) => {
                        format!("{{\"op\":\"insert_span\",\"span\":{}}}", span_json(r))
                    }
                    VisibleTreeEvent::SupersedeSpan {
                        old_span_id,
                        new_span,
                    } => format!(
                        "{{\"op\":\"supersede_span\",\"old_span_id\":{},\"new_span\":{}}}",
                        quoted(old_span_id),
                        span_json(new_span)
                    ),
                    VisibleTreeEvent::RetractSpan { span_id, reason } => format!(
                        "{{\"op\":\"retract_span\",\"span_id\":{},\"reason\":{}}}",
                        quoted(span_id),
                        quoted(reason)
                    ),
                })
                .collect();
            let qs: Vec<_> = cp
                .queries
                .iter()
                .map(|q| {
                    format!(
                        "{{\"query_id\":{},\"case_kind\":{},\"topic_hint\":{},\"target_scope\":{},\"query_entities\":{},\"total_token_budget\":{},\"max_leaf_spans\":{},\"max_bytes\":{},\"question_text\":{}}}",
                        quoted(&q.visible.query_id),
                        quoted(q.case_kind.as_str()),
                        quoted(&q.visible.topic_hint),
                        quoted(&q.visible.target_scope),
                        str_array(&q.visible.query_entities),
                        q.visible.total_token_budget,
                        q.visible.max_leaf_spans,
                        q.visible.max_bytes,
                        quoted(&q.visible.question_text)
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
        "{{\"schema\":{},\"suite_id\":{},\"seed\":{},\"frozen\":{{\"id\":{},\"corpus\":[{}],\"queries\":[{}]}},\"changing\":{{\"id\":{},\"checkpoints\":[{}]}}}}
",
        quoted(PAGEINDEX_INPUTS_SCHEMA),
        quoted(&suite.id),
        suite.seed,
        quoted(&suite.frozen.id),
        frozen_spans.join(",\n"),
        frozen_qs.join(",\n"),
        quoted(&suite.changing.id),
        changing_cps.join(",\n")
    )
}

fn metrics_json(m: &SuiteMetrics) -> String {
    format!(
        "{{\"answer_accuracy\":{},\"grounded_accuracy\":{},\"citation_validity\":{},\"retrieval_recall\":{},\"retrieval_full_coverage\":{},\"stale_evidence_delivered\":{},\"wrong_scope_delivered\":{},\"stale_leakage\":{},\"correction_refresh\":{},\"retraction_abstention\":{},\"preservation\":{},\"missing_abstention\":{},\"section_disambiguation\":{},\"budget_compliant_queries\":{}}}",
        count_json(&m.answer_accuracy),
        count_json(&m.grounded_accuracy),
        count_json(&m.citation_validity),
        count_json(&m.retrieval_recall),
        count_json(&m.retrieval_full_coverage),
        count_json(&m.stale_evidence_delivered),
        count_json(&m.wrong_scope_delivered),
        count_json(&m.stale_leakage),
        count_json(&m.correction_refresh),
        count_json(&m.retraction_abstention),
        count_json(&m.preservation),
        count_json(&m.missing_abstention),
        count_json(&m.section_disambiguation),
        count_json(&m.budget_compliant_queries),
    )
}

fn costs_json(c: &CostMetrics) -> String {
    format!(
        "{{\"total_token_budget_sum\":{},\"navigation_tokens_charged\":{},\"retrieval_tokens_delivered\":{},\"total_tokens_used\":{},\"avg_navigation_token_share\":{},\"index_build_ops\":{},\"update_tombstone_ops\":{},\"query_traversal_ops\":{},\"tree_nodes_visited\":{},\"tree_branches_pruned\":{},\"chunks_scanned\":{},\"graph_hops_executed\":{},\"budget_violations\":{}}}",
        c.total_token_budget_sum,
        c.navigation_tokens_charged,
        c.retrieval_tokens_delivered,
        c.total_tokens_used,
        opt_f64_json(c.avg_navigation_token_share, 6),
        c.index_build_ops,
        c.update_tombstone_ops,
        c.query_traversal_ops,
        c.tree_nodes_visited,
        c.tree_branches_pruned,
        c.chunks_scanned,
        c.graph_hops_executed,
        c.budget_violations
    )
}

fn obs_json(o: &QueryObservation) -> String {
    let reader_digest = match &o.reader_visible_digest_sha256 {
        Some(d) => quoted(d),
        None => "null".into(),
    };
    format!(
        "{{\"suite_kind\":{},\"checkpoint_id\":{},\"query_id\":{},\"case_kind\":{},\"retriever_visible_digest_sha256\":{},\"reader_visible_digest_sha256\":{},\"delivered_span_ids\":{},\"total_token_budget\":{},\"navigation_tokens_charged\":{},\"retrieval_tokens_delivered\":{},\"total_tokens_used\":{},\"budget_compliant\":{},\"expected\":{},\"observed\":{},\"answer_correct\":{},\"citations_all_valid\":{},\"citation_failure_reasons\":{},\"grounded_correct\":{},\"stale_leaked\":{},\"attribution\":{}}}",
        quoted(&o.suite_kind),
        quoted(&o.checkpoint_id),
        quoted(&o.query_id),
        quoted(&o.case_kind),
        quoted(&o.retriever_visible_digest_sha256),
        reader_digest,
        str_array(&o.delivered_span_ids),
        o.total_token_budget,
        o.navigation_tokens_charged,
        o.retrieval_tokens_delivered,
        o.total_tokens_used,
        o.budget_compliant,
        expected_json(&o.expected_answer),
        outcome_json(&o.observed_outcome),
        o.answer_correct,
        o.citations_all_valid,
        str_array(&o.citation_failure_reasons),
        o.grounded_correct,
        o.stale_leaked,
        quoted(o.attribution.as_str())
    )
}

fn arm_json(a: &ArmReport) -> String {
    let obs: Vec<_> = a.observations.iter().map(obs_json).collect();
    format!(
        "{{\"name\":{},\"family\":{},\"execution_boundary\":{},\"uses_tree_index\":{},\"retraction_aware\":{},\"charges_navigation_tokens\":{},\"reader_model_id\":{},\"frozen_metrics\":{},\"frozen_costs\":{},\"changing_metrics\":{},\"changing_costs\":{},\"observations\":[{}]}}",
        quoted(&a.metadata.name),
        quoted(&a.metadata.family),
        quoted(a.metadata.execution_boundary.as_str()),
        a.metadata.uses_tree_index,
        a.metadata.retraction_aware,
        a.metadata.charges_navigation_tokens,
        quoted(&a.reader_model_id),
        metrics_json(&a.frozen_metrics),
        costs_json(&a.frozen_costs),
        metrics_json(&a.changing_metrics),
        costs_json(&a.changing_costs),
        obs.join(",\n")
    )
}

pub fn pageindex_tree_report_json(report: &PageIndexReport) -> String {
    let uref = &report.upstream_reference;
    let arms: Vec<_> = report.arms.iter().map(arm_json).collect();
    let ncs: Vec<_> = report
        .negative_controls
        .iter()
        .map(|nc| {
            format!(
                "{{\"control_id\":{},\"fault_injected\":{},\"detected_and_rejected\":{},\"observed_detail\":{}}}",
                quoted(&nc.control_id),
                quoted(&nc.fault_injected),
                nc.detected_and_rejected,
                quoted(&nc.observed_detail)
            )
        })
        .collect();

    format!(
        "{{\"schema\":{},\"suite_id\":{},\"seed\":{},\"package_version\":{},\"default_off_harness\":{},\"opt_in_enabled\":{},\"physical_telemetry_status\":{},\"reader_model_id\":{},\"upstream_reference\":{{\"repo\":{},\"x_post_date\":{},\"x_post_id\":{},\"x_post_url\":{},\"claimed_financebench\":{},\"claim_status\":{},\"non_gating_upstream_claims\":{}}},\"frozen_visible_digest_sha256\":{},\"changing_visible_digest_sha256\":{},\"arms\":[{}],\"negative_controls\":[{}]}}\n",
        quoted(&report.schema),
        quoted(&report.suite_id),
        report.seed,
        quoted(env!("CARGO_PKG_VERSION")),
        report.default_off_harness,
        report.opt_in_enabled,
        quoted(&report.physical_telemetry_status),
        quoted(&report.reader_model_id),
        quoted(&uref.repo),
        quoted(&uref.x_post_date),
        quoted(&uref.x_post_id),
        quoted(&uref.x_post_url),
        quoted(&uref.claimed_financebench),
        quoted(&uref.claim_status),
        uref.non_gating_upstream_claims,
        quoted(&report.frozen_visible_digest_sha256),
        quoted(&report.changing_visible_digest_sha256),
        arms.join(",\n"),
        ncs.join(",\n")
    )
}

pub fn pageindex_tree_summary_markdown(report: &PageIndexReport) -> String {
    let mut md = String::new();
    let uref = &report.upstream_reference;

    writeln!(
        md,
        "# Pinned PageIndex Tree-Navigation vs Lexical, Vector & Graph Baselines (#20)\n"
    )
    .expect("String write");
    writeln!(
        md,
        "- Suite: `{}` (seed `{}`; `default_off_harness={}`, `opt_in_enabled={}`)",
        report.suite_id, report.seed, report.default_off_harness, report.opt_in_enabled
    )
    .expect("String write");
    writeln!(
        md,
        "- Related work: `{}` (X post `{}` `{}`; claimed FinanceBench `{}` — `{}`)",
        uref.repo, uref.x_post_date, uref.x_post_id, uref.claimed_financebench, uref.claim_status
    )
    .expect("String write");
    writeln!(
        md,
        "- Matched reader: `{}` | Physical telemetry: `{}`",
        report.reader_model_id, report.physical_telemetry_status
    )
    .expect("String write");
    writeln!(
        md,
        "- Visible-input SHA-256 digests: frozen=`{}` | changing=`{}`\n",
        report.frozen_visible_digest_sha256, report.changing_visible_digest_sha256
    )
    .expect("String write");

    writeln!(
        md,
        "## Frozen Long-Document Multi-Section Retrieval\n\n\
         | Arm | Boundary | Grounded Acc | Answer Acc | Recall | Section Disambig | Cite Valid | Nav Tokens | Leaf Tokens | Total / Budget | Violations |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for arm in &report.arms {
        let m = &arm.frozen_metrics;
        let c = &arm.frozen_costs;
        writeln!(
            md,
            "| `{}` | `{}` | {} | {} | {} | {} | {} | {} | {} | {}/{} | {} |",
            arm.metadata.name,
            arm.metadata.execution_boundary.as_str(),
            fraction(&m.grounded_accuracy),
            fraction(&m.answer_accuracy),
            fraction(&m.retrieval_recall),
            fraction(&m.section_disambiguation),
            fraction(&m.citation_validity),
            c.navigation_tokens_charged,
            c.retrieval_tokens_delivered,
            c.total_tokens_used,
            c.total_token_budget_sum,
            c.budget_violations
        )
        .expect("String write");
    }

    writeln!(
        md,
        "\n## Changing-Evidence (Correction + Retraction) Suite\n\n\
         | Arm | Grounded Acc | Answer Acc | Corr Refresh | Retract Abstain | Stale Leakage | Preservation | Cite Valid | Nav Tokens | Leaf Tokens | Total / Budget |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for arm in &report.arms {
        let m = &arm.changing_metrics;
        let c = &arm.changing_costs;
        writeln!(
            md,
            "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} | {}/{} |",
            arm.metadata.name,
            fraction(&m.grounded_accuracy),
            fraction(&m.answer_accuracy),
            fraction(&m.correction_refresh),
            fraction(&m.retraction_abstention),
            fraction(&m.stale_leakage),
            fraction(&m.preservation),
            fraction(&m.citation_validity),
            c.navigation_tokens_charged,
            c.retrieval_tokens_delivered,
            c.total_tokens_used,
            c.total_token_budget_sum
        )
        .expect("String write");
    }

    writeln!(
        md,
        "\n## Traversal & Index Accounting\n\n\
         | Arm | Suite | Tree Nodes Visited | Branches Pruned | Chunks Scanned | Graph Hops | Build Ops | Update/Tombstone Ops | Traversal Ops |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for arm in &report.arms {
        for (label, c) in [
            ("frozen", &arm.frozen_costs),
            ("changing", &arm.changing_costs),
        ] {
            writeln!(
                md,
                "| `{}` | `{}` | {} | {} | {} | {} | {} | {} | {} |",
                arm.metadata.name,
                label,
                c.tree_nodes_visited,
                c.tree_branches_pruned,
                c.chunks_scanned,
                c.graph_hops_executed,
                c.index_build_ops,
                c.update_tombstone_ops,
                c.query_traversal_ops
            )
            .expect("String write");
        }
    }

    writeln!(
        md,
        "\n## Executable Negative Controls\n\n\
         | Control | Detected | Detail |\n\
         | --- | --- | --- |"
    )
    .expect("String write");
    for nc in &report.negative_controls {
        writeln!(
            md,
            "| `{}` | `{}` | {} |",
            nc.control_id, nc.detected_and_rejected, nc.observed_detail
        )
        .expect("String write");
    }

    md.push_str("\nZero denominators are reported as `n/a (0 eligible)`, never 100%. Navigation tokens are explicitly charged against the shared per-query `total_token_budget` (`navigation_tokens_charged + retrieval_tokens_delivered <= total_token_budget`). `VectifyAI/PageIndex`'s `98.7%` FinanceBench figure is strictly `unverified_non_gating`. Live external LLM tree navigation remains explicitly separated as `unavailable_external_runtime` and emits no physical hardware/API telemetry (`unavailable`). A run is complete only when `COMPLETE` is present.\n");
    md
}
