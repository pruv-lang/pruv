//! `pruvc mutants`: plant small bugs in function bodies (sites from `pruv_core::plant`), verify each edited program
//! with the same compiler in a child process, and report as JSON the planted bugs that still pass.
//!
//! A verdict is `rejected` (a proof obligation failed), `passed` (verification succeeded: the promises did not
//! notice), `undecided` (the solver gave up or the time limit passed), `invalid` (the edit is not a program: parse,
//! type or borrow error) or `crash`.

use crate::{cli, driver};
use pruv_core::pyjson::{dumps, Json};
use pruv_core::{manifest, modules, plant};
use pruv_proof::obligation::{GAVE_UP_CODES, GAVE_UP_NOTE};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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

/// The child's exit code when the compiler never read the file it was told to replace.
const OVERRIDE_UNREAD: i32 = 4;

/// `[--override FILE TEXT] <compile arguments>`. The parent holds the other end of stdin while it wants the result.
fn verify_one(argv: &[String]) -> i32 {
    std::thread::spawn(|| {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        std::process::exit(3);
    });
    // one JSON line per answer the loaders get, for the parent to compare
    modules::trace_loads(|what, path, answer| {
        let path = path.to_string_lossy();
        println!(
            "{}",
            serde_json::json!({"load": what, "path": path, "answer": answer})
        );
    });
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
            match driver::run(&args) {
                0 if !modules::override_was_read() => OVERRIDE_UNREAD,
                code => code,
            }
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
        // `--flag=value`, `-oFILE` and `-o=FILE`, as the compiler's own parser takes them
        let (flag, mut attached) = match a.split_once('=') {
            Some((flag, v)) if flag.starts_with("--") => (flag, Some(v.to_string())),
            _ => match a.strip_prefix("-o").filter(|v| !v.is_empty()) {
                Some(v) => ("-o", Some(v.strip_prefix('=').unwrap_or(v).to_string())),
                None => (a.as_str(), None),
            },
        };
        let bare = attached.is_none();
        let mut value = || {
            attached
                .take()
                .or_else(|| it.next().cloned())
                .ok_or_else(|| format!("argument {a}: expected one argument"))
        };
        let number = |v: String| {
            v.parse::<usize>()
                .ok()
                .filter(|&n| n > 0)
                .ok_or_else(|| format!("argument {a}: invalid int value: '{v}'"))
        };
        match flag {
            "--jobs" => o.jobs = Some(number(value()?)?),
            "--function" => o.functions.push(value()?),
            "--sample" => o.sample = Some(number(value()?)?),
            "--timeout" => o.timeout = number(value()?)? as u64,
            "--include-unpromised" if bare => o.unpromised = true,
            "--list" if bare => o.list = true,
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
    /// the codes of the errors the solver answered
    decided: Vec<String>,
    errors: Vec<serde_json::Value>,
    /// what the child's loaders saw, in order
    loads: Vec<serde_json::Value>,
}

/// The path of the first load that is not what the unchanged program's run saw. A child may stop early (the planted edit
/// can be a parse error), never see something else.
fn other_load<'a>(base: &[serde_json::Value], loads: &'a [serde_json::Value]) -> Option<&'a str> {
    let mut base = base.iter();
    loads
        .iter()
        .find(|load| base.next() != Some(*load))
        .map(|load| field(load, "path"))
}

/// The path of the first file the unchanged program's run read with other bytes than the mutants are built from.
fn other_source<'a>(
    sources: &HashMap<PathBuf, Vec<u8>>,
    loads: &'a [serde_json::Value],
) -> Option<&'a str> {
    loads
        .iter()
        .filter(|load| field(load, "load") == "read")
        .find(|load| {
            let known = std::fs::canonicalize(field(load, "path"))
                .ok()
                .and_then(|path| sources.get(&path));
            known.map(|bytes| modules::sha256_hex(bytes)).as_deref() != Some(field(load, "answer"))
        })
        .map(|load| field(load, "path"))
}

