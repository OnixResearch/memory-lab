//! Imperative-shell JSON and Markdown renderers for `sleep-replay-syntax-benchmark`.

use std::fmt::Write as FmtWrite;

use memory_lab::sleep_replay_syntax::{
    SleepReplaySyntaxReport, SleepReplaySyntaxSuite, SLEEP_REPLAY_SYNTAX_INPUTS_SCHEMA,
    SLEEP_REPLAY_SYNTAX_REPORT_SCHEMA,
};

use crate::json_codec::quoted;
use crate::render::{erratum_inputs_json, erratum_report_json};

pub fn sleep_replay_syntax_inputs_json(suite: &SleepReplaySyntaxSuite) -> String {
    let cases: Vec<String> = suite
        .replay_cases
        .iter()
        .map(|c| {
            let params: Vec<String> = c.params.iter().map(|p| quoted(p)).collect();
            let vectors: Vec<String> = c
                .vectors
                .iter()
                .map(|v| {
                    let args: Vec<String> = v.args.iter().map(i64::to_string).collect();
                    format!("{{\"args\":[{}],\"expected\":{}}}", args.join(","), v.expected)
                })
                .collect();
            format!(
                "{{\"id\":{},\"family\":{},\"params\":[{}],\"canonical_source\":{},\"vectors\":[{}]}}",
                quoted(&c.id),
                quoted(&c.family),
                params.join(","),
                quoted(&c.canonical_source),
                vectors.join(",")
            )
        })
        .collect();
    let cls_inputs = erratum_inputs_json(&suite.vault_cls_suite);
    let cls_trimmed = cls_inputs.trim_end();
    let r = &suite.wave_e2_reference;
    format!(
        "{{\"schema\":{},\"suite_id\":{},\"wave_e2_reference\":{{\"source_repo\":{},\"source_vault_note\":{},\"base_nll_fully_parenthesized_x10000\":{},\"base_nll_natural_x10000\":{},\"inflation_ratio_x100\":{},\"one_form_raw_pass\":{},\"m3_egglog_pass\":{},\"claim_status\":{}}},\"replay_cases\":[\n{}\n],\"vault_cls_inputs\":{}}}\n",
        quoted(SLEEP_REPLAY_SYNTAX_INPUTS_SCHEMA),
        quoted(&suite.id),
        quoted(&r.source_repo),
        quoted(&r.source_vault_note),
        r.base_nll_fully_parenthesized_x10000,
        r.base_nll_natural_x10000,
        r.inflation_ratio_x100,
        quoted(&r.one_form_raw_pass),
        quoted(&r.m3_egglog_pass),
        quoted(&r.claim_status),
        cases.join(",\n"),
        cls_trimmed
    )
}

