//! `pruvc mutants`: plant small bugs in function bodies (sites from `pruv_core::plant`), verify each edited program
//! with the same compiler in a child process, and report as JSON the planted bugs that still pass.
//!
//! A verdict is `rejected` (a proof obligation failed), `passed` (verification succeeded: the promises did not
//! notice), `undecided` (the solver gave up or the time limit passed), `invalid` (the edit is not a program: parse,
//! type or borrow error) or `crash`.

use crate::{cli, driver};
use pruv_core::pyjson::{dumps, Json};
use pruv_core::{manifest, modules, plant};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const USAGE: &str = "usage: pruvc mutants in.pruv [--manifest PATH] [--lib DIR] [--rust-extern NAME=PATH] [--proof-cache DIR] [--jobs N] [--function NAME] [--sample N] [--include-unpromised] [--timeout SECONDS] [--list] [-o REPORT.json]";

/// `mutants` is the command; `mutants-verify` is its child process, which verifies one (possibly edited) program.
pub fn dispatch(argv: &[String]) -> Option<i32> {
    match argv.first().map(String::as_str) {
        Some("mutants") => Some(run(&argv[1..])),
        Some("mutants-verify") => Some(verify_one(&argv[1..])),
        _ => None,
    }
}

/// `[--override FILE TEXT] <compile arguments>`
fn verify_one(argv: &[String]) -> i32 {
    let mut rest = argv;
    if let [flag, file, text, tail @ ..] = argv {
        if flag == "--override" {
            let replaced = std::fs::read(text)
                .and_then(|bytes| modules::override_source(Path::new(file), bytes));
            if let Err(e) = replaced {
                println!("{}", driver::internal_json(&format!("--override: {e}")));
                return 3;
            }
            rest = tail;
        }
    }
    match cli::parse(rest) {
        Ok(mut args) => {
            args.verify_only = true;
            driver::run(&args)
        }
        Err(msg) => cli::usage_error(&msg),
    }
}

#[derive(Default)]
struct Options {
    jobs: Option<usize>,
    functions: Vec<String>,
    sample: Option<usize>,
    unpromised: bool,
    timeout: u64,
    list: bool,
    report: Option<String>,
    /// everything else: compile arguments
    compile: Vec<String>,
}

fn options(argv: &[String]) -> Result<Options, String> {
    let mut o = Options {
        timeout: 600,
        ..Options::default()
    };
    let mut it = argv.iter();
    while let Some(a) = it.next() {
        let mut value = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("argument {a}: expected one argument"))
        };
        let number = |v: String| {
            v.parse::<usize>()
                .ok()
                .filter(|&n| n > 0)
                .ok_or_else(|| format!("argument {a}: invalid int value: '{v}'"))
        };
        match a.as_str() {
            "--jobs" => o.jobs = Some(number(value()?)?),
            "--function" => o.functions.push(value()?),
            "--sample" => o.sample = Some(number(value()?)?),
            "--timeout" => o.timeout = number(value()?)? as u64,
            "--include-unpromised" => o.unpromised = true,
            "--list" => o.list = true,
            "-o" => o.report = Some(value()?),
            _ => o.compile.push(a.clone()),
        }
    }
    Ok(o)
}

/// Removes the scratch directory on every exit path.
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Verdict {
    kind: &'static str,
    codes: Vec<String>,
    errors: Vec<serde_json::Value>,
}

/// Runs one child verification with a wall-clock limit.
fn child(args: &[String], limit: Duration, log: &Path) -> Result<Verdict, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let file = std::fs::File::create(log).map_err(|e| e.to_string())?;
    let mut process = Command::new(exe)
        .arg("mutants-verify")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::from(file))
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let start = Instant::now();
    let mut pause = Duration::from_millis(5);
    let status = loop {
        if let Some(status) = process.try_wait().map_err(|e| e.to_string())? {
            break Some(status);
        }
        if start.elapsed() >= limit {
            let _ = process.kill();
            let _ = process.wait();
            break None;
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(100));
    };
    let mut out = String::new();
    std::fs::File::open(log)
        .and_then(|mut f| f.read_to_string(&mut out))
        .map_err(|e| e.to_string())?;
    let errors: Vec<serde_json::Value> = out
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|v| v.get("stage").is_some())
        .collect();
    Ok(verdict(status.map(|s| s.code()), errors))
}

