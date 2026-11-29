use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use memory_lab::erratum::{ErratumAnswer, ErratumMemoryAdapter};
use memory_lab::erratum_adapters::{DirectRetractionOnly, LineageRetractionSupersession};
use memory_lab::erratum_fixture::{rsi_parity_erratum, RSI_PARITY_ERRATUM_SUITE_ID};
use memory_lab::transcript::ADAPTER_TRANSCRIPT_SCHEMA;

fn fresh_path() -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "memory-lab-cli-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ))
}

fn render_synthetic_transcript_json(
    name: &str,
    mut adapter: Box<dyn ErratumMemoryAdapter>,
) -> String {
    let suite = rsi_parity_erratum();
    let mut rows = Vec::new();
    for cp in &suite.checkpoints {
        for ev in &cp.events {
            adapter.observe(ev);
        }
        for q in &cp.queries {
            let ans = match adapter.query(q) {
                ErratumAnswer::Unknown => "{\"status\":\"unknown\"}".into(),
                ErratumAnswer::Active { value, provenance } => {
                    let prov: Vec<_> = provenance.iter().map(|s| format!("\"{s}\"")).collect();
                    format!(
                        "{{\"status\":\"active\",\"value\":\"{value}\",\"provenance\":[{}]}}",
                        prov.join(",")
                    )
                }
                ErratumAnswer::RetractedAbstain {
                    erratum_status,
                    retracted_ids,
                } => {
                    let ids: Vec<_> = retracted_ids.iter().map(|s| format!("\"{s}\"")).collect();
                    format!(
                        "{{\"status\":\"retracted_abstain\",\"erratum_status\":\"{erratum_status}\",\"retracted_ids\":[{}]}}",
                        ids.join(",")
                    )
                }
                ErratumAnswer::Conflict { values, provenance } => {
                    let vals: Vec<_> = values.iter().map(|s| format!("\"{s}\"")).collect();
                    let prov: Vec<_> = provenance.iter().map(|s| format!("\"{s}\"")).collect();
                    format!(
                        "{{\"status\":\"conflict\",\"values\":[{}],\"provenance\":[{}]}}",
                        vals.join(","),
                        prov.join(",")
                    )
                }
            };
            rows.push(format!(
                "{{\"checkpoint\":\"{}\",\"query\":\"{q}\",\"outcome\":\"answered\",\"answer\":{ans}}}",
                cp.id
            ));
        }
    }
    format!(
        "{{\"schema\":\"{ADAPTER_TRANSCRIPT_SCHEMA}\",\"suite_id\":\"{RSI_PARITY_ERRATUM_SUITE_ID}\",\"adapter\":{{\"name\":\"{name}\",\"backend\":\"synthetic-test\",\"adapter_revision\":\"rev-1\",\"backend_revision\":\"rev-2\",\"availability\":\"available\",\"availability_reason\":null,\"capabilities\":[\"assertion-retraction\",\"erratum-status\",\"transitive-lineage\",\"supersession\"],\"bounds\":{{\"max_items\":256,\"max_context_bytes\":65536,\"max_time_ms\":5000}}}},\"responses\":[{}]}}\n",
        rows.join(",\n")
    )
}

