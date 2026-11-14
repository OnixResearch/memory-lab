//! Imperative shell: argument handling, serialization, and filesystem effects.

use std::env;
use std::fmt::Write as FmtWrite;
use std::fs::{self, OpenOptions};
use std::io::Write as IoWrite;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use memory_lab::{adapters, evaluate, fixture, Answer, Count, Event, Report, Suite};

const HELP: &str = "Memory Lab: synthetic correction/retraction comparison\n\nUsage:\n  memory-lab benchmark --out NEW_DIRECTORY\n  memory-lab --help\n\nWrites inputs.json, results.json, summary.md, and a final COMPLETE marker.\nThe output directory must not already exist; its parent must exist.\nRuns two synthetic baselines. Mneme and Memory IR adapters are not included.\n";

enum Command {
    Help,
    Benchmark(PathBuf),
}

fn parse(args: &[String]) -> Result<Command, String> {
    match args {
        [arg] if arg == "--help" || arg == "-h" => Ok(Command::Help),
        [command, flag, path]
            if command == "benchmark"
                && flag == "--out"
                && !path.is_empty()
                && !path.starts_with('-') =>
        {
            Ok(Command::Benchmark(PathBuf::from(path)))
        }
        _ => Err("expected `benchmark --out NEW_DIRECTORY` or `--help`".into()),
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
    match command {
        Command::Help => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Command::Benchmark(path) => match benchmark(&path) {
            Ok(summary) => {
                print!("{summary}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("memory-lab: {error}");
                ExitCode::FAILURE
            }
        },
    }
}

fn benchmark(path: &Path) -> Result<String, String> {
    let suite = fixture::correction_retraction();
    let report = evaluate(&suite, adapters::baselines())?;
    let inputs = input_json(&suite);
    let results = report_json(&report);
    let summary = summary_markdown(&report);
    fs::create_dir(path).map_err(|error| {
        format!(
            "cannot create new output directory {}: {error}",
            path.display()
        )
    })?;
    for (name, content) in [
        ("inputs.json", inputs.as_str()),
        ("results.json", results.as_str()),
        ("summary.md", summary.as_str()),
        ("COMPLETE", "memory-lab.report.v1\n"),
    ] {
        let target = path.join(name);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|error| format!("incomplete output at {}: {error}", path.display()))?;
        file.write_all(content.as_bytes())
            .map_err(|error| format!("incomplete output at {}: {error}", path.display()))?;
    }
    Ok(summary)
}

fn quoted(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch <= '\u{1f}' => {
                write!(out, "\\u{:04x}", ch as u32).expect("String write");
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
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

    #[test]
    fn json_strings_escape_control_characters_and_unicode_correctly() {
        assert_eq!(quoted("\"\\\n\t\u{0000}é"), "\"\\\"\\\\\\n\\t\\u0000é\"");
    }

    #[test]
    fn extra_or_unknown_arguments_are_rejected() {
        for args in [
            vec!["benchmark", "--out", "somewhere", "--unknown"],
            vec!["benchmark", "--out", "--bad"],
        ] {
            assert!(parse(&args.into_iter().map(String::from).collect::<Vec<_>>()).is_err());
        }
    }
}
