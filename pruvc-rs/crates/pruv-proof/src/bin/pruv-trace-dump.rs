//! Usage: pruv-trace-dump [--infer] [--no-verify] [--trust-callers] [--contract-budget N] FILE
//! (any other "--" option or a wrong FILE count exits with code 2). options is {"infer","no_verify"}.
//! `--no-verify`: do not run verification (obligations [], no timeout_ms). --trust-callers and --contract-budget do not affect proofs.
//! `--infer`: options {"infer":true}, and a top-level "inference" (array of per-loop report records; [] even on read/parse/check errors) is added.
//! Takes one file (a new process per input: `_MODEL_SEQ` starts at 0) and writes one line to stdout.
//! The output must be byte-identical to the Python `diff_py_adapter.trace_result(path, True)` passed through `json.dumps(sort_keys=True, ensure_ascii=False)`:
//!   {"errors":[...], "obligations":[{"attempts":[{"lemmas","reason_unknown","result","rlimit","seed","smt2","status","timeout_ms"}],
//!    "cand","code","col","fn","line","phase","round","seq"[,"skipped"]}],
//!    "options":{"infer":false}, "schema":"pruv-trace-v2", "timeout_ms":N}
//! On a parse/check error, errors holds that single error, obligations is an empty list and timeout_ms is absent (options is always present).
//! An internal prover failure puts a single `internal_error` in errors (obligations recorded so far and timeout_ms are kept).
//! Read/decode failures yield internal_error like the adapter (Python exception sentence, pruv_core::pyio).

use std::io::Write;

use pruv_core::pyjson::{dumps_sorted, Json};
use pruv_proof::obligation::{adapter_obligations_json, Trace};
use pruv_proof::symbolic::TIMEOUT_MS;
use pruv_proof::{verify_program_opts, VerifyOptions};

/// The adapter's `internal_err(e)`.
fn internal_err(msg: &str) -> Json {
    Json::Obj(vec![
        ("stage".to_string(), Json::str("internal")),
        ("line".to_string(), Json::int(0)),
        ("col".to_string(), Json::int(0)),
        ("code".to_string(), Json::str("internal_error")),
        ("message".to_string(), Json::str(msg)),
        ("fix".to_string(), Json::str("")),
    ])
}

/// infer: only with `--infer` is a top-level `inference` (report record array) emitted (adapter: present as `[]` even on read/parse/check errors).
fn output(
    errors: Vec<Json>,
    trace: &Trace,
    timeout: Option<u32>,
    infer: bool,
    no_verify: bool,
    inference: Vec<Json>,
) -> String {
    let mut kv = vec![
        ("schema".to_string(), Json::str("pruv-trace-v2")),
        (
            "options".to_string(),
            Json::Obj(vec![
                ("infer".to_string(), Json::Bool(infer)),
                ("no_verify".to_string(), Json::Bool(no_verify)),
            ]),
        ),
        ("errors".to_string(), Json::Arr(errors)),
        ("obligations".to_string(), adapter_obligations_json(trace)),
    ];
    if trace.reruns != 0 {
        kv.push((
            "proof_cache".to_string(),
            Json::Obj(vec![("reruns".to_string(), Json::int(trace.reruns as i64))]),
        ));
    }
    if let Some(t) = timeout {
        kv.push(("timeout_ms".to_string(), Json::int(t as i64)));
    }
    if infer {
        kv.push(("inference".to_string(), Json::Arr(inference)));
    }
    dumps_sorted(&Json::Obj(kv))
}

