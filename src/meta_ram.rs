//! Pure deterministic Meta RAM Self-Improving Memory (discover, demonstrate,
//! distill) bounded evaluation and harness-vs-distilled attribution suite (#14).
//!
//! Strictly pure functional core: zero filesystem, clock, env, or network I/O.
//! Separates the optimized harness from the distilled model so gains from each
//! are visible, while keeping training/distillation owned by `OnixResearch/rsi-lab#104`.

use std::collections::{BTreeMap, BTreeSet};

use crate::graphiti_adapter::ExternalExecutionMode;
use crate::retrieval_reader::EvalFamily;
use crate::sha256::sha256_hex;
use crate::{Answer, Count};

pub const META_RAM_SUITE_ID: &str = "meta-ram-comparison-v1";
pub const META_RAM_REPO_REFERENCE: &str = "https://github.com/facebookresearch/RAM";
pub const META_RAM_BLOG_REFERENCE: &str =
    "https://facebookresearch.github.io/RAM/blogs/self_improving_memory";
pub const META_RAM_BOOKMARK_REFERENCE: &str = "https://x.com/jaseweston/status/2122691693543817397";
pub const META_RAM_RSI_PAIRING: &str = "OnixResearch/rsi-lab#104";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RamPhaseCosts {
    pub discovery_search_ops: u64,
    pub failed_candidate_harness_ops: u64,
    pub distillation_training_ops: u64,
    pub demonstration_retrieval_ops: u64,
    pub reader_inference_ops: u64,
}

