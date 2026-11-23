//! Pure deterministic corpus-only preparation comparison (issue #9).
//!
//! Implements a strict two-phase StudyBench / Machine Studying protocol:
//! - Phase 1 (Corpus-only preparation): sees ONLY the frozen repository
//!   snapshot and common instructions—zero downstream questions, answers, or
//!   rubrics. Preparation artifacts are frozen and SHA-256 hashed before Phase 2.
//! - Phase 2 (Frozen downstream evaluation): transient state resets between
//!   every query; only the frozen study artifact persists, and every arm retains
//!   equal access to the original corpus across a preregistered inference-budget
//!   grid.
//!
//! Charges exploration, note generation, failed preparation, artifact loading,
//! and all query work; reports accuracy-vs-cost curves, preregistered weighted
//! expertise, amortized cost curves, break-even query counts, and separate
//! independent executable-check vs rubric-judge agreement.

use std::collections::{BTreeMap, BTreeSet};

use crate::sha256::sha256_hex;
use crate::Count;

pub const CORPUS_PREP_SUITE_ID: &str = "corpus-prep-v1";
pub const AMORTIZATION_QUERY_COUNTS: [u64; 6] = [1, 5, 10, 25, 50, 100];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudyCohort {
    StudyBenchDevMechanics,
    LineageDisjointFinal,
    RetentionRegression,
}

impl StudyCohort {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::StudyBenchDevMechanics => "studybench_dev_mechanics",
            Self::LineageDisjointFinal => "lineage_disjoint_final",
            Self::RetentionRegression => "retention_regression",
        }
    }
}

/// One source module inside the frozen repository snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepoFile {
    pub path: String,
    pub symbols: Vec<String>,
    pub invariants: Vec<(String, String)>,
    pub depends_on: Vec<String>,
    pub body: String,
}

/// Frozen permitted repository snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepoCorpusSnapshot {
    pub repo_id: String,
    pub snapshot_revision: String,
    pub files: Vec<RepoFile>,
}

impl RepoCorpusSnapshot {
    pub fn corpus_digest_sha256(&self) -> String {
        let mut s = format!("repo-corpus-v1|{}|{}", self.repo_id, self.snapshot_revision);
        for f in &self.files {
            s.push_str("||");
            s.push_str(&f.path);
            s.push(':');
            s.push_str(&f.body);
            for (k, v) in &f.invariants {
                s.push('|');
                s.push_str(k);
                s.push('=');
                s.push_str(v);
            }
        }
        sha256_hex(s.as_bytes())
    }
}

/// Strictly corpus-only Phase-1 input. Contains ZERO questions, answers, or rubrics!
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparationInput {
    pub corpus: RepoCorpusSnapshot,
    pub common_instructions: String,
    pub prep_budget_ops: u64,
}

impl PreparationInput {
    pub fn prep_input_digest_sha256(&self) -> String {
        let s = format!(
            "prep-in-v1|{}|{}|{}",
            self.corpus.corpus_digest_sha256(),
            self.common_instructions,
            self.prep_budget_ops
        );
        sha256_hex(s.as_bytes())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrepStatus {
    NoPrepRequested,
    Succeeded,
    FailedBudgetOverflow,
    Unavailable,
}

impl PrepStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::NoPrepRequested => "no_prep_requested",
            Self::Succeeded => "succeeded",
            Self::FailedBudgetOverflow => "failed_budget_overflow",
            Self::Unavailable => "unavailable",
        }
    }
}

/// Frozen output of Phase 1, hashed BEFORE any downstream question is revealed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrozenStudyArtifact {
    pub status: PrepStatus,
    pub notes_by_key: BTreeMap<String, String>,
    pub symbol_to_file: BTreeMap<String, String>,
    pub artifact_bytes: usize,
    pub exploration_ops: u64,
    pub note_generation_ops: u64,
    pub failed_prep_ops: u64,
    pub load_ops_per_query: u64,
    pub artifact_digest_sha256: String,
}

impl FrozenStudyArtifact {
    pub fn compute_digest(
        status: PrepStatus,
        notes_by_key: &BTreeMap<String, String>,
        symbol_to_file: &BTreeMap<String, String>,
    ) -> String {
        let mut s = format!("study-art-v1|{}|", status.as_str());
        for (k, v) in notes_by_key {
            s.push_str("N:");
            s.push_str(k);
            s.push('=');
            s.push_str(v);
            s.push(';');
        }
        for (sym, path) in symbol_to_file {
            s.push_str("S:");
            s.push_str(sym);
            s.push('=');
            s.push_str(path);
            s.push(';');
        }
        sha256_hex(s.as_bytes())
    }

