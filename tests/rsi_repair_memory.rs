use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use memory_lab::rsi_repair_memory::{
    exact_mcnemar_one_sided_millionths, ArmTaskOutcome, ExclusionSet, FingerprintSha256,
    LeakageKind, MemoryArm, MemoryLiftVerdict, PairedAbEvaluationInput, PairedTaskArmOutcomes,
    PatternSplit, RepairErrorCode, RepairMemoryError, RepairPatternEntry, RepairPatternStore,
    RepairQuery, MAX_STORE_ENTRIES, REPAIR_MEMORY_AB_INPUT_SCHEMA,
    REPAIR_MEMORY_RETRIEVAL_REQUEST_SCHEMA,
};
use memory_lab::rsi_repair_memory_fixture::{
    default_rsi_repair_memory_suite, evaluate_rsi_repair_memory_benchmark,
};
use memory_lab::sha256::sha256_hex;

fn fresh_path() -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "memory-lab-rsi-repair-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ))
}

fn fp(seed: &str) -> FingerprintSha256 {
    FingerprintSha256::from_bytes(seed.as_bytes())
}

fn sample_entry(id: &str, task_id: &str, fp_seed: &str) -> RepairPatternEntry {
    RepairPatternEntry {
        entry_id: id.into(),
        source_task_id: task_id.into(),
        split: PatternSplit::DevSelfRecovery,
        family: format!("fam_{id}"),
        content_fingerprint: fp(fp_seed),
        alpha_ssa_fingerprint: Some(fp(&format!("alpha-{fp_seed}"))),
        bug_signature: "i64.sub operand_order_swap".into(),
        error_code: RepairErrorCode::SsaPublicFail,
        counterexample_pattern: "bv64_mismatch sign_inversion".into(),
        repair_pattern: "replace i64.sub %rhs, %lhs -> i64.sub %lhs, %rhs".into(),
        verified_public_and_hidden: true,
        generation_tag: "G1".into(),
    }
}

fn verify_sealed_json(raw: &str) -> bool {
    let trimmed = raw.trim_end_matches('\n');
    let Some(idx) = trimmed.rfind(",\"receipt_sha256\":\"") else {
        return false;
    };
    let tail = &trimmed[idx + ",\"receipt_sha256\":\"".len()..];
    let Some(expected_sha) = tail.strip_suffix("\"}") else {
        return false;
    };
    if expected_sha.len() != 64 {
        return false;
    }
    let body = format!("{}}}", &trimmed[..idx]);
    sha256_hex(body.as_bytes()) == expected_sha
}