const UNDECIDED: [&str; 5] = [
    "inference_timeout",
    "resource_unknown",
    "verify_resource_limit",
    "verify_timeout",
    "verify_unknown",
];

fn field<'a>(e: &'a serde_json::Value, key: &str) -> &'a str {
    e.get(key).and_then(|v| v.as_str()).unwrap_or("")
}

/// `exit`: None when the time limit passed, Some(None) when a signal ended the child.
fn verdict(exit: Option<Option<i32>>, errors: Vec<serde_json::Value>) -> Verdict {
    let mut codes: Vec<String> = errors
        .iter()
        .map(|e| field(e, "code").to_string())
        .collect();
    codes.sort();
    codes.dedup();
    let kind = match exit {
        None => "undecided",
        Some(Some(0)) => "passed",
        Some(Some(1)) if !errors.is_empty() => {
            if errors.iter().any(|e| field(e, "stage") == "internal") {
                "crash"
            } else if errors.iter().any(|e| field(e, "stage") != "verify") {
                "invalid"
            } else if errors.iter().all(|e| UNDECIDED.contains(&field(e, "code"))) {
                "undecided"
            } else {
                "rejected"
            }
        }
        _ => "crash",
    };
    if exit.is_none() {
        codes = vec!["time_limit".to_string()];
    }
    Verdict {
        kind,
        codes,
        errors,
    }
}

/// What caught a rejected mutant, from the failed obligations: a promise of the function (`ensures`), a proof step
/// written by a person (invariant, assert, struct invariant, refinement), a safety obligation the verifier adds
/// itself (overflow, index, division, ...), or another contract (a callee's `requires`, termination, cost).
fn caught_by(codes: &[String]) -> &'static str {
    let real = || {
        codes
            .iter()
            .map(String::as_str)
            .filter(|c| !UNDECIDED.contains(c))
    };
    let step = |c: &str| {
        matches!(c, "assert" | "assertion" | "struct_invariant")
            || c.starts_with("invariant_")
            || c.starts_with("refinement_")
    };
    let other = |c: &str| {
        matches!(
            c,
            "call_requires" | "cost_bound" | "opaque_total" | "contract_domain"
        ) || c.starts_with("decreases_")
            || c.starts_with("recursive_")
    };
    if real().any(|c| c == "ensures") {
        "ensures"
    } else if real().any(step) {
        "proof_step"
    } else if real().any(|c| !other(c)) {
        "safety"
    } else {
        "other_contract"
    }
}

fn text(s: &str) -> Json {
    Json::str(s)
}

fn num(n: usize) -> Json {
    Json::int(n as i64)
}

fn object(fields: Vec<(&str, Json)>) -> Json {
    Json::Obj(
        fields
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}

/// A child's diagnostic, copied into the report.
fn json_value(v: &serde_json::Value) -> Json {
    match v {
        serde_json::Value::Null => Json::Null,
        serde_json::Value::Bool(b) => Json::Bool(*b),
        serde_json::Value::Number(n) => Json::Num(n.to_string()),
        serde_json::Value::String(s) => text(s),
        serde_json::Value::Array(a) => Json::Arr(a.iter().map(json_value).collect()),
        serde_json::Value::Object(o) => {
            Json::Obj(o.iter().map(|(k, v)| (k.clone(), json_value(v))).collect())
        }
    }
}

fn strings<S: AsRef<str>>(items: &[S]) -> Json {
    Json::Arr(items.iter().map(|s| text(s.as_ref())).collect())
}

/// The counts of one group of run mutants.
fn summary(group: &[(&plant::Site, &Verdict)]) -> Json {
    let count = |kind: &str| group.iter().filter(|(_, v)| v.kind == kind).count();
    let by = |what: &str| {
        group
            .iter()
            .filter(|(_, v)| v.kind == "rejected" && caught_by(&v.codes) == what)
            .count()
    };
    let mut codes: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, v) in group.iter().filter(|(_, v)| v.kind != "passed") {
        for c in &v.codes {
            *codes.entry(c).or_default() += 1;
        }
    }
    object(vec![
        ("run", num(group.len())),
        ("rejected", num(count("rejected"))),
        ("passed", num(count("passed"))),
        ("undecided", num(count("undecided"))),
        ("invalid", num(count("invalid"))),
        ("crash", num(count("crash"))),
        (
            "rejected_by",
            object(vec![
                ("ensures", num(by("ensures"))),
                ("proof_step", num(by("proof_step"))),
                ("safety", num(by("safety"))),
                ("other_contract", num(by("other_contract"))),
            ]),
        ),
        (
            "error_codes",
            Json::Obj(
                codes
                    .into_iter()
                    .map(|(c, n)| (c.to_string(), num(n)))
                    .collect(),
            ),
        ),
    ])
}

