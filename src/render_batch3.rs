//! Deterministic JSON and Markdown renderers for batch-3 evaluation suites
//! (#11 Graphiti+Relate, #13 Memento, #14 Meta RAM, #16 Memorilla, #17 Cognee).
//! Strictly imperative CLI shell only.

use std::fmt::Write as FmtWrite;

use memory_lab::cognee_adapter::{CogneeReport, CogneeSuite};
use memory_lab::graphiti_adapter::{EpisodeCitation, GraphitiReport, GraphitiSuite};
use memory_lab::memento_casebank::{MementoReport, MementoSuite};
use memory_lab::memorilla_adapter::{MemorillaReport, MemorillaSuite};
use memory_lab::meta_ram::{MetaRamReport, MetaRamSuite, RamAttributionDecomposition};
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

fn opt_u64_json(opt: Option<u64>) -> String {
    match opt {
        Some(v) => v.to_string(),
        None => "null".into(),
    }
}

fn answer_json(answer: &Answer) -> String {
    let (status, values) = match answer {
        Answer::Unknown => ("unknown", Vec::new()),
        Answer::Value(v) => ("value", vec![quoted(v)]),
        Answer::Conflict(vs) => ("conflict", vs.iter().map(|v| quoted(v)).collect()),
    };
    format!(
        "{{\"status\":{},\"values\":[{}]}}",
        quoted(status),
        values.join(",")
    )
}

fn opt_answer_json(opt: &Option<Answer>) -> String {
    match opt {
        Some(a) => answer_json(a),
        None => "null".into(),
    }
}

fn citation_json(c: &EpisodeCitation) -> String {
    format!(
        "{{\"episode_id\":{},\"assertion_id\":{},\"valid_from_epoch\":{},\"invalid_at_epoch\":{}}}",
        quoted(&c.episode_id),
        quoted(&c.assertion_id),
        c.valid_from_epoch,
        opt_u64_json(c.invalid_at_epoch)
    )
}

// ============================================================================
// Issue #11: Pinned Graphiti + Relate comparison
// ============================================================================

