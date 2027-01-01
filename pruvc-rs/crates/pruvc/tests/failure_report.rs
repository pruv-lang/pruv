//! What a rejected or slow proof says: every failing clause of a call and of a return in one run, and the progress
//! lines on stderr (`PRUV_PROGRESS_SECONDS`), which change nothing else.

use serde_json::Value;
use std::process::Command;

const PROGRAM: &str = r#"fn need(a: i64, b: i64) -> i64
  requires a > 0
  requires b > 0
{
  return 0;
}

fn call(x: i64) -> i64 {
  return need(x, x);
}

fn two(x: i64) -> i64
  ensures result == x + 0
  ensures result > x
  ensures result < x
  requires 0 <= x && x < 100
{
  return x;
}
"#;

/// Exit code, stdout lines and stderr lines of `pruvc` on `PROGRAM` with this progress interval.
fn compile(seconds: &str) -> (Option<i32>, Vec<Value>, Vec<Value>) {
    let dir = std::env::temp_dir().join(format!(
        "pruv-failure-report-{seconds}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("scratch directory");
    std::fs::write(dir.join("p.pruv"), PROGRAM).expect("write program");
    let out = Command::new(env!("CARGO_BIN_EXE_pruvc"))
        .current_dir(&dir)
        .args(["p.pruv", "--emit", "rs", "-o", "p.rs"])
        .env("PRUV_PROGRESS_SECONDS", seconds)
        .output()
        .expect("run pruvc");
    let _ = std::fs::remove_dir_all(&dir);
    let lines = |bytes: &[u8]| {
        String::from_utf8_lossy(bytes)
            .lines()
            .map(|l| serde_json::from_str(l).expect("a JSON line"))
            .collect()
    };
    (out.status.code(), lines(&out.stdout), lines(&out.stderr))
}

#[test]
fn every_failing_clause_is_reported() {
    let (code, errors, progress) = compile("0");
    assert_eq!(code, Some(1));
    assert!(progress.is_empty(), "0 turns the lines off: {progress:?}");
    let got: Vec<(&str, i64, &str)> = errors
        .iter()
        .map(|e| {
            (
                e["code"].as_str().expect("code"),
                e["line"].as_i64().expect("line"),
                e["message"].as_str().expect("message"),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                "call_requires",
                9,
                "cannot prove precondition of need (line 2) in call"
            ),
            (
                "call_requires",
                9,
                "cannot prove precondition of need (line 3) in call"
            ),
            ("ensures", 18, "cannot prove postcondition (line 14) in two"),
            ("ensures", 18, "cannot prove postcondition (line 15) in two"),
        ]
    );
}

#[test]
fn progress_lines_name_the_condition() {
    let quiet = compile("0");
    // Every condition takes longer than a microsecond.
    let (code, errors, progress) = compile("0.000001");
    assert_eq!((code, &errors), (quiet.0, &quiet.1));
    let slow: Vec<&Value> = progress
        .iter()
        .filter(|l| l["status"] == "slow_condition")
        .collect();
    assert!(
        slow.iter()
            .any(|l| l["function"] == "two" && l["code"] == "ensures" && l["line"] == 18),
        "{progress:?}"
    );
}
