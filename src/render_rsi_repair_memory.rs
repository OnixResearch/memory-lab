//! Imperative-shell closed-schema JSON decoder, SHA-256-sealed JSON renderer,
//! and Markdown summary generator for `rsi-repair-memory-*` CLI subcommands.

use std::collections::BTreeMap;

use memory_lab::rsi_repair_memory::{
    ArmSummary, ArmTaskOutcome, BatchRetrievalReport, BatchRetrievalRequest, ExclusionSet,
    FingerprintSha256, LeakageViolation, MemoryAbLiftReceipt, MemoryArm, PairedAbEvaluationInput,
    PairedComparison, PairedTaskArmOutcomes, PatternSplit, RepairErrorCode, RepairMemoryError,
    RepairPatternEntry, RepairQuery, RetrievalOutcome, RetrievedRepairPattern,
    REPAIR_MEMORY_AB_INPUT_SCHEMA, REPAIR_MEMORY_AB_RECEIPT_SCHEMA,
    REPAIR_MEMORY_BENCHMARK_INPUTS_SCHEMA, REPAIR_MEMORY_BENCHMARK_REPORT_SCHEMA,
    REPAIR_MEMORY_RETRIEVAL_REPORT_SCHEMA, REPAIR_MEMORY_RETRIEVAL_REQUEST_SCHEMA,
};
use memory_lab::rsi_repair_memory_fixture::{
    NegativeControlCheck, RsiRepairMemoryBenchmarkReport, RsiRepairMemoryBenchmarkSuite,
};
use memory_lab::sha256::sha256_hex;

use crate::json_codec::{
    expect_array, expect_bool, expect_object, expect_opt_string, expect_string,
    expect_string_array, expect_uint, parse_json_with_limits, quoted, reject_extra_fields,
    take_field, JsonValue, MAX_REPAIR_JSON_ARRAY_ITEMS, MAX_REPAIR_MEMORY_INPUT_BYTES,
};

pub struct ParsedRetrievalPayload {
    pub exclusions: ExclusionSet,
    pub entries: Vec<RepairPatternEntry>,
    pub request: BatchRetrievalRequest,
}

pub struct ParsedAbPayload {
    pub exclusions: ExclusionSet,
    pub entries: Vec<RepairPatternEntry>,
    pub evaluation: PairedAbEvaluationInput,
}

/// Append a deterministic SHA-256 seal field `"receipt_sha256"` to a JSON object
/// string whose body ends with `}`.
///
/// Independent verifier strips `,"receipt_sha256":"<64hex>"}` from the end,
/// appends `}`, and checks `sha256(body) == receipt_sha256`.
pub fn seal_json_object(body_without_newline: &str) -> String {
    let sha = sha256_hex(body_without_newline.as_bytes());
    let prefix = body_without_newline
        .strip_suffix('}')
        .unwrap_or(body_without_newline);
    format!("{prefix},\"receipt_sha256\":{}}}\n", quoted(&sha))
}

fn parse_exclusions(value: JsonValue, ctx: &str) -> Result<ExclusionSet, String> {
    let mut obj = expect_object(value, ctx)?;
    let fps = match obj.remove("fingerprints") {
        Some(v) => expect_string_array(v, &format!("{ctx}.fingerprints"))?,
        None => Vec::new(),
    };
    let task_ids = match obj.remove("task_ids") {
        Some(v) => expect_string_array(v, &format!("{ctx}.task_ids"))?,
        None => Vec::new(),
    };
    let families = match obj.remove("families") {
        Some(v) => expect_string_array(v, &format!("{ctx}.families"))?,
        None => Vec::new(),
    };
    reject_extra_fields(&obj, ctx)?;

    let mut exclusions = ExclusionSet::new();
    for raw_fp in fps {
        let fp = FingerprintSha256::parse(&raw_fp, "exclusions.fingerprints")
            .map_err(|e| e.to_string())?;
        exclusions.add_fingerprint(fp).map_err(|e| e.to_string())?;
    }
    for tid in task_ids {
        exclusions.add_task_id(tid).map_err(|e| e.to_string())?;
    }
    for fam in families {
        exclusions.add_family(fam).map_err(|e| e.to_string())?;
    }
    Ok(exclusions)
}