pub fn sleep_replay_syntax_report_json(report: &SleepReplaySyntaxReport) -> String {
    let arms: Vec<String> = report
        .syntax_arms
        .iter()
        .map(|arm| {
            let outcomes: Vec<String> = arm
                .case_outcomes
                .iter()
                .map(|o| {
                    format!(
                        "{{\"case_id\":{},\"serialized_sha256\":{},\"parens_count\":{},\"token_count\":{},\"byte_len\":{},\"reparse_ok\":{},\"vectors_passed\":{},\"vectors_total\":{},\"semantically_preserved\":{},\"serialized_source\":{}}}",
                        quoted(&o.case_id),
                        quoted(&o.serialized_sha256),
                        o.parens_count,
                        o.token_count,
                        o.byte_len,
                        o.reparse_ok,
                        o.vectors_passed,
                        o.vectors_total,
                        o.semantically_preserved,
                        quoted(&o.serialized_source)
                    )
                })
                .collect();
            format!(
                "{{\"name\":{},\"cases_preserved\":{},\"cases_total\":{},\"vectors_passed\":{},\"vectors_total\":{},\"total_parens\":{},\"total_tokens\":{},\"total_bytes\":{},\"case_outcomes\":[{}]}}",
                quoted(&arm.name),
                arm.cases_preserved,
                arm.cases_total,
                arm.vectors_passed,
                arm.vectors_total,
                arm.total_parens,
                arm.total_tokens,
                arm.total_bytes,
                outcomes.join(",")
            )
        })
        .collect();

    let cls_summaries: Vec<String> = report
        .cls_collateral_summaries
        .iter()
        .map(|s| {
            format!(
                "{{\"arm_name\":{},\"unaffected_control_checks\":{},\"unaffected_control_hits\":{},\"collateral_bleed_count\":{},\"stale_verdict_leakage_hits\":{},\"transitive_retraction_hits\":{},\"transitive_retraction_total\":{},\"retracted_resurrection_hits\":{},\"supersession_adoption_hits\":{},\"supersession_adoption_total\":{}}}",
                quoted(&s.arm_name),
                s.unaffected_control_checks,
                s.unaffected_control_hits,
                s.collateral_bleed_count,
                s.stale_verdict_leakage_hits,
                s.transitive_retraction_hits,
                s.transitive_retraction_total,
                s.retracted_resurrection_hits,
                s.supersession_adoption_hits,
                s.supersession_adoption_total
            )
        })
        .collect();

    let controls: Vec<String> = report
        .negative_controls
        .iter()
        .map(|c| {
            format!(
                "{{\"name\":{},\"triggered_as_expected\":{},\"detail\":{}}}",
                quoted(&c.name),
                c.triggered_as_expected,
                quoted(&c.detail)
            )
        })
        .collect();

    let cls_report_raw = erratum_report_json(&report.vault_cls_report);
    let cls_trimmed = cls_report_raw.trim_end();
    let r = &report.wave_e2_reference;

    format!(
        "{{\"schema\":{},\"suite_id\":{},\"default_off_enforced\":{},\"enabled\":{},\"physical_telemetry_status\":{},\"wave_e2_reference\":{{\"source_repo\":{},\"source_vault_note\":{},\"base_nll_fully_parenthesized_x10000\":{},\"base_nll_natural_x10000\":{},\"inflation_ratio_x100\":{},\"one_form_raw_pass\":{},\"m3_egglog_pass\":{},\"claim_status\":{}}},\"natural_vs_full_paren_reduction_bps\":{},\"natural_vs_full_token_reduction_bps\":{},\"natural_vs_full_byte_reduction_bps\":{},\"syntax_arms\":[\n{}\n],\"cls_collateral_summaries\":[\n{}\n],\"negative_controls\":[\n{}\n],\"vault_cls_report\":{},\"overall_verdict\":{}}}\n",
        quoted(SLEEP_REPLAY_SYNTAX_REPORT_SCHEMA),
        quoted(&report.suite_id),
        report.default_off_enforced,
        report.enabled,
        quoted(&report.physical_telemetry_status),
        quoted(&r.source_repo),
        quoted(&r.source_vault_note),
        r.base_nll_fully_parenthesized_x10000,
        r.base_nll_natural_x10000,
        r.inflation_ratio_x100,
        quoted(&r.one_form_raw_pass),
        quoted(&r.m3_egglog_pass),
        quoted(&r.claim_status),
        report.natural_vs_full_paren_reduction_bps,
        report.natural_vs_full_token_reduction_bps,
        report.natural_vs_full_byte_reduction_bps,
        arms.join(",\n"),
        cls_summaries.join(",\n"),
        controls.join(",\n"),
        cls_trimmed,
        quoted(&report.overall_verdict)
    )
}

