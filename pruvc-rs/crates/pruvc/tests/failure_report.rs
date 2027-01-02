//! What a rejected or slow proof says: every failing clause of a call and of a return in one run, and the progress
//! lines on stderr (`PRUV_PROGRESS_SECONDS`), which change nothing else.

use serde_json::Value;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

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

/// A passing program whose one function, the method `Number::{method}`, has enough conditions to stay in the verifier
/// for many periods of the watcher thread (20 ms).
fn long_program(method: &str) -> String {
    let asserts: String = (1..=400)
        .map(|k| format!("  assert (x + {k}) * 3 > x * 3 + {k};\n"))
        .collect();
    format!(
        "struct Number {{ value: i64 }}\n\nimpl Number {{\n  fn {method}(self, x: i64) -> i64\n    \
         requires 0 <= x && x < 1000\n  {{\n{asserts}    return x;\n  }}\n}}\n"
    )
}

/// `pruvc` on `program` with this progress interval, in a scratch directory of its own.
fn pruvc(program: &str, seconds: &str) -> (Command, PathBuf) {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "pruv-failure-report-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("scratch directory");
    std::fs::write(dir.join("p.pruv"), program).expect("write program");
    let mut command = Command::new(env!("CARGO_BIN_EXE_pruvc"));
    command
        .current_dir(&dir)
        .args(["p.pruv", "--emit", "rs", "-o", "p.rs"])
        .env("PRUV_PROGRESS_SECONDS", seconds);
    (command, dir)
}

/// Exit code, stdout lines and stderr lines.
fn compile(program: &str, seconds: &str) -> (Option<i32>, Vec<Value>, Vec<Value>) {
    let (mut command, dir) = pruvc(program, seconds);
    let out = command.output().expect("run pruvc");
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
    let (code, errors, progress) = compile(PROGRAM, "0");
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
    let quiet = compile(PROGRAM, "0");
    // Every condition takes longer than a microsecond.
    let (code, errors, progress) = compile(PROGRAM, "0.000001");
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

#[test]
fn a_function_in_progress_is_named_as_written() {
    let (code, _, progress) = compile(&long_program("steps"), "0.001");
    assert_eq!(code, Some(0));
    assert!(
        progress
            .iter()
            .any(|l| l["status"] == "still_proving" && l["function"] == "Number::steps"),
        "{progress:?}"
    );
}

#[test]
fn an_unreadable_stderr_keeps_the_verdict() {
    let (mut command, dir) = pruvc(&long_program("steps"), "0.000001");
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run pruvc");
    // The reader goes away before the first line: every write to stderr fails.
    drop(child.stderr.take());
    let out = child.wait_with_output().expect("wait for pruvc");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn a_stderr_that_is_never_read_keeps_the_verdict() {
    // Every condition prints a line that carries the function name: far more than any pipe holds.
    let (mut command, dir) = pruvc(&long_program(&"s".repeat(600)), "0.000001");
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run pruvc");
    let started = Instant::now();
    while child.try_wait().expect("poll pruvc").is_none() {
        if started.elapsed() > Duration::from_secs(300) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("pruvc is stuck on its stderr");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // `child` still holds the unread end of the stderr pipe here.
    let status = child.wait().expect("wait for pruvc");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(status.code(), Some(0));
}