fn parse_entry(value: JsonValue, ctx: &str) -> Result<RepairPatternEntry, String> {
    let mut obj = expect_object(value, ctx)?;
    let entry_id = expect_string(take_field(&mut obj, "entry_id", ctx)?, "entry_id")?;
    let source_task_id = expect_string(
        take_field(&mut obj, "source_task_id", ctx)?,
        "source_task_id",
    )?;
    let split_raw = expect_string(take_field(&mut obj, "split", ctx)?, "split")?;
    let split = PatternSplit::parse_wire(&split_raw).map_err(|e| e.to_string())?;
    let family = expect_string(take_field(&mut obj, "family", ctx)?, "family")?;
    let content_fp_raw = expect_string(
        take_field(&mut obj, "content_fingerprint", ctx)?,
        "content_fingerprint",
    )?;
    let content_fingerprint = FingerprintSha256::parse(&content_fp_raw, "content_fingerprint")
        .map_err(|e| e.to_string())?;
    let alpha_ssa_fingerprint = match obj.remove("alpha_ssa_fingerprint") {
        Some(v) => match expect_opt_string(v, "alpha_ssa_fingerprint")? {
            Some(raw) => Some(
                FingerprintSha256::parse(&raw, "alpha_ssa_fingerprint")
                    .map_err(|e| e.to_string())?,
            ),
            None => None,
        },
        None => None,
    };
    let bug_signature =
        expect_string(take_field(&mut obj, "bug_signature", ctx)?, "bug_signature")?;
    let error_code_raw = expect_string(take_field(&mut obj, "error_code", ctx)?, "error_code")?;
    let error_code = RepairErrorCode::parse_wire(&error_code_raw).map_err(|e| e.to_string())?;
    let counterexample_pattern = expect_string(
        take_field(&mut obj, "counterexample_pattern", ctx)?,
        "counterexample_pattern",
    )?;
    let repair_pattern = expect_string(
        take_field(&mut obj, "repair_pattern", ctx)?,
        "repair_pattern",
    )?;
    let verified_public_and_hidden = expect_bool(
        take_field(&mut obj, "verified_public_and_hidden", ctx)?,
        "verified_public_and_hidden",
    )?;
    let generation_tag = expect_string(
        take_field(&mut obj, "generation_tag", ctx)?,
        "generation_tag",
    )?;
    reject_extra_fields(&obj, ctx)?;

    Ok(RepairPatternEntry {
        entry_id,
        source_task_id,
        split,
        family,
        content_fingerprint,
        alpha_ssa_fingerprint,
        bug_signature,
        error_code,
        counterexample_pattern,
        repair_pattern,
        verified_public_and_hidden,
        generation_tag,
    })
}

fn parse_query(value: JsonValue, ctx: &str) -> Result<RepairQuery, String> {
    let mut obj = expect_object(value, ctx)?;
    let query_task_id =
        expect_string(take_field(&mut obj, "query_task_id", ctx)?, "query_task_id")?;
    let query_fingerprint = match obj.remove("query_fingerprint") {
        Some(v) => match expect_opt_string(v, "query_fingerprint")? {
            Some(raw) => Some(
                FingerprintSha256::parse(&raw, "query_fingerprint").map_err(|e| e.to_string())?,
            ),
            None => None,
        },
        None => None,
    };
    let bug_signature =
        expect_string(take_field(&mut obj, "bug_signature", ctx)?, "bug_signature")?;
    let error_code_raw = expect_string(take_field(&mut obj, "error_code", ctx)?, "error_code")?;
    let error_code = RepairErrorCode::parse_wire(&error_code_raw).map_err(|e| e.to_string())?;
    let counterexample_pattern = expect_string(
        take_field(&mut obj, "counterexample_pattern", ctx)?,
        "counterexample_pattern",
    )?;
    let family_hint = match obj.remove("family_hint") {
        Some(v) => expect_opt_string(v, "family_hint")?,
        None => None,
    };
    reject_extra_fields(&obj, ctx)?;

    Ok(RepairQuery {
        query_task_id,
        query_fingerprint,
        bug_signature,
        error_code,
        counterexample_pattern,
        family_hint,
    })
}

