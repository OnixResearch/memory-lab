//! Deterministic JSON and Markdown renderers for batch-2 evaluation suites
//! (#1, #2, #3, #7, #8, #9, #10). Strictly imperative CLI shell only.

use std::fmt::Write as FmtWrite;

use memory_lab::corpus_prep::{CorpusPrepReport, CorpusPrepSuite};
use memory_lab::label_filtered_ann::{LabelFilteredAnnReport, LabelFilteredAnnSuite};
use memory_lab::mneme_memory_ir::{MnemeMemoryIrReport, MnemeMemoryIrSuite, SharedQueryTarget};
use memory_lab::proof_evidence::{ProofEvidenceReport, ProofEvidenceSuite};
use memory_lab::semantic_id::{SemanticIdReport, SemanticIdSuite};
use memory_lab::Count;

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

// ============================================================================
// Issues #1, #2, #3: Pinned Mneme & Memory IR comparison
// ============================================================================

pub fn mneme_memory_ir_inputs_json(suite: &MnemeMemoryIrSuite) -> String {
    let cps: Vec<_> = suite
        .checkpoints
        .iter()
        .map(|cp| {
            let qs: Vec<_> = cp
                .queries
                .iter()
                .map(|q| {
                    let target = match &q.target {
                        SharedQueryTarget::Fact { key } => format!("fact:{key}"),
                        SharedQueryTarget::DecisionImpact { decision_id } => {
                            format!("decision:{decision_id}")
                        }
                    };
                    format!(
                        "{{\"query_id\":{},\"family\":{},\"kind\":{},\"target\":{},\"target_scope\":{},\"requested_epoch\":{}}}",
                        quoted(&q.query_id),
                        quoted(q.family.as_str()),
                        quoted(q.kind.as_str()),
                        quoted(&target),
                        quoted(&q.target_scope),
                        opt_u64_json(q.requested_epoch)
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
        "{{\"schema\":\"memory-lab.mneme-memory-ir-inputs.v1\",\"suite_id\":{},\"pilot_disclosure\":{},\"bounds\":{{\"max_items\":{},\"max_context_bytes\":{},\"max_time_ms\":{},\"max_ops\":{}}},\"checkpoints\":[{}]}}\n",
        quoted(&suite.id),
        quoted(&suite.pilot_disclosure),
        suite.bounds.max_items,
        suite.bounds.max_context_bytes,
        suite.bounds.max_time_ms,
        suite.bounds.max_ops,
        cps.join(",\n")
    )
}

pub fn mneme_memory_ir_report_json(report: &MnemeMemoryIrReport) -> String {
    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|arm| {
            let d = &arm.descriptor;
            let w = &arm.workspace_isolation;
            let m = &arm.metrics;
            let obs: Vec<_> = arm
                .observations
                .iter()
                .map(|o| {
                    format!(
                        "{{\"checkpoint_id\":{},\"epoch\":{},\"query_id\":{},\"family\":{},\"kind\":{},\"visible_input_digest_sha256\":{},\"expected_summary\":{},\"outcome_tag\":{},\"observed_summary\":{},\"semantic_correct\":{},\"citations_valid\":{},\"citation_errors\":{},\"grounded_correct\":{},\"translation_ops\":{},\"backend_ops\":{}}}",
                        quoted(&o.checkpoint_id),
                        o.epoch,
                        quoted(&o.query_id),
                        quoted(o.family.as_str()),
                        quoted(o.kind.as_str()),
                        quoted(&o.visible_input_digest_sha256),
                        quoted(&o.expected_summary),
                        quoted(&o.outcome_tag),
                        quoted(&o.observed_summary),
                        o.semantic_correct,
                        o.citations_valid,
                        str_array(&o.citation_errors),
                        o.grounded_correct,
                        o.translation_ops,
                        o.backend_ops
                    )
                })
                .collect();
            let mp = d
                .maintenance_policy
                .map(|p| p.as_str().to_string());
            format!(
                "{{\"arm_name\":{},\"backend_family\":{},\"repository\":{},\"pinned_commit\":{},\"adapter_revision\":{},\"execution_mode\":{},\"reading_condition\":{},\"maintenance_policy\":{},\"workspace_id\":{},\"supported_capabilities\":{},\"declared_unsupported_capabilities\":{},\"workspace_isolation\":{{\"fresh_initialized\":{},\"foreign_workspace_reads\":{},\"teardown_removed_paths\":{},\"teardown_untouched_unrelated_paths\":{}}},\"metrics\":{{\"grounded_accuracy\":{},\"semantic_accuracy\":{},\"citation_validity\":{},\"refresh\":{},\"preservation\":{},\"stale\":{},\"stale_epoch_refusal_hits\":{},\"decision_impact_accuracy\":{},\"answered_count\":{},\"unsupported_count\":{},\"unavailable_count\":{},\"timeout_count\":{},\"failure_count\":{},\"stale_epoch_refused_count\":{},\"bounds_exhausted_count\":{},\"total_translation_ops\":{},\"total_backend_ops\":{}}},\"observations\":[{}]}}",
                quoted(&d.arm_name),
                quoted(&d.backend_family),
                quoted(&d.repository),
                quoted(&d.pinned_commit),
                quoted(&d.adapter_revision),
                quoted(d.execution_mode.as_str()),
                quoted(&d.reading_condition),
                opt_str_json(&mp),
                quoted(&d.workspace_id),
                str_array(&d.supported_capabilities),
                str_array(&d.declared_unsupported_capabilities),
                w.fresh_initialized,
                w.foreign_workspace_reads,
                str_array(&w.teardown_removed_paths),
                str_array(&w.teardown_untouched_unrelated_paths),
                count_json(&m.grounded_accuracy),
                count_json(&m.semantic_accuracy),
                count_json(&m.citation_validity),
                count_json(&m.refresh),
                count_json(&m.preservation),
                count_json(&m.stale),
                count_json(&m.stale_epoch_refusal_hits),
                count_json(&m.decision_impact_accuracy),
                m.answered_count,
                m.unsupported_count,
                m.unavailable_count,
                m.timeout_count,
                m.failure_count,
                m.stale_epoch_refused_count,
                m.bounds_exhausted_count,
                m.total_translation_ops,
                m.total_backend_ops,
                obs.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.mneme-memory-ir-report.v1\",\"suite_id\":{},\"pilot_disclosure\":{},\"checkpoint_count\":{},\"query_count\":{},\"live_native_binary_coverage_complete\":{},\"conclusion\":{},\"physical_telemetry_status\":{},\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        quoted(&report.pilot_disclosure),
        report.checkpoint_count,
        report.query_count,
        report.live_native_binary_coverage_complete,
        quoted(&report.conclusion),
        quoted(&report.physical_telemetry_status),
        arms.join(",\n")
    )
}

pub fn mneme_memory_ir_summary_markdown(report: &MnemeMemoryIrReport) -> String {
    let mut text = format!(
        "# Mneme & Memory IR Matched Comparison Report (#1, #2, #3)\n\nSuite: `{}`; {} checkpoints, {} queries.\n\nPilot disclosure: `{}`.\nLive native binary coverage complete: `{}`.\nConclusion: `{}`.\nPhysical telemetry: `{}`.\n\n| Arm | Mode | Pinned Commit | Maintenance Policy | Grounded Acc | Refresh | Preservation | Stale | Decision Impact | Unsupported | Unavailable | Trans Ops | Backend Ops |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.checkpoint_count,
        report.query_count,
        report.pilot_disclosure,
        report.live_native_binary_coverage_complete,
        report.conclusion,
        report.physical_telemetry_status
    );
    for arm in &report.arms {
        let d = &arm.descriptor;
        let m = &arm.metrics;
        let commit_short = &d.pinned_commit[..d.pinned_commit.len().min(12)];
        let policy = d.maintenance_policy.map_or("n/a", |p| p.as_str());
        writeln!(
            text,
            "| {} | {} | `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            d.arm_name,
            d.execution_mode.as_str(),
            commit_short,
            policy,
            fraction(&m.grounded_accuracy),
            fraction(&m.refresh),
            fraction(&m.preservation),
            fraction(&m.stale),
            fraction(&m.decision_impact_accuracy),
            m.unsupported_count,
            m.unavailable_count,
            m.total_translation_ops,
            m.total_backend_ops
        )
        .expect("String write");
    }
    text.push_str("\nBounded contract harnesses pin exact inspected upstream commits without executing live private binaries offline; `mneme-native-binary-unavailable` stays explicitly unavailable and never collapses into semantic `Unknown`. No physical latency, memory, or efficiency claim is made from logical operation counts.\n");
    text
}

// ============================================================================
// Issue #7: Proof-evidence compaction
// ============================================================================

pub fn proof_evidence_inputs_json(suite: &ProofEvidenceSuite) -> String {
    let cps: Vec<_> = suite
        .checkpoints
        .iter()
        .map(|cp| {
            let ev_ids: Vec<_> = cp
                .events
                .iter()
                .map(|e| format!("{}:{}", e.role().as_str(), e.event_id()))
                .collect();
            format!(
                "{{\"id\":{},\"active_branch\":{},\"budget_override_bytes\":{},\"events\":{}}}",
                quoted(&cp.id),
                quoted(&cp.active_branch),
                opt_u64_json(cp.budget_override_bytes.map(|b| b as u64)),
                str_array(&ev_ids)
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.proof-evidence-inputs.v1\",\"suite_id\":{},\"budget\":{{\"max_context_bytes\":{},\"max_compaction_count\":{},\"pairwise_node_cap_bytes\":{}}},\"checkpoints\":[{}]}}\n",
        quoted(&suite.id),
        suite.budget.max_context_bytes,
        suite.budget.max_compaction_count,
        suite.budget.pairwise_node_cap_bytes,
        cps.join(",\n")
    )
}

pub fn proof_evidence_report_json(report: &ProofEvidenceReport) -> String {
    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|arm| {
            let m = &arm.metrics;
            let o = &arm.overhead;
            let rows: Vec<_> = arm
                .observations
                .iter()
                .map(|r| {
                    format!(
                        "{{\"checkpoint_id\":{},\"active_branch\":{},\"effective_budget_bytes\":{},\"mandatory_min_bytes\":{},\"authoritative_accepted\":{},\"outcome_status\":{},\"view_digest_sha256\":{},\"context_bytes\":{},\"theorem_preserved\":{},\"obligations_complete\":{},\"valid_lemmas_complete\":{},\"invalidated_lemma_leaked\":{},\"stale_diagnostic_leaked\":{},\"branch_contaminated\":{},\"untrusted_completion_echoed\":{},\"verdict_integrity_preserved\":{},\"chosen_event_ids\":{},\"residual_uncertainty\":{}}}",
                        quoted(&r.checkpoint_id),
                        quoted(&r.active_branch),
                        r.effective_budget_bytes,
                        r.mandatory_min_bytes,
                        r.authoritative_accepted,
                        quoted(&r.outcome_status),
                        opt_str_json(&r.view_digest_sha256),
                        r.context_bytes,
                        r.theorem_preserved,
                        r.obligations_complete,
                        r.valid_lemmas_complete,
                        r.invalidated_lemma_leaked,
                        r.stale_diagnostic_leaked,
                        r.branch_contaminated,
                        r.untrusted_completion_echoed,
                        r.verdict_integrity_preserved,
                        str_array(&r.chosen_event_ids),
                        quoted(&r.residual_uncertainty)
                    )
                })
                .collect();
            format!(
                "{{\"name\":{},\"profile\":{},\"metrics\":{{\"theorem_preserved\":{},\"obligation_retention\":{},\"valid_lemma_retention\":{},\"invalidated_lemma_leakage\":{},\"stale_diagnostic_leakage\":{},\"branch_contamination_events\":{},\"untrusted_completion_echoes\":{},\"authoritative_verdict_integrity\":{},\"mandatory_overflow_properly_reported\":{},\"projected_checkpoints\":{},\"overflow_checkpoints\":{},\"unavailable_checkpoints\":{}}},\"overhead\":{{\"peak_context_bytes\":{},\"compaction_runs\":{},\"reconstruction_zoom_ops\":{},\"selection_ops\":{},\"total_logical_ops\":{}}},\"observations\":[{}]}}",
                quoted(&arm.name),
                quoted(&arm.profile),
                count_json(&m.theorem_preserved),
                count_json(&m.obligation_retention),
                count_json(&m.valid_lemma_retention),
                count_json(&m.invalidated_lemma_leakage),
                count_json(&m.stale_diagnostic_leakage),
                m.branch_contamination_events,
                m.untrusted_completion_echoes,
                count_json(&m.authoritative_verdict_integrity),
                count_json(&m.mandatory_overflow_properly_reported),
                m.projected_checkpoints,
                m.overflow_checkpoints,
                m.unavailable_checkpoints,
                o.peak_context_bytes,
                o.compaction_runs,
                o.reconstruction_zoom_ops,
                o.selection_ops,
                o.total_logical_ops,
                rows.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.proof-evidence-report.v1\",\"suite_id\":{},\"checkpoint_count\":{},\"verdict\":{},\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        report.checkpoint_count,
        quoted(&report.verdict),
        arms.join(",\n")
    )
}

pub fn proof_evidence_summary_markdown(report: &ProofEvidenceReport) -> String {
    let mut text = format!(
        "# Proof-Evidence Compaction Comparison Report (#7)\n\nSuite: `{}`; {} checkpoints; budget={}B, pairwise cap={}B.\n\nVerdict: `{}`.\n\n| Arm | Theorem | Obligations | Valid Lemmas | Inv Lemma Leak | Stale Diag Leak | Branch Contam | Untrusted Echo | Overflow Handled | Peak B | Zoom Ops |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.checkpoint_count,
        report.budget.max_context_bytes,
        report.budget.pairwise_node_cap_bytes,
        report.verdict
    );
    for arm in &report.arms {
        let m = &arm.metrics;
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            arm.name,
            fraction(&m.theorem_preserved),
            fraction(&m.obligation_retention),
            fraction(&m.valid_lemma_retention),
            fraction(&m.invalidated_lemma_leakage),
            fraction(&m.stale_diagnostic_leakage),
            m.branch_contamination_events,
            m.untrusted_completion_echoes,
            fraction(&m.mandatory_overflow_properly_reported),
            arm.overhead.peak_context_bytes,
            arm.overhead.reconstruction_zoom_ops
        )
        .expect("String write");
    }
    text.push_str("\nAuthoritative proof acceptance stays outside every compactor and summary; generated prose and context views never alter the challenge, permissions, accepted lemma inventory, or final verdict.\n");
    text
}

// ============================================================================
// Issue #8: Phoenix semantic-ID retrieval comparison
// ============================================================================

pub fn semantic_id_inputs_json(suite: &SemanticIdSuite) -> String {
    let qs: Vec<_> = suite
        .queries
        .iter()
        .map(|q| {
            format!(
                "{{\"query_id\":{},\"family\":{},\"topic_hint\":{},\"target_scope\":{},\"has_query_vector\":{}}}",
                quoted(&q.query_id),
                quoted(q.family.as_str()),
                quoted(&q.topic_hint),
                quoted(&q.target_scope),
                q.query_vector.is_some()
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.semantic-id-inputs.v1\",\"suite_id\":{},\"encoder_revision\":{},\"eligibility_generation\":{},\"top_k\":{},\"shortlist_k\":{},\"context_budget_bytes\":{},\"dev_train_vector_count\":{},\"corpus_size\":{},\"queries\":[{}]}}\n",
        quoted(&suite.id),
        quoted(&suite.encoder_revision),
        suite.eligibility_generation,
        suite.top_k,
        suite.shortlist_k,
        suite.context_budget_bytes,
        suite.dev_train_vectors.len(),
        suite.corpus.len(),
        qs.join(",\n")
    )
}

pub fn semantic_id_report_json(report: &SemanticIdReport) -> String {
    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|arm| {
            let m = &arm.metrics;
            let c = &arm.costs;
            let s = &c.storage;
            let obs: Vec<_> = arm
                .observations
                .iter()
                .map(|o| {
                    format!(
                        "{{\"query_id\":{},\"family\":{},\"visible_input_digest_sha256\":{},\"outcome_status\":{},\"delivered_ids\":{},\"exact_oracle_top_k\":{},\"neighbor_hits\":{},\"evidence_hits\":{},\"stale_or_wrong_scope_delivered\":{},\"citations_valid\":{},\"reader_correct\":{},\"used_full_scan_fallback\":{}}}",
                        quoted(&o.query_id),
                        quoted(o.family.as_str()),
                        quoted(&o.visible_input_digest_sha256),
                        quoted(&o.outcome_status),
                        str_array(&o.delivered_ids),
                        str_array(&o.exact_oracle_top_k),
                        o.neighbor_hits,
                        o.evidence_hits,
                        o.stale_or_wrong_scope_delivered,
                        o.citations_valid,
                        o.reader_correct,
                        o.used_full_scan_fallback
                    )
                })
                .collect();
            format!(
                "{{\"name\":{},\"kind\":{},\"metrics\":{{\"exact_neighbor_recall_at_k\":{},\"evidence_relevance_recall\":{},\"citation_validity\":{},\"correction_adoption\":{},\"stale_index_leakage\":{},\"reader_accuracy\":{},\"answered_queries\":{},\"invalidated_state_queries\":{},\"unavailable_queries\":{},\"distinct_records_preserved_under_collision\":{}}},\"costs\":{{\"codebook_fit_ops\":{},\"encode_ops\":{},\"build_update_rebuild_ops\":{},\"search_rerank_ops\":{},\"full_scan_fallback_count\":{},\"full_scan_fallback_ops\":{},\"storage\":{{\"code_bytes\":{},\"codebook_bytes\":{},\"id_map_bytes\":{},\"original_vectors_bytes\":{},\"total_index_bytes\":{}}}}},\"observations\":[{}]}}",
                quoted(&arm.name),
                quoted(&arm.kind),
                count_json(&m.exact_neighbor_recall_at_k),
                count_json(&m.evidence_relevance_recall),
                count_json(&m.citation_validity),
                count_json(&m.correction_adoption),
                count_json(&m.stale_index_leakage),
                count_json(&m.reader_accuracy),
                m.answered_queries,
                m.invalidated_state_queries,
                m.unavailable_queries,
                m.distinct_records_preserved_under_collision,
                c.codebook_fit_ops,
                c.encode_ops,
                c.build_update_rebuild_ops,
                c.search_rerank_ops,
                c.full_scan_fallback_count,
                c.full_scan_fallback_ops,
                s.code_bytes,
                s.codebook_bytes,
                s.id_map_bytes,
                s.original_vectors_bytes,
                s.total_index_bytes,
                obs.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.semantic-id-report.v1\",\"suite_id\":{},\"phoenix_reference_commit\":{},\"encoder_revision\":{},\"codebook_digest_sha256\":{},\"codebook_levels\":{},\"codebook_fit_ops\":{},\"collision_pair_count\":{},\"verdict\":{},\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        quoted(&report.phoenix_reference_commit),
        quoted(&report.encoder_revision),
        quoted(&report.codebook_digest_sha256),
        report.codebook_levels,
        report.codebook_fit_ops,
        report.collision_pair_count,
        quoted(&report.verdict),
        arms.join(",\n")
    )
}

pub fn semantic_id_summary_markdown(report: &SemanticIdReport) -> String {
    let mut text = format!(
        "# Phoenix Semantic-ID Retrieval Comparison Report (#8)\n\nSuite: `{}`; encoder `{}`; Phoenix reference `xai-org/x-algorithm@{}`; codebook levels={}; collision buckets={}.\nCodebook digest: `{}`.\nVerdict: `{}`.\n\n| Arm | Neighbor Recall@k | Evidence Recall | Citation Valid | Correction | Stale Leakage | Reader Acc | Invalidated | Code B | Total Index B | Search Ops |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.encoder_revision,
        &report.phoenix_reference_commit[..12],
        report.codebook_levels,
        report.collision_pair_count,
        report.codebook_digest_sha256,
        report.verdict
    );
    for arm in &report.arms {
        let m = &arm.metrics;
        let c = &arm.costs;
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            arm.name,
            fraction(&m.exact_neighbor_recall_at_k),
            fraction(&m.evidence_relevance_recall),
            fraction(&m.citation_validity),
            fraction(&m.correction_adoption),
            fraction(&m.stale_index_leakage),
            fraction(&m.reader_accuracy),
            m.invalidated_state_queries,
            c.storage.code_bytes,
            c.storage.total_index_bytes,
            c.search_rerank_ops
        )
        .expect("String write");
    }
    text.push_str("\nCode bytes alone are never reported as total index size; `total_index_bytes` sums codes, codebook, ID/source map, and original vectors retained for exact reranking.\n");
    text
}

// ============================================================================
// Issue #9: Corpus-only preparation comparison
// ============================================================================

pub fn corpus_prep_inputs_json(suite: &CorpusPrepSuite) -> String {
    let grid: Vec<_> = suite
        .budget_grid
        .iter()
        .map(|b| {
            format!(
                "{{\"max_query_ops\":{},\"weight_bp\":{}}}",
                b.max_query_ops, b.weight_bp
            )
        })
        .collect();
    let qs: Vec<_> = suite
        .queries
        .iter()
        .map(|q| {
            format!(
                "{{\"query_id\":{},\"cohort\":{},\"has_executable_check\":{}}}",
                quoted(&q.query_id),
                quoted(q.cohort.as_str()),
                q.has_executable_check
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.corpus-prep-inputs.v1\",\"suite_id\":{},\"repo_id\":{},\"snapshot_revision\":{},\"file_count\":{},\"prep_budget_ops\":{},\"budget_grid\":[{}],\"queries\":[{}]}}\n",
        quoted(&suite.id),
        quoted(&suite.corpus.repo_id),
        quoted(&suite.corpus.snapshot_revision),
        suite.corpus.files.len(),
        suite.prep_budget_ops,
        grid.join(","),
        qs.join(",\n")
    )
}

pub fn corpus_prep_report_json(report: &CorpusPrepReport) -> String {
    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|arm| {
            let curve: Vec<_> = arm
                .budget_curve
                .iter()
                .map(|b| {
                    format!(
                        "{{\"max_query_ops\":{},\"weight_bp\":{},\"overall_accuracy\":{},\"dev_mechanics_accuracy\":{},\"disjoint_final_accuracy\":{},\"retention_regression_accuracy\":{},\"executable_check_accuracy\":{},\"rubric_judge_agreement\":{},\"answered_queries\":{},\"budget_exhausted_queries\":{},\"unavailable_queries\":{},\"total_query_ops\":{},\"mean_query_ops_x100\":{}}}",
                        b.max_query_ops,
                        b.weight_bp,
                        count_json(&b.overall_accuracy),
                        count_json(&b.dev_mechanics_accuracy),
                        count_json(&b.disjoint_final_accuracy),
                        count_json(&b.retention_regression_accuracy),
                        count_json(&b.executable_check_accuracy),
                        count_json(&b.rubric_judge_agreement),
                        b.answered_queries,
                        b.budget_exhausted_queries,
                        b.unavailable_queries,
                        b.total_query_ops,
                        b.mean_query_ops_x100
                    )
                })
                .collect();
            let amort: Vec<_> = arm
                .amortized_curve_at_max_budget
                .iter()
                .map(|a| {
                    format!(
                        "{{\"query_count_n\":{},\"amortized_ops_per_query_x100\":{}}}",
                        a.query_count_n, a.amortized_ops_per_query_x100
                    )
                })
                .collect();
            format!(
                "{{\"name\":{},\"kind\":{},\"prep_input_digest_sha256\":{},\"artifact_status\":{},\"artifact_digest_sha256\":{},\"artifact_bytes\":{},\"exploration_ops\":{},\"note_generation_ops\":{},\"failed_prep_ops\":{},\"total_prep_ops\":{},\"load_ops_per_query\":{},\"weighted_expertise_bp\":{},\"break_even_queries_vs_no_prep\":{},\"budget_curve\":[{}],\"amortized_curve_at_max_budget\":[{}]}}",
                quoted(&arm.name),
                quoted(&arm.kind),
                quoted(&arm.prep_input_digest_sha256),
                quoted(arm.artifact_status.as_str()),
                quoted(&arm.artifact_digest_sha256),
                arm.artifact_bytes,
                arm.exploration_ops,
                arm.note_generation_ops,
                arm.failed_prep_ops,
                arm.total_prep_ops,
                arm.load_ops_per_query,
                arm.weighted_expertise_bp,
                opt_u64_json(arm.break_even_queries_vs_no_prep),
                curve.join(",\n"),
                amort.join(",")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.corpus-prep-report.v1\",\"suite_id\":{},\"corpus_digest_sha256\":{},\"queries_digest_sha256\":{},\"scorer_identity\":{},\"model_identity\":{},\"missing_budget_treatment\":{},\"outcome\":{},\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        quoted(&report.corpus_digest_sha256),
        quoted(&report.queries_digest_sha256),
        quoted(&report.scorer_identity),
        quoted(&report.model_identity),
        quoted(&report.missing_budget_treatment),
        quoted(&report.outcome),
        arms.join(",\n")
    )
}

pub fn corpus_prep_summary_markdown(report: &CorpusPrepReport) -> String {
    let mut text = format!(
        "# Corpus-Only Preparation Comparison Report (#9)\n\nSuite: `{}`.\nCorpus digest: `{}`.\nOutcome: `{}`.\nMissing budget treatment: `{}`.\n\n| Arm | Prep Status | Total Prep Ops | Failed Prep Ops | Load Ops/Q | Weighted Expertise (bp) | Disjoint Final @ B=16 | Disjoint Final @ B=128 | Break-Even N* vs No-Prep |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.corpus_digest_sha256,
        report.outcome,
        report.missing_budget_treatment
    );
    for arm in &report.arms {
        let low_acc = arm
            .budget_curve
            .first()
            .map_or_else(|| "n/a".into(), |b| fraction(&b.disjoint_final_accuracy));
        let high_acc = arm
            .budget_curve
            .last()
            .map_or_else(|| "n/a".into(), |b| fraction(&b.disjoint_final_accuracy));
        let be = arm
            .break_even_queries_vs_no_prep
            .map_or_else(|| "none".into(), |n| format!("{n} queries"));
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            arm.name,
            arm.artifact_status.as_str(),
            arm.total_prep_ops,
            arm.failed_prep_ops,
            arm.load_ops_per_query,
            arm.weighted_expertise_bp,
            low_acc,
            high_acc,
            be
        )
        .expect("String write");
    }
    text.push_str("\nPhase-1 preparation receives only the frozen corpus snapshot and common instructions; artifacts are SHA-256 hashed before downstream queries are exposed. Executable verification and rubric-judge agreement are reported separately.\n");
    text
}

// ============================================================================
// Issue #10: DYLAN label-filtered ANN comparison
// ============================================================================

pub fn label_filtered_ann_inputs_json(suite: &LabelFilteredAnnSuite) -> String {
    let qs: Vec<_> = suite
        .queries
        .iter()
        .map(|q| {
            format!(
                "{{\"query_id\":{},\"regime\":{},\"target_scope\":{},\"predicate\":{},\"phase_is_post_churn\":{}}}",
                quoted(&q.query_id),
                quoted(q.regime.as_str()),
                quoted(&q.target_scope),
                quoted(&q.predicate.canonical_str()),
                q.phase_is_post_churn
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.label-filtered-ann-inputs.v1\",\"suite_id\":{},\"is_synthetic_scaling_test\":{},\"mneme_exact_chunk_limit\":{},\"predeclared_min_crossover_chunks\":{},\"initial_chunk_count\":{},\"churn_mutation_count\":{},\"top_k\":{},\"doc_top_k\":{},\"concurrent_readers\":{},\"queries\":[{}]}}\n",
        quoted(&suite.id),
        suite.is_synthetic_scaling_test,
        suite.feasibility_spec.mneme_exact_chunk_limit,
        suite.feasibility_spec.predeclared_min_crossover_chunks,
        suite.initial_chunks.len(),
        suite.churn_mutations.len(),
        suite.top_k,
        suite.doc_top_k,
        suite.concurrent_readers,
        qs.join(",\n")
    )
}

pub fn label_filtered_ann_report_json(report: &LabelFilteredAnnReport) -> String {
    let fg = &report.feasibility_gate;
    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|arm| {
            let m = &arm.metrics;
            let st = &arm.stats;
            let obs: Vec<_> = arm
                .observations
                .iter()
                .map(|o| {
                    format!(
                        "{{\"query_id\":{},\"regime\":{},\"phase_is_post_churn\":{},\"eligible_chunk_count\":{},\"visible_input_digest_sha256\":{},\"outcome_status\":{},\"empty_semantics\":{},\"returned_chunk_ids\":{},\"returned_doc_ids\":{},\"oracle_chunk_ids\":{},\"oracle_doc_ids\":{},\"chunk_hits\":{},\"doc_hits\":{},\"distance_eval_ops\":{}}}",
                        quoted(&o.query_id),
                        quoted(o.regime.as_str()),
                        o.phase_is_post_churn,
                        o.eligible_chunk_count,
                        quoted(&o.visible_input_digest_sha256),
                        quoted(&o.outcome_status),
                        quoted(o.empty_semantics.as_str()),
                        str_array(&o.returned_chunk_ids),
                        str_array(&o.returned_doc_ids),
                        str_array(&o.oracle_chunk_ids),
                        str_array(&o.oracle_doc_ids),
                        o.chunk_hits,
                        o.doc_hits,
                        o.distance_eval_ops
                    )
                })
                .collect();
            format!(
                "{{\"name\":{},\"kind\":{},\"is_approximate\":{},\"metrics\":{{\"chunk_recall_at_k\":{},\"doc_recall_at_k\":{},\"citation_relevance\":{},\"pre_churn_chunk_recall\":{},\"post_churn_chunk_recall\":{},\"answered_queries\":{},\"unavailable_queries\":{},\"non_exhaustive_empty_count\":{},\"ann_exhaustive_claim_violations\":{},\"logical_ops_p50\":{},\"logical_ops_p95\":{},\"logical_ops_p99\":{},\"total_query_ops\":{},\"concurrent_effective_query_ops\":{}}},\"stats\":{{\"build_ops\":{},\"update_ops\":{},\"rebuild_ops\":{},\"live_chunks\":{},\"tombstone_count\":{},\"tombstone_ratio_bp\":{},\"estimated_memory_bytes\":{},\"serial_query_access_only\":{},\"initial_frequency_ordered_labels\":{},\"post_build_random_assigned_labels\":{}}},\"observations\":[{}]}}",
                quoted(&arm.name),
                quoted(&arm.kind),
                arm.is_approximate,
                count_json(&m.chunk_recall_at_k),
                count_json(&m.doc_recall_at_k),
                count_json(&m.citation_relevance),
                count_json(&m.pre_churn_chunk_recall),
                count_json(&m.post_churn_chunk_recall),
                m.answered_queries,
                m.unavailable_queries,
                m.non_exhaustive_empty_count,
                m.ann_exhaustive_claim_violations,
                m.logical_ops_p50,
                m.logical_ops_p95,
                m.logical_ops_p99,
                m.total_query_ops,
                m.concurrent_effective_query_ops,
                st.build_ops,
                st.update_ops,
                st.rebuild_ops,
                st.live_chunks,
                st.tombstone_count,
                st.tombstone_ratio_bp,
                st.estimated_memory_bytes,
                st.serial_query_access_only,
                st.label_map.initial_frequency_ordered_count,
                st.label_map.post_build_random_assigned_count,
                obs.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.label-filtered-ann-report.v1\",\"suite_id\":{},\"is_synthetic_scaling_test\":{},\"corpus_manifest_digest_sha256\":{},\"concurrent_readers\":{},\"feasibility_gate\":{{\"mneme_exact_chunk_limit\":{},\"predeclared_min_crossover_chunks\":{},\"verdict\":{},\"rationale\":{},\"mneme_defaults_changed\":{}}},\"scaling_verdict\":{},\"physical_latency_and_rss_status\":{},\"arms\":[{}]}}\n",
        quoted(&report.suite_id),
        report.is_synthetic_scaling_test,
        quoted(&report.corpus_manifest_digest_sha256),
        report.concurrent_readers,
        fg.mneme_exact_chunk_limit,
        fg.predeclared_min_crossover_chunks,
        quoted(fg.verdict.as_str()),
        quoted(&fg.rationale),
        fg.mneme_defaults_changed,
        quoted(report.scaling_verdict.as_str()),
        quoted(&report.physical_latency_and_rss_status),
        arms.join(",\n")
    )
}

pub fn label_filtered_ann_summary_markdown(report: &LabelFilteredAnnReport) -> String {
    let fg = &report.feasibility_gate;
    let mut text = format!(
        "# DYLAN Label-Filtered ANN Comparison Report (#10)\n\nSuite: `{}` (synthetic scaling test: `{}`).\nMneme 512-chunk Feasibility Gate: **{}** (`{}`; Mneme defaults changed: `{}`).\nSynthetic Scaling Verdict: **{}**.\nPhysical CPU latency & RSS: `{}`.\nConcurrent readers modeled: `{}`.\n\n| Arm | Chunk Recall@k | Doc Recall@k | Pre-Churn | Post-Churn | p50/p95/p99 Ops | Concurrent Ops | Tombstones | Serial Only | Unavailable |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        report.suite_id,
        report.is_synthetic_scaling_test,
        fg.verdict.as_str(),
        fg.rationale,
        fg.mneme_defaults_changed,
        report.scaling_verdict.as_str(),
        report.physical_latency_and_rss_status,
        report.concurrent_readers
    );
    for arm in &report.arms {
        let m = &arm.metrics;
        let st = &arm.stats;
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {}/{}/{} | {} | {} ({}bp) | {} | {} |",
            arm.name,
            fraction(&m.chunk_recall_at_k),
            fraction(&m.doc_recall_at_k),
            fraction(&m.pre_churn_chunk_recall),
            fraction(&m.post_churn_chunk_recall),
            m.logical_ops_p50,
            m.logical_ops_p95,
            m.logical_ops_p99,
            m.concurrent_effective_query_ops,
            st.tombstone_count,
            st.tombstone_ratio_bp,
            st.serial_query_access_only,
            m.unavailable_queries
        )
        .expect("String write");
    }
    text.push_str("\nANN empty results are always tagged `ann_non_exhaustive_empty` and never imply exhaustive absence. Mneme defaults remain unchanged.\n");
    text
}
