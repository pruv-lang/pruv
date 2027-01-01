//! `pruvc mutants`: only function bodies are edited, a weak promise is reported and a strong one rejects every edit.

use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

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

/// A scratch folder with sources, removed when the test ends.
struct Dir(PathBuf);
impl Dir {
    fn new(name: &str, files: &[(&str, &str)]) -> Dir {
        let dir =
            Dir(std::env::temp_dir()
                .join(format!("pruv-mutants-test-{name}-{}", std::process::id())));
        std::fs::create_dir_all(&dir.0).expect("scratch directory");
        for (file, text) in files {
            std::fs::write(dir.0.join(file), text).expect("write program");
        }
        dir
    }

    /// `pruvc mutants ROOT ARGS`, run in the folder: the exit code and the report (Null when none was written).
    fn mutants(&self, root: &str, args: &[&str]) -> (i32, Value) {
        let report = self.0.join("report.json");
        let _ = std::fs::remove_file(&report);
        let status = pruvc(&self.0)
            .arg("mutants")
            .arg(root)
            .args(args)
            .arg(format!("-o{}", report.display()))
            .status()
            .expect("run pruvc");
        (status.code().expect("exit code"), read(&report))
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn pruvc(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pruvc"));
    command.current_dir(dir).stdout(Stdio::null());
    command
}

fn read(report: &Path) -> Value {
    match std::fs::read_to_string(report) {
        Ok(text) => serde_json::from_str(&text).expect("report is JSON"),
        Err(_) => Value::Null,
    }
}

fn strings(v: &Value) -> Vec<&str> {
    let list = v.as_array().expect("list");
    list.iter().map(|x| x.as_str().expect("string")).collect()
}

#[test]
fn weak_promises_are_reported_and_contracts_are_never_edited() {
    let dir = Dir::new("verdicts", &[("a.pruv", PROGRAM)]);
    let (status, json) = dir.mutants("a.pruv", &[]);
    assert_eq!(status, 0);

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

#[test]
fn a_build_output_option_is_refused_and_nothing_is_written() {
    let dir = Dir::new("output", &[("a.pruv", PROGRAM)]);
    for option in [
        &["--trust-report", "trust.json"][..],
        &["--trust-report=trust.json"][..],
    ] {
        let out = pruvc(&dir.0)
            .args(["mutants", "a.pruv", "-o", "report.json"])
            .args(option)
            .output()
            .expect("run pruvc");
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(error.contains("writes no build output"), "{error}");
        assert_eq!(out.status.code(), Some(2), "{option:?}");
        assert!(!dir.0.join("report.json").exists());
    }
    assert!(!dir.0.join("trust.json").exists());
}

#[test]
fn a_source_changed_during_the_run_counts_nothing() {
    let dir = Dir::new("changed", &[("a.pruv", PROGRAM)]);
    let report = dir.0.join("report.json");
    let mut run = pruvc(&dir.0)
        .args(["mutants", "a.pruv", "--jobs=1", "-o"])
        .arg(&report)
        .stderr(Stdio::piped())
        .spawn()
        .expect("run pruvc");
    let mut lines = BufReader::new(run.stderr.take().expect("stderr")).lines();
    // the first verdict is in, the others are still to come
    lines.next().expect("a progress line").expect("text");
    std::fs::write(dir.0.join("a.pruv"), format!("// moved\n{PROGRAM}")).expect("edit");
    let after: Vec<String> = lines.map(|l| l.expect("text")).collect();
    assert_eq!(run.wait().expect("pruvc").code(), Some(1));
    // every mutant was built from the bytes read at the start
    assert!(after.iter().all(|l| !l.contains(" invalid ")), "{after:?}");
    let json = read(&report);
    assert_eq!(json["ok"], false);
    assert_eq!(strings(&json["changed"]).len(), 1);
    assert!(json["summary"].is_null());
}

const METHODS: &str = r#"struct A { n: i64 }
struct B { n: i64 }
impl A {
    fn size(self) -> i64
        requires 0 <= self.n && self.n < 100
    {
        return self.n + 1;
    }
}
impl B {
    fn size(self) -> i64
        requires 0 <= self.n && self.n < 100
        ensures result >= 0
    {
        return self.n + 1;
    }
}
fn of_a(a: A) -> i64
    requires 0 <= a.n && a.n < 100
    ensures result == a.size()
{
    return a.size();
}
"#;

const MAIN: &str = r#"mod a;
mod b;
pub fn top(x: i64) -> i64
    requires 0 <= x && x < 100
    ensures result == crate::a::width(x)
{
    return crate::a::width(x);
}
"#;

const PART: &str = r#"pub fn width(x: i64) -> i64
    requires 0 <= x && x < 100
    ensures result >= 0
{
    return x + 1;
}
"#;

#[test]
fn only_the_function_a_contract_calls_is_left_alone() {
    let dir = Dir::new(
        "names",
        &[
            ("m.pruv", METHODS),
            ("main.pruv", MAIN),
            ("a.pruv", PART),
            ("b.pruv", PART),
        ],
    );
    for (root, spec, planted) in [
        ("m.pruv", "A__size", "B__size"),
        ("main.pruv", "a::width", "b::width"),
    ] {
        let (status, json) = dir.mutants(root, &["--list"]);
        assert_eq!(status, 0);
        let functions = &json["functions"];
        assert_eq!(strings(&functions["used_by_contracts_not_edited"]), [spec]);
        assert_eq!(strings(&functions["with_ensures"]), [planted]);
    }
    let (status, _) = dir.mutants("main.pruv", &["--list", "--function", "sise"]);
    assert_eq!(status, 2);
}

#[test]
fn the_sample_does_not_depend_on_the_folder_or_the_spelling_of_the_input() {
    let big = "pub fn total(x: i64) -> i64\n    requires 0 <= x && x < 100\n    ensures result >= 0\n{\n    \
               return x + 1 + x + 2 + x + 3 + x + 4;\n}\n";
    let files = [("main.pruv", MAIN), ("a.pruv", PART), ("b.pruv", big)];
    let one = Dir::new("copy-one", &files);
    let two = Dir::new("copy-two", &files);
    let absolute = two.0.join("main.pruv").display().to_string();
    let sample = |dir: &Dir, root: &str| {
        let (status, json) = dir.mutants(root, &["--list", "--sample=3"]);
        assert_eq!(status, 0);
        assert_eq!(strings(&json["scope"]["files"]).len(), 3);
        json["mutants"].clone()
    };
    let first = sample(&one, "main.pruv");
    assert_eq!(first.as_array().expect("mutants").len(), 3);
    assert_eq!(first[0]["file"], "b.pruv");
    assert_eq!(first, sample(&one, "./main.pruv"));
    assert_eq!(first, sample(&two, "main.pruv"));
    assert_eq!(first, sample(&two, &absolute));
}

#[test]
fn closure_bodies_are_edited_as_code_of_their_function() {
    let callbacks = r#"fn apply(f: Fn(i64) -> i64, x: i64) -> i64 { return f(x); }
fn run(k: i64) -> i64
    requires 0 <= k && k < 100
    ensures result >= 0
{
    let mut v: Vec<i64> = vec_new::<i64>();
    vec_push(inout v, k);
    vec_sort_by_key::<i64>(inout v, |a: i64| -> i64 { return a - 1; });
    let r: i64 = apply(|y: i64| -> i64 { return y + 2; }, k);
    return k;
}
"#;
    // a module may only pass sort closures
    let sorted = r#"pub fn run(k: i64) -> i64
    ensures result == k
{
    let mut v: Vec<i64> = vec_new::<i64>();
    vec_push(inout v, k);
    vec_sort_by_key::<i64>(inout v, |a: i64| -> i64 { return a / 2 + 3; });
    return k;
}
"#;
    let root = "mod s;\npub fn top() -> i64 { return crate::s::run(3); }\n";
    let dir = Dir::new(
        "closures",
        &[
            ("c.pruv", callbacks),
            ("main.pruv", root),
            ("s.pruv", sorted),
        ],
    );
    for (input, function, edits) in [
        ("c.pruv", "run", vec!["return a + 1;", "return y - 2;"]),
        ("main.pruv", "s::run", vec!["return a / 2 - 3;"]),
    ] {
        let (status, json) = dir.mutants(input, &["--list"]);
        assert_eq!(status, 0);
        assert_eq!(strings(&json["functions"]["with_ensures"]), [function]);
        let listed = json["mutants"].as_array().expect("mutants").iter();
        let changed: Vec<&str> = listed.filter_map(|m| m["changed"].as_str()).collect();
        for edit in edits {
            assert!(changed.iter().any(|c| c.contains(edit)), "{changed:?}");
        }
    }
}

#[test]
fn an_override_the_compiler_never_reads_is_an_error() {
    let dir = Dir::new("unread", &[("a.pruv", PROGRAM), ("other.pruv", PROGRAM)]);
    let verify = |replaced: &str| {
        let mut child = pruvc(&dir.0)
            .args(["mutants-verify", "--override", replaced, "a.pruv"])
            .args(["a.pruv", "-o", "a.rs"])
            .stdin(Stdio::piped())
            .spawn()
            .expect("run pruvc");
        // held open while the result is wanted
        let stdin = child.stdin.take();
        let status = child.wait().expect("pruvc").code();
        drop(stdin);
        status
    };
    assert_eq!(verify("a.pruv"), Some(0));
    assert_eq!(verify("other.pruv"), Some(4));
}