fn parse_arm_task_outcome(value: JsonValue, ctx: &str) -> Result<ArmTaskOutcome, String> {
    let mut obj = expect_object(value, ctx)?;
    let passed = expect_bool(take_field(&mut obj, "passed", ctx)?, "passed")?;
    let public_passed = expect_bool(take_field(&mut obj, "public_passed", ctx)?, "public_passed")?;
    let hidden_passed = expect_bool(take_field(&mut obj, "hidden_passed", ctx)?, "hidden_passed")?;
    let retrieved_entry_ids = expect_string_array(
        take_field(&mut obj, "retrieved_entry_ids", ctx)?,
        "retrieved_entry_ids",
    )?;
    let memory_context_bytes_u64 = expect_uint(
        take_field(&mut obj, "memory_context_bytes", ctx)?,
        "memory_context_bytes",
    )?;
    let memory_context_bytes = usize::try_from(memory_context_bytes_u64)
        .map_err(|_| format!("{ctx}.memory_context_bytes overflows usize"))?;
    let hidden_leak_detected = expect_bool(
        take_field(&mut obj, "hidden_leak_detected", ctx)?,
        "hidden_leak_detected",
    )?;
    reject_extra_fields(&obj, ctx)?;

    Ok(ArmTaskOutcome {
        passed,
        public_passed,
        hidden_passed,
        retrieved_entry_ids,
        memory_context_bytes,
        hidden_leak_detected,
    })
}

fn parse_paired_record(value: JsonValue, ctx: &str) -> Result<PairedTaskArmOutcomes, String> {
    let mut obj = expect_object(value, ctx)?;
    let task_id = expect_string(take_field(&mut obj, "task_id", ctx)?, "task_id")?;
    let task_fp_raw = expect_string(
        take_field(&mut obj, "task_fingerprint", ctx)?,
        "task_fingerprint",
    )?;
    let task_fingerprint =
        FingerprintSha256::parse(&task_fp_raw, "task_fingerprint").map_err(|e| e.to_string())?;
    let active = parse_arm_task_outcome(
        take_field(&mut obj, "active", ctx)?,
        &format!("{ctx}.active"),
    )?;
    let placebo_shuffled = parse_arm_task_outcome(
        take_field(&mut obj, "placebo_shuffled", ctx)?,
        &format!("{ctx}.placebo_shuffled"),
    )?;
    let none = parse_arm_task_outcome(take_field(&mut obj, "none", ctx)?, &format!("{ctx}.none"))?;
    reject_extra_fields(&obj, ctx)?;

    Ok(PairedTaskArmOutcomes {
        task_id,
        task_fingerprint,
        active,
        placebo_shuffled,
        none,
    })
}

fn parse_root_object(
    raw: &[u8],
    expected_schema: &str,
) -> Result<BTreeMap<String, JsonValue>, String> {
    let root = parse_json_with_limits(
        raw,
        MAX_REPAIR_MEMORY_INPUT_BYTES,
        MAX_REPAIR_JSON_ARRAY_ITEMS,
    )?;
    let mut obj = expect_object(root, "root")?;
    let schema = expect_string(take_field(&mut obj, "schema", "root")?, "schema")?;
    if schema != expected_schema {
        return Err(format!(
            "unsupported schema '{schema}'; expected '{expected_schema}'"
        ));
    }
    Ok(obj)
}

