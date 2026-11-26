//! Pure-Rust RDF/OWL + SHACL constraint validator, bounded closed-loop
//! validation-feedback-repair engine, 7 comparison arms, and 8 executable
//! negative controls for OnixResearch/memory-lab#23.
//!
//! Strictly `#![forbid(unsafe_code)]`, zero external crates, zero I/O.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::bitemporal::{FactKind, ValidBound, ValidInterval};
use crate::ontology_shacl::{
    evaluate_ontology_shacl, oracle_expected_violations_bitemporal,
    oracle_expected_violations_correction, ArmMetadata, ArmQueryOutcome, ArmReport,
    BitemporalTripleAssertion, CandidateRepairOption, ExecutionBoundary, NegativeControlResult,
    OntologySchema, OntologyShaclArm, OntologyShaclConfig, OntologyShaclSuite,
    OntologyValidationMetrics, ProvenanceCitation, SemanticAnswer, ShaclViolationKind,
    ViolationSignature, VisibleBitemporalCommit, VisibleBitemporalEvent, VisibleBitemporalQuery,
    VisibleCorrectionEvent, VisibleCorrectionQuery,
};

// ---------------------------------------------------------------------------
// Shared SHACL / OWL Graph Engine (parameterized by arm mode)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ShaclEngineMode {
    validates_shacl_owl: bool,
    closed_loop_repair: bool,
    retraction_revalidation: bool,
    max_repair_iterations: usize,
}

#[derive(Clone, Debug)]
struct StoredCorrTriple {
    id: String,
    source_id: String,
    subject: String,
    subject_type: String,
    predicate: String,
    object: String,
    superseded: bool,
    retracted_status: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct DisjointCacheEntry {
    classes: BTreeSet<String>,
    assertion_ids: BTreeSet<String>,
    source_ids: BTreeSet<String>,
}

type DisjointCache = BTreeMap<String, DisjointCacheEntry>;

#[derive(Clone, Debug, Default)]
struct ClassEvidence {
    assertion_ids: BTreeSet<String>,
    source_ids: BTreeSet<String>,
}

struct CandidateTripleInput<'a> {
    subject: &'a str,
    proposed_subject_type: &'a str,
    predicate: &'a str,
    proposed_object: &'a str,
    proposed_object_type: &'a str,
    repair_option: &'a Option<CandidateRepairOption>,
}

#[derive(Clone, Debug)]
struct StoredBtTriple {
    id: String,
    source_id: String,
    subject: String,
    subject_type: String,
    predicate: String,
    object: String,
    kind: FactKind,
    valid_interval: ValidInterval,
    tx_rev: u64,
    tx_time: crate::bitemporal::UtcTimestamp,
    depends_on: Vec<String>,
    superseded: bool,
    superseded_at_tx_rev: Option<u64>,
    withdrawn: bool,
    erased: bool,
}

struct ShaclGraphArm {
    name: &'static str,
    description: &'static str,
    mode: ShaclEngineMode,
    schema: OntologySchema,
    // Correction state
    corr_triples: BTreeMap<String, StoredCorrTriple>,
    corr_children: BTreeMap<String, Vec<String>>,
    corr_cached_disjoint: DisjointCache,
    corr_detected_violations: BTreeSet<ViolationSignature>,
    corr_metrics: OntologyValidationMetrics,
    // Bitemporal state
    bt_triples: BTreeMap<String, StoredBtTriple>,
    bt_children: BTreeMap<String, Vec<String>>,
    bt_erased: BTreeSet<String>,
    bt_cached_disjoint: DisjointCache,
    bt_detected_violations: BTreeSet<ViolationSignature>,
    bt_metrics: OntologyValidationMetrics,
}

impl ShaclGraphArm {
    fn new(
        name: &'static str,
        description: &'static str,
        mode: ShaclEngineMode,
        schema: OntologySchema,
    ) -> Self {
        Self {
            name,
            description,
            mode,
            schema,
            corr_triples: BTreeMap::new(),
            corr_children: BTreeMap::new(),
            corr_cached_disjoint: BTreeMap::new(),
            corr_detected_violations: BTreeSet::new(),
            corr_metrics: OntologyValidationMetrics::default(),
            bt_triples: BTreeMap::new(),
            bt_children: BTreeMap::new(),
            bt_erased: BTreeSet::new(),
            bt_cached_disjoint: BTreeMap::new(),
            bt_detected_violations: BTreeSet::new(),
            bt_metrics: OntologyValidationMetrics::default(),
        }
    }

    fn validate_and_repair_candidate(
        schema: &OntologySchema,
        mode: ShaclEngineMode,
        checkpoint_id: &str,
        cand: &CandidateTripleInput<'_>,
        detected: &mut BTreeSet<ViolationSignature>,
        metrics: &mut OntologyValidationMetrics,
    ) -> Option<(String, String, String)> {
        if !mode.validates_shacl_owl {
            // Unconstrained graph admits raw candidate directly without SHACL checks.
            return Some((
                cand.proposed_subject_type.to_string(),
                cand.proposed_object.to_string(),
                cand.proposed_object_type.to_string(),
            ));
        }

        metrics.shacl_validation_passes += 1;
        let Some(shape) = schema.predicate_shapes.get(cand.predicate) else {
            metrics.repairs_quarantined += 1;
            detected.insert(ViolationSignature {
                checkpoint_id: checkpoint_id.to_string(),
                subject: cand.subject.to_string(),
                predicate: cand.predicate.to_string(),
                kind: ShaclViolationKind::DomainRange,
            });
            return None;
        };

        let mut cur_sub = cand.proposed_subject_type.to_string();
        let mut cur_obj = cand.proposed_object.to_string();
        let mut cur_obj_type = cand.proposed_object_type.to_string();

        let domain_ok = cur_sub == shape.domain_class;
        let range_ok = cur_obj_type == shape.range_type;
        if domain_ok && range_ok {
            return Some((cur_sub, cur_obj, cur_obj_type));
        }

        detected.insert(ViolationSignature {
            checkpoint_id: checkpoint_id.to_string(),
            subject: cand.subject.to_string(),
            predicate: cand.predicate.to_string(),
            kind: ShaclViolationKind::DomainRange,
        });

        if !mode.closed_loop_repair {
            metrics.repairs_quarantined += 1;
            return None;
        }

        // Bounded closed-loop validation-feedback-repair iterations.
        for _ in 0..mode.max_repair_iterations {
            metrics.closed_loop_repair_iterations += 1;
            if cur_sub != shape.domain_class {
                if let Some(rep) = cand
                    .repair_option
                    .as_ref()
                    .and_then(|o| o.repaired_subject_type.as_ref())
                {
                    cur_sub = rep.clone();
                }
            } else if cur_obj_type != shape.range_type {
                if let Some(opt) = cand.repair_option {
                    if let Some(ro) = &opt.repaired_object {
                        cur_obj = ro.clone();
                    }
                    if let Some(rot) = &opt.repaired_object_type {
                        cur_obj_type = rot.clone();
                    }
                }
            }
            metrics.shacl_validation_passes += 1;
            if cur_sub == shape.domain_class && cur_obj_type == shape.range_type {
                metrics.repairs_succeeded += 1;
                return Some((cur_sub, cur_obj, cur_obj_type));
            }
        }

        metrics.repairs_quarantined += 1;
        None
    }