pub fn graphiti_inputs_json(suite: &GraphitiSuite) -> String {
    let screen: Vec<_> = suite
        .relate_compatibility_screen
        .iter()
        .map(|s| {
            format!(
                "{{\"statement_id\":{},\"category\":{},\"graphiti_surface\":{},\"neo4j_status\":{},\"relate_status\":{},\"patched_graphiti\":{}}}",
                quoted(&s.statement_id),
                quoted(&s.category),
                quoted(&s.graphiti_surface),
                quoted(s.neo4j_status.as_str()),
                quoted(s.relate_status.as_str()),
                s.patched_graphiti
            )
        })
        .collect();
    let cps: Vec<_> = suite
        .checkpoints
        .iter()
        .map(|cp| {
            let qs: Vec<_> = cp
                .queries
                .iter()
                .map(|q| {
                    format!(
                        "{{\"query_id\":{},\"family\":{},\"kind\":{},\"key\":{},\"as_of_knowledge_epoch\":{},\"context_budget_bytes\":{}}}",
                        quoted(&q.query_id),
                        quoted(q.family.as_str()),
                        quoted(q.kind.as_str()),
                        quoted(&q.key),
                        opt_u64_json(q.as_of_knowledge_epoch),
                        q.context_budget_bytes
                    )
                })
                .collect();
            format!(
                "{{\"id\":{},\"epoch\":{},\"event_count\":{},\"queries\":[{}]}}",
                quoted(&cp.id),
                cp.epoch,
                cp.events.len(),
                qs.join(",")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.graphiti-adapter-inputs.v1\",\"suite_id\":{},\"reader_policy_id\":{},\"context_budget_bytes\":{},\"relate_compatibility_screen\":[{}],\"checkpoints\":[{}]}}\n",
        quoted(&suite.id),
        quoted(&suite.reader_policy_id),
        suite.context_budget_bytes,
        screen.join(",\n"),
        cps.join(",\n")
    )
}

pub fn graphiti_report_json(report: &GraphitiReport) -> String {
    let screen: Vec<_> = report
        .relate_compatibility_screen
        .iter()
        .map(|s| {
            format!(
                "{{\"statement_id\":{},\"category\":{},\"graphiti_surface\":{},\"template\":{},\"neo4j_status\":{},\"relate_status\":{},\"patched_graphiti\":{},\"detail\":{}}}",
                quoted(&s.statement_id),
                quoted(&s.category),
                quoted(&s.graphiti_surface),
                quoted(&s.template),
                quoted(s.neo4j_status.as_str()),
                quoted(s.relate_status.as_str()),
                s.patched_graphiti,
                quoted(&s.detail)
            )
        })
        .collect();

    let diffs: Vec<_> = report
        .neo4j_vs_relate_diff
        .iter()
        .map(|d| {
            format!(
                "{{\"checkpoint_id\":{},\"query_id\":{},\"neo4j_outcome_tag\":{},\"relate_outcome_tag\":{},\"answer_equal\":{},\"citations_equal\":{},\"retrieval_order_equal\":{},\"traced_statement_id\":{},\"explanation\":{}}}",
                quoted(&d.checkpoint_id),
                quoted(&d.query_id),
                quoted(&d.neo4j_outcome_tag),
                quoted(&d.relate_outcome_tag),
                d.answer_equal,
                d.citations_equal,
                d.retrieval_order_equal,
                opt_str_json(&d.traced_statement_id),
                quoted(&d.explanation)
            )
        })
        .collect();

    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|arm| {
            let d = &arm.descriptor;
            let c = &d.capabilities;
            let m = &arm.metrics;
            let tc = &m.total_stage_costs;
            let obs: Vec<_> = arm
                .observations
                .iter()
                .map(|o| {
                    let exp_c: Vec<_> = o.expected_citations.iter().map(citation_json).collect();
                    let obs_c: Vec<_> = o.observed_citations.iter().map(citation_json).collect();
                    format!(
                        "{{\"checkpoint_id\":{},\"epoch\":{},\"query_id\":{},\"family\":{},\"kind\":{},\"visible_input_digest_sha256\":{},\"expected\":{},\"expected_citations\":[{}],\"outcome_tag\":{},\"observed_answer\":{},\"observed_citations\":[{}],\"retrieval_order\":{},\"observed_backend_state\":{},\"semantic_mismatch_note\":{},\"evidence_covered\":{},\"citations_valid\":{},\"reader_correct\":{},\"grounded_correct\":{},\"stage_costs\":{{\"ingestion_ops\":{},\"maintenance_ops\":{},\"retrieval_ops\":{},\"translation_ops\":{},\"reader_ops\":{},\"model_calls\":{},\"failed_and_retried_ops\":{}}}}}",
                        quoted(&o.checkpoint_id),
                        o.epoch,
                        quoted(&o.query_id),
                        quoted(o.family.as_str()),
                        quoted(o.kind.as_str()),
                        quoted(&o.visible_input_digest_sha256),
                        answer_json(&o.expected),
                        exp_c.join(","),
                        quoted(&o.outcome_tag),
                        opt_answer_json(&o.observed_answer),
                        obs_c.join(","),
                        str_array(&o.retrieval_order),
                        quoted(&o.observed_backend_state),
                        opt_str_json(&o.semantic_mismatch_note),
                        o.evidence_covered,
                        o.citations_valid,
                        o.reader_correct,
                        o.grounded_correct,
                        o.stage_costs.ingestion_ops,
                        o.stage_costs.maintenance_ops,
                        o.stage_costs.retrieval_ops,
                        o.stage_costs.translation_ops,
                        o.stage_costs.reader_ops,
                        o.stage_costs.model_calls,
                        o.stage_costs.failed_and_retried_ops
                    )
                })
                .collect();

            format!(
                "{{\"arm_name\":{},\"condition_label\":{},\"execution_mode\":{},\"graphiti_repo\":{},\"graphiti_commit\":{},\"backend_engine\":{},\"backend_version\":{},\"backend_commit\":{},\"store_mode\":{},\"server_flags\":{},\"bolt_uri\":{},\"ingestion_mode\":{},\"model_id\":{},\"prompt_revision\":{},\"query_policy\":{},\"adapter_revision\":{},\"derived_group_id\":{},\"group_id_is_caller_authorization\":{},\"isolated_state_id\":{},\"capabilities\":{{\"authored_ingestion\":{},\"model_extraction\":{},\"episode_deletion\":{},\"assertion_retraction\":{},\"conflict_preservation\":{},\"temporal_filtering\":{},\"provenance\":{},\"historical_knowledge_queries\":{}}},\"metrics\":{{\"grounded_accuracy\":{},\"reader_accuracy\":{},\"evidence_coverage\":{},\"citation_validity\":{},\"refresh\":{},\"preservation\":{},\"stale\":{},\"answered_count\":{},\"unsupported_count\":{},\"unavailable_count\":{},\"failed_count\":{},\"timed_out_count\":{},\"incomplete_count\":{},\"semantic_mismatch_count\":{},\"total_stage_costs\":{{\"ingestion_ops\":{},\"maintenance_ops\":{},\"retrieval_ops\":{},\"translation_ops\":{},\"reader_ops\":{},\"model_calls\":{},\"failed_and_retried_ops\":{}}}}},\"observations\":[{}]}}",
                quoted(&d.arm_name),
                quoted(&d.condition_label),
                quoted(d.execution_mode.as_str()),
                quoted(&d.graphiti_repo),
                quoted(&d.graphiti_commit),
                quoted(&d.backend_engine),
                quoted(&d.backend_version),
                opt_str_json(&d.backend_commit),
                quoted(&d.store_mode),
                str_array(&d.server_flags),
                quoted(&d.bolt_uri),
                quoted(&d.ingestion_mode),
                quoted(&d.model_id),
                quoted(&d.prompt_revision),
                quoted(&d.query_policy),
                quoted(&d.adapter_revision),
                quoted(&d.derived_group_id),
                d.group_id_is_caller_authorization,
                quoted(&d.isolated_state_id),
                quoted(c.authored_ingestion.as_str()),
                quoted(c.model_extraction.as_str()),
                quoted(c.episode_deletion.as_str()),
                quoted(c.assertion_retraction.as_str()),
                quoted(c.conflict_preservation.as_str()),
                quoted(c.temporal_filtering.as_str()),
                quoted(c.provenance.as_str()),
                quoted(c.historical_knowledge_queries.as_str()),
                count_json(&m.grounded_accuracy),
                count_json(&m.reader_accuracy),
                count_json(&m.evidence_coverage),
                count_json(&m.citation_validity),
                count_json(&m.refresh),
                count_json(&m.preservation),
                count_json(&m.stale),
                m.answered_count,
                m.unsupported_count,
                m.unavailable_count,
                m.failed_count,
                m.timed_out_count,
                m.incomplete_count,
                m.semantic_mismatch_count,
                tc.ingestion_ops,
                tc.maintenance_ops,
                tc.retrieval_ops,
                tc.translation_ops,
                tc.reader_ops,
                tc.model_calls,
                tc.failed_and_retried_ops,
                obs.join(",\n")
            )
        })
        .collect();

    format!(
        "{{\"schema\":\"memory-lab.graphiti-adapter-report.v1\",\"suite_id\":{},\"reader_policy_id\":{},\"context_budget_bytes\":{},\"checkpoint_count\":{},\"query_count\":{},\"live_runtime_executed\":{},\"physical_telemetry_status\":{},\"zep_paper_claim_disclosure\":{},\"ranks_memory_systems_from_backend_swap\":{},\"relate_compatibility_screen\":[{}],\"neo4j_vs_relate_diff\":[{}],\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        quoted(&report.reader_policy_id),
        report.context_budget_bytes,
        report.checkpoint_count,
        report.query_count,
        report.live_runtime_executed,
        quoted(&report.physical_telemetry_status),
        quoted(&report.zep_paper_claim_disclosure),
        report.ranks_memory_systems_from_backend_swap,
        screen.join(",\n"),
        diffs.join(",\n"),
        arms.join(",\n")
    )
}

pub fn graphiti_summary_markdown(report: &GraphitiReport) -> String {
    let mut text = format!(
        "# Pinned Graphiti Temporal-Graph & Relate Swap Report (#11)\n\nSuite: `{}`; {} checkpoints, {} queries.\n\nLive external runtime executed: `{}`.\nPhysical telemetry: `{}`.\nRanks memory systems from backend swap: `{}`.\nDisclosure: {}\n\n## Arms\n\n| Arm | Condition | Mode | Grounded | Reader | Coverage | Citations | Unsupported | Unavailable | Mismatches | Model Calls |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.checkpoint_count,
        report.query_count,
        report.live_runtime_executed,
        report.physical_telemetry_status,
        report.ranks_memory_systems_from_backend_swap,
        report.zep_paper_claim_disclosure
    );
    for arm in &report.arms {
        let d = &arm.descriptor;
        let m = &arm.metrics;
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            d.arm_name,
            d.condition_label,
            d.execution_mode.as_str(),
            fraction(&m.grounded_accuracy),
            fraction(&m.reader_accuracy),
            fraction(&m.evidence_coverage),
            fraction(&m.citation_validity),
            m.unsupported_count,
            m.unavailable_count,
            m.semantic_mismatch_count,
            m.total_stage_costs.model_calls
        )
        .expect("String write");
    }

    text.push_str("\n## Relate per-statement compatibility screening (unpatched Graphiti)\n\n| Statement | Category | Neo4j | Relate | Patched |\n| --- | --- | --- | --- | --- |\n");
    for s in &report.relate_compatibility_screen {
        writeln!(
            text,
            "| {} | {} | {} | {} | {} |",
            s.statement_id,
            s.category,
            s.neo4j_status.as_str(),
            s.relate_status.as_str(),
            s.patched_graphiti
        )
        .expect("String write");
    }

    text.push_str("\n## Graphiti-on-Neo4j vs Graphiti-on-Relate observation diff\n\n| Query | Answer Equal | Citations Equal | Order Equal | Traced Statement |\n| --- | --- | --- | --- | --- |\n");
    for d in &report.neo4j_vs_relate_diff {
        writeln!(
            text,
            "| {} | {} | {} | {} | {} |",
            d.query_id,
            d.answer_equal,
            d.citations_equal,
            d.retrieval_order_equal,
            d.traced_statement_id.as_deref().unwrap_or("none")
        )
        .expect("String write");
    }
    text
}