pub fn parse_retrieval_request_json(raw: &[u8]) -> Result<ParsedRetrievalPayload, String> {
    let mut obj = parse_root_object(raw, REPAIR_MEMORY_RETRIEVAL_REQUEST_SCHEMA)?;
    let exclusions = match obj.remove("exclusions") {
        Some(v) => parse_exclusions(v, "exclusions")?,
        None => ExclusionSet::new(),
    };
    let entries_raw = expect_array(take_field(&mut obj, "entries", "root")?, "entries")?;
    let mut entries = Vec::with_capacity(entries_raw.len());
    for (i, item) in entries_raw.into_iter().enumerate() {
        entries.push(parse_entry(item, &format!("entries[{i}]"))?);
    }
    let arm_raw = expect_string(take_field(&mut obj, "arm", "root")?, "arm")?;
    let arm = MemoryArm::parse_wire(&arm_raw).map_err(|e| e.to_string())?;
    let top_k_u64 = expect_uint(take_field(&mut obj, "top_k", "root")?, "top_k")?;
    let top_k = usize::try_from(top_k_u64).map_err(|_| "top_k overflows usize".to_string())?;
    let shuffle_seed = expect_uint(
        take_field(&mut obj, "shuffle_seed", "root")?,
        "shuffle_seed",
    )?;
    let queries_raw = expect_array(take_field(&mut obj, "queries", "root")?, "queries")?;
    let mut queries = Vec::with_capacity(queries_raw.len());
    for (i, item) in queries_raw.into_iter().enumerate() {
        queries.push(parse_query(item, &format!("queries[{i}]"))?);
    }
    reject_extra_fields(&obj, "root")?;

    Ok(ParsedRetrievalPayload {
        exclusions,
        entries,
        request: BatchRetrievalRequest {
            arm,
            top_k,
            shuffle_seed,
            queries,
        },
    })
}

pub fn parse_ab_input_json(raw: &[u8]) -> Result<ParsedAbPayload, String> {
    let mut obj = parse_root_object(raw, REPAIR_MEMORY_AB_INPUT_SCHEMA)?;
    let experiment_id = expect_string(
        take_field(&mut obj, "experiment_id", "root")?,
        "experiment_id",
    )?;
    let generation_tag = expect_string(
        take_field(&mut obj, "generation_tag", "root")?,
        "generation_tag",
    )?;
    let eval_split_raw = expect_string(take_field(&mut obj, "eval_split", "root")?, "eval_split")?;
    let eval_split = PatternSplit::parse_wire(&eval_split_raw).map_err(|e| e.to_string())?;
    let exclusions = match obj.remove("exclusions") {
        Some(v) => parse_exclusions(v, "exclusions")?,
        None => ExclusionSet::new(),
    };
    let entries_raw = expect_array(take_field(&mut obj, "entries", "root")?, "entries")?;
    let mut entries = Vec::with_capacity(entries_raw.len());
    for (i, item) in entries_raw.into_iter().enumerate() {
        entries.push(parse_entry(item, &format!("entries[{i}]"))?);
    }
    let records_raw = expect_array(take_field(&mut obj, "records", "root")?, "records")?;
    let mut records = Vec::with_capacity(records_raw.len());
    for (i, item) in records_raw.into_iter().enumerate() {
        records.push(parse_paired_record(item, &format!("records[{i}]"))?);
    }
    reject_extra_fields(&obj, "root")?;

    Ok(ParsedAbPayload {
        exclusions,
        entries,
        evaluation: PairedAbEvaluationInput {
            experiment_id,
            generation_tag,
            eval_split,
            records,
        },
    })
}

// ---------------------------------------------------------------------------
// JSON Renderers (Deterministic, Zero Host Paths, SHA-256 Sealed)
// ---------------------------------------------------------------------------

fn render_opt_str(value: Option<&str>) -> String {
    match value {
        Some(s) => quoted(s),
        None => "null".to_string(),
    }
}

fn render_hit_json(hit: &RetrievedRepairPattern) -> String {
    format!(
        "{{\"rank\":{},\"entry_id\":{},\"source_task_id\":{},\"family\":{},\"bug_signature\":{},\"error_code\":{},\"counterexample_pattern\":{},\"repair_pattern\":{},\"score_milli\":{},\"canonical_prompt_bytes\":{}}}",
        hit.rank,
        quoted(&hit.entry_id),
        quoted(&hit.source_task_id),
        quoted(&hit.family),
        quoted(&hit.bug_signature),
        quoted(hit.error_code.as_str()),
        quoted(&hit.counterexample_pattern),
        quoted(&hit.repair_pattern),
        hit.score_milli,
        hit.canonical_prompt_bytes
    )
}

