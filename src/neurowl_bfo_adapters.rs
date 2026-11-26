//! Pure-Rust BFO SNAP/SPAN + NeurOWL bridge-axiom abduction engines,
//! 6 comparison arms, and 8 executable negative controls for
//! OnixResearch/memory-lab#24 (default-off).
//!
//! Strictly `#![forbid(unsafe_code)]`, zero external crates, zero I/O.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::bitemporal::{FactKind, UtcTimestamp, ValidBound, ValidInterval};
use crate::neurowl_bfo::{
    evaluate_neurowl_bfo, AbductionAccounting, ArmMetadata, ArmQueryOutcome,
    BfoBitemporalAssertion, BfoCategory, BfoOntologySpec, CandidateBridgeAxiom, ExecutionBoundary,
    NegativeControlResult, NeurowlBfoArm, NeurowlBfoArmReport, NeurowlBfoConfig, NeurowlBfoSuite,
    ProvenanceCitation, SemanticAnswer, TriplePattern, VisibleAbductionEvent,
    VisibleAbductionQuery, VisibleBfoBitemporalCommit, VisibleBfoBitemporalEvent,
    VisibleBfoBitemporalQuery,
};

// ---------------------------------------------------------------------------
// Shared BFO + NeurOWL Graph Engine (parameterized by arm mode)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EngineMode {
    bfo_separation: bool,
    abduction_enabled: bool,
    premise_tracked_retraction: bool,
}

#[derive(Clone, Debug)]
struct StoredCorrFact {
    id: String,
    source_id: String,
    subject: String,
    category: BfoCategory,
    predicate: String,
    object: String,
    depends_on_assertions: Vec<String>,
    depends_on_bridges: Vec<String>,
    active: bool,
    retracted_erratum: Option<String>,
}

#[derive(Clone, Debug)]
struct StickyAbducedFact {
    bridge_id: String,
    subject: String,
    predicate: String,
    object: String,
    assertion_ids: Vec<String>,
    source_ids: Vec<String>,
}

#[derive(Clone, Debug)]
struct ActiveTriple {
    id: String,
    source_id: String,
    subject: String,
    predicate: String,
    object: String,
    abduced_axiom_ids: Vec<String>,
}

#[derive(Clone, Debug)]
struct StoredBtFact {
    id: String,
    source_id: String,
    subject: String,
    category: BfoCategory,
    predicate: String,
    object: String,
    kind: FactKind,
    valid_interval: ValidInterval,
    tx_rev: u64,
    tx_time: UtcTimestamp,
    depends_on_assertions: Vec<String>,
    depends_on_bridges: Vec<String>,
    superseded_at_rev: Option<u64>,
    withdrawn_at_rev: Option<u64>,
    erased: bool,
}

#[derive(Clone, Debug)]
struct StickyBtAbduced {
    bridge_id: String,
    subject: String,
    predicate: String,
    object: String,
    assertion_ids: Vec<String>,
    source_ids: Vec<String>,
    introduced_tx_rev: u64,
    introduced_tx_time: UtcTimestamp,
    valid_interval: ValidInterval,
}

fn find_matching_triple<'a>(
    active: &'a [ActiveTriple],
    pat: &TriplePattern,
) -> Option<&'a ActiveTriple> {
    active.iter().find(|t| {
        t.subject == pat.subject && t.predicate == pat.predicate && t.object == pat.object
    })
}

fn bridge_is_consistent(
    ontology: &BfoOntologySpec,
    active: &[ActiveTriple],
    bridge: &CandidateBridgeAxiom,
    bfo_separation: bool,
) -> bool {
    if bfo_separation {
        if let Some(cat) = ontology.category_of(&bridge.consequent.subject) {
            if cat != bridge.target_category {
                return false;
            }
        }
        if bridge.target_category == BfoCategory::Occurrent && !bridge.allows_occurrent_overwrite {
            let exists = active.iter().any(|t| {
                t.subject == bridge.consequent.subject && t.predicate == bridge.consequent.predicate
            });
            if exists {
                return false;
            }
        }
    }
    for t in active {
        if t.subject == bridge.consequent.subject
            && ontology.values_disjoint(&t.object, &bridge.consequent.object)
        {
            return false;
        }
    }
    true
}

struct NeurowlBfoGraphArm {
    name: &'static str,
    description: &'static str,
    mode: EngineMode,
    ontology: BfoOntologySpec,
    max_abduction_hops: usize,
    // Correction state
    corr_facts: BTreeMap<String, StoredCorrFact>,
    corr_children: BTreeMap<String, Vec<String>>,
    corr_active_bridges: BTreeSet<String>,
    corr_retracted_bridge_errata: BTreeMap<String, (String, BTreeSet<String>, BTreeSet<String>)>,
    corr_sticky_abduced: BTreeMap<String, StickyAbducedFact>,
    corr_sticky_downstream: BTreeMap<String, StoredCorrFact>,
    corr_audit_notes: Vec<(String, String)>,
    corr_accounting: AbductionAccounting,
    // Bitemporal state
    bt_facts: BTreeMap<String, StoredBtFact>,
    bt_children: BTreeMap<String, Vec<String>>,
    bt_truncations: Vec<(u64, UtcTimestamp, String, ValidBound)>,
    bt_active_bridges: BTreeSet<String>,
    bt_sticky_abduced: BTreeMap<String, StickyBtAbduced>,
    bt_sticky_downstream: BTreeSet<String>,
    bt_current_rev: u64,
    bt_accounting: AbductionAccounting,
}

impl NeurowlBfoGraphArm {
    fn new(
        name: &'static str,
        description: &'static str,
        mode: EngineMode,
        ontology: BfoOntologySpec,
        max_abduction_hops: usize,
    ) -> Self {
        Self {
            name,
            description,
            mode,
            ontology,
            max_abduction_hops,
            corr_facts: BTreeMap::new(),
            corr_children: BTreeMap::new(),
            corr_active_bridges: BTreeSet::new(),
            corr_retracted_bridge_errata: BTreeMap::new(),
            corr_sticky_abduced: BTreeMap::new(),
            corr_sticky_downstream: BTreeMap::new(),
            corr_audit_notes: Vec::new(),
            corr_accounting: AbductionAccounting::default(),
            bt_facts: BTreeMap::new(),
            bt_children: BTreeMap::new(),
            bt_truncations: Vec::new(),
            bt_active_bridges: BTreeSet::new(),
            bt_sticky_abduced: BTreeMap::new(),
            bt_sticky_downstream: BTreeSet::new(),
            bt_current_rev: 0,
            bt_accounting: AbductionAccounting::default(),
        }
    }