#[test]
fn cli_retains_complete_report_and_refuses_to_overwrite_it() {
    let path = fresh_path();
    let first = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["benchmark", "--out"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let original = fs::read(path.join("results.json")).unwrap();
    assert!(path.join("inputs.json").is_file());
    assert!(path.join("summary.md").is_file());
    assert!(path.join("COMPLETE").is_file());
    let second = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["benchmark", "--out"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(!second.status.success());
    assert_eq!(fs::read(path.join("results.json")).unwrap(), original);
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn unknown_argument_creates_no_output() {
    let path = fresh_path();
    let output = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["benchmark", "--out"])
        .arg(&path)
        .arg("--unknown")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(!path.exists());
}

#[test]
fn rsi_erratum_benchmark_is_byte_identical_with_empty_complete_and_refuses_overwrite() {
    let run1 = fresh_path();
    let run2 = fresh_path();
    for dir in [&run1, &run2] {
        let out = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args(["rsi-erratum-benchmark", "--out"])
            .arg(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    for name in ["inputs.json", "results.json", "summary.md", "COMPLETE"] {
        assert_eq!(
            fs::read(run1.join(name)).unwrap(),
            fs::read(run2.join(name)).unwrap(),
            "mismatch in {name}"
        );
    }
    assert!(fs::read(run1.join("COMPLETE")).unwrap().is_empty());

    let overwrite = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["rsi-erratum-benchmark", "--out"])
        .arg(&run1)
        .output()
        .unwrap();
    assert!(!overwrite.status.success());

    fs::remove_dir_all(run1).unwrap();
    fs::remove_dir_all(run2).unwrap();
}

#[test]
fn validate_adapter_transcript_cli_passes_fails_and_is_byte_identical() {
    let tx_file = fresh_path().with_extension("json");
    let fail_tx_file = fresh_path().with_extension("json");
    fs::write(
        &tx_file,
        render_synthetic_transcript_json(
            "synthetic-lineage-pass",
            Box::<LineageRetractionSupersession>::default(),
        ),
    )
    .unwrap();
    fs::write(
        &fail_tx_file,
        render_synthetic_transcript_json(
            "synthetic-direct-only-fail",
            Box::<DirectRetractionOnly>::default(),
        ),
    )
    .unwrap();

    let run1 = fresh_path();
    let run2 = fresh_path();
    let fail_dir = fresh_path();

    let out1 = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["validate-adapter-transcript", "--input"])
        .arg(&tx_file)
        .arg("--out")
        .arg(&run1)
        .output()
        .unwrap();
    assert!(
        out1.status.success(),
        "{}",
        String::from_utf8_lossy(&out1.stderr)
    );

    // Reversed flag order (--out before --input) produces byte-identical output.
    let out2 = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["validate-adapter-transcript", "--out"])
        .arg(&run2)
        .arg("--input")
        .arg(&tx_file)
        .output()
        .unwrap();
    assert!(
        out2.status.success(),
        "{}",
        String::from_utf8_lossy(&out2.stderr)
    );

    for name in ["inputs.json", "results.json", "summary.md", "COMPLETE"] {
        assert_eq!(
            fs::read(run1.join(name)).unwrap(),
            fs::read(run2.join(name)).unwrap(),
            "mismatch in {name}"
        );
    }
    assert!(fs::read(run1.join("COMPLETE")).unwrap().is_empty());
    let results_str = fs::read_to_string(run1.join("results.json")).unwrap();
    assert!(results_str.contains("\"qualification_verdict\":\"qualified\""));

    // Negative control transcript completes evaluation and records qualification_verdict = failed.
    let out_fail = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["validate-adapter-transcript", "--input"])
        .arg(&fail_tx_file)
        .arg("--out")
        .arg(&fail_dir)
        .output()
        .unwrap();
    assert!(
        out_fail.status.success(),
        "{}",
        String::from_utf8_lossy(&out_fail.stderr)
    );
    let fail_results = fs::read_to_string(fail_dir.join("results.json")).unwrap();
    assert!(fail_results.contains("\"qualification_verdict\":\"failed\""));

    fs::remove_file(tx_file).unwrap();
    fs::remove_file(fail_tx_file).unwrap();
    fs::remove_dir_all(run1).unwrap();
    fs::remove_dir_all(run2).unwrap();
    fs::remove_dir_all(fail_dir).unwrap();
}

#[test]
fn validate_adapter_transcript_rejects_malformed_and_duplicate_key_inputs_without_creating_out() {
    let cases = [
        // Duplicate key (literal)
        r#"{"schema":"memory-lab.adapter-transcript.v1","schema":"memory-lab.adapter-transcript.v1"}"#,
        // Duplicate key (Unicode escape)
        r#"{"schema":"memory-lab.adapter-transcript.v1","\u0073chema":"memory-lab.adapter-transcript.v1"}"#,
        // Unknown extra field
        r#"{"schema":"memory-lab.adapter-transcript.v1","suite_id":"rsi-parity-erratum-v1","extra":1,"adapter":{},"responses":[]}"#,
        // Trailing garbage
        r#"{"schema":"memory-lab.adapter-transcript.v1"} junk"#,
        // Lone surrogate
        r#"{"schema":"\uD800"}"#,
    ];

    for payload in cases {
        let input = fresh_path().with_extension("json");
        let out_dir = fresh_path();
        fs::write(&input, payload).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args(["validate-adapter-transcript", "--input"])
            .arg(&input)
            .arg("--out")
            .arg(&out_dir)
            .output()
            .unwrap();
        assert!(
            !output.status.success(),
            "expected failure for payload: {payload}"
        );
        assert!(
            !out_dir.exists(),
            "output directory must not be created on invalid input"
        );
        fs::remove_file(input).unwrap();
    }
}