fn render_retrieval_outcome_json(outcome: &RetrievalOutcome) -> String {
    let hits: Vec<String> = outcome.hits.iter().map(render_hit_json).collect();
    format!(
        "{{\"query_task_id\":{},\"arm\":{},\"top_k_requested\":{},\"matched_active_k\":{},\"shuffle_seed\":{},\"self_leak_blocked_count\":{},\"placebo_overlap_with_active\":{},\"placebo_disjoint_from_active\":{},\"context_bytes\":{},\"hits\":[{}]}}",
        quoted(&outcome.query_task_id),
        quoted(outcome.arm.as_str()),
        outcome.top_k_requested,
        outcome.matched_active_k,
        outcome.shuffle_seed,
        outcome.self_leak_blocked_count,
        outcome.placebo_overlap_with_active,
        outcome.placebo_disjoint_from_active,
        outcome.context_bytes,
        hits.join(",")
    )
}

fn render_batch_retrieval_inner_json(report: &BatchRetrievalReport) -> String {
    let outcomes: Vec<String> = report
        .outcomes
        .iter()
        .map(render_retrieval_outcome_json)
        .collect();
    format!(
        "{{\"schema\":{},\"verdict\":\"PASS\",\"passed\":true,\"arm\":{},\"top_k\":{},\"shuffle_seed\":{},\"store_entry_count\":{},\"store_digest_sha256\":{},\"exclusions_digest_sha256\":{},\"query_count\":{},\"total_hits\":{},\"total_context_bytes\":{},\"total_self_leak_blocked\":{},\"outcomes\":[{}]}}",
        quoted(REPAIR_MEMORY_RETRIEVAL_REPORT_SCHEMA),
        quoted(report.arm.as_str()),
        report.top_k,
        report.shuffle_seed,
        report.store_entry_count,
        quoted(&report.store_digest_sha256),
        quoted(&report.exclusions_digest_sha256),
        report.query_count,
        report.total_hits,
        report.total_context_bytes,
        report.total_self_leak_blocked,
        outcomes.join(",")
    )
}

pub fn render_batch_retrieval_sealed_json(report: &BatchRetrievalReport) -> String {
    seal_json_object(&render_batch_retrieval_inner_json(report))
}

pub fn render_fail_closed_error_json(schema: &str, err: &RepairMemoryError) -> String {
    let body = format!(
        "{{\"schema\":{},\"verdict\":\"FAIL_CLOSED_LEAKAGE\",\"passed\":false,\"error_code\":{},\"detail\":{}}}",
        quoted(schema),
        quoted(err.error_code()),
        quoted(&err.to_string())
    );
    seal_json_object(&body)
}

fn render_arm_summary_json(s: &ArmSummary) -> String {
    format!(
        "{{\"arm\":{},\"passed\":{},\"total\":{},\"public_passed\":{},\"hidden_passed\":{},\"pass_rate_bps\":{},\"total_retrieved_entries\":{},\"total_memory_context_bytes\":{}}}",
        quoted(s.arm.as_str()),
        s.passed,
        s.total,
        s.public_passed,
        s.hidden_passed,
        s.pass_rate_bps,
        s.total_retrieved_entries,
        s.total_memory_context_bytes
    )
}

fn render_paired_comparison_json(c: &PairedComparison) -> String {
    format!(
        "{{\"arm_a\":{},\"arm_b\":{},\"total_pairs\":{},\"arm_a_wins\":{},\"arm_b_wins\":{},\"both_pass\":{},\"both_fail\":{},\"net_gain\":{},\"delta_bps\":{},\"p_one_sided_millionths\":{}}}",
        quoted(c.arm_a.as_str()),
        quoted(c.arm_b.as_str()),
        c.total_pairs,
        c.arm_a_wins,
        c.arm_b_wins,
        c.both_pass,
        c.both_fail,
        c.net_gain,
        c.delta_bps,
        c.p_one_sided_millionths
    )
}