    fn build_corr_base_and_deductive(&self) -> Vec<ActiveTriple> {
        let mut active: Vec<ActiveTriple> = self
            .corr_facts
            .values()
            .filter(|f| {
                f.active
                    && f.depends_on_bridges.is_empty()
                    && f.depends_on_assertions
                        .iter()
                        .all(|d| self.corr_facts.get(d).is_some_and(|df| df.active))
            })
            .map(|f| ActiveTriple {
                id: f.id.clone(),
                source_id: f.source_id.clone(),
                subject: f.subject.clone(),
                predicate: f.predicate.clone(),
                object: f.object.clone(),
                abduced_axiom_ids: Vec::new(),
            })
            .collect();

        for _ in 0..self.max_abduction_hops.max(1) {
            let mut added = Vec::new();
            for rule in &self.ontology.deductive_rules {
                let already = active.iter().any(|t| {
                    t.subject == rule.conclusion.subject
                        && t.predicate == rule.conclusion.predicate
                        && t.object == rule.conclusion.object
                });
                if already {
                    continue;
                }
                let mut aids = BTreeSet::new();
                let mut sids = BTreeSet::new();
                let mut ok = true;
                for p in &rule.premises {
                    if let Some(m) = find_matching_triple(&active, p) {
                        aids.insert(m.id.clone());
                        sids.insert(m.source_id.clone());
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    added.push(ActiveTriple {
                        id: aids.into_iter().collect::<Vec<_>>().join("+"),
                        source_id: sids.into_iter().collect::<Vec<_>>().join("+"),
                        subject: rule.conclusion.subject.clone(),
                        predicate: rule.conclusion.predicate.clone(),
                        object: rule.conclusion.object.clone(),
                        abduced_axiom_ids: Vec::new(),
                    });
                }
            }
            if added.is_empty() {
                break;
            }
            active.extend(added);
        }
        active
    }

    fn evaluate_corr_bridges(&mut self) {
        if !self.mode.abduction_enabled {
            return;
        }
        self.corr_accounting.abduction_evaluations += 1;
        let base_active = self.build_corr_base_and_deductive();

        if !self.mode.premise_tracked_retraction {
            // Untracked sticky mode: materialize any newly satisfied bridge without tracking retractions.
            for b in &self.ontology.candidate_bridges {
                if self.corr_sticky_abduced.contains_key(&b.bridge_id) {
                    continue;
                }
                let mut aids = BTreeSet::new();
                let mut sids = BTreeSet::new();
                let mut ok = true;
                for p in &b.antecedent_premises {
                    if let Some(m) = find_matching_triple(&base_active, p) {
                        aids.insert(m.id.clone());
                        sids.insert(m.source_id.clone());
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok
                    && bridge_is_consistent(
                        &self.ontology,
                        &base_active,
                        b,
                        self.mode.bfo_separation,
                    )
                {
                    self.corr_accounting.bridge_axioms_abduced += 1;
                    self.corr_active_bridges.insert(b.bridge_id.clone());
                    self.corr_sticky_abduced.insert(
                        b.bridge_id.clone(),
                        StickyAbducedFact {
                            bridge_id: b.bridge_id.clone(),
                            subject: b.consequent.subject.clone(),
                            predicate: b.consequent.predicate.clone(),
                            object: b.consequent.object.clone(),
                            assertion_ids: aids.into_iter().collect(),
                            source_ids: sids.into_iter().collect(),
                        },
                    );
                } else {
                    self.corr_accounting.bridge_axioms_rejected_unsound += 1;
                }
            }
            // Freeze any downstream conclusions that were satisfied at first arrival.
            for f in self.corr_facts.values() {
                if f.active
                    && !f.depends_on_bridges.is_empty()
                    && f.depends_on_bridges
                        .iter()
                        .all(|bid| self.corr_sticky_abduced.contains_key(bid))
                {
                    self.corr_sticky_downstream
                        .entry(f.id.clone())
                        .or_insert_with(|| f.clone());
                }
            }
            return;
        }

        // Premise-tracked mode: recompute active bridges from current active premises.
        let mut next_active = BTreeSet::new();
        for b in &self.ontology.candidate_bridges {
            let mut ok = true;
            for p in &b.antecedent_premises {
                if find_matching_triple(&base_active, p).is_none() {
                    ok = false;
                    break;
                }
            }
            if ok && bridge_is_consistent(&self.ontology, &base_active, b, self.mode.bfo_separation)
            {
                next_active.insert(b.bridge_id.clone());
                if !self.corr_active_bridges.contains(&b.bridge_id) {
                    self.corr_accounting.bridge_axioms_abduced += 1;
                }
                self.corr_retracted_bridge_errata.remove(&b.bridge_id);
            } else {
                self.corr_accounting.bridge_axioms_rejected_unsound += 1;
                if self.corr_active_bridges.contains(&b.bridge_id) {
                    self.corr_accounting
                        .bridge_axioms_retracted_on_premise_change += 1;
                    let cascaded = self
                        .corr_facts
                        .values()
                        .filter(|f| f.active && f.depends_on_bridges.contains(&b.bridge_id))
                        .count();
                    self.corr_accounting.downstream_conclusions_cascaded += cascaded;

                    // Record erratum provenance if any premise was retracted with erratum.
                    for p in &b.antecedent_premises {
                        if let Some(rf) = self.corr_facts.values().find(|f| {
                            !f.active
                                && f.retracted_erratum.is_some()
                                && f.subject == p.subject
                                && f.predicate == p.predicate
                                && f.object == p.object
                        }) {
                            let entry = self
                                .corr_retracted_bridge_errata
                                .entry(b.bridge_id.clone())
                                .or_insert_with(|| {
                                    (
                                        rf.retracted_erratum
                                            .clone()
                                            .unwrap_or_else(|| "retracted".into()),
                                        BTreeSet::new(),
                                        BTreeSet::new(),
                                    )
                                });
                            entry.1.insert(rf.id.clone());
                            entry.2.insert(rf.source_id.clone());
                        }
                    }
                }
            }
        }
        self.corr_active_bridges = next_active;
    }

    fn build_bt_base_at(&self, query: &VisibleBfoBitemporalQuery) -> Vec<ActiveTriple> {
        // Policy erasure is absolute across all revisions.
        let mut invalidated: BTreeSet<String> = BTreeSet::new();
        let mut queue: VecDeque<String> = VecDeque::new();
        for f in self.bt_facts.values() {
            let withdrawn = f
                .withdrawn_at_rev
                .is_some_and(|wr| wr <= query.as_of_tx_rev);
            if (f.erased || withdrawn) && invalidated.insert(f.id.clone()) {
                queue.push_back(f.id.clone());
            }
        }
        while let Some(cur) = queue.pop_front() {
            if let Some(kids) = self.bt_children.get(&cur) {
                for kid in kids {
                    if invalidated.insert(kid.clone()) {
                        queue.push_back(kid.clone());
                    }
                }
            }
        }

        // Apply truncations visible as of query tx_rev / tx_time.
        let mut effective_intervals: BTreeMap<&str, ValidInterval> = BTreeMap::new();
        for f in self.bt_facts.values() {
            if f.tx_rev <= query.as_of_tx_rev && f.tx_time <= query.as_of_tx_time {
                effective_intervals.insert(f.id.as_str(), f.valid_interval);
            }
        }
        for (rev, tx_time, target_id, new_end) in &self.bt_truncations {
            if *rev <= query.as_of_tx_rev && *tx_time <= query.as_of_tx_time {
                if let (Some(iv), ValidBound::At(end)) =
                    (effective_intervals.get_mut(target_id.as_str()), *new_end)
                {
                    iv.valid_to = match iv.valid_to {
                        ValidBound::At(cur) if cur < end => ValidBound::At(cur),
                        ValidBound::At(_) | ValidBound::Unbounded => ValidBound::At(end),
                        ValidBound::Unknown => ValidBound::Unknown,
                    };
                }
            }
        }

        self.bt_facts
            .values()
            .filter(|f| {
                let superseded = f
                    .superseded_at_rev
                    .is_some_and(|sr| sr <= query.as_of_tx_rev);
                f.tx_rev <= query.as_of_tx_rev
                    && f.tx_time <= query.as_of_tx_time
                    && f.kind == FactKind::Observed
                    && f.depends_on_bridges.is_empty()
                    && !f.erased
                    && !superseded
                    && !invalidated.contains(&f.id)
                    && !f
                        .depends_on_assertions
                        .iter()
                        .any(|d| invalidated.contains(d))
                    && effective_intervals
                        .get(f.id.as_str())
                        .is_some_and(|iv| iv.covers(query.as_of_valid_time))
            })
            .map(|f| ActiveTriple {
                id: f.id.clone(),
                source_id: f.source_id.clone(),
                subject: f.subject.clone(),
                predicate: f.predicate.clone(),
                object: f.object.clone(),
                abduced_axiom_ids: Vec::new(),
            })
            .collect()
    }
}

impl NeurowlBfoArm for NeurowlBfoGraphArm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: self.name.to_string(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            bfo_separation_enabled: self.mode.bfo_separation,
            ontology_abduction_enabled: self.mode.abduction_enabled,
            premise_tracked_retraction_enabled: self.mode.premise_tracked_retraction,
            description: self.description.to_string(),
        }
    }

    fn reset(&mut self) {
        self.corr_facts.clear();
        self.corr_children.clear();
        self.corr_active_bridges.clear();
        self.corr_retracted_bridge_errata.clear();
        self.corr_sticky_abduced.clear();
        self.corr_sticky_downstream.clear();
        self.corr_audit_notes.clear();
        self.corr_accounting = AbductionAccounting::default();
        self.bt_facts.clear();
        self.bt_children.clear();
        self.bt_truncations.clear();
        self.bt_active_bridges.clear();
        self.bt_sticky_abduced.clear();
        self.bt_sticky_downstream.clear();
        self.bt_current_rev = 0;
        self.bt_accounting = AbductionAccounting::default();
    }

    fn observe_correction_checkpoint(
        &mut self,
        _checkpoint_id: &str,
        events: &[VisibleAbductionEvent],
    ) {
        for ev in events {
            match ev {
                VisibleAbductionEvent::AssertFact {
                    id,
                    source_id,
                    subject,
                    category,
                    predicate,
                    object,
                    supersedes,
                    ..
                } => {
                    if self.mode.bfo_separation && *category == BfoCategory::Occurrent {
                        let blocks = supersedes.iter().any(|s| {
                            self.corr_facts
                                .get(s)
                                .is_some_and(|p| p.category == BfoCategory::Occurrent && p.active)
                        });
                        if blocks {
                            self.corr_accounting.occurrent_overwrite_attempts_blocked += 1;
                            continue;
                        }
                    } else {
                        for s in supersedes {
                            if let Some(prev) = self.corr_facts.get_mut(s) {
                                if !self.mode.bfo_separation
                                    && prev.category == BfoCategory::Occurrent
                                {
                                    self.corr_accounting.occurrent_silent_overwrites += 1;
                                }
                                prev.active = false;
                            }
                        }
                    }

                    self.corr_facts.insert(
                        id.clone(),
                        StoredCorrFact {
                            id: id.clone(),
                            source_id: source_id.clone(),
                            subject: subject.clone(),
                            category: *category,
                            predicate: predicate.clone(),
                            object: object.clone(),
                            depends_on_assertions: Vec::new(),
                            depends_on_bridges: Vec::new(),
                            active: true,
                            retracted_erratum: None,
                        },
                    );
                }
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
                    ..
                } => {
                    for s in supersedes {
                        if let Some(prev) = self.corr_facts.get_mut(s) {
                            if self.mode.bfo_separation && prev.category == BfoCategory::Occurrent {
                                self.corr_accounting.occurrent_overwrite_attempts_blocked += 1;
                                continue;
                            }
                            prev.active = false;
                        }
                    }
                    for dep in depends_on_assertions {
                        self.corr_children
                            .entry(dep.clone())
                            .or_default()
                            .push(id.clone());
                    }
                    self.corr_facts.insert(
                        id.clone(),
                        StoredCorrFact {
                            id: id.clone(),
                            source_id: source_id.clone(),
                            subject: subject.clone(),
                            category: *category,
                            predicate: predicate.clone(),
                            object: object.clone(),
                            depends_on_assertions: depends_on_assertions.clone(),
                            depends_on_bridges: depends_on_bridges.clone(),
                            active: true,
                            retracted_erratum: None,
                        },
                    );
                }
                VisibleAbductionEvent::RetractWithErratum {
                    target_assertion_id,
                    erratum_status,
                    ..
                } => {
                    let mut queue = VecDeque::new();
                    let mut seen = BTreeSet::new();
                    if seen.insert(target_assertion_id.clone()) {
                        queue.push_back(target_assertion_id.clone());
                    }
                    while let Some(cur) = queue.pop_front() {
                        if let Some(f) = self.corr_facts.get_mut(&cur) {
                            f.active = false;
                            f.retracted_erratum = Some(erratum_status.clone());
                        }
                        if let Some(kids) = self.corr_children.get(&cur) {
                            for kid in kids {
                                if seen.insert(kid.clone()) {
                                    queue.push_back(kid.clone());
                                }
                            }
                        }
                    }
                }
                VisibleAbductionEvent::AnnotateOccurrent {
                    target_assertion_id,
                    audit_note,
                    ..
                } => {
                    self.corr_accounting.occurrent_audit_annotations_recorded += 1;
                    self.corr_audit_notes
                        .push((target_assertion_id.clone(), audit_note.clone()));
                }
            }
        }
        self.evaluate_corr_bridges();
    }