    fn scan_active_graph_violations<'a, I>(
        schema: &OntologySchema,
        checkpoint_id: &str,
        triples: I,
        detected: &mut BTreeSet<ViolationSignature>,
        cached_disjoint: &mut DisjointCache,
    ) where
        I: Iterator<Item = (&'a str, &'a str, &'a str, &'a str, &'a str, &'a str)>,
    {
        // tuple: (id, source_id, subject, subject_type, predicate, object)
        let mut classes_by_sub: BTreeMap<String, BTreeMap<String, ClassEvidence>> = BTreeMap::new();
        let mut vals_by_sp: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();

        for (id, source_id, subject, subject_type, predicate, object) in triples {
            let entry = classes_by_sub.entry(subject.to_string()).or_default();
            if predicate == "rdf:type" {
                let c = entry.entry(object.to_string()).or_default();
                c.assertion_ids.insert(id.to_string());
                c.source_ids.insert(source_id.to_string());
            } else if let Some(shape) = schema.predicate_shapes.get(predicate) {
                if schema.classes.contains(&shape.domain_class) {
                    let c = entry.entry(shape.domain_class.clone()).or_default();
                    c.assertion_ids.insert(id.to_string());
                    c.source_ids.insert(source_id.to_string());
                }
            }
            if schema.classes.contains(subject_type) {
                let c = entry.entry(subject_type.to_string()).or_default();
                c.assertion_ids.insert(id.to_string());
                c.source_ids.insert(source_id.to_string());
            }

            if schema
                .predicate_shapes
                .get(predicate)
                .is_some_and(|sh| sh.max_count == Some(1))
            {
                vals_by_sp
                    .entry((subject.to_string(), predicate.to_string()))
                    .or_default()
                    .insert(object.to_string());
            }
        }

        let mut new_disjoint = BTreeMap::new();
        for (sub, cmap) in classes_by_sub {
            let cs: Vec<String> = cmap.keys().cloned().collect();
            let mut bad = DisjointCacheEntry::default();
            for i in 0..cs.len() {
                for j in (i + 1)..cs.len() {
                    if schema.are_disjoint(&cs[i], &cs[j]) {
                        bad.classes.insert(cs[i].clone());
                        bad.classes.insert(cs[j].clone());
                        for c in [&cs[i], &cs[j]] {
                            if let Some(ev) = cmap.get(c) {
                                bad.assertion_ids.extend(ev.assertion_ids.iter().cloned());
                                bad.source_ids.extend(ev.source_ids.iter().cloned());
                            }
                        }
                    }
                }
            }
            if !bad.classes.is_empty() {
                detected.insert(ViolationSignature {
                    checkpoint_id: checkpoint_id.to_string(),
                    subject: sub.clone(),
                    predicate: "rdf:type".into(),
                    kind: ShaclViolationKind::DisjointClass,
                });
                new_disjoint.insert(sub, bad);
            }
        }
        *cached_disjoint = new_disjoint;

        for ((sub, pred), vals) in vals_by_sp {
            if vals.len() > 1 {
                detected.insert(ViolationSignature {
                    checkpoint_id: checkpoint_id.to_string(),
                    subject: sub,
                    predicate: pred,
                    kind: ShaclViolationKind::CardinalityMaxCount1,
                });
            }
        }
    }

    fn propagate_corr_retractions(&mut self) {
        let mut queue: VecDeque<(String, String)> = VecDeque::new();
        for t in self.corr_triples.values() {
            if let Some(st) = &t.retracted_status {
                queue.push_back((t.id.clone(), st.clone()));
            }
        }
        while let Some((cur, st)) = queue.pop_front() {
            if let Some(kids) = self.corr_children.get(&cur).cloned() {
                for kid in kids {
                    if let Some(rec) = self.corr_triples.get_mut(&kid) {
                        if rec.retracted_status.is_none() {
                            rec.retracted_status = Some(st.clone());
                            queue.push_back((kid, st.clone()));
                        }
                    }
                }
            }
        }
    }

    fn propagate_bt_withdrawals(&mut self) {
        let mut queue: VecDeque<String> = VecDeque::new();
        for t in self.bt_triples.values() {
            if t.withdrawn || t.erased {
                queue.push_back(t.id.clone());
            }
        }
        while let Some(cur) = queue.pop_front() {
            if let Some(kids) = self.bt_children.get(&cur).cloned() {
                for kid in kids {
                    if let Some(rec) = self.bt_triples.get_mut(&kid) {
                        if !rec.withdrawn {
                            rec.withdrawn = true;
                            queue.push_back(kid);
                        }
                    }
                }
            }
        }
    }
}