fn render_violation_json(v: &LeakageViolation) -> String {
    format!(
        "{{\"error_code\":{},\"subject_id\":{},\"detail\":{}}}",
        quoted(v.kind.error_code()),
        quoted(&v.subject_id),
        quoted(&v.detail)
    )
}

fn render_ab_receipt_inner_json(receipt: &MemoryAbLiftReceipt) -> String {
    let violations: Vec<String> = receipt
        .leakage_violations
        .iter()
        .map(render_violation_json)
        .collect();
    format!(
        "{{\"schema\":{},\"experiment_id\":{},\"generation_tag\":{},\"eval_split\":{},\"verdict\":{},\"passed\":{},\"custody_clean\":{},\"zero_overlap_verified\":{},\"zero_hidden_leak_verified\":{},\"store_entry_count\":{},\"store_digest_sha256\":{},\"exclusions_digest_sha256\":{},\"eval_task_count\":{},\"arms\":{{\"active\":{},\"placebo_shuffled\":{},\"none\":{}}},\"paired_comparisons\":{{\"active_vs_none\":{},\"active_vs_placebo\":{},\"placebo_vs_none\":{}}},\"leakage_violation_count\":{},\"leakage_violations\":[{}]}}",
        quoted(REPAIR_MEMORY_AB_RECEIPT_SCHEMA),
        quoted(&receipt.experiment_id),
        quoted(&receipt.generation_tag),
        quoted(receipt.eval_split.as_str()),
        quoted(receipt.verdict.as_str()),
        receipt.verdict.custody_clean(),
        receipt.verdict.custody_clean(),
        receipt.zero_overlap_verified,
        receipt.zero_hidden_leak_verified,
        receipt.store_entry_count,
        quoted(&receipt.store_digest_sha256),
        quoted(&receipt.exclusions_digest_sha256),
        receipt.eval_task_count,
        render_arm_summary_json(&receipt.active_summary),
        render_arm_summary_json(&receipt.placebo_summary),
        render_arm_summary_json(&receipt.none_summary),
        render_paired_comparison_json(&receipt.active_vs_none),
        render_paired_comparison_json(&receipt.active_vs_placebo),
        render_paired_comparison_json(&receipt.placebo_vs_none),
        receipt.leakage_violations.len(),
        violations.join(",")
    )
}

pub fn render_ab_receipt_sealed_json(receipt: &MemoryAbLiftReceipt) -> String {
    seal_json_object(&render_ab_receipt_inner_json(receipt))
}

fn render_negative_control_json(c: &NegativeControlCheck) -> String {
    format!(
        "{{\"control_id\":{},\"expected_error_code\":{},\"observed_error_code\":{},\"passed\":{}}}",
        quoted(&c.control_id),
        quoted(&c.expected_error_code),
        quoted(&c.observed_error_code),
        c.passed
    )
}

pub fn render_benchmark_inputs_json(suite: &RsiRepairMemoryBenchmarkSuite) -> String {
    let entries: Vec<String> = suite
        .dev_entries
        .iter()
        .map(|e| {
            format!(
                "{{\"entry_id\":{},\"source_task_id\":{},\"split\":{},\"family\":{},\"content_fingerprint\":{},\"alpha_ssa_fingerprint\":{},\"error_code\":{},\"generation_tag\":{}}}",
                quoted(&e.entry_id),
                quoted(&e.source_task_id),
                quoted(e.split.as_str()),
                quoted(&e.family),
                quoted(e.content_fingerprint.as_str()),
                render_opt_str(e.alpha_ssa_fingerprint.as_ref().map(FingerprintSha256::as_str)),
                quoted(e.error_code.as_str()),
                quoted(&e.generation_tag)
            )
        })
        .collect();
    let queries: Vec<String> = suite
        .eval_queries
        .iter()
        .map(|q| {
            format!(
                "{{\"query_task_id\":{},\"error_code\":{},\"bug_signature\":{}}}",
                quoted(&q.query_task_id),
                quoted(q.error_code.as_str()),
                quoted(&q.bug_signature)
            )
        })
        .collect();
    format!(
        "{{\"schema\":{},\"suite_id\":{},\"generation_tag\":{},\"top_k\":{},\"shuffle_seed\":{},\"exclusions_digest_sha256\":{},\"excluded_fingerprint_count\":{},\"excluded_task_id_count\":{},\"dev_entries\":[{}],\"eval_queries\":[{}]}}\n",
        quoted(REPAIR_MEMORY_BENCHMARK_INPUTS_SCHEMA),
        quoted(&suite.id),
        quoted(&suite.generation_tag),
        suite.top_k,
        suite.shuffle_seed,
        quoted(&suite.exclusions.seal_sha256()),
        suite.exclusions.fingerprints().len(),
        suite.exclusions.task_ids().len(),
        entries.join(","),
        queries.join(",")
    )
}

