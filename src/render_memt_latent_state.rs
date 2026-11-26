//! Deterministic JSON and Markdown renderer for OnixResearch/memory-lab#19
//! (pinned MemT-1.0 latent FP32 delta-rule state vs explicit retractable
//! memory, default-off). Strictly imperative CLI shell only.

use std::fmt::Write as FmtWrite;

use memory_lab::bitemporal::ValidBound;
use memory_lab::memt_latent_state::{
    safe_ratio, ArmQueryOutcome, BitemporalGold, CorrectionGold, LatentStateCostMetrics,
    MemtComparisonReport, MemtComparisonSuite, ProvenanceCitation, SemanticAnswer,
    VisibleBitemporalEvent, VisibleCorrectionEvent, MEMT_LATENT_INPUTS_SCHEMA,
};
use memory_lab::Count;

use crate::json_codec::quoted;

fn valid_bound_label(b: ValidBound) -> String {
    match b {
        ValidBound::At(ts) => ts.to_rfc3339_utc(),
        ValidBound::Unbounded => "unbounded".into(),
        ValidBound::Unknown => "unknown".into(),
    }
}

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

fn opt_u64_json(opt: Option<u64>) -> String {
    match opt {
        Some(v) => v.to_string(),
        None => "null".into(),
    }
}

fn opt_u64_md(opt: Option<u64>) -> String {
    match opt {
        Some(v) => v.to_string(),
        None => "n/a".into(),
    }
}

fn provenance_json(p: &ProvenanceCitation) -> String {
    match p {
        ProvenanceCitation::Supported {
            assertion_ids,
            source_ids,
        } => format!(
            "{{\"status\":\"supported\",\"assertion_ids\":{},\"source_ids\":{}}}",
            str_array(assertion_ids),
            str_array(source_ids)
        ),
        ProvenanceCitation::Unsupported { reason } => format!(
            "{{\"status\":\"unsupported\",\"reason\":{}}}",
            quoted(reason)
        ),
    }
}

fn outcome_json(o: &ArmQueryOutcome) -> String {
    match o {
        ArmQueryOutcome::Answered(ans) => {
            let body = match ans {
                SemanticAnswer::Unknown => "{\"status\":\"unknown\"}".into(),
                SemanticAnswer::Value { value, provenance } => format!(
                    "{{\"status\":\"value\",\"value\":{},\"provenance\":{}}}",
                    quoted(value),
                    provenance_json(provenance)
                ),
                SemanticAnswer::RetractedAbstain {
                    erratum_status,
                    provenance,
                } => format!(
                    "{{\"status\":\"retracted_abstain\",\"erratum_status\":{},\"provenance\":{}}}",
                    quoted(erratum_status),
                    provenance_json(provenance)
                ),
                SemanticAnswer::Conflict { values, provenance } => format!(
                    "{{\"status\":\"conflict\",\"values\":{},\"provenance\":{}}}",
                    str_array(values),
                    provenance_json(provenance)
                ),
            };
            format!("{{\"outcome\":\"answered\",\"answer\":{body}}}")
        }
        ArmQueryOutcome::UnsupportedHistory { detail } => format!(
            "{{\"outcome\":\"unsupported_history\",\"detail\":{}}}",
            quoted(detail)
        ),
        ArmQueryOutcome::UnavailableExternalRuntime { detail } => format!(
            "{{\"outcome\":\"unavailable_external_runtime\",\"detail\":{}}}",
            quoted(detail)
        ),
    }
}

