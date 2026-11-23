use memory_lab::run_binding::{
    build_clean_reference_run, check_comparison_compatibility, evaluate_run_binding_suite,
    verify_retained_run, BindingStatus, ComponentIdentity, IdentityStatus, PreparationState,
    SourceRevisionBinding, SourceRevisionStatus, TelemetryValue,
};
use memory_lab::sha256::sha256_hex;
use memory_lab::Count;

#[test]
fn sha256_matches_nist_fips_180_4_test_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    let one_million_a = vec![b'a'; 1_000_000];
    assert_eq!(
        sha256_hex(&one_million_a),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

#[test]
fn canonical_run_binding_suite_passes_all_verification_and_compatibility_controls() {
    let report = evaluate_run_binding_suite();
    assert_eq!(
        report.verification_accuracy,
        Count {
            hits: report.scenarios.len(),
            total: report.scenarios.len()
        }
    );
    assert_eq!(
        report.compatibility_accuracy,
        Count {
            hits: report.compatibility_checks.len(),
            total: report.compatibility_checks.len()
        }
    );
    let clean = report
        .scenarios
        .iter()
        .find(|s| s.scenario_id == "clean-pinned-pass")
        .unwrap();
    assert_eq!(
        clean.verification.status,
        BindingStatus::VerifiedCleanPinned
    );
    assert!(clean.verification.clean_pinned);
    assert!(clean.verification.has_unavailable_telemetry);
    assert!(clean.verification.has_observed_zero_telemetry);
    assert_eq!(clean.verification.cost_per_accepted_outcome, Some((27, 3)));
}

#[test]
fn tamper_pinning_hygiene_and_telemetry_boundaries_are_enforced() {
    // 1. Source digest mismatch is detected offline.
    let mut bad_src =
        build_clean_reference_run("bad-src", PreparationState::Cold, "logical-e2e-v1");
    bad_src
        .source_file_bytes
        .insert("src/lib.rs".into(), b"// modified source bytes\n".to_vec());
    let v_src = verify_retained_run(&bad_src);
    assert_eq!(v_src.status, BindingStatus::RejectedTampered);
    assert!(v_src
        .findings
        .iter()
        .any(|f| f.code == "source_digest_mismatch"));

    // 2. Non-empty COMPLETE marker is rejected as tampered.
    let mut bad_complete =
        build_clean_reference_run("bad-complete", PreparationState::Cold, "logical-e2e-v1");
    bad_complete.complete_marker_bytes = Some(b"not-empty".to_vec());
    let v_comp = verify_retained_run(&bad_complete);
    assert_eq!(v_comp.status, BindingStatus::RejectedTampered);
    assert!(!v_comp.complete_marker_valid);

    // 3. Credential leak and path traversal are rejected by hygiene gate.
    let mut cred_leak =
        build_clean_reference_run("cred-leak", PreparationState::Cold, "logical-e2e-v1");
    cred_leak.manifest.policy_config.canonical_payload = "auth=Bearer supersecret".into();
    let v_cred = verify_retained_run(&cred_leak);
    assert_eq!(v_cred.status, BindingStatus::RejectedHygiene);
    assert!(v_cred.findings.iter().any(|f| f.code == "credential_leak"));

    let mut path_trav =
        build_clean_reference_run("path-trav", PreparationState::Cold, "logical-e2e-v1");
    path_trav.manifest.artifacts[0].relative_path = "../escape.json".into();
    let v_trav = verify_retained_run(&path_trav);
    assert_eq!(v_trav.status, BindingStatus::RejectedHygiene);

    // 3b. Hygiene check also catches leaks inside revision/commit metadata fields.
    let mut rev_leak =
        build_clean_reference_run("rev-leak", PreparationState::Cold, "logical-e2e-v1");
    rev_leak.manifest.backend.revision = Some("/home/user/private-build".into());
    let v_rev = verify_retained_run(&rev_leak);
    assert_eq!(v_rev.status, BindingStatus::RejectedHygiene);
    assert!(v_rev.findings.iter().any(|f| f.code == "host_path_leak"));

    // 4. Unknown source revision cannot masquerade as clean pinned, and zero accepted
    //    outcomes yields None cost_per_accepted_outcome (never fabricated 0).
    let mut unpinned =
        build_clean_reference_run("unpinned", PreparationState::Cold, "logical-e2e-v1");
    unpinned.manifest.source_revision = SourceRevisionBinding {
        commit: None,
        dirty_worktree: None,
        status: SourceRevisionStatus::Unknown,
    };
    unpinned.manifest.adapter = ComponentIdentity {
        name: "mystery".into(),
        revision: None,
        status: IdentityStatus::Unknown,
    };
    unpinned.manifest.cost_accounting.accepted_outcomes = 0;
    let v_unp = verify_retained_run(&unpinned);
    assert_eq!(v_unp.status, BindingStatus::VerifiedUnpinnedOrDirty);
    assert!(!v_unp.clean_pinned);
    assert_eq!(v_unp.cost_per_accepted_outcome, None);

    // 5. Cold vs warm comparison is blocked even when both are clean pinned.
    let cold = build_clean_reference_run("cold", PreparationState::Cold, "logical-e2e-v1");
    let warm = build_clean_reference_run("warm", PreparationState::Warm, "logical-e2e-v1");
    let compat = check_comparison_compatibility(
        &cold,
        &verify_retained_run(&cold),
        &warm,
        &verify_retained_run(&warm),
    );
    assert!(!compat.compatible);
    assert!(compat
        .blocking_reasons
        .iter()
        .any(|r| r.contains("preparation_state mismatch")));

    // 6. Verify TelemetryValue Observed(0) != Unavailable.
    assert_ne!(
        TelemetryValue::Observed {
            value: 0,
            unit: "tokens".into(),
            method: "model_free".into()
        },
        TelemetryValue::Unavailable {
            reason: "unmeasured".into()
        }
    );
}