fn shown(file: &Path, base: &Path) -> String {
    file.strip_prefix(base)
        .unwrap_or(file)
        .to_string_lossy()
        .into_owned()
}

fn describe(site: &plant::Site, base: &Path) -> Vec<(&'static str, Json)> {
    vec![
        ("function", text(&site.function)),
        ("file", text(&shown(&site.file, base))),
        ("line", Json::int(site.line)),
        ("col", Json::int(site.col)),
        ("original", text(&site.original)),
        ("changed", text(&site.changed)),
    ]
}

/// The order `--sample` takes mutants in: a hash of what is edited, so it cannot depend on the verdicts.
fn sample_key(site: &plant::Site, base: &Path) -> Vec<u8> {
    let id = format!(
        "{}\0{}\0{}\0{}",
        shown(&site.file, base),
        site.start,
        site.end,
        site.new
    );
    Sha256::digest(id.as_bytes()).to_vec()
}

/// The first `n` of a group in `sample_key` order, back in source order.
fn pick<'a>(
    mut group: Vec<&'a plant::Site>,
    n: Option<usize>,
    base: &Path,
) -> Vec<&'a plant::Site> {
    if let Some(n) = n.filter(|&n| n < group.len()) {
        group.sort_by_cached_key(|s| sample_key(s, base));
        group.truncate(n);
        group.sort_by(|a, b| (&a.file, a.start).cmp(&(&b.file, b.start)));
    }
    group
}

fn emit(report: &Option<String>, json: &Json) -> Result<(), String> {
    let out = dumps(json);
    match report {
        Some(path) => std::fs::write(path, out + "\n").map_err(|e| format!("{path}: {e}")),
        None => {
            println!("{out}");
            Ok(())
        }
    }
}

fn run(argv: &[String]) -> i32 {
    match options(argv).and_then(|o| command(&o)) {
        Ok(code) => code,
        Err(msg) => {
            println!("{USAGE}");
            eprintln!("pruvc: error: {msg}");
            2
        }
    }
}