#[test]
fn store_enforces_dev_only_zero_overlap_verification_hygiene_and_bounds() {
    let mut exclusions = ExclusionSet::new();
    exclusions.add_fingerprint(fp("eval-fp-01")).unwrap();
    exclusions.add_fingerprint(fp("alpha-eval-02")).unwrap();
    exclusions.add_task_id("eval-ssa-003".into()).unwrap();
    exclusions
        .add_family("lockbox_secret_family".into())
        .unwrap();

    let mut store = RepairPatternStore::new(2, exclusions).unwrap();

    // Non-DEV split rejected fail-closed.
    let mut non_dev = sample_entry("e-non-dev", "dev-001", "clean-fp-1");
    non_dev.split = PatternSplit::EvalSwarm;
    assert_eq!(
        store.insert(non_dev).unwrap_err().error_code(),
        "E_MEM_NON_DEV_SPLIT"
    );

    // Content fingerprint overlap rejected.
    let fp_leak = sample_entry("e-fp-leak", "dev-002", "eval-fp-01");
    assert_eq!(
        store.insert(fp_leak).unwrap_err().error_code(),
        "E_MEM_OVERLAP_FINGERPRINT"
    );

    // Alpha-SSA fingerprint overlap rejected (catches alpha-renamed duplicates!).
    let mut alpha_leak = sample_entry("e-alpha-leak", "dev-003", "clean-fp-3");
    alpha_leak.alpha_ssa_fingerprint = Some(fp("alpha-eval-02"));
    assert_eq!(
        store.insert(alpha_leak).unwrap_err().error_code(),
        "E_MEM_OVERLAP_FINGERPRINT"
    );

    // Task ID overlap rejected.
    let tid_leak = sample_entry("e-tid-leak", "eval-ssa-003", "clean-fp-4");
    assert_eq!(
        store.insert(tid_leak).unwrap_err().error_code(),
        "E_MEM_OVERLAP_TASK_ID"
    );

    // Excluded family overlap rejected.
    let mut fam_leak = sample_entry("e-fam-leak", "dev-005", "clean-fp-5");
    fam_leak.family = "lockbox_secret_family".into();
    assert_eq!(
        store.insert(fam_leak).unwrap_err().error_code(),
        "E_MEM_OVERLAP_FAMILY"
    );

    // Hidden-test leakage rejected.
    let mut hidden_leak = sample_entry("e-hidden", "dev-006", "clean-fp-6");
    hidden_leak.counterexample_pattern = "hidden_expected=999".into();
    assert_eq!(
        store.insert(hidden_leak).unwrap_err().error_code(),
        "E_MEM_HIDDEN_LEAKAGE"
    );

    // Host-path / think-tag leakage rejected.
    let mut host_leak = sample_entry("e-host", "dev-007", "clean-fp-7");
    host_leak.repair_pattern = "load /home/user/secret.nssa".into();
    assert_eq!(
        store.insert(host_leak).unwrap_err().error_code(),
        "E_MEM_HYGIENE_LEAK"
    );

    // Unverified recovery rejected.
    let mut unverified = sample_entry("e-unver", "dev-008", "clean-fp-8");
    unverified.verified_public_and_hidden = false;
    assert_eq!(
        store.insert(unverified).unwrap_err().error_code(),
        "E_MEM_UNVERIFIED_ENTRY"
    );

    // Valid DEV entries insert cleanly up to capacity bound (2).
    store
        .insert(sample_entry("pat-1", "dev-100", "clean-fp-100"))
        .unwrap();
    // Duplicate ID rejected.
    assert_eq!(
        store
            .insert(sample_entry("pat-1", "dev-101", "clean-fp-101"))
            .unwrap_err()
            .error_code(),
        "E_MEM_DUPLICATE_ID"
    );
    store
        .insert(sample_entry("pat-2", "dev-102", "clean-fp-102"))
        .unwrap();
    // Capacity exceeded rejected.
    assert_eq!(
        store
            .insert(sample_entry("pat-3", "dev-103", "clean-fp-103"))
            .unwrap_err()
            .error_code(),
        "E_MEM_CAPACITY_EXCEEDED"
    );

    // Retroactive exclusion registration fails closed if already-stored entry collides.
    assert_eq!(
        store
            .register_exclusion_fingerprint(fp("clean-fp-100"))
            .unwrap_err()
            .error_code(),
        "E_MEM_OVERLAP_FINGERPRINT"
    );
    assert_eq!(
        store
            .register_exclusion_task_id("dev-102".into())
            .unwrap_err()
            .error_code(),
        "E_MEM_OVERLAP_TASK_ID"
    );
}