#[test]
fn bitemporal_benchmark_is_byte_identical_with_empty_complete_and_refuses_overwrite() {
    let run1 = fresh_path();
    let run2 = fresh_path();
    for dir in [&run1, &run2] {
        let out = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args(["bitemporal-benchmark", "--out"])
            .arg(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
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
    assert!(results.contains("\"schema\":\"memory-lab.bitemporal-report.v1\""));
    assert!(results.contains("\"suite_id\":\"bitemporal-valid-time-revision-v1\""));
    assert!(results.contains("\"oracle_version\":\"bitemporal-replay-oracle.v1\""));
    assert!(results.contains("\"query_mode\":\"native-historical-query\""));
    assert!(results.contains("\"query_mode\":\"fresh-prefix-replay\""));
    assert!(results.contains("\"outcome\":\"unsupported_history\""));

    let overwrite = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["bitemporal-benchmark", "--out"])
        .arg(&run1)
        .output()
        .unwrap();
    assert!(!overwrite.status.success());

    fs::remove_dir_all(run1).unwrap();
    fs::remove_dir_all(run2).unwrap();
}

#[test]
fn new_core_benchmarks_are_2run_byte_identical_empty_complete_no_home_leak_and_no_overwrite() {
    let commands = [
        (
            "run-binding-benchmark",
            "\"schema\":\"memory-lab.run-binding-report.v1\"",
            "\"suite_id\":\"run-binding-cost-accounting-v1\"",
        ),
        (
            "retrieval-reader-benchmark",
            "\"schema\":\"memory-lab.retrieval-reader-report.v1\"",
            "\"suite_id\":\"retrieval-reader-separation-v1\"",
        ),
        (
            "action-outcome-benchmark",
            "\"schema\":\"memory-lab.action-outcome-report.v1\"",
            "\"suite_id\":\"action-outcome-v1\"",
        ),
        (
            "compaction-benchmark",
            "\"schema\":\"memory-lab.compaction-report.v1\"",
            "\"suite_id\":\"compaction-regimes-v1\"",
        ),
        (
            "curator-benchmark",
            "\"schema\":\"memory-lab.curator-report.v1\"",
            "\"suite_id\":\"flag-curator-vs-direct-write-v1\"",
        ),
    ];

    for (subcmd, expected_schema, expected_suite) in commands {
        let run1 = fresh_path();
        let run2 = fresh_path();
        for dir in [&run1, &run2] {
            let out = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
                .args([subcmd, "--out"])
                .arg(dir)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{subcmd} failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }

        for name in ["inputs.json", "results.json", "summary.md", "COMPLETE"] {
            let b1 = fs::read(run1.join(name)).unwrap();
            let b2 = fs::read(run2.join(name)).unwrap();
            assert_eq!(b1, b2, "{subcmd} mismatch in {name}");
            assert!(
                !String::from_utf8_lossy(&b1).contains("/home/"),
                "{subcmd} {name} leaked /home/ path"
            );
        }
        assert!(fs::read(run1.join("COMPLETE")).unwrap().is_empty());

        let results = fs::read_to_string(run1.join("results.json")).unwrap();
        assert!(results.contains(expected_schema), "{subcmd} missing schema");
        assert!(results.contains(expected_suite), "{subcmd} missing suite");

        let overwrite = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args([subcmd, "--out"])
            .arg(&run1)
            .output()
            .unwrap();
        assert!(
            !overwrite.status.success(),
            "{subcmd} overwrote existing dir"
        );

        fs::remove_dir_all(run1).unwrap();
        fs::remove_dir_all(run2).unwrap();
    }
}

#[test]
fn verify_run_binding_cli_verifies_clean_run_and_detects_tampered_artifact_offline() {
    use memory_lab::sha256::sha256_hex;

    let run_dir = fresh_path();
    fs::create_dir(&run_dir).unwrap();
    let inputs = br#"{"schema":"memory-lab.inputs.v1","suite_id":"correction-retraction-v1"}"#;
    let results = br#"{"schema":"memory-lab.report.v1","hits":2,"total":2}"#;
    let summary = b"# Summary\n\n2/2\n";
    let src_snapshot = b"// bundled source snapshot\n";
    let observations = br#"{"observations":[{"arm_name":"active-records","checkpoint_id":"cp-1","query_id":"city","correct":true},{"arm_name":"active-records","checkpoint_id":"cp-1","query_id":"color","correct":true}]}"#;
    let policy_payload = "policy=active-records;budget=4096";

    let manifest = format!(
        r#"{{
  "schema": "memory-lab.run-manifest.v1",
  "run_id": "offline-cli-test-run",
  "suite_id": "correction-retraction-v1",
  "suite_digest_sha256": "{}",
  "input_digest_sha256": "{}",
  "scorer": {{"name": "replay-oracle", "revision": "v1", "status": "pinned"}},
  "adapter": {{"name": "active-records", "revision": "v1", "status": "pinned"}},
  "backend": {{"name": "synthetic", "revision": "v1", "status": "pinned"}},
  "policy_config": {{
    "policy_id": "active-records-default",
    "canonical_payload": "{}",
    "config_digest_sha256": "{}"
  }},
  "source_revision": {{"commit": "f36844ac0000", "dirty_worktree": false, "status": "clean_pinned"}},
  "source_files": {{"src_snapshot.rs": "{}"}},
  "preparation_state": "cold",
  "measurement_boundary": "logical-e2e-v1",
  "requested_bounds": {{"max_items": 256, "max_context_bytes": 4096, "max_time_ms": 5000}},
  "execution_status": "complete",
  "expected_observation_count": 2,
  "claimed_summaries": [{{"arm_name": "active-records", "hits": 2, "total": 2}}],
  "cost_accounting": {{
    "stages": [],
    "total_attempts": 2,
    "failed_attempts": 0,
    "timed_out_attempts": 0,
    "rejected_attempts": 0,
    "accepted_outcomes": 2,
    "total_logical_ops_including_failures": 10,
    "failed_logical_ops": 0,
    "total_elapsed_micros_including_failures": {{"status": "unavailable", "reason": "deterministic_offline"}}
  }},
  "artifacts": [
    {{"relative_path": "inputs.json", "sha256": "{}", "bytes": {}}},
    {{"relative_path": "results.json", "sha256": "{}", "bytes": {}}},
    {{"relative_path": "summary.md", "sha256": "{}", "bytes": {}}},
    {{"relative_path": "COMPLETE", "sha256": "{}", "bytes": 0}}
  ]
}}"#,
        sha256_hex(b"suite"),
        sha256_hex(inputs),
        policy_payload,
        sha256_hex(policy_payload.as_bytes()),
        sha256_hex(src_snapshot),
        sha256_hex(inputs),
        inputs.len(),
        sha256_hex(results),
        results.len(),
        sha256_hex(summary),
        summary.len(),
        sha256_hex(b""),
    );

    fs::write(run_dir.join("run_manifest.json"), manifest).unwrap();
    fs::write(run_dir.join("inputs.json"), inputs).unwrap();
    fs::write(run_dir.join("results.json"), results).unwrap();
    fs::write(run_dir.join("summary.md"), summary).unwrap();
    fs::write(run_dir.join("src_snapshot.rs"), src_snapshot).unwrap();
    fs::write(run_dir.join("observations.json"), observations).unwrap();
    fs::write(run_dir.join("COMPLETE"), b"").unwrap();

    let out_clean = fresh_path();
    let res_clean = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["verify-run-binding", "--run-dir"])
        .arg(&run_dir)
        .arg("--out")
        .arg(&out_clean)
        .output()
        .unwrap();
    assert!(
        res_clean.status.success(),
        "{}",
        String::from_utf8_lossy(&res_clean.stderr)
    );
    let clean_json = fs::read_to_string(out_clean.join("results.json")).unwrap();
    assert!(clean_json.contains("\"status\":\"verified_clean_pinned\""));
    assert!(clean_json.contains("\"clean_pinned\":true"));

    // Now tamper with summary.md and bundled src_snapshot.rs and verify offline CLI catches both!
    fs::write(run_dir.join("summary.md"), b"# Tampered\n").unwrap();
    fs::write(run_dir.join("src_snapshot.rs"), b"// modified\n").unwrap();
    let out_tampered = fresh_path();
    let res_tampered = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["verify-run-binding", "--out"])
        .arg(&out_tampered)
        .arg("--run-dir")
        .arg(&run_dir)
        .output()
        .unwrap();
    assert!(
        res_tampered.status.success(),
        "{}",
        String::from_utf8_lossy(&res_tampered.stderr)
    );
    let tampered_json = fs::read_to_string(out_tampered.join("results.json")).unwrap();
    assert!(tampered_json.contains("\"status\":\"rejected_tampered\""));
    assert!(tampered_json.contains("artifact_digest_mismatch"));
    assert!(tampered_json.contains("source_digest_mismatch"));

    fs::remove_dir_all(run_dir).unwrap();
    fs::remove_dir_all(out_clean).unwrap();
    fs::remove_dir_all(out_tampered).unwrap();
}