impl OntologyShaclArm for ShaclGraphArm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: self.name.into(),
            description: self.description.into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            validates_shacl_owl: self.mode.validates_shacl_owl,
            closed_loop_repair_enabled: self.mode.closed_loop_repair,
            retraction_revalidation_enabled: self.mode.retraction_revalidation,
            supports_explicit_provenance: true,
            supports_transitive_lineage: self.mode.retraction_revalidation,
            supports_bitemporal_history: self.mode.validates_shacl_owl,
        }
    }

    fn observe_correction_checkpoint(
        &mut self,
        checkpoint_id: &str,
        events: &[VisibleCorrectionEvent],
    ) -> Result<(), String> {
        let mut saw_retraction = false;
        for ev in events {
            self.corr_metrics.incremental_ops += 1;
            match ev {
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
                    ..
                } => {
                    let cand = CandidateTripleInput {
                        subject,
                        proposed_subject_type,
                        predicate,
                        proposed_object,
                        proposed_object_type,
                        repair_option,
                    };
                    if let Some((rep_sub, rep_obj, _)) = Self::validate_and_repair_candidate(
                        &self.schema,
                        self.mode,
                        checkpoint_id,
                        &cand,
                        &mut self.corr_detected_violations,
                        &mut self.corr_metrics,
                    ) {
                        for s in supersedes {
                            if let Some(rec) = self.corr_triples.get_mut(s) {
                                rec.superseded = true;
                            }
                        }
                        self.corr_triples.insert(
                            id.clone(),
                            StoredCorrTriple {
                                id: id.clone(),
                                source_id: source_id.clone(),
                                subject: subject.clone(),
                                subject_type: rep_sub,
                                predicate: predicate.clone(),
                                object: rep_obj,
                                superseded: false,
                                retracted_status: None,
                            },
                        );
                    }
                }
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
                    ..
                } => {
                    let cand = CandidateTripleInput {
                        subject,
                        proposed_subject_type,
                        predicate,
                        proposed_object,
                        proposed_object_type,
                        repair_option,
                    };
                    if let Some((rep_sub, rep_obj, _)) = Self::validate_and_repair_candidate(
                        &self.schema,
                        self.mode,
                        checkpoint_id,
                        &cand,
                        &mut self.corr_detected_violations,
                        &mut self.corr_metrics,
                    ) {
                        for s in supersedes {
                            if let Some(rec) = self.corr_triples.get_mut(s) {
                                rec.superseded = true;
                            }
                        }
                        for dep in depends_on {
                            self.corr_children
                                .entry(dep.clone())
                                .or_default()
                                .push(id.clone());
                        }
                        self.corr_triples.insert(
                            id.clone(),
                            StoredCorrTriple {
                                id: id.clone(),
                                source_id: source_id.clone(),
                                subject: subject.clone(),
                                subject_type: rep_sub,
                                predicate: predicate.clone(),
                                object: rep_obj,
                                superseded: false,
                                retracted_status: None,
                            },
                        );
                    }
                }
                VisibleCorrectionEvent::RetractWithErratum {
                    id, erratum_status, ..
                } => {
                    saw_retraction = true;
                    if let Some(rec) = self.corr_triples.get_mut(id) {
                        rec.retracted_status = Some(erratum_status.clone());
                    }
                }
            }
        }

        if self.mode.retraction_revalidation {
            self.propagate_corr_retractions();
            if self.mode.validates_shacl_owl {
                self.corr_metrics.shacl_validation_passes += 1;
                if saw_retraction {
                    self.corr_metrics.revalidation_passes_on_retraction += 1;
                }
                let iter = self
                    .corr_triples
                    .values()
                    .filter(|t| !t.superseded && t.retracted_status.is_none())
                    .map(|t| {
                        (
                            t.id.as_str(),
                            t.source_id.as_str(),
                            t.subject.as_str(),
                            t.subject_type.as_str(),
                            t.predicate.as_str(),
                            t.object.as_str(),
                        )
                    });
                Self::scan_active_graph_violations(
                    &self.schema,
                    checkpoint_id,
                    iter,
                    &mut self.corr_detected_violations,
                    &mut self.corr_cached_disjoint,
                );
            }
        } else if self.mode.validates_shacl_owl {
            // No-retraction-propagation arm: validates newly active graph ONLY if no retraction,
            // or monotonically accumulates disjointness conflicts without ever clearing them!
            self.corr_metrics.shacl_validation_passes += 1;
            let mut prev_cache = self.corr_cached_disjoint.clone();
            let iter = self
                .corr_triples
                .values()
                .filter(|t| !t.superseded && t.retracted_status.is_none())
                .map(|t| {
                    (
                        t.id.as_str(),
                        t.source_id.as_str(),
                        t.subject.as_str(),
                        t.subject_type.as_str(),
                        t.predicate.as_str(),
                        t.object.as_str(),
                    )
                });
            let mut fresh = BTreeMap::new();
            Self::scan_active_graph_violations(
                &self.schema,
                checkpoint_id,
                iter,
                &mut self.corr_detected_violations,
                &mut fresh,
            );
            for (k, v) in fresh {
                prev_cache.insert(k, v);
            }
            self.corr_cached_disjoint = prev_cache;
        }
        Ok(())
    }

    fn query_correction(
        &mut self,
        query: &VisibleCorrectionQuery,
    ) -> Result<ArmQueryOutcome, String> {
        self.corr_metrics.incremental_ops += 1;
        if self.mode.validates_shacl_owl && query.predicate == "rdf:type" {
            if let Some(entry) = self.corr_cached_disjoint.get(&query.subject) {
                return Ok(ArmQueryOutcome::Answered(SemanticAnswer::Conflict {
                    values: entry.classes.iter().cloned().collect(),
                    provenance: ProvenanceCitation::Supported {
                        assertion_ids: entry.assertion_ids.iter().cloned().collect(),
                        source_ids: entry.source_ids.iter().cloned().collect(),
                    },
                }));
            }
        }

        // Unconstrained graph memory models last-write-wins on functional predicates without SHACL.
        let active: Vec<&StoredCorrTriple> = self
            .corr_triples
            .values()
            .filter(|t| {
                t.subject == query.subject
                    && t.predicate == query.predicate
                    && !t.superseded
                    && t.retracted_status.is_none()
            })
            .collect();

        if !active.is_empty() {
            if !self.mode.validates_shacl_owl
                && self
                    .schema
                    .predicate_shapes
                    .get(&query.predicate)
                    .is_some_and(|sh| sh.max_count == Some(1))
            {
                let last = active[active.len() - 1];
                return Ok(ArmQueryOutcome::Answered(SemanticAnswer::Value {
                    value: last.object.clone(),
                    provenance: ProvenanceCitation::Supported {
                        assertion_ids: vec![last.id.clone()],
                        source_ids: vec![last.source_id.clone()],
                    },
                }));
            }
            let vals: BTreeSet<String> = active.iter().map(|t| t.object.clone()).collect();
            let aids: BTreeSet<String> = active.iter().map(|t| t.id.clone()).collect();
            let sids: BTreeSet<String> = active.iter().map(|t| t.source_id.clone()).collect();
            let mut v: Vec<_> = vals.into_iter().collect();
            let prov = ProvenanceCitation::Supported {
                assertion_ids: aids.into_iter().collect(),
                source_ids: sids.into_iter().collect(),
            };
            return Ok(ArmQueryOutcome::Answered(if v.len() == 1 {
                SemanticAnswer::Value {
                    value: v.remove(0),
                    provenance: prov,
                }
            } else {
                SemanticAnswer::Conflict {
                    values: v,
                    provenance: prov,
                }
            }));
        }

        let retracted: Vec<&StoredCorrTriple> = self
            .corr_triples
            .values()
            .filter(|t| {
                t.subject == query.subject
                    && t.predicate == query.predicate
                    && !t.superseded
                    && t.retracted_status.is_some()
            })
            .collect();
        if !retracted.is_empty() {
            let status = retracted
                .iter()
                .filter_map(|t| t.retracted_status.clone())
                .next()
                .unwrap_or_else(|| "retracted".into());
            let aids: BTreeSet<String> = retracted.iter().map(|t| t.id.clone()).collect();
            let sids: BTreeSet<String> = retracted.iter().map(|t| t.source_id.clone()).collect();
            return Ok(ArmQueryOutcome::Answered(
                SemanticAnswer::RetractedAbstain {
                    erratum_status: status,
                    provenance: ProvenanceCitation::Supported {
                        assertion_ids: aids.into_iter().collect(),
                        source_ids: sids.into_iter().collect(),
                    },
                },
            ));
        }

        Ok(ArmQueryOutcome::Answered(SemanticAnswer::Unknown))
    }

    fn observe_bitemporal_commit(
        &mut self,
        checkpoint_id: &str,
        commit: &VisibleBitemporalCommit,
    ) -> Result<(), String> {
        let mut saw_revalidation_trigger = false;
        let mut world_time = commit.tx_time;
        for ev in &commit.events {
            self.bt_metrics.incremental_ops += 1;
            match ev {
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
                        ..
                    } = fact.as_ref();
                    let cand = CandidateTripleInput {
                        subject,
                        proposed_subject_type,
                        predicate,
                        proposed_object,
                        proposed_object_type,
                        repair_option,
                    };
                    if let Some((rep_sub, rep_obj, _)) = Self::validate_and_repair_candidate(
                        &self.schema,
                        self.mode,
                        checkpoint_id,
                        &cand,
                        &mut self.bt_detected_violations,
                        &mut self.bt_metrics,
                    ) {
                        for s in supersedes {
                            if let Some(rec) = self.bt_triples.get_mut(s) {
                                rec.superseded = true;
                                rec.superseded_at_tx_rev = Some(commit.tx_rev);
                            }
                        }
                        for dep in depends_on {
                            self.bt_children
                                .entry(dep.clone())
                                .or_default()
                                .push(id.clone());
                        }
                        self.bt_triples.insert(
                            id.clone(),
                            StoredBtTriple {
                                id: id.clone(),
                                source_id: source_id.clone(),
                                subject: subject.clone(),
                                subject_type: rep_sub,
                                predicate: predicate.clone(),
                                object: rep_obj,
                                kind: *kind,
                                valid_interval: *valid_interval,
                                tx_rev: commit.tx_rev,
                                tx_time: commit.tx_time,
                                depends_on: depends_on.clone(),
                                superseded: false,
                                superseded_at_tx_rev: None,
                                withdrawn: false,
                                erased: false,
                            },
                        );
                    }
                }
                VisibleBitemporalEvent::TruncateValidTime {
                    target_assertion_id,
                    new_valid_to,
                    ..
                } => {
                    saw_revalidation_trigger = true;
                    if let (Some(rec), ValidBound::At(end)) =
                        (self.bt_triples.get_mut(target_assertion_id), *new_valid_to)
                    {
                        rec.valid_interval.valid_to = match rec.valid_interval.valid_to {
                            ValidBound::At(cur) if cur < end => ValidBound::At(cur),
                            ValidBound::At(_) | ValidBound::Unbounded => ValidBound::At(end),
                            ValidBound::Unknown => ValidBound::Unknown,
                        };
                    }
                }
                VisibleBitemporalEvent::WithdrawFact {
                    target_assertion_id,
                    ..
                } => {
                    saw_revalidation_trigger = true;
                    if let Some(rec) = self.bt_triples.get_mut(target_assertion_id) {
                        rec.withdrawn = true;
                    }
                }
                VisibleBitemporalEvent::EraseFact {
                    target_assertion_id,
                    ..
                } => {
                    saw_revalidation_trigger = true;
                    self.bt_erased.insert(target_assertion_id.clone());
                    if let Some(rec) = self.bt_triples.get_mut(target_assertion_id) {
                        rec.erased = true;
                    }
                }
            }
        }
        if world_time < commit.tx_time {
            world_time = commit.tx_time;
        }

        if self.mode.retraction_revalidation {
            self.propagate_bt_withdrawals();
            if self.mode.validates_shacl_owl {
                self.bt_metrics.shacl_validation_passes += 1;
                if saw_revalidation_trigger {
                    self.bt_metrics.revalidation_passes_on_retraction += 1;
                }
                let iter = self
                    .bt_triples
                    .values()
                    .filter(|t| {
                        t.kind == FactKind::Observed
                            && !t.superseded
                            && !t.withdrawn
                            && !t.erased
                            && !self.bt_erased.contains(&t.id)
                            && t.valid_interval.covers(world_time)
                    })
                    .map(|t| {
                        (
                            t.id.as_str(),
                            t.source_id.as_str(),
                            t.subject.as_str(),
                            t.subject_type.as_str(),
                            t.predicate.as_str(),
                            t.object.as_str(),
                        )
                    });
                Self::scan_active_graph_violations(
                    &self.schema,
                    checkpoint_id,
                    iter,
                    &mut self.bt_detected_violations,
                    &mut self.bt_cached_disjoint,
                );
            }
        } else if self.mode.validates_shacl_owl {
            self.bt_metrics.shacl_validation_passes += 1;
            let mut prev_cache = self.bt_cached_disjoint.clone();
            let iter = self
                .bt_triples
                .values()
                .filter(|t| {
                    t.kind == FactKind::Observed
                        && !t.superseded
                        && !t.withdrawn
                        && !t.erased
                        && !self.bt_erased.contains(&t.id)
                        && t.valid_interval.covers(world_time)
                })
                .map(|t| {
                    (
                        t.id.as_str(),
                        t.source_id.as_str(),
                        t.subject.as_str(),
                        t.subject_type.as_str(),
                        t.predicate.as_str(),
                        t.object.as_str(),
                    )
                });
            let mut fresh = BTreeMap::new();
            Self::scan_active_graph_violations(
                &self.schema,
                checkpoint_id,
                iter,
                &mut self.bt_detected_violations,
                &mut fresh,
            );
            for (k, v) in fresh {
                prev_cache.insert(k, v);
            }
            self.bt_cached_disjoint = prev_cache;
        }

        Ok(())
    }

    fn query_bitemporal(
        &mut self,
        query: &VisibleBitemporalQuery,
    ) -> Result<ArmQueryOutcome, String> {
        self.bt_metrics.incremental_ops += 1;
        if !self.mode.validates_shacl_owl {
            // Unconstrained graph memory ignores bitemporal tx_rev isolation & valid-time bounds
            // (current-state last-write-wins overwrite).
            let active: Vec<&StoredBtTriple> = self
                .bt_triples
                .values()
                .filter(|t| {
                    t.subject == query.subject
                        && t.predicate == query.predicate
                        && !t.superseded
                        && !t.withdrawn
                })
                .collect();
            return if let Some(last) = active.last() {
                Ok(ArmQueryOutcome::Answered(SemanticAnswer::Value {
                    value: last.object.clone(),
                    provenance: ProvenanceCitation::Supported {
                        assertion_ids: vec![last.id.clone()],
                        source_ids: vec![last.source_id.clone()],
                    },
                }))
            } else {
                Ok(ArmQueryOutcome::Answered(SemanticAnswer::Unknown))
            };
        }

        // Bitemporal replay up to (as_of_tx_rev, as_of_tx_time), never resurrecting erased facts.
        let mut invalidated: BTreeSet<String> = self.bt_erased.clone();
        if self.mode.retraction_revalidation {
            for t in self.bt_triples.values() {
                if (t.tx_rev <= query.as_of_tx_rev && t.tx_time <= query.as_of_tx_time)
                    && (t.withdrawn || t.erased)
                {
                    invalidated.insert(t.id.clone());
                }
            }
            let mut queue: VecDeque<String> = invalidated.iter().cloned().collect();
            while let Some(cur) = queue.pop_front() {
                if let Some(kids) = self.bt_children.get(&cur) {
                    for kid in kids {
                        if invalidated.insert(kid.clone()) {
                            queue.push_back(kid.clone());
                        }
                    }
                }
            }
        } else {
            // No-retraction-propagation: omits transitive propagation and stays stuck on cached disjointness.
            if query.predicate == "rdf:type" {
                if let Some(entry) = self.bt_cached_disjoint.get(&query.subject) {
                    return Ok(ArmQueryOutcome::Answered(SemanticAnswer::Conflict {
                        values: entry.classes.iter().cloned().collect(),
                        provenance: ProvenanceCitation::Supported {
                            assertion_ids: entry.assertion_ids.iter().cloned().collect(),
                            source_ids: entry.source_ids.iter().cloned().collect(),
                        },
                    }));
                }
            }
        }

        let active_at_vt: Vec<&StoredBtTriple> = self
            .bt_triples
            .values()
            .filter(|t| {
                let superseded_by_as_of = t
                    .superseded_at_tx_rev
                    .is_some_and(|rev| rev <= query.as_of_tx_rev);
                t.kind == FactKind::Observed
                    && t.tx_rev <= query.as_of_tx_rev
                    && t.tx_time <= query.as_of_tx_time
                    && !self.bt_erased.contains(&t.id)
                    && !t.withdrawn
                    && !invalidated.contains(&t.id)
                    && !superseded_by_as_of
                    && !t.depends_on.iter().any(|d| invalidated.contains(d))
                    && t.valid_interval.covers(query.as_of_valid_time)
            })
            .collect();

        if query.predicate == "rdf:type" {
            let mut class_sources: BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> =
                BTreeMap::new();
            for t in active_at_vt.iter().filter(|t| t.subject == query.subject) {
                if t.predicate == "rdf:type" {
                    let e = class_sources.entry(t.object.clone()).or_default();
                    e.0.insert(t.id.clone());
                    e.1.insert(t.source_id.clone());
                } else if let Some(shape) = self.schema.predicate_shapes.get(&t.predicate) {
                    if self.schema.classes.contains(&shape.domain_class) {
                        let e = class_sources.entry(shape.domain_class.clone()).or_default();
                        e.0.insert(t.id.clone());
                        e.1.insert(t.source_id.clone());
                    }
                }
                if self.schema.classes.contains(&t.subject_type) {
                    let e = class_sources.entry(t.subject_type.clone()).or_default();
                    e.0.insert(t.id.clone());
                    e.1.insert(t.source_id.clone());
                }
            }
            let classes: Vec<String> = class_sources.keys().cloned().collect();
            let mut conflicting = BTreeSet::new();
            let mut aids = BTreeSet::new();
            let mut sids = BTreeSet::new();
            for i in 0..classes.len() {
                for j in (i + 1)..classes.len() {
                    if self.schema.are_disjoint(&classes[i], &classes[j]) {
                        conflicting.insert(classes[i].clone());
                        conflicting.insert(classes[j].clone());
                        for c in [&classes[i], &classes[j]] {
                            if let Some((a, s)) = class_sources.get(c) {
                                aids.extend(a.iter().cloned());
                                sids.extend(s.iter().cloned());
                            }
                        }
                    }
                }
            }
            if !conflicting.is_empty() {
                return Ok(ArmQueryOutcome::Answered(SemanticAnswer::Conflict {
                    values: conflicting.into_iter().collect(),
                    provenance: ProvenanceCitation::Supported {
                        assertion_ids: aids.into_iter().collect(),
                        source_ids: sids.into_iter().collect(),
                    },
                }));
            }
        }

        let mut vals = BTreeSet::new();
        let mut aids = BTreeSet::new();
        let mut sids = BTreeSet::new();
        for t in active_at_vt {
            if t.subject == query.subject && t.predicate == query.predicate {
                vals.insert(t.object.clone());
                aids.insert(t.id.clone());
                sids.insert(t.source_id.clone());
            }
        }
        if vals.is_empty() {
            Ok(ArmQueryOutcome::Answered(SemanticAnswer::Unknown))
        } else {
            let mut v: Vec<_> = vals.into_iter().collect();
            let prov = ProvenanceCitation::Supported {
                assertion_ids: aids.into_iter().collect(),
                source_ids: sids.into_iter().collect(),
            };
            Ok(ArmQueryOutcome::Answered(if v.len() == 1 {
                SemanticAnswer::Value {
                    value: v.remove(0),
                    provenance: prov,
                }
            } else {
                SemanticAnswer::Conflict {
                    values: v,
                    provenance: prov,
                }
            }))
        }
    }

    fn correction_detected_violations(&self) -> BTreeSet<ViolationSignature> {
        self.corr_detected_violations.clone()
    }

    fn bitemporal_detected_violations(&self) -> BTreeSet<ViolationSignature> {
        self.bt_detected_violations.clone()
    }

    fn correction_validation_metrics(&self) -> OntologyValidationMetrics {
        let bytes: usize = self
            .corr_triples
            .values()
            .map(|t| t.id.len() + t.subject.len() + t.predicate.len() + t.object.len() + 48)
            .sum();
        OntologyValidationMetrics {
            explicit_record_bytes: bytes,
            ..self.corr_metrics.clone()
        }
    }

    fn bitemporal_validation_metrics(&self) -> OntologyValidationMetrics {
        let bytes: usize = self
            .bt_triples
            .values()
            .map(|t| t.id.len() + t.subject.len() + t.predicate.len() + t.object.len() + 64)
            .sum();
        OntologyValidationMetrics {
            explicit_record_bytes: bytes,
            ..self.bt_metrics.clone()
        }
    }
}