pub fn render_benchmark_report_sealed_json(report: &RsiRepairMemoryBenchmarkReport) -> String {
    let retrievals: Vec<String> = report
        .retrieval_by_arm
        .iter()
        .map(render_batch_retrieval_inner_json)
        .collect();
    let controls: Vec<String> = report
        .negative_controls
        .iter()
        .map(render_negative_control_json)
        .collect();
    let body = format!(
        "{{\"schema\":{},\"suite_id\":{},\"generation_tag\":{},\"store_entry_count\":{},\"store_digest_sha256\":{},\"exclusions_digest_sha256\":{},\"all_controls_passed\":{},\"retrieval_by_arm\":[{}],\"primary_ab_receipt\":{},\"confounded_control_receipt\":{},\"negative_controls\":[{}]}}",
        quoted(REPAIR_MEMORY_BENCHMARK_REPORT_SCHEMA),
        quoted(&report.suite_id),
        quoted(&report.generation_tag),
        report.store_entry_count,
        quoted(&report.store_digest_sha256),
        quoted(&report.exclusions_digest_sha256),
        report.all_controls_passed,
        retrievals.join(","),
        render_ab_receipt_inner_json(&report.primary_ab_receipt),
        render_ab_receipt_inner_json(&report.confounded_control_receipt),
        controls.join(",")
    );
    seal_json_object(&body)
}

pub fn render_retrieval_inputs_summary_json(payload: &ParsedRetrievalPayload) -> String {
    format!(
        "{{\"schema\":{},\"arm\":{},\"top_k\":{},\"shuffle_seed\":{},\"entry_count\":{},\"query_count\":{},\"exclusions_digest_sha256\":{}}}\n",
        quoted(REPAIR_MEMORY_RETRIEVAL_REQUEST_SCHEMA),
        quoted(payload.request.arm.as_str()),
        payload.request.top_k,
        payload.request.shuffle_seed,
        payload.entries.len(),
        payload.request.queries.len(),
        quoted(&payload.exclusions.seal_sha256())
    )
}

pub fn render_ab_inputs_summary_json(payload: &ParsedAbPayload) -> String {
    format!(
        "{{\"schema\":{},\"experiment_id\":{},\"generation_tag\":{},\"eval_split\":{},\"entry_count\":{},\"eval_task_count\":{},\"exclusions_digest_sha256\":{}}}\n",
        quoted(REPAIR_MEMORY_AB_INPUT_SCHEMA),
        quoted(&payload.evaluation.experiment_id),
        quoted(&payload.evaluation.generation_tag),
        quoted(payload.evaluation.eval_split.as_str()),
        payload.entries.len(),
        payload.evaluation.records.len(),
        quoted(&payload.exclusions.seal_sha256())
    )
}

// ---------------------------------------------------------------------------
// Markdown Summaries (Aggregate-Only, Zero Host Paths)
// ---------------------------------------------------------------------------