fn correction_gold_json(g: &CorrectionGold) -> String {
    match g {
        CorrectionGold::Unknown => "{\"status\":\"unknown\"}".into(),
        CorrectionGold::Value {
            value,
            assertion_ids,
            source_ids,
        } => format!(
            "{{\"status\":\"value\",\"value\":{},\"assertion_ids\":{},\"source_ids\":{}}}",
            quoted(value),
            str_array(assertion_ids),
            str_array(source_ids)
        ),
        CorrectionGold::RetractedAbstain {
            erratum_status,
            retracted_ids,
            source_ids,
        } => format!(
            "{{\"status\":\"retracted_abstain\",\"erratum_status\":{},\"retracted_ids\":{},\"source_ids\":{}}}",
            quoted(erratum_status),
            str_array(retracted_ids),
            str_array(source_ids)
        ),
        CorrectionGold::Conflict {
            values,
            assertion_ids,
            source_ids,
        } => format!(
            "{{\"status\":\"conflict\",\"values\":{},\"assertion_ids\":{},\"source_ids\":{}}}",
            str_array(values),
            str_array(assertion_ids),
            str_array(source_ids)
        ),
    }
}

fn bitemporal_gold_json(g: &BitemporalGold) -> String {
    match g {
        BitemporalGold::Unknown => "{\"status\":\"unknown\"}".into(),
        BitemporalGold::Value {
            value,
            assertion_ids,
            source_ids,
        } => format!(
            "{{\"status\":\"value\",\"value\":{},\"assertion_ids\":{},\"source_ids\":{}}}",
            quoted(value),
            str_array(assertion_ids),
            str_array(source_ids)
        ),
        BitemporalGold::Conflict {
            values,
            assertion_ids,
            source_ids,
        } => format!(
            "{{\"status\":\"conflict\",\"values\":{},\"assertion_ids\":{},\"source_ids\":{}}}",
            str_array(values),
            str_array(assertion_ids),
            str_array(source_ids)
        ),
    }
}

fn costs_json(c: &LatentStateCostMetrics) -> String {
    format!(
        "{{\"constant_state_floats\":{},\"constant_state_bytes\":{},\"safetensors_snapshot_unit_bytes\":{},\"safetensors_snapshots_saved\":{},\"safetensors_snapshots_retained\":{},\"safetensors_snapshots_loaded\":{},\"snapshot_storage_bytes\":{},\"explicit_record_bytes\":{},\"total_storage_bytes\":{},\"commit_true_writes\":{},\"commit_false_reads\":{},\"replay_rollbacks\":{},\"replay_turns_reencoded\":{},\"replay_tokens_reencoded\":{},\"replay_delta_ops\":{},\"total_delta_ops\":{},\"incremental_ops\":{},\"analytical_nano_snapshot_bytes_per_ckpt\":{},\"analytical_nano_retained_snapshot_bytes\":{}}}",
        c.constant_state_floats,
        c.constant_state_bytes,
        c.safetensors_snapshot_unit_bytes,
        c.safetensors_snapshots_saved,
        c.safetensors_snapshots_retained,
        c.safetensors_snapshots_loaded,
        c.snapshot_storage_bytes,
        c.explicit_record_bytes,
        c.total_storage_bytes,
        c.commit_true_writes,
        c.commit_false_reads,
        c.replay_rollbacks,
        c.replay_turns_reencoded,
        c.replay_tokens_reencoded,
        c.replay_delta_ops,
        c.total_delta_ops,
        c.incremental_ops,
        opt_u64_json(c.analytical_nano_snapshot_bytes_per_ckpt),
        opt_u64_json(c.analytical_nano_retained_snapshot_bytes),
    )
}