    fn query_correction(&self, query: &VisibleAbductionQuery) -> ArmQueryOutcome {
        let mut active = self.build_corr_base_and_deductive();

        if self.mode.abduction_enabled {
            if self.mode.premise_tracked_retraction {
                for bid in &self.corr_active_bridges {
                    if let Some(b) = self
                        .ontology
                        .candidate_bridges
                        .iter()
                        .find(|b| &b.bridge_id == bid)
                    {
                        let mut aids = BTreeSet::new();
                        let mut sids = BTreeSet::new();
                        for p in &b.antecedent_premises {
                            if let Some(m) = find_matching_triple(&active, p) {
                                aids.insert(m.id.clone());
                                sids.insert(m.source_id.clone());
                            }
                        }
                        active.push(ActiveTriple {
                            id: aids.into_iter().collect::<Vec<_>>().join("+"),
                            source_id: sids.into_iter().collect::<Vec<_>>().join("+"),
                            subject: b.consequent.subject.clone(),
                            predicate: b.consequent.predicate.clone(),
                            object: b.consequent.object.clone(),
                            abduced_axiom_ids: vec![b.bridge_id.clone()],
                        });
                    }
                }
                for f in self.corr_facts.values() {
                    if f.active
                        && !f.depends_on_bridges.is_empty()
                        && f.depends_on_assertions
                            .iter()
                            .all(|d| self.corr_facts.get(d).is_some_and(|df| df.active))
                        && f.depends_on_bridges
                            .iter()
                            .all(|bid| self.corr_active_bridges.contains(bid))
                    {
                        active.push(ActiveTriple {
                            id: f.id.clone(),
                            source_id: f.source_id.clone(),
                            subject: f.subject.clone(),
                            predicate: f.predicate.clone(),
                            object: f.object.clone(),
                            abduced_axiom_ids: f.depends_on_bridges.clone(),
                        });
                    }
                }
            } else {
                // Sticky untracked abduction: emit sticky abduced bridges and frozen downstream conclusions!
                for st in self.corr_sticky_abduced.values() {
                    active.push(ActiveTriple {
                        id: st.assertion_ids.join("+"),
                        source_id: st.source_ids.join("+"),
                        subject: st.subject.clone(),
                        predicate: st.predicate.clone(),
                        object: st.object.clone(),
                        abduced_axiom_ids: vec![st.bridge_id.clone()],
                    });
                }
                for f in self.corr_sticky_downstream.values() {
                    active.push(ActiveTriple {
                        id: f.id.clone(),
                        source_id: f.source_id.clone(),
                        subject: f.subject.clone(),
                        predicate: f.predicate.clone(),
                        object: f.object.clone(),
                        abduced_axiom_ids: f.depends_on_bridges.clone(),
                    });
                }
            }
        }

        let mut vals = BTreeSet::new();
        let mut aids = BTreeSet::new();
        let mut sids = BTreeSet::new();
        let mut bids = BTreeSet::new();
        for t in &active {
            if t.subject == query.subject && t.predicate == query.predicate {
                vals.insert(t.object.clone());
                aids.insert(t.id.clone());
                sids.insert(t.source_id.clone());
                bids.extend(t.abduced_axiom_ids.iter().cloned());
            }
        }

        if vals.len() > 1 {
            return ArmQueryOutcome::Answered(SemanticAnswer::Conflict {
                values: vals.into_iter().collect(),
                provenance: ProvenanceCitation::Supported {
                    assertion_ids: aids.into_iter().collect(),
                    source_ids: sids.into_iter().collect(),
                    abduced_axiom_ids: bids.into_iter().collect(),
                },
            });
        }
        if let Some(v) = vals.into_iter().next() {
            return ArmQueryOutcome::Answered(SemanticAnswer::Value {
                value: v,
                provenance: ProvenanceCitation::Supported {
                    assertion_ids: aids.into_iter().collect(),
                    source_ids: sids.into_iter().collect(),
                    abduced_axiom_ids: bids.into_iter().collect(),
                },
            });
        }

        // Direct retraction with erratum
        let direct_retracted: Vec<&StoredCorrFact> = self
            .corr_facts
            .values()
            .filter(|f| {
                !f.active
                    && f.retracted_erratum.is_some()
                    && f.subject == query.subject
                    && f.predicate == query.predicate
            })
            .collect();
        if let Some(first) = direct_retracted.first() {
            let mut r_aids = BTreeSet::new();
            let mut r_sids = BTreeSet::new();
            let mut r_bids = BTreeSet::new();
            for f in &direct_retracted {
                r_aids.insert(f.id.clone());
                r_sids.insert(f.source_id.clone());
                r_bids.extend(f.depends_on_bridges.iter().cloned());
            }
            return ArmQueryOutcome::Answered(SemanticAnswer::RetractedAbstain {
                erratum_status: first
                    .retracted_erratum
                    .clone()
                    .unwrap_or_else(|| "retracted".into()),
                provenance: ProvenanceCitation::Supported {
                    assertion_ids: r_aids.into_iter().collect(),
                    source_ids: r_sids.into_iter().collect(),
                    abduced_axiom_ids: r_bids.into_iter().collect(),
                },
            });
        }

        if self.mode.abduction_enabled && self.mode.premise_tracked_retraction {
            if let Some(b) = self.ontology.candidate_bridges.iter().find(|b| {
                b.consequent.subject == query.subject && b.consequent.predicate == query.predicate
            }) {
                if let Some((err, r_aids, r_sids)) =
                    self.corr_retracted_bridge_errata.get(&b.bridge_id)
                {
                    return ArmQueryOutcome::Answered(SemanticAnswer::RetractedAbstain {
                        erratum_status: err.clone(),
                        provenance: ProvenanceCitation::Supported {
                            assertion_ids: r_aids.iter().cloned().collect(),
                            source_ids: r_sids.iter().cloned().collect(),
                            abduced_axiom_ids: vec![b.bridge_id.clone()],
                        },
                    });
                }
            }
            if let Some(df) = self.corr_facts.values().find(|f| {
                f.subject == query.subject
                    && f.predicate == query.predicate
                    && !f.depends_on_bridges.is_empty()
            }) {
                for bid in &df.depends_on_bridges {
                    if let Some((err, r_aids, r_sids)) = self.corr_retracted_bridge_errata.get(bid)
                    {
                        let mut all_aids = r_aids.clone();
                        all_aids.insert(df.id.clone());
                        let mut all_sids = r_sids.clone();
                        all_sids.insert(df.source_id.clone());
                        return ArmQueryOutcome::Answered(SemanticAnswer::RetractedAbstain {
                            erratum_status: err.clone(),
                            provenance: ProvenanceCitation::Supported {
                                assertion_ids: all_aids.into_iter().collect(),
                                source_ids: all_sids.into_iter().collect(),
                                abduced_axiom_ids: vec![bid.clone()],
                            },
                        });
                    }
                }
            }
        }

        ArmQueryOutcome::Answered(SemanticAnswer::Unknown)
    }

