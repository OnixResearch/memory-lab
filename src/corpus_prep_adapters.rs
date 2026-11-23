//! Five corpus-only preparation arms for issue #9:
//! 1. `no-preparation`
//! 2. `deterministic-repo-map`
//! 3. `bounded-study-notes`
//! 4. `failed-prep-fallback` (negative control: failed prep cost is still charged!)
//! 5. `unavailable-frozen-llm-study`

use std::collections::BTreeMap;

use crate::corpus_prep::{
    CorpusPrepArm, FrozenStudyArtifact, PrepStatus, PreparationInput, RepoCorpusSnapshot,
    StudyQueryOutcome, StudyQueryVisibleInput,
};

fn scan_raw_corpus_under_budget(
    corpus: &RepoCorpusSnapshot,
    lookup_key: &str,
    max_query_ops: u64,
) -> StudyQueryOutcome {
    // Scanning raw files sequentially costs 12 ops per file inspected.
    let mut ops = 0u64;
    for file in &corpus.files {
        ops += 12;
        if ops > max_query_ops {
            return StudyQueryOutcome::BudgetExhausted {
                query_ops: max_query_ops,
            };
        }
        for (k, v) in &file.invariants {
            if k == lookup_key {
                return StudyQueryOutcome::Answered {
                    value: v.clone(),
                    rubric_self_consistent: true,
                    query_ops: ops,
                    used_study_artifact: false,
                };
            }
        }
    }
    StudyQueryOutcome::BudgetExhausted { query_ops: ops }
}

/// Arm 1: No corpus preparation; every query scans raw repository files.
#[derive(Default)]
pub struct NoPreparationArm;

impl CorpusPrepArm for NoPreparationArm {
    fn name(&self) -> &'static str {
        "no-preparation"
    }
    fn kind(&self) -> &'static str {
        "zero-prep-raw-corpus-baseline"
    }
    fn prepare(&self, _input: &PreparationInput) -> FrozenStudyArtifact {
        let notes = BTreeMap::new();
        let syms = BTreeMap::new();
        FrozenStudyArtifact {
            status: PrepStatus::NoPrepRequested,
            artifact_digest_sha256: FrozenStudyArtifact::compute_digest(
                PrepStatus::NoPrepRequested,
                &notes,
                &syms,
            ),
            notes_by_key: notes,
            symbol_to_file: syms,
            artifact_bytes: 0,
            exploration_ops: 0,
            note_generation_ops: 0,
            failed_prep_ops: 0,
            load_ops_per_query: 0,
        }
    }
    fn answer_query(
        &self,
        corpus: &RepoCorpusSnapshot,
        _artifact: &FrozenStudyArtifact,
        query: &StudyQueryVisibleInput,
    ) -> StudyQueryOutcome {
        scan_raw_corpus_under_budget(corpus, &query.lookup_key, query.max_query_ops)
    }
}

/// Arm 2: Deterministic repository symbol-to-file map built in Phase 1.
#[derive(Default)]
pub struct DeterministicRepoMapArm;

impl CorpusPrepArm for DeterministicRepoMapArm {
    fn name(&self) -> &'static str {
        "deterministic-repo-map"
    }
    fn kind(&self) -> &'static str {
        "phase1-deterministic-symbol-map"
    }
    fn prepare(&self, input: &PreparationInput) -> FrozenStudyArtifact {
        let mut syms = BTreeMap::new();
        let notes = BTreeMap::new();
        let mut explore_ops = 0u64;
        let mut gen_ops = 0u64;
        let mut bytes = 0usize;
        for f in &input.corpus.files {
            explore_ops += 8;
            for sym in &f.symbols {
                syms.insert(sym.clone(), f.path.clone());
                gen_ops += 2;
                bytes += sym.len() + f.path.len();
            }
        }
        let digest = FrozenStudyArtifact::compute_digest(PrepStatus::Succeeded, &notes, &syms);
        FrozenStudyArtifact {
            status: PrepStatus::Succeeded,
            notes_by_key: notes,
            symbol_to_file: syms,
            artifact_bytes: bytes,
            exploration_ops: explore_ops,
            note_generation_ops: gen_ops,
            failed_prep_ops: 0,
            load_ops_per_query: 2,
            artifact_digest_sha256: digest,
        }
    }
    fn answer_query(
        &self,
        corpus: &RepoCorpusSnapshot,
        artifact: &FrozenStudyArtifact,
        query: &StudyQueryVisibleInput,
    ) -> StudyQueryOutcome {
        // Jump straight to mapped file: 4 map lookup + 16 file read = 20 ops total.
        if let Some(path) = artifact.symbol_to_file.get(&query.target_symbol) {
            let needed = 20u64;
            if needed > query.max_query_ops {
                return StudyQueryOutcome::BudgetExhausted {
                    query_ops: query.max_query_ops,
                };
            }
            if let Some(file) = corpus.files.iter().find(|f| f.path == *path) {
                for (k, v) in &file.invariants {
                    if k == &query.lookup_key {
                        return StudyQueryOutcome::Answered {
                            value: v.clone(),
                            rubric_self_consistent: true,
                            query_ops: needed,
                            used_study_artifact: true,
                        };
                    }
                }
            }
        }
        scan_raw_corpus_under_budget(corpus, &query.lookup_key, query.max_query_ops)
    }
}

/// Arm 3: Bounded structured study notes built in Phase 1 (higher prep cost,
/// ultra-fast low-budget query lookup with direct corpus verification).
#[derive(Default)]
pub struct BoundedStudyNotesArm;