#[test]
fn batch2_benchmarks_are_2run_byte_identical_empty_complete_no_home_leak_and_no_overwrite() {
    let commands = [
        (
            "mneme-memory-ir-benchmark",
            "\"schema\":\"memory-lab.mneme-memory-ir-report.v1\"",
            "\"suite_id\":\"mneme-memory-ir-comparison-v1\"",
        ),
        (
            "proof-evidence-benchmark",
            "\"schema\":\"memory-lab.proof-evidence-report.v1\"",
            "\"suite_id\":\"proof-evidence-compaction-v1\"",
        ),
        (
            "semantic-id-benchmark",
            "\"schema\":\"memory-lab.semantic-id-report.v1\"",
            "\"suite_id\":\"semantic-id-retrieval-v1\"",
        ),
        (
            "corpus-prep-benchmark",
            "\"schema\":\"memory-lab.corpus-prep-report.v1\"",
            "\"suite_id\":\"corpus-prep-v1\"",
        ),
        (
            "label-filtered-ann-benchmark",
            "\"schema\":\"memory-lab.label-filtered-ann-report.v1\"",
            "\"suite_id\":\"label-filtered-ann-v1\"",
        ),
    ];

    for (subcmd, expected_schema, expected_suite) in commands {
        let run1 = fresh_path();
        let run2 = fresh_path();
        for dir in [&run1, &run2] {
            let out = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
                .args([subcmd, "--out"])
                .arg(dir)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{subcmd} failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }

        for name in ["inputs.json", "results.json", "summary.md", "COMPLETE"] {
            let b1 = fs::read(run1.join(name)).unwrap();
            let b2 = fs::read(run2.join(name)).unwrap();
            assert_eq!(b1, b2, "{subcmd} mismatch in {name}");
            assert!(
                !String::from_utf8_lossy(&b1).contains("/home/"),
                "{subcmd} {name} leaked /home/ path"
            );
        }
        assert!(fs::read(run1.join("COMPLETE")).unwrap().is_empty());

        let results = fs::read_to_string(run1.join("results.json")).unwrap();
        assert!(results.contains(expected_schema), "{subcmd} missing schema");
        assert!(results.contains(expected_suite), "{subcmd} missing suite");

        let overwrite = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args([subcmd, "--out"])
            .arg(&run1)
            .output()
            .unwrap();
        assert!(
            !overwrite.status.success(),
            "{subcmd} overwrote existing dir"
        );

        fs::remove_dir_all(run1).unwrap();
        fs::remove_dir_all(run2).unwrap();
    }
}

