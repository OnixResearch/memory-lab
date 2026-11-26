//! Deterministic JSON and Markdown renderer for OnixResearch/memory-lab#23
//! (closed-loop ontology construction + SHACL/OWL validation comparison,
//! `arXiv:2604.20795`, default-off). Strictly imperative CLI shell only.

use std::fmt::Write as FmtWrite;

use memory_lab::bitemporal::ValidBound;
use memory_lab::ontology_shacl::{
    safe_ratio, ArmQueryOutcome, BitemporalGold, BitemporalTripleAssertion, CorrectionGold,
    OntologyShaclReport, OntologyShaclSuite, OntologyValidationMetrics, ProvenanceCitation,
    SemanticAnswer, VisibleBitemporalEvent, VisibleCorrectionEvent, ONTOLOGY_SHACL_INPUTS_SCHEMA,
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

fn opt_f64_json(opt: Option<f64>, decimals: usize) -> String {
    match opt {
        Some(v) if v.is_finite() => {
            let clean = if v == 0.0 { 0.0 } else { v };
            format!("{clean:.decimals$}")
        }
        _ => "null".into(),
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

fn validation_json(v: &OntologyValidationMetrics) -> String {
    format!(
        "{{\"shacl_validation_passes\":{},\"closed_loop_repair_iterations\":{},\"repairs_succeeded\":{},\"repairs_quarantined\":{},\"revalidation_passes_on_retraction\":{},\"violations_caught_total\":{},\"violations_caught_disjointness\":{},\"violations_caught_domain_range\":{},\"violations_caught_cardinality\":{},\"violations_missed_total\":{},\"violations_missed_disjointness\":{},\"violations_missed_domain_range\":{},\"violations_missed_cardinality\":{},\"spurious_violations\":{},\"explicit_record_bytes\":{},\"incremental_ops\":{}}}",
        v.shacl_validation_passes,
        v.closed_loop_repair_iterations,
        v.repairs_succeeded,
        v.repairs_quarantined,
        v.revalidation_passes_on_retraction,
        v.violations_caught_total,
        v.violations_caught_disjointness,
        v.violations_caught_domain_range,
        v.violations_caught_cardinality,
        v.violations_missed_total,
        v.violations_missed_disjointness,
        v.violations_missed_domain_range,
        v.violations_missed_cardinality,
        v.spurious_violations,
        v.explicit_record_bytes,
        v.incremental_ops
    )
}

pub fn ontology_shacl_inputs_json(suite: &OntologyShaclSuite) -> String {
    let classes: Vec<_> = suite.schema.classes.iter().map(|c| quoted(c)).collect();
    let disjoints: Vec<_> = suite
        .schema
        .disjoint_pairs
        .iter()
        .map(|(a, b)| format!("[{},{}]", quoted(a), quoted(b)))
        .collect();
    let shapes: Vec<_> = suite
        .schema
        .predicate_shapes
        .values()
        .map(|s| {
            format!(
                "{{\"predicate\":{},\"rdfs_domain\":{},\"rdfs_range\":{},\"sh_max_count\":{}}}",
                quoted(&s.predicate),
                quoted(&s.domain_class),
                quoted(&s.range_type),
                s.max_count
                    .map_or_else(|| "null".to_string(), |n| n.to_string())
            )
        })
        .collect();

    let corr_cps: Vec<_> = suite
        .correction
        .checkpoints
        .iter()
        .map(|cp| {
            let evs: Vec<_> = cp
                .events
                .iter()
                .map(|ev| match ev {
                    VisibleCorrectionEvent::AssertTriple {
                        id,
                        source_id,
                        subject,
                        proposed_subject_type,
                        predicate,
                        proposed_object,
                        proposed_object_type,
                        supersedes,
                        repair_option,
                        token_count,
                    } => format!(
                        "{{\"op\":\"assert_triple\",\"id\":{},\"source_id\":{},\"subject\":{},\"proposed_subject_type\":{},\"predicate\":{},\"proposed_object\":{},\"proposed_object_type\":{},\"supersedes\":{},\"has_repair_option\":{},\"token_count\":{}}}",
                        quoted(id),
                        quoted(source_id),
                        quoted(subject),
                        quoted(proposed_subject_type),
                        quoted(predicate),
                        quoted(proposed_object),
                        quoted(proposed_object_type),
                        str_array(supersedes),
                        repair_option.is_some(),
                        token_count
                    ),
                    VisibleCorrectionEvent::DeriveTriple {
                        id,
                        source_id,
                        subject,
                        proposed_subject_type,
                        predicate,
                        proposed_object,
                        proposed_object_type,
                        depends_on,
                        supersedes,
                        repair_option,
                        token_count,
                    } => format!(
                        "{{\"op\":\"derive_triple\",\"id\":{},\"source_id\":{},\"subject\":{},\"proposed_subject_type\":{},\"predicate\":{},\"proposed_object\":{},\"proposed_object_type\":{},\"depends_on\":{},\"supersedes\":{},\"has_repair_option\":{},\"token_count\":{}}}",
                        quoted(id),
                        quoted(source_id),
                        quoted(subject),
                        quoted(proposed_subject_type),
                        quoted(predicate),
                        quoted(proposed_object),
                        quoted(proposed_object_type),
                        str_array(depends_on),
                        str_array(supersedes),
                        repair_option.is_some(),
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
                        "{{\"id\":{},\"subject\":{},\"predicate\":{},\"kind\":{}}}",
                        quoted(&q.visible.id),
                        quoted(&q.visible.subject),
                        quoted(&q.visible.predicate),
                        quoted(q.kind.as_str())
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
                    VisibleBitemporalEvent::AssertTripleFact(fact) => {
                        let BitemporalTripleAssertion {
                            id,
                            source_id,
                            subject,
                            proposed_subject_type,
                            predicate,
                            proposed_object,
                            proposed_object_type,
                            kind,
                            valid_interval,
                            depends_on,
                            supersedes,
                            repair_option,
                            token_count,
                        } = fact.as_ref();
                        format!(
                        "{{\"op\":\"assert_triple_fact\",\"id\":{},\"source_id\":{},\"subject\":{},\"proposed_subject_type\":{},\"predicate\":{},\"proposed_object\":{},\"proposed_object_type\":{},\"kind\":{},\"valid_from\":{},\"valid_to\":{},\"depends_on\":{},\"supersedes\":{},\"has_repair_option\":{},\"token_count\":{}}}",
                        quoted(id),
                        quoted(source_id),
                        quoted(subject),
                        quoted(proposed_subject_type),
                        quoted(predicate),
                        quoted(proposed_object),
                        quoted(proposed_object_type),
                        quoted(kind.as_str()),
                        quoted(&valid_bound_label(valid_interval.valid_from)),
                        quoted(&valid_bound_label(valid_interval.valid_to)),
                        str_array(depends_on),
                        str_array(supersedes),
                        repair_option.is_some(),
                        token_count
                    )
                    }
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
                        "{{\"id\":{},\"subject\":{},\"predicate\":{},\"category\":{},\"as_of_valid_time\":{},\"as_of_tx_time\":{},\"as_of_tx_rev\":{}}}",
                        quoted(&q.visible.id),
                        quoted(&q.visible.subject),
                        quoted(&q.visible.predicate),
                        quoted(q.category.as_str()),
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
        "{{\"schema\":{},\"suite_id\":{},\"schema_digest_sha256\":{},\"correction_visible_digest_sha256\":{},\"bitemporal_visible_digest_sha256\":{},\"ontology_schema\":{{\"schema_id\":{},\"classes\":[{}],\"owl_disjoint_with\":[{}],\"predicate_shapes\":[{}]}},\"correction_suite\":{{\"id\":{},\"checkpoints\":[{}]}},\"bitemporal_suite\":{{\"id\":{},\"checkpoints\":[{}]}}}} \n",
        quoted(ONTOLOGY_SHACL_INPUTS_SCHEMA),
        quoted(&suite.id),
        quoted(&suite.schema.visible_digest_sha256()),
        quoted(&suite.correction.visible_input_digest_sha256(&suite.schema)),
        quoted(&suite.bitemporal.visible_input_digest_sha256(&suite.schema)),
        quoted(&suite.schema.schema_id),
        classes.join(","),
        disjoints.join(","),
        shapes.join(","),
        quoted(&suite.correction.id),
        corr_cps.join(",\n"),
        quoted(&suite.bitemporal.id),
        bt_cps.join(",\n")
    )
}

pub fn ontology_shacl_report_json(report: &OntologyShaclReport) -> String {
    let ref_info = &report.upstream_reference;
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
                        "{{\"checkpoint_id\":{},\"query_id\":{},\"subject\":{},\"predicate\":{},\"kind\":{},\"expected\":{},\"observed\":{},\"semantic_correct\":{},\"contradiction_or_stale_leaked\":{},\"provenance_exact\":{},\"provenance_unsupported\":{}}}",
                        quoted(&o.checkpoint_id),
                        quoted(&o.query_id),
                        quoted(&o.subject),
                        quoted(&o.predicate),
                        quoted(o.kind.as_str()),
                        correction_gold_json(&o.expected),
                        outcome_json(&o.observed),
                        o.semantic_correct,
                        o.contradiction_or_stale_leaked,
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
                        "{{\"checkpoint_id\":{},\"query_id\":{},\"subject\":{},\"predicate\":{},\"category\":{},\"as_of_valid_time\":{},\"as_of_tx_time\":{},\"as_of_tx_rev\":{},\"expected\":{},\"observed\":{},\"semantic_correct\":{},\"contradiction_or_future_leaked\":{},\"provenance_exact\":{},\"provenance_unsupported\":{}}}",
                        quoted(&o.checkpoint_id),
                        quoted(&o.query_id),
                        quoted(&o.subject),
                        quoted(&o.predicate),
                        quoted(o.category.as_str()),
                        quoted(&o.as_of_valid_time.to_rfc3339_utc()),
                        quoted(&o.as_of_tx_time.to_rfc3339_utc()),
                        o.as_of_tx_rev,
                        bitemporal_gold_json(&o.expected),
                        outcome_json(&o.observed),
                        o.semantic_correct,
                        o.contradiction_or_future_leaked,
                        o.provenance_exact,
                        o.provenance_unsupported
                    )
                })
                .collect();
            format!(
                "{{\"name\":{},\"description\":{},\"execution_boundary\":{},\"validates_shacl_owl\":{},\"closed_loop_repair_enabled\":{},\"retraction_revalidation_enabled\":{},\"supports_explicit_provenance\":{},\"supports_transitive_lineage\":{},\"supports_bitemporal_history\":{},\"correction_metrics\":{{\"accuracy\":{},\"retraction_abstention\":{},\"transitive_invalidation\":{},\"contradiction_or_stale_leakage\":{},\"schema_repair_recovery\":{},\"hallucination_rejection\":{},\"disjointness_conflict_detection\":{},\"cardinality_conflict_detection\":{},\"postfix_supersession_refresh\":{},\"neighbor_preservation\":{},\"provenance_exact\":{},\"provenance_unsupported\":{}}},\"bitemporal_metrics\":{{\"overall_accuracy\":{},\"current_state\":{},\"world_time_history\":{},\"revision_time_history\":{},\"delayed_correction\":{},\"contradiction_or_future_leakage\":{},\"policy_erasure_compliance\":{},\"boundary_or_unknown\":{},\"unsupported_queries\":{},\"provenance_exact\":{},\"provenance_unsupported\":{}}},\"correction_validation\":{},\"bitemporal_validation\":{},\"correction_observations\":[{}],\"bitemporal_observations\":[{}]}}",
                quoted(&arm.metadata.name),
                quoted(&arm.metadata.description),
                quoted(arm.metadata.execution_boundary.as_str()),
                arm.metadata.validates_shacl_owl,
                arm.metadata.closed_loop_repair_enabled,
                arm.metadata.retraction_revalidation_enabled,
                arm.metadata.supports_explicit_provenance,
                arm.metadata.supports_transitive_lineage,
                arm.metadata.supports_bitemporal_history,
                count_json(&cm.accuracy),
                count_json(&cm.retraction_abstention),
                count_json(&cm.transitive_invalidation),
                count_json(&cm.contradiction_or_stale_leakage),
                count_json(&cm.schema_repair_recovery),
                count_json(&cm.hallucination_rejection),
                count_json(&cm.disjointness_conflict_detection),
                count_json(&cm.cardinality_conflict_detection),
                count_json(&cm.postfix_supersession_refresh),
                count_json(&cm.neighbor_preservation),
                count_json(&cm.provenance_exact),
                count_json(&cm.provenance_unsupported),
                count_json(&bm.overall_accuracy),
                count_json(&bm.current_state),
                count_json(&bm.world_time_history),
                count_json(&bm.revision_time_history),
                count_json(&bm.delayed_correction),
                count_json(&bm.contradiction_or_future_leakage),
                count_json(&bm.policy_erasure_compliance),
                count_json(&bm.boundary_or_unknown),
                count_json(&bm.unsupported_queries),
                count_json(&bm.provenance_exact),
                count_json(&bm.provenance_unsupported),
                validation_json(&arm.correction_validation),
                validation_json(&arm.bitemporal_validation),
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
        "{{\"schema\":{},\"suite_id\":{},\"package_version\":{},\"default_off_harness\":{},\"opt_in_enabled\":{},\"max_repair_iterations\":{},\"physical_telemetry_status\":{},\"upstream_reference\":{{\"paper_id\":{},\"paper_url\":{},\"claim_status\":{},\"non_gating_upstream_claims\":{},\"scope_note\":{}}},\"schema_digest_sha256\":{},\"correction_visible_digest_sha256\":{},\"bitemporal_visible_digest_sha256\":{},\"expected_correction_violations\":{},\"expected_bitemporal_violations\":{},\"arms\":[{}],\"negative_controls\":[{}]}}\n",
        quoted(&report.schema),
        quoted(&report.suite_id),
        quoted(env!("CARGO_PKG_VERSION")),
        report.default_off_harness,
        report.opt_in_enabled,
        report.max_repair_iterations,
        quoted(&report.physical_telemetry_status),
        quoted(&ref_info.paper_id),
        quoted(&ref_info.paper_url),
        quoted(&ref_info.claim_status),
        ref_info.non_gating_upstream_claims,
        quoted(&ref_info.scope_note),
        quoted(&report.schema_digest_sha256),
        quoted(&report.correction_visible_digest_sha256),
        quoted(&report.bitemporal_visible_digest_sha256),
        report.expected_correction_violations,
        report.expected_bitemporal_violations,
        arms.join(",\n"),
        ncs.join(",\n")
    )
}

pub fn ontology_shacl_summary_markdown(report: &OntologyShaclReport) -> String {
    let mut md = String::new();
    let r = &report.upstream_reference;

    writeln!(
        md,
        "# Closed-Loop Ontology Construction + SHACL/OWL Validation Benchmark (#23)\n"
    )
    .expect("String write");
    writeln!(
        md,
        "- Suite: `{}` (`default_off_harness={}`, `opt_in_enabled={}`, `max_repair_iterations={}`)",
        report.suite_id,
        report.default_off_harness,
        report.opt_in_enabled,
        report.max_repair_iterations
    )
    .expect("String write");
    writeln!(
        md,
        "- Related work reference: `{}` ({}) — `claim_status={}`, `non_gating_upstream_claims={}`",
        r.paper_id, r.paper_url, r.claim_status, r.non_gating_upstream_claims
    )
    .expect("String write");
    writeln!(
        md,
        "- Physical telemetry: `{}` | Expected violations: correction=`{}`, bitemporal=`{}`",
        report.physical_telemetry_status,
        report.expected_correction_violations,
        report.expected_bitemporal_violations
    )
    .expect("String write");
    writeln!(
        md,
        "- Visible SHA-256 digests: schema=`{}`, correction=`{}`, bitemporal=`{}`\n",
        report.schema_digest_sha256,
        report.correction_visible_digest_sha256,
        report.bitemporal_visible_digest_sha256
    )
    .expect("String write");

    writeln!(
        md,
        "## Correction-Retraction & Ontological Constraint Handling\n\n\
         | Arm | Boundary | Accuracy | Retract Abstain | Transitive Inval | Contradict/Stale Leak | Schema Repair | Halluc Reject | Disjoint Check | Card (`sh:maxCount 1`) | Post-Fix | Neighbor |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for arm in &report.arms {
        let m = &arm.correction_metrics;
        writeln!(
            md,
            "| `{}` | `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            arm.metadata.name,
            arm.metadata.execution_boundary.as_str(),
            fraction(&m.accuracy),
            fraction(&m.retraction_abstention),
            fraction(&m.transitive_invalidation),
            fraction(&m.contradiction_or_stale_leakage),
            fraction(&m.schema_repair_recovery),
            fraction(&m.hallucination_rejection),
            fraction(&m.disjointness_conflict_detection),
            fraction(&m.cardinality_conflict_detection),
            fraction(&m.postfix_supersession_refresh),
            fraction(&m.neighbor_preservation),
        )
        .expect("String write");
    }

    writeln!(
        md,
        "\n## Bitemporal Valid-Time vs Revision-Time (`as_of_valid_time` vs `as_of_tx_time`)\n\n\
         | Arm | Overall | Current | World-Time | Revision-Time | Delayed Corr | Contradict/Future Leak | Policy Erasure | Boundary/Unknown | Unsupported |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for arm in &report.arms {
        let m = &arm.bitemporal_metrics;
        writeln!(
            md,
            "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            arm.metadata.name,
            fraction(&m.overall_accuracy),
            fraction(&m.current_state),
            fraction(&m.world_time_history),
            fraction(&m.revision_time_history),
            fraction(&m.delayed_correction),
            fraction(&m.contradiction_or_future_leakage),
            fraction(&m.policy_erasure_compliance),
            fraction(&m.boundary_or_unknown),
            fraction(&m.unsupported_queries),
        )
        .expect("String write");
    }

    writeln!(
        md,
        "\n## SHACL/OWL Validation Passes, Closed-Loop Repair Iterations & Violation Audit\n\n\
         | Arm | Suite | SHACL Passes | Repair Iters | Repaired/Quarantined | Retract Reval Passes | Caught (DJ/DR/Card) | Missed (DJ/DR/Card) | Spurious | Explicit Bytes | Ops |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for arm in &report.arms {
        for (suite_label, v) in [
            ("correction", &arm.correction_validation),
            ("bitemporal", &arm.bitemporal_validation),
        ] {
            writeln!(
                md,
                "| `{}` | `{}` | {} | {} | {}/{} | {} | {} ({}/{}/{}) | {} ({}/{}/{}) | {} | {} | {} |",
                arm.metadata.name,
                suite_label,
                v.shacl_validation_passes,
                v.closed_loop_repair_iterations,
                v.repairs_succeeded,
                v.repairs_quarantined,
                v.revalidation_passes_on_retraction,
                v.violations_caught_total,
                v.violations_caught_disjointness,
                v.violations_caught_domain_range,
                v.violations_caught_cardinality,
                v.violations_missed_total,
                v.violations_missed_disjointness,
                v.violations_missed_domain_range,
                v.violations_missed_cardinality,
                v.spurious_violations,
                v.explicit_record_bytes,
                v.incremental_ops,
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

    md.push_str("\nZero denominators are reported as `n/a (0 eligible)`, never 100%. `UnsupportedHistory` and `UnavailableExternalRuntime` outcomes are never collapsed into semantic `Unknown`. These deterministic `bounded_contract_harness` runs do not call external LLM APIs or external RDF/SHACL runtimes (`unavailable_external_runtime`), and emit no physical hardware telemetry (`unavailable`). A run is complete only when `COMPLETE` is present.\n");
    md
}