fn command(o: &Options) -> Result<i32, String> {
    let scratch =
        Scratch(std::env::temp_dir().join(format!("pruv-mutants-{}", std::process::id())));
    std::fs::create_dir_all(&scratch.0).map_err(|e| e.to_string())?;
    let mut compile = o.compile.clone();
    compile.push("-o".into());
    compile.push(scratch.0.join("unused.rs").to_string_lossy().into_owned());
    // Unchanged functions are proved once: their records are in the cache the baseline run fills.
    if !compile.iter().any(|a| a.starts_with("--proof-cache")) {
        compile.push("--proof-cache".into());
        compile.push(scratch.0.join("proofs").to_string_lossy().into_owned());
    }
    let args = cli::parse(&compile)?;
    if !args.verify {
        return Err("mutants needs verification (remove --no-verify)".into());
    }
    let limit = Duration::from_secs(o.timeout);

    // The unchanged program must verify first, otherwise nothing is counted.
    let started = Instant::now();
    if !o.list {
        let base = child(
            &compile,
            limit.max(Duration::from_secs(3600)),
            &scratch.0.join("base.log"),
        )?;
        if base.kind != "passed" {
            let errors: Vec<Json> = base.errors.iter().map(json_value).collect();
            emit(
                &o.report,
                &object(vec![
                    ("ok", Json::Bool(false)),
                    ("reason", text("the unchanged program does not verify")),
                    ("verdict", text(base.kind)),
                    ("errors", Json::Arr(errors)),
                ]),
            )?;
            return Ok(1);
        }
    }
    let baseline_seconds = started.elapsed().as_secs();

    let root = Path::new(&args.input);
    let loaded = match &args.manifest {
        Some(m) => {
            let graph = manifest::load_graph(Path::new(m)).map_err(|e| e.into_pruv().message)?;
            modules::load_program_with_manifest(root, &graph)
        }
        None => {
            let libs: Vec<PathBuf> = args.libs.iter().map(PathBuf::from).collect();
            modules::load_program_with_libs(root, &libs)
        }
    }
    .map_err(|e| match e {
        modules::LoadError::Io(m) | modules::LoadError::Decode(m) => m,
        modules::LoadError::Lang(e) => e.message,
    })?;
    let plan = plant::plan(&loaded.prog, loaded.g4.as_ref(), root)?;
    let base_dir = root
        .parent()
        .and_then(|p| std::fs::canonicalize(p).ok())
        .unwrap_or_default();
    // module paths are canonical; the legacy single file is the argument as written
    let base_dir = if loaded.g4.is_some() {
        base_dir
    } else {
        root.parent().map(Path::to_path_buf).unwrap_or_default()
    };

    let wanted = |f: &str| {
        o.functions.is_empty()
            || o.functions
                .iter()
                .any(|w| f == w || f.ends_with(&format!("::{w}")))
    };
    let sites: Vec<&plant::Site> = plan.sites.iter().filter(|s| wanted(&s.function)).collect();
    let (promised, unpromised): (Vec<&plant::Site>, Vec<&plant::Site>) =
        sites.into_iter().partition(|s| !s.ensures.is_empty());
    let functions_of = |group: &[&plant::Site]| {
        let mut names: Vec<&str> = group.iter().map(|s| s.function.as_str()).collect();
        names.sort();
        names.dedup();
        names.iter().map(|s| s.to_string()).collect::<Vec<_>>()
    };
    let with_promise = functions_of(&promised);
    let without_promise = functions_of(&unpromised);
    let planted = (promised.len(), unpromised.len());
    let mut run = pick(promised, o.sample, &base_dir);
    if o.unpromised {
        run.extend(pick(unpromised, o.sample, &base_dir));
    }

    let head = vec![
        ("ok", Json::Bool(true)),
        (
            "functions",
            object(vec![
                ("with_ensures", strings(&with_promise)),
                ("without_ensures", strings(&without_promise)),
                (
                    "used_by_contracts_not_edited",
                    strings(&plan.spec_functions),
                ),
            ]),
        ),
        (
            "planted",
            object(vec![
                ("with_ensures", num(planted.0)),
                ("without_ensures", num(planted.1)),
            ]),
        ),
        ("sample_per_group", o.sample.map_or(Json::Null, num)),
    ];
    if o.list {
        let mut json = head;
        json.push((
            "mutants",
            Json::Arr(run.iter().map(|s| object(describe(s, &base_dir))).collect()),
        ));
        emit(&o.report, &object(json))?;
        return Ok(0);
    }

    let jobs = o
        .jobs
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, usize::from))
        .min(run.len().max(1));
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let results: Vec<Mutex<Option<Result<Verdict, String>>>> =
        run.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..jobs {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(site) = run.get(i) else { break };
                let result = edited(site, &compile, limit, &scratch.0, i);
                if let Ok(v) = &result {
                    let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                    eprintln!(
                        "{n}/{} {} {}:{} {} {}",
                        run.len(),
                        v.kind,
                        shown(&site.file, &base_dir),
                        site.line,
                        site.function,
                        v.codes.join(",")
                    );
                }
                *results[i].lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
            });
        }
    });
    let mut verdicts = Vec::new();
    for slot in results {
        let result = slot
            .into_inner()
            .unwrap_or_else(|e| e.into_inner())
            .ok_or("a mutant was not run")?;
        verdicts.push(result?);
    }

    let all: Vec<(&plant::Site, &Verdict)> = run.iter().copied().zip(&verdicts).collect();
    let (main, rest): (Vec<_>, Vec<_>) = all.iter().partition(|(s, _)| !s.ensures.is_empty());
    let passed: Vec<Json> = all
        .iter()
        .filter(|(_, v)| v.kind == "passed")
        .map(|(s, _)| {
            let mut fields = describe(s, &base_dir);
            fields.push(("ensures", strings(&s.ensures)));
            object(fields)
        })
        .collect();
    let mutants: Vec<Json> = all
        .iter()
        .map(|(s, v)| {
            let mut fields = describe(s, &base_dir);
            fields.push(("verdict", text(v.kind)));
            if v.kind == "rejected" {
                fields.push(("caught_by", text(caught_by(&v.codes))));
            }
            fields.push(("codes", strings(&v.codes)));
            fields.push(("has_ensures", Json::Bool(!s.ensures.is_empty())));
            object(fields)
        })
        .collect();
    let mut json = head;
    json.push(("summary", summary(&main)));
    if o.unpromised {
        json.push(("summary_without_ensures", summary(&rest)));
    }
    json.push(("baseline_seconds", num(baseline_seconds as usize)));
    json.push(("seconds", num(started.elapsed().as_secs() as usize)));
    json.push(("passed", Json::Arr(passed)));
    json.push(("mutants", Json::Arr(mutants)));
    emit(&o.report, &object(json))?;
    Ok(0)
}