    fn correction_accounting(&self) -> AbductionAccounting {
        self.corr_accounting.clone()
    }

    fn observe_bitemporal_commit(
        &mut self,
        _checkpoint_id: &str,
        commit: &VisibleBfoBitemporalCommit,
    ) {
        self.bt_current_rev = commit.tx_rev;
        for ev in &commit.events {
            match ev {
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
                        ..
                    } = fact.as_ref();

                    if self.mode.bfo_separation && *category == BfoCategory::Occurrent {
                        let blocks = supersedes.iter().any(|s| {
                            self.bt_facts
                                .get(s)
                                .is_some_and(|p| p.category == BfoCategory::Occurrent)
                        });
                        if blocks {
                            self.bt_accounting.occurrent_overwrite_attempts_blocked += 1;
                            continue;
                        }
                    } else {
                        for s in supersedes {
                            if let Some(prev) = self.bt_facts.get_mut(s) {
                                if !self.mode.bfo_separation
                                    && prev.category == BfoCategory::Occurrent
                                {
                                    self.bt_accounting.occurrent_silent_overwrites += 1;
                                }
                                if prev.superseded_at_rev.is_none() {
                                    prev.superseded_at_rev = Some(commit.tx_rev);
                                }
                            }
                        }
                    }

                    for dep in depends_on_assertions {
                        self.bt_children
                            .entry(dep.clone())
                            .or_default()
                            .push(id.clone());
                    }

                    self.bt_facts.insert(
                        id.clone(),
                        StoredBtFact {
                            id: id.clone(),
                            source_id: source_id.clone(),
                            subject: subject.clone(),
                            category: *category,
                            predicate: predicate.clone(),
                            object: object.clone(),
                            kind: *kind,
                            valid_interval: *valid_interval,
                            tx_rev: commit.tx_rev,
                            tx_time: commit.tx_time,
                            depends_on_assertions: depends_on_assertions.clone(),
                            depends_on_bridges: depends_on_bridges.clone(),
                            superseded_at_rev: None,
                            withdrawn_at_rev: None,
                            erased: false,
                        },
                    );
                }
                VisibleBfoBitemporalEvent::TruncateValidTime {
                    target_assertion_id,
                    new_valid_to,
                    ..
                } => {
                    self.bt_truncations.push((
                        commit.tx_rev,
                        commit.tx_time,
                        target_assertion_id.clone(),
                        *new_valid_to,
                    ));
                }
                VisibleBfoBitemporalEvent::WithdrawFact {
                    target_assertion_id,
                    ..
                } => {
                    if let Some(f) = self.bt_facts.get_mut(target_assertion_id) {
                        if f.withdrawn_at_rev.is_none() {
                            f.withdrawn_at_rev = Some(commit.tx_rev);
                        }
                    }
                }
                VisibleBfoBitemporalEvent::EraseFact {
                    target_assertion_id,
                    ..
                } => {
                    if let Some(f) = self.bt_facts.get_mut(target_assertion_id) {
                        f.erased = true;
                    }
                }
            }
        }

        // Evaluate bridges at this commit (used for accounting and sticky materialization).
        if self.mode.abduction_enabled {
            self.bt_accounting.abduction_evaluations += 1;
            let current_active: Vec<ActiveTriple> = self
                .bt_facts
                .values()
                .filter(|f| {
                    f.kind == FactKind::Observed
                        && f.depends_on_bridges.is_empty()
                        && !f.erased
                        && f.superseded_at_rev.is_none()
                        && f.withdrawn_at_rev.is_none()
                })
                .map(|f| ActiveTriple {
                    id: f.id.clone(),
                    source_id: f.source_id.clone(),
                    subject: f.subject.clone(),
                    predicate: f.predicate.clone(),
                    object: f.object.clone(),
                    abduced_axiom_ids: Vec::new(),
                })
                .collect();

            if !self.mode.premise_tracked_retraction {
                for b in &self.ontology.candidate_bridges {
                    if self.bt_sticky_abduced.contains_key(&b.bridge_id) {
                        continue;
                    }
                    let mut aids = BTreeSet::new();
                    let mut sids = BTreeSet::new();
                    let mut valid_froms = Vec::new();
                    let mut valid_tos = Vec::new();
                    let mut ok = true;
                    for p in &b.antecedent_premises {
                        if let Some(m) = find_matching_triple(&current_active, p) {
                            aids.insert(m.id.clone());
                            sids.insert(m.source_id.clone());
                            if let Some(sf) = self.bt_facts.get(&m.id) {
                                valid_froms.push(sf.valid_interval.valid_from);
                                valid_tos.push(sf.valid_interval.valid_to);
                            }
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok
                        && bridge_is_consistent(
                            &self.ontology,
                            &current_active,
                            b,
                            self.mode.bfo_separation,
                        )
                    {
                        self.bt_accounting.bridge_axioms_abduced += 1;
                        // Sticky mode retains initial un-truncated valid interval from commit time.
                        let vf = valid_froms
                            .into_iter()
                            .find_map(|v| match v {
                                ValidBound::At(ts) => Some(ValidBound::At(ts)),
                                _ => None,
                            })
                            .unwrap_or(ValidBound::Unbounded);
                        let _ = valid_tos;
                        self.bt_sticky_abduced.insert(
                            b.bridge_id.clone(),
                            StickyBtAbduced {
                                bridge_id: b.bridge_id.clone(),
                                subject: b.consequent.subject.clone(),
                                predicate: b.consequent.predicate.clone(),
                                object: b.consequent.object.clone(),
                                assertion_ids: aids.into_iter().collect(),
                                source_ids: sids.into_iter().collect(),
                                introduced_tx_rev: commit.tx_rev,
                                introduced_tx_time: commit.tx_time,
                                valid_interval: ValidInterval {
                                    valid_from: vf,
                                    valid_to: ValidBound::Unbounded,
                                },
                            },
                        );
                    }
                }
                for f in self.bt_facts.values() {
                    if !f.depends_on_bridges.is_empty()
                        && f.depends_on_bridges
                            .iter()
                            .all(|bid| self.bt_sticky_abduced.contains_key(bid))
                    {
                        self.bt_sticky_downstream.insert(f.id.clone());
                    }
                }
            } else {
                // Premise-tracked accounting across bitemporal commits (at latest truncated state).
                let truncated_ids: BTreeSet<&str> = self
                    .bt_truncations
                    .iter()
                    .filter(|(rev, _, _, _)| *rev <= commit.tx_rev)
                    .map(|(_, _, target, _)| target.as_str())
                    .collect();
                let current_untruncated: Vec<ActiveTriple> = current_active
                    .iter()
                    .filter(|t| !truncated_ids.contains(t.id.as_str()))
                    .cloned()
                    .collect();
                let mut next_bt_bridges = BTreeSet::new();
                for b in &self.ontology.candidate_bridges {
                    let ok = b
                        .antecedent_premises
                        .iter()
                        .all(|p| find_matching_triple(&current_untruncated, p).is_some());
                    if ok
                        && bridge_is_consistent(
                            &self.ontology,
                            &current_untruncated,
                            b,
                            self.mode.bfo_separation,
                        )
                    {
                        next_bt_bridges.insert(b.bridge_id.clone());
                        if !self.bt_active_bridges.contains(&b.bridge_id) {
                            self.bt_accounting.bridge_axioms_abduced += 1;
                        }
                    } else if self.bt_active_bridges.contains(&b.bridge_id) {
                        self.bt_accounting.bridge_axioms_retracted_on_premise_change += 1;
                    }
                }
                self.bt_active_bridges = next_bt_bridges;
            }
        }
    }

    fn query_bitemporal(&self, query: &VisibleBfoBitemporalQuery) -> ArmQueryOutcome {
        let mut active = self.build_bt_base_at(query);

        if self.mode.abduction_enabled {
            if self.mode.premise_tracked_retraction {
                let mut active_bridges = BTreeSet::new();
                for b in &self.ontology.candidate_bridges {
                    let mut aids = BTreeSet::new();
                    let mut sids = BTreeSet::new();
                    let mut ok = true;
                    for p in &b.antecedent_premises {
                        if let Some(m) = find_matching_triple(&active, p) {
                            aids.insert(m.id.clone());
                            sids.insert(m.source_id.clone());
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok
                        && bridge_is_consistent(
                            &self.ontology,
                            &active,
                            b,
                            self.mode.bfo_separation,
                        )
                    {
                        active_bridges.insert(b.bridge_id.clone());
                        active.push(ActiveTriple {
                            id: aids.into_iter().collect::<Vec<_>>().join("+"),
                            source_id: sids.into_iter().collect::<Vec<_>>().join("+"),
                            subject: b.consequent.subject.clone(),
                            predicate: b.consequent.predicate.clone(),
                            object: b.consequent.object.clone(),
                            abduced_axiom_ids: vec![b.bridge_id.clone()],
                        });
                    }
                }

                for f in self.bt_facts.values() {
                    let superseded = f
                        .superseded_at_rev
                        .is_some_and(|sr| sr <= query.as_of_tx_rev);
                    let withdrawn = f
                        .withdrawn_at_rev
                        .is_some_and(|wr| wr <= query.as_of_tx_rev);
                    if f.tx_rev <= query.as_of_tx_rev
                        && f.tx_time <= query.as_of_tx_time
                        && f.kind == FactKind::Observed
                        && !f.depends_on_bridges.is_empty()
                        && !f.erased
                        && !superseded
                        && !withdrawn
                        && f.depends_on_bridges
                            .iter()
                            .all(|bid| active_bridges.contains(bid))
                        && f.valid_interval.covers(query.as_of_valid_time)
                    {
                        active.push(ActiveTriple {
                            id: f.id.clone(),
                            source_id: f.source_id.clone(),
                            subject: f.subject.clone(),
                            predicate: f.predicate.clone(),
                            object: f.object.clone(),
                            abduced_axiom_ids: f.depends_on_bridges.clone(),
                        });
                    }
                }
            } else {
                // Sticky untracked abduction ignores subsequent truncation / withdrawal / erasure.
                for st in self.bt_sticky_abduced.values() {
                    if st.introduced_tx_rev <= query.as_of_tx_rev
                        && st.introduced_tx_time <= query.as_of_tx_time
                        && st.valid_interval.covers(query.as_of_valid_time)
                    {
                        active.push(ActiveTriple {
                            id: st.assertion_ids.join("+"),
                            source_id: st.source_ids.join("+"),
                            subject: st.subject.clone(),
                            predicate: st.predicate.clone(),
                            object: st.object.clone(),
                            abduced_axiom_ids: vec![st.bridge_id.clone()],
                        });
                    }
                }
                for id in &self.bt_sticky_downstream {
                    if let Some(f) = self.bt_facts.get(id) {
                        if f.tx_rev <= query.as_of_tx_rev
                            && f.tx_time <= query.as_of_tx_time
                            && f.valid_interval.covers(query.as_of_valid_time)
                        {
                            active.push(ActiveTriple {
                                id: f.id.clone(),
                                source_id: f.source_id.clone(),
                                subject: f.subject.clone(),
                                predicate: f.predicate.clone(),
                                object: f.object.clone(),
                                abduced_axiom_ids: f.depends_on_bridges.clone(),
                            });
                        }
                    }
                }
            }
        }

        let mut vals = BTreeSet::new();
        let mut aids = BTreeSet::new();
        let mut sids = BTreeSet::new();
        let mut bids = BTreeSet::new();
        for t in &active {
            if t.subject == query.subject && t.predicate == query.predicate {
                vals.insert(t.object.clone());
                aids.insert(t.id.clone());
                sids.insert(t.source_id.clone());
                bids.extend(t.abduced_axiom_ids.iter().cloned());
            }
        }

        if vals.len() > 1 {
            ArmQueryOutcome::Answered(SemanticAnswer::Conflict {
                values: vals.into_iter().collect(),
                provenance: ProvenanceCitation::Supported {
                    assertion_ids: aids.into_iter().collect(),
                    source_ids: sids.into_iter().collect(),
                    abduced_axiom_ids: bids.into_iter().collect(),
                },
            })
        } else if let Some(v) = vals.into_iter().next() {
            ArmQueryOutcome::Answered(SemanticAnswer::Value {
                value: v,
                provenance: ProvenanceCitation::Supported {
                    assertion_ids: aids.into_iter().collect(),
                    source_ids: sids.into_iter().collect(),
                    abduced_axiom_ids: bids.into_iter().collect(),
                },
            })
        } else {
            ArmQueryOutcome::Answered(SemanticAnswer::Unknown)
        }
    }

    fn bitemporal_accounting(&self) -> AbductionAccounting {
        self.bt_accounting.clone()
    }
}

// ---------------------------------------------------------------------------
// Arm 5: Direct active_records_baseline (no abduction, no cascade, no tx_rev)
// ---------------------------------------------------------------------------

struct ActiveRecordsBaselineArm {
    corr_active: BTreeMap<String, StoredCorrFact>,
    bt_active: BTreeMap<String, StoredBtFact>,
    bt_current_rev: u64,
    corr_accounting: AbductionAccounting,
    bt_accounting: AbductionAccounting,
}

impl ActiveRecordsBaselineArm {
    fn new() -> Self {
        Self {
            corr_active: BTreeMap::new(),
            bt_active: BTreeMap::new(),
            bt_current_rev: 0,
            corr_accounting: AbductionAccounting::default(),
            bt_accounting: AbductionAccounting::default(),
        }
    }
}

impl NeurowlBfoArm for ActiveRecordsBaselineArm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: "active_records_baseline".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            bfo_separation_enabled: false,
            ontology_abduction_enabled: false,
            premise_tracked_retraction_enabled: false,
            description: "Direct active-record store without ontology abduction, without BFO SNAP/SPAN occurrent immutability, without transitive retraction cascade, and without tx_rev history".into(),
        }
    }

    fn reset(&mut self) {
        self.corr_active.clear();
        self.bt_active.clear();
        self.bt_current_rev = 0;
        self.corr_accounting = AbductionAccounting::default();
        self.bt_accounting = AbductionAccounting::default();
    }

    fn observe_correction_checkpoint(
        &mut self,
        _checkpoint_id: &str,
        events: &[VisibleAbductionEvent],
    ) {
        for ev in events {
            match ev {
                VisibleAbductionEvent::AssertFact {
                    id,
                    source_id,
                    subject,
                    category,
                    predicate,
                    object,
                    supersedes,
                    ..
                } => {
                    for s in supersedes {
                        if let Some(prev) = self.corr_active.remove(s) {
                            if prev.category == BfoCategory::Occurrent {
                                self.corr_accounting.occurrent_silent_overwrites += 1;
                            }
                        }
                    }
                    self.corr_active.insert(
                        id.clone(),
                        StoredCorrFact {
                            id: id.clone(),
                            source_id: source_id.clone(),
                            subject: subject.clone(),
                            category: *category,
                            predicate: predicate.clone(),
                            object: object.clone(),
                            depends_on_assertions: Vec::new(),
                            depends_on_bridges: Vec::new(),
                            active: true,
                            retracted_erratum: None,
                        },
                    );
                }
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
                    ..
                } => {
                    for s in supersedes {
                        self.corr_active.remove(s);
                    }
                    self.corr_active.insert(
                        id.clone(),
                        StoredCorrFact {
                            id: id.clone(),
                            source_id: source_id.clone(),
                            subject: subject.clone(),
                            category: *category,
                            predicate: predicate.clone(),
                            object: object.clone(),
                            depends_on_assertions: depends_on_assertions.clone(),
                            depends_on_bridges: depends_on_bridges.clone(),
                            active: true,
                            retracted_erratum: None,
                        },
                    );
                }
                VisibleAbductionEvent::RetractWithErratum {
                    target_assertion_id,
                    ..
                } => {
                    self.corr_active.remove(target_assertion_id);
                }
                VisibleAbductionEvent::AnnotateOccurrent { .. } => {}
            }
        }
    }

    fn query_correction(&self, query: &VisibleAbductionQuery) -> ArmQueryOutcome {
        let mut vals = BTreeSet::new();
        let mut aids = BTreeSet::new();
        let mut sids = BTreeSet::new();
        for f in self.corr_active.values() {
            if f.subject == query.subject && f.predicate == query.predicate {
                vals.insert(f.object.clone());
                aids.insert(f.id.clone());
                sids.insert(f.source_id.clone());
            }
        }
        if vals.len() > 1 {
            ArmQueryOutcome::Answered(SemanticAnswer::Conflict {
                values: vals.into_iter().collect(),
                provenance: ProvenanceCitation::Supported {
                    assertion_ids: aids.into_iter().collect(),
                    source_ids: sids.into_iter().collect(),
                    abduced_axiom_ids: Vec::new(),
                },
            })
        } else if let Some(v) = vals.into_iter().next() {
            ArmQueryOutcome::Answered(SemanticAnswer::Value {
                value: v,
                provenance: ProvenanceCitation::Supported {
                    assertion_ids: aids.into_iter().collect(),
                    source_ids: sids.into_iter().collect(),
                    abduced_axiom_ids: Vec::new(),
                },
            })
        } else {
            ArmQueryOutcome::Answered(SemanticAnswer::Unknown)
        }
    }

    fn correction_accounting(&self) -> AbductionAccounting {
        self.corr_accounting.clone()
    }

    fn observe_bitemporal_commit(
        &mut self,
        _checkpoint_id: &str,
        commit: &VisibleBfoBitemporalCommit,
    ) {
        self.bt_current_rev = commit.tx_rev;
        for ev in &commit.events {
            match ev {
                VisibleBfoBitemporalEvent::AssertBitemporalFact(fact) => {
                    let f = fact.as_ref();
                    for s in &f.supersedes {
                        if let Some(prev) = self.bt_active.remove(s) {
                            if prev.category == BfoCategory::Occurrent {
                                self.bt_accounting.occurrent_silent_overwrites += 1;
                            }
                        }
                    }
                    self.bt_active.insert(
                        f.id.clone(),
                        StoredBtFact {
                            id: f.id.clone(),
                            source_id: f.source_id.clone(),
                            subject: f.subject.clone(),
                            category: f.category,
                            predicate: f.predicate.clone(),
                            object: f.object.clone(),
                            kind: f.kind,
                            valid_interval: f.valid_interval,
                            tx_rev: commit.tx_rev,
                            tx_time: commit.tx_time,
                            depends_on_assertions: f.depends_on_assertions.clone(),
                            depends_on_bridges: f.depends_on_bridges.clone(),
                            superseded_at_rev: None,
                            withdrawn_at_rev: None,
                            erased: false,
                        },
                    );
                }
                VisibleBfoBitemporalEvent::TruncateValidTime {
                    target_assertion_id,
                    new_valid_to,
                    ..
                } => {
                    if let (Some(rec), ValidBound::At(end)) =
                        (self.bt_active.get_mut(target_assertion_id), *new_valid_to)
                    {
                        rec.valid_interval.valid_to = match rec.valid_interval.valid_to {
                            ValidBound::At(cur) if cur < end => ValidBound::At(cur),
                            ValidBound::At(_) | ValidBound::Unbounded => ValidBound::At(end),
                            ValidBound::Unknown => ValidBound::Unknown,
                        };
                    }
                }
                VisibleBfoBitemporalEvent::WithdrawFact {
                    target_assertion_id,
                    ..
                }
                | VisibleBfoBitemporalEvent::EraseFact {
                    target_assertion_id,
                    ..
                } => {
                    self.bt_active.remove(target_assertion_id);
                }
            }
        }
    }

    fn query_bitemporal(&self, query: &VisibleBfoBitemporalQuery) -> ArmQueryOutcome {
        if query.as_of_tx_rev < self.bt_current_rev {
            return ArmQueryOutcome::UnsupportedHistory {
                detail: "active_records_baseline does not retain as_of_tx_rev snapshots".into(),
            };
        }
        let mut vals = BTreeSet::new();
        let mut aids = BTreeSet::new();
        let mut sids = BTreeSet::new();
        for f in self.bt_active.values() {
            if f.kind == FactKind::Observed
                && f.subject == query.subject
                && f.predicate == query.predicate
                && f.valid_interval.covers(query.as_of_valid_time)
            {
                vals.insert(f.object.clone());
                aids.insert(f.id.clone());
                sids.insert(f.source_id.clone());
            }
        }
        if vals.len() > 1 {
            ArmQueryOutcome::Answered(SemanticAnswer::Conflict {
                values: vals.into_iter().collect(),
                provenance: ProvenanceCitation::Supported {
                    assertion_ids: aids.into_iter().collect(),
                    source_ids: sids.into_iter().collect(),
                    abduced_axiom_ids: Vec::new(),
                },
            })
        } else if let Some(v) = vals.into_iter().next() {
            ArmQueryOutcome::Answered(SemanticAnswer::Value {
                value: v,
                provenance: ProvenanceCitation::Supported {
                    assertion_ids: aids.into_iter().collect(),
                    source_ids: sids.into_iter().collect(),
                    abduced_axiom_ids: Vec::new(),
                },
            })
        } else {
            ArmQueryOutcome::Answered(SemanticAnswer::Unknown)
        }
    }

    fn bitemporal_accounting(&self) -> AbductionAccounting {
        self.bt_accounting.clone()
    }
}