#[test]
fn batch3_benchmarks_are_2run_byte_identical_empty_complete_no_home_leak_and_no_overwrite() {
    let commands = [
        (
            "graphiti-adapter-benchmark",
            "\"schema\":\"memory-lab.graphiti-adapter-report.v1\"",
            "\"suite_id\":\"graphiti-adapter-comparison-v1\"",
        ),
        (
            "memento-casebank-benchmark",
            "\"schema\":\"memory-lab.memento-casebank-report.v1\"",
            "\"suite_id\":\"memento-casebank-comparison-v1\"",
        ),
        (
            "meta-ram-benchmark",
            "\"schema\":\"memory-lab.meta-ram-report.v1\"",
            "\"suite_id\":\"meta-ram-comparison-v1\"",
        ),
        (
            "memorilla-adapter-benchmark",
            "\"schema\":\"memory-lab.memorilla-adapter-report.v1\"",
            "\"suite_id\":\"memorilla-adapter-comparison-v1\"",
        ),
        (
            "cognee-adapter-benchmark",
            "\"schema\":\"memory-lab.cognee-adapter-report.v1\"",
            "\"suite_id\":\"cognee-adapter-comparison-v1\"",
        ),
    ];

    for (subcmd, expected_schema, expected_suite) in commands {
        let run1 = fresh_path();
        let run2 = fresh_path();
        for dir in [&run1, &run2] {
            let out = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
                .args([subcmd, "--out"])
                .arg(dir)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{subcmd} failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }

        for name in ["inputs.json", "results.json", "summary.md", "COMPLETE"] {
            let b1 = fs::read(run1.join(name)).unwrap();
            let b2 = fs::read(run2.join(name)).unwrap();
            assert_eq!(b1, b2, "{subcmd} mismatch in {name}");
            assert!(
                !String::from_utf8_lossy(&b1).contains("/home/"),
                "{subcmd} {name} leaked /home/ path"
            );
        }
        assert!(fs::read(run1.join("COMPLETE")).unwrap().is_empty());

        let results = fs::read_to_string(run1.join("results.json")).unwrap();
        assert!(results.contains(expected_schema), "{subcmd} missing schema");
        assert!(results.contains(expected_suite), "{subcmd} missing suite");

        let overwrite = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args([subcmd, "--out"])
            .arg(&run1)
            .output()
            .unwrap();
        assert!(
            !overwrite.status.success(),
            "{subcmd} overwrote existing dir"
        );

        fs::remove_dir_all(run1).unwrap();
        fs::remove_dir_all(run2).unwrap();
    }
}

#[test]
fn fast_weight_sidecars_cli_is_2run_byte_identical_empty_complete_no_home_leak_and_no_overwrite() {
    let run1 = fresh_path();
    let run2 = fresh_path();
    for dir in [&run1, &run2] {
        let out = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args(["benchmark-fast-weight-sidecars", "--out"])
            .arg(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "benchmark-fast-weight-sidecars failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    for name in ["inputs.json", "results.json", "summary.md", "COMPLETE"] {
        let b1 = fs::read(run1.join(name)).unwrap();
        let b2 = fs::read(run2.join(name)).unwrap();
        assert_eq!(b1, b2, "benchmark-fast-weight-sidecars mismatch in {name}");
        assert!(
            !String::from_utf8_lossy(&b1).contains("/home/"),
            "benchmark-fast-weight-sidecars {name} leaked /home/ path"
        );
    }
    assert!(fs::read(run1.join("COMPLETE")).unwrap().is_empty());

    let results = fs::read_to_string(run1.join("results.json")).unwrap();
    assert!(results.contains("\"schema\":\"memory-lab.fast-weight-sidecar-report.v1\""));
    assert!(results.contains("\"suite_id\":\"fast-weight-sidecar-vs-mneme-v1\""));
    assert!(results.contains("\"synthetic_contract_fixture\":true"));
    assert!(results.contains("\"phenomenal_consciousness_claim\":false"));
    assert!(results.contains("\"execution_boundary\":\"bounded_contract_harness\""));
    assert!(results.contains("\"execution_boundary\":\"unavailable_hardware_runtime\""));
    assert!(results.contains("\"parity_passed\":true"));

    let overwrite = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["benchmark-fast-weight-sidecars", "--out"])
        .arg(&run1)
        .output()
        .unwrap();
    assert!(
        !overwrite.status.success(),
        "benchmark-fast-weight-sidecars overwrote existing dir"
    );

    fs::remove_dir_all(run1).unwrap();
    fs::remove_dir_all(run2).unwrap();
}