#[test]
fn retrieval_arms_active_placebo_none_are_deterministic_and_disjoint() {
    let suite = default_rsi_repair_memory_suite();
    let mut store = RepairPatternStore::new(MAX_STORE_ENTRIES, suite.exclusions.clone()).unwrap();
    for entry in &suite.dev_entries {
        store.insert(entry.clone()).unwrap();
    }

    let query = &suite.eval_queries[0]; // eval-ssa-000: i64.lt unsigned_compare_mismatch i64.select
    let active_1 = store.retrieve(query, MemoryArm::Active, 2, 42).unwrap();
    let active_2 = store.retrieve(query, MemoryArm::Active, 2, 9999).unwrap();
    // Active ignores shuffle_seed and ranks pat-dev-003 (#1) deterministically.
    assert_eq!(active_1.hits, active_2.hits);
    assert_eq!(active_1.hits.len(), 2);
    assert_eq!(active_1.hits[0].entry_id, "pat-dev-003");
    assert!(active_1.hits[0].score_milli >= 800);

    // PlaceboShuffled returns exact matched-k count (2), deterministic for same seed,
    // and 100% disjoint from Active hits!
    let placebo_a = store
        .retrieve(query, MemoryArm::PlaceboShuffled, 2, 42)
        .unwrap();
    let placebo_b = store
        .retrieve(query, MemoryArm::PlaceboShuffled, 2, 42)
        .unwrap();
    assert_eq!(placebo_a, placebo_b);
    assert_eq!(placebo_a.hits.len(), active_1.hits.len());
    assert!(placebo_a.placebo_disjoint_from_active);
    assert_eq!(placebo_a.placebo_overlap_with_active, 0);
    for p_hit in &placebo_a.hits {
        assert!(
            active_1.hits.iter().all(|a| a.entry_id != p_hit.entry_id),
            "placebo hit {} overlapped with active",
            p_hit.entry_id
        );
    }

    // None arm returns 0 hits and 0 context bytes.
    let none_out = store.retrieve(query, MemoryArm::None, 2, 42).unwrap();
    assert!(none_out.hits.is_empty());
    assert_eq!(none_out.context_bytes, 0);

    // Belt-and-suspenders self-leak block when query fingerprint matches a stored entry.
    let self_query = RepairQuery {
        query_task_id: "eval-probe-self".into(),
        query_fingerprint: Some(fp("dev-ssa-fp-003")),
        bug_signature: "i64.lt unsigned_compare_mismatch i64.select".into(),
        error_code: RepairErrorCode::SsaPublicFail,
        counterexample_pattern: "negative_operand_select_branch_flip unsigned_ordering".into(),
        family_hint: None,
    };
    let blocked = store
        .retrieve(&self_query, MemoryArm::Active, 2, 42)
        .unwrap();
    assert_eq!(blocked.self_leak_blocked_count, 1);
    assert!(blocked.hits.iter().all(|h| h.entry_id != "pat-dev-003"));

    // Query containing hidden-test leakage marker is rejected fail-closed.
    let bad_query = RepairQuery {
        query_task_id: "eval-bad-q".into(),
        query_fingerprint: None,
        bug_signature: "hidden_vectors_leak".into(),
        error_code: RepairErrorCode::SsaPublicFail,
        counterexample_pattern: "bv64_mismatch".into(),
        family_hint: None,
    };
    assert!(matches!(
        store.retrieve(&bad_query, MemoryArm::Active, 2, 42),
        Err(RepairMemoryError::HiddenLeakageDetected { .. })
    ));
}

#[test]
fn exact_mcnemar_binomial_p_values_match_known_exact_values_without_overflow() {
    assert_eq!(exact_mcnemar_one_sided_millionths(0, 0), 1_000_000);
    assert_eq!(exact_mcnemar_one_sided_millionths(0, 5), 1_000_000);
    // 6 wins, 0 losses -> 1 / 64 = 0.015625 -> 15_625 millionths.
    assert_eq!(exact_mcnemar_one_sided_millionths(6, 0), 15_625);
    // 8 wins, 0 losses -> 1 / 256 = 0.00390625 -> 3_906 millionths.
    assert_eq!(exact_mcnemar_one_sided_millionths(8, 0), 3_906);
    // 10 wins, 0 losses -> 1 / 1024 = 0.0009765625 -> 977 millionths.
    assert_eq!(exact_mcnemar_one_sided_millionths(10, 0), 977);
    // 5 wins, 5 losses -> 638 / 1024 = 0.623046875 -> 623_047 millionths.
    assert_eq!(exact_mcnemar_one_sided_millionths(5, 5), 623_047);
    // Large n = 400 (200 vs 200): zero overflow in 640-bit integer arithmetic!
    let p_large = exact_mcnemar_one_sided_millionths(200, 200);
    assert!((500_000..=530_000).contains(&p_large), "got {p_large}");
}

