//! Imperative shell: argument handling, serialization, and filesystem effects.

mod json_codec;
mod render;
mod render_batch2;
mod render_batch3;
mod render_core_suites;
mod render_fast_weight;
mod render_memt_latent_state;
mod render_neurowl_bfo;
mod render_ontology_shacl;
mod render_pageindex_tree;
mod render_rsi_repair_memory;
mod render_rwkv_retrievability;
mod render_shelley_compaction;
mod render_sleep_replay_syntax;

use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as FmtWrite;
use std::fs::{self, File, OpenOptions};
use std::io::{Read as IoRead, Write as IoWrite};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use memory_lab::action_outcome::evaluate_action_outcome;
use memory_lab::bitemporal::evaluate_bitemporal;
use memory_lab::cognee_adapter::evaluate_cognee;
use memory_lab::compaction::evaluate_compaction;
use memory_lab::corpus_prep::evaluate_corpus_prep;
use memory_lab::curator::evaluate_curator;
use memory_lab::erratum::evaluate_erratum;
use memory_lab::fast_weight_sidecars::{default_fast_weight_suite, evaluate_fast_weight_sidecars};
use memory_lab::graphiti_adapter::evaluate_graphiti;
use memory_lab::label_filtered_ann::evaluate_label_filtered_ann;
use memory_lab::memento_casebank::evaluate_memento;
use memory_lab::memorilla_adapter::evaluate_memorilla;
use memory_lab::memt_latent_state::{evaluate_memt_latent_state, MemtLatentStateConfig};
use memory_lab::memt_latent_state_fixture::default_memt_comparison_suite;
use memory_lab::meta_ram::evaluate_meta_ram;
use memory_lab::mneme_memory_ir::evaluate_mneme_memory_ir;
use memory_lab::neurowl_bfo::{evaluate_neurowl_bfo, NeurowlBfoConfig};
use memory_lab::neurowl_bfo_fixture::default_neurowl_bfo_suite;
use memory_lab::ontology_shacl::{evaluate_ontology_shacl, OntologyShaclConfig};
use memory_lab::ontology_shacl_fixture::default_ontology_shacl_suite;
use memory_lab::pageindex_tree::PageIndexConfig;
use memory_lab::pageindex_tree_adapters::evaluate_pageindex_tree;
use memory_lab::pageindex_tree_fixture::default_pageindex_tree_suite;
use memory_lab::proof_evidence::evaluate_proof_evidence;
use memory_lab::retrieval_reader::evaluate_retrieval_reader;
use memory_lab::rsi_repair_memory::{
    RepairPatternStore, MAX_STORE_ENTRIES, REPAIR_MEMORY_AB_RECEIPT_SCHEMA,
    REPAIR_MEMORY_RETRIEVAL_REPORT_SCHEMA,
};
use memory_lab::rsi_repair_memory_fixture::{
    default_rsi_repair_memory_suite, evaluate_rsi_repair_memory_benchmark,
};
use memory_lab::run_binding::{evaluate_run_binding_suite, verify_retained_run, RetainedRunInput};
use memory_lab::rwkv_retrievability::RwkvRetrievabilityConfig;
use memory_lab::rwkv_retrievability_adapters::evaluate_rwkv_retrievability;
use memory_lab::rwkv_retrievability_fixture::rwkv_retrievability_suite;
use memory_lab::semantic_id::evaluate_semantic_id;
use memory_lab::shelley_compaction::ShelleyCompactionConfig;
use memory_lab::shelley_compaction_adapters::evaluate_shelley_compaction;
use memory_lab::shelley_compaction_fixture::shelley_auto_compaction_suite;
use memory_lab::sleep_replay_syntax::{
    default_sleep_replay_syntax_suite, evaluate_sleep_replay_syntax, SleepReplaySyntaxConfig,
};
use memory_lab::transcript::evaluate_transcript;
use memory_lab::{
    action_outcome_adapters, action_outcome_fixture, adapters, bitemporal_adapters,
    bitemporal_fixture, cognee_adapter_adapters, cognee_adapter_fixture, compaction_adapters,
    compaction_fixture, corpus_prep_adapters, corpus_prep_fixture, curator_adapters,
    curator_fixture, erratum_adapters, erratum_fixture, evaluate, fixture,
    graphiti_adapter_adapters, graphiti_adapter_fixture, label_filtered_ann_adapters,
    label_filtered_ann_fixture, memento_casebank_adapters, memento_casebank_fixture,
    memorilla_adapter_adapters, memorilla_adapter_fixture, meta_ram_adapters, meta_ram_fixture,
    mneme_memory_ir_adapters, mneme_memory_ir_fixture, proof_evidence_adapters,
    proof_evidence_fixture, retrieval_reader_adapters, retrieval_reader_fixture,
    semantic_id_adapters, semantic_id_fixture, Answer, Count, Event, Report, Suite,
};

