//! Imperative shell: argument handling, serialization, and filesystem effects.

mod json_codec;
mod render;

use std::env;
use std::fmt::Write as FmtWrite;
use std::fs::{self, File, OpenOptions};
use std::io::{Read as IoRead, Write as IoWrite};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use memory_lab::bitemporal::evaluate_bitemporal;
use memory_lab::erratum::evaluate_erratum;
use memory_lab::transcript::evaluate_transcript;
use memory_lab::{
    adapters, bitemporal_adapters, bitemporal_fixture, erratum_adapters, erratum_fixture, evaluate,
    fixture, Answer, Count, Event, Report, Suite,
};

use crate::json_codec::{parse_adapter_transcript, quoted, MAX_TRANSCRIPT_BYTES};
use crate::render::{
    bitemporal_inputs_json, bitemporal_report_json, bitemporal_summary_markdown,
    erratum_inputs_json, erratum_report_json, erratum_summary_markdown, transcript_inputs_json,
    transcript_report_json, transcript_summary_markdown,
};

const HELP: &str = "Memory Lab: reproducible correction/retraction comparisons\n\nUsage:\n  memory-lab benchmark --out NEW_DIRECTORY\n  memory-lab rsi-erratum-benchmark --out NEW_DIRECTORY\n  memory-lab bitemporal-benchmark --out NEW_DIRECTORY\n  memory-lab validate-adapter-transcript --input FILE --out NEW_DIRECTORY\n  memory-lab --help\n\nWrites inputs.json, results.json, summary.md, and a final COMPLETE marker.\nThe output directory must not already exist; its parent must exist.\nSynthetic baselines do not execute Mneme or Memory IR.\n";

enum Command {
    Help,
    Benchmark(PathBuf),
    RsiErratumBenchmark(PathBuf),
    BitemporalBenchmark(PathBuf),
    ValidateAdapterTranscript { input: PathBuf, out: PathBuf },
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
                Err("expected `validate-adapter-transcript --input FILE --out NEW_DIRECTORY`".into())
            }
        }
        _ => Err(
            "expected `benchmark --out NEW_DIRECTORY`, `rsi-erratum-benchmark --out NEW_DIRECTORY`, `bitemporal-benchmark --out NEW_DIRECTORY`, `validate-adapter-transcript --input FILE --out NEW_DIRECTORY`, or `--help`"
                .into(),
        ),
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

fn read_bounded_file(path: &Path) -> Result<Vec<u8>, String> {
    let file = File::open(path)
        .map_err(|error| format!("cannot open input transcript {}: {error}", path.display()))?;
    let mut buf = Vec::new();
    file.take((MAX_TRANSCRIPT_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|error| format!("cannot read input transcript {}: {error}", path.display()))?;
    if buf.len() > MAX_TRANSCRIPT_BYTES {
        return Err(format!(
            "input transcript exceeds {MAX_TRANSCRIPT_BYTES}-byte limit"
        ));
    }
    Ok(buf)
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
            vec!["validate-adapter-transcript", "--input", "a.json"],
            vec![
                "validate-adapter-transcript",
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