/// Writes the edited copy of the site's file and verifies the program with it.
fn edited(
    site: &plant::Site,
    compile: &[String],
    limit: Duration,
    scratch: &Path,
    i: usize,
) -> Result<Verdict, String> {
    let chars = plant::read_normalized(&site.file)?;
    let mut text: String = chars[..site.start].iter().collect();
    text.push_str(&site.new);
    text.extend(&chars[site.end..]);
    let copy = scratch.join(format!("{i}.pruv"));
    let log = scratch.join(format!("{i}.log"));
    std::fs::write(&copy, text).map_err(|e| e.to_string())?;
    let mut args = vec![
        "--override".to_string(),
        site.file.to_string_lossy().into_owned(),
        copy.to_string_lossy().into_owned(),
    ];
    args.extend_from_slice(compile);
    // one proof thread per child: the children already run side by side
    args.extend(["--jobs".to_string(), "1".to_string()]);
    let result = child(&args, limit, &log);
    let _ = std::fs::remove_file(copy);
    let _ = std::fs::remove_file(log);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(stage: &str, code: &str) -> serde_json::Value {
        serde_json::json!({"stage": stage, "code": code})
    }

    #[test]
    fn verdicts_keep_undecided_and_invalid_out_of_rejected() {
        let kind = |exit, errors| verdict(exit, errors).kind;
        assert_eq!(kind(Some(Some(0)), vec![]), "passed");
        assert_eq!(kind(None, vec![]), "undecided");
        assert_eq!(
            kind(Some(Some(1)), vec![error("verify", "verify_timeout")]),
            "undecided"
        );
        assert_eq!(
            kind(
                Some(Some(1)),
                vec![
                    error("verify", "verify_timeout"),
                    error("verify", "overflow")
                ]
            ),
            "rejected"
        );
        assert_eq!(
            kind(Some(Some(1)), vec![error("type", "type_mismatch")]),
            "invalid"
        );
        assert_eq!(kind(Some(Some(3)), vec![error("internal", "x")]), "crash");
        assert_eq!(kind(Some(None), vec![]), "crash");
    }

    #[test]
    fn a_rejection_names_what_caught_it() {
        let by =
            |codes: &[&str]| caught_by(&codes.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(by(&["overflow", "ensures"]), "ensures");
        assert_eq!(by(&["invariant_preserved", "index_oob"]), "proof_step");
        assert_eq!(by(&["index_oob"]), "safety");
        assert_eq!(by(&["call_requires", "verify_timeout"]), "other_contract");
    }
}