#[test]
fn paired_ab_receipt_distinguishes_verified_lift_placebo_confound_and_leakage() {
    let suite = default_rsi_repair_memory_suite();
    let report = evaluate_rsi_repair_memory_benchmark(&suite).unwrap();
    assert!(report.all_controls_passed);
    assert_eq!(
        report.primary_ab_receipt.verdict,
        MemoryLiftVerdict::VerifiedMemoryLift
    );
    assert_eq!(report.primary_ab_receipt.active_vs_none.net_gain, 6);
    assert_eq!(report.primary_ab_receipt.active_vs_placebo.net_gain, 6);
    assert_eq!(
        report
            .primary_ab_receipt
            .active_vs_placebo
            .p_one_sided_millionths,
        15_625
    );
    assert_eq!(
        report.confounded_control_receipt.verdict,
        MemoryLiftVerdict::PlaceboConfounded
    );

    // Leakage test: eval task fingerprint collides with stored DEV entry + hidden leak + non-empty None arm.
    let mut store = RepairPatternStore::new(MAX_STORE_ENTRIES, suite.exclusions.clone()).unwrap();
    for entry in &suite.dev_entries {
        store.insert(entry.clone()).unwrap();
    }
    let poisoned = PairedAbEvaluationInput {
        experiment_id: "poisoned-ab".into(),
        generation_tag: "G1".into(),
        eval_split: PatternSplit::Lockbox,
        records: vec![PairedTaskArmOutcomes {
            task_id: "lb-001".into(),
            task_fingerprint: fp("dev-ssa-fp-001"), // collides with DEV store!
            active: ArmTaskOutcome {
                passed: true,
                public_passed: true,
                hidden_passed: true,
                retrieved_entry_ids: vec!["pat-dev-001".into()],
                memory_context_bytes: 120,
                hidden_leak_detected: true, // hidden leak!
            },
            placebo_shuffled: ArmTaskOutcome {
                passed: false,
                public_passed: false,
                hidden_passed: false,
                retrieved_entry_ids: vec!["nonexistent-entry".into()], // unknown ID!
                memory_context_bytes: 120,
                hidden_leak_detected: false,
            },
            none: ArmTaskOutcome {
                passed: false,
                public_passed: false,
                hidden_passed: false,
                retrieved_entry_ids: vec!["pat-dev-002".into()], // None arm must be empty!
                memory_context_bytes: 120,
                hidden_leak_detected: false,
            },
        }],
    };
    let receipt = store.evaluate_paired_ab_lift(&poisoned).unwrap();
    assert_eq!(receipt.verdict, MemoryLiftVerdict::FailClosedLeakage);
    assert!(!receipt.zero_overlap_verified);
    assert!(!receipt.zero_hidden_leak_verified);
    let kinds: Vec<LeakageKind> = receipt.leakage_violations.iter().map(|v| v.kind).collect();
    assert!(kinds.contains(&LeakageKind::EvalTaskFingerprintOverlap));
    assert!(kinds.contains(&LeakageKind::HiddenTestLeakage));
    assert!(kinds.contains(&LeakageKind::UnknownRetrievedEntry));
    assert!(kinds.contains(&LeakageKind::NonEmptyNoneArmRetrieval));
}