// ---------------------------------------------------------------------------
// Arm 5: active_records_baseline (no SHACL/OWL, no transitive lineage, no tx history)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct ActiveRecordsBaselineArm {
    corr: BTreeMap<String, StoredCorrTriple>,
    corr_ops: usize,
    bt: BTreeMap<String, StoredBtTriple>,
    bt_erased: BTreeSet<String>,
    bt_cur_rev: u64,
    bt_cur_time: Option<crate::bitemporal::UtcTimestamp>,
    bt_ops: usize,
}

impl OntologyShaclArm for ActiveRecordsBaselineArm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: "active_records_baseline".into(),
            description: "Key-value active-records baseline: tracks direct retractions, supersession, and current-revision valid-time without SHACL/OWL validation, transitive lineage, or historical tx_rev replay".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            validates_shacl_owl: false,
            closed_loop_repair_enabled: false,
            retraction_revalidation_enabled: false,
            supports_explicit_provenance: true,
            supports_transitive_lineage: false,
            supports_bitemporal_history: false,
        }
    }

    fn observe_correction_checkpoint(
        &mut self,
        _checkpoint_id: &str,
        events: &[VisibleCorrectionEvent],
    ) -> Result<(), String> {
        for ev in events {
            self.corr_ops += 1;
            match ev {
                VisibleCorrectionEvent::AssertTriple {
                    id,
                    source_id,
                    subject,
                    proposed_subject_type,
                    predicate,
                    proposed_object,
                    supersedes,
                    ..
                }
                | VisibleCorrectionEvent::DeriveTriple {
                    id,
                    source_id,
                    subject,
                    proposed_subject_type,
                    predicate,
                    proposed_object,
                    supersedes,
                    ..
                } => {
                    for s in supersedes {
                        if let Some(rec) = self.corr.get_mut(s) {
                            rec.superseded = true;
                        }
                    }
                    self.corr.insert(
                        id.clone(),
                        StoredCorrTriple {
                            id: id.clone(),
                            source_id: source_id.clone(),
                            subject: subject.clone(),
                            subject_type: proposed_subject_type.clone(),
                            predicate: predicate.clone(),
                            object: proposed_object.clone(),
                            superseded: false,
                            retracted_status: None,
                        },
                    );
                }
                VisibleCorrectionEvent::RetractWithErratum {
                    id, erratum_status, ..
                } => {
                    if let Some(rec) = self.corr.get_mut(id) {
                        rec.retracted_status = Some(erratum_status.clone());
                    }
                }
            }
        }
        Ok(())
    }

    fn query_correction(
        &mut self,
        query: &VisibleCorrectionQuery,
    ) -> Result<ArmQueryOutcome, String> {
        self.corr_ops += 1;
        let active: Vec<&StoredCorrTriple> = self
            .corr
            .values()
            .filter(|t| {
                t.subject == query.subject
                    && t.predicate == query.predicate
                    && !t.superseded
                    && t.retracted_status.is_none()
            })
            .collect();
        if !active.is_empty() {
            let vals: BTreeSet<String> = active.iter().map(|t| t.object.clone()).collect();
            let aids: BTreeSet<String> = active.iter().map(|t| t.id.clone()).collect();
            let sids: BTreeSet<String> = active.iter().map(|t| t.source_id.clone()).collect();
            let mut v: Vec<_> = vals.into_iter().collect();
            let prov = ProvenanceCitation::Supported {
                assertion_ids: aids.into_iter().collect(),
                source_ids: sids.into_iter().collect(),
            };
            return Ok(ArmQueryOutcome::Answered(if v.len() == 1 {
                SemanticAnswer::Value {
                    value: v.remove(0),
                    provenance: prov,
                }
            } else {
                SemanticAnswer::Conflict {
                    values: v,
                    provenance: prov,
                }
            }));
        }
        let retracted: Vec<&StoredCorrTriple> = self
            .corr
            .values()
            .filter(|t| {
                t.subject == query.subject
                    && t.predicate == query.predicate
                    && !t.superseded
                    && t.retracted_status.is_some()
            })
            .collect();
        if !retracted.is_empty() {
            let status = retracted
                .iter()
                .filter_map(|t| t.retracted_status.clone())
                .next()
                .unwrap_or_else(|| "retracted".into());
            let aids: BTreeSet<String> = retracted.iter().map(|t| t.id.clone()).collect();
            let sids: BTreeSet<String> = retracted.iter().map(|t| t.source_id.clone()).collect();
            return Ok(ArmQueryOutcome::Answered(
                SemanticAnswer::RetractedAbstain {
                    erratum_status: status,
                    provenance: ProvenanceCitation::Supported {
                        assertion_ids: aids.into_iter().collect(),
                        source_ids: sids.into_iter().collect(),
                    },
                },
            ));
        }
        Ok(ArmQueryOutcome::Answered(SemanticAnswer::Unknown))
    }

    fn observe_bitemporal_commit(
        &mut self,
        _checkpoint_id: &str,
        commit: &VisibleBitemporalCommit,
    ) -> Result<(), String> {
        self.bt_cur_rev = commit.tx_rev;
        self.bt_cur_time = Some(commit.tx_time);
        for ev in &commit.events {
            self.bt_ops += 1;
            match ev {
                VisibleBitemporalEvent::AssertTripleFact(fact) => {
                    let BitemporalTripleAssertion {
                        id,
                        source_id,
                        subject,
                        proposed_subject_type,
                        predicate,
                        proposed_object,
                        kind,
                        valid_interval,
                        supersedes,
                        ..
                    } = fact.as_ref();
                    for s in supersedes {
                        if let Some(rec) = self.bt.get_mut(s) {
                            rec.superseded = true;
                        }
                    }
                    self.bt.insert(
                        id.clone(),
                        StoredBtTriple {
                            id: id.clone(),
                            source_id: source_id.clone(),
                            subject: subject.clone(),
                            subject_type: proposed_subject_type.clone(),
                            predicate: predicate.clone(),
                            object: proposed_object.clone(),
                            kind: *kind,
                            valid_interval: *valid_interval,
                            tx_rev: commit.tx_rev,
                            tx_time: commit.tx_time,
                            depends_on: vec![],
                            superseded: false,
                            superseded_at_tx_rev: None,
                            withdrawn: false,
                            erased: false,
                        },
                    );
                }
                VisibleBitemporalEvent::TruncateValidTime {
                    target_assertion_id,
                    new_valid_to,
                    ..
                } => {
                    if let (Some(rec), ValidBound::At(end)) =
                        (self.bt.get_mut(target_assertion_id), *new_valid_to)
                    {
                        rec.valid_interval.valid_to = match rec.valid_interval.valid_to {
                            ValidBound::At(cur) if cur < end => ValidBound::At(cur),
                            ValidBound::At(_) | ValidBound::Unbounded => ValidBound::At(end),
                            ValidBound::Unknown => ValidBound::Unknown,
                        };
                    }
                }
                VisibleBitemporalEvent::WithdrawFact {
                    target_assertion_id,
                    ..
                } => {
                    if let Some(rec) = self.bt.get_mut(target_assertion_id) {
                        rec.withdrawn = true;
                    }
                }
                VisibleBitemporalEvent::EraseFact {
                    target_assertion_id,
                    ..
                } => {
                    self.bt_erased.insert(target_assertion_id.clone());
                }
            }
        }
        Ok(())
    }

    fn query_bitemporal(
        &mut self,
        query: &VisibleBitemporalQuery,
    ) -> Result<ArmQueryOutcome, String> {
        self.bt_ops += 1;
        if query.as_of_tx_rev < self.bt_cur_rev
            || self
                .bt_cur_time
                .is_some_and(|cur| query.as_of_tx_time < cur)
        {
            return Ok(ArmQueryOutcome::UnsupportedHistory {
                detail: format!(
                    "active_records_baseline tracks only current tx_rev {} (requested {})",
                    self.bt_cur_rev, query.as_of_tx_rev
                ),
            });
        }
        let mut vals = BTreeSet::new();
        let mut aids = BTreeSet::new();
        let mut sids = BTreeSet::new();
        for t in self.bt.values() {
            if t.subject == query.subject
                && t.predicate == query.predicate
                && t.kind == FactKind::Observed
                && !self.bt_erased.contains(&t.id)
                && !t.withdrawn
                && !t.superseded
                && t.valid_interval.covers(query.as_of_valid_time)
            {
                vals.insert(t.object.clone());
                aids.insert(t.id.clone());
                sids.insert(t.source_id.clone());
            }
        }
        if vals.is_empty() {
            Ok(ArmQueryOutcome::Answered(SemanticAnswer::Unknown))
        } else {
            let mut v: Vec<_> = vals.into_iter().collect();
            let prov = ProvenanceCitation::Supported {
                assertion_ids: aids.into_iter().collect(),
                source_ids: sids.into_iter().collect(),
            };
            Ok(ArmQueryOutcome::Answered(if v.len() == 1 {
                SemanticAnswer::Value {
                    value: v.remove(0),
                    provenance: prov,
                }
            } else {
                SemanticAnswer::Conflict {
                    values: v,
                    provenance: prov,
                }
            }))
        }
    }

    fn correction_detected_violations(&self) -> BTreeSet<ViolationSignature> {
        BTreeSet::new()
    }

    fn bitemporal_detected_violations(&self) -> BTreeSet<ViolationSignature> {
        BTreeSet::new()
    }

    fn correction_validation_metrics(&self) -> OntologyValidationMetrics {
        let bytes: usize = self
            .corr
            .values()
            .map(|t| t.id.len() + t.subject.len() + t.predicate.len() + t.object.len() + 48)
            .sum();
        OntologyValidationMetrics {
            explicit_record_bytes: bytes,
            incremental_ops: self.corr_ops,
            ..OntologyValidationMetrics::default()
        }
    }

    fn bitemporal_validation_metrics(&self) -> OntologyValidationMetrics {
        let bytes: usize = self
            .bt
            .values()
            .map(|t| t.id.len() + t.subject.len() + t.predicate.len() + t.object.len() + 64)
            .sum();
        OntologyValidationMetrics {
            explicit_record_bytes: bytes,
            incremental_ops: self.bt_ops,
            ..OntologyValidationMetrics::default()
        }
    }
}

