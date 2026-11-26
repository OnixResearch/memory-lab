//! Deterministic JSON and Markdown renderer for OnixResearch/memory-lab#24
//! (NeurOWL-style ontology abduction `arXiv:2607.15776` + BFO SNAP/SPAN
//! continuant/occurrent separation on delayed-evidence revision `#12`, default-off).
//! Strictly imperative CLI shell only.

use std::fmt::Write as FmtWrite;

use memory_lab::bitemporal::ValidBound;
use memory_lab::neurowl_bfo::{
    safe_ratio, AbductionAccounting, AbductionGold, ArmQueryOutcome, BfoBitemporalAssertion,
    BfoBitemporalGold, BfoOntologySpec, NeurowlBfoReport, NeurowlBfoSuite, ProvenanceCitation,
    SemanticAnswer, VisibleAbductionEvent, VisibleBfoBitemporalEvent, NEUROWL_BFO_INPUTS_SCHEMA,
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
            abduced_axiom_ids,
        } => format!(
            "{{\"status\":\"supported\",\"assertion_ids\":{},\"source_ids\":{},\"abduced_axiom_ids\":{}}}",
            str_array(assertion_ids),
            str_array(source_ids),
            str_array(abduced_axiom_ids)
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

fn abduction_gold_json(g: &AbductionGold) -> String {
    match g {
        AbductionGold::Unknown => "{\"status\":\"unknown\"}".into(),
        AbductionGold::Value {
            value,
            assertion_ids,
            source_ids,
            abduced_axiom_ids,
        } => format!(
            "{{\"status\":\"value\",\"value\":{},\"assertion_ids\":{},\"source_ids\":{},\"abduced_axiom_ids\":{}}}",
            quoted(value),
            str_array(assertion_ids),
            str_array(source_ids),
            str_array(abduced_axiom_ids)
        ),
        AbductionGold::RetractedAbstain {
            erratum_status,
            assertion_ids,
            source_ids,
            abduced_axiom_ids,
        } => format!(
            "{{\"status\":\"retracted_abstain\",\"erratum_status\":{},\"assertion_ids\":{},\"source_ids\":{},\"abduced_axiom_ids\":{}}}",
            quoted(erratum_status),
            str_array(assertion_ids),
            str_array(source_ids),
            str_array(abduced_axiom_ids)
        ),
        AbductionGold::Conflict {
            values,
            assertion_ids,
            source_ids,
            abduced_axiom_ids,
        } => format!(
            "{{\"status\":\"conflict\",\"values\":{},\"assertion_ids\":{},\"source_ids\":{},\"abduced_axiom_ids\":{}}}",
            str_array(values),
            str_array(assertion_ids),
            str_array(source_ids),
            str_array(abduced_axiom_ids)
        ),
    }
}

fn bitemporal_gold_json(g: &BfoBitemporalGold) -> String {
    match g {
        BfoBitemporalGold::Unknown => "{\"status\":\"unknown\"}".into(),
        BfoBitemporalGold::Value {
            value,
            assertion_ids,
            source_ids,
            abduced_axiom_ids,
        } => format!(
            "{{\"status\":\"value\",\"value\":{},\"assertion_ids\":{},\"source_ids\":{},\"abduced_axiom_ids\":{}}}",
            quoted(value),
            str_array(assertion_ids),
            str_array(source_ids),
            str_array(abduced_axiom_ids)
        ),
        BfoBitemporalGold::Conflict {
            values,
            assertion_ids,
            source_ids,
            abduced_axiom_ids,
        } => format!(
            "{{\"status\":\"conflict\",\"values\":{},\"assertion_ids\":{},\"source_ids\":{},\"abduced_axiom_ids\":{}}}",
            str_array(values),
            str_array(assertion_ids),
            str_array(source_ids),
            str_array(abduced_axiom_ids)
        ),
    }
}

fn accounting_json(a: &AbductionAccounting) -> String {
    format!(
        "{{\"abduction_evaluations\":{},\"bridge_axioms_abduced\":{},\"bridge_axioms_rejected_unsound\":{},\"bridge_axioms_retracted_on_premise_change\":{},\"downstream_conclusions_cascaded\":{},\"occurrent_overwrite_attempts_blocked\":{},\"occurrent_audit_annotations_recorded\":{},\"occurrent_silent_overwrites\":{}}}",
        a.abduction_evaluations,
        a.bridge_axioms_abduced,
        a.bridge_axioms_rejected_unsound,
        a.bridge_axioms_retracted_on_premise_change,
        a.downstream_conclusions_cascaded,
        a.occurrent_overwrite_attempts_blocked,
        a.occurrent_audit_annotations_recorded,
        a.occurrent_silent_overwrites
    )
}

fn ontology_json(o: &BfoOntologySpec) -> String {
    let cats: Vec<String> = o
        .entity_categories
        .iter()
        .map(|(k, v)| format!("{}:{}", quoted(k), quoted(v.as_str())))
        .collect();
    let djs: Vec<String> = o
        .disjoint_value_pairs
        .iter()
        .map(|(a, b)| format!("[{},{}]", quoted(a), quoted(b)))
        .collect();
    let rules: Vec<String> = o
        .deductive_rules
        .iter()
        .map(|r| {
            let ps: Vec<String> = r
                .premises
                .iter()
                .map(|p| {
                    format!(
                        "{{\"subject\":{},\"predicate\":{},\"object\":{}}}",
                        quoted(&p.subject),
                        quoted(&p.predicate),
                        quoted(&p.object)
                    )
                })
                .collect();
            format!(
                "{{\"rule_id\":{},\"premises\":[{}],\"conclusion\":{{\"subject\":{},\"predicate\":{},\"object\":{}}},\"target_category\":{}}}",
                quoted(&r.rule_id),
                ps.join(","),
                quoted(&r.conclusion.subject),
                quoted(&r.conclusion.predicate),
                quoted(&r.conclusion.object),
                quoted(r.target_category.as_str())
            )
        })
        .collect();
    let bridges: Vec<String> = o
        .candidate_bridges
        .iter()
        .map(|b| {
            let ps: Vec<String> = b
                .antecedent_premises
                .iter()
                .map(|p| {
                    format!(
                        "{{\"subject\":{},\"predicate\":{},\"object\":{}}}",
                        quoted(&p.subject),
                        quoted(&p.predicate),
                        quoted(&p.object)
                    )
                })
                .collect();
            format!(
                "{{\"bridge_id\":{},\"antecedent_premises\":[{}],\"consequent\":{{\"subject\":{},\"predicate\":{},\"object\":{}}},\"target_category\":{},\"allows_occurrent_overwrite\":{}}}",
                quoted(&b.bridge_id),
                ps.join(","),
                quoted(&b.consequent.subject),
                quoted(&b.consequent.predicate),
                quoted(&b.consequent.object),
                quoted(b.target_category.as_str()),
                b.allows_occurrent_overwrite
            )
        })
        .collect();

    format!(
        "{{\"spec_id\":{},\"visible_digest_sha256\":{},\"entity_categories\":{{{}}},\"disjoint_value_pairs\":[{}],\"deductive_rules\":[{}],\"candidate_bridges\":[{}]}}",
        quoted(&o.spec_id),
        quoted(&o.visible_digest_sha256()),
        cats.join(","),
        djs.join(","),
        rules.join(","),
        bridges.join(",")
    )
}

pub fn neurowl_bfo_inputs_json(suite: &NeurowlBfoSuite) -> String {
    let corr_cps: Vec<String> = suite
        .correction
        .checkpoints
        .iter()
        .map(|cp| {
            let evs: Vec<String> = cp
                .events
                .iter()
                .map(|ev| match ev {
                    VisibleAbductionEvent::AssertFact {
                        id,
                        source_id,
                        subject,
                        category,
                        predicate,
                        object,
                        supersedes,
                        token_count,
                    } => format!(
                        "{{\"op\":\"assert_fact\",\"id\":{},\"source_id\":{},\"subject\":{},\"category\":{},\"predicate\":{},\"object\":{},\"supersedes\":{},\"token_count\":{}}}",
                        quoted(id),
                        quoted(source_id),
                        quoted(subject),
                        quoted(category.as_str()),
                        quoted(predicate),
                        quoted(object),
                        str_array(supersedes),
                        token_count
                    ),
                    VisibleAbductionEvent::DeriveConclusion {
                        id,
                        source_id,
                        subject,
                        category,
                        predicate,
                        object,
                        depends_on_assertions,
                        depends_on_bridges,
                        supersedes,
                        token_count,
                    } => format!(
                        "{{\"op\":\"derive_conclusion\",\"id\":{},\"source_id\":{},\"subject\":{},\"category\":{},\"predicate\":{},\"object\":{},\"depends_on_assertions\":{},\"depends_on_bridges\":{},\"supersedes\":{},\"token_count\":{}}}",
                        quoted(id),
                        quoted(source_id),
                        quoted(subject),
                        quoted(category.as_str()),
                        quoted(predicate),
                        quoted(object),
                        str_array(depends_on_assertions),
                        str_array(depends_on_bridges),
                        str_array(supersedes),
                        token_count
                    ),
                    VisibleAbductionEvent::RetractWithErratum {
                        id,
                        target_assertion_id,
                        reason,
                        erratum_status,
                        token_count,
                    } => format!(
                        "{{\"op\":\"retract_with_erratum\",\"id\":{},\"target_assertion_id\":{},\"reason\":{},\"erratum_status\":{},\"token_count\":{}}}",
                        quoted(id),
                        quoted(target_assertion_id),
                        quoted(reason),
                        quoted(erratum_status),
                        token_count
                    ),
                    VisibleAbductionEvent::AnnotateOccurrent {
                        id,
                        source_id,
                        target_assertion_id,
                        audit_note,
                        token_count,
                    } => format!(
                        "{{\"op\":\"annotate_occurrent\",\"id\":{},\"source_id\":{},\"target_assertion_id\":{},\"audit_note\":{},\"token_count\":{}}}",
                        quoted(id),
                        quoted(source_id),
                        quoted(target_assertion_id),
                        quoted(audit_note),
                        token_count
                    ),
                })
                .collect();
            let qs: Vec<String> = cp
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

    let bt_cps: Vec<String> = suite
        .bitemporal
        .checkpoints
        .iter()
        .map(|cp| {
            let evs: Vec<String> = cp
                .commit
                .events
                .iter()
                .map(|ev| match ev {
                    VisibleBfoBitemporalEvent::AssertBitemporalFact(fact) => {
                        let BfoBitemporalAssertion {
                            id,
                            source_id,
                            subject,
                            category,
                            predicate,
                            object,
                            kind,
                            valid_interval,
                            depends_on_assertions,
                            depends_on_bridges,
                            supersedes,
                            token_count,
                        } = fact.as_ref();
                        format!(
                            "{{\"op\":\"assert_bitemporal_fact\",\"id\":{},\"source_id\":{},\"subject\":{},\"category\":{},\"predicate\":{},\"object\":{},\"kind\":{},\"valid_from\":{},\"valid_to\":{},\"depends_on_assertions\":{},\"depends_on_bridges\":{},\"supersedes\":{},\"token_count\":{}}}",
                            quoted(id),
                            quoted(source_id),
                            quoted(subject),
                            quoted(category.as_str()),
                            quoted(predicate),
                            quoted(object),
                            quoted(kind.as_str()),
                            quoted(&valid_bound_label(valid_interval.valid_from)),
                            quoted(&valid_bound_label(valid_interval.valid_to)),
                            str_array(depends_on_assertions),
                            str_array(depends_on_bridges),
                            str_array(supersedes),
                            token_count
                        )
                    }
                    VisibleBfoBitemporalEvent::TruncateValidTime {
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
                    VisibleBfoBitemporalEvent::WithdrawFact {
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
                    VisibleBfoBitemporalEvent::EraseFact {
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
            let qs: Vec<String> = cp
                .queries
                .iter()
                .map(|q| {
                    format!(
                        "{{\"id\":{},\"subject\":{},\"predicate\":{},\"as_of_valid_time\":{},\"as_of_tx_time\":{},\"as_of_tx_rev\":{},\"category\":{}}}",
                        quoted(&q.visible.id),
                        quoted(&q.visible.subject),
                        quoted(&q.visible.predicate),
                        quoted(&q.visible.as_of_valid_time.to_rfc3339_utc()),
                        quoted(&q.visible.as_of_tx_time.to_rfc3339_utc()),
                        q.visible.as_of_tx_rev,
                        quoted(q.category.as_str())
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
        "{{\"schema\":{},\"suite_id\":{},\"ontology\":{},\"correction_suite\":{{\"id\":{},\"visible_input_digest_sha256\":{},\"checkpoints\":[{}]}},\"bitemporal_suite\":{{\"id\":{},\"visible_input_digest_sha256\":{},\"checkpoints\":[{}]}}}}
",
        quoted(NEUROWL_BFO_INPUTS_SCHEMA),
        quoted(&suite.id),
        ontology_json(&suite.ontology),
        quoted(&suite.correction.id),
        quoted(&suite.correction.visible_input_digest_sha256(&suite.ontology)),
        corr_cps.join(","),
        quoted(&suite.bitemporal.id),
        quoted(&suite.bitemporal.visible_input_digest_sha256(&suite.ontology)),
        bt_cps.join(",")
    )
}

pub fn neurowl_bfo_report_json(report: &NeurowlBfoReport) -> String {
    let arms: Vec<String> = report
        .arms
        .iter()
        .map(|arm| {
            let cm = &arm.correction_metrics;
            let bm = &arm.bitemporal_metrics;
            let corr_obs: Vec<String> = arm
                .correction_observations
                .iter()
                .map(|o| {
                    format!(
                        "{{\"checkpoint\":{},\"query_id\":{},\"subject\":{},\"predicate\":{},\"kind\":{},\"expected\":{},\"observed\":{},\"correct\":{},\"zombie_leak\":{},\"occurrent_violation\":{},\"provenance_ok\":{}}}",
                        quoted(&o.checkpoint),
                        quoted(&o.query_id),
                        quoted(&o.subject),
                        quoted(&o.predicate),
                        quoted(o.kind.as_str()),
                        abduction_gold_json(&o.expected),
                        outcome_json(&o.observed),
                        o.correct,
                        o.zombie_leak,
                        o.occurrent_violation,
                        o.provenance_ok
                    )
                })
                .collect();
            let bt_obs: Vec<String> = arm
                .bitemporal_observations
                .iter()
                .map(|o| {
                    format!(
                        "{{\"checkpoint\":{},\"query_id\":{},\"subject\":{},\"predicate\":{},\"category\":{},\"is_delayed_revision\":{},\"is_erasure_check\":{},\"is_occurrent_immutability_check\":{},\"expected\":{},\"observed\":{},\"correct\":{},\"zombie_leak\":{},\"occurrent_violation\":{}}}",
                        quoted(&o.checkpoint),
                        quoted(&o.query_id),
                        quoted(&o.subject),
                        quoted(&o.predicate),
                        quoted(o.category.as_str()),
                        o.is_delayed_revision,
                        o.is_erasure_check,
                        o.is_occurrent_immutability_check,
                        bitemporal_gold_json(&o.expected),
                        outcome_json(&o.observed),
                        o.correct,
                        o.zombie_leak,
                        o.occurrent_violation
                    )
                })
                .collect();

            format!(
                "{{\"metadata\":{{\"name\":{},\"execution_boundary\":{},\"bfo_separation_enabled\":{},\"ontology_abduction_enabled\":{},\"premise_tracked_retraction_enabled\":{},\"description\":{}}},\"correction_metrics\":{{\"accuracy\":{},\"refresh\":{},\"preservation\":{},\"stale\":{},\"abducted_bridge_precision\":{},\"abducted_bridge_recall\":{},\"clean_abduction_retraction_rate\":{},\"zombie_abducted_axiom_leaks\":{},\"occurrent_immutability_violations\":{},\"unsound_abduction_rejection\":{},\"provenance_supported_on_correct\":{},\"unavailable_queries\":{}}},\"correction_accounting\":{},\"correction_observations\":[{}],\"bitemporal_metrics\":{{\"overall_accuracy\":{},\"delayed_evidence_revision_accuracy\":{},\"valid_time_history_accuracy\":{},\"tx_revision_history_accuracy\":{},\"clean_abduction_retraction_rate\":{},\"zombie_abducted_axiom_leaks\":{},\"occurrent_immutability_violations\":{},\"policy_erasure_compliance\":{},\"unsupported_queries\":{},\"unavailable_queries\":{}}},\"bitemporal_accounting\":{},\"bitemporal_observations\":[{}]}}",
                quoted(&arm.metadata.name),
                quoted(arm.metadata.execution_boundary.as_str()),
                arm.metadata.bfo_separation_enabled,
                arm.metadata.ontology_abduction_enabled,
                arm.metadata.premise_tracked_retraction_enabled,
                quoted(&arm.metadata.description),
                count_json(&cm.accuracy),
                count_json(&cm.refresh),
                count_json(&cm.preservation),
                count_json(&cm.stale),
                count_json(&cm.abducted_bridge_precision),
                count_json(&cm.abducted_bridge_recall),
                count_json(&cm.clean_abduction_retraction_rate),
                count_json(&cm.zombie_abducted_axiom_leaks),
                count_json(&cm.occurrent_immutability_violations),
                count_json(&cm.unsound_abduction_rejection),
                count_json(&cm.provenance_supported_on_correct),
                count_json(&cm.unavailable_queries),
                accounting_json(&arm.correction_accounting),
                corr_obs.join(","),
                count_json(&bm.overall_accuracy),
                count_json(&bm.delayed_evidence_revision_accuracy),
                count_json(&bm.valid_time_history_accuracy),
                count_json(&bm.tx_revision_history_accuracy),
                count_json(&bm.clean_abduction_retraction_rate),
                count_json(&bm.zombie_abducted_axiom_leaks),
                count_json(&bm.occurrent_immutability_violations),
                count_json(&bm.policy_erasure_compliance),
                count_json(&bm.unsupported_queries),
                count_json(&bm.unavailable_queries),
                accounting_json(&arm.bitemporal_accounting),
                bt_obs.join(",")
            )
        })
        .collect();

    let ncs: Vec<String> = report
        .negative_controls
        .iter()
        .map(|nc| {
            format!(
                "{{\"id\":{},\"name\":{},\"detected_and_rejected\":{},\"detail\":{}}}",
                quoted(&nc.id),
                quoted(&nc.name),
                nc.detected_and_rejected,
                quoted(&nc.detail)
            )
        })
        .collect();

    let r = &report.upstream_reference;
    format!(
        "{{\"schema\":{},\"suite_id\":{},\"package_version\":{},\"default_off_harness\":{},\"opt_in_enabled\":{},\"max_abduction_hops\":{},\"physical_telemetry_status\":{},\"upstream_reference\":{{\"paper_id\":{},\"paper_url\":{},\"bfo_framework\":{},\"claim_status\":{},\"non_gating_upstream_claims\":{},\"scope_note\":{}}},\"correction_visible_digest_sha256\":{},\"bitemporal_visible_digest_sha256\":{},\"arms\":[{}],\"negative_controls\":[{}]}}\n",
        quoted(&report.schema),
        quoted(&report.suite_id),
        quoted(env!("CARGO_PKG_VERSION")),
        report.default_off_harness,
        report.opt_in_enabled,
        report.max_abduction_hops,
        quoted(&report.physical_telemetry_status),
        quoted(&r.paper_id),
        quoted(&r.paper_url),
        quoted(&r.bfo_framework),
        quoted(&r.claim_status),
        r.non_gating_upstream_claims,
        quoted(&r.scope_note),
        quoted(&report.correction_visible_digest_sha256),
        quoted(&report.bitemporal_visible_digest_sha256),
        arms.join(","),
        ncs.join(",")
    )
}

pub fn neurowl_bfo_summary_markdown(report: &NeurowlBfoReport) -> String {
    let mut md = String::new();
    let r = &report.upstream_reference;

    writeln!(
        md,
        "# NeurOWL Ontology Abduction + BFO SNAP/SPAN Benchmark (#24)\n"
    )
    .expect("String write");
    writeln!(
        md,
        "- Suite: `{}` (`default_off_harness={}`, `opt_in_enabled={}`, `max_abduction_hops={}`)",
        report.suite_id,
        report.default_off_harness,
        report.opt_in_enabled,
        report.max_abduction_hops
    )
    .expect("String write");
    writeln!(
        md,
        "- Related work: `{}` ({}) & `{}` — `claim_status={}`, `non_gating_upstream_claims={}`",
        r.paper_id, r.paper_url, r.bfo_framework, r.claim_status, r.non_gating_upstream_claims
    )
    .expect("String write");
    writeln!(
        md,
        "- Physical telemetry: `{}` | Visible SHA-256 digests: correction=`{}`, bitemporal=`{}`\n",
        report.physical_telemetry_status,
        report.correction_visible_digest_sha256,
        report.bitemporal_visible_digest_sha256
    )
    .expect("String write");

    writeln!(
        md,
        "## Correction-Retraction & Bridge-Axiom Abduction\n\n\
         | Arm | Boundary | Accuracy | Bridge Prec | Bridge Recall | Clean Retract | Zombie Leaks | Occurrent Viol | Unsound Reject | Provenance |\n\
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
            fraction(&m.abducted_bridge_precision),
            fraction(&m.abducted_bridge_recall),
            fraction(&m.clean_abduction_retraction_rate),
            fraction(&m.zombie_abducted_axiom_leaks),
            fraction(&m.occurrent_immutability_violations),
            fraction(&m.unsound_abduction_rejection),
            fraction(&m.provenance_supported_on_correct),
        )
        .expect("String write");
    }

    writeln!(
        md,
        "\n## Delayed-Evidence Bitemporal Revision (#12)\n\n\
         | Arm | Overall | Delayed Rev | World-Time | Tx-Rev History | Clean Retract | Zombie Leaks | Occurrent Viol | Policy Erasure | Unsupported |\n\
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
            fraction(&m.delayed_evidence_revision_accuracy),
            fraction(&m.valid_time_history_accuracy),
            fraction(&m.tx_revision_history_accuracy),
            fraction(&m.clean_abduction_retraction_rate),
            fraction(&m.zombie_abducted_axiom_leaks),
            fraction(&m.occurrent_immutability_violations),
            fraction(&m.policy_erasure_compliance),
            fraction(&m.unsupported_queries),
        )
        .expect("String write");
    }

    writeln!(
        md,
        "\n## Abduction & BFO Immutability Accounting\n\n\
         | Arm | Suite | Evals | Abduced | Rejected | Retracted | Cascaded | Occ Blocked | Occ Audit Notes | Occ Overwrites |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for arm in &report.arms {
        for (suite_label, a) in [
            ("correction", &arm.correction_accounting),
            ("bitemporal", &arm.bitemporal_accounting),
        ] {
            writeln!(
                md,
                "| `{}` | `{}` | {} | {} | {} | {} | {} | {} | {} | {} |",
                arm.metadata.name,
                suite_label,
                a.abduction_evaluations,
                a.bridge_axioms_abduced,
                a.bridge_axioms_rejected_unsound,
                a.bridge_axioms_retracted_on_premise_change,
                a.downstream_conclusions_cascaded,
                a.occurrent_overwrite_attempts_blocked,
                a.occurrent_audit_annotations_recorded,
                a.occurrent_silent_overwrites,
            )
            .expect("String write");
        }
    }

    writeln!(
        md,
        "\n## Executable Negative Controls\n\n\
         | Control | Name | Detected | Detail |\n\
         | --- | --- | --- | --- |"
    )
    .expect("String write");
    for nc in &report.negative_controls {
        writeln!(
            md,
            "| `{}` | `{}` | `{}` | {} |",
            nc.id, nc.name, nc.detected_and_rejected, nc.detail
        )
        .expect("String write");
    }

    md.push_str("\nZero denominators are reported as `n/a (0 eligible)`, never 100%. `UnsupportedHistory` and `UnavailableExternalRuntime` outcomes are never collapsed into semantic `Unknown`. These deterministic `bounded_contract_harness` runs do not call external LLM/neural abducers (`unavailable_external_runtime`) and emit no physical hardware telemetry (`unavailable`). A run is complete only when `COMPLETE` is present.\n");
    md
}