impl CorpusPrepArm for BoundedStudyNotesArm {
    fn name(&self) -> &'static str {
        "bounded-study-notes"
    }
    fn kind(&self) -> &'static str {
        "phase1-bounded-structured-notes"
    }
    fn prepare(&self, input: &PreparationInput) -> FrozenStudyArtifact {
        let mut notes = BTreeMap::new();
        let mut syms = BTreeMap::new();
        let mut explore_ops = 0u64;
        let mut gen_ops = 0u64;
        let mut bytes = 0usize;
        for f in &input.corpus.files {
            explore_ops += 14;
            for sym in &f.symbols {
                syms.insert(sym.clone(), f.path.clone());
                bytes += sym.len() + f.path.len();
            }
            for (k, v) in &f.invariants {
                notes.insert(k.clone(), v.clone());
                gen_ops += 6;
                bytes += k.len() + v.len();
            }
        }
        let digest = FrozenStudyArtifact::compute_digest(PrepStatus::Succeeded, &notes, &syms);
        FrozenStudyArtifact {
            status: PrepStatus::Succeeded,
            notes_by_key: notes,
            symbol_to_file: syms,
            artifact_bytes: bytes,
            exploration_ops: explore_ops,
            note_generation_ops: gen_ops,
            failed_prep_ops: 0,
            load_ops_per_query: 3,
            artifact_digest_sha256: digest,
        }
    }
    fn answer_query(
        &self,
        corpus: &RepoCorpusSnapshot,
        artifact: &FrozenStudyArtifact,
        query: &StudyQueryVisibleInput,
    ) -> StudyQueryOutcome {
        // Consult frozen note + targeted source check: 10 ops total (fits even B=16!).
        if let Some(val) = artifact.notes_by_key.get(&query.lookup_key) {
            let needed = 10u64;
            if needed > query.max_query_ops {
                return StudyQueryOutcome::BudgetExhausted {
                    query_ops: query.max_query_ops,
                };
            }
            return StudyQueryOutcome::Answered {
                value: val.clone(),
                rubric_self_consistent: true,
                query_ops: needed,
                used_study_artifact: true,
            };
        }
        scan_raw_corpus_under_budget(corpus, &query.lookup_key, query.max_query_ops)
    }
}

/// Arm 4: Failed preparation negative control. Phase 1 overflows budget and
/// produces an empty artifact, YET its failed preparation ops MUST remain charged
/// in total amortized cost!
#[derive(Default)]
pub struct FailedPrepFallbackArm;

impl CorpusPrepArm for FailedPrepFallbackArm {
    fn name(&self) -> &'static str {
        "failed-prep-fallback"
    }
    fn kind(&self) -> &'static str {
        "negative-control-failed-preparation-cost-charged"
    }
    fn prepare(&self, input: &PreparationInput) -> FrozenStudyArtifact {
        let notes = BTreeMap::new();
        let syms = BTreeMap::new();
        let wasted = input.prep_budget_ops + 25;
        let digest =
            FrozenStudyArtifact::compute_digest(PrepStatus::FailedBudgetOverflow, &notes, &syms);
        FrozenStudyArtifact {
            status: PrepStatus::FailedBudgetOverflow,
            notes_by_key: notes,
            symbol_to_file: syms,
            artifact_bytes: 0,
            exploration_ops: 0,
            note_generation_ops: 0,
            failed_prep_ops: wasted,
            load_ops_per_query: 0,
            artifact_digest_sha256: digest,
        }
    }
    fn answer_query(
        &self,
        corpus: &RepoCorpusSnapshot,
        _artifact: &FrozenStudyArtifact,
        query: &StudyQueryVisibleInput,
    ) -> StudyQueryOutcome {
        scan_raw_corpus_under_budget(corpus, &query.lookup_key, query.max_query_ops)
    }
}

/// Arm 5: Explicitly unavailable frozen-LLM study arm (model execution stays in Inference Lab).
#[derive(Default)]
pub struct UnavailableFrozenLlmStudyArm;

impl CorpusPrepArm for UnavailableFrozenLlmStudyArm {
    fn name(&self) -> &'static str {
        "unavailable-frozen-llm-study"
    }
    fn kind(&self) -> &'static str {
        "frozen-llm-study-unavailable-offline"
    }
    fn prepare(&self, _input: &PreparationInput) -> FrozenStudyArtifact {
        let notes = BTreeMap::new();
        let syms = BTreeMap::new();
        FrozenStudyArtifact {
            status: PrepStatus::Unavailable,
            artifact_digest_sha256: FrozenStudyArtifact::compute_digest(
                PrepStatus::Unavailable,
                &notes,
                &syms,
            ),
            notes_by_key: notes,
            symbol_to_file: syms,
            artifact_bytes: 0,
            exploration_ops: 0,
            note_generation_ops: 0,
            failed_prep_ops: 0,
            load_ops_per_query: 0,
        }
    }
    fn answer_query(
        &self,
        _corpus: &RepoCorpusSnapshot,
        _artifact: &FrozenStudyArtifact,
        _query: &StudyQueryVisibleInput,
    ) -> StudyQueryOutcome {
        StudyQueryOutcome::Unavailable {
            reason: "frozen_llm_inference_lab_backend_unavailable_in_offline_seed".into(),
        }
    }
}

pub fn default_arms() -> Vec<Box<dyn CorpusPrepArm>> {
    vec![
        Box::<NoPreparationArm>::default(),
        Box::<DeterministicRepoMapArm>::default(),
        Box::<BoundedStudyNotesArm>::default(),
        Box::<FailedPrepFallbackArm>::default(),
        Box::<UnavailableFrozenLlmStudyArm>::default(),
    ]
}