pub fn memt_latent_state_inputs_json(suite: &MemtComparisonSuite) -> String {
    let corr_cps: Vec<_> = suite
        .correction
        .checkpoints
        .iter()
        .map(|cp| {
            let evs: Vec<_> = cp
                .events
                .iter()
                .map(|ev| match ev {
                    VisibleCorrectionEvent::Assert {
                        id,
                        key,
                        value,
                        source_id,
                        supersedes,
                        token_count,
                    } => format!(
                        "{{\"op\":\"assert\",\"id\":{},\"key\":{},\"value\":{},\"source_id\":{},\"supersedes\":{},\"token_count\":{}}}",
                        quoted(id),
                        quoted(key),
                        quoted(value),
                        quoted(source_id),
                        str_array(supersedes),
                        token_count
                    ),
                    VisibleCorrectionEvent::Derive {
                        id,
                        key,
                        value,
                        source_id,
                        depends_on,
                        supersedes,
                        token_count,
                    } => format!(
                        "{{\"op\":\"derive\",\"id\":{},\"key\":{},\"value\":{},\"source_id\":{},\"depends_on\":{},\"supersedes\":{},\"token_count\":{}}}",
                        quoted(id),
                        quoted(key),
                        quoted(value),
                        quoted(source_id),
                        str_array(depends_on),
                        str_array(supersedes),
                        token_count
                    ),
                    VisibleCorrectionEvent::RetractWithErratum {
                        id,
                        reason,
                        erratum_status,
                        token_count,
                    } => format!(
                        "{{\"op\":\"retract_with_erratum\",\"id\":{},\"reason\":{},\"erratum_status\":{},\"token_count\":{}}}",
                        quoted(id),
                        quoted(reason),
                        quoted(erratum_status),
                        token_count
                    ),
                })
                .collect();
            let qs: Vec<_> = cp
                .queries
                .iter()
                .map(|q| {
                    format!(
                        "{{\"id\":{},\"key\":{}}}",
                        quoted(&q.visible.id),
                        quoted(&q.visible.key)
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

    let bt_cps: Vec<_> = suite
        .bitemporal
        .checkpoints
        .iter()
        .map(|cp| {
            let evs: Vec<_> = cp
                .commit
                .events
                .iter()
                .map(|ev| match ev {
                    VisibleBitemporalEvent::AssertFact {
                        id,
                        source_id,
                        entity,
                        predicate,
                        value,
                        kind,
                        valid_interval,
                        supersedes,
                        token_count,
                    } => format!(
                        "{{\"op\":\"assert_fact\",\"id\":{},\"source_id\":{},\"entity\":{},\"predicate\":{},\"value\":{},\"kind\":{},\"valid_from\":{},\"valid_to\":{},\"supersedes\":{},\"token_count\":{}}}",
                        quoted(id),
                        quoted(source_id),
                        quoted(entity),
                        quoted(predicate),
                        quoted(value),
                        quoted(kind.as_str()),
                        quoted(&valid_bound_label(valid_interval.valid_from)),
                        quoted(&valid_bound_label(valid_interval.valid_to)),
                        str_array(supersedes),
                        token_count
                    ),
                    VisibleBitemporalEvent::TruncateValidTime {
                        id,
                        source_id,
                        target_assertion_id,
                        new_valid_to,
                        reason,
                        token_count,
                    } => format!(
                        "{{\"op\":\"truncate_valid_time\",\"id\":{},\"source_id\":{},\"target_assertion_id\":{},\"new_valid_to\":{},\"reason\":{},\"token_count\":{}}}",
                        quoted(id),
                        quoted(source_id),
                        quoted(target_assertion_id),
                        quoted(&valid_bound_label(*new_valid_to)),
                        quoted(reason),
                        token_count
                    ),
                    VisibleBitemporalEvent::WithdrawFact {
                        id,
                        source_id,
                        target_assertion_id,
                        reason,
                        token_count,
                    } => format!(
                        "{{\"op\":\"withdraw_fact\",\"id\":{},\"source_id\":{},\"target_assertion_id\":{},\"reason\":{},\"token_count\":{}}}",
                        quoted(id),
                        quoted(source_id),
                        quoted(target_assertion_id),
                        quoted(reason),
                        token_count
                    ),
                    VisibleBitemporalEvent::EraseFact {
                        id,
                        source_id,
                        target_assertion_id,
                        reason,
                        token_count,
                    } => format!(
                        "{{\"op\":\"erase_fact\",\"id\":{},\"source_id\":{},\"target_assertion_id\":{},\"reason\":{},\"token_count\":{}}}",
                        quoted(id),
                        quoted(source_id),
                        quoted(target_assertion_id),
                        quoted(reason),
                        token_count
                    ),
                })
                .collect();
            let qs: Vec<_> = cp
                .queries
                .iter()
                .map(|q| {
                    format!(
                        "{{\"id\":{},\"entity\":{},\"predicate\":{},\"as_of_valid_time\":{},\"as_of_tx_time\":{},\"as_of_tx_rev\":{}}}",
                        quoted(&q.visible.id),
                        quoted(&q.visible.entity),
                        quoted(&q.visible.predicate),
                        quoted(&q.visible.as_of_valid_time.to_rfc3339_utc()),
                        quoted(&q.visible.as_of_tx_time.to_rfc3339_utc()),
                        q.visible.as_of_tx_rev
                    )
                })
                .collect();
            format!(
                "{{\"id\":{},\"tx_rev\":{},\"tx_time\":{},\"current_world_time\":{},\"events\":[{}],\"queries\":[{}]}}",
                quoted(&cp.id),
                cp.commit.tx_rev,
                quoted(&cp.commit.tx_time.to_rfc3339_utc()),
                quoted(&cp.current_world_time.to_rfc3339_utc()),
                evs.join(","),
                qs.join(",")
            )
        })
        .collect();

    format!(
        "{{\"schema\":{},\"suite_id\":{},\"correction_visible_digest_sha256\":{},\"bitemporal_visible_digest_sha256\":{},\"correction_suite\":{{\"id\":{},\"checkpoints\":[{}]}},\"bitemporal_suite\":{{\"id\":{},\"checkpoints\":[{}]}}}}
",
        quoted(MEMT_LATENT_INPUTS_SCHEMA),
        quoted(&suite.id),
        quoted(&suite.correction.visible_input_digest_sha256()),
        quoted(&suite.bitemporal.visible_input_digest_sha256()),
        quoted(&suite.correction.id),
        corr_cps.join(",\n"),
        quoted(&suite.bitemporal.id),
        bt_cps.join(",\n")
    )
}

pub fn memt_latent_state_report_json(report: &MemtComparisonReport) -> String {
    let pin = &report.upstream_pin;
    let ver = &report.engine_verification;

    let arms: Vec<_> = report
        .arms
        .iter()
        .map(|arm| {
            let cm = &arm.correction_metrics;
            let bm = &arm.bitemporal_metrics;
            let corr_obs: Vec<_> = arm
                .correction_observations
                .iter()
                .map(|o| {
                    format!(
                        "{{\"checkpoint\":{},\"query_id\":{},\"key\":{},\"kind\":{},\"expected\":{},\"observed\":{},\"semantic_correct\":{},\"stale_leaked\":{},\"provenance_exact\":{},\"provenance_unsupported\":{}}}",
                        quoted(&o.checkpoint_id),
                        quoted(&o.query_id),
                        quoted(&o.key),
                        quoted(o.kind.as_str()),
                        correction_gold_json(&o.expected),
                        outcome_json(&o.observed),
                        o.semantic_correct,
                        o.stale_leaked,
                        o.provenance_exact,
                        o.provenance_unsupported
                    )
                })
                .collect();
            let bt_obs: Vec<_> = arm
                .bitemporal_observations
                .iter()
                .map(|o| {
                    format!(
                        "{{\"checkpoint\":{},\"query_id\":{},\"entity\":{},\"predicate\":{},\"category\":{},\"as_of_valid_time\":{},\"as_of_tx_time\":{},\"as_of_tx_rev\":{},\"expected\":{},\"observed\":{},\"semantic_correct\":{},\"future_leaked\":{},\"provenance_exact\":{},\"provenance_unsupported\":{}}}",
                        quoted(&o.checkpoint_id),
                        quoted(&o.query_id),
                        quoted(&o.entity),
                        quoted(&o.predicate),
                        quoted(o.category.as_str()),
                        quoted(&o.as_of_valid_time.to_rfc3339_utc()),
                        quoted(&o.as_of_tx_time.to_rfc3339_utc()),
                        o.as_of_tx_rev,
                        bitemporal_gold_json(&o.expected),
                        outcome_json(&o.observed),
                        o.semantic_correct,
                        o.future_leaked,
                        o.provenance_exact,
                        o.provenance_unsupported
                    )
                })
                .collect();

            format!(
                "{{\"name\":{},\"description\":{},\"execution_boundary\":{},\"is_dense_latent\":{},\"supports_safetensors_rollback\":{},\"supports_explicit_provenance\":{},\"supports_transitive_lineage\":{},\"supports_bitemporal_history\":{},\"correction_metrics\":{{\"accuracy\":{},\"retraction_abstention\":{},\"transitive_invalidation\":{},\"stale_leakage\":{},\"postfix_supersession_refresh\":{},\"neighbor_preservation\":{},\"provenance_exact\":{},\"provenance_unsupported\":{}}},\"bitemporal_metrics\":{{\"overall_accuracy\":{},\"current_state\":{},\"world_time_history\":{},\"revision_time_history\":{},\"delayed_correction\":{},\"future_leakage\":{},\"policy_erasure_compliance\":{},\"boundary_or_unknown\":{},\"unsupported_queries\":{},\"provenance_exact\":{},\"provenance_unsupported\":{}}},\"correction_costs\":{},\"bitemporal_costs\":{},\"correction_observations\":[{}],\"bitemporal_observations\":[{}]}}",
                quoted(&arm.metadata.name),
                quoted(&arm.metadata.description),
                quoted(arm.metadata.execution_boundary.as_str()),
                arm.metadata.is_dense_latent,
                arm.metadata.supports_safetensors_rollback,
                arm.metadata.supports_explicit_provenance,
                arm.metadata.supports_transitive_lineage,
                arm.metadata.supports_bitemporal_history,
                count_json(&cm.accuracy),
                count_json(&cm.retraction_abstention),
                count_json(&cm.transitive_invalidation),
                count_json(&cm.stale_leakage),
                count_json(&cm.postfix_supersession_refresh),
                count_json(&cm.neighbor_preservation),
                count_json(&cm.provenance_exact),
                count_json(&cm.provenance_unsupported),
                count_json(&bm.overall_accuracy),
                count_json(&bm.current_state),
                count_json(&bm.world_time_history),
                count_json(&bm.revision_time_history),
                count_json(&bm.delayed_correction),
                count_json(&bm.future_leakage),
                count_json(&bm.policy_erasure_compliance),
                count_json(&bm.boundary_or_unknown),
                count_json(&bm.unsupported_queries),
                count_json(&bm.provenance_exact),
                count_json(&bm.provenance_unsupported),
                costs_json(&arm.correction_costs),
                costs_json(&arm.bitemporal_costs),
                corr_obs.join(","),
                bt_obs.join(",")
            )
        })
        .collect();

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
        "{{\"schema\":{},\"suite_id\":{},\"package_version\":{},\"default_off_harness\":{},\"opt_in_enabled\":{},\"physical_telemetry_status\":{},\"upstream_pin\":{{\"repo\":{},\"commit\":{},\"inspected_file\":{},\"paper\":{},\"license\":{},\"model_family\":{},\"analytical_nano_state_floats\":{},\"analytical_nano_state_bytes\":{},\"non_gating_upstream_claims\":{}}},\"correction_visible_digest_sha256\":{},\"bitemporal_visible_digest_sha256\":{},\"engine_verification\":{{\"harness_num_heads\":{},\"harness_head_dim\":{},\"harness_state_floats\":{},\"harness_raw_fp32_bytes\":{},\"safetensors_frame_bytes\":{},\"max_scalar_f32_diff\":{},\"scalar_parity_passed\":{},\"safetensors_roundtrip_bit_exact\":{},\"commit_false_bit_exact_immutable\":{}}},\"arms\":[{}],\"negative_controls\":[{}]}}\n",
        quoted(&report.schema),
        quoted(&report.suite_id),
        quoted(env!("CARGO_PKG_VERSION")),
        report.default_off_harness,
        report.opt_in_enabled,
        quoted(&report.physical_telemetry_status),
        quoted(&pin.repo),
        quoted(&pin.commit),
        quoted(&pin.inspected_file),
        quoted(&pin.paper),
        quoted(&pin.license),
        quoted(&pin.model_family),
        pin.analytical_nano_state_floats,
        pin.analytical_nano_state_bytes,
        pin.non_gating_upstream_claims,
        quoted(&report.correction_visible_digest_sha256),
        quoted(&report.bitemporal_visible_digest_sha256),
        ver.harness_num_heads,
        ver.harness_head_dim,
        ver.harness_state_floats,
        ver.harness_raw_fp32_bytes,
        ver.safetensors_frame_bytes,
        opt_f64_json(Some(ver.max_scalar_f32_diff), 10),
        ver.scalar_parity_passed,
        ver.safetensors_roundtrip_bit_exact,
        ver.commit_false_bit_exact_immutable,
        arms.join(",\n"),
        ncs.join(",\n")
    )
}

pub fn memt_latent_state_summary_markdown(report: &MemtComparisonReport) -> String {
    let mut md = String::new();
    let pin = &report.upstream_pin;
    let ver = &report.engine_verification;

    writeln!(
        md,
        "# Pinned MemT-1.0 Latent FP32 Delta-Rule State vs Explicit Retractable Memory (#19)\n"
    )
    .expect("String write");
    writeln!(
        md,
        "- Suite: `{}` (`default_off_harness={}`, `opt_in_enabled={}`)",
        report.suite_id, report.default_off_harness, report.opt_in_enabled
    )
    .expect("String write");
    writeln!(
        md,
        "- Upstream Pin: `{}@{}` (`{}`, `{}`, `{}`, `{}`)",
        pin.repo, pin.commit, pin.inspected_file, pin.paper, pin.license, pin.model_family
    )
    .expect("String write");
    writeln!(
        md,
        "- Non-gating upstream claims: `{}` | Physical telemetry: `{}`",
        pin.non_gating_upstream_claims, report.physical_telemetry_status
    )
    .expect("String write");
    writeln!(
        md,
        "- Analytical `MemT-1.0-Nano` state size (derived parameter projection, non-physical): `{}` FP32 floats (`{}` bytes/snapshot)",
        pin.analytical_nano_state_floats, pin.analytical_nano_state_bytes
    )
    .expect("String write");
    writeln!(
        md,
        "- Visible-input SHA-256 digests: correction=`{}` | bitemporal=`{}`\n",
        report.correction_visible_digest_sha256, report.bitemporal_visible_digest_sha256
    )
    .expect("String write");

    writeln!(
        md,
        "## Pure-Rust FP32 Gated DeltaNet-2 Engine Verification\n\n\
         - Harness tensor shape: `[{}, {}, {}]` (`{}` FP32 floats, `{}` raw FP32 bytes, `{}` `.safetensors` frame bytes)\n\
         - Independent scalar `f32` parity max diff: `{:.9}` (`passed={}`)\n\
         - `.safetensors` `save_state`/`create_session(state=...)` round-trip bit-exact: `{}`\n\
         - `commit=False` read-only snapshot bit-exact immutability: `{}`\n",
        ver.harness_num_heads,
        ver.harness_head_dim,
        ver.harness_head_dim,
        ver.harness_state_floats,
        ver.harness_raw_fp32_bytes,
        ver.safetensors_frame_bytes,
        ver.max_scalar_f32_diff,
        ver.scalar_parity_passed,
        ver.safetensors_roundtrip_bit_exact,
        ver.commit_false_bit_exact_immutable
    )
    .expect("String write");

    writeln!(
        md,
        "## Correction-Retraction & Transitive Invalidation\n\n\
         | Arm | Boundary | Accuracy | Retract Abstain | Transitive Inval | Stale Leakage | Post-Fix Refresh | Neighbor Pres | Prov Exact | Prov Unsupported |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for arm in &report.arms {
        let m = &arm.correction_metrics;
        writeln!(
            md,
            "| `{}` | `{}` | {} | {} | {} | {} | {} | {} | {} | {} |",
            arm.metadata.name,
            arm.metadata.execution_boundary.as_str(),
            fraction(&m.accuracy),
            fraction(&m.retraction_abstention),
            fraction(&m.transitive_invalidation),
            fraction(&m.stale_leakage),
            fraction(&m.postfix_supersession_refresh),
            fraction(&m.neighbor_preservation),
            fraction(&m.provenance_exact),
            fraction(&m.provenance_unsupported),
        )
        .expect("String write");
    }

    writeln!(
        md,
        "\n## Bitemporal Valid-Time vs Revision-Time (`as_of_valid_time` vs `as_of_tx_time`)\n\n\
         | Arm | Overall | Current | World-Time | Revision-Time | Delayed Corr | Future Leakage | Policy Erasure | Unsupported | Prov Exact | Prov Unsupported |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for arm in &report.arms {
        let m = &arm.bitemporal_metrics;
        writeln!(
            md,
            "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            arm.metadata.name,
            fraction(&m.overall_accuracy),
            fraction(&m.current_state),
            fraction(&m.world_time_history),
            fraction(&m.revision_time_history),
            fraction(&m.delayed_correction),
            fraction(&m.future_leakage),
            fraction(&m.policy_erasure_compliance),
            fraction(&m.unsupported_queries),
            fraction(&m.provenance_exact),
            fraction(&m.provenance_unsupported),
        )
        .expect("String write");
    }

    writeln!(
        md,
        "\n## Storage, `.safetensors` Snapshot, and Replay Cost Accounting\n\n\
         | Arm | Suite | State Bytes | Snaps Retained/Saved/Loaded | Snapshot Bytes | Explicit Bytes | Total Bytes | Rollbacks | Replay Turns/Tokens | Replay Delta Ops | Total Delta Ops | Incr Ops | Analytical Nano Retained Bytes |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for arm in &report.arms {
        for (suite_label, c) in [
            ("correction", &arm.correction_costs),
            ("bitemporal", &arm.bitemporal_costs),
        ] {
            writeln!(
                md,
                "| `{}` | `{}` | {} | {}/{}/{} | {} | {} | {} | {} | {}/{} | {} | {} | {} | {} |",
                arm.metadata.name,
                suite_label,
                c.constant_state_bytes,
                c.safetensors_snapshots_retained,
                c.safetensors_snapshots_saved,
                c.safetensors_snapshots_loaded,
                c.snapshot_storage_bytes,
                c.explicit_record_bytes,
                c.total_storage_bytes,
                c.replay_rollbacks,
                c.replay_turns_reencoded,
                c.replay_tokens_reencoded,
                c.replay_delta_ops,
                c.total_delta_ops,
                c.incremental_ops,
                opt_u64_md(c.analytical_nano_retained_snapshot_bytes),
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

    md.push_str("\nZero denominators are reported as `n/a (0 eligible)`, never 100%. `Unsupported` provenance and `UnsupportedHistory` outcomes are never collapsed into semantic `Unknown`. These deterministic `bounded_contract_harness` runs do not execute live `MemT-1.0-Pro` / `MemT-1.0-Nano` GPU weights (`unavailable_external_runtime`) and emit no physical hardware telemetry (`unavailable`). A run is complete only when `COMPLETE` is present.\n");
    md
}
