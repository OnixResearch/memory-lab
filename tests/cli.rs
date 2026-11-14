use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn fresh_path() -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "memory-lab-cli-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ))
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