// ============================================================================
// Issue #13: Pinned Memento case-bank comparison
// ============================================================================

pub fn memento_inputs_json(suite: &MementoSuite) -> String {
    let cps: Vec<_> = suite
        .checkpoints
        .iter()
        .map(|cp| {
            let qs: Vec<_> = cp
                .queries
                .iter()
                .map(|q| {
                    format!(
                        "{{\"query_id\":{},\"family\":{},\"kind\":{},\"key\":{},\"query_tokens\":{},\"as_of_epoch\":{},\"context_budget_bytes\":{}}}",
                        quoted(&q.query_id),
                        quoted(q.family.as_str()),
                        quoted(q.kind.as_str()),
                        quoted(&q.key),
                        str_array(&q.query_tokens),
                        opt_u64_json(q.as_of_epoch),
                        q.context_budget_bytes
                    )
                })
                .collect();
            format!(
                "{{\"id\":{},\"epoch\":{},\"event_count\":{},\"queries\":[{}]}}",
                quoted(&cp.id),
                cp.epoch,
                cp.events.len(),
                qs.join(",")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.memento-casebank-inputs.v1\",\"suite_id\":{},\"opt_in_default_off\":{},\"reader_policy_id\":{},\"context_budget_bytes\":{},\"checkpoints\":[{}]}}\n",
        quoted(&suite.id),
        suite.opt_in_default_off,
        quoted(&suite.reader_policy_id),
        suite.context_budget_bytes,
        cps.join(",\n")
    )
}

pub fn memento_report_json(report: &MementoReport) -> String {
    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|arm| {
            let d = &arm.descriptor;
            let c = &d.capabilities;
            let m = &arm.metrics;
            let tc = &m.total_stage_costs;
            let obs: Vec<_> = arm
                .observations
                .iter()
                .map(|o| {
                    let sc = &o.stage_costs;
                    format!(
                        "{{\"checkpoint_id\":{},\"epoch\":{},\"query_id\":{},\"family\":{},\"kind\":{},\"visible_input_digest_sha256\":{},\"expected\":{},\"outcome_tag\":{},\"observed_answer\":{},\"retrieved_case_ids\":{},\"withdrawn_claim_resurfaced\":{},\"resurfaced_assertion_ids\":{},\"reader_correct\":{},\"grounded_correct\":{},\"stage_costs\":{{\"case_write_ops\":{},\"embedding_encode_ops\":{},\"similarity_read_ops\":{},\"reader_ops\":{},\"failed_and_retried_ops\":{}}}}}",
                        quoted(&o.checkpoint_id),
                        o.epoch,
                        quoted(&o.query_id),
                        quoted(o.family.as_str()),
                        quoted(o.kind.as_str()),
                        quoted(&o.visible_input_digest_sha256),
                        answer_json(&o.expected),
                        quoted(&o.outcome_tag),
                        opt_answer_json(&o.observed_answer),
                        str_array(&o.retrieved_case_ids),
                        o.withdrawn_claim_resurfaced,
                        str_array(&o.resurfaced_assertion_ids),
                        o.reader_correct,
                        o.grounded_correct,
                        sc.case_write_ops,
                        sc.embedding_encode_ops,
                        sc.similarity_read_ops,
                        sc.reader_ops,
                        sc.failed_and_retried_ops
                    )
                })
                .collect();
            format!(
                "{{\"arm_name\":{},\"execution_mode\":{},\"opt_in_default_off\":{},\"upstream_repo\":{},\"pinned_commit\":{},\"inspected_surface\":{},\"encoder_id\":{},\"retrieval_policy\":{},\"top_k\":{},\"adapter_revision\":{},\"capabilities\":{{\"case_write\":{},\"similarity_read\":{},\"case_retraction_or_deletion\":{},\"conflict_old_case_vs_later_correction\":{},\"unaffected_fact_query\":{},\"temporal_query\":{},\"parametric_q_function_retrieval\":{}}},\"metrics\":{{\"grounded_accuracy\":{},\"reader_accuracy\":{},\"refresh\":{},\"preservation\":{},\"stale\":{},\"withdrawn_claim_resurfaced\":{},\"answered_count\":{},\"unsupported_count\":{},\"unavailable_count\":{},\"total_stage_costs\":{{\"case_write_ops\":{},\"embedding_encode_ops\":{},\"similarity_read_ops\":{},\"reader_ops\":{},\"failed_and_retried_ops\":{}}}}},\"observations\":[{}]}}",
                quoted(&d.arm_name),
                quoted(d.execution_mode.as_str()),
                d.opt_in_default_off,
                quoted(&d.upstream_repo),
                quoted(&d.pinned_commit),
                quoted(&d.inspected_surface),
                quoted(&d.encoder_id),
                quoted(&d.retrieval_policy),
                d.top_k,
                quoted(&d.adapter_revision),
                quoted(c.case_write.as_str()),
                quoted(c.similarity_read.as_str()),
                quoted(c.case_retraction_or_deletion.as_str()),
                quoted(c.conflict_old_case_vs_later_correction.as_str()),
                quoted(c.unaffected_fact_query.as_str()),
                quoted(c.temporal_query.as_str()),
                quoted(c.parametric_q_function_retrieval.as_str()),
                count_json(&m.grounded_accuracy),
                count_json(&m.reader_accuracy),
                count_json(&m.refresh),
                count_json(&m.preservation),
                count_json(&m.stale),
                count_json(&m.withdrawn_claim_resurfaced),
                m.answered_count,
                m.unsupported_count,
                m.unavailable_count,
                tc.case_write_ops,
                tc.embedding_encode_ops,
                tc.similarity_read_ops,
                tc.reader_ops,
                tc.failed_and_retried_ops,
                obs.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.memento-casebank-report.v1\",\"suite_id\":{},\"opt_in_default_off\":{},\"reader_policy_id\":{},\"context_budget_bytes\":{},\"checkpoint_count\":{},\"query_count\":{},\"live_runtime_executed\":{},\"physical_telemetry_status\":{},\"upstream_paper_claim_disclosure\":{},\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        report.opt_in_default_off,
        quoted(&report.reader_policy_id),
        report.context_budget_bytes,
        report.checkpoint_count,
        report.query_count,
        report.live_runtime_executed,
        quoted(&report.physical_telemetry_status),
        quoted(&report.upstream_paper_claim_disclosure),
        arms.join(",\n")
    )
}

pub fn memento_summary_markdown(report: &MementoReport) -> String {
    let mut text = format!(
        "# Pinned Memento Case-Bank Comparison Report (#13)\n\nSuite: `{}`; default-off: `{}`; {} checkpoints, {} queries.\n\nLive runtime executed: `{}`.\nPhysical telemetry: `{}`.\nDisclosure: {}\n\n| Arm | Mode | Retrieval Policy | Grounded | Reader | Withdrawn Resurfaced | Unsupported | Unavailable |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.opt_in_default_off,
        report.checkpoint_count,
        report.query_count,
        report.live_runtime_executed,
        report.physical_telemetry_status,
        report.upstream_paper_claim_disclosure
    );
    for arm in &report.arms {
        let d = &arm.descriptor;
        let m = &arm.metrics;
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            d.arm_name,
            d.execution_mode.as_str(),
            d.retrieval_policy,
            fraction(&m.grounded_accuracy),
            fraction(&m.reader_accuracy),
            fraction(&m.withdrawn_claim_resurfaced),
            m.unsupported_count,
            m.unavailable_count
        )
        .expect("String write");
    }
    text
}

// ============================================================================
// Issue #14: Meta RAM Self-Improving Memory attribution
// ============================================================================

fn attribution_json(opt: &Option<RamAttributionDecomposition>) -> String {
    match opt {
        Some(a) => format!(
            "{{\"split\":{},\"total_queries\":{},\"base_hits\":{},\"discovered_harness_only_hits\":{},\"distilled_model_only_hits\":{},\"combined_hits\":{},\"harness_only_delta_hits\":{},\"distilled_only_delta_hits\":{},\"combined_delta_hits\":{},\"interaction_delta_hits\":{}}}",
            quoted(&a.split),
            a.total_queries,
            a.base_hits,
            a.discovered_harness_only_hits,
            a.distilled_model_only_hits,
            a.combined_hits,
            a.harness_only_delta_hits,
            a.distilled_only_delta_hits,
            a.combined_delta_hits,
            a.interaction_delta_hits
        ),
        None => "null".into(),
    }
}

pub fn meta_ram_inputs_json(suite: &MetaRamSuite) -> String {
    let eps: Vec<_> = suite
        .episodes
        .iter()
        .map(|ep| {
            let qs: Vec<_> = ep
                .queries
                .iter()
                .map(|q| {
                    format!(
                        "{{\"query_id\":{},\"family\":{},\"kind\":{},\"key\":{},\"context_budget_bytes\":{}}}",
                        quoted(&q.query_id),
                        quoted(q.family.as_str()),
                        quoted(q.kind.as_str()),
                        quoted(&q.key),
                        q.context_budget_bytes
                    )
                })
                .collect();
            format!(
                "{{\"episode_id\":{},\"family\":{},\"event_count\":{},\"queries\":[{}]}}",
                quoted(&ep.episode_id),
                quoted(ep.family.as_str()),
                ep.events.len(),
                qs.join(",")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.meta-ram-inputs.v1\",\"suite_id\":{},\"reader_policy_id\":{},\"context_budget_bytes\":{},\"episodes\":[{}]}}\n",
        quoted(&suite.id),
        quoted(&suite.reader_policy_id),
        suite.context_budget_bytes,
        eps.join(",\n")
    )
}

pub fn meta_ram_report_json(report: &MetaRamReport) -> String {
    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|arm| {
            let d = &arm.descriptor;
            let m = &arm.metrics;
            let tc = &m.total_phase_costs;
            let obs: Vec<_> = arm
                .observations
                .iter()
                .map(|o| {
                    let pc = &o.phase_costs;
                    format!(
                        "{{\"episode_id\":{},\"query_id\":{},\"family\":{},\"kind\":{},\"visible_input_digest_sha256\":{},\"expected\":{},\"outcome_tag\":{},\"observed_answer\":{},\"cited_assertion_ids\":{},\"citations_valid\":{},\"reader_correct\":{},\"grounded_correct\":{},\"phase_costs\":{{\"discovery_search_ops\":{},\"failed_candidate_harness_ops\":{},\"distillation_training_ops\":{},\"demonstration_retrieval_ops\":{},\"reader_inference_ops\":{}}}}}",
                        quoted(&o.episode_id),
                        quoted(&o.query_id),
                        quoted(o.family.as_str()),
                        quoted(o.kind.as_str()),
                        quoted(&o.visible_input_digest_sha256),
                        answer_json(&o.expected),
                        quoted(&o.outcome_tag),
                        opt_answer_json(&o.observed_answer),
                        str_array(&o.cited_assertion_ids),
                        o.citations_valid,
                        o.reader_correct,
                        o.grounded_correct,
                        pc.discovery_search_ops,
                        pc.failed_candidate_harness_ops,
                        pc.distillation_training_ops,
                        pc.demonstration_retrieval_ops,
                        pc.reader_inference_ops
                    )
                })
                .collect();
            format!(
                "{{\"arm_name\":{},\"execution_mode\":{},\"harness_optimized\":{},\"weights_distilled\":{},\"upstream_repo\":{},\"upstream_pin_status\":{},\"rsi_lab_pairing\":{},\"discovered_skill_id\":{},\"distilled_checkpoint_id\":{},\"metrics\":{{\"overall_grounded\":{},\"overall_reader\":{},\"citation_validity\":{},\"development_grounded\":{},\"selection_grounded\":{},\"final_grounded\":{},\"answered_count\":{},\"unavailable_count\":{},\"total_phase_costs\":{{\"discovery_search_ops\":{},\"failed_candidate_harness_ops\":{},\"distillation_training_ops\":{},\"demonstration_retrieval_ops\":{},\"reader_inference_ops\":{}}}}},\"observations\":[{}]}}",
                quoted(&d.arm_name),
                quoted(d.execution_mode.as_str()),
                d.harness_optimized,
                d.weights_distilled,
                quoted(&d.upstream_repo),
                quoted(&d.upstream_pin_status),
                quoted(&d.rsi_lab_pairing),
                opt_str_json(&d.discovered_skill_id),
                opt_str_json(&d.distilled_checkpoint_id),
                count_json(&m.overall_grounded),
                count_json(&m.overall_reader),
                count_json(&m.citation_validity),
                count_json(&m.development_grounded),
                count_json(&m.selection_grounded),
                count_json(&m.final_grounded),
                m.answered_count,
                m.unavailable_count,
                tc.discovery_search_ops,
                tc.failed_candidate_harness_ops,
                tc.distillation_training_ops,
                tc.demonstration_retrieval_ops,
                tc.reader_inference_ops,
                obs.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.meta-ram-report.v1\",\"suite_id\":{},\"reader_policy_id\":{},\"context_budget_bytes\":{},\"episode_count\":{},\"query_count\":{},\"live_runtime_executed\":{},\"physical_telemetry_status\":{},\"upstream_proposal_disclosure\":{},\"attribution_overall\":{},\"attribution_final_split\":{},\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        quoted(&report.reader_policy_id),
        report.context_budget_bytes,
        report.episode_count,
        report.query_count,
        report.live_runtime_executed,
        quoted(&report.physical_telemetry_status),
        quoted(&report.upstream_proposal_disclosure),
        attribution_json(&report.attribution_overall),
        attribution_json(&report.attribution_final_split),
        arms.join(",\n")
    )
}

pub fn meta_ram_summary_markdown(report: &MetaRamReport) -> String {
    let mut text = format!(
        "# Meta RAM Self-Improving Memory Attribution Report (#14)\n\nSuite: `{}`; {} episodes, {} queries.\n\nLive runtime executed: `{}`.\nPhysical telemetry: `{}`.\nDisclosure: {}\n\n| Arm | Mode | Opt Harness | Distilled | Overall Grounded | Dev | Sel | Final | Discovery Ops | Distill Ops | Unavailable |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.episode_count,
        report.query_count,
        report.live_runtime_executed,
        report.physical_telemetry_status,
        report.upstream_proposal_disclosure
    );
    for arm in &report.arms {
        let d = &arm.descriptor;
        let m = &arm.metrics;
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            d.arm_name,
            d.execution_mode.as_str(),
            d.harness_optimized,
            d.weights_distilled,
            fraction(&m.overall_grounded),
            fraction(&m.development_grounded),
            fraction(&m.selection_grounded),
            fraction(&m.final_grounded),
            m.total_phase_costs.discovery_search_ops,
            m.total_phase_costs.distillation_training_ops,
            m.unavailable_count
        )
        .expect("String write");
    }
    if let Some(a) = &report.attribution_final_split {
        writeln!(
            text,
            "\n## Final-split 2x2 attribution decomposition\n\n- Base hits: {}/{}\n- Harness-only delta: {:+}\n- Distilled-only delta: {:+}\n- Combined delta: {:+}\n- Interaction delta: {:+}\n",
            a.base_hits,
            a.total_queries,
            a.harness_only_delta_hits,
            a.distilled_only_delta_hits,
            a.combined_delta_hits,
            a.interaction_delta_hits
        )
        .expect("String write");
    }
    text
}

// ============================================================================
// Issue #16: Pinned Memorilla learned-memory-token comparison
// ============================================================================

pub fn memorilla_inputs_json(suite: &MemorillaSuite) -> String {
    let cps: Vec<_> = suite
        .checkpoints
        .iter()
        .map(|cp| {
            let qs: Vec<_> = cp
                .queries
                .iter()
                .map(|q| {
                    format!(
                        "{{\"query_id\":{},\"family\":{},\"kind\":{},\"key\":{},\"as_of_epoch\":{},\"context_budget_bytes\":{}}}",
                        quoted(&q.query_id),
                        quoted(q.family.as_str()),
                        quoted(q.kind.as_str()),
                        quoted(&q.key),
                        opt_u64_json(q.as_of_epoch),
                        q.context_budget_bytes
                    )
                })
                .collect();
            format!(
                "{{\"id\":{},\"epoch\":{},\"event_count\":{},\"queries\":[{}]}}",
                quoted(&cp.id),
                cp.epoch,
                cp.events.len(),
                qs.join(",")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.memorilla-adapter-inputs.v1\",\"suite_id\":{},\"reader_policy_id\":{},\"context_budget_bytes\":{},\"memory_token_slots\":{},\"checkpoints\":[{}]}}\n",
        quoted(&suite.id),
        quoted(&suite.reader_policy_id),
        suite.context_budget_bytes,
        suite.memory_token_slots,
        cps.join(",\n")
    )
}

pub fn memorilla_report_json(report: &MemorillaReport) -> String {
    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|arm| {
            let d = &arm.descriptor;
            let c = &d.capabilities;
            let m = &arm.metrics;
            let tc = &m.total_stage_costs;
            let obs: Vec<_> = arm
                .observations
                .iter()
                .map(|o| {
                    let sc = &o.stage_costs;
                    format!(
                        "{{\"checkpoint_id\":{},\"epoch\":{},\"query_id\":{},\"family\":{},\"kind\":{},\"corpus_prep_digest_sha256\":{},\"visible_input_digest_sha256\":{},\"expected\":{},\"outcome_tag\":{},\"observed_answer\":{},\"bank_epoch\":{},\"cited_assertion_ids\":{},\"citations_valid\":{},\"reader_correct\":{},\"grounded_correct\":{},\"stage_costs\":{{\"initial_corpus_prep_ops\":{},\"reencode_prep_ops\":{},\"failed_prep_ops\":{},\"reencode_passes\":{},\"query_read_ops\":{},\"reader_inference_ops\":{}}}}}",
                        quoted(&o.checkpoint_id),
                        o.epoch,
                        quoted(&o.query_id),
                        quoted(o.family.as_str()),
                        quoted(o.kind.as_str()),
                        quoted(&o.corpus_prep_digest_sha256),
                        quoted(&o.visible_input_digest_sha256),
                        answer_json(&o.expected),
                        quoted(&o.outcome_tag),
                        opt_answer_json(&o.observed_answer),
                        opt_u64_json(o.bank_epoch),
                        str_array(&o.cited_assertion_ids),
                        o.citations_valid,
                        o.reader_correct,
                        o.grounded_correct,
                        sc.initial_corpus_prep_ops,
                        sc.reencode_prep_ops,
                        sc.failed_prep_ops,
                        sc.reencode_passes,
                        sc.query_read_ops,
                        sc.reader_inference_ops
                    )
                })
                .collect();
            format!(
                "{{\"arm_name\":{},\"execution_mode\":{},\"upstream_repo\":{},\"checkpoint_ref\":{},\"upstream_pin_status\":{},\"memory_token_slots\":{},\"reencode_policy\":{},\"adapter_revision\":{},\"capabilities\":{{\"corpus_token_encoding\":{},\"fixed_budget_query_read\":{},\"incremental_assertion_retraction\":{},\"simultaneous_conflict_preservation\":{},\"exact_span_provenance_citations\":{},\"temporal_bitemporal_query\":{}}},\"metrics\":{{\"reader_accuracy\":{},\"grounded_accuracy\":{},\"citation_validity\":{},\"refresh\":{},\"preservation\":{},\"stale\":{},\"answered_count\":{},\"unsupported_count\":{},\"unavailable_count\":{},\"amortized_prep_ops_per_query_x1000\":{},\"break_even_queries_vs_explicit_scan\":{},\"total_stage_costs\":{{\"initial_corpus_prep_ops\":{},\"reencode_prep_ops\":{},\"failed_prep_ops\":{},\"reencode_passes\":{},\"query_read_ops\":{},\"reader_inference_ops\":{}}}}},\"observations\":[{}]}}",
                quoted(&d.arm_name),
                quoted(d.execution_mode.as_str()),
                quoted(&d.upstream_repo),
                quoted(&d.checkpoint_ref),
                quoted(&d.upstream_pin_status),
                d.memory_token_slots,
                quoted(&d.reencode_policy),
                quoted(&d.adapter_revision),
                quoted(c.corpus_token_encoding.as_str()),
                quoted(c.fixed_budget_query_read.as_str()),
                quoted(c.incremental_assertion_retraction.as_str()),
                quoted(c.simultaneous_conflict_preservation.as_str()),
                quoted(c.exact_span_provenance_citations.as_str()),
                quoted(c.temporal_bitemporal_query.as_str()),
                count_json(&m.reader_accuracy),
                count_json(&m.grounded_accuracy),
                count_json(&m.citation_validity),
                count_json(&m.refresh),
                count_json(&m.preservation),
                count_json(&m.stale),
                m.answered_count,
                m.unsupported_count,
                m.unavailable_count,
                m.amortized_prep_ops_per_query_x1000,
                opt_u64_json(m.break_even_queries_vs_explicit_scan),
                tc.initial_corpus_prep_ops,
                tc.reencode_prep_ops,
                tc.failed_prep_ops,
                tc.reencode_passes,
                tc.query_read_ops,
                tc.reader_inference_ops,
                obs.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.memorilla-adapter-report.v1\",\"suite_id\":{},\"reader_policy_id\":{},\"context_budget_bytes\":{},\"memory_token_slots\":{},\"checkpoint_count\":{},\"query_count\":{},\"corpus_prep_saw_downstream_questions\":{},\"live_runtime_executed\":{},\"physical_telemetry_status\":{},\"upstream_claim_disclosure\":{},\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        quoted(&report.reader_policy_id),
        report.context_budget_bytes,
        report.memory_token_slots,
        report.checkpoint_count,
        report.query_count,
        report.corpus_prep_saw_downstream_questions,
        report.live_runtime_executed,
        quoted(&report.physical_telemetry_status),
        quoted(&report.upstream_claim_disclosure),
        arms.join(",\n")
    )
}

pub fn memorilla_summary_markdown(report: &MemorillaReport) -> String {
    let mut text = format!(
        "# Pinned Memorilla Learned-Memory-Token Comparison Report (#16)\n\nSuite: `{}`; {} memory-token slots; {} checkpoints, {} queries.\n\nCorpus prep saw downstream questions: `{}`.\nLive GPU runtime executed: `{}`.\nPhysical telemetry: `{}`.\nDisclosure: {}\n\n| Arm | Mode | Re-encode Policy | Reader Acc | Grounded Acc | Stale | Prep Ops (Init+Re+Fail) | Re-encodes | Break-Even Q | Unsupported | Unavailable |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.memory_token_slots,
        report.checkpoint_count,
        report.query_count,
        report.corpus_prep_saw_downstream_questions,
        report.live_runtime_executed,
        report.physical_telemetry_status,
        report.upstream_claim_disclosure
    );
    for arm in &report.arms {
        let d = &arm.descriptor;
        let m = &arm.metrics;
        let tc = &m.total_stage_costs;
        let be = m
            .break_even_queries_vs_explicit_scan
            .map_or_else(|| "n/a".into(), |v| v.to_string());
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} ({}+{}+{}) | {} | {} | {} | {} |",
            d.arm_name,
            d.execution_mode.as_str(),
            d.reencode_policy,
            fraction(&m.reader_accuracy),
            fraction(&m.grounded_accuracy),
            fraction(&m.stale),
            tc.total_prep_ops(),
            tc.initial_corpus_prep_ops,
            tc.reencode_prep_ops,
            tc.failed_prep_ops,
            tc.reencode_passes,
            be,
            m.unsupported_count,
            m.unavailable_count
        )
        .expect("String write");
    }
    text
}

// ============================================================================
// Issue #17: Pinned Cognee Postgres/pgvector comparison
// ============================================================================

pub fn cognee_inputs_json(suite: &CogneeSuite) -> String {
    let cps: Vec<_> = suite
        .checkpoints
        .iter()
        .map(|cp| {
            let qs: Vec<_> = cp
                .queries
                .iter()
                .map(|q| {
                    format!(
                        "{{\"query_id\":{},\"family\":{},\"kind\":{},\"key\":{},\"as_of_epoch\":{},\"requires_paid_auto_ontology\":{},\"context_budget_bytes\":{}}}",
                        quoted(&q.query_id),
                        quoted(q.family.as_str()),
                        quoted(q.kind.as_str()),
                        quoted(&q.key),
                        opt_u64_json(q.as_of_epoch),
                        q.requires_paid_auto_ontology,
                        q.context_budget_bytes
                    )
                })
                .collect();
            format!(
                "{{\"id\":{},\"epoch\":{},\"event_count\":{},\"queries\":[{}]}}",
                quoted(&cp.id),
                cp.epoch,
                cp.events.len(),
                qs.join(",")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.cognee-adapter-inputs.v1\",\"suite_id\":{},\"reader_policy_id\":{},\"context_budget_bytes\":{},\"rdf_ontology_alias_count\":{},\"checkpoints\":[{}]}}\n",
        quoted(&suite.id),
        quoted(&suite.reader_policy_id),
        suite.context_budget_bytes,
        suite.rdf_ontology_aliases.len(),
        cps.join(",\n")
    )
}

pub fn cognee_report_json(report: &CogneeReport) -> String {
    let claims: Vec<_> = report
        .upstream_unverified_claims
        .iter()
        .map(|cl| {
            format!(
                "{{\"benchmark\":{},\"reported_score\":{},\"source_reference\":{},\"evaluator_surface\":{},\"used_as_lab_oracle\":{},\"verified_by_lab\":{}}}",
                quoted(&cl.benchmark),
                quoted(&cl.reported_score),
                quoted(&cl.source_reference),
                quoted(&cl.evaluator_surface),
                cl.used_as_lab_oracle,
                cl.verified_by_lab
            )
        })
        .collect();

    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|arm| {
            let d = &arm.descriptor;
            let c = &d.capabilities;
            let m = &arm.metrics;
            let tc = &m.total_stage_costs;
            let obs: Vec<_> = arm
                .observations
                .iter()
                .map(|o| {
                    let sc = &o.stage_costs;
                    format!(
                        "{{\"checkpoint_id\":{},\"epoch\":{},\"query_id\":{},\"family\":{},\"kind\":{},\"visible_input_digest_sha256\":{},\"expected\":{},\"outcome_tag\":{},\"observed_answer\":{},\"cited_doc_ids\":{},\"cited_assertion_ids\":{},\"provenance_valid\":{},\"reader_correct\":{},\"grounded_correct\":{},\"stage_costs\":{{\"ingestion_ops\":{},\"extraction_ops\":{},\"retrieval_ops\":{},\"reader_ops\":{},\"retries_and_failed_ops\":{}}}}}",
                        quoted(&o.checkpoint_id),
                        o.epoch,
                        quoted(&o.query_id),
                        quoted(o.family.as_str()),
                        quoted(o.kind.as_str()),
                        quoted(&o.visible_input_digest_sha256),
                        answer_json(&o.expected),
                        quoted(&o.outcome_tag),
                        opt_answer_json(&o.observed_answer),
                        str_array(&o.cited_doc_ids),
                        str_array(&o.cited_assertion_ids),
                        o.provenance_valid,
                        o.reader_correct,
                        o.grounded_correct,
                        sc.ingestion_ops,
                        sc.extraction_ops,
                        sc.retrieval_ops,
                        sc.reader_ops,
                        sc.retries_and_failed_ops
                    )
                })
                .collect();
            format!(
                "{{\"arm_name\":{},\"execution_mode\":{},\"upstream_repo\":{},\"pinned_commit\":{},\"graph_store\":{},\"vector_store\":{},\"extraction_model\":{},\"prompt_revision\":{},\"query_policy\":{},\"ontology_mode\":{},\"used_rdf_ontology\":{},\"required_non_postgres_graph_store\":{},\"required_hosted_model\":{},\"adapter_revision\":{},\"capabilities\":{{\"ingestion\":{},\"local_model_extraction\":{},\"document_deletion\":{},\"assertion_retraction\":{},\"conflict_preservation\":{},\"temporal_filtering\":{},\"provenance\":{},\"paid_auto_ontology\":{}}},\"metrics\":{{\"reader_accuracy\":{},\"grounded_accuracy\":{},\"provenance_validity\":{},\"refresh\":{},\"preservation\":{},\"stale\":{},\"answered_count\":{},\"unsupported_count\":{},\"unavailable_count\":{},\"total_stage_costs\":{{\"ingestion_ops\":{},\"extraction_ops\":{},\"retrieval_ops\":{},\"reader_ops\":{},\"retries_and_failed_ops\":{}}}}},\"observations\":[{}]}}",
                quoted(&d.arm_name),
                quoted(d.execution_mode.as_str()),
                quoted(&d.upstream_repo),
                quoted(&d.pinned_commit),
                quoted(&d.graph_store),
                quoted(&d.vector_store),
                quoted(&d.extraction_model),
                quoted(&d.prompt_revision),
                quoted(&d.query_policy),
                quoted(&d.ontology_mode),
                d.used_rdf_ontology,
                d.required_non_postgres_graph_store,
                d.required_hosted_model,
                quoted(&d.adapter_revision),
                quoted(c.ingestion.as_str()),
                quoted(c.local_model_extraction.as_str()),
                quoted(c.document_deletion.as_str()),
                quoted(c.assertion_retraction.as_str()),
                quoted(c.conflict_preservation.as_str()),
                quoted(c.temporal_filtering.as_str()),
                quoted(c.provenance.as_str()),
                quoted(c.paid_auto_ontology.as_str()),
                count_json(&m.reader_accuracy),
                count_json(&m.grounded_accuracy),
                count_json(&m.provenance_validity),
                count_json(&m.refresh),
                count_json(&m.preservation),
                count_json(&m.stale),
                m.answered_count,
                m.unsupported_count,
                m.unavailable_count,
                tc.ingestion_ops,
                tc.extraction_ops,
                tc.retrieval_ops,
                tc.reader_ops,
                tc.retries_and_failed_ops,
                obs.join(",\n")
            )
        })
        .collect();

    format!(
        "{{\"schema\":\"memory-lab.cognee-adapter-report.v1\",\"suite_id\":{},\"oracle_authority\":{},\"reader_policy_id\":{},\"context_budget_bytes\":{},\"checkpoint_count\":{},\"query_count\":{},\"live_runtime_executed\":{},\"any_step_required_non_postgres_graph_store\":{},\"any_step_required_hosted_model\":{},\"physical_telemetry_status\":{},\"upstream_unverified_claims\":[{}],\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        quoted(&report.oracle_authority),
        quoted(&report.reader_policy_id),
        report.context_budget_bytes,
        report.checkpoint_count,
        report.query_count,
        report.live_runtime_executed,
        report.any_step_required_non_postgres_graph_store,
        report.any_step_required_hosted_model,
        quoted(&report.physical_telemetry_status),
        claims.join(",\n"),
        arms.join(",\n")
    )
}

pub fn cognee_summary_markdown(report: &CogneeReport) -> String {
    let mut text = format!(
        "# Pinned Cognee Postgres/pgvector Comparison Report (#17)\n\nSuite: `{}`; {} checkpoints, {} queries.\n\nOracle authority: `{}`.\nLive runtime executed: `{}`.\nAny step required non-Postgres graph store: `{}`.\nAny step required hosted model: `{}`.\nPhysical telemetry: `{}`.\n\n| Arm | Mode | RDF Ontology | Non-PG Graph | Hosted Model | Reader Acc | Grounded Acc | Retries/Fail Ops | Unsupported | Unavailable |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.checkpoint_count,
        report.query_count,
        report.oracle_authority,
        report.live_runtime_executed,
        report.any_step_required_non_postgres_graph_store,
        report.any_step_required_hosted_model,
        report.physical_telemetry_status
    );
    for arm in &report.arms {
        let d = &arm.descriptor;
        let m = &arm.metrics;
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            d.arm_name,
            d.execution_mode.as_str(),
            d.used_rdf_ontology,
            d.required_non_postgres_graph_store,
            d.required_hosted_model,
            fraction(&m.reader_accuracy),
            fraction(&m.grounded_accuracy),
            m.total_stage_costs.retries_and_failed_ops,
            m.unsupported_count,
            m.unavailable_count
        )
        .expect("String write");
    }
    text.push_str("\n## Upstream unverified claims (NOT used as lab oracle)\n\n");
    for cl in &report.upstream_unverified_claims {
        writeln!(
            text,
            "- **{}**: {} (`{}`, `used_as_lab_oracle={}`, `verified_by_lab={}`)",
            cl.benchmark,
            cl.reported_score,
            cl.evaluator_surface,
            cl.used_as_lab_oracle,
            cl.verified_by_lab
        )
        .expect("String write");
    }
    text
}
