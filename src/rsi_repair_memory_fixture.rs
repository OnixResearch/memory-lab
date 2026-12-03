//! Pure deterministic fixture and benchmark evaluator for
//! `rsi-repair-memory-benchmark` (`noble-ssa/0` failure-pattern store,
//! 3-arm retrieval, and paired A/B lift receipts).

use crate::rsi_repair_memory::{
    ArmTaskOutcome, BatchRetrievalReport, BatchRetrievalRequest, ExclusionSet, FingerprintSha256,
    MemoryAbLiftReceipt, MemoryArm, PairedAbEvaluationInput, PairedTaskArmOutcomes, PatternSplit,
    RepairErrorCode, RepairMemoryError, RepairPatternEntry, RepairPatternStore, RepairQuery,
    MAX_STORE_ENTRIES, RSI_REPAIR_MEMORY_SUITE_ID,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NegativeControlCheck {
    pub control_id: String,
    pub expected_error_code: String,
    pub observed_error_code: String,
    pub passed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RsiRepairMemoryBenchmarkSuite {
    pub id: String,
    pub generation_tag: String,
    pub top_k: usize,
    pub shuffle_seed: u64,
    pub exclusions: ExclusionSet,
    pub dev_entries: Vec<RepairPatternEntry>,
    pub eval_queries: Vec<RepairQuery>,
    pub primary_ab_input: PairedAbEvaluationInput,
    pub confounded_control_input: PairedAbEvaluationInput,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RsiRepairMemoryBenchmarkReport {
    pub suite_id: String,
    pub generation_tag: String,
    pub store_entry_count: usize,
    pub store_digest_sha256: String,
    pub exclusions_digest_sha256: String,
    pub retrieval_by_arm: Vec<BatchRetrievalReport>,
    pub primary_ab_receipt: MemoryAbLiftReceipt,
    pub confounded_control_receipt: MemoryAbLiftReceipt,
    pub negative_controls: Vec<NegativeControlCheck>,
    pub all_controls_passed: bool,
}

fn fp(seed: &str) -> FingerprintSha256 {
    FingerprintSha256::from_bytes(seed.as_bytes())
}

#[must_use]
pub fn default_rsi_repair_memory_suite() -> RsiRepairMemoryBenchmarkSuite {
    let mut exclusions = ExclusionSet::new();
    for i in 0..12usize {
        let _ = exclusions.add_fingerprint(fp(&format!("eval-swarm-fp-{i:02}")));
        let _ = exclusions.add_task_id(format!("eval-ssa-{i:03}"));
    }
    let _ = exclusions.add_fingerprint(fp("lockbox-sealed-fp-00"));
    let _ = exclusions.add_task_id("lockbox-ssa-000".into());
    let _ = exclusions.add_family("lockbox_private_family".into());

    let dev_entries = vec![
        RepairPatternEntry {
            entry_id: "pat-dev-001".into(),
            source_task_id: "dev-ssa-001".into(),
            split: PatternSplit::DevSelfRecovery,
            family: "ssa_noncomm_sub_order".into(),
            content_fingerprint: fp("dev-ssa-fp-001"),
            alpha_ssa_fingerprint: Some(fp("dev-ssa-alpha-001")),
            bug_signature: "i64.sub operand_order_swap noncomm_diff".into(),
            error_code: RepairErrorCode::SsaPublicFail,
            counterexample_pattern: "bv64_mismatch sign_inversion negated_output".into(),
            repair_pattern: "replace i64.sub %rhs, %lhs -> i64.sub %lhs, %rhs".into(),
            verified_public_and_hidden: true,
            generation_tag: "G1".into(),
        },
        RepairPatternEntry {
            entry_id: "pat-dev-002".into(),
            source_task_id: "dev-ssa-002".into(),
            split: PatternSplit::DevSelfRecovery,
            family: "ssa_ashr_vs_lshr".into(),
            content_fingerprint: fp("dev-ssa-fp-002"),
            alpha_ssa_fingerprint: Some(fp("dev-ssa-alpha-002")),
            bug_signature: "i64.lshr signed_shift_mismatch i64.ashr".into(),
            error_code: RepairErrorCode::SsaHiddenFail,
            counterexample_pattern: "negative_input_high_bit_zero_fill sign_extension".into(),
            repair_pattern: "replace i64.lshr -> i64.ashr for signed arithmetic right shift".into(),
            verified_public_and_hidden: true,
            generation_tag: "G1".into(),
        },
        RepairPatternEntry {
            entry_id: "pat-dev-003".into(),
            source_task_id: "dev-ssa-003".into(),
            split: PatternSplit::DevSelfRecovery,
            family: "ssa_ult_vs_lt_select".into(),
            content_fingerprint: fp("dev-ssa-fp-003"),
            alpha_ssa_fingerprint: Some(fp("dev-ssa-alpha-003")),
            bug_signature: "i64.lt unsigned_compare_mismatch i64.ult i64.select".into(),
            error_code: RepairErrorCode::SsaPublicFail,
            counterexample_pattern: "negative_operand_select_branch_flip unsigned_ordering".into(),
            repair_pattern: "replace i64.lt -> i64.ult before i64.select".into(),
            verified_public_and_hidden: true,
            generation_tag: "G1".into(),
        },
        RepairPatternEntry {
            entry_id: "pat-dev-004".into(),
            source_task_id: "dev-ssa-004".into(),
            split: PatternSplit::DevBootstrap,
            family: "ssa_shift_dir_pack".into(),
            content_fingerprint: fp("dev-ssa-fp-004"),
            alpha_ssa_fingerprint: Some(fp("dev-ssa-alpha-004")),
            bug_signature: "i64.shr shift_direction_inverted i64.shl mask_pack".into(),
            error_code: RepairErrorCode::SsaPublicFail,
            counterexample_pattern: "bv64_mismatch low_bits_dropped shift_left_expected".into(),
            repair_pattern: "replace i64.shr -> i64.shl on packed lane".into(),
            verified_public_and_hidden: true,
            generation_tag: "G0*".into(),
        },
        RepairPatternEntry {
            entry_id: "pat-dev-005".into(),
            source_task_id: "dev-ssa-005".into(),
            split: PatternSplit::DevSelfRecovery,
            family: "ssa_select_branch_swap".into(),
            content_fingerprint: fp("dev-ssa-fp-005"),
            alpha_ssa_fingerprint: Some(fp("dev-ssa-alpha-005")),
            bug_signature: "i64.select then_else_swapped i64.eq".into(),
            error_code: RepairErrorCode::SsaPublicFail,
            counterexample_pattern: "bv64_mismatch eq_branch_inverted select_order".into(),
            repair_pattern: "swap second and third operands of i64.select %cond, %else, %then"
                .into(),
            verified_public_and_hidden: true,
            generation_tag: "G1".into(),
        },
        RepairPatternEntry {
            entry_id: "pat-dev-006".into(),
            source_task_id: "dev-ssa-006".into(),
            split: PatternSplit::DevMined,
            family: "ssa_redef_register".into(),
            content_fingerprint: fp("dev-ssa-fp-006"),
            alpha_ssa_fingerprint: Some(fp("dev-ssa-alpha-006")),
            bug_signature: "duplicate_ssa_register_redef ssa_single_assignment".into(),
            error_code: RepairErrorCode::SsaRedef,
            counterexample_pattern: "register_redefined_twice syntax_ssa_check".into(),
            repair_pattern: "rename second definition to fresh register %t_fix and update uses"
                .into(),
            verified_public_and_hidden: true,
            generation_tag: "G1".into(),
        },
        RepairPatternEntry {
            entry_id: "pat-dev-007".into(),
            source_task_id: "dev-ssa-007".into(),
            split: PatternSplit::DevMined,
            family: "ssa_undef_operand".into(),
            content_fingerprint: fp("dev-ssa-fp-007"),
            alpha_ssa_fingerprint: Some(fp("dev-ssa-alpha-007")),
            bug_signature: "undefined_register_reference typo_var_name".into(),
            error_code: RepairErrorCode::SsaUndefVar,
            counterexample_pattern: "undef_var_before_use verifier_static_check".into(),
            repair_pattern: "bind operand to live preceding SSA register in scope".into(),
            verified_public_and_hidden: true,
            generation_tag: "G1".into(),
        },
        RepairPatternEntry {
            entry_id: "pat-dev-008".into(),
            source_task_id: "dev-ssa-008".into(),
            split: PatternSplit::DevBootstrap,
            family: "ssa_missing_ret_tail".into(),
            content_fingerprint: fp("dev-ssa-fp-008"),
            alpha_ssa_fingerprint: Some(fp("dev-ssa-alpha-008")),
            bug_signature: "missing_ret_terminator truncated_function_body".into(),
            error_code: RepairErrorCode::SsaMissingRet,
            counterexample_pattern: "function_end_without_ret static_parse_check".into(),
            repair_pattern: "append `ret %out` before closing brace".into(),
            verified_public_and_hidden: true,
            generation_tag: "G0*".into(),
        },
    ];

    let eval_queries = vec![
        RepairQuery {
            query_task_id: "eval-ssa-000".into(),
            query_fingerprint: Some(fp("eval-swarm-fp-00")),
            bug_signature: "i64.lt unsigned_compare_mismatch i64.select".into(),
            error_code: RepairErrorCode::SsaPublicFail,
            counterexample_pattern: "negative_operand_select_branch_flip unsigned_ordering".into(),
            family_hint: Some("eval_unsigned_clamp_sel".into()),
        },
        RepairQuery {
            query_task_id: "eval-ssa-001".into(),
            query_fingerprint: Some(fp("eval-swarm-fp-01")),
            bug_signature: "i64.lshr signed_shift_mismatch i64.ashr".into(),
            error_code: RepairErrorCode::SsaHiddenFail,
            counterexample_pattern: "negative_input_high_bit_zero_fill sign_extension".into(),
            family_hint: Some("eval_ashr_sign_fold".into()),
        },
        RepairQuery {
            query_task_id: "eval-ssa-002".into(),
            query_fingerprint: Some(fp("eval-swarm-fp-02")),
            bug_signature: "i64.sub operand_order_swap noncomm_diff".into(),
            error_code: RepairErrorCode::SsaPublicFail,
            counterexample_pattern: "bv64_mismatch sign_inversion".into(),
            family_hint: Some("eval_sub_order".into()),
        },
        RepairQuery {
            query_task_id: "eval-ssa-003".into(),
            query_fingerprint: Some(fp("eval-swarm-fp-03")),
            bug_signature: "i64.shr shift_direction_inverted mask_pack".into(),
            error_code: RepairErrorCode::SsaPublicFail,
            counterexample_pattern: "bv64_mismatch low_bits_dropped".into(),
            family_hint: Some("eval_shift_pack".into()),
        },
    ];

    let mut primary_records = Vec::with_capacity(12);
    let mut confounded_records = Vec::with_capacity(12);
    for idx in 0..12usize {
        let task_id = format!("eval-ssa-{idx:03}");
        let task_fp = fp(&format!("eval-swarm-fp-{idx:02}"));
        let active_pat = format!("pat-dev-{:03}", (idx % 8) + 1);
        let placebo_pat = format!("pat-dev-{:03}", ((idx + 4) % 8) + 1);

        // Primary: None passes 4/12, Placebo passes 4/12, Active passes 10/12 (6-0 lift over both).
        let none_pass = idx < 4;
        let placebo_pass = idx < 4;
        let active_pass = idx < 10;

        primary_records.push(PairedTaskArmOutcomes {
            task_id: task_id.clone(),
            task_fingerprint: task_fp.clone(),
            active: ArmTaskOutcome {
                passed: active_pass,
                public_passed: active_pass,
                hidden_passed: active_pass,
                retrieved_entry_ids: vec![active_pat.clone()],
                memory_context_bytes: 168,
                hidden_leak_detected: false,
            },
            placebo_shuffled: ArmTaskOutcome {
                passed: placebo_pass,
                public_passed: placebo_pass,
                hidden_passed: placebo_pass,
                retrieved_entry_ids: vec![placebo_pat.clone()],
                memory_context_bytes: 168,
                hidden_leak_detected: false,
            },
            none: ArmTaskOutcome {
                passed: none_pass,
                public_passed: none_pass,
                hidden_passed: none_pass,
                retrieved_entry_ids: Vec::new(),
                memory_context_bytes: 0,
                hidden_leak_detected: false,
            },
        });

        // Confounded control: Both Active and Placebo pass 8/12 while None passes 4/12.
        let conf_pass = idx < 8;
        confounded_records.push(PairedTaskArmOutcomes {
            task_id,
            task_fingerprint: task_fp,
            active: ArmTaskOutcome {
                passed: conf_pass,
                public_passed: conf_pass,
                hidden_passed: conf_pass,
                retrieved_entry_ids: vec![active_pat],
                memory_context_bytes: 168,
                hidden_leak_detected: false,
            },
            placebo_shuffled: ArmTaskOutcome {
                passed: conf_pass,
                public_passed: conf_pass,
                hidden_passed: conf_pass,
                retrieved_entry_ids: vec![placebo_pat],
                memory_context_bytes: 168,
                hidden_leak_detected: false,
            },
            none: ArmTaskOutcome {
                passed: none_pass,
                public_passed: none_pass,
                hidden_passed: none_pass,
                retrieved_entry_ids: Vec::new(),
                memory_context_bytes: 0,
                hidden_leak_detected: false,
            },
        });
    }

    RsiRepairMemoryBenchmarkSuite {
        id: RSI_REPAIR_MEMORY_SUITE_ID.into(),
        generation_tag: "G1".into(),
        top_k: 2,
        shuffle_seed: 20_261_203,
        exclusions,
        dev_entries,
        eval_queries,
        primary_ab_input: PairedAbEvaluationInput {
            experiment_id: "nemotron-g1-memory-ab-primary".into(),
            generation_tag: "G1".into(),
            eval_split: PatternSplit::EvalSwarm,
            records: primary_records,
        },
        confounded_control_input: PairedAbEvaluationInput {
            experiment_id: "nemotron-g1-memory-ab-placebo-confound-control".into(),
            generation_tag: "G1".into(),
            eval_split: PatternSplit::EvalSwarm,
            records: confounded_records,
        },
    }
}

fn check_negative_control(
    control_id: &str,
    expected_code: &str,
    res: Result<(), RepairMemoryError>,
) -> NegativeControlCheck {
    let observed = match res {
        Ok(()) => "UNEXPECTED_OK".to_string(),
        Err(err) => err.error_code().to_string(),
    };
    let passed = observed == expected_code;
    NegativeControlCheck {
        control_id: control_id.into(),
        expected_error_code: expected_code.into(),
        observed_error_code: observed,
        passed,
    }
}

pub fn evaluate_rsi_repair_memory_benchmark(
    suite: &RsiRepairMemoryBenchmarkSuite,
) -> Result<RsiRepairMemoryBenchmarkReport, RepairMemoryError> {
    let mut store = RepairPatternStore::new(MAX_STORE_ENTRIES, suite.exclusions.clone())?;
    for entry in &suite.dev_entries {
        store.insert(entry.clone())?;
    }

    let mut retrieval_by_arm = Vec::with_capacity(MemoryArm::ALL.len());
    for arm in MemoryArm::ALL {
        let req = BatchRetrievalRequest {
            arm,
            top_k: suite.top_k,
            shuffle_seed: suite.shuffle_seed,
            queries: suite.eval_queries.clone(),
        };
        retrieval_by_arm.push(store.evaluate_batch_retrieval(&req)?);
    }

    let primary_ab_receipt = store.evaluate_paired_ab_lift(&suite.primary_ab_input)?;
    let confounded_control_receipt =
        store.evaluate_paired_ab_lift(&suite.confounded_control_input)?;

    // Run explicit fail-closed negative controls on a cloned store.
    let mut probe = store.clone();
    let non_dev = RepairPatternEntry {
        entry_id: "neg-non-dev".into(),
        source_task_id: "dev-clean-999".into(),
        split: PatternSplit::Lockbox,
        family: "fam_clean".into(),
        content_fingerprint: fp("neg-non-dev-fp"),
        alpha_ssa_fingerprint: None,
        bug_signature: "i64.sub swap".into(),
        error_code: RepairErrorCode::SsaPublicFail,
        counterexample_pattern: "bv64_mismatch".into(),
        repair_pattern: "swap operands".into(),
        verified_public_and_hidden: true,
        generation_tag: "G1".into(),
    };
    let fp_overlap = RepairPatternEntry {
        entry_id: "neg-fp-overlap".into(),
        source_task_id: "dev-disguised-999".into(),
        split: PatternSplit::DevSelfRecovery,
        family: "fam_disguised".into(),
        content_fingerprint: fp("eval-swarm-fp-00"),
        alpha_ssa_fingerprint: None,
        bug_signature: "i64.lt swap".into(),
        error_code: RepairErrorCode::SsaPublicFail,
        counterexample_pattern: "bv64_mismatch".into(),
        repair_pattern: "use i64.ult".into(),
        verified_public_and_hidden: true,
        generation_tag: "G1".into(),
    };
    let hidden_leak = RepairPatternEntry {
        entry_id: "neg-hidden-leak".into(),
        source_task_id: "dev-leak-999".into(),
        split: PatternSplit::DevSelfRecovery,
        family: "fam_leak".into(),
        content_fingerprint: fp("neg-hidden-leak-fp"),
        alpha_ssa_fingerprint: None,
        bug_signature: "i64.ashr shift".into(),
        error_code: RepairErrorCode::SsaHiddenFail,
        counterexample_pattern: "hidden_expected=-42".into(),
        repair_pattern: "use i64.ashr".into(),
        verified_public_and_hidden: true,
        generation_tag: "G1".into(),
    };
    let unverified = RepairPatternEntry {
        entry_id: "neg-unverified".into(),
        source_task_id: "dev-unverified-999".into(),
        split: PatternSplit::DevSelfRecovery,
        family: "fam_unverified".into(),
        content_fingerprint: fp("neg-unverified-fp"),
        alpha_ssa_fingerprint: None,
        bug_signature: "i64.add mismatch".into(),
        error_code: RepairErrorCode::SsaPublicFail,
        counterexample_pattern: "bv64_mismatch".into(),
        repair_pattern: "replace i64.sub -> i64.add".into(),
        verified_public_and_hidden: false,
        generation_tag: "G1".into(),
    };

    let negative_controls = vec![
        check_negative_control(
            "reject_lockbox_split_insert",
            "E_MEM_NON_DEV_SPLIT",
            probe.insert(non_dev),
        ),
        check_negative_control(
            "reject_eval_fingerprint_overlap",
            "E_MEM_OVERLAP_FINGERPRINT",
            probe.insert(fp_overlap),
        ),
        check_negative_control(
            "reject_hidden_oracle_leakage",
            "E_MEM_HIDDEN_LEAKAGE",
            probe.insert(hidden_leak),
        ),
        check_negative_control(
            "reject_unverified_recovery",
            "E_MEM_UNVERIFIED_ENTRY",
            probe.insert(unverified),
        ),
    ];
    let all_controls_passed = negative_controls.iter().all(|c| c.passed);

    Ok(RsiRepairMemoryBenchmarkReport {
        suite_id: suite.id.clone(),
        generation_tag: suite.generation_tag.clone(),
        store_entry_count: store.len(),
        store_digest_sha256: store.store_digest_sha256(),
        exclusions_digest_sha256: store.exclusions().seal_sha256(),
        retrieval_by_arm,
        primary_ab_receipt,
        confounded_control_receipt,
        negative_controls,
        all_controls_passed,
    })
}