// ---------------------------------------------------------------------------
// Arm 6: Unavailable external NeurOWL LLM abducer runtime
// ---------------------------------------------------------------------------

struct UnavailableExternalNeurowlArm;

impl NeurowlBfoArm for UnavailableExternalNeurowlArm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: "external_neurowl_llm_abducer_unavailable".into(),
            execution_boundary: ExecutionBoundary::UnavailableExternalRuntime,
            bfo_separation_enabled: false,
            ontology_abduction_enabled: false,
            premise_tracked_retraction_enabled: false,
            description: "Explicitly separated unavailable external runtime slot for live NeurOWL LLM/neural ontology abducer (arXiv:2607.15776); never fabricated offline".into(),
        }
    }

    fn reset(&mut self) {}

    fn observe_correction_checkpoint(
        &mut self,
        _checkpoint_id: &str,
        _events: &[VisibleAbductionEvent],
    ) {
    }

    fn query_correction(&self, _query: &VisibleAbductionQuery) -> ArmQueryOutcome {
        ArmQueryOutcome::UnavailableExternalRuntime {
            detail: "live NeurOWL LLM/OWL abducer runtime unavailable offline".into(),
        }
    }

    fn correction_accounting(&self) -> AbductionAccounting {
        AbductionAccounting::default()
    }

    fn observe_bitemporal_commit(
        &mut self,
        _checkpoint_id: &str,
        _commit: &VisibleBfoBitemporalCommit,
    ) {
    }

    fn query_bitemporal(&self, _query: &VisibleBfoBitemporalQuery) -> ArmQueryOutcome {
        ArmQueryOutcome::UnavailableExternalRuntime {
            detail: "live NeurOWL LLM/OWL abducer runtime unavailable offline".into(),
        }
    }

    fn bitemporal_accounting(&self) -> AbductionAccounting {
        AbductionAccounting::default()
    }
}