/// Runs one child verification with a wall-clock limit.
fn child(args: &[String], limit: Duration, log: &Path) -> Result<Verdict, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let file = std::fs::File::create(log).map_err(|e| e.to_string())?;
    let mut process = Command::new(exe)
        .arg("mutants-verify")
        .args(args)
        // closes when this process ends, however it ends: the child then stops
        .stdin(Stdio::piped())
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
    let (loads, rest): (Vec<serde_json::Value>, Vec<serde_json::Value>) = out
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .partition(|v| v.get("load").is_some());
    let errors = rest
        .into_iter()
        .filter(|v| v.get("stage").is_some())
        .collect();
    if status.is_some_and(|s| s.code() == Some(OVERRIDE_UNREAD)) {
        return Err("the compiler never read the edited file; nothing was tested".to_string());
    }
    Ok(Verdict {
        loads,
        ..verdict(status.map(|s| s.code()), errors)
    })
}

fn field<'a>(e: &'a serde_json::Value, key: &str) -> &'a str {
    e.get(key).and_then(|v| v.as_str()).unwrap_or("")
}

/// An error that does not say the obligation is false: the solver gave up, with or without a model of a weaker query.
fn gave_up(e: &serde_json::Value) -> bool {
    GAVE_UP_CODES.contains(&field(e, "code"))
        || e.get("counterexample")
            .is_some_and(|c| c.get(GAVE_UP_NOTE).is_some())
}

fn codes_of<'a>(errors: impl Iterator<Item = &'a serde_json::Value>) -> Vec<String> {
    let codes: BTreeSet<&str> = errors.map(|e| field(e, "code")).collect();
    codes.into_iter().map(str::to_string).collect()
}

/// `exit`: None when the time limit passed, Some(None) when a signal ended the child.
fn verdict(exit: Option<Option<i32>>, errors: Vec<serde_json::Value>) -> Verdict {
    let kind = match exit {
        None => "undecided",
        Some(Some(0)) => "passed",
        Some(Some(1)) if !errors.is_empty() => {
            if errors.iter().any(|e| field(e, "stage") == "internal") {
                "crash"
            } else if errors.iter().any(|e| field(e, "stage") != "verify") {
                "invalid"
            } else if errors.iter().all(gave_up) {
                "undecided"
            } else {
                "rejected"
            }
        }
        _ => "crash",
    };
    let codes = match exit {
        None => vec!["time_limit".to_string()],
        Some(_) => codes_of(errors.iter()),
    };
    Verdict {
        kind,
        codes,
        decided: codes_of(errors.iter().filter(|e| !gave_up(e))),
        errors,
        loads: Vec::new(),
    }
}