fn run(
    path: &std::ffi::OsStr,
    infer: bool,
    no_verify: bool,
    cache_dir: Option<std::path::PathBuf>,
    jobs: Option<usize>,
) -> String {
    // Like the adapter's trace_result, read/decode failures are also reported as internal_error (Python exception sentence).
    // G4: through the module loader (an explicit-mode root also reads its declared module files)
    let loaded = match pruv_core::modules::load_program(std::path::Path::new(path)) {
        Ok(l) => Ok(l),
        Err(pruv_core::modules::LoadError::Io(msg))
        | Err(pruv_core::modules::LoadError::Decode(msg)) => {
            return output(
                vec![internal_err(&msg)],
                &Trace::adapter(),
                None,
                infer,
                no_verify,
                Vec::new(),
            )
        }
        Err(pruv_core::modules::LoadError::Lang(e)) => Err(e),
    };
    let mut errors: Vec<Json> = Vec::new();
    let mut trace = Trace::adapter();
    let mut timeout: Option<u32> = None;
    let mut report: Vec<Json> = Vec::new();
    match loaded {
        Err(e) => errors.push(e.to_json_value()),
        Ok(l) => {
            let mut prog = l.prog;
            let mut g4 = l.g4;
            let checked = match g4.as_mut() {
                Some(g) => pruv_core::check::check_explicit(&mut prog, g, &[]),
                None => pruv_core::check::check(&mut prog),
            };
            match checked {
                Err(e) => errors.push(e.to_json_value()),
                Ok(tt) => {
                    // --no-verify: do not run verification (obligations [], no timeout_ms). G9: the rust backend (the default
                    // code generator here) lowers G9 programs; no guard for legacy programs (as tests/diff_py_adapter.py).
                    let mut internal = false;
                    if !no_verify {
                        timeout = Some(TIMEOUT_MS);
                        // G4b-3: this crate's version, not pruvc's, so the tool's records never mix with the ones pruvc writes.
                        let proof_cache = cache_dir.map(|d| {
                            std::sync::Arc::new(pruv_proof::proof_cache::ProofCache::new(
                                d,
                                env!("CARGO_PKG_VERSION"),
                            ))
                        });
                        let opts = VerifyOptions {
                            infer,
                            proof_cache,
                            jobs,
                            ..Default::default()
                        };
                        let rep = if infer { Some(&mut report) } else { None };
                        match verify_program_opts(&prog, &tt, Some(&mut trace), &opts, rep) {
                            Ok(errs) => {
                                errors.extend(errs.iter().map(|e| e.to_json_value()));
                            }
                            Err(msg) => {
                                internal = true;
                                errors.push(internal_err(&msg));
                            }
                        }
                    }
                    // G5 / G4 (as tests/diff_py_adapter.py): no guard here; the adapter's code generator is the Rust
                    // source backend, which lowers inout parameters and explicit visibility programs
                    let _ = internal;
                }
            }
        }
    }
    output(errors, &trace, timeout, infer, no_verify, report)
}

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    // Separate options (starting with "--") from FILE. Known option: --infer.
    let mut files: Vec<std::ffi::OsString> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    let mut jobs = None;
    let usage = |msg: String| -> usize {
        eprintln!("pruv-trace-dump: {msg}");
        std::process::exit(2)
    };
    let mut infer = false;
    let mut no_verify = false;
    let mut cache_dir: Option<std::path::PathBuf> = None;
    let mut args = args.into_iter();
    while let Some(a) = args.next() {
        let s = a.to_string_lossy().into_owned();
        if s == "--jobs" || s.starts_with("--jobs=") {
            let value = s
                .strip_prefix("--jobs=")
                .map(String::from)
                .or_else(|| args.next().map(|v| v.to_string_lossy().into_owned()))
                .unwrap_or_default();
            jobs = Some(pruv_proof::parse_jobs(&value).unwrap_or_else(usage));
        } else if s == "--infer" {
            infer = true;
        } else if s == "--no-verify" {
            no_verify = true;
        } else if s == "--proof-cache" {
            match args.next() {
                Some(d) => cache_dir = Some(std::path::PathBuf::from(d)),
                None => {
                    eprintln!("pruv-trace-dump: --proof-cache needs a value");
                    std::process::exit(2);
                }
            }
        } else if s == "--trust-callers" {
            // No effect on proofs: just accept it.
        } else if s == "--contract-budget" {
            // Takes one value (no effect on proofs). A missing value is a usage error.
            if args.next().is_none() {
                eprintln!("pruv-trace-dump: --contract-budget needs a value");
                std::process::exit(2);
            }
        } else if a.to_string_lossy().starts_with("--") {
            unknown.push(a.to_string_lossy().into_owned());
        } else {
            files.push(a);
        }
    }
    if !unknown.is_empty() {
        eprintln!("pruv-trace-dump: unknown option(s): {}", unknown.join(" "));
        std::process::exit(2);
    }
    if files.len() != 1 {
        eprintln!("usage: pruv-trace-dump [OPTIONS] FILE");
        std::process::exit(2);
    }
    pruv_proof::resolve_jobs(jobs, usize::MAX).unwrap_or_else(usage);
    let path = files.remove(0);
    // Run on a 1GB-stack thread for deeply nested input (parser, checker and symbolic execution are all recursive).
    let handle = std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(move || run(&path, infer, no_verify, cache_dir, jobs));
    // A panic or thread-creation failure exits with a nonzero code so the differential tool counts it as rs_crash.
    let line = match handle.map(|h| h.join()) {
        Ok(Ok(s)) => s,
        _ => {
            eprintln!("pruv-trace-dump: internal failure");
            std::process::exit(3);
        }
    };
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    if lock.write_all(line.as_bytes()).is_err()
        || lock.write_all(b"\n").is_err()
        || lock.flush().is_err()
    {
        std::process::exit(1);
    }
}