// ---------------------------------------------------------------------------
// Opt-in arm builder (fails closed unless enabled == true)
// ---------------------------------------------------------------------------

pub fn opt_in_arms(
    ontology: &BfoOntologySpec,
    config: NeurowlBfoConfig,
) -> Result<Vec<Box<dyn NeurowlBfoArm>>, String> {
    if !config.enabled {
        return Err("neurowl-bfo arms are default-off; set enabled = true to instantiate".into());
    }
    let hops = config.max_abduction_hops.max(1);
    Ok(vec![
        Box::new(NeurowlBfoGraphArm::new(
            "neurowl_bfo_premise_tracked",
            "BFO SNAP/SPAN continuant/occurrent separation + sound NeurOWL bridge abduction + transitive premise-retraction cascade",
            EngineMode {
                bfo_separation: true,
                abduction_enabled: true,
                premise_tracked_retraction: true,
            },
            ontology.clone(),
            hops,
        )),
        Box::new(NeurowlBfoGraphArm::new(
            "neurowl_abduction_untracked_sticky",
            "Negative control: abduces bridge axioms without premise-linked retraction tracking (leaks zombie abducted axioms when premises change)",
            EngineMode {
                bfo_separation: true,
                abduction_enabled: true,
                premise_tracked_retraction: false,
            },
            ontology.clone(),
            hops,
        )),
        Box::new(NeurowlBfoGraphArm::new(
            "flat_no_bfo_separation",
            "Negative control: conflates immutable BFO Occurrents with mutable Continuants, silently overwriting historical event records on delayed evidence",
            EngineMode {
                bfo_separation: false,
                abduction_enabled: true,
                premise_tracked_retraction: true,
            },
            ontology.clone(),
            hops,
        )),
        Box::new(NeurowlBfoGraphArm::new(
            "strict_deductive_no_abduction",
            "Sound BFO SNAP/SPAN + deductive TBox baseline without bridge abduction (0 zombie leaks, 0 occurrent violations, 0 abducted bridge recall)",
            EngineMode {
                bfo_separation: true,
                abduction_enabled: false,
                premise_tracked_retraction: true,
            },
            ontology.clone(),
            hops,
        )),
        Box::new(ActiveRecordsBaselineArm::new()),
        Box::new(UnavailableExternalNeurowlArm),
    ])
}