#[test]
fn shelley_compaction_cli_is_2run_byte_identical_empty_complete_no_home_leak_and_no_overwrite() {
    let run1 = fresh_path();
    let run2 = fresh_path();
    for dir in [&run1, &run2] {
        let out = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args(["shelley-compaction-benchmark", "--out"])
            .arg(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "shelley-compaction-benchmark failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    for name in ["inputs.json", "results.json", "summary.md", "COMPLETE"] {
        let b1 = fs::read(run1.join(name)).unwrap();
        let b2 = fs::read(run2.join(name)).unwrap();
        assert_eq!(b1, b2, "shelley-compaction-benchmark mismatch in {name}");
        assert!(
            !String::from_utf8_lossy(&b1).contains("/home/"),
            "shelley-compaction-benchmark {name} leaked /home/ path"
        );
    }
    assert!(fs::read(run1.join("COMPLETE")).unwrap().is_empty());

    let results = fs::read_to_string(run1.join("results.json")).unwrap();
    assert!(results.contains("\"schema\":\"memory-lab.shelley-compaction-report.v1\""));
    assert!(results.contains("\"suite_id\":\"shelley-auto-compaction-v1\""));
    assert!(results.contains("\"default_off_harness\":true"));
    assert!(results.contains("\"opt_in_enabled\":true"));
    assert!(results.contains("\"physical_telemetry_status\":\"unavailable\""));
    assert!(results.contains("\"name\":\"shelley_auto_compaction\""));
    assert!(results.contains("\"name\":\"shelley_auto_compaction_naive\""));
    assert!(results.contains("\"execution_boundary\":\"unavailable_external_runtime\""));

    let overwrite = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["shelley-compaction-benchmark", "--out"])
        .arg(&run1)
        .output()
        .unwrap();
    assert!(
        !overwrite.status.success(),
        "shelley-compaction-benchmark overwrote existing dir"
    );

    fs::remove_dir_all(run1).unwrap();
    fs::remove_dir_all(run2).unwrap();
}

#[test]
fn rwkv_retrievability_cli_is_2run_byte_identical_empty_complete_no_home_leak_and_no_overwrite() {
    let run1 = fresh_path();
    let run2 = fresh_path();
    for dir in [&run1, &run2] {
        let out = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args(["rwkv-retrievability-benchmark", "--out"])
            .arg(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "rwkv-retrievability-benchmark failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    for name in ["inputs.json", "results.json", "summary.md", "COMPLETE"] {
        let b1 = fs::read(run1.join(name)).unwrap();
        let b2 = fs::read(run2.join(name)).unwrap();
        assert_eq!(b1, b2, "rwkv-retrievability-benchmark mismatch in {name}");
        assert!(
            !String::from_utf8_lossy(&b1).contains("/home/"),
            "rwkv-retrievability-benchmark {name} leaked /home/ path"
        );
    }
    assert!(fs::read(run1.join("COMPLETE")).unwrap().is_empty());

    let results = fs::read_to_string(run1.join("results.json")).unwrap();
    assert!(results.contains("\"schema\":\"memory-lab.rwkv-retrievability-report.v1\""));
    assert!(results.contains("\"suite_id\":\"rwkv-retrievability-decay-v1\""));
    assert!(results.contains("\"default_off_harness\":true"));
    assert!(results.contains("\"opt_in_enabled\":true"));
    assert!(results.contains("\"physical_telemetry_status\":\"unavailable\""));
    assert!(results.contains("\"name\":\"rwkv_retrievability_predictor\""));
    assert!(results.contains("\"name\":\"fsrs_power_law\""));
    assert!(results.contains("\"name\":\"recency_lru\""));
    assert!(results.contains("\"name\":\"frequency_lfu\""));
    assert!(results.contains("\"name\":\"rwkv_retrievability_no_retraction_guard\""));
    assert!(results.contains("\"execution_boundary\":\"unavailable_external_runtime\""));

    let overwrite = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["rwkv-retrievability-benchmark", "--out"])
        .arg(&run1)
        .output()
        .unwrap();
    assert!(
        !overwrite.status.success(),
        "rwkv-retrievability-benchmark overwrote existing dir"
    );

    fs::remove_dir_all(run1).unwrap();
    fs::remove_dir_all(run2).unwrap();
}

#[test]
fn memt_latent_state_cli_is_2run_byte_identical_empty_complete_no_home_leak_and_no_overwrite() {
    let run1 = fresh_path();
    let run2 = fresh_path();
    for dir in [&run1, &run2] {
        let out = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args(["memt-latent-state-benchmark", "--out"])
            .arg(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "memt-latent-state-benchmark failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    for name in ["inputs.json", "results.json", "summary.md", "COMPLETE"] {
        let b1 = fs::read(run1.join(name)).unwrap();
        let b2 = fs::read(run2.join(name)).unwrap();
        assert_eq!(b1, b2, "memt-latent-state-benchmark mismatch in {name}");
        assert!(
            !String::from_utf8_lossy(&b1).contains("/home/"),
            "memt-latent-state-benchmark {name} leaked /home/ path"
        );
    }
    assert!(fs::read(run1.join("COMPLETE")).unwrap().is_empty());

    let results = fs::read_to_string(run1.join("results.json")).unwrap();
    assert!(results.contains("\"schema\":\"memory-lab.memt-latent-state-report.v1\""));
    assert!(results.contains("\"suite_id\":\"memt-latent-state-comparison-v1\""));
    assert!(results.contains("\"default_off_harness\":true"));
    assert!(results.contains("\"opt_in_enabled\":true"));
    assert!(results.contains("\"physical_telemetry_status\":\"unavailable\""));
    assert!(results.contains("\"commit\":\"046a1626642f804033cd05330dced47955acdf58\""));
    assert!(results.contains("\"name\":\"memt_latent_inplace_no_rollback\""));
    assert!(results.contains("\"name\":\"memt_latent_snapshot_rollback_replay\""));
    assert!(results.contains("\"name\":\"hybrid_memt_snapshot_plus_lineage\""));
    assert!(results.contains("\"name\":\"active_records\""));
    assert!(results.contains("\"name\":\"lineage_retraction_supersession\""));
    assert!(results.contains("\"execution_boundary\":\"unavailable_external_runtime\""));

    let overwrite = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["memt-latent-state-benchmark", "--out"])
        .arg(&run1)
        .output()
        .unwrap();
    assert!(
        !overwrite.status.success(),
        "memt-latent-state-benchmark overwrote existing dir"
    );

    fs::remove_dir_all(run1).unwrap();
    fs::remove_dir_all(run2).unwrap();
}