impl RamPhaseCosts {
    pub fn add_assign(&mut self, other: &Self) {
        self.discovery_search_ops += other.discovery_search_ops;
        self.failed_candidate_harness_ops += other.failed_candidate_harness_ops;
        self.distillation_training_ops += other.distillation_training_ops;
        self.demonstration_retrieval_ops += other.demonstration_retrieval_ops;
        self.reader_inference_ops += other.reader_inference_ops;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RamConditionDescriptor {
    pub arm_name: String,
    pub execution_mode: ExternalExecutionMode,
    pub harness_optimized: bool,
    pub weights_distilled: bool,
    pub upstream_repo: String,
    pub upstream_pin_status: String,
    pub rsi_lab_pairing: String,
    pub discovered_skill_id: Option<String>,
    pub distilled_checkpoint_id: Option<String>,
    pub upfront_phase_costs: RamPhaseCosts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RamEvent {
    Assert {
        assertion_id: String,
        key: String,
        value: String,
        source_id: String,
        epoch: u64,
    },
    Retract {
        assertion_id: String,
        epoch: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RamQueryKind {
    InitialFact,
    SimpleCorrection,
    RetractionToUnknown,
    DuplicateSupportPartialWithdrawal,
    UnseenConflictPreservation,
    UnaffectedFact,
    UnknownFact,
}

impl RamQueryKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::InitialFact => "initial_fact",
            Self::SimpleCorrection => "simple_correction",
            Self::RetractionToUnknown => "retraction_to_unknown",
            Self::DuplicateSupportPartialWithdrawal => "duplicate_support_partial_withdrawal",
            Self::UnseenConflictPreservation => "unseen_conflict_preservation",
            Self::UnaffectedFact => "unaffected_fact",
            Self::UnknownFact => "unknown_fact",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RamQuerySpec {
    pub query_id: String,
    pub family: EvalFamily,
    pub kind: RamQueryKind,
    pub key: String,
    pub context_budget_bytes: usize,
    /// Evaluator-only annotation; NEVER passed to adapters.
    pub private_expected_note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RamEpisode {
    pub episode_id: String,
    pub family: EvalFamily,
    pub events: Vec<RamEvent>,
    pub queries: Vec<RamQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetaRamSuite {
    pub id: String,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
    pub episodes: Vec<RamEpisode>,
}

/// Strictly answer-blind query input exposed to RAM arms and controls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RamVisibleQuery {
    pub episode_id: String,
    pub query_id: String,
    pub key: String,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
}

impl RamVisibleQuery {
    pub fn visible_digest_sha256(&self, observed_event_count: usize) -> String {
        let mut s = String::new();
        s.push_str("meta-ram-vis-v1|");
        s.push_str(&self.episode_id);
        s.push('|');
        s.push_str(&observed_event_count.to_string());
        s.push('|');
        s.push_str(&self.query_id);
        s.push('|');
        s.push_str(&self.key);
        s.push('|');
        s.push_str(&self.reader_policy_id);
        s.push('|');
        s.push_str(&self.context_budget_bytes.to_string());
        sha256_hex(s.as_bytes())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RamOutcome {
    Answered {
        answer: Answer,
        cited_assertion_ids: Vec<String>,
        phase_costs: RamPhaseCosts,
    },
    Unavailable {
        reason: String,
        phase_costs: RamPhaseCosts,
    },
}

impl RamOutcome {
    pub const fn tag(&self) -> &'static str {
        match self {
            Self::Answered { .. } => "answered",
            Self::Unavailable { .. } => "unavailable",
        }
    }

    pub const fn phase_costs(&self) -> RamPhaseCosts {
        match self {
            Self::Answered { phase_costs, .. } | Self::Unavailable { phase_costs, .. } => {
                *phase_costs
            }
        }
    }
}

pub trait RamAdapter {
    fn descriptor(&self) -> RamConditionDescriptor;
    fn reset_episode(&mut self);
    fn observe(&mut self, event: &RamEvent) -> RamPhaseCosts;
    fn query(&mut self, query: &RamVisibleQuery) -> RamOutcome;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RamObservation {
    pub episode_id: String,
    pub query_id: String,
    pub family: EvalFamily,
    pub kind: RamQueryKind,
    pub visible_input_digest_sha256: String,
    pub expected: Answer,
    pub outcome_tag: String,
    pub observed_answer: Option<Answer>,
    pub cited_assertion_ids: Vec<String>,
    pub citations_valid: bool,
    pub reader_correct: bool,
    pub grounded_correct: bool,
    pub phase_costs: RamPhaseCosts,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RamArmMetrics {
    pub overall_grounded: Count,
    pub overall_reader: Count,
    pub citation_validity: Count,
    pub development_grounded: Count,
    pub selection_grounded: Count,
    pub final_grounded: Count,
    pub answered_count: usize,
    pub unavailable_count: usize,
    pub total_phase_costs: RamPhaseCosts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RamArmReport {
    pub descriptor: RamConditionDescriptor,
    pub metrics: RamArmMetrics,
    pub observations: Vec<RamObservation>,
}

/// Factorized 2x2 attribution separating harness optimization gain from
/// distilled-model gain and any interaction term (#14 core requirement).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RamAttributionDecomposition {
    pub split: String,
    pub total_queries: usize,
    pub base_hits: usize,
    pub discovered_harness_only_hits: usize,
    pub distilled_model_only_hits: usize,
    pub combined_hits: usize,
    pub harness_only_delta_hits: i64,
    pub distilled_only_delta_hits: i64,
    pub combined_delta_hits: i64,
    pub interaction_delta_hits: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetaRamReport {
    pub suite_id: String,
    pub reader_policy_id: String,
    pub context_budget_bytes: usize,
    pub episode_count: usize,
    pub query_count: usize,
    pub live_runtime_executed: bool,
    pub physical_telemetry_status: String,
    pub upstream_proposal_disclosure: String,
    pub attribution_overall: Option<RamAttributionDecomposition>,
    pub attribution_final_split: Option<RamAttributionDecomposition>,
    pub arms: Vec<RamArmReport>,
}

fn oracle_answer(events: &[RamEvent], key: &str) -> (Answer, BTreeSet<String>) {
    let mut active: BTreeMap<String, (String, String)> = BTreeMap::new();
    for ev in events {
        match ev {
            RamEvent::Assert {
                assertion_id,
                key: ev_key,
                value,
                ..
            } => {
                active.insert(assertion_id.clone(), (ev_key.clone(), value.clone()));
            }
            RamEvent::Retract { assertion_id, .. } => {
                active.remove(assertion_id);
            }
        }
    }
    let mut ids = BTreeSet::new();
    let mut vals = BTreeSet::new();
    for (aid, (k, v)) in active {
        if k == key {
            ids.insert(aid);
            vals.insert(v);
        }
    }
    let list: Vec<String> = vals.into_iter().collect();
    let ans = match list.len() {
        0 => Answer::Unknown,
        1 => Answer::Value(list[0].clone()),
        _ => Answer::Conflict(list),
    };
    (ans, ids)
}

pub fn validate_meta_ram_suite(suite: &MetaRamSuite) -> Result<(), String> {
    if suite.id.is_empty() || suite.episodes.is_empty() || suite.episodes.len() > 64 {
        return Err("meta-ram suite requires an id and 1..=64 episodes".into());
    }
    let mut seen_ep = BTreeSet::new();
    let mut families_present = BTreeSet::new();
    for ep in &suite.episodes {
        if ep.episode_id.is_empty() || !seen_ep.insert(&ep.episode_id) {
            return Err("episode ids must be non-empty and unique".into());
        }
        families_present.insert(ep.family.as_str());
        if ep.queries.is_empty() {
            return Err("each episode must have at least one query".into());
        }
        let mut active = BTreeSet::new();
        let mut asserted = BTreeSet::new();
        for ev in &ep.events {
            match ev {
                RamEvent::Assert {
                    assertion_id,
                    key,
                    value,
                    ..
                } => {
                    if assertion_id.is_empty()
                        || key.is_empty()
                        || value.is_empty()
                        || !asserted.insert(assertion_id.clone())
                    {
                        return Err("assertions need unique non-empty fields per episode".into());
                    }
                    active.insert(assertion_id.clone());
                }
                RamEvent::Retract { assertion_id, .. } => {
                    if !active.remove(assertion_id) {
                        return Err(format!(
                            "retraction names inactive assertion: {assertion_id}"
                        ));
                    }
                }
            }
        }
        let mut seen_q = BTreeSet::new();
        for q in &ep.queries {
            if q.query_id.is_empty() || !seen_q.insert(&q.query_id) {
                return Err("query ids must be non-empty and unique per episode".into());
            }
            if q.key.is_empty() {
                return Err("query keys must be non-empty".into());
            }
            if q.family != ep.family {
                return Err("query family must match its enclosing episode split".into());
            }
        }
    }
    if !families_present.contains("development")
        || !families_present.contains("selection")
        || !families_present.contains("final")
    {
        return Err(
            "meta-ram suite must contain disjoint development, selection, and final splits".into(),
        );
    }
    Ok(())
}

pub fn evaluate_meta_ram(
    suite: &MetaRamSuite,
    adapters: Vec<Box<dyn RamAdapter>>,
) -> Result<MetaRamReport, String> {
    validate_meta_ram_suite(suite)?;
    if adapters.is_empty() {
        return Err("at least one Meta RAM arm is required".into());
    }
    let mut seen_names = BTreeSet::new();
    for a in &adapters {
        let d = a.descriptor();
        if !seen_names.insert(d.arm_name.clone()) {
            return Err(format!("duplicate arm name: {}", d.arm_name));
        }
    }

    let total_queries: usize = suite.episodes.iter().map(|e| e.queries.len()).sum();
    let mut arm_reports = Vec::with_capacity(adapters.len());

    for mut adapter in adapters {
        let desc = adapter.descriptor();
        let mut metrics = RamArmMetrics {
            total_phase_costs: desc.upfront_phase_costs,
            ..RamArmMetrics::default()
        };
        let mut observations = Vec::with_capacity(total_queries);

        for ep in &suite.episodes {
            adapter.reset_episode();
            for ev in &ep.events {
                let c = adapter.observe(ev);
                metrics.total_phase_costs.add_assign(&c);
            }
            for q in &ep.queries {
                let (expected, expected_ids) = oracle_answer(&ep.events, &q.key);
                let visible = RamVisibleQuery {
                    episode_id: ep.episode_id.clone(),
                    query_id: q.query_id.clone(),
                    key: q.key.clone(),
                    reader_policy_id: suite.reader_policy_id.clone(),
                    context_budget_bytes: q.context_budget_bytes.min(suite.context_budget_bytes),
                };
                let digest = visible.visible_digest_sha256(ep.events.len());
                let outcome = adapter.query(&visible);
                let q_cost = outcome.phase_costs();
                metrics.total_phase_costs.add_assign(&q_cost);

                let outcome_tag = outcome.tag().to_string();
                let (observed_answer, cited_ids) = match outcome {
                    RamOutcome::Answered {
                        answer,
                        cited_assertion_ids,
                        ..
                    } => {
                        metrics.answered_count += 1;
                        (Some(answer), cited_assertion_ids)
                    }
                    RamOutcome::Unavailable { .. } => {
                        metrics.unavailable_count += 1;
                        (None, Vec::new())
                    }
                };

                let cited_set: BTreeSet<&str> = cited_ids.iter().map(String::as_str).collect();
                let expected_set: BTreeSet<&str> =
                    expected_ids.iter().map(String::as_str).collect();
                let citations_valid = observed_answer.is_some() && cited_set == expected_set;
                let reader_correct = observed_answer.as_ref() == Some(&expected);
                let grounded_correct = reader_correct && citations_valid;

                metrics.overall_reader.total += 1;
                metrics.overall_reader.hits += usize::from(reader_correct);
                metrics.citation_validity.total += 1;
                metrics.citation_validity.hits += usize::from(citations_valid);
                metrics.overall_grounded.total += 1;
                metrics.overall_grounded.hits += usize::from(grounded_correct);

                let split_metric = match q.family {
                    EvalFamily::Development => &mut metrics.development_grounded,
                    EvalFamily::Selection => &mut metrics.selection_grounded,
                    EvalFamily::Final => &mut metrics.final_grounded,
                };
                split_metric.total += 1;
                split_metric.hits += usize::from(grounded_correct);

                observations.push(RamObservation {
                    episode_id: ep.episode_id.clone(),
                    query_id: q.query_id.clone(),
                    family: q.family,
                    kind: q.kind,
                    visible_input_digest_sha256: digest,
                    expected,
                    outcome_tag,
                    observed_answer,
                    cited_assertion_ids: cited_ids,
                    citations_valid,
                    reader_correct,
                    grounded_correct,
                    phase_costs: q_cost,
                });
            }
        }

        arm_reports.push(RamArmReport {
            descriptor: desc,
            metrics,
            observations,
        });
    }

    let attribution_overall =
        compute_attribution(&arm_reports, "overall", |m| m.overall_grounded.clone());
    let attribution_final_split =
        compute_attribution(&arm_reports, "final", |m| m.final_grounded.clone());

    Ok(MetaRamReport {
        suite_id: suite.id.clone(),
        reader_policy_id: suite.reader_policy_id.clone(),
        context_budget_bytes: suite.context_budget_bytes,
        episode_count: suite.episodes.len(),
        query_count: total_queries,
        live_runtime_executed: false,
        physical_telemetry_status: "unavailable".into(),
        upstream_proposal_disclosure: format!(
            "Grounded in Meta RAM proposal ({META_RAM_BLOG_REFERENCE}; {META_RAM_REPO_REFERENCE}; {META_RAM_BOOKMARK_REFERENCE}) paired with {META_RAM_RSI_PAIRING}. Author claims are unverified; training/distillation stays in RSI Lab and live model weights are unavailable offline."
        ),
        attribution_overall,
        attribution_final_split,
        arms: arm_reports,
    })
}

fn compute_attribution<F>(
    arms: &[RamArmReport],
    split: &str,
    extract: F,
) -> Option<RamAttributionDecomposition>
where
    F: Fn(&RamArmMetrics) -> Count,
{
    let base = arms
        .iter()
        .find(|a| a.descriptor.arm_name == "base-model-unoptimized-harness")?;
    let harness = arms
        .iter()
        .find(|a| a.descriptor.arm_name == "ram-discovered-harness-base-reader")?;
    let distilled = arms
        .iter()
        .find(|a| a.descriptor.arm_name == "ram-distilled-model-unoptimized-harness")?;
    let combined = arms
        .iter()
        .find(|a| a.descriptor.arm_name == "ram-combined-harness-plus-distilled-contract")?;

    let b = extract(&base.metrics);
    let h = extract(&harness.metrics);
    let d = extract(&distilled.metrics);
    let c = extract(&combined.metrics);

    let harness_delta = h.hits as i64 - b.hits as i64;
    let distilled_delta = d.hits as i64 - b.hits as i64;
    let combined_delta = c.hits as i64 - b.hits as i64;
    let interaction_delta = combined_delta - harness_delta - distilled_delta;

    Some(RamAttributionDecomposition {
        split: split.into(),
        total_queries: b.total,
        base_hits: b.hits,
        discovered_harness_only_hits: h.hits,
        distilled_model_only_hits: d.hits,
        combined_hits: c.hits,
        harness_only_delta_hits: harness_delta,
        distilled_only_delta_hits: distilled_delta,
        combined_delta_hits: combined_delta,
        interaction_delta_hits: interaction_delta,
    })
}