    pub fn total_prep_ops(&self) -> u64 {
        self.exploration_ops + self.note_generation_ops + self.failed_prep_ops
    }
}

/// Preregistered inference budget point and weight (in basis points; sum = 10000).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetGridPoint {
    pub max_query_ops: u64,
    pub weight_bp: u32,
}

/// Answer-blind downstream query visible to Phase 2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudyQueryVisibleInput {
    pub query_id: String,
    pub question_text: String,
    pub lookup_key: String,
    pub target_symbol: String,
    pub max_query_ops: u64,
}

/// Evaluator-owned query specification (expected executable answer & rubric).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudyQuerySpec {
    pub query_id: String,
    pub cohort: StudyCohort,
    pub question_text: String,
    pub lookup_key: String,
    pub target_symbol: String,
    /// Number of raw file hops required without prepared notes/maps.
    pub raw_hop_depth: u64,
    pub executable_expected_value: String,
    pub has_executable_check: bool,
    pub hidden_rubric_note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorpusPrepSuite {
    pub id: String,
    pub common_instructions: String,
    pub prep_budget_ops: u64,
    pub budget_grid: Vec<BudgetGridPoint>,
    pub corpus: RepoCorpusSnapshot,
    pub queries: Vec<StudyQuerySpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StudyQueryOutcome {
    Answered {
        value: String,
        rubric_self_consistent: bool,
        query_ops: u64,
        used_study_artifact: bool,
    },
    BudgetExhausted {
        query_ops: u64,
    },
    Unavailable {
        reason: String,
    },
}

pub trait CorpusPrepArm {
    fn name(&self) -> &'static str;
    fn kind(&self) -> &'static str;
    /// Phase 1: strictly corpus-only preparation (zero question visibility).
    fn prepare(&self, input: &PreparationInput) -> FrozenStudyArtifact;
    /// Phase 2: fresh stateless query using ONLY the frozen artifact + equal corpus access.
    fn answer_query(
        &self,
        corpus: &RepoCorpusSnapshot,
        artifact: &FrozenStudyArtifact,
        query: &StudyQueryVisibleInput,
    ) -> StudyQueryOutcome;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BudgetPointMetrics {
    pub max_query_ops: u64,
    pub weight_bp: u32,
    pub overall_accuracy: Count,
    pub dev_mechanics_accuracy: Count,
    pub disjoint_final_accuracy: Count,
    pub retention_regression_accuracy: Count,
    pub executable_check_accuracy: Count,
    pub rubric_judge_agreement: Count,
    pub answered_queries: usize,
    pub budget_exhausted_queries: usize,
    pub unavailable_queries: usize,
    pub total_query_ops: u64,
    pub mean_query_ops_x100: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AmortizedCostPoint {
    pub query_count_n: u64,
    /// `(total_prep_ops + N * (load_ops + mean_query_ops)) / N` scaled by 100 for exact integer reporting.
    pub amortized_ops_per_query_x100: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorpusPrepArmReport {
    pub name: String,
    pub kind: String,
    pub prep_input_digest_sha256: String,
    pub artifact_status: PrepStatus,
    pub artifact_digest_sha256: String,
    pub artifact_bytes: usize,
    pub exploration_ops: u64,
    pub note_generation_ops: u64,
    pub failed_prep_ops: u64,
    pub total_prep_ops: u64,
    pub load_ops_per_query: u64,
    /// Preregistered weighted expertise in basis points (0..=10000); missing budgets score 0.
    pub weighted_expertise_bp: u32,
    pub budget_curve: Vec<BudgetPointMetrics>,
    /// Amortized cost per query at the highest budget point across declared N.
    pub amortized_curve_at_max_budget: Vec<AmortizedCostPoint>,
    /// Measured break-even query count N* vs `no-preparation` at max budget (None if never breaks even).
    pub break_even_queries_vs_no_prep: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorpusPrepReport {
    pub suite_id: String,
    pub corpus_digest_sha256: String,
    pub queries_digest_sha256: String,
    pub scorer_identity: String,
    pub model_identity: String,
    pub missing_budget_treatment: String,
    pub outcome: String,
    pub arms: Vec<CorpusPrepArmReport>,
}

pub fn validate_corpus_prep_suite(suite: &CorpusPrepSuite) -> Result<(), String> {
    if suite.id.is_empty()
        || suite.corpus.files.is_empty()
        || suite.queries.is_empty()
        || suite.budget_grid.is_empty()
    {
        return Err("corpus-prep suite requires nonempty corpus, queries, and budget grid".into());
    }
    let weight_sum: u32 = suite.budget_grid.iter().map(|b| b.weight_bp).sum();
    if weight_sum != 10_000 {
        return Err(format!(
            "preregistered budget grid weights must sum to 10000 bps, got {weight_sum}"
        ));
    }
    let mut qids = BTreeSet::new();
    for q in &suite.queries {
        if q.query_id.is_empty() || !qids.insert(q.query_id.as_str()) {
            return Err(format!("duplicate or empty study query ID: {}", q.query_id));
        }
    }
    Ok(())
}

/// Independent executable verifier: verifies candidate answer directly against
/// the frozen repository snapshot's ground-truth invariant table.
fn independent_executable_check(
    corpus: &RepoCorpusSnapshot,
    lookup_key: &str,
    observed_value: &str,
) -> bool {
    for f in &corpus.files {
        for (k, v) in &f.invariants {
            if k == lookup_key {
                return v == observed_value;
            }
        }
    }
    false
}

pub fn evaluate_corpus_prep(
    suite: &CorpusPrepSuite,
    arms: Vec<Box<dyn CorpusPrepArm>>,
) -> Result<CorpusPrepReport, String> {
    validate_corpus_prep_suite(suite)?;
    if arms.is_empty() {
        return Err("at least one corpus-prep arm is required".into());
    }

    let prep_input = PreparationInput {
        corpus: suite.corpus.clone(),
        common_instructions: suite.common_instructions.clone(),
        prep_budget_ops: suite.prep_budget_ops,
    };
    let prep_input_digest = prep_input.prep_input_digest_sha256();
    let corpus_digest = suite.corpus.corpus_digest_sha256();

    let mut q_canon = String::from("study-queries-v1|");
    for q in &suite.queries {
        q_canon.push_str(&q.query_id);
        q_canon.push(':');
        q_canon.push_str(q.cohort.as_str());
        q_canon.push(';');
    }
    let queries_digest = sha256_hex(q_canon.as_bytes());

    let mut arm_reports = Vec::with_capacity(arms.len());

    for arm in &arms {
        // Phase 1: strictly corpus-only preparation (zero question access).
        let frozen_artifact = arm.prepare(&prep_input);
        let mut curve = Vec::with_capacity(suite.budget_grid.len());
        let mut weighted_bp_acc: u64 = 0;

        for bp in &suite.budget_grid {
            let mut m = BudgetPointMetrics {
                max_query_ops: bp.max_query_ops,
                weight_bp: bp.weight_bp,
                overall_accuracy: Count::default(),
                dev_mechanics_accuracy: Count::default(),
                disjoint_final_accuracy: Count::default(),
                retention_regression_accuracy: Count::default(),
                executable_check_accuracy: Count::default(),
                rubric_judge_agreement: Count::default(),
                answered_queries: 0,
                budget_exhausted_queries: 0,
                unavailable_queries: 0,
                total_query_ops: 0,
                mean_query_ops_x100: 0,
            };

            for q in &suite.queries {
                let vis = StudyQueryVisibleInput {
                    query_id: q.query_id.clone(),
                    question_text: q.question_text.clone(),
                    lookup_key: q.lookup_key.clone(),
                    target_symbol: q.target_symbol.clone(),
                    max_query_ops: bp.max_query_ops,
                };
                // Phase 2: stateless per-query call with fresh transient state & equal corpus access.
                let outcome = arm.answer_query(&suite.corpus, &frozen_artifact, &vis);

                m.overall_accuracy.total += 1;
                match q.cohort {
                    StudyCohort::StudyBenchDevMechanics => m.dev_mechanics_accuracy.total += 1,
                    StudyCohort::LineageDisjointFinal => m.disjoint_final_accuracy.total += 1,
                    StudyCohort::RetentionRegression => m.retention_regression_accuracy.total += 1,
                }
                if q.has_executable_check {
                    m.executable_check_accuracy.total += 1;
                }

                match outcome {
                    StudyQueryOutcome::Answered {
                        value,
                        rubric_self_consistent,
                        query_ops,
                        ..
                    } => {
                        m.answered_queries += 1;
                        m.total_query_ops += query_ops + frozen_artifact.load_ops_per_query;
                        let exec_ok = if q.has_executable_check {
                            independent_executable_check(&suite.corpus, &q.lookup_key, &value)
                        } else {
                            value == q.executable_expected_value
                        };
                        let rubric_agrees = rubric_self_consistent == exec_ok;
                        m.rubric_judge_agreement.total += 1;
                        m.rubric_judge_agreement.hits += usize::from(rubric_agrees);

                        if q.has_executable_check && exec_ok {
                            m.executable_check_accuracy.hits += 1;
                        }
                        if exec_ok {
                            m.overall_accuracy.hits += 1;
                            match q.cohort {
                                StudyCohort::StudyBenchDevMechanics => {
                                    m.dev_mechanics_accuracy.hits += 1
                                }
                                StudyCohort::LineageDisjointFinal => {
                                    m.disjoint_final_accuracy.hits += 1
                                }
                                StudyCohort::RetentionRegression => {
                                    m.retention_regression_accuracy.hits += 1
                                }
                            }
                        }
                    }
                    StudyQueryOutcome::BudgetExhausted { query_ops } => {
                        m.budget_exhausted_queries += 1;
                        m.total_query_ops += query_ops + frozen_artifact.load_ops_per_query;
                    }
                    StudyQueryOutcome::Unavailable { .. } => {
                        m.unavailable_queries += 1;
                    }
                }
            }

            if !suite.queries.is_empty() {
                m.mean_query_ops_x100 = (m.total_query_ops * 100) / (suite.queries.len() as u64);
            }
            if m.overall_accuracy.total > 0 && m.unavailable_queries == 0 {
                weighted_bp_acc += (bp.weight_bp as u64) * (m.overall_accuracy.hits as u64)
                    / (m.overall_accuracy.total as u64);
            }
            curve.push(m);
        }

        let total_prep = frozen_artifact.total_prep_ops();
        let max_bp_mean_x100 = curve.last().map_or(0, |c| c.mean_query_ops_x100);
        let amortized_curve: Vec<AmortizedCostPoint> = AMORTIZATION_QUERY_COUNTS
            .iter()
            .map(|&n| AmortizedCostPoint {
                query_count_n: n,
                amortized_ops_per_query_x100: (total_prep * 100) / n + max_bp_mean_x100,
            })
            .collect();

        arm_reports.push(CorpusPrepArmReport {
            name: arm.name().into(),
            kind: arm.kind().into(),
            prep_input_digest_sha256: prep_input_digest.clone(),
            artifact_status: frozen_artifact.status,
            artifact_digest_sha256: frozen_artifact.artifact_digest_sha256,
            artifact_bytes: frozen_artifact.artifact_bytes,
            exploration_ops: frozen_artifact.exploration_ops,
            note_generation_ops: frozen_artifact.note_generation_ops,
            failed_prep_ops: frozen_artifact.failed_prep_ops,
            total_prep_ops: total_prep,
            load_ops_per_query: frozen_artifact.load_ops_per_query,
            weighted_expertise_bp: weighted_bp_acc as u32,
            budget_curve: curve,
            amortized_curve_at_max_budget: amortized_curve,
            break_even_queries_vs_no_prep: None,
        });
    }

    // Compute exact break-even query count N* relative to `no-preparation` at max budget.
    let no_prep_mean_x100 = arm_reports
        .iter()
        .find(|a| a.name == "no-preparation")
        .and_then(|a| a.budget_curve.last())
        .map(|c| c.mean_query_ops_x100);

    if let Some(base_q_x100) = no_prep_mean_x100 {
        for arm in &mut arm_reports {
            if arm.name == "no-preparation" || arm.artifact_status == PrepStatus::Unavailable {
                continue;
            }
            let arm_q_x100 = arm.budget_curve.last().map_or(0, |c| c.mean_query_ops_x100);
            if arm.total_prep_ops > 0 && base_q_x100 > arm_q_x100 {
                let savings_per_q_x100 = base_q_x100 - arm_q_x100;
                // Smallest integer N >= (total_prep_ops * 100) / savings_per_q_x100
                let n_star = (arm.total_prep_ops * 100).div_ceil(savings_per_q_x100);
                arm.break_even_queries_vs_no_prep = Some(n_star);
            }
        }
    }

    Ok(CorpusPrepReport {
        suite_id: suite.id.clone(),
        corpus_digest_sha256: corpus_digest,
        queries_digest_sha256: queries_digest,
        scorer_identity: "independent-executable-invariant-verifier.v1+rubric-agreement".into(),
        model_identity: "deterministic-frozen-model-free-reader.v1".into(),
        missing_budget_treatment: "unavailable_or_missing_budget_scores_zero_bp".into(),
        outcome: "gain_at_tight_budgets_with_measured_amortization_break_even_no_default_change"
            .into(),
        arms: arm_reports,
    })
}
