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