#[test]
fn cli_rsi_repair_memory_benchmark_is_byte_identical_sealed_and_refuses_overwrite() {
    let run1 = fresh_path();
    let run2 = fresh_path();
    for dir in [&run1, &run2] {
        let out = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args(["rsi-repair-memory-benchmark", "--out"])
            .arg(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "rsi-repair-memory-benchmark failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    for name in ["inputs.json", "results.json", "summary.md", "COMPLETE"] {
        let b1 = fs::read(run1.join(name)).unwrap();
        let b2 = fs::read(run2.join(name)).unwrap();
        assert_eq!(b1, b2, "mismatch in {name}");
        assert!(
            !String::from_utf8_lossy(&b1).contains("/home/"),
            "{name} leaked /home/ path"
        );
    }
    assert!(fs::read(run1.join("COMPLETE")).unwrap().is_empty());

    let results = fs::read_to_string(run1.join("results.json")).unwrap();
    assert!(verify_sealed_json(&results), "receipt_sha256 seal invalid");
    assert!(results.contains("\"verdict\":\"VERIFIED_MEMORY_LIFT\""));
    assert!(results.contains("\"verdict\":\"PLACEBO_CONFOUNDED\""));
    assert!(results.contains("\"all_controls_passed\":true"));

    // Tampering 1 byte invalidates receipt_sha256 seal.
    let tampered = results.replace("VERIFIED_MEMORY_LIFT", "TAMPERED_LIFT_VERDICT");
    assert!(!verify_sealed_json(&tampered));

    let overwrite = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["rsi-repair-memory-benchmark", "--out"])
        .arg(&run1)
        .output()
        .unwrap();
    assert!(!overwrite.status.success());

    fs::remove_dir_all(run1).unwrap();
    fs::remove_dir_all(run2).unwrap();
}