#[test]
fn pageindex_tree_cli_is_2run_byte_identical_empty_complete_no_home_leak_and_no_overwrite() {
    let run1 = fresh_path();
    let run2 = fresh_path();
    for dir in [&run1, &run2] {
        let out = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args(["pageindex-tree-benchmark", "--out"])
            .arg(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "pageindex-tree-benchmark failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    for name in ["inputs.json", "results.json", "summary.md", "COMPLETE"] {
        let b1 = fs::read(run1.join(name)).unwrap();
        let b2 = fs::read(run2.join(name)).unwrap();
        assert_eq!(b1, b2, "pageindex-tree-benchmark mismatch in {name}");
        assert!(
            !String::from_utf8_lossy(&b1).contains("/home/"),
            "pageindex-tree-benchmark {name} leaked /home/ path"
        );
    }
    assert!(fs::read(run1.join("COMPLETE")).unwrap().is_empty());

    let results = fs::read_to_string(run1.join("results.json")).unwrap();
    assert!(results.contains("\"schema\":\"memory-lab.pageindex-tree-report.v1\""));
    assert!(results.contains("\"suite_id\":\"pageindex-tree-navigation-v1\""));
    assert!(results.contains("\"default_off_harness\":true"));
    assert!(results.contains("\"opt_in_enabled\":true"));
    assert!(results.contains("\"physical_telemetry_status\":\"unavailable\""));
    assert!(results.contains("\"claim_status\":\"unverified_non_gating\""));
    assert!(results.contains("\"name\":\"pageindex_tree_navigation\""));
    assert!(results.contains("\"name\":\"pageindex_tree_no_retraction_guard\""));
    assert!(results.contains("\"name\":\"lexical_bm25_baseline\""));
    assert!(results.contains("\"name\":\"lexical_bm25_active_filtered\""));
    assert!(results.contains("\"name\":\"dense_vector_chunk_baseline\""));
    assert!(results.contains("\"name\":\"graph_traversal_baseline\""));
    assert!(results.contains("\"execution_boundary\":\"unavailable_external_runtime\""));

    let overwrite = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["pageindex-tree-benchmark", "--out"])
        .arg(&run1)
        .output()
        .unwrap();
    assert!(
        !overwrite.status.success(),
        "pageindex-tree-benchmark overwrote existing dir"
    );

    fs::remove_dir_all(run1).unwrap();
    fs::remove_dir_all(run2).unwrap();
}

#[test]
fn ontology_shacl_cli_is_2run_byte_identical_empty_complete_no_home_leak_and_no_overwrite() {
    let run1 = fresh_path();
    let run2 = fresh_path();
    for dir in [&run1, &run2] {
        let out = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args(["ontology-shacl-benchmark", "--out"])
            .arg(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "ontology-shacl-benchmark failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    for name in ["inputs.json", "results.json", "summary.md", "COMPLETE"] {
        let b1 = fs::read(run1.join(name)).unwrap();
        let b2 = fs::read(run2.join(name)).unwrap();
        assert_eq!(b1, b2, "ontology-shacl-benchmark mismatch in {name}");
        assert!(
            !String::from_utf8_lossy(&b1).contains("/home/"),
            "ontology-shacl-benchmark {name} leaked /home/ path"
        );
    }
    assert!(fs::read(run1.join("COMPLETE")).unwrap().is_empty());

    let results = fs::read_to_string(run1.join("results.json")).unwrap();
    assert!(results.contains("\"schema\":\"memory-lab.ontology-shacl-report.v1\""));
    assert!(results.contains("\"suite_id\":\"ontology-shacl-validation-comparison-v1\""));
    assert!(results.contains("\"default_off_harness\":true"));
    assert!(results.contains("\"opt_in_enabled\":true"));
    assert!(results.contains("\"physical_telemetry_status\":\"unavailable\""));
    assert!(results.contains("\"paper_id\":\"arXiv:2604.20795\""));
    assert!(results.contains("\"claim_status\":\"unverified_non_gating\""));
    assert!(results.contains("\"name\":\"ontology_shacl_closed_loop_validated\""));
    assert!(results.contains("\"name\":\"ontology_shacl_no_retraction_propagation\""));
    assert!(results.contains("\"name\":\"ontology_shacl_single_pass_no_repair\""));
    assert!(results.contains("\"name\":\"unconstrained_graph_memory\""));
    assert!(results.contains("\"name\":\"active_records_baseline\""));
    assert!(results.contains("\"name\":\"lineage_retraction_supersession_baseline\""));
    assert!(results.contains("\"execution_boundary\":\"unavailable_external_runtime\""));

    let overwrite = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["ontology-shacl-benchmark", "--out"])
        .arg(&run1)
        .output()
        .unwrap();
    assert!(
        !overwrite.status.success(),
        "ontology-shacl-benchmark overwrote existing dir"
    );

    fs::remove_dir_all(run1).unwrap();
    fs::remove_dir_all(run2).unwrap();
}