pub fn sleep_replay_syntax_summary_markdown(report: &SleepReplaySyntaxReport) -> String {
    let mut text = String::new();
    writeln!(
        text,
        "# Memory Lab Sleep-Replay Natural Syntax & RSI-Lab Vault 00..40 CLS Report"
    )
    .expect("String write");
    writeln!(
        text,
        "\nSuite `{}` | Overall verdict: `{}` | Default-off enforced: `{}` | Physical telemetry: `{}`.\n",
        report.suite_id,
        report.overall_verdict,
        report.default_off_enforced,
        report.physical_telemetry_status
    )
    .expect("String write");

    writeln!(
        text,
        "## Track 1: Precedence-Aware Natural-Syntax Sleep-Replay Serialization\n"
    )
    .expect("String write");
    writeln!(
        text,
        "- Pinned upstream Wave E2 reference (`{}`): fully-parenthesized base NLL `0.{:04}` vs natural `0.{:04}` (`{}.{:02}x` inflation; 1-form `{}` vs M=3 `{}`).",
        report.wave_e2_reference.claim_status,
        report.wave_e2_reference.base_nll_fully_parenthesized_x10000,
        report.wave_e2_reference.base_nll_natural_x10000,
        report.wave_e2_reference.inflation_ratio_x100 / 100,
        report.wave_e2_reference.inflation_ratio_x100 % 100,
        report.wave_e2_reference.one_form_raw_pass,
        report.wave_e2_reference.m3_egglog_pass
    )
    .expect("String write");
    writeln!(
        text,
        "- Natural vs fully-parenthesized reductions: parens `-{}.{:02}%`, lexical tokens `-{}.{:02}%`, bytes `-{}.{:02}%`.\n",
        report.natural_vs_full_paren_reduction_bps / 100,
        report.natural_vs_full_paren_reduction_bps % 100,
        report.natural_vs_full_token_reduction_bps / 100,
        report.natural_vs_full_token_reduction_bps % 100,
        report.natural_vs_full_byte_reduction_bps / 100,
        report.natural_vs_full_byte_reduction_bps % 100
    )
    .expect("String write");
    writeln!(
        text,
        "| Syntax Arm | Cases Preserved | VM Vectors Passed | Total Parens | Total Tokens | Total Bytes |"
    )
    .expect("String write");
    writeln!(text, "| --- | --- | --- | --- | --- | --- |").expect("String write");
    for arm in &report.syntax_arms {
        writeln!(
            text,
            "| `{}` | {}/{} | {}/{} | {} | {} | {} |",
            arm.name,
            arm.cases_preserved,
            arm.cases_total,
            arm.vectors_passed,
            arm.vectors_total,
            arm.total_parens,
            arm.total_tokens,
            arm.total_bytes
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Track 2: Real `rsi-lab` Vault `00..40` Supersession & Transitive-Retraction CLS Fixtures\n"
    )
    .expect("String write");
    writeln!(
        text,
        "Encodes verified empirical claim updates (Z6->Z7 zero-shot text & FP16 retractions; X5/X6 same-model zero-false-consensus retraction; Y6->Y6-v3 norm/gate drift supersession; E1 formal Egglog blind advance) plus 4 unaffected anchor controls.\n"
    )
    .expect("String write");
    writeln!(
        text,
        "| CLS Policy Arm | Accuracy | Transitive Retraction | Stale Leakage | Retracted Resurrection | Supersession Adoption | Collateral Bleed |"
    )
    .expect("String write");
    writeln!(text, "| --- | --- | --- | --- | --- | --- | --- |").expect("String write");
    for (arm, sum) in report
        .vault_cls_report
        .arms
        .iter()
        .zip(report.cls_collateral_summaries.iter())
    {
        writeln!(
            text,
            "| `{}` | {}/{} | {}/{} | {} | {} | {}/{} | {} ({}/{}) |",
            arm.name,
            arm.metrics.accuracy.hits,
            arm.metrics.accuracy.total,
            sum.transitive_retraction_hits,
            sum.transitive_retraction_total,
            sum.stale_verdict_leakage_hits,
            sum.retracted_resurrection_hits,
            sum.supersession_adoption_hits,
            sum.supersession_adoption_total,
            sum.collateral_bleed_count,
            sum.unaffected_control_hits,
            sum.unaffected_control_checks
        )
        .expect("String write");
    }

    writeln!(text, "\n## Executable Controls\n").expect("String write");
    for ctrl in &report.negative_controls {
        writeln!(
            text,
            "- `{}`: `{}` ({})",
            ctrl.name, ctrl.triggered_as_expected, ctrl.detail
        )
        .expect("String write");
    }
    text
}
