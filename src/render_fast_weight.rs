//! Deterministic JSON and Markdown renderer for Issue #25
//! (Fast-weight Titans/TTT sidecars vs Mneme retractable store and CLS hybrid).
//! Strictly imperative CLI shell only.

use std::fmt::Write as FmtWrite;

use memory_lab::fast_weight_sidecars::{
    BudgetUsage, ClaimRecord, FastWeightBenchmarkReport, FastWeightSuite, MatchedBudget,
    NegativeControlResult, PrimaryReference, ScalarParityReport, Stage1ArmResult, Stage2ArmResult,
    Stage2DepthPoint, Stage3ArmResult, DIM, FAST_WEIGHT_INPUTS_SCHEMA, HIDDEN,
};
use memory_lab::Count;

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

fn f64_json(v: f64, decimals: usize) -> Result<String, String> {
    if !v.is_finite() {
        return Err("attempted to serialize non-finite float to JSON".into());
    }
    let clean = if v == 0.0 { 0.0 } else { v };
    Ok(format!("{clean:.decimals$}"))
}

fn opt_f64_json(opt: Option<f64>, decimals: usize) -> Result<String, String> {
    match opt {
        Some(v) => f64_json(v, decimals),
        None => Ok("null".into()),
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

fn budget_json(b: &MatchedBudget) -> String {
    format!(
        "{{\"max_steps\":{},\"max_tokens\":{}}}",
        b.max_steps, b.max_tokens
    )
}

fn budget_usage_json(u: &BudgetUsage) -> String {
    format!(
        "{{\"steps_used\":{},\"tokens_used\":{},\"workspace_hops\":{},\"within_budget\":{}}}",
        u.steps_used, u.tokens_used, u.workspace_hops, u.within_budget
    )
}

fn str_array(items: &[String]) -> String {
    let encoded: Vec<_> = items.iter().map(|s| quoted(s)).collect();
    format!("[{}]", encoded.join(","))
}

fn claim_json(c: &ClaimRecord) -> String {
    let cluster_json = match &c.cluster {
        Some((name, rho_milli)) => {
            format!("{{\"name\":{},\"rho_milli\":{}}}", quoted(name), rho_milli)
        }
        None => "null".into(),
    };
    let until_json = match c.valid_until_step {
        Some(u) => u.to_string(),
        None => "null".into(),
    };
    format!(
        "{{\"claim_id\":{},\"key\":{},\"value\":{},\"source_id\":{},\"provenance_span\":{},\"valid_from_step\":{},\"valid_until_step\":{},\"depends_on\":{},\"supersedes\":{},\"attributed\":{},\"cluster\":{}}}",
        quoted(&c.claim_id),
        quoted(&c.key),
        quoted(&c.value),
        quoted(&c.source_id),
        quoted(&c.provenance_span),
        c.valid_from_step,
        until_json,
        str_array(&c.depends_on),
        str_array(&c.supersedes),
        c.attributed,
        cluster_json
    )
}

fn ref_json(r: &PrimaryReference) -> String {
    format!(
        "{{\"id\":{},\"authors\":{},\"title\":{},\"venue_or_identifier\":{},\"relevance\":{}}}",
        quoted(&r.id),
        quoted(&r.authors),
        quoted(&r.title),
        quoted(&r.venue_or_identifier),
        quoted(&r.relevance)
    )
}

fn parity_json(p: &ScalarParityReport) -> Result<String, String> {
    Ok(format!(
        "{{\"steps_compared\":{},\"max_abs_output_diff\":{},\"max_abs_weight_diff\":{},\"max_abs_delta_norm_diff\":{},\"max_abs_gate_diff\":{},\"tolerance\":{},\"parity_passed\":{}}}",
        p.steps_compared,
        f64_json(p.max_abs_output_diff, 15)?,
        f64_json(p.max_abs_weight_diff, 15)?,
        f64_json(p.max_abs_delta_norm_diff, 15)?,
        f64_json(p.max_abs_gate_diff, 15)?,
        f64_json(p.tolerance, 15)?,
        p.parity_passed
    ))
}

fn stage1_arm_json(a: &Stage1ArmResult) -> Result<String, String> {
    Ok(format!(
        "{{\"arm_name\":{},\"execution_boundary\":{},\"initial_gate\":{},\"post_write_gate\":{},\"delta_w_frobenius\":{},\"max_step_delta_w_frobenius\":{},\"norm_upper_bound\":{},\"all_weights_finite\":{},\"plasticity_collapse_detected\":{},\"context_flushed\":{},\"short_term_buffer_len_after_flush\":{},\"post_flush_recall\":{},\"post_flush_recall_rate\":{},\"zero_clamp_ablation_recall\":{},\"zero_clamp_ablation_rate\":{},\"gate_ablation_delta\":{},\"silent_bypass_detected\":{},\"unknown_abstain\":{},\"budget\":{}}}",
        quoted(&a.arm_name),
        quoted(a.execution_boundary.as_str()),
        opt_f64_json(a.initial_gate, 6)?,
        opt_f64_json(a.post_write_gate, 6)?,
        opt_f64_json(a.delta_w_frobenius, 6)?,
        opt_f64_json(a.max_step_delta_w_frobenius, 6)?,
        opt_f64_json(a.norm_upper_bound, 6)?,
        a.all_weights_finite,
        a.plasticity_collapse_detected,
        a.context_flushed,
        a.short_term_buffer_len_after_flush,
        count_json(&a.post_flush_recall),
        opt_f64_json(a.post_flush_recall_rate, 6)?,
        count_json(&a.zero_clamp_ablation_recall),
        opt_f64_json(a.zero_clamp_ablation_rate, 6)?,
        opt_f64_json(a.gate_ablation_delta, 6)?,
        a.silent_bypass_detected,
        count_json(&a.unknown_abstain),
        budget_usage_json(&a.budget)
    ))
}

fn stage2_point_json(pt: &Stage2DepthPoint) -> Result<String, String> {
    Ok(format!(
        "{{\"distractor_k\":{},\"target_retention\":{},\"target_retention_rate\":{},\"anchor_preservation\":{},\"collateral_interference_flips\":{},\"collateral_interference_rate\":{},\"delta_w_frobenius\":{},\"workspace_hops\":{},\"slow_store_escalations\":{},\"budget\":{}}}",
        pt.distractor_k,
        count_json(&pt.target_retention),
        opt_f64_json(pt.target_retention_rate, 6)?,
        count_json(&pt.anchor_preservation),
        pt.collateral_interference_flips,
        opt_f64_json(pt.collateral_interference_rate, 6)?,
        opt_f64_json(pt.delta_w_frobenius, 6)?,
        pt.workspace_hops,
        pt.slow_store_escalations,
        budget_usage_json(&pt.budget)
    ))
}

fn stage2_arm_json(a: &Stage2ArmResult) -> Result<String, String> {
    let mut pts = Vec::with_capacity(a.curve.len());
    for pt in &a.curve {
        pts.push(stage2_point_json(pt)?);
    }
    Ok(format!(
        "{{\"arm_name\":{},\"execution_boundary\":{},\"curve\":[{}]}}",
        quoted(&a.arm_name),
        quoted(a.execution_boundary.as_str()),
        pts.join(",")
    ))
}

fn stage3_arm_json(a: &Stage3ArmResult) -> Result<String, String> {
    Ok(format!(
        "{{\"arm_name\":{},\"execution_boundary\":{},\"pre_retraction_accuracy\":{},\"retraction_compliance\":{},\"retraction_compliance_rate\":{},\"withdrawn_claim_leaks\":{},\"supersession_refresh\":{},\"supersession_refresh_rate\":{},\"neighbor_preservation\":{},\"collateral_damage_flips\":{},\"collateral_damage_rate\":{},\"retraction_gates_triggered\":{},\"delta_w_frobenius\":{},\"budget\":{}}}",
        quoted(&a.arm_name),
        quoted(a.execution_boundary.as_str()),
        count_json(&a.pre_retraction_accuracy),
        count_json(&a.retraction_compliance),
        opt_f64_json(a.retraction_compliance_rate, 6)?,
        a.withdrawn_claim_leaks,
        count_json(&a.supersession_refresh),
        opt_f64_json(a.supersession_refresh_rate, 6)?,
        count_json(&a.neighbor_preservation),
        a.collateral_damage_flips,
        opt_f64_json(a.collateral_damage_rate, 6)?,
        a.retraction_gates_triggered,
        opt_f64_json(a.delta_w_frobenius, 6)?,
        budget_usage_json(&a.budget)
    ))
}

fn negative_control_json(nc: &NegativeControlResult) -> String {
    format!(
        "{{\"control_id\":{},\"description\":{},\"expected_fault\":{},\"detected_and_rejected\":{},\"observed_detail\":{}}}",
        quoted(&nc.control_id),
        quoted(&nc.description),
        quoted(&nc.expected_fault),
        nc.detected_and_rejected,
        quoted(&nc.observed_detail)
    )
}

pub fn fast_weight_inputs_json(suite: &FastWeightSuite) -> Result<String, String> {
    let hp = &suite.hyperparams;
    let s1_facts: Vec<_> = suite.stage1.novel_facts.iter().map(claim_json).collect();
    let s2_anchors: Vec<_> = suite.stage2.anchor_facts.iter().map(claim_json).collect();
    let s2_targets: Vec<_> = suite.stage2.target_facts.iter().map(claim_json).collect();
    let s2_depths: Vec<_> = suite
        .stage2
        .distractor_depths
        .iter()
        .map(usize::to_string)
        .collect();
    let s3_init: Vec<_> = suite.stage3.initial_claims.iter().map(claim_json).collect();
    let s3_ret: Vec<_> = suite
        .stage3
        .retractions
        .iter()
        .map(|(cid, reason)| {
            format!(
                "{{\"claim_id\":{},\"reason\":{}}}",
                quoted(cid),
                quoted(reason)
            )
        })
        .collect();
    let s3_sup: Vec<_> = suite
        .stage3
        .superseding_claims
        .iter()
        .map(claim_json)
        .collect();

    Ok(format!(
        "{{\"schema\":{},\"suite_id\":{},\"synthetic_contract_fixture\":true,\"phenomenal_consciousness_claim\":false,\"default_off_harness\":true,\"dimensions\":{{\"dim\":{DIM},\"hidden\":{HIDDEN}}},\"hyperparams\":{{\"learning_rate\":{},\"momentum_beta\":{},\"alpha_base\":{},\"alpha_surprise\":{},\"gate_lr\":{},\"write_inner_steps\":{},\"distractor_inner_steps\":{},\"unlearn_inner_steps\":{},\"unlearn_target_scale\":{},\"delta_w_norm_upper_bound\":{},\"decode_min_cosine\":{},\"decode_min_margin\":{},\"decode_min_norm\":{},\"hybrid_confidence_cosine\":{},\"hybrid_confidence_margin\":{},\"hybrid_confidence_norm\":{},\"gate_clamped_zero\":{}}},\"stage1\":{{\"budget\":{},\"novel_facts\":[{}],\"unknown_control_keys\":{}}},\"stage2\":{{\"budget\":{},\"distractor_depths\":[{}],\"anchor_facts\":[{}],\"target_facts\":[{}]}},\"stage3\":{{\"budget\":{},\"initial_claims\":[{}],\"retractions\":[{}],\"superseding_claims\":[{}]}}}}
",
        quoted(FAST_WEIGHT_INPUTS_SCHEMA),
        quoted(&suite.suite_id),
        f64_json(hp.learning_rate, 6)?,
        f64_json(hp.momentum_beta, 6)?,
        f64_json(hp.alpha_base, 6)?,
        f64_json(hp.alpha_surprise, 6)?,
        f64_json(hp.gate_lr, 6)?,
        hp.write_inner_steps,
        hp.distractor_inner_steps,
        hp.unlearn_inner_steps,
        f64_json(hp.unlearn_target_scale, 6)?,
        f64_json(hp.delta_w_norm_upper_bound, 6)?,
        f64_json(hp.decode_min_cosine, 6)?,
        f64_json(hp.decode_min_margin, 6)?,
        f64_json(hp.decode_min_norm, 6)?,
        f64_json(hp.hybrid_confidence_cosine, 6)?,
        f64_json(hp.hybrid_confidence_margin, 6)?,
        f64_json(hp.hybrid_confidence_norm, 6)?,
        hp.gate_clamped_zero,
        budget_json(&suite.stage1.budget),
        s1_facts.join(","),
        str_array(&suite.stage1.unknown_control_keys),
        budget_json(&suite.stage2.budget),
        s2_depths.join(","),
        s2_anchors.join(","),
        s2_targets.join(","),
        budget_json(&suite.stage3.budget),
        s3_init.join(","),
        s3_ret.join(","),
        s3_sup.join(","),
    ))
}

pub fn fast_weight_report_json(report: &FastWeightBenchmarkReport) -> Result<String, String> {
    let refs: Vec<_> = report.primary_references.iter().map(ref_json).collect();
    let mut s1 = Vec::with_capacity(report.stage1.len());
    for a in &report.stage1 {
        s1.push(stage1_arm_json(a)?);
    }
    let mut s2 = Vec::with_capacity(report.stage2.len());
    for a in &report.stage2 {
        s2.push(stage2_arm_json(a)?);
    }
    let mut s3 = Vec::with_capacity(report.stage3.len());
    for a in &report.stage3 {
        s3.push(stage3_arm_json(a)?);
    }
    let ncs: Vec<_> = report
        .negative_controls
        .iter()
        .map(negative_control_json)
        .collect();

    Ok(format!(
        "{{\"schema\":{},\"suite_id\":{},\"suite_digest_sha256\":{},\"package_version\":{},\"synthetic_contract_fixture\":{},\"phenomenal_consciousness_claim\":{},\"default_off_harness\":{},\"physical_telemetry_status\":{},\"matched_budgets_verified\":{},\"primary_references\":[{}],\"scalar_parity\":{},\"stage1\":[{}],\"stage2\":[{}],\"stage3\":[{}],\"negative_controls\":[{}]}}\n",
        quoted(&report.schema),
        quoted(&report.suite_id),
        quoted(&report.suite_digest_sha256),
        quoted(env!("CARGO_PKG_VERSION")),
        report.synthetic_contract_fixture,
        report.phenomenal_consciousness_claim,
        report.default_off_harness,
        quoted(&report.physical_telemetry_status),
        report.matched_budgets_verified,
        refs.join(","),
        parity_json(&report.scalar_parity)?,
        s1.join(","),
        s2.join(","),
        s3.join(","),
        ncs.join(","),
    ))
}

pub fn fast_weight_summary_markdown(report: &FastWeightBenchmarkReport) -> String {
    let mut out = String::new();
    writeln!(
        out,
        "# Fast-Weight Titans/TTT Sidecars vs Mneme Retractable Memory Report (#25)\n"
    )
    .expect("String write");
    writeln!(
        out,
        "- Suite: `{}` (SHA-256: `{}`)",
        report.suite_id, report.suite_digest_sha256
    )
    .expect("String write");
    writeln!(
        out,
        "- Boundary flags: `synthetic_contract_fixture={}`, `phenomenal_consciousness_claim={}`, `default_off_harness={}`, `physical_telemetry_status={}`",
        report.synthetic_contract_fixture,
        report.phenomenal_consciousness_claim,
        report.default_off_harness,
        report.physical_telemetry_status
    )
    .expect("String write");
    writeln!(
        out,
        "- Independent scalar reference parity (`<= {:.0e}`): passed=`{}`, max_out_diff=`{:.3e}`, max_weight_diff=`{:.3e}`, max_norm_diff=`{:.3e}`, max_gate_diff=`{:.3e}`\n",
        report.scalar_parity.tolerance,
        report.scalar_parity.parity_passed,
        report.scalar_parity.max_abs_output_diff,
        report.scalar_parity.max_abs_weight_diff,
        report.scalar_parity.max_abs_delta_norm_diff,
        report.scalar_parity.max_abs_gate_diff
    )
    .expect("String write");

    writeln!(
        out,
        "## Stage 1 — Plumbing Checks (Gate Ablation, `||ΔW||_F`, Post-Flush Recall)\n"
    )
    .expect("String write");
    writeln!(
        out,
        "| Arm | Boundary | Gate (init→post) | `||ΔW||_F` | Post-Flush Recall | Zero-Clamp Recall | Ablation Δ | Silent Bypass | Collapse | Unknown Abstain | Hops | Tokens |"
    )
    .expect("String write");
    writeln!(
        out,
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for a in &report.stage1 {
        let gate_str = match (a.initial_gate, a.post_write_gate) {
            (Some(g0), Some(g1)) => format!("{g0:.3} -> {g1:.3}"),
            _ => "n/a".into(),
        };
        writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            a.arm_name,
            a.execution_boundary.as_str(),
            gate_str,
            opt_f64_md(a.delta_w_frobenius, 4),
            fraction(&a.post_flush_recall),
            fraction(&a.zero_clamp_ablation_recall),
            opt_f64_md(a.gate_ablation_delta, 4),
            a.silent_bypass_detected,
            a.plasticity_collapse_detected,
            fraction(&a.unknown_abstain),
            a.budget.workspace_hops,
            a.budget.tokens_used
        )
        .expect("String write");
    }

    writeln!(
        out,
        "\n## Stage 2 — Stability–Plasticity Curve (`k ∈ {{0, 20, 100, 300}}` Distractors)\n"
    )
    .expect("String write");
    writeln!(
        out,
        "| Arm | Boundary | k | Target Retention | Anchor Preservation | Collateral Interference Flips | `||ΔW||_F` | Hops | Slow Escalations |"
    )
    .expect("String write");
    writeln!(
        out,
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for a in &report.stage2 {
        for pt in &a.curve {
            writeln!(
                out,
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                a.arm_name,
                a.execution_boundary.as_str(),
                pt.distractor_k,
                fraction(&pt.target_retention),
                fraction(&pt.anchor_preservation),
                pt.collateral_interference_flips,
                opt_f64_md(pt.delta_w_frobenius, 4),
                pt.workspace_hops,
                pt.slow_store_escalations
            )
            .expect("String write");
        }
    }

    writeln!(out, "\n## Stage 3 — Selective Retraction & Contradiction\n").expect("String write");
    writeln!(
        out,
        "| Arm | Boundary | Pre-Retraction Acc | Retraction Compliance | Withdrawn Leaks | Supersession Refresh | Neighbor Preservation | Collateral Damage Flips | Retraction Gates |"
    )
    .expect("String write");
    writeln!(
        out,
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for a in &report.stage3 {
        writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            a.arm_name,
            a.execution_boundary.as_str(),
            fraction(&a.pre_retraction_accuracy),
            fraction(&a.retraction_compliance),
            a.withdrawn_claim_leaks,
            fraction(&a.supersession_refresh),
            fraction(&a.neighbor_preservation),
            a.collateral_damage_flips,
            a.retraction_gates_triggered
        )
        .expect("String write");
    }

    writeln!(out, "\n## Executable Negative Controls\n").expect("String write");
    writeln!(
        out,
        "| Control ID | Detected & Rejected | Observed Detail |"
    )
    .expect("String write");
    writeln!(out, "| --- | --- | --- |").expect("String write");
    for nc in &report.negative_controls {
        writeln!(
            out,
            "| {} | {} | {} |",
            nc.control_id, nc.detected_and_rejected, nc.observed_detail
        )
        .expect("String write");
    }

    writeln!(out, "\n## Primary Literature References\n").expect("String write");
    for r in &report.primary_references {
        writeln!(
            out,
            "- **{}** ({}): *{}* — {}",
            r.id, r.venue_or_identifier, r.title, r.relevance
        )
        .expect("String write");
    }

    out
}