use crate::json_codec::{
    parse_adapter_transcript, parse_retained_observations, parse_run_manifest, quoted,
    MAX_REPAIR_MEMORY_INPUT_BYTES, MAX_TRANSCRIPT_BYTES,
};
use crate::render::{
    bitemporal_inputs_json, bitemporal_report_json, bitemporal_summary_markdown,
    erratum_inputs_json, erratum_report_json, erratum_summary_markdown, transcript_inputs_json,
    transcript_report_json, transcript_summary_markdown,
};
use crate::render_batch2::{
    corpus_prep_inputs_json, corpus_prep_report_json, corpus_prep_summary_markdown,
    label_filtered_ann_inputs_json, label_filtered_ann_report_json,
    label_filtered_ann_summary_markdown, mneme_memory_ir_inputs_json, mneme_memory_ir_report_json,
    mneme_memory_ir_summary_markdown, proof_evidence_inputs_json, proof_evidence_report_json,
    proof_evidence_summary_markdown, semantic_id_inputs_json, semantic_id_report_json,
    semantic_id_summary_markdown,
};
use crate::render_batch3::{
    cognee_inputs_json, cognee_report_json, cognee_summary_markdown, graphiti_inputs_json,
    graphiti_report_json, graphiti_summary_markdown, memento_inputs_json, memento_report_json,
    memento_summary_markdown, memorilla_inputs_json, memorilla_report_json,
    memorilla_summary_markdown, meta_ram_inputs_json, meta_ram_report_json,
    meta_ram_summary_markdown,
};
use crate::render_core_suites::{
    action_outcome_inputs_json, action_outcome_report_json, action_outcome_summary_markdown,
    compaction_inputs_json, compaction_report_json, compaction_summary_markdown,
    curator_inputs_json, curator_report_json, curator_summary_markdown,
    retrieval_reader_inputs_json, retrieval_reader_report_json, retrieval_reader_summary_markdown,
    run_binding_inputs_json, run_binding_report_json, run_binding_summary_markdown,
    single_verification_inputs_json, single_verification_report_json,
    single_verification_summary_markdown,
};
use crate::render_fast_weight::{
    fast_weight_inputs_json, fast_weight_report_json, fast_weight_summary_markdown,
};
use crate::render_memt_latent_state::{
    memt_latent_state_inputs_json, memt_latent_state_report_json,
    memt_latent_state_summary_markdown,
};
use crate::render_neurowl_bfo::{
    neurowl_bfo_inputs_json, neurowl_bfo_report_json, neurowl_bfo_summary_markdown,
};
use crate::render_ontology_shacl::{
    ontology_shacl_inputs_json, ontology_shacl_report_json, ontology_shacl_summary_markdown,
};
use crate::render_pageindex_tree::{
    pageindex_tree_inputs_json, pageindex_tree_report_json, pageindex_tree_summary_markdown,
};
use crate::render_rsi_repair_memory::{
    parse_ab_input_json, parse_retrieval_request_json, render_ab_inputs_summary_json,
    render_ab_receipt_sealed_json, render_ab_receipt_summary_md,
    render_batch_retrieval_sealed_json, render_benchmark_inputs_json,
    render_benchmark_report_sealed_json, render_benchmark_summary_md,
    render_fail_closed_error_json, render_fail_closed_summary_md,
    render_retrieval_inputs_summary_json, render_retrieval_summary_md,
};
use crate::render_rwkv_retrievability::{
    rwkv_retrievability_inputs_json, rwkv_retrievability_report_json,
    rwkv_retrievability_summary_markdown,
};
use crate::render_shelley_compaction::{
    shelley_compaction_inputs_json, shelley_compaction_report_json,
    shelley_compaction_summary_markdown,
};
use crate::render_sleep_replay_syntax::{
    sleep_replay_syntax_inputs_json, sleep_replay_syntax_report_json,
    sleep_replay_syntax_summary_markdown,
};

const HELP: &str = "Memory Lab: reproducible correction/retraction comparisons\n\nUsage:\n  memory-lab benchmark --out NEW_DIRECTORY\n  memory-lab rsi-erratum-benchmark --out NEW_DIRECTORY\n  memory-lab bitemporal-benchmark --out NEW_DIRECTORY\n  memory-lab validate-adapter-transcript --input FILE --out NEW_DIRECTORY\n  memory-lab run-binding-benchmark --out NEW_DIRECTORY\n  memory-lab verify-run-binding --run-dir DIR --out NEW_DIRECTORY\n  memory-lab retrieval-reader-benchmark --out NEW_DIRECTORY\n  memory-lab action-outcome-benchmark --out NEW_DIRECTORY\n  memory-lab compaction-benchmark --out NEW_DIRECTORY\n  memory-lab shelley-compaction-benchmark --out NEW_DIRECTORY\n  memory-lab curator-benchmark --out NEW_DIRECTORY\n  memory-lab mneme-memory-ir-benchmark --out NEW_DIRECTORY\n  memory-lab proof-evidence-benchmark --out NEW_DIRECTORY\n  memory-lab semantic-id-benchmark --out NEW_DIRECTORY\n  memory-lab corpus-prep-benchmark --out NEW_DIRECTORY\n  memory-lab label-filtered-ann-benchmark --out NEW_DIRECTORY\n  memory-lab graphiti-adapter-benchmark --out NEW_DIRECTORY\n  memory-lab memento-casebank-benchmark --out NEW_DIRECTORY\n  memory-lab meta-ram-benchmark --out NEW_DIRECTORY\n  memory-lab memorilla-adapter-benchmark --out NEW_DIRECTORY\n  memory-lab cognee-adapter-benchmark --out NEW_DIRECTORY\n  memory-lab benchmark-fast-weight-sidecars --out NEW_DIRECTORY\n  memory-lab rwkv-retrievability-benchmark --out NEW_DIRECTORY\n  memory-lab memt-latent-state-benchmark --out NEW_DIRECTORY\n  memory-lab pageindex-tree-benchmark --out NEW_DIRECTORY\n  memory-lab ontology-shacl-benchmark --out NEW_DIRECTORY\n  memory-lab neurowl-bfo-abduction-benchmark --out NEW_DIRECTORY\n  memory-lab sleep-replay-syntax-benchmark --enable-experiment --out NEW_DIRECTORY\n  memory-lab rsi-repair-memory-benchmark --out NEW_DIRECTORY\n  memory-lab rsi-repair-memory-retrieve --input FILE --out NEW_DIRECTORY\n  memory-lab rsi-repair-memory-ab-receipt --input FILE --out NEW_DIRECTORY\n  memory-lab --help\n\nWrites inputs.json, results.json, summary.md, and a final COMPLETE marker.\nThe output directory must not already exist; its parent must exist.\nSynthetic baselines and bounded contract harnesses do not execute live external binaries or model weights.\n";

enum Command {
    Help,
    Benchmark(PathBuf),
    RsiErratumBenchmark(PathBuf),
    BitemporalBenchmark(PathBuf),
    ValidateAdapterTranscript {
        input: PathBuf,
        out: PathBuf,
    },
    RunBindingBenchmark(PathBuf),
    VerifyRunBinding {
        run_dir: PathBuf,
        out: PathBuf,
    },
    RetrievalReaderBenchmark(PathBuf),
    ActionOutcomeBenchmark(PathBuf),
    CompactionBenchmark(PathBuf),
    ShelleyCompactionBenchmark(PathBuf),
    CuratorBenchmark(PathBuf),
    MnemeMemoryIrBenchmark(PathBuf),
    ProofEvidenceBenchmark(PathBuf),
    SemanticIdBenchmark(PathBuf),
    CorpusPrepBenchmark(PathBuf),
    LabelFilteredAnnBenchmark(PathBuf),
    GraphitiAdapterBenchmark(PathBuf),
    MementoCasebankBenchmark(PathBuf),
    MetaRamBenchmark(PathBuf),
    MemorillaAdapterBenchmark(PathBuf),
    CogneeAdapterBenchmark(PathBuf),
    BenchmarkFastWeightSidecars(PathBuf),
    RwkvRetrievabilityBenchmark(PathBuf),
    MemtLatentStateBenchmark(PathBuf),
    PageIndexTreeBenchmark(PathBuf),
    OntologyShaclBenchmark(PathBuf),
    NeurowlBfoAbductionBenchmark(PathBuf),
    SleepReplaySyntaxBenchmark {
        enable_experiment: bool,
        out: PathBuf,
    },
    RsiRepairMemoryBenchmark(PathBuf),
    RsiRepairMemoryRetrieve {
        input: PathBuf,
        out: PathBuf,
    },
    RsiRepairMemoryAbReceipt {
        input: PathBuf,
        out: PathBuf,
    },
}