/// What caught a rejected mutant, from the failed obligations: a promise of the function (`ensures`, or the contract
/// or law of its trait), a proof step written by a person (invariant, assert, struct invariant, refinement), a safety
/// obligation the verifier adds itself (overflow, index, division, ...), or another contract (a callee's `requires`,
/// termination, cost).
fn caught_by(codes: &[String]) -> &'static str {
    let any = |test: &dyn Fn(&str) -> bool| codes.iter().any(|c| test(c));
    let promise = |c: &str| matches!(c, "ensures" | "trait_contract" | "trait_law");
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
    if any(&promise) {
        "ensures"
    } else if any(&step) {
        "proof_step"
    } else if any(&|c| !other(c)) {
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
            .filter(|(_, v)| v.kind == "rejected" && caught_by(&v.decided) == what)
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
        (
            // of the undecided: every failure came with a model of a weaker query only
            "undecided_with_counterexample",
            num(group
                .iter()
                .filter(|(_, v)| {
                    v.kind == "undecided"
                        && v.codes
                            .iter()
                            .any(|c| c != "time_limit" && !GAVE_UP_CODES.contains(&c.as_str()))
                })
                .count()),
        ),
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

/// A file relative to the folder of the input file; a `--lib` file outside it keeps its full path.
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

/// The order `--sample` takes mutants in: a hash of what is edited, so it cannot depend on the verdicts, on where the
/// sources are or on how the input path is written.
fn sample_key(site: &plant::Site) -> Vec<u8> {
    let id = format!(
        "{}\0{}\0{}\0{}",
        site.module, site.start, site.end, site.new
    );
    Sha256::digest(id.as_bytes()).to_vec()
}

/// The first `n` of a group in `sample_key` order, back in source order.
fn pick(mut group: Vec<&plant::Site>, n: Option<usize>) -> Vec<&plant::Site> {
    if let Some(n) = n.filter(|&n| n < group.len()) {
        group.sort_by_cached_key(|s| sample_key(s));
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

/// The report must not replace what is compiled: a module or a manifest by its name, the input and `--manifest` by
/// identity.
fn report_is_a_source(report: &str, args: &cli::Args) -> bool {
    // the file a link leads to is the one written
    let target = std::fs::canonicalize(report).unwrap_or_else(|_| PathBuf::from(report));
    let name = target
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    name.ends_with(".pruv")
        || name == "pruv.json"
        || [Some(&args.input), args.manifest.as_ref()]
            .into_iter()
            .flatten()
            .any(|source| {
                cli::same_path(report, source)
                    || driver::same_file(Path::new(report), Path::new(source))
            })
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

/// The loaded program and the package manifests of its dependencies.
fn load(args: &cli::Args) -> Result<(modules::Loaded, Vec<PathBuf>), String> {
    let root = Path::new(&args.input);
    let mut manifests = Vec::new();
    let loaded = match &args.manifest {
        Some(m) => {
            let graph = manifest::load_graph(Path::new(m)).map_err(|e| e.into_pruv().message)?;
            manifests.extend(graph.pkgs.iter().map(|p| p.dir.join("pruv.json")));
            manifests.push(PathBuf::from(m));
            modules::load_program_with_manifest(root, &graph)
        }
        None => {
            let libs: Vec<PathBuf> = args.libs.iter().map(PathBuf::from).collect();
            modules::load_program_with_libs(root, &libs)
        }
    };
    let loaded = loaded.map_err(|e| match e {
        modules::LoadError::Io(m) | modules::LoadError::Decode(m) => m,
        modules::LoadError::Lang(e) => e.message,
    })?;
    Ok((loaded, manifests))
}

/// The bytes of every file the program is built from (by canonical path), and the plan made from those bytes.
struct Prepared {
    sources: HashMap<PathBuf, Vec<u8>>,
    plan: plant::Plan,
}

fn prepare(args: &cli::Args) -> Result<Prepared, String> {
    let root = Path::new(&args.input);
    let (first, manifests) = load(args)?;
    let modules = first.g4.iter().flat_map(|g| &g.modules);
    let mut sources = HashMap::new();
    for path in modules
        .filter_map(|m| m.src_path.clone())
        .chain(manifests)
        .chain([root.to_path_buf()])
    {
        let path = std::fs::canonicalize(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        sources.insert(path, bytes);
    }
    // loaded again, so that what is planned is no older than the bytes kept above
    let (mut loaded, _) = load(args)?;
    let plan = plant::plan(&mut loaded.prog, loaded.g4.as_mut(), root, &sources)?;
    Ok(Prepared { sources, plan })
}

/// The files that no longer hold the bytes the mutants were built from.
fn changed(sources: &HashMap<PathBuf, Vec<u8>>) -> Vec<String> {
    let mut all: Vec<String> = sources
        .iter()
        .filter(|(path, bytes)| std::fs::read(path).ok().as_ref() != Some(*bytes))
        .map(|(path, _)| path.to_string_lossy().into_owned())
        .collect();
    all.sort();
    all
}

fn sources_changed(report: &Option<String>, changed: &[String]) -> Result<i32, String> {
    emit(
        report,
        &object(vec![
            ("ok", Json::Bool(false)),
            ("reason", text("source files changed during the run")),
            ("changed", strings(changed)),
        ]),
    )?;
    Ok(1)
}

/// Compiler options that ask for a file; verification stops before most are written, and the trust report would
/// describe whichever planted bug was verified last.
fn output_option(args: &cli::Args) -> Option<&'static str> {
    [
        ("--trust-report", args.trust_report.is_some()),
        ("--owned-header", args.owned_header.is_some()),
        ("--c-header", args.c_header.is_some()),
        ("--abi-manifest", args.abi_manifest.is_some()),
        ("--also-llvm", args.also_llvm.is_some()),
        ("--wasm-glue", args.wasm_glue.is_some()),
        (
            "--rust-bindings",
            args.bindings.is_some() && args.kind != cli::Kind::Ll,
        ),
    ]
    .into_iter()
    .find_map(|(flag, given)| given.then_some(flag))
}

fn command(o: &Options) -> Result<i32, String> {
    let scratch =
        Scratch(std::env::temp_dir().join(format!("pruv-mutants-{}", std::process::id())));
    std::fs::create_dir_all(&scratch.0).map_err(|e| e.to_string())?;
    let mut compile = o.compile.clone();
    compile.push("-o".into());
    // no `.rs` ending: `--backend llvm` derives its Rust bindings path from this one
    compile.push(scratch.0.join("unused").to_string_lossy().into_owned());
    // Unchanged functions are proved once: their records are in the cache the baseline run fills.
    if !compile.iter().any(|a| a.starts_with("--proof-cache")) {
        compile.push("--proof-cache".into());
        compile.push(scratch.0.join("proofs").to_string_lossy().into_owned());
    }
    let args = cli::parse(&compile)?;
    if !args.verify {
        return Err("mutants needs verification (remove --no-verify)".into());
    }
    if let Some(flag) = output_option(&args) {
        return Err(format!("mutants writes no build output (remove {flag})"));
    }
    if let Some(report) = o.report.as_ref().filter(|r| report_is_a_source(r, &args)) {
        return Err(format!(
            "-o {report}: the JSON report would overwrite a source file or a manifest"
        ));
    }
    let limit = Duration::from_secs(o.timeout);
    let matches = |f: &str, w: &str| f == w || f.ends_with(&format!("::{w}"));

    // Read before anything is verified, so that every verdict is about the same bytes. A program that cannot be
    // loaded is reported by the baseline below, with its diagnostics.
    let prepared = prepare(&args);
    if let Ok(p) = &prepared {
        let unknown = |w: &&String| !p.plan.functions.iter().any(|f| matches(f, w));
        if let Some(w) = o.functions.iter().find(unknown) {
            return Err(format!(
                "--function {w}: no such function in the planted files"
            ));
        }
    }

    // The unchanged program must verify first, otherwise nothing is counted.
    let started = Instant::now();
    let mut base_loads = Vec::new();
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
        base_loads = base.loads;
    }
    let baseline_seconds = started.elapsed().as_secs();
    let Prepared { sources, plan } = prepared?;
    if let Some(path) = other_source(&sources, &base_loads) {
        return sources_changed(&o.report, &[path.to_string()]);
    }
    let base_dir = std::fs::canonicalize(&args.input)
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_default();

    let wanted = |f: &str| o.functions.is_empty() || o.functions.iter().any(|w| matches(f, w));
    let sites: Vec<&plant::Site> = plan.sites.iter().filter(|s| wanted(&s.function)).collect();
    let (promised, unpromised): (Vec<&plant::Site>, Vec<&plant::Site>) =
        sites.into_iter().partition(|s| !s.ensures.is_empty());
    let functions_of = |group: &[&plant::Site]| {
        let names: BTreeSet<&str> = group.iter().map(|s| s.function.as_str()).collect();
        names.into_iter().map(str::to_string).collect::<Vec<_>>()
    };
    let with_promise = functions_of(&promised);
    let without_promise = functions_of(&unpromised);
    let planted = (promised.len(), unpromised.len());
    let mut run = pick(promised, o.sample);
    if o.unpromised {
        run.extend(pick(unpromised, o.sample));
    }

    let files: Vec<String> = plan.files.iter().map(|f| shown(f, &base_dir)).collect();
    let without_sites: Vec<&String> = plan.without_sites.iter().filter(|f| wanted(f)).collect();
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
                ("without_sites", strings(&without_sites)),
            ]),
        ),
        (
            "scope",
            object(vec![
                ("files", strings(&files)),
                ("skipped_packages", strings(&plan.skipped_packages)),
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
    // the other files are read from disk by every child: one that saw something else verified another program
    let other: Mutex<Option<String>> = Mutex::new(None);
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        for _ in 0..jobs {
            scope.spawn(|| {
                while !stop.load(Ordering::Relaxed) {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(site) = run.get(i) else { break };
                    let result = sources
                        .get(&site.file)
                        .ok_or_else(|| format!("{}: not read", site.file.display()))
                        .and_then(|bytes| {
                            let text = plant::apply(bytes, site)?;
                            let mut v = edited(site, &text, &compile, limit, &scratch.0, i)?;
                            // the replaced file stands for the bytes the edit was made in
                            let original = modules::sha256_hex(bytes);
                            for load in &mut v.loads {
                                if field(load, "answer") == "replaced" {
                                    load["answer"] = original.as_str().into();
                                }
                            }
                            // one that read nothing was refused its options: `--lib` or the manifest was gone
                            let refused = v.kind == "crash" && v.loads.is_empty();
                            let seen = other_load(&base_loads, &v.loads)
                                .or_else(|| refused.then_some(args.input.as_str()));
                            if let Some(path) = seen {
                                let mut first = other.lock().unwrap_or_else(|e| e.into_inner());
                                first.get_or_insert_with(|| path.to_string());
                                stop.store(true, Ordering::Relaxed);
                            }
                            Ok(v)
                        });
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
                }
            });
        }
    });
    let moved = match other.into_inner().unwrap_or_else(|e| e.into_inner()) {
        Some(path) => vec![path],
        None => changed(&sources),
    };
    if !moved.is_empty() {
        return sources_changed(&o.report, &moved);
    }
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
                fields.push(("caught_by", text(caught_by(&v.decided))));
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

/// Verifies the program with `text` in place of the site's file.
fn edited(
    site: &plant::Site,
    text: &str,
    compile: &[String],
    limit: Duration,
    scratch: &Path,
    i: usize,
) -> Result<Verdict, String> {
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
        // a model of a weaker query does not say the obligation is false
        let mut relaxed = error("verify", "overflow");
        relaxed["counterexample"] = serde_json::json!({"x": 1, "_note": "retry"});
        assert_eq!(kind(Some(Some(1)), vec![relaxed.clone()]), "undecided");
        let v = verdict(
            Some(Some(1)),
            vec![relaxed, error("verify", "call_requires")],
        );
        assert_eq!(
            (v.kind, caught_by(&v.decided)),
            ("rejected", "other_contract")
        );
    }

    #[test]
    fn a_rejection_names_what_caught_it() {
        let by =
            |codes: &[&str]| caught_by(&codes.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(by(&["overflow", "ensures"]), "ensures");
        assert_eq!(by(&["invariant_preserved", "index_oob"]), "proof_step");
        assert_eq!(by(&["index_oob"]), "safety");
        assert_eq!(by(&["call_requires"]), "other_contract");
        assert_eq!(by(&["trait_law", "overflow"]), "ensures");
    }
}