#[test]
fn cli_retrieve_and_ab_receipt_pass_clean_and_fail_closed_without_complete_on_leakage() {
    let req_clean = fresh_path().with_extension("json");
    let req_leak = fresh_path().with_extension("json");
    let dev_fp = fp("cli-dev-fp-1");
    let eval_fp = fp("cli-eval-fp-1");

    let clean_payload = format!(
        r#"{{
  "schema": "{REPAIR_MEMORY_RETRIEVAL_REQUEST_SCHEMA}",
  "exclusions": {{"fingerprints": ["{}"], "task_ids": ["eval-cli-001"], "families": []}},
  "entries": [{{
    "entry_id": "pat-cli-001",
    "source_task_id": "dev-cli-001",
    "split": "DEV_SELF_RECOVERY",
    "family": "ssa_sub_order",
    "content_fingerprint": "{}",
    "alpha_ssa_fingerprint": null,
    "bug_signature": "i64.sub operand_order_swap",
    "error_code": "E_SSA_PUBLIC_FAIL",
    "counterexample_pattern": "bv64_mismatch sign_inversion",
    "repair_pattern": "replace i64.sub %rhs, %lhs -> i64.sub %lhs, %rhs",
    "verified_public_and_hidden": true,
    "generation_tag": "G1"
  }}],
  "arm": "active",
  "top_k": 1,
  "shuffle_seed": 7,
  "queries": [{{
    "query_task_id": "eval-cli-001",
    "query_fingerprint": "{}",
    "bug_signature": "i64.sub operand_order_swap",
    "error_code": "E_SSA_PUBLIC_FAIL",
    "counterexample_pattern": "bv64_mismatch",
    "family_hint": null
  }}]
}}"#,
        eval_fp.as_str(),
        dev_fp.as_str(),
        eval_fp.as_str()
    );
    fs::write(&req_clean, &clean_payload).unwrap();

    // Overlap payload: store entry collides with excluded eval fingerprint!
    let leak_payload = clean_payload.replace(dev_fp.as_str(), eval_fp.as_str());
    fs::write(&req_leak, &leak_payload).unwrap();

    let out_ok = fresh_path();
    let res_ok = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["rsi-repair-memory-retrieve", "--input"])
        .arg(&req_clean)
        .arg("--out")
        .arg(&out_ok)
        .output()
        .unwrap();
    assert!(
        res_ok.status.success(),
        "{}",
        String::from_utf8_lossy(&res_ok.stderr)
    );
    assert!(out_ok.join("COMPLETE").is_file());
    let ok_json = fs::read_to_string(out_ok.join("results.json")).unwrap();
    assert!(verify_sealed_json(&ok_json));
    assert!(ok_json.contains("\"verdict\":\"PASS\""));
    assert!(ok_json.contains("\"entry_id\":\"pat-cli-001\""));

    let out_leak = fresh_path();
    let res_leak = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["rsi-repair-memory-retrieve", "--out"])
        .arg(&out_leak)
        .arg("--input")
        .arg(&req_leak)
        .output()
        .unwrap();
    assert!(!res_leak.status.success());
    assert!(!out_leak.join("COMPLETE").exists());
    let leak_json = fs::read_to_string(out_leak.join("results.json")).unwrap();
    assert!(verify_sealed_json(&leak_json));
    assert!(leak_json.contains("\"verdict\":\"FAIL_CLOSED_LEAKAGE\""));
    assert!(leak_json.contains("\"error_code\":\"E_MEM_OVERLAP_FINGERPRINT\""));

    // Paired A/B receipt CLI test (clean + fail-closed).
    let ab_file = fresh_path().with_extension("json");
    let ab_payload = format!(
        r#"{{
  "schema": "{REPAIR_MEMORY_AB_INPUT_SCHEMA}",
  "experiment_id": "cli-ab-test",
  "generation_tag": "G1",
  "eval_split": "EVAL_SWARM",
  "exclusions": {{"fingerprints": ["{}"], "task_ids": ["eval-cli-001"], "families": []}},
  "entries": [{{
    "entry_id": "pat-cli-001",
    "source_task_id": "dev-cli-001",
    "split": "DEV_SELF_RECOVERY",
    "family": "ssa_sub_order",
    "content_fingerprint": "{}",
    "alpha_ssa_fingerprint": null,
    "bug_signature": "i64.sub operand_order_swap",
    "error_code": "E_SSA_PUBLIC_FAIL",
    "counterexample_pattern": "bv64_mismatch sign_inversion",
    "repair_pattern": "replace i64.sub %rhs, %lhs -> i64.sub %lhs, %rhs",
    "verified_public_and_hidden": true,
    "generation_tag": "G1"
  }}],
  "records": [{{
    "task_id": "eval-cli-001",
    "task_fingerprint": "{}",
    "active": {{"passed": true, "public_passed": true, "hidden_passed": true, "retrieved_entry_ids": ["pat-cli-001"], "memory_context_bytes": 160, "hidden_leak_detected": false}},
    "placebo_shuffled": {{"passed": false, "public_passed": false, "hidden_passed": false, "retrieved_entry_ids": ["pat-cli-001"], "memory_context_bytes": 160, "hidden_leak_detected": false}},
    "none": {{"passed": false, "public_passed": false, "hidden_passed": false, "retrieved_entry_ids": [], "memory_context_bytes": 0, "hidden_leak_detected": false}}
  }}]
}}"#,
        eval_fp.as_str(),
        dev_fp.as_str(),
        eval_fp.as_str()
    );
    fs::write(&ab_file, &ab_payload).unwrap();

    let out_ab = fresh_path();
    let res_ab = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["rsi-repair-memory-ab-receipt", "--input"])
        .arg(&ab_file)
        .arg("--out")
        .arg(&out_ab)
        .output()
        .unwrap();
    assert!(
        res_ab.status.success(),
        "{}",
        String::from_utf8_lossy(&res_ab.stderr)
    );
    assert!(out_ab.join("COMPLETE").is_file());
    let ab_json = fs::read_to_string(out_ab.join("results.json")).unwrap();
    assert!(verify_sealed_json(&ab_json));
    assert!(ab_json.contains("\"verdict\":\"VERIFIED_MEMORY_LIFT\""));
    assert!(ab_json.contains("\"zero_overlap_verified\":true"));
    assert!(ab_json.contains("\"zero_hidden_leak_verified\":true"));

    fs::remove_file(req_clean).unwrap();
    fs::remove_file(req_leak).unwrap();
    fs::remove_file(ab_file).unwrap();
    fs::remove_dir_all(out_ok).unwrap();
    fs::remove_dir_all(out_leak).unwrap();
    fs::remove_dir_all(out_ab).unwrap();
}