fn is_valid_path_arg(arg: &str) -> bool {
    !arg.is_empty() && !arg.starts_with('-')
}

fn parse(args: &[String]) -> Result<Command, String> {
    match args {
        [arg] if arg == "--help" || arg == "-h" => Ok(Command::Help),
        [command, flag, path]
            if command == "benchmark" && flag == "--out" && is_valid_path_arg(path) =>
        {
            Ok(Command::Benchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "rsi-erratum-benchmark" && flag == "--out" && is_valid_path_arg(path) =>
        {
            Ok(Command::RsiErratumBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "bitemporal-benchmark" && flag == "--out" && is_valid_path_arg(path) =>
        {
            Ok(Command::BitemporalBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "run-binding-benchmark" && flag == "--out" && is_valid_path_arg(path) =>
        {
            Ok(Command::RunBindingBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "retrieval-reader-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::RetrievalReaderBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "action-outcome-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::ActionOutcomeBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "compaction-benchmark" && flag == "--out" && is_valid_path_arg(path) =>
        {
            Ok(Command::CompactionBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "shelley-compaction-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::ShelleyCompactionBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "curator-benchmark" && flag == "--out" && is_valid_path_arg(path) =>
        {
            Ok(Command::CuratorBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "mneme-memory-ir-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::MnemeMemoryIrBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "proof-evidence-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::ProofEvidenceBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "semantic-id-benchmark" && flag == "--out" && is_valid_path_arg(path) =>
        {
            Ok(Command::SemanticIdBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "corpus-prep-benchmark" && flag == "--out" && is_valid_path_arg(path) =>
        {
            Ok(Command::CorpusPrepBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "label-filtered-ann-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::LabelFilteredAnnBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "graphiti-adapter-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::GraphitiAdapterBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "memento-casebank-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::MementoCasebankBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "meta-ram-benchmark" && flag == "--out" && is_valid_path_arg(path) =>
        {
            Ok(Command::MetaRamBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "memorilla-adapter-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::MemorillaAdapterBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "cognee-adapter-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::CogneeAdapterBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "benchmark-fast-weight-sidecars"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::BenchmarkFastWeightSidecars(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "rwkv-retrievability-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::RwkvRetrievabilityBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "memt-latent-state-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::MemtLatentStateBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "pageindex-tree-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::PageIndexTreeBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "ontology-shacl-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::OntologyShaclBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "neurowl-bfo-abduction-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::NeurowlBfoAbductionBenchmark(PathBuf::from(path)))
        }
        [command, flag, path]
            if command == "rsi-repair-memory-benchmark"
                && flag == "--out"
                && is_valid_path_arg(path) =>
        {
            Ok(Command::RsiRepairMemoryBenchmark(PathBuf::from(path)))
        }
        [command, rest @ ..] if command == "sleep-replay-syntax-benchmark" => {
            let usage = "sleep-replay-syntax-benchmark --enable-experiment --out NEW_DIRECTORY";
            let mut enable_experiment = false;
            let mut out: Option<PathBuf> = None;
            let mut i = 0;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--enable-experiment" => {
                        if enable_experiment {
                            return Err(format!(
                                "duplicate --enable-experiment; expected `{usage}`"
                            ));
                        }
                        enable_experiment = true;
                        i += 1;
                    }
                    "--out" => {
                        let Some(val) = rest.get(i + 1) else {
                            return Err(format!("missing value for --out; expected `{usage}`"));
                        };
                        if !is_valid_path_arg(val) {
                            return Err(format!("invalid --out path; expected `{usage}`"));
                        }
                        if out.is_some() {
                            return Err(format!("duplicate --out; expected `{usage}`"));
                        }
                        out = Some(PathBuf::from(val));
                        i += 2;
                    }
                    other => return Err(format!("unexpected flag {other}; expected `{usage}`")),
                }
            }
            if !enable_experiment {
                return Err(format!(
                    "sleep-replay-syntax-benchmark is strictly default-off; pass --enable-experiment (`{usage}`)"
                ));
            }
            let Some(out_path) = out else {
                return Err(format!("missing required --out; expected `{usage}`"));
            };
            Ok(Command::SleepReplaySyntaxBenchmark {
                enable_experiment,
                out: out_path,
            })
        }
        [command, flag1, val1, flag2, val2] if command == "verify-run-binding" => {
            if flag1 == "--run-dir"
                && flag2 == "--out"
                && is_valid_path_arg(val1)
                && is_valid_path_arg(val2)
            {
                Ok(Command::VerifyRunBinding {
                    run_dir: PathBuf::from(val1),
                    out: PathBuf::from(val2),
                })
            } else if flag1 == "--out"
                && flag2 == "--run-dir"
                && is_valid_path_arg(val1)
                && is_valid_path_arg(val2)
            {
                Ok(Command::VerifyRunBinding {
                    run_dir: PathBuf::from(val2),
                    out: PathBuf::from(val1),
                })
            } else {
                Err("expected `verify-run-binding --run-dir DIR --out NEW_DIRECTORY`".into())
            }
        }
        [command, flag1, val1, flag2, val2] if command == "validate-adapter-transcript" => {
            if flag1 == "--input"
                && flag2 == "--out"
                && is_valid_path_arg(val1)
                && is_valid_path_arg(val2)
            {
                Ok(Command::ValidateAdapterTranscript {
                    input: PathBuf::from(val1),
                    out: PathBuf::from(val2),
                })
            } else if flag1 == "--out"
                && flag2 == "--input"
                && is_valid_path_arg(val1)
                && is_valid_path_arg(val2)
            {
                Ok(Command::ValidateAdapterTranscript {
                    input: PathBuf::from(val2),
                    out: PathBuf::from(val1),
                })
            } else {
                Err(
                    "expected `validate-adapter-transcript --input FILE --out NEW_DIRECTORY`"
                        .into(),
                )
            }
        }
        [command, flag1, val1, flag2, val2] if command == "rsi-repair-memory-retrieve" => {
            if flag1 == "--input"
                && flag2 == "--out"
                && is_valid_path_arg(val1)
                && is_valid_path_arg(val2)
            {
                Ok(Command::RsiRepairMemoryRetrieve {
                    input: PathBuf::from(val1),
                    out: PathBuf::from(val2),
                })
            } else if flag1 == "--out"
                && flag2 == "--input"
                && is_valid_path_arg(val1)
                && is_valid_path_arg(val2)
            {
                Ok(Command::RsiRepairMemoryRetrieve {
                    input: PathBuf::from(val2),
                    out: PathBuf::from(val1),
                })
            } else {
                Err("expected `rsi-repair-memory-retrieve --input FILE --out NEW_DIRECTORY`".into())
            }
        }
        [command, flag1, val1, flag2, val2] if command == "rsi-repair-memory-ab-receipt" => {
            if flag1 == "--input"
                && flag2 == "--out"
                && is_valid_path_arg(val1)
                && is_valid_path_arg(val2)
            {
                Ok(Command::RsiRepairMemoryAbReceipt {
                    input: PathBuf::from(val1),
                    out: PathBuf::from(val2),
                })
            } else if flag1 == "--out"
                && flag2 == "--input"
                && is_valid_path_arg(val1)
                && is_valid_path_arg(val2)
            {
                Ok(Command::RsiRepairMemoryAbReceipt {
                    input: PathBuf::from(val2),
                    out: PathBuf::from(val1),
                })
            } else {
                Err(
                    "expected `rsi-repair-memory-ab-receipt --input FILE --out NEW_DIRECTORY`"
                        .into(),
                )
            }
        }
        _ => Err("invalid command or arguments; run `memory-lab --help` for usage".into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    let command = match parse(&args) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("{error}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    let result = match command {
        Command::Help => {
            print!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Command::Benchmark(path) => benchmark(&path),
        Command::RsiErratumBenchmark(path) => rsi_erratum_benchmark(&path),
        Command::BitemporalBenchmark(path) => bitemporal_benchmark(&path),
        Command::ValidateAdapterTranscript { input, out } => {
            validate_adapter_transcript(&input, &out)
        }
        Command::RunBindingBenchmark(path) => run_binding_benchmark(&path),
        Command::VerifyRunBinding { run_dir, out } => verify_run_binding_cli(&run_dir, &out),
        Command::RetrievalReaderBenchmark(path) => retrieval_reader_benchmark(&path),
        Command::ActionOutcomeBenchmark(path) => action_outcome_benchmark(&path),
        Command::CompactionBenchmark(path) => compaction_benchmark(&path),
        Command::ShelleyCompactionBenchmark(path) => shelley_compaction_benchmark(&path),
        Command::CuratorBenchmark(path) => curator_benchmark(&path),
        Command::MnemeMemoryIrBenchmark(path) => mneme_memory_ir_benchmark(&path),
        Command::ProofEvidenceBenchmark(path) => proof_evidence_benchmark(&path),
        Command::SemanticIdBenchmark(path) => semantic_id_benchmark(&path),
        Command::CorpusPrepBenchmark(path) => corpus_prep_benchmark(&path),
        Command::LabelFilteredAnnBenchmark(path) => label_filtered_ann_benchmark(&path),
        Command::GraphitiAdapterBenchmark(path) => graphiti_adapter_benchmark(&path),
        Command::MementoCasebankBenchmark(path) => memento_casebank_benchmark(&path),
        Command::MetaRamBenchmark(path) => meta_ram_benchmark(&path),
        Command::MemorillaAdapterBenchmark(path) => memorilla_adapter_benchmark(&path),
        Command::CogneeAdapterBenchmark(path) => cognee_adapter_benchmark(&path),
        Command::BenchmarkFastWeightSidecars(path) => benchmark_fast_weight_sidecars(&path),
        Command::RwkvRetrievabilityBenchmark(path) => rwkv_retrievability_benchmark(&path),
        Command::MemtLatentStateBenchmark(path) => memt_latent_state_benchmark(&path),
        Command::PageIndexTreeBenchmark(path) => pageindex_tree_benchmark(&path),
        Command::OntologyShaclBenchmark(path) => ontology_shacl_benchmark(&path),
        Command::NeurowlBfoAbductionBenchmark(path) => neurowl_bfo_abduction_benchmark(&path),
        Command::SleepReplaySyntaxBenchmark {
            enable_experiment,
            out,
        } => sleep_replay_syntax_benchmark(enable_experiment, &out),
        Command::RsiRepairMemoryBenchmark(path) => rsi_repair_memory_benchmark(&path),
        Command::RsiRepairMemoryRetrieve { input, out } => rsi_repair_memory_retrieve(&input, &out),
        Command::RsiRepairMemoryAbReceipt { input, out } => {
            rsi_repair_memory_ab_receipt(&input, &out)
        }
    };
    match result {
        Ok(summary) => {
            print!("{summary}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("memory-lab: {error}");
            ExitCode::FAILURE
        }
    }
}

fn write_output_bundle(path: &Path, files: &[(&str, &str)]) -> Result<(), String> {
    fs::create_dir(path).map_err(|error| {
        format!(
            "cannot create new output directory {}: {error}",
            path.display()
        )
    })?;
    for (name, content) in files {
        let target = path.join(name);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|error| format!("incomplete output at {}: {error}", path.display()))?;
        file.write_all(content.as_bytes())
            .map_err(|error| format!("incomplete output at {}: {error}", path.display()))?;
    }
    Ok(())
}

fn benchmark(path: &Path) -> Result<String, String> {
    let suite = fixture::correction_retraction();
    let report = evaluate(&suite, adapters::baselines())?;
    let inputs = input_json(&suite);
    let results = report_json(&report);
    let summary = summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", "memory-lab.report.v1\n"),
        ],
    )?;
    Ok(summary)
}

fn rsi_erratum_benchmark(path: &Path) -> Result<String, String> {
    let suite = erratum_fixture::rsi_parity_erratum();
    let report = evaluate_erratum(&suite, erratum_adapters::baselines())?;
    let inputs = erratum_inputs_json(&suite);
    let results = erratum_report_json(&report);
    let summary = erratum_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn bitemporal_benchmark(path: &Path) -> Result<String, String> {
    let suite = bitemporal_fixture::bitemporal_valid_time_revision();
    let report = evaluate_bitemporal(&suite, bitemporal_adapters::baselines())?;
    let inputs = bitemporal_inputs_json(&suite);
    let results = bitemporal_report_json(&report);
    let summary = bitemporal_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn read_bounded_file_with_limit(path: &Path, max_bytes: usize) -> Result<Vec<u8>, String> {
    let file = File::open(path)
        .map_err(|error| format!("cannot open input file {}: {error}", path.display()))?;
    let mut buf = Vec::new();
    file.take((max_bytes + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|error| format!("cannot read input file {}: {error}", path.display()))?;
    if buf.len() > max_bytes {
        return Err(format!("input file exceeds {max_bytes}-byte limit"));
    }
    Ok(buf)
}

fn read_bounded_file(path: &Path) -> Result<Vec<u8>, String> {
    read_bounded_file_with_limit(path, MAX_TRANSCRIPT_BYTES)
}

fn validate_adapter_transcript(input: &Path, out: &Path) -> Result<String, String> {
    let raw = read_bounded_file(input)?;
    let transcript = parse_adapter_transcript(&raw)?;
    let suite = erratum_fixture::rsi_parity_erratum();
    let report = evaluate_transcript(&suite, &transcript)?;
    let inputs = transcript_inputs_json(&suite, &report.adapter);
    let results = transcript_report_json(&report);
    let summary = transcript_summary_markdown(&report);
    write_output_bundle(
        out,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn run_binding_benchmark(path: &Path) -> Result<String, String> {
    let report = evaluate_run_binding_suite();
    let inputs = run_binding_inputs_json(&report);
    let results = run_binding_report_json(&report);
    let summary = run_binding_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn read_optional_bounded_file(path: &Path) -> Result<Option<Vec<u8>>, String> {
    if !path.is_file() {
        return Ok(None);
    }
    read_bounded_file(path).map(Some)
}

fn verify_run_binding_cli(run_dir: &Path, out: &Path) -> Result<String, String> {
    let manifest_raw = read_bounded_file(&run_dir.join("run_manifest.json"))?;
    let manifest = parse_run_manifest(&manifest_raw)?;

    let complete_bytes = read_optional_bounded_file(&run_dir.join("COMPLETE"))?;
    let complete_marker_present = complete_bytes.is_some();
    let inputs_bytes = read_optional_bounded_file(&run_dir.join("inputs.json"))?;

    let mut artifact_bytes = BTreeMap::new();
    for art in &manifest.artifacts {
        // Avoid traversing outside run_dir when manifest contains hostile paths;
        // pure verifier will flag hygiene violations explicitly.
        if !art.relative_path.is_empty()
            && !art.relative_path.starts_with('/')
            && !art.relative_path.contains("..")
            && !art.relative_path.contains('\\')
        {
            if let Some(bytes) = read_optional_bounded_file(&run_dir.join(&art.relative_path))? {
                artifact_bytes.insert(art.relative_path.clone(), bytes);
            }
        }
    }

    let mut source_file_bytes = BTreeMap::new();
    for rel in manifest.source_files.keys() {
        if !rel.is_empty() && !rel.starts_with('/') && !rel.contains("..") && !rel.contains('\\') {
            if let Some(bytes) = read_optional_bounded_file(&run_dir.join(rel))? {
                source_file_bytes.insert(rel.clone(), bytes);
            }
        }
    }

    let observations = match read_optional_bounded_file(&run_dir.join("observations.json"))? {
        Some(raw) => parse_retained_observations(&raw)?,
        None => Vec::new(),
    };

    let suite_id = manifest.suite_id.clone();
    let retained = RetainedRunInput {
        manifest,
        complete_marker_present,
        complete_marker_bytes: complete_bytes,
        inputs_bytes,
        artifact_bytes,
        source_file_bytes,
        observations,
    };
    let verification = verify_retained_run(&retained);
    let inputs = single_verification_inputs_json(&verification, &suite_id);
    let results = single_verification_report_json(&verification);
    let summary = single_verification_summary_markdown(&verification);
    write_output_bundle(
        out,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn retrieval_reader_benchmark(path: &Path) -> Result<String, String> {
    let suite = retrieval_reader_fixture::retrieval_reader_separation();
    let report =
        evaluate_retrieval_reader(&suite, retrieval_reader_adapters::default_conditions())?;
    let inputs = retrieval_reader_inputs_json(&suite);
    let results = retrieval_reader_report_json(&report);
    let summary = retrieval_reader_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn action_outcome_benchmark(path: &Path) -> Result<String, String> {
    let suite = action_outcome_fixture::action_outcome_suite();
    let report = evaluate_action_outcome(&suite, action_outcome_adapters::default_arms())?;
    let inputs = action_outcome_inputs_json(&suite);
    let results = action_outcome_report_json(&report);
    let summary = action_outcome_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn compaction_benchmark(path: &Path) -> Result<String, String> {
    let suite = compaction_fixture::compaction_regimes();
    let report = evaluate_compaction(&suite, compaction_adapters::default_arms())?;
    let inputs = compaction_inputs_json(&suite);
    let results = compaction_report_json(&report);
    let summary = compaction_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn curator_benchmark(path: &Path) -> Result<String, String> {
    let suite = curator_fixture::flag_and_curator_suite();
    let report = evaluate_curator(&suite, curator_adapters::default_arms())?;
    let inputs = curator_inputs_json(&suite);
    let results = curator_report_json(&report);
    let summary = curator_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn mneme_memory_ir_benchmark(path: &Path) -> Result<String, String> {
    let suite = mneme_memory_ir_fixture::mneme_memory_ir_suite();
    let report =
        evaluate_mneme_memory_ir(&suite, mneme_memory_ir_adapters::default_arms(suite.bounds))?;
    let inputs = mneme_memory_ir_inputs_json(&suite);
    let results = mneme_memory_ir_report_json(&report);
    let summary = mneme_memory_ir_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn proof_evidence_benchmark(path: &Path) -> Result<String, String> {
    let suite = proof_evidence_fixture::proof_evidence_suite();
    let report = evaluate_proof_evidence(&suite, proof_evidence_adapters::default_arms())?;
    let inputs = proof_evidence_inputs_json(&suite);
    let results = proof_evidence_report_json(&report);
    let summary = proof_evidence_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn semantic_id_benchmark(path: &Path) -> Result<String, String> {
    let suite = semantic_id_fixture::semantic_id_suite();
    let report = evaluate_semantic_id(&suite, semantic_id_adapters::default_arms())?;
    let inputs = semantic_id_inputs_json(&suite);
    let results = semantic_id_report_json(&report);
    let summary = semantic_id_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn corpus_prep_benchmark(path: &Path) -> Result<String, String> {
    let suite = corpus_prep_fixture::corpus_prep_suite();
    let report = evaluate_corpus_prep(&suite, corpus_prep_adapters::default_arms())?;
    let inputs = corpus_prep_inputs_json(&suite);
    let results = corpus_prep_report_json(&report);
    let summary = corpus_prep_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn label_filtered_ann_benchmark(path: &Path) -> Result<String, String> {
    let suite = label_filtered_ann_fixture::label_filtered_ann_suite();
    let report = evaluate_label_filtered_ann(&suite, label_filtered_ann_adapters::default_arms())?;
    let inputs = label_filtered_ann_inputs_json(&suite);
    let results = label_filtered_ann_report_json(&report);
    let summary = label_filtered_ann_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn graphiti_adapter_benchmark(path: &Path) -> Result<String, String> {
    let suite = graphiti_adapter_fixture::graphiti_adapter_suite();
    let report = evaluate_graphiti(&suite, graphiti_adapter_adapters::default_arms())?;
    let inputs = graphiti_inputs_json(&suite);
    let results = graphiti_report_json(&report);
    let summary = graphiti_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn memento_casebank_benchmark(path: &Path) -> Result<String, String> {
    let suite = memento_casebank_fixture::memento_casebank_suite();
    let report = evaluate_memento(&suite, memento_casebank_adapters::default_arms())?;
    let inputs = memento_inputs_json(&suite);
    let results = memento_report_json(&report);
    let summary = memento_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn meta_ram_benchmark(path: &Path) -> Result<String, String> {
    let suite = meta_ram_fixture::meta_ram_suite();
    let report = evaluate_meta_ram(&suite, meta_ram_adapters::default_arms())?;
    let inputs = meta_ram_inputs_json(&suite);
    let results = meta_ram_report_json(&report);
    let summary = meta_ram_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn memorilla_adapter_benchmark(path: &Path) -> Result<String, String> {
    let suite = memorilla_adapter_fixture::memorilla_adapter_suite();
    let report = evaluate_memorilla(
        &suite,
        memorilla_adapter_adapters::default_arms(suite.memory_token_slots),
    )?;
    let inputs = memorilla_inputs_json(&suite);
    let results = memorilla_report_json(&report);
    let summary = memorilla_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn cognee_adapter_benchmark(path: &Path) -> Result<String, String> {
    let suite = cognee_adapter_fixture::cognee_adapter_suite();
    let report = evaluate_cognee(
        &suite,
        cognee_adapter_adapters::default_arms(&suite.rdf_ontology_aliases),
    )?;
    let inputs = cognee_inputs_json(&suite);
    let results = cognee_report_json(&report);
    let summary = cognee_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn benchmark_fast_weight_sidecars(path: &Path) -> Result<String, String> {
    let suite = default_fast_weight_suite();
    let report = evaluate_fast_weight_sidecars(&suite)?;
    let inputs = fast_weight_inputs_json(&suite)?;
    let results = fast_weight_report_json(&report)?;
    let summary = fast_weight_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn shelley_compaction_benchmark(path: &Path) -> Result<String, String> {
    let suite = shelley_auto_compaction_suite();
    let config = ShelleyCompactionConfig {
        enabled: true,
        ..ShelleyCompactionConfig::default()
    };
    let report = evaluate_shelley_compaction(&suite, config)?;
    let inputs = shelley_compaction_inputs_json(&suite);
    let results = shelley_compaction_report_json(&report);
    let summary = shelley_compaction_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn rwkv_retrievability_benchmark(path: &Path) -> Result<String, String> {
    let suite = rwkv_retrievability_suite();
    let config = RwkvRetrievabilityConfig {
        enabled: true,
        ..RwkvRetrievabilityConfig::default()
    };
    let report = evaluate_rwkv_retrievability(&suite, config)?;
    let inputs = rwkv_retrievability_inputs_json(&suite);
    let results = rwkv_retrievability_report_json(&report);
    let summary = rwkv_retrievability_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn memt_latent_state_benchmark(path: &Path) -> Result<String, String> {
    let suite = default_memt_comparison_suite();
    let config = MemtLatentStateConfig { enabled: true };
    let report = evaluate_memt_latent_state(&suite, config)?;
    let inputs = memt_latent_state_inputs_json(&suite);
    let results = memt_latent_state_report_json(&report);
    let summary = memt_latent_state_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn pageindex_tree_benchmark(path: &Path) -> Result<String, String> {
    let suite = default_pageindex_tree_suite();
    let config = PageIndexConfig {
        enabled: true,
        ..PageIndexConfig::default()
    };
    let report = evaluate_pageindex_tree(&suite, config)?;
    let inputs = pageindex_tree_inputs_json(&suite);
    let results = pageindex_tree_report_json(&report);
    let summary = pageindex_tree_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn ontology_shacl_benchmark(path: &Path) -> Result<String, String> {
    let suite = default_ontology_shacl_suite();
    let config = OntologyShaclConfig {
        enabled: true,
        ..OntologyShaclConfig::default()
    };
    let report = evaluate_ontology_shacl(&suite, config)?;
    let inputs = ontology_shacl_inputs_json(&suite);
    let results = ontology_shacl_report_json(&report);
    let summary = ontology_shacl_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn neurowl_bfo_abduction_benchmark(path: &Path) -> Result<String, String> {
    let suite = default_neurowl_bfo_suite();
    let config = NeurowlBfoConfig {
        enabled: true,
        ..NeurowlBfoConfig::default()
    };
    let report = evaluate_neurowl_bfo(&suite, config)?;
    let inputs = neurowl_bfo_inputs_json(&suite);
    let results = neurowl_bfo_report_json(&report);
    let summary = neurowl_bfo_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn sleep_replay_syntax_benchmark(enable_experiment: bool, path: &Path) -> Result<String, String> {
    let suite = default_sleep_replay_syntax_suite();
    let report = evaluate_sleep_replay_syntax(
        &suite,
        SleepReplaySyntaxConfig {
            enabled: enable_experiment,
        },
    )?;
    let inputs = sleep_replay_syntax_inputs_json(&suite);
    let results = sleep_replay_syntax_report_json(&report);
    let summary = sleep_replay_syntax_summary_markdown(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn rsi_repair_memory_benchmark(path: &Path) -> Result<String, String> {
    let suite = default_rsi_repair_memory_suite();
    let report = evaluate_rsi_repair_memory_benchmark(&suite).map_err(|e| e.to_string())?;
    let inputs = render_benchmark_inputs_json(&suite);
    let results = render_benchmark_report_sealed_json(&report);
    let summary = render_benchmark_summary_md(&report);
    write_output_bundle(
        path,
        &[
            ("inputs.json", inputs.as_str()),
            ("results.json", results.as_str()),
            ("summary.md", summary.as_str()),
            ("COMPLETE", ""),
        ],
    )?;
    Ok(summary)
}

fn rsi_repair_memory_retrieve(input: &Path, out: &Path) -> Result<String, String> {
    let raw = read_bounded_file_with_limit(input, MAX_REPAIR_MEMORY_INPUT_BYTES)?;
    let payload = parse_retrieval_request_json(&raw)?;
    let inputs = render_retrieval_inputs_summary_json(&payload);

    let mut store = RepairPatternStore::new(MAX_STORE_ENTRIES, payload.exclusions)
        .map_err(|e| e.to_string())?;
    for entry in payload.entries {
        if let Err(err) = store.insert(entry) {
            let results =
                render_fail_closed_error_json(REPAIR_MEMORY_RETRIEVAL_REPORT_SCHEMA, &err);
            let summary =
                render_fail_closed_summary_md("RSI Repair-Pattern Memory Retrieval", &err);
            write_output_bundle(
                out,
                &[
                    ("inputs.json", inputs.as_str()),
                    ("results.json", results.as_str()),
                    ("summary.md", summary.as_str()),
                ],
            )?;
            return Err(err.to_string());
        }
    }

    match store.evaluate_batch_retrieval(&payload.request) {
        Ok(report) => {
            let results = render_batch_retrieval_sealed_json(&report);
            let summary = render_retrieval_summary_md(&report);
            write_output_bundle(
                out,
                &[
                    ("inputs.json", inputs.as_str()),
                    ("results.json", results.as_str()),
                    ("summary.md", summary.as_str()),
                    ("COMPLETE", ""),
                ],
            )?;
            Ok(summary)
        }
        Err(err) => {
            let results =
                render_fail_closed_error_json(REPAIR_MEMORY_RETRIEVAL_REPORT_SCHEMA, &err);
            let summary =
                render_fail_closed_summary_md("RSI Repair-Pattern Memory Retrieval", &err);
            write_output_bundle(
                out,
                &[
                    ("inputs.json", inputs.as_str()),
                    ("results.json", results.as_str()),
                    ("summary.md", summary.as_str()),
                ],
            )?;
            Err(err.to_string())
        }
    }
}

fn rsi_repair_memory_ab_receipt(input: &Path, out: &Path) -> Result<String, String> {
    let raw = read_bounded_file_with_limit(input, MAX_REPAIR_MEMORY_INPUT_BYTES)?;
    let payload = parse_ab_input_json(&raw)?;
    let inputs = render_ab_inputs_summary_json(&payload);

    let mut store = RepairPatternStore::new(MAX_STORE_ENTRIES, payload.exclusions)
        .map_err(|e| e.to_string())?;
    for entry in payload.entries {
        if let Err(err) = store.insert(entry) {
            let results = render_fail_closed_error_json(REPAIR_MEMORY_AB_RECEIPT_SCHEMA, &err);
            let summary =
                render_fail_closed_summary_md("RSI Repair-Pattern Memory A/B Receipt", &err);
            write_output_bundle(
                out,
                &[
                    ("inputs.json", inputs.as_str()),
                    ("results.json", results.as_str()),
                    ("summary.md", summary.as_str()),
                ],
            )?;
            return Err(err.to_string());
        }
    }

    let receipt = match store.evaluate_paired_ab_lift(&payload.evaluation) {
        Ok(r) => r,
        Err(err) => {
            let results = render_fail_closed_error_json(REPAIR_MEMORY_AB_RECEIPT_SCHEMA, &err);
            let summary =
                render_fail_closed_summary_md("RSI Repair-Pattern Memory A/B Receipt", &err);
            write_output_bundle(
                out,
                &[
                    ("inputs.json", inputs.as_str()),
                    ("results.json", results.as_str()),
                    ("summary.md", summary.as_str()),
                ],
            )?;
            return Err(err.to_string());
        }
    };

    let results = render_ab_receipt_sealed_json(&receipt);
    let summary = render_ab_receipt_summary_md(&receipt);
    if receipt.verdict.custody_clean() {
        write_output_bundle(
            out,
            &[
                ("inputs.json", inputs.as_str()),
                ("results.json", results.as_str()),
                ("summary.md", summary.as_str()),
                ("COMPLETE", ""),
            ],
        )?;
        Ok(summary)
    } else {
        write_output_bundle(
            out,
            &[
                ("inputs.json", inputs.as_str()),
                ("results.json", results.as_str()),
                ("summary.md", summary.as_str()),
            ],
        )?;
        Err(format!(
            "FAIL_CLOSED_LEAKAGE: {} violation(s) detected in paired A/B evaluation",
            receipt.leakage_violations.len()
        ))
    }
}

fn answer_json(answer: &Answer) -> String {
    let (status, values) = match answer {
        Answer::Unknown => ("unknown", Vec::new()),
        Answer::Value(value) => ("value", vec![quoted(value)]),
        Answer::Conflict(values) => (
            "conflict",
            values.iter().map(|value| quoted(value)).collect(),
        ),
    };
    format!(
        "{{\"status\":{},\"values\":[{}]}}",
        quoted(status),
        values.join(",")
    )
}

fn count_json(count: &Count) -> String {
    format!("{{\"hits\":{},\"total\":{}}}", count.hits, count.total)
}

fn input_json(suite: &Suite) -> String {
    let checkpoints: Vec<_> = suite
        .checkpoints
        .iter()
        .map(|checkpoint| {
            let events: Vec<_> = checkpoint
                .events
                .iter()
                .map(|event| match event {
                    Event::Assert { id, key, value } => format!(
                        "{{\"op\":\"assert\",\"id\":{},\"key\":{},\"value\":{}}}",
                        quoted(id),
                        quoted(key),
                        quoted(value)
                    ),
                    Event::Retract { id } => {
                        format!("{{\"op\":\"retract\",\"id\":{}}}", quoted(id))
                    }
                })
                .collect();
            let queries: Vec<_> = checkpoint
                .queries
                .iter()
                .map(|query| quoted(query))
                .collect();
            format!(
                "{{\"id\":{},\"events\":[{}],\"queries\":[{}]}}",
                quoted(&checkpoint.id),
                events.join(","),
                queries.join(",")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"memory-lab.inputs.v1\",\"suite_id\":{},\"checkpoints\":[{}]}}\n",
        quoted(&suite.id),
        checkpoints.join(",\n")
    )
}

fn report_json(report: &Report) -> String {
    let arms: Vec<_> = report.arms.iter().map(|arm| {
        let rows: Vec<_> = arm.observations.iter().map(|row| format!(
            "{{\"checkpoint\":{},\"query\":{},\"expected\":{},\"observed\":{},\"correct\":{}}}",
            quoted(&row.checkpoint), quoted(&row.query), answer_json(&row.expected), answer_json(&row.observed), row.correct
        )).collect();
        format!("{{\"name\":{},\"kind\":\"synthetic-baseline\",\"metrics\":{{\"accuracy\":{},\"refresh\":{},\"preservation\":{},\"stale\":{}}},\"observations\":[{}]}}",
            quoted(&arm.name), count_json(&arm.metrics.accuracy), count_json(&arm.metrics.refresh), count_json(&arm.metrics.preservation), count_json(&arm.metrics.stale), rows.join(",\n"))
    }).collect();
    format!("{{\"schema\":\"memory-lab.report.v1\",\"suite_id\":{},\"checkpoint_count\":{},\"package_version\":{},\"source_revision\":null,\"source_revision_status\":\"not_recorded\",\"measurement_scope\":\"synthetic logical correctness only\",\"arms\":[{}]}}\n",
        quoted(&report.suite_id), report.checkpoint_count, quoted(env!("CARGO_PKG_VERSION")), arms.join(",\n"))
}

fn fraction(count: &Count) -> String {
    if count.total == 0 {
        "n/a (0 eligible)".into()
    } else {
        format!("{}/{}", count.hits, count.total)
    }
}

fn summary_markdown(report: &Report) -> String {
    let mut text = format!("# Memory Lab synthetic baseline report\n\nSuite: `{}`; {} checkpoints.\n\n| Arm | Accuracy | Refresh | Preservation | Stale answers |\n| --- | --- | --- | --- | --- |\n", report.suite_id, report.checkpoint_count);
    for arm in &report.arms {
        writeln!(
            text,
            "| {} | {} | {} | {} | {} |",
            arm.name,
            fraction(&arm.metrics.accuracy),
            fraction(&arm.metrics.refresh),
            fraction(&arm.metrics.preservation),
            fraction(&arm.metrics.stale)
        )
        .expect("String write");
    }
    text.push_str("\nAccuracy counts every query. Refresh counts changed answers whose previous answer was correct. Preservation counts unchanged answers whose previous answer was correct. Stale counts a returned previous expected answer among all changed-query transitions. A zero denominator is undefined, never 100%. Transitions compare successive observations of the same query.\n\nThese are synthetic baseline controls, not measurements of Mneme or Memory IR. No physical latency, memory, storage, token, energy, or agent-task performance is measured. The initial runner records suite/package versions but not the source revision; retain the checkout revision separately. `inputs.json` contains the exact fixture. `results.json` retains every query observation. A run is complete only when `COMPLETE` is present.\n");
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json_codec::parse_json_bounded;

    #[test]
    fn json_strings_escape_control_characters_and_unicode_correctly() {
        assert_eq!(quoted("\"\\\n\t\u{0000}é"), "\"\\\"\\\\\\n\\t\\u0000é\"");
    }

    #[test]
    fn extra_or_unknown_arguments_are_rejected() {
        for args in [
            vec!["benchmark", "--out", "somewhere", "--unknown"],
            vec!["benchmark", "--out", "--bad"],
            vec!["rsi-erratum-benchmark", "--out", "--bad"],
            vec!["bitemporal-benchmark", "--out", "--bad"],
            vec!["bitemporal-benchmark", "--out", "dir", "--extra"],
            vec!["run-binding-benchmark", "--out", "--bad"],
            vec!["verify-run-binding", "--run-dir", "a"],
            vec![
                "verify-run-binding",
                "--run-dir",
                "a",
                "--out",
                "b",
                "--extra",
            ],
            vec!["retrieval-reader-benchmark", "--out", "--bad"],
            vec!["action-outcome-benchmark", "--out", "--bad"],
            vec!["compaction-benchmark", "--out", "--bad"],
            vec!["curator-benchmark", "--out", "--bad"],
            vec!["mneme-memory-ir-benchmark", "--out", "--bad"],
            vec!["proof-evidence-benchmark", "--out", "--bad"],
            vec!["semantic-id-benchmark", "--out", "--bad"],
            vec!["corpus-prep-benchmark", "--out", "--bad"],
            vec!["label-filtered-ann-benchmark", "--out", "--bad"],
            vec!["graphiti-adapter-benchmark", "--out", "--bad"],
            vec!["memento-casebank-benchmark", "--out", "--bad"],
            vec!["meta-ram-benchmark", "--out", "--bad"],
            vec!["memorilla-adapter-benchmark", "--out", "--bad"],
            vec!["cognee-adapter-benchmark", "--out", "--bad"],
            vec!["benchmark-fast-weight-sidecars", "--out", "--bad"],
            vec!["benchmark-fast-weight-sidecars", "--out", "dir", "--extra"],
            vec!["rwkv-retrievability-benchmark", "--out", "--bad"],
            vec!["rwkv-retrievability-benchmark", "--out", "dir", "--extra"],
            vec!["memt-latent-state-benchmark", "--out", "--bad"],
            vec!["memt-latent-state-benchmark", "--out", "dir", "--extra"],
            vec!["pageindex-tree-benchmark", "--out", "--bad"],
            vec!["pageindex-tree-benchmark", "--out", "dir", "--extra"],
            vec!["ontology-shacl-benchmark", "--out", "--bad"],
            vec!["ontology-shacl-benchmark", "--out", "dir", "--extra"],
            vec!["neurowl-bfo-abduction-benchmark", "--out", "--bad"],
            vec!["neurowl-bfo-abduction-benchmark", "--out", "dir", "--extra"],
            vec!["sleep-replay-syntax-benchmark", "--out", "dir"],
            vec![
                "sleep-replay-syntax-benchmark",
                "--enable-experiment",
                "--out",
                "--bad",
            ],
            vec![
                "sleep-replay-syntax-benchmark",
                "--enable-experiment",
                "--out",
                "dir",
                "--extra",
            ],
            vec!["validate-adapter-transcript", "--input", "a.json"],
            vec![
                "validate-adapter-transcript",
                "--input",
                "a.json",
                "--out",
                "dir",
                "--extra",
            ],
            vec!["rsi-repair-memory-benchmark", "--out", "--bad"],
            vec!["rsi-repair-memory-benchmark", "--out", "dir", "--extra"],
            vec!["rsi-repair-memory-retrieve", "--input", "a.json"],
            vec![
                "rsi-repair-memory-retrieve",
                "--input",
                "a.json",
                "--out",
                "dir",
                "--extra",
            ],
            vec!["rsi-repair-memory-ab-receipt", "--input", "a.json"],
            vec![
                "rsi-repair-memory-ab-receipt",
                "--input",
                "a.json",
                "--out",
                "dir",
                "--extra",
            ],
        ] {
            assert!(parse(&args.into_iter().map(String::from).collect::<Vec<_>>()).is_err());
        }
    }

    #[test]
    fn bounded_json_parser_rejects_duplicate_keys_depth_and_trailing_garbage() {
        assert!(parse_json_bounded(br#"{"a":1,"a":2}"#).is_err());
        assert!(parse_json_bounded(br#"{"a":{"b":1,"b":2}}"#).is_err());
        assert!(parse_json_bounded(br#"{"a":1} trailing"#).is_err());
        assert!(parse_json_bounded(br#"{"a":-1}"#).is_err());
        assert!(parse_json_bounded(br#"{"a":1.5}"#).is_err());
        let too_deep = "[".repeat(20) + &"]".repeat(20);
        assert!(parse_json_bounded(too_deep.as_bytes()).is_err());
        let oversized = vec![b' '; MAX_TRANSCRIPT_BYTES + 1];
        assert!(parse_json_bounded(&oversized).is_err());
    }
}