pub fn render_retrieval_summary_md(report: &BatchRetrievalReport) -> String {
    let mut out = String::new();
    out.push_str("# RSI Repair-Pattern Memory Retrieval Receipt\n\n");
    out.push_str(&format!(
        "- Arm: `{}` | Top-K: `{}` | Seed: `{}`\n",
        report.arm.as_str(),
        report.top_k,
        report.shuffle_seed
    ));
    out.push_str(&format!(
        "- Store Entries: `{}` | Queries: `{}` | Total Hits: `{}` | Total Context Bytes: `{}`\n",
        report.store_entry_count, report.query_count, report.total_hits, report.total_context_bytes
    ));
    out.push_str(&format!(
        "- Self-Leak Blocked: `{}` | Store SHA-256: `{}`\n",
        report.total_self_leak_blocked, report.store_digest_sha256
    ));
    out
}

pub fn render_fail_closed_summary_md(title: &str, err: &RepairMemoryError) -> String {
    format!(
        "# {title}\n\n- Verdict: `FAIL_CLOSED_LEAKAGE`\n- Error Code: `{}`\n- Detail: `{}`\n- COMPLETE marker intentionally omitted.\n",
        err.error_code(),
        err
    )
}

pub fn render_ab_receipt_summary_md(receipt: &MemoryAbLiftReceipt) -> String {
    let mut out = String::new();
    out.push_str("# RSI Repair-Pattern Memory Paired A/B Lift Receipt\n\n");
    out.push_str(&format!(
        "- Experiment: `{}` | Generation: `{}` | Split: `{}`\n",
        receipt.experiment_id,
        receipt.generation_tag,
        receipt.eval_split.as_str()
    ));
    out.push_str(&format!(
        "- Verdict: `{}` | Zero Overlap: `{}` | Zero Hidden Leak: `{}`\n\n",
        receipt.verdict.as_str(),
        receipt.zero_overlap_verified,
        receipt.zero_hidden_leak_verified
    ));
    out.push_str(
        "| Arm | Passed | Total | Pass Rate (bps) | Retrieved Entries | Context Bytes |\n",
    );
    out.push_str("| --- | --- | --- | --- | --- | --- |\n");
    for s in [
        &receipt.active_summary,
        &receipt.placebo_summary,
        &receipt.none_summary,
    ] {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            s.arm.as_str(),
            s.passed,
            s.total,
            s.pass_rate_bps,
            s.total_retrieved_entries,
            s.total_memory_context_bytes
        ));
    }
    out.push_str("\n| Comparison | Wins | Losses | Net Gain | Delta (bps) | Exact 1-Sided p (millionths) |\n");
    out.push_str("| --- | --- | --- | --- | --- | --- |\n");
    for c in [
        &receipt.active_vs_none,
        &receipt.active_vs_placebo,
        &receipt.placebo_vs_none,
    ] {
        out.push_str(&format!(
            "| {} vs {} | {} | {} | {} | {} | {} |\n",
            c.arm_a.as_str(),
            c.arm_b.as_str(),
            c.arm_a_wins,
            c.arm_b_wins,
            c.net_gain,
            c.delta_bps,
            c.p_one_sided_millionths
        ));
    }
    out
}

pub fn render_benchmark_summary_md(report: &RsiRepairMemoryBenchmarkReport) -> String {
    let mut out = String::new();
    out.push_str("# Memory Lab: RSI Repair-Pattern Memory Benchmark\n\n");
    out.push_str(&format!(
        "Suite: `{}` | Generation: `{}` | Store Entries: `{}` | All Controls Passed: `{}`\n\n",
        report.suite_id,
        report.generation_tag,
        report.store_entry_count,
        report.all_controls_passed
    ));
    out.push_str("## Retrieval Arms\n\n");
    out.push_str("| Arm | Queries | Total Hits | Context Bytes |\n| --- | --- | --- | --- |\n");
    for r in &report.retrieval_by_arm {
        out.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            r.arm.as_str(),
            r.query_count,
            r.total_hits,
            r.total_context_bytes
        ));
    }
    out.push_str("\n## Primary Paired A/B Lift\n\n");
    out.push_str(&render_ab_receipt_summary_md(&report.primary_ab_receipt));
    out.push_str("\n## Placebo-Confounded Control\n\n");
    out.push_str(&render_ab_receipt_summary_md(
        &report.confounded_control_receipt,
    ));
    out
}