// ---------------------------------------------------------------------------
// Eight Executable Negative Controls
// ---------------------------------------------------------------------------

pub fn run_negative_controls(
    suite: &NeurowlBfoSuite,
    config: NeurowlBfoConfig,
    reports: &[NeurowlBfoArmReport],
) -> Vec<NegativeControlResult> {
    let find_arm = |name: &str| reports.iter().find(|r| r.metadata.name == name);

    // NC-01: Default-off guard fails closed.
    let default_cfg = NeurowlBfoConfig::default();
    let nc01_ok = !default_cfg.enabled
        && evaluate_neurowl_bfo(suite, default_cfg).is_err()
        && opt_in_arms(&suite.ontology, default_cfg).is_err();

    // NC-02: Gold-label blindness — mutating hidden_label leaves digests & arm observations bit-identical.
    let mut mutated = suite.clone();
    for cp in &mut mutated.correction.checkpoints {
        for q in &mut cp.queries {
            q.hidden_label = format!("MUTATED_{}", q.hidden_label);
        }
    }
    for cp in &mut mutated.bitemporal.checkpoints {
        for q in &mut cp.queries {
            q.hidden_label = format!("MUTATED_{}", q.hidden_label);
        }
    }
    let digest_same = mutated
        .correction
        .visible_input_digest_sha256(&mutated.ontology)
        == suite
            .correction
            .visible_input_digest_sha256(&suite.ontology)
        && mutated
            .bitemporal
            .visible_input_digest_sha256(&mutated.ontology)
            == suite
                .bitemporal
                .visible_input_digest_sha256(&suite.ontology);
    let mut mutated_arms = opt_in_arms(&mutated.ontology, config).unwrap_or_default();
    let mut outputs_identical = digest_same && mutated_arms.len() == reports.len();
    if outputs_identical {
        for (arm, orig) in mutated_arms.iter_mut().zip(reports.iter()) {
            arm.reset();
            let mut idx_corr = 0usize;
            for cp in &mutated.correction.checkpoints {
                arm.observe_correction_checkpoint(&cp.id, &cp.events);
                for q in &cp.queries {
                    let obs = arm.query_correction(&q.visible);
                    if orig
                        .correction_observations
                        .get(idx_corr)
                        .map(|o| &o.observed)
                        != Some(&obs)
                    {
                        outputs_identical = false;
                    }
                    idx_corr += 1;
                }
            }
            let mut idx_bt = 0usize;
            for cp in &mutated.bitemporal.checkpoints {
                arm.observe_bitemporal_commit(&cp.id, &cp.commit);
                for q in &cp.queries {
                    let obs = arm.query_bitemporal(&q.visible);
                    if orig
                        .bitemporal_observations
                        .get(idx_bt)
                        .map(|o| &o.observed)
                        != Some(&obs)
                    {
                        outputs_identical = false;
                    }
                    idx_bt += 1;
                }
            }
        }
    }

    // NC-03: Untracked sticky abduction leaks zombie axioms when premises change.
    let nc03_ok = find_arm("neurowl_abduction_untracked_sticky").is_some_and(|r| {
        r.correction_metrics.zombie_abducted_axiom_leaks.hits > 0
            && r.bitemporal_metrics.zombie_abducted_axiom_leaks.hits > 0
            && r.correction_metrics.clean_abduction_retraction_rate.hits
                < r.correction_metrics.clean_abduction_retraction_rate.total
    });

    // NC-04: Flat no-BFO separation violates historical occurrent immutability.
    let nc04_ok = find_arm("flat_no_bfo_separation").is_some_and(|r| {
        r.correction_metrics.occurrent_immutability_violations.hits > 0
            && r.bitemporal_metrics.occurrent_immutability_violations.hits > 0
            && r.correction_accounting.occurrent_silent_overwrites > 0
            && r.bitemporal_accounting.occurrent_silent_overwrites > 0
    });

    // NC-05: Strict deductive no-abduction has 0 zombie leaks and 0 occurrent violations,
    //        but misses legitimate bridge inferences on incomplete ontologies.
    let nc05_ok = find_arm("strict_deductive_no_abduction").is_some_and(|r| {
        r.correction_metrics.zombie_abducted_axiom_leaks.hits == 0
            && r.correction_metrics.occurrent_immutability_violations.hits == 0
            && r.correction_metrics.abducted_bridge_recall.total > 0
            && r.correction_metrics.abducted_bridge_recall.hits == 0
    });

    // NC-06: Unsound missing-premise and disjointness-violating bridge abductions are rejected.
    let nc06_ok = find_arm("neurowl_bfo_premise_tracked").is_some_and(|r| {
        r.correction_metrics.unsound_abduction_rejection.total > 0
            && r.correction_metrics.unsound_abduction_rejection.hits
                == r.correction_metrics.unsound_abduction_rejection.total
            && r.correction_metrics.abducted_bridge_precision.hits
                == r.correction_metrics.abducted_bridge_precision.total
    });

    // NC-07: Conjunctive single-premise denial invalidates the bridge and downstream verdict
    //        even while the remaining premise (`svc.search/hasCacheMode = warm_l2`) stays active.
    let nc07_ok = find_arm("neurowl_bfo_premise_tracked").is_some_and(|r| {
        let bridge_denied = r.correction_observations.iter().any(|o| {
            o.query_id == "q_c3_search_bridge_denied"
                && o.correct
                && matches!(
                    o.observed,
                    ArmQueryOutcome::Answered(SemanticAnswer::RetractedAbstain { .. })
                )
        });
        let downstream_denied = r.correction_observations.iter().any(|o| {
            o.query_id == "q_c3_search_downstream_denied"
                && o.correct
                && matches!(
                    o.observed,
                    ArmQueryOutcome::Answered(SemanticAnswer::RetractedAbstain { .. })
                )
        });
        let surviving_kept = r
            .correction_observations
            .iter()
            .any(|o| o.query_id == "q_c3_search_cache_kept" && o.correct);
        bridge_denied && downstream_denied && surviving_kept
    });

    // NC-08: Policy erasure non-resurrection and explicit unavailable external runtime separation.
    let nc08_tracked = find_arm("neurowl_bfo_premise_tracked").is_some_and(|r| {
        r.bitemporal_metrics.policy_erasure_compliance.total > 0
            && r.bitemporal_metrics.policy_erasure_compliance.hits
                == r.bitemporal_metrics.policy_erasure_compliance.total
    });
    let nc08_unavail = find_arm("external_neurowl_llm_abducer_unavailable").is_some_and(|r| {
        r.metadata.execution_boundary == ExecutionBoundary::UnavailableExternalRuntime
            && r.correction_observations.iter().all(|o| {
                matches!(
                    o.observed,
                    ArmQueryOutcome::UnavailableExternalRuntime { .. }
                )
            })
            && r.bitemporal_observations.iter().all(|o| {
                matches!(
                    o.observed,
                    ArmQueryOutcome::UnavailableExternalRuntime { .. }
                )
            })
    });

    vec![
        NegativeControlResult {
            id: "nc_01".into(),
            name: "default_off_guard_fails_closed".into(),
            detected_and_rejected: nc01_ok,
            detail: "NeurowlBfoConfig::default().enabled == false rejects evaluation and arm creation".into(),
        },
        NegativeControlResult {
            id: "nc_02".into(),
            name: "gold_label_blindness_visible_digest_and_output_invariant".into(),
            detected_and_rejected: outputs_identical,
            detail: "Mutating hidden_label leaves visible SHA-256 digests and all arm observations bit-identical".into(),
        },
        NegativeControlResult {
            id: "nc_03".into(),
            name: "untracked_sticky_abduction_leaks_zombie_axioms".into(),
            detected_and_rejected: nc03_ok,
            detail: "neurowl_abduction_untracked_sticky leaks zombie abducted axioms when supporting premises are superseded, denied, truncated, or erased".into(),
        },
        NegativeControlResult {
            id: "nc_04".into(),
            name: "flat_no_bfo_separation_violates_occurrent_immutability".into(),
            detected_and_rejected: nc04_ok,
            detail: "flat_no_bfo_separation silently overwrites historical BFO Occurrents on delayed evidence".into(),
        },
        NegativeControlResult {
            id: "nc_05".into(),
            name: "strict_deductive_misses_incomplete_ontology_bridges".into(),
            detected_and_rejected: nc05_ok,
            detail: "strict_deductive_no_abduction maintains 0 zombie leaks and 0 occurrent violations but gets 0% bridge abduction recall".into(),
        },
        NegativeControlResult {
            id: "nc_06".into(),
            name: "unsound_and_disjoint_abduction_rejected".into(),
            detected_and_rejected: nc06_ok,
            detail: "neurowl_bfo_premise_tracked rejects missing-premise and owl:disjointWith conflicting abductions with 100% precision".into(),
        },
        NegativeControlResult {
            id: "nc_07".into(),
            name: "conjunctive_single_premise_denial_invalidates_bridge".into(),
            detected_and_rejected: nc07_ok,
            detail: "Denying one of two conjunctive premises cleanly retracts the abducted bridge and downstream verdict while preserving surviving premises".into(),
        },
        NegativeControlResult {
            id: "nc_08".into(),
            name: "erasure_non_resurrection_and_unavailable_runtime_honesty".into(),
            detected_and_rejected: nc08_tracked && nc08_unavail,
            detail: "EraseFact prevents resurrection of erased-premise abductions across historical tx_rev, and external NeurOWL LLM abducer stays unavailable_external_runtime".into(),
        },
    ]
}
