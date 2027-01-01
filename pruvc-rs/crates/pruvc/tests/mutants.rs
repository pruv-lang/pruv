//! `pruvc mutants`: only function bodies are edited, a weak promise is reported and a strong one rejects every edit.

use std::process::Command;

const PROGRAM: &str = r#"// a comment with a + 1 <= b is never edited
pred fn small(x: i64) -> bool {
    return 0 <= x && x < 100;
}

fn weak(a: i64) -> i64
    requires small(a)
    ensures result >= 0
{
    let s: str = "a + 1 <= 2";
    assert len(s) == 10;
    return a + 1;
}

fn strong(a: i64) -> i64
    requires small(a)
    ensures result == a + 2
{
    let t: i64 = a + 1;
    return t + 1;
}
"#;

#[test]
fn weak_promises_are_reported_and_contracts_are_never_edited() {
    let dir = std::env::temp_dir().join(format!("pruv-mutants-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch directory");
    let source = dir.join("a.pruv");
    let report = dir.join("report.json");
    std::fs::write(&source, PROGRAM).expect("write program");
    let status = Command::new(env!("CARGO_BIN_EXE_pruvc"))
        .arg("mutants")
        .arg(&source)
        .arg("-o")
        .arg(&report)
        .status()
        .expect("run pruvc");
    assert!(status.success());
    let text = std::fs::read_to_string(&report).expect("report");
    std::fs::remove_dir_all(&dir).expect("remove scratch directory");
    let json: serde_json::Value = serde_json::from_str(&text).expect("report is JSON");

    let mutants = json["mutants"].as_array().expect("mutants");
    let edits = |function: &str| {
        let mut all: Vec<(String, String, String)> = mutants
            .iter()
            .filter(|m| m["function"] == function)
            .map(|m| {
                let s = |k: &str| m[k].as_str().expect("string").to_string();
                (s("original"), s("changed"), s("verdict"))
            })
            .collect();
        all.sort();
        all
    };
    let row = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
    // nothing from the comment, the string, the assert, `requires` or `ensures`
    assert_eq!(
        edits("weak"),
        [
            row("return a + 1;", "return a + 2;", "passed"),
            row("return a + 1;", "return a - 1;", "rejected"),
            row("return a + 1;", "return a;", "passed"),
        ]
    );
    assert!(edits("strong").iter().all(|(_, _, v)| v == "rejected"));
    assert_eq!(edits("strong").len(), 6);
    assert_eq!(json["summary"]["passed"], 2);
    assert_eq!(json["summary"]["rejected_by"]["ensures"], 7);
    assert_eq!(json["passed"][0]["ensures"][0], "ensures result >= 0");
}