#[test]
fn neurowl_bfo_cli_is_2run_byte_identical_empty_complete_no_home_leak_and_no_overwrite() {
    let run1 = fresh_path();
    let run2 = fresh_path();
    for dir in [&run1, &run2] {
        let out = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args(["neurowl-bfo-abduction-benchmark", "--out"])
            .arg(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "neurowl-bfo-abduction-benchmark failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    for name in ["inputs.json", "results.json", "summary.md", "COMPLETE"] {
        let b1 = fs::read(run1.join(name)).unwrap();
        let b2 = fs::read(run2.join(name)).unwrap();
        assert_eq!(b1, b2, "neurowl-bfo-abduction-benchmark mismatch in {name}");
        assert!(
            !String::from_utf8_lossy(&b1).contains("/home/"),
            "neurowl-bfo-abduction-benchmark {name} leaked /home/ path"
        );
    }
    assert!(fs::read(run1.join("COMPLETE")).unwrap().is_empty());

    let results = fs::read_to_string(run1.join("results.json")).unwrap();
    assert!(results.contains("\"schema\":\"memory-lab.neurowl-bfo-report.v1\""));
    assert!(results.contains("\"suite_id\":\"neurowl-bfo-abduction-comparison-v1\""));
    assert!(results.contains("\"default_off_harness\":true"));
    assert!(results.contains("\"opt_in_enabled\":true"));
    assert!(results.contains("\"physical_telemetry_status\":\"unavailable\""));
    assert!(results.contains("\"paper_id\":\"arXiv:2607.15776\""));
    assert!(results.contains("\"claim_status\":\"unverified_non_gating\""));
    assert!(results.contains("\"name\":\"neurowl_bfo_premise_tracked\""));
    assert!(results.contains("\"name\":\"neurowl_abduction_untracked_sticky\""));
    assert!(results.contains("\"name\":\"flat_no_bfo_separation\""));
    assert!(results.contains("\"name\":\"strict_deductive_no_abduction\""));
    assert!(results.contains("\"name\":\"active_records_baseline\""));
    assert!(results.contains("\"name\":\"external_neurowl_llm_abducer_unavailable\""));
    assert!(results.contains("\"execution_boundary\":\"unavailable_external_runtime\""));

    let overwrite = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["neurowl-bfo-abduction-benchmark", "--out"])
        .arg(&run1)
        .output()
        .unwrap();
    assert!(
        !overwrite.status.success(),
        "neurowl-bfo-abduction-benchmark overwrote existing dir"
    );

    fs::remove_dir_all(run1).unwrap();
    fs::remove_dir_all(run2).unwrap();
}

#[test]
fn sleep_replay_syntax_cli_is_default_off_2run_byte_identical_no_leak_and_no_overwrite() {
    // Must fail closed without --enable-experiment and create no directory.
    let disabled_dir = fresh_path();
    let disabled = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args(["sleep-replay-syntax-benchmark", "--out"])
        .arg(&disabled_dir)
        .output()
        .unwrap();
    assert_eq!(disabled.status.code(), Some(2));
    assert!(!disabled_dir.exists());

    let run1 = fresh_path();
    let run2 = fresh_path();
    for dir in [&run1, &run2] {
        let out = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
            .args([
                "sleep-replay-syntax-benchmark",
                "--enable-experiment",
                "--out",
            ])
            .arg(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "sleep-replay-syntax-benchmark failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    for name in ["inputs.json", "results.json", "summary.md", "COMPLETE"] {
        let b1 = fs::read(run1.join(name)).unwrap();
        let b2 = fs::read(run2.join(name)).unwrap();
        assert_eq!(b1, b2, "sleep-replay-syntax-benchmark mismatch in {name}");
        let text = String::from_utf8_lossy(&b1);
        for forbidden in ["/home/", "/Users/", "/root/", "/nix/store/", "192.168."] {
            assert!(
                !text.contains(forbidden),
                "sleep-replay-syntax-benchmark {name} leaked {forbidden}"
            );
        }
    }
    assert!(fs::read(run1.join("COMPLETE")).unwrap().is_empty());

    let results = fs::read_to_string(run1.join("results.json")).unwrap();
    assert!(results.contains("\"schema\":\"memory-lab.sleep-replay-syntax-report.v1\""));
    assert!(results.contains("\"default_off_enforced\":true"));
    assert!(results.contains("\"overall_verdict\":\"pass_natural_syntax_and_zero_bleed_cls\""));
    assert!(results.contains("\"collateral_bleed_count\":0"));

    let overwrite = Command::new(env!("CARGO_BIN_EXE_memory-lab"))
        .args([
            "sleep-replay-syntax-benchmark",
            "--enable-experiment",
            "--out",
        ])
        .arg(&run1)
        .output()
        .unwrap();
    assert!(!overwrite.status.success());

    fs::remove_dir_all(run1).unwrap();
    fs::remove_dir_all(run2).unwrap();
}