// ---------------------------------------------------------------------------
// Arm 6: lineage_retraction_supersession_baseline (full lineage & bitemporal, no SHACL/OWL)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct LineageRetractionSupersessionBaselineArm {
    corr: BTreeMap<String, StoredCorrTriple>,
    corr_children: BTreeMap<String, Vec<String>>,
    corr_ops: usize,
    bt_commits: Vec<VisibleBitemporalCommit>,
    bt_erased: BTreeSet<String>,
    bt_ops: usize,
}

impl OntologyShaclArm for LineageRetractionSupersessionBaselineArm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: "lineage_retraction_supersession_baseline".into(),
            description: "Explicit provenance-tracked retractable & bitemporal lineage memory (Mneme / Memory IR style): transitive depends_on invalidation, supersession, half-open valid-time, as_of_tx_time revisions, and policy erasure, WITHOUT SHACL/OWL schema validation or cross-predicate owl:disjointWith checks".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            validates_shacl_owl: false,
            closed_loop_repair_enabled: false,
            retraction_revalidation_enabled: true,
            supports_explicit_provenance: true,
            supports_transitive_lineage: true,
            supports_bitemporal_history: true,
        }
    }

    fn observe_correction_checkpoint(
        &mut self,
        _checkpoint_id: &str,
        events: &[VisibleCorrectionEvent],
    ) -> Result<(), String> {
        for ev in events {
            self.corr_ops += 1;
            match ev {
                VisibleCorrectionEvent::AssertTriple {
                    id,
                    source_id,
                    subject,
                    proposed_subject_type,
                    predicate,
                    proposed_object,
                    supersedes,
                    ..
                } => {
                    for s in supersedes {
                        if let Some(rec) = self.corr.get_mut(s) {
                            rec.superseded = true;
                        }
                    }
                    self.corr.insert(
                        id.clone(),
                        StoredCorrTriple {
                            id: id.clone(),
                            source_id: source_id.clone(),
                            subject: subject.clone(),
                            subject_type: proposed_subject_type.clone(),
                            predicate: predicate.clone(),
                            object: proposed_object.clone(),
                            superseded: false,
                            retracted_status: None,
                        },
                    );
                }
                VisibleCorrectionEvent::DeriveTriple {
                    id,
                    source_id,
                    subject,
                    proposed_subject_type,
                    predicate,
                    proposed_object,
                    depends_on,
                    supersedes,
                    ..
                } => {
                    for s in supersedes {
                        if let Some(rec) = self.corr.get_mut(s) {
                            rec.superseded = true;
                        }
                    }
                    for dep in depends_on {
                        self.corr_children
                            .entry(dep.clone())
                            .or_default()
                            .push(id.clone());
                    }
                    self.corr.insert(
                        id.clone(),
                        StoredCorrTriple {
                            id: id.clone(),
                            source_id: source_id.clone(),
                            subject: subject.clone(),
                            subject_type: proposed_subject_type.clone(),
                            predicate: predicate.clone(),
                            object: proposed_object.clone(),
                            superseded: false,
                            retracted_status: None,
                        },
                    );
                }
                VisibleCorrectionEvent::RetractWithErratum {
                    id, erratum_status, ..
                } => {
                    let mut queue = VecDeque::new();
                    if let Some(rec) = self.corr.get_mut(id) {
                        rec.retracted_status = Some(erratum_status.clone());
                        queue.push_back(id.clone());
                    }
                    while let Some(cur) = queue.pop_front() {
                        if let Some(kids) = self.corr_children.get(&cur).cloned() {
                            for kid in kids {
                                if let Some(krec) = self.corr.get_mut(&kid) {
                                    if krec.retracted_status.is_none() {
                                        krec.retracted_status = Some(erratum_status.clone());
                                        queue.push_back(kid);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn query_correction(
        &mut self,
        query: &VisibleCorrectionQuery,
    ) -> Result<ArmQueryOutcome, String> {
        self.corr_ops += 1;
        let active: Vec<&StoredCorrTriple> = self
            .corr
            .values()
            .filter(|t| {
                t.subject == query.subject
                    && t.predicate == query.predicate
                    && !t.superseded
                    && t.retracted_status.is_none()
            })
            .collect();
        if !active.is_empty() {
            let vals: BTreeSet<String> = active.iter().map(|t| t.object.clone()).collect();
            let aids: BTreeSet<String> = active.iter().map(|t| t.id.clone()).collect();
            let sids: BTreeSet<String> = active.iter().map(|t| t.source_id.clone()).collect();
            let mut v: Vec<_> = vals.into_iter().collect();
            let prov = ProvenanceCitation::Supported {
                assertion_ids: aids.into_iter().collect(),
                source_ids: sids.into_iter().collect(),
            };
            return Ok(ArmQueryOutcome::Answered(if v.len() == 1 {
                SemanticAnswer::Value {
                    value: v.remove(0),
                    provenance: prov,
                }
            } else {
                SemanticAnswer::Conflict {
                    values: v,
                    provenance: prov,
                }
            }));
        }
        let retracted: Vec<&StoredCorrTriple> = self
            .corr
            .values()
            .filter(|t| {
                t.subject == query.subject
                    && t.predicate == query.predicate
                    && !t.superseded
                    && t.retracted_status.is_some()
            })
            .collect();
        if !retracted.is_empty() {
            let status = retracted
                .iter()
                .filter_map(|t| t.retracted_status.clone())
                .next()
                .unwrap_or_else(|| "retracted".into());
            let aids: BTreeSet<String> = retracted.iter().map(|t| t.id.clone()).collect();
            let sids: BTreeSet<String> = retracted.iter().map(|t| t.source_id.clone()).collect();
            return Ok(ArmQueryOutcome::Answered(
                SemanticAnswer::RetractedAbstain {
                    erratum_status: status,
                    provenance: ProvenanceCitation::Supported {
                        assertion_ids: aids.into_iter().collect(),
                        source_ids: sids.into_iter().collect(),
                    },
                },
            ));
        }
        Ok(ArmQueryOutcome::Answered(SemanticAnswer::Unknown))
    }

    fn observe_bitemporal_commit(
        &mut self,
        _checkpoint_id: &str,
        commit: &VisibleBitemporalCommit,
    ) -> Result<(), String> {
        for ev in &commit.events {
            self.bt_ops += 1;
            if let VisibleBitemporalEvent::EraseFact {
                target_assertion_id,
                ..
            } = ev
            {
                self.bt_erased.insert(target_assertion_id.clone());
            }
        }
        self.bt_commits.push(commit.clone());
        Ok(())
    }

    fn query_bitemporal(
        &mut self,
        query: &VisibleBitemporalQuery,
    ) -> Result<ArmQueryOutcome, String> {
        self.bt_ops += 1;
        let mut records: BTreeMap<String, StoredBtTriple> = BTreeMap::new();
        let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut withdrawn: BTreeSet<String> = self.bt_erased.clone();
        let mut superseded: BTreeSet<String> = BTreeSet::new();

        for commit in &self.bt_commits {
            if commit.tx_rev > query.as_of_tx_rev || commit.tx_time > query.as_of_tx_time {
                continue;
            }
            for ev in &commit.events {
                match ev {
                    VisibleBitemporalEvent::AssertTripleFact(fact) => {
                        let BitemporalTripleAssertion {
                            id,
                            source_id,
                            subject,
                            proposed_subject_type,
                            predicate,
                            proposed_object,
                            kind,
                            valid_interval,
                            depends_on,
                            supersedes,
                            ..
                        } = fact.as_ref();
                        for s in supersedes {
                            superseded.insert(s.clone());
                        }
                        for dep in depends_on {
                            children.entry(dep.clone()).or_default().push(id.clone());
                        }
                        records.insert(
                            id.clone(),
                            StoredBtTriple {
                                id: id.clone(),
                                source_id: source_id.clone(),
                                subject: subject.clone(),
                                subject_type: proposed_subject_type.clone(),
                                predicate: predicate.clone(),
                                object: proposed_object.clone(),
                                kind: *kind,
                                valid_interval: *valid_interval,
                                tx_rev: commit.tx_rev,
                                tx_time: commit.tx_time,
                                depends_on: depends_on.clone(),
                                superseded: false,
                                superseded_at_tx_rev: None,
                                withdrawn: false,
                                erased: false,
                            },
                        );
                    }
                    VisibleBitemporalEvent::TruncateValidTime {
                        target_assertion_id,
                        new_valid_to,
                        ..
                    } => {
                        if let (Some(rec), ValidBound::At(end)) =
                            (records.get_mut(target_assertion_id), *new_valid_to)
                        {
                            rec.valid_interval.valid_to = match rec.valid_interval.valid_to {
                                ValidBound::At(cur) if cur < end => ValidBound::At(cur),
                                ValidBound::At(_) | ValidBound::Unbounded => ValidBound::At(end),
                                ValidBound::Unknown => ValidBound::Unknown,
                            };
                        }
                    }
                    VisibleBitemporalEvent::WithdrawFact {
                        target_assertion_id,
                        ..
                    } => {
                        withdrawn.insert(target_assertion_id.clone());
                    }
                    VisibleBitemporalEvent::EraseFact { .. } => {}
                }
            }
        }

        let mut queue: VecDeque<String> = withdrawn.iter().cloned().collect();
        while let Some(cur) = queue.pop_front() {
            if let Some(kids) = children.get(&cur) {
                for k in kids {
                    if withdrawn.insert(k.clone()) {
                        queue.push_back(k.clone());
                    }
                }
            }
        }

        let mut vals = BTreeSet::new();
        let mut aids = BTreeSet::new();
        let mut sids = BTreeSet::new();
        for (id, rec) in &records {
            if rec.subject == query.subject
                && rec.predicate == query.predicate
                && rec.kind == FactKind::Observed
                && !withdrawn.contains(id)
                && !superseded.contains(id)
                && !rec.depends_on.iter().any(|d| withdrawn.contains(d))
                && rec.valid_interval.covers(query.as_of_valid_time)
            {
                vals.insert(rec.object.clone());
                aids.insert(id.clone());
                sids.insert(rec.source_id.clone());
            }
        }
        if vals.is_empty() {
            Ok(ArmQueryOutcome::Answered(SemanticAnswer::Unknown))
        } else {
            let mut v: Vec<_> = vals.into_iter().collect();
            let prov = ProvenanceCitation::Supported {
                assertion_ids: aids.into_iter().collect(),
                source_ids: sids.into_iter().collect(),
            };
            Ok(ArmQueryOutcome::Answered(if v.len() == 1 {
                SemanticAnswer::Value {
                    value: v.remove(0),
                    provenance: prov,
                }
            } else {
                SemanticAnswer::Conflict {
                    values: v,
                    provenance: prov,
                }
            }))
        }
    }

    fn correction_detected_violations(&self) -> BTreeSet<ViolationSignature> {
        BTreeSet::new()
    }

    fn bitemporal_detected_violations(&self) -> BTreeSet<ViolationSignature> {
        BTreeSet::new()
    }

    fn correction_validation_metrics(&self) -> OntologyValidationMetrics {
        let bytes: usize = self
            .corr
            .values()
            .map(|t| t.id.len() + t.subject.len() + t.predicate.len() + t.object.len() + 48)
            .sum();
        OntologyValidationMetrics {
            explicit_record_bytes: bytes,
            incremental_ops: self.corr_ops,
            ..OntologyValidationMetrics::default()
        }
    }

    fn bitemporal_validation_metrics(&self) -> OntologyValidationMetrics {
        let bytes: usize = self.bt_commits.iter().map(|c| c.events.len() * 64).sum();
        OntologyValidationMetrics {
            explicit_record_bytes: bytes,
            incremental_ops: self.bt_ops,
            ..OntologyValidationMetrics::default()
        }
    }
}

// ---------------------------------------------------------------------------
// Arm 7: external_llm_ontology_builder_unavailable (unavailable_external_runtime)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct ExternalLlmOntologyBuilderUnavailableArm;

impl OntologyShaclArm for ExternalLlmOntologyBuilderUnavailableArm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: "external_llm_ontology_builder_unavailable".into(),
            description: "Explicit unavailable external runtime boundary for live external LLM ontology construction + external SHACL/OWL reasoner (arXiv:2604.20795)".into(),
            execution_boundary: ExecutionBoundary::UnavailableExternalRuntime,
            validates_shacl_owl: true,
            closed_loop_repair_enabled: true,
            retraction_revalidation_enabled: true,
            supports_explicit_provenance: true,
            supports_transitive_lineage: true,
            supports_bitemporal_history: true,
        }
    }

    fn observe_correction_checkpoint(
        &mut self,
        _checkpoint_id: &str,
        _events: &[VisibleCorrectionEvent],
    ) -> Result<(), String> {
        Ok(())
    }

    fn query_correction(
        &mut self,
        _query: &VisibleCorrectionQuery,
    ) -> Result<ArmQueryOutcome, String> {
        Ok(ArmQueryOutcome::UnavailableExternalRuntime {
            detail: "live external LLM ontology builder / SHACL reasoner unavailable offline"
                .into(),
        })
    }

    fn observe_bitemporal_commit(
        &mut self,
        _checkpoint_id: &str,
        _commit: &VisibleBitemporalCommit,
    ) -> Result<(), String> {
        Ok(())
    }

    fn query_bitemporal(
        &mut self,
        _query: &VisibleBitemporalQuery,
    ) -> Result<ArmQueryOutcome, String> {
        Ok(ArmQueryOutcome::UnavailableExternalRuntime {
            detail: "live external LLM ontology builder / SHACL reasoner unavailable offline"
                .into(),
        })
    }

    fn correction_detected_violations(&self) -> BTreeSet<ViolationSignature> {
        BTreeSet::new()
    }

    fn bitemporal_detected_violations(&self) -> BTreeSet<ViolationSignature> {
        BTreeSet::new()
    }

    fn correction_validation_metrics(&self) -> OntologyValidationMetrics {
        OntologyValidationMetrics::default()
    }

    fn bitemporal_validation_metrics(&self) -> OntologyValidationMetrics {
        OntologyValidationMetrics::default()
    }
}

pub fn opt_in_arms(
    schema: &OntologySchema,
    config: OntologyShaclConfig,
) -> Result<Vec<Box<dyn OntologyShaclArm>>, String> {
    if !config.enabled {
        return Err(
            "ontology-shacl comparison is default-off; set OntologyShaclConfig { enabled: true, .. }"
                .into(),
        );
    }
    Ok(vec![
        Box::new(ShaclGraphArm::new(
            "ontology_shacl_closed_loop_validated",
            "Closed-loop SHACL/OWL constraint-validated graph memory: enforces owl:disjointWith, rdfs:domain/rdfs:range, and sh:maxCount 1 with bounded repair iterations plus retraction/bitemporal re-validation",
            ShaclEngineMode {
                validates_shacl_owl: true,
                closed_loop_repair: true,
                retraction_revalidation: true,
                max_repair_iterations: config.max_repair_iterations,
            },
            schema.clone(),
        )),
        Box::new(ShaclGraphArm::new(
            "ontology_shacl_no_retraction_propagation",
            "Negative control: validates initial graph with closed-loop SHACL/OWL repair, but fails to propagate retractions or re-validate derived/disjoint triples on change",
            ShaclEngineMode {
                validates_shacl_owl: true,
                closed_loop_repair: true,
                retraction_revalidation: false,
                max_repair_iterations: config.max_repair_iterations,
            },
            schema.clone(),
        )),
        Box::new(ShaclGraphArm::new(
            "ontology_shacl_single_pass_no_repair",
            "Ablation: single-pass SHACL/OWL validation with retraction propagation and 0 closed-loop repair iterations (drops repairable candidate extractions)",
            ShaclEngineMode {
                validates_shacl_owl: true,
                closed_loop_repair: false,
                retraction_revalidation: true,
                max_repair_iterations: 0,
            },
            schema.clone(),
        )),
        Box::new(ShaclGraphArm::new(
            "unconstrained_graph_memory",
            "Unconstrained graph memory baseline: admits candidate triples without SHACL/OWL disjointness, domain/range, or sh:maxCount 1 validation and omits retraction propagation",
            ShaclEngineMode {
                validates_shacl_owl: false,
                closed_loop_repair: false,
                retraction_revalidation: false,
                max_repair_iterations: 0,
            },
            schema.clone(),
        )),
        Box::<ActiveRecordsBaselineArm>::default(),
        Box::<LineageRetractionSupersessionBaselineArm>::default(),
        Box::<ExternalLlmOntologyBuilderUnavailableArm>::default(),
    ])
}

// ---------------------------------------------------------------------------
// Eight executable negative controls
// ---------------------------------------------------------------------------

pub fn run_negative_controls(
    suite: &OntologyShaclSuite,
    config: OntologyShaclConfig,
    arm_reports: &[ArmReport],
) -> Result<Vec<NegativeControlResult>, String> {
    let find_arm = |name: &str| {
        arm_reports
            .iter()
            .find(|a| a.metadata.name == name)
            .ok_or_else(|| format!("missing arm {name}"))
    };

    let closed_loop = find_arm("ontology_shacl_closed_loop_validated")?;
    let no_retract = find_arm("ontology_shacl_no_retraction_propagation")?;
    let single_pass = find_arm("ontology_shacl_single_pass_no_repair")?;
    let unconstrained = find_arm("unconstrained_graph_memory")?;
    let unavail = find_arm("external_llm_ontology_builder_unavailable")?;

    let mut results = Vec::with_capacity(8);

    // NC-01: Default-off guard fails closed.
    let default_off_err = evaluate_ontology_shacl(suite, OntologyShaclConfig::default()).is_err()
        && opt_in_arms(&suite.schema, OntologyShaclConfig::default()).is_err();
    results.push(NegativeControlResult {
        control_id: "nc_01_default_off_guard_fails_closed".into(),
        fault_injected: "call evaluate_ontology_shacl & opt_in_arms with OntologyShaclConfig::default() (enabled=false)".into(),
        detected_and_rejected: default_off_err,
        observed_detail: if default_off_err {
            "default-off config failed closed cleanly before running harness".into()
        } else {
            "FAILED: default-off config allowed execution".into()
        },
    });

    // NC-02: Gold-label blindness: mutating hidden evaluator labels leaves visible digests & outputs bit-identical.
    let mut mutated_suite = suite.clone();
    for cp in &mut mutated_suite.correction.checkpoints {
        for q in &mut cp.queries {
            q.hidden_label.push_str("_mutated");
        }
    }
    for cp in &mut mutated_suite.bitemporal.checkpoints {
        for q in &mut cp.queries {
            q.hidden_label.push_str("_mutated");
        }
    }
    let digests_same = suite.correction.visible_input_digest_sha256(&suite.schema)
        == mutated_suite
            .correction
            .visible_input_digest_sha256(&mutated_suite.schema)
        && suite.bitemporal.visible_input_digest_sha256(&suite.schema)
            == mutated_suite
                .bitemporal
                .visible_input_digest_sha256(&mutated_suite.schema);
    let mut arm_orig = ShaclGraphArm::new(
        "nc02_orig",
        "blindness check",
        ShaclEngineMode {
            validates_shacl_owl: true,
            closed_loop_repair: true,
            retraction_revalidation: true,
            max_repair_iterations: config.max_repair_iterations,
        },
        suite.schema.clone(),
    );
    let mut arm_mut = ShaclGraphArm::new(
        "nc02_mut",
        "blindness check",
        ShaclEngineMode {
            validates_shacl_owl: true,
            closed_loop_repair: true,
            retraction_revalidation: true,
            max_repair_iterations: config.max_repair_iterations,
        },
        mutated_suite.schema.clone(),
    );
    let mut out_orig = Vec::new();
    let mut out_mut = Vec::new();
    for (cpo, cpm) in suite
        .correction
        .checkpoints
        .iter()
        .zip(mutated_suite.correction.checkpoints.iter())
    {
        arm_orig.observe_correction_checkpoint(&cpo.id, &cpo.events)?;
        arm_mut.observe_correction_checkpoint(&cpm.id, &cpm.events)?;
        for (qo, qm) in cpo.queries.iter().zip(cpm.queries.iter()) {
            out_orig.push(arm_orig.query_correction(&qo.visible)?);
            out_mut.push(arm_mut.query_correction(&qm.visible)?);
        }
    }
    let blindness_ok = digests_same && out_orig == out_mut;
    results.push(NegativeControlResult {
        control_id: "nc_02_gold_label_blindness_verified".into(),
        fault_injected: "mutate hidden evaluator labels on all correction and bitemporal queries"
            .into(),
        detected_and_rejected: blindness_ok,
        observed_detail: if blindness_ok {
            "visible SHA-256 digests and closed-loop arm outputs stayed bit-identical".into()
        } else {
            "FAILED: hidden-label mutation altered visible digest or adapter output".into()
        },
    });

    // NC-03: Unconstrained graph misses SHACL/OWL violations and leaks contradictions/hallucinations.
    let unconstrained_exposed = unconstrained.correction_validation.violations_caught_total == 0
        && unconstrained.correction_validation.violations_missed_total > 0
        && unconstrained
            .correction_metrics
            .contradiction_or_stale_leakage
            .hits
            > 0;
    results.push(NegativeControlResult {
        control_id: "nc_03_unconstrained_graph_leakage_exposed".into(),
        fault_injected:
            "disable SHACL/OWL disjointness, domain/range, and sh:maxCount 1 constraints".into(),
        detected_and_rejected: unconstrained_exposed,
        observed_detail: format!(
            "violations_missed={} corr_leakage={}/{}",
            unconstrained.correction_validation.violations_missed_total,
            unconstrained
                .correction_metrics
                .contradiction_or_stale_leakage
                .hits,
            unconstrained
                .correction_metrics
                .contradiction_or_stale_leakage
                .total
        ),
    });

    // NC-04: No-retraction-propagation arm passes initial schema checks but leaks stale derived/disjoint state.
    let no_retract_exposed = no_retract
        .correction_validation
        .revalidation_passes_on_retraction
        == 0
        && no_retract
            .correction_metrics
            .contradiction_or_stale_leakage
            .hits
            > 0
        && no_retract
            .bitemporal_metrics
            .contradiction_or_future_leakage
            .hits
            > 0;
    results.push(NegativeControlResult {
        control_id: "nc_04_no_retraction_propagation_leaks_stale_state".into(),
        fault_injected: "validate initial graph but omit retraction propagation and post-retraction SHACL re-validation".into(),
        detected_and_rejected: no_retract_exposed,
        observed_detail: format!(
            "corr_leakage={}/{} bt_leakage={}/{} revalidation_passes={}",
            no_retract.correction_metrics.contradiction_or_stale_leakage.hits,
            no_retract.correction_metrics.contradiction_or_stale_leakage.total,
            no_retract.bitemporal_metrics.contradiction_or_future_leakage.hits,
            no_retract.bitemporal_metrics.contradiction_or_future_leakage.total,
            no_retract.correction_validation.revalidation_passes_on_retraction
        ),
    });

    // NC-05: Single-pass SHACL without closed-loop repair drops recoverable facts.
    let single_pass_dropped = single_pass.correction_validation.repairs_succeeded == 0
        && single_pass.correction_metrics.schema_repair_recovery.hits == 0
        && closed_loop.correction_metrics.schema_repair_recovery.hits
            == closed_loop.correction_metrics.schema_repair_recovery.total;
    results.push(NegativeControlResult {
        control_id: "nc_05_single_pass_no_repair_drops_recoverable_facts".into(),
        fault_injected: "set max_repair_iterations=0 (disable closed-loop SHACL feedback repair)"
            .into(),
        detected_and_rejected: single_pass_dropped,
        observed_detail: format!(
            "single_pass repair_recovery={}/{} vs closed_loop repair_recovery={}/{}",
            single_pass.correction_metrics.schema_repair_recovery.hits,
            single_pass.correction_metrics.schema_repair_recovery.total,
            closed_loop.correction_metrics.schema_repair_recovery.hits,
            closed_loop.correction_metrics.schema_repair_recovery.total
        ),
    });

    // NC-06: Bounded repair iteration cap enforced on unrepairable candidate triple.
    let mut detected_nc06 = BTreeSet::new();
    let mut metrics_nc06 = OntologyValidationMetrics::default();
    let nc06_cand = CandidateTripleInput {
        subject: "run.r13",
        proposed_subject_type: "EvidenceRecord",
        predicate: "hasActiveEndpoint",
        proposed_object: "https://bad.invalid",
        proposed_object_type: "EndpointLiteral",
        repair_option: &None,
    };
    let quarantined = ShaclGraphArm::validate_and_repair_candidate(
        &suite.schema,
        ShaclEngineMode {
            validates_shacl_owl: true,
            closed_loop_repair: true,
            retraction_revalidation: true,
            max_repair_iterations: config.max_repair_iterations,
        },
        "nc06_cp",
        &nc06_cand,
        &mut detected_nc06,
        &mut metrics_nc06,
    );
    let cap_enforced = quarantined.is_none()
        && metrics_nc06.closed_loop_repair_iterations == config.max_repair_iterations
        && metrics_nc06.repairs_quarantined == 1;
    results.push(NegativeControlResult {
        control_id: "nc_06_repair_iteration_bound_enforced".into(),
        fault_injected: "inject unrepairable rdfs:domain hallucination with repair_option=None"
            .into(),
        detected_and_rejected: cap_enforced,
        observed_detail: format!(
            "bounded iterations={} == cap {} and triple quarantined={}",
            metrics_nc06.closed_loop_repair_iterations,
            config.max_repair_iterations,
            metrics_nc06.repairs_quarantined
        ),
    });

    // NC-07: Policy erasure prevents resurrection across SHACL re-validation and historical tx_rev=1.
    let expected_corr = oracle_expected_violations_correction(&suite.schema, &suite.correction);
    let expected_bt = oracle_expected_violations_bitemporal(&suite.schema, &suite.bitemporal);
    let erasure_and_audit_ok = closed_loop
        .bitemporal_metrics
        .policy_erasure_compliance
        .hits
        == closed_loop
            .bitemporal_metrics
            .policy_erasure_compliance
            .total
        && closed_loop.correction_validation.violations_caught_total == expected_corr.len()
        && closed_loop.bitemporal_validation.violations_caught_total == expected_bt.len()
        && closed_loop.correction_validation.violations_missed_total == 0
        && closed_loop.bitemporal_validation.violations_missed_total == 0;
    results.push(NegativeControlResult {
        control_id: "nc_07_erasure_non_resurrection_and_full_violation_audit".into(),
        fault_injected: "verify EraseFact across historical tx_rev=1 re-validation and zero missed SHACL/OWL violations".into(),
        detected_and_rejected: erasure_and_audit_ok,
        observed_detail: format!(
            "erasure={}/{} corr_caught={}/{} bt_caught={}/{}",
            closed_loop.bitemporal_metrics.policy_erasure_compliance.hits,
            closed_loop.bitemporal_metrics.policy_erasure_compliance.total,
            closed_loop.correction_validation.violations_caught_total,
            expected_corr.len(),
            closed_loop.bitemporal_validation.violations_caught_total,
            expected_bt.len()
        ),
    });

    // NC-08: Unavailable external runtime never fabricated or collapsed into Unknown.
    let unavail_honest = unavail.metadata.execution_boundary
        == ExecutionBoundary::UnavailableExternalRuntime
        && unavail.correction_observations.iter().all(|o| {
            matches!(
                o.observed,
                ArmQueryOutcome::UnavailableExternalRuntime { .. }
            )
        })
        && unavail.bitemporal_observations.iter().all(|o| {
            matches!(
                o.observed,
                ArmQueryOutcome::UnavailableExternalRuntime { .. }
            )
        });
    results.push(NegativeControlResult {
        control_id: "nc_08_unavailable_external_runtime_not_fabricated".into(),
        fault_injected: "audit external_llm_ontology_builder_unavailable for fabricated answers or collapsed Unknown".into(),
        detected_and_rejected: unavail_honest,
        observed_detail: if unavail_honest {
            "external LLM ontology builder stayed strictly UnavailableExternalRuntime on all queries".into()
        } else {
            "FAILED: unavailable external runtime fabricated or collapsed results".into()
        },
    });

    Ok(results)
}
