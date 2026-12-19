//! Compile pipeline, in exactly the order of Python `compile_file`:
//! read -> parse -> check -> (verify) -> generation per output kind -> files are written only after all the text has been produced.

use crate::cli::{Args, Kind};
use pruv_core::ast::Program;
use pruv_core::diagnostic::PruvError;
#[cfg(feature = "llvm")]
use pruvc::{
    link::{self, RuntimeChoice},
    runtime::{self, Variant},
    target::Target,
};
use std::io::Write;
use std::path::Path;

/// The C entry shim of exe. `main__pruv_entry` is the `define internal void` emitted by llvmgen::entry_of (a unit main with no arguments).
#[cfg(feature = "llvm")]
const MAIN_SHIM: &str = "define i32 @main() {\n  call void @main__pruv_entry()\n  ret i32 0\n}\n";

/// G4 A3: the C entry shim of an explicit-mode program. The root `pub fn main` is a host entry, so `pruv_abi_main` (an
/// external wrapper that calls the checked entry or the body as the build mode requires) exists for it and for no child
/// module's `main` (those carry resolved stems and no ABI symbol).
#[cfg(feature = "llvm")]
const MAIN_SHIM_G4: &str = "define i32 @main() {\n  call void @pruv_abi_main()\n  ret i32 0\n}\n";

enum Fail {
    /// Language and proof errors (one line each, exit 1).
    Lang(Vec<PruvError>),
    /// New build diagnostics (stage link/codegen, exit 1). The second is the raw text to leave on stderr.
    Build(PruvError, Option<String>),
    /// Internal error (exit 3).
    Internal(String),
}

fn out_line(s: &str) {
    let stdout = std::io::stdout();
    let mut l = stdout.lock();
    let _ = l.write_all(s.as_bytes());
    let _ = l.write_all(b"\n");
    let _ = l.flush();
}

/// String escaping identical to the Python `json.dumps` default (ensure_ascii=True).
fn push_ascii_json_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if c >= ' ' && c <= '~' => out.push(c),
            c => {
                let mut buf = [0u16; 2];
                for u in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{:04x}", u));
                }
            }
        }
    }
    out.push('"');
}

/// One internal-error JSON line (same key order and separators as Python).
pub fn internal_json(msg: &str) -> String {
    let mut s = String::from("{\"stage\": \"internal\", \"line\": 0, \"col\": 0, \"code\": \"internal_error\", \"message\": ");
    push_ascii_json_str(&mut s, msg);
    s.push_str(", \"fix\": \"\"}");
    s
}

/// Runs the pipeline and returns the exit code.
pub fn run(a: &Args) -> i32 {
    // G4b-1 (same place as pruvc.py main): load the manifest graph after the option checks. A manifest diagnostic is
    // printed and ends the run with exit 1, before the root match check.
    let graph = match &a.manifest {
        Some(m) => match pruv_core::manifest::load_graph(Path::new(m)) {
            Ok(g) => {
                let prog = g.program();
                let root = pruv_core::manifest::join_rel(&prog.dir, &prog.root);
                if !same_file(&root, Path::new(&a.input)) {
                    return crate::cli::usage_error(
                        "--manifest root does not match the input file",
                    );
                }
                Some(g)
            }
            Err(e) => {
                out_line(&e.into_pruv().to_cli_json());
                return 1;
            }
        },
        None => None,
    };
    match compile(a, graph.as_ref()) {
        Ok(()) => {
            out_line("{\"ok\": true}");
            0
        }
        Err(Fail::Lang(errs)) => {
            for e in &errs {
                out_line(&e.to_cli_json());
            }
            1
        }
        Err(Fail::Build(e, raw)) => {
            if let Some(t) = raw {
                eprintln!("{}", t.trim_end());
            }
            out_line(&e.to_cli_json());
            1
        }
        Err(Fail::Internal(m)) => {
            out_line(&internal_json(&m));
            3
        }
    }
}

/// os.path.samefile with a missing file counting as "not the same" (device and inode on unix).
fn same_file(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (std::fs::metadata(a), std::fs::metadata(b)) {
            (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        match (a.canonicalize(), b.canonicalize()) {
            (Ok(x), Ok(y)) => x == y,
            _ => false,
        }
    }
}

// The failure message matches the OSError of Python open(path, "w") (audit must-fix 1).
fn write_text(path: &str, text: &str) -> Result<(), Fail> {
    std::fs::write(path, text)
        .map_err(|e| Fail::Internal(pruv_core::pyio::io_error_message(Path::new(path), &e)))
}

fn generate(
    a: &Args,
    prog: &Program,
    g4: Option<&pruv_core::modules::G4>,
    plan: Option<&pruv_core::mono::SpecPlan>,
) -> Result<(String, String), Fail> {
    // Both object and textual emitters need the selected target's aggregate return ABI.
    use pruv_core::abi::AbiTarget;
    let abi = match a
        .target
        .as_ref()
        .map(|t| t.public)
        .or_else(pruvc::target::host_public)
    {
        Some("x86_64-pc-windows-msvc") => AbiTarget::WinX64,
        Some("aarch64-apple-darwin") => AbiTarget::AppleArm64,
        _ => AbiTarget::SysV,
    };
    // G6 A3: foreign_checks reaches the shim helpers; a G6 construct outside G6_SPEC 13.1 is a codegen/unsupported_type
    // diagnostic (nothing is written), like Python's PruvError from gen_llvm.
    let result = if let Some(plan) = plan {
        pruv_core::llvmgen::gen_llvm_with_plan(
            prog,
            g4,
            plan,
            a.verify,
            a.trust_callers,
            a.budget,
            abi,
            &a.foreign_checks,
            a.kind == Kind::Napi,
        )
    } else {
        pruv_core::llvmgen::gen_llvm_concrete_ex(
            prog,
            a.verify,
            a.trust_callers,
            a.budget,
            abi,
            &a.foreign_checks,
        )
    };
    result.map_err(|e| match e {
        pruv_core::codegen::GenError::Diag(p) => Fail::Lang(vec![p]),
        pruv_core::codegen::GenError::Msg(m) => Fail::Internal(m),
    })
}

/// G6_SPEC 13.1: `--emit exe|obj` of a G6 program needs the Rust host build (the shim lives in the generated bindings).
fn foreign_target_error(prog: &Program, g4: Option<&pruv_core::modules::G4>) -> Option<PruvError> {
    for f in &prog.functions {
        let mut location = None;
        pruv_core::foreign_shim::walk_stmts(&f.body, &mut |node| {
            if let pruv_core::foreign_shim::Node::Expr(pruv_core::ast::Expr::Call(call)) = node {
                // Width queries lower to integer comparisons and need no Unicode host shim.
                if matches!(call.name.as_str(), "string_lowercase" | "string_nfc")
                    || call.name.starts_with("pruv_unicode_")
                        && !matches!(
                            call.name.as_str(),
                            "pruv_unicode_len_utf8" | "pruv_unicode_len_utf16"
                        )
                {
                    location.get_or_insert((call.line, call.col));
                }
            }
        });
        if let Some((line, col)) = location {
            return Some(PruvError::new(
                "codegen",
                line,
                col,
                "foreign_target",
                "Unicode methods on LLVM require the generated Rust bindings",
                "use --backend llvm --rust-bindings PATH and compile the bindings with rustc",
            ));
        }
    }
    if let Some(e) = pruv_core::bindings::owned_collection_abi_error(prog, g4) {
        return Some(e);
    }
    if (pruv_core::foreign::first_g6_use(prog).is_none()
        || pruv_core::foreign_shim::native_collection_only(prog, g4))
        && !pruv_core::foreign::uses_files(prog)
    {
        return None;
    }
    Some(PruvError::new(
        "codegen",
        0,
        0,
        "foreign_target",
        "a G6 program on the LLVM backend needs the Rust host build (generated bindings compiled by rustc)",
        "emit LLVM IR and Rust bindings (--backend llvm --rust-bindings PATH) and compile the bindings with rustc",
    ))
}

#[cfg(feature = "llvm")]
fn need_target(a: &Args) -> Result<&Target, Fail> {
    a.target
        .as_ref()
        .ok_or_else(|| Fail::Internal("target was not resolved".to_string()))
}

/// Errors of compile_ir_to_object: target and emission problems become a codegen diagnostic (exit 1), defects in the IR itself become an internal error.
#[cfg(feature = "llvm")]
fn codegen_fail(e: pruvc::Error) -> Fail {
    match e.code {
        "llvm_target" | "llvm_emit" | "target_mismatch" | "unsupported" | "unsupported_target" => {
            Fail::Build(PruvError::new("codegen", 0, 0, e.code, e.message, ""), None)
        }
        _ => Fail::Internal(e.to_string()),
    }
}

/// Turns an error of link::link into the link diagnostic of design §3.
#[cfg(feature = "llvm")]
fn link_fail(e: pruvc::Error) -> Fail {
    match e.code {
        "io" | "no_main" | "invalid_argument" | "object_read" | "llvm_error" => {
            Fail::Internal(e.to_string())
        }
        "link_spawn" => Fail::Build(
            PruvError::new("link", 0, 0, "linker_missing", e.message, ""),
            None,
        ),
        "link_failed" => {
            // The diagnostic gets one cause line (the linker's error/ld: line, warnings excluded, the first line if none); the raw linker text goes to stderr (audit recommendation)
            let first = e
                .message
                .lines()
                .find(|l| {
                    !l.contains("warning")
                        && (l.contains("error") || l.trim_start().starts_with("ld:"))
                })
                .or_else(|| e.message.lines().next())
                .unwrap_or("")
                .to_string();
            Fail::Build(
                PruvError::new("link", 0, 0, "link_failed", first, ""),
                Some(e.message),
            )
        }
        code => Fail::Build(PruvError::new("link", 0, 0, code, e.message, ""), None),
    }
}

/// The exe entry point: must be `fn main() -> ()` with no parameters.
/// `name` is the program-level name of the entry: "main" for a legacy program, the root module's resolved identity (G4).
#[cfg(feature = "llvm")]
fn check_entry(prog: &Program, name: &str) -> Result<(), Fail> {
    let m = prog.functions.iter().find(|f| f.name == name);
    if m.map_or(false, |f| f.params.is_empty() && f.ret == "unit") {
        return Ok(());
    }
    let (line, col) = m.map_or((0, 0), |f| (f.line, f.col));
    Err(Fail::Build(
        PruvError::new(
            "link",
            line,
            col,
            "exe_entry",
            "--emit exe needs `fn main() -> ()` without parameters",
            "add `fn main() -> () ! io { ... }`",
        ),
        None,
    ))
}

/// target_runtime_missing if the target is not the host or has no built-in runtime.
#[cfg(feature = "llvm")]
fn check_runtime(target: &Target) -> Result<(), Fail> {
    let msg = if !target.is_host() {
        Some(format!(
            "cannot build an executable for non-host target {} (this build embeds the runtime for {} only)",
            target.public,
            runtime::EMBEDDED_TARGET
        ))
    } else {
        runtime::object(target, Variant::Malloc, false)
            .err()
            .map(|e| e.message)
    };
    match msg {
        None => Ok(()),
        Some(m) => Err(Fail::Build(
            PruvError::new("link", 0, 0, "target_runtime_missing", m, ""),
            None,
        )),
    }
}

/// G4b-2 (G4B_SPEC section 6 rules 7-8): runs mono and the Rust-source generator in memory (whatever the emit kind) with
/// `verified` = the verify flag, keeps only the trust data, and writes the report. A language error of the collection is
/// the compile's result (the same error would stop Rust-source output); no report is written then.
fn write_trust_report(
    a: &Args,
    path: &str,
    prog: &Program,
    g4: Option<&pruv_core::modules::G4>,
    graph: Option<&pruv_core::manifest::Graph>,
    cache: Option<&pruv_proof::proof_cache::ProofCache>,
    mcache: Option<&pruv_proof::proof_cache::ModuleRecords>,
) -> Result<(), Fail> {
    let plan: Option<Program> = if pruv_core::typeinfo::first_g3_use(prog).is_some() || g4.is_some()
    {
        match pruv_core::mono::specialize_g4(prog, g4) {
            Ok(p) => Some(p.program),
            Err(pruv_core::mono::MonoError::Limit(e)) => return Err(Fail::Lang(vec![e])),
            Err(pruv_core::mono::MonoError::Internal(m)) => return Err(Fail::Internal(m)),
        }
    } else {
        None
    };
    let cprog: &Program = plan.as_ref().unwrap_or(prog);
    if let Some(e) = pruv_core::typeinfo::g2_unimplemented_error(
        cprog,
        "codegen",
        None,
        &["array_u8", "array_u16", "array_bool", "str"],
        None,
    ) {
        return Err(Fail::Lang(vec![e]));
    }
    let data = pruv_core::codegen::gen_rust_trust_data(
        cprog,
        a.verify,
        a.trust_callers,
        a.budget,
        &a.foreign_checks,
        &a.rust_extern_specs,
    )
    .map_err(|e| match e {
        pruv_core::codegen::GenError::Diag(p) => Fail::Lang(vec![p]),
        pruv_core::codegen::GenError::Msg(m) => Fail::Internal(m),
    })?;
    let text =
        crate::trust_report::build(a, g4, graph, &data, cache, mcache).map_err(Fail::Internal)?;
    write_text(path, &text)
}

fn compile(a: &Args, graph: Option<&pruv_core::manifest::Graph>) -> Result<(), Fail> {
    #[cfg(not(feature = "llvm"))]
    if matches!(a.kind, Kind::Obj | Kind::Exe) {
        return Err(Fail::Build(
            PruvError::new(
                "codegen",
                0,
                0,
                "llvm_disabled",
                "--emit obj and --emit exe require a compiler built with LLVM",
                "use --emit rs or rebuild pruvc with the default llvm feature",
            ),
            None,
        ));
    }
    // G4: the root file plus its declared module files (a legacy root is the plain parse). A read failure or UTF-8 decode
    // failure of the root is an internal error (handled like Python open().read()).
    // Exceeding the depth limit is reported by the parser as stage "internal" (exit 3, like Python RecursionError).
    let libs: Vec<std::path::PathBuf> = a.libs.iter().map(std::path::PathBuf::from).collect();
    let loading = match graph {
        Some(g) => pruv_core::modules::load_program_with_manifest(Path::new(&a.input), g),
        None => pruv_core::modules::load_program_with_libs(Path::new(&a.input), &libs),
    };
    let loaded = loading.map_err(|e| match e {
        pruv_core::modules::LoadError::Io(m) | pruv_core::modules::LoadError::Decode(m) => {
            Fail::Internal(m)
        }
        pruv_core::modules::LoadError::Lang(e) => {
            if e.stage == "internal" {
                Fail::Internal(e.message)
            } else {
                Fail::Lang(vec![e])
            }
        }
    })?;
    let mut prog = loaded.prog;
    let mut g4 = loaded.g4;
    if !a.napi_entry.is_empty() {
        pruv_core::napi::select_entries(&mut prog, g4.as_mut(), &a.napi_entry)
            .map_err(|e| Fail::Lang(vec![e]))?;
    }
    let checked = match g4.as_mut() {
        Some(g) => pruv_core::check::check_explicit_target(
            &mut prog,
            g,
            &a.rust_extern,
            (a.kind == Kind::Napi).then_some(a.napi_state.as_slice()),
        ),
        None => pruv_core::check::check_with_externs(&mut prog, &a.rust_extern),
    };
    let tt = checked.map_err(|e| Fail::Lang(vec![e]))?;
    // G4 A1: the staging guard of explicit visibility mode now comes after the proof (below), like Python compile_file.
    // G9 A3: both back ends lower G9 programs; the G9 staging guard is gone from the driver.
    // G6: the Rust source backend lowers foreign calls and collections (A2); the LLVM backend (and --also-llvm) lowers
    // the G6_SPEC 13.1 subset (A3) and rejects everything else with codegen/unsupported_type inside the LLVM generator
    // (after verification, so verification errors win; same as Python compile_file). The native paths (--emit obj|exe),
    // which Python does not have, cannot link the Rust shim: codegen/foreign_target (G6_SPEC 13.1). That check fires
    // after verification; with --no-verify a File-free program gets it before the notice.
    let g6_native = matches!(a.kind, Kind::Obj | Kind::Exe);
    // G10 proc A3: both back ends lower Process and ProcessArgs; the proc staging guard is gone from the driver.
    if a.verify {
        // G4b-3: the cache exists only when --proof-cache is given and verification runs (--no-verify never touches it).
        let cache: Option<std::rc::Rc<pruv_proof::proof_cache::ProofCache>> =
            a.proof_cache.as_ref().map(|d| {
                std::rc::Rc::new(pruv_proof::proof_cache::ProofCache::new(
                    std::path::PathBuf::from(d),
                    env!("CARGO_PKG_VERSION"),
                ))
            });
        // PR1: module records exist only when --module-cache is given and verification runs; only an explicit-module
        // program (G4, resolved) gets a plan, any other program verifies exactly as without the flag.
        let mcache: Option<std::rc::Rc<pruv_proof::proof_cache::ModuleRecords>> =
            a.module_cache.as_ref().map(|d| {
                std::rc::Rc::new(pruv_proof::proof_cache::ModuleRecords::new(
                    std::path::PathBuf::from(d),
                    env!("CARGO_PKG_VERSION"),
                ))
            });
        let modules = match (&mcache, g4.as_ref()) {
            (Some(r), Some(g)) => {
                pruv_proof::proof_cache::module_plan(&prog, g, r.clone(), a.infer)
                    .map(std::rc::Rc::new)
            }
            _ => None,
        };
        let errs = if a.infer {
            let opts = pruv_proof::VerifyOptions {
                infer: true,
                proof_cache: cache.clone(),
                modules,
            };
            let mut report: Vec<pruv_core::pyjson::Json> = Vec::new();
            let r = pruv_proof::verify_program_opts(
                &prog,
                &tt,
                None,
                &opts,
                if a.show_inferred {
                    Some(&mut report)
                } else {
                    None
                },
            );
            // On an internal error (Err), Python prints nothing because of the exception. The record is left only when Ok (even if there is a verification error).
            let errs = r.map_err(Fail::Internal)?;
            for rec in &report {
                eprintln!("{}", pruv_core::pyjson::dumps_sorted(rec));
            }
            errs
        } else {
            let opts = pruv_proof::VerifyOptions {
                infer: false,
                proof_cache: cache.clone(),
                modules,
            };
            pruv_proof::verify_program_opts(&prog, &tt, None, &opts, None)
                .map_err(Fail::Internal)?
        };
        pruv_core::check::opaque_inline(&mut prog, g4.as_mut(), true); // P13o: contract applications of opaque functions become bodies
                                                                       // G4b-2: the trust report is written after verification, proved or not, before the proof errors are returned
        if let Some(p) = &a.trust_report {
            write_trust_report(
                a,
                p,
                &prog,
                g4.as_ref(),
                graph,
                cache.as_deref(),
                mcache.as_deref(),
            )?;
        }
        if !errs.is_empty() {
            return Err(Fail::Lang(errs));
        }
    } else {
        // G4b-2: with --no-verify the report comes right where verification would have been
        pruv_core::check::opaque_inline(&mut prog, g4.as_mut(), false); // P13o: same place as after verification
        if let Some(p) = &a.trust_report {
            write_trust_report(a, p, &prog, g4.as_ref(), graph, None, None)?;
        }
        // Pre-G10 order for File-free native programs: with --no-verify, foreign_target fires before the notice.
        if g6_native
            && pruv_core::foreign::g7_target_error(&prog).is_none()
            && !pruv_core::foreign::uses_files(&prog)
        {
            if let Some(e) = foreign_target_error(&prog, g4.as_ref()) {
                return Err(Fail::Lang(vec![e]));
            }
        }
        if a.infer && a.show_inferred {
            eprintln!("{{\"status\": \"skipped_no_verify\"}}");
        }
    }
    // G7 A3: native targets cannot link the scoped-thread bridge.
    if g6_native {
        if let Some(e) = pruv_core::foreign::g7_target_error(&prog) {
            return Err(Fail::Lang(vec![e]));
        }
    }
    if g6_native {
        if let Some(e) = foreign_target_error(&prog, g4.as_ref()) {
            return Err(Fail::Lang(vec![e]));
        }
    }
    // G3 A3/A4 (same place as in Python compile_file): every backend (rust, llvm, also --also-llvm) specializes generic
    // programs through the shared plan (mono.rs) and generates from the concrete program. G4 A2: explicit mode always goes
    // through the plan (it names every function and type by its Rust stem). G4 A3: the LLVM backend generates explicit
    // programs too (no staging guard); the executable shim of `--emit exe` targets only the root `main`.
    let mut plan = None;
    if pruv_core::typeinfo::first_g3_use(&prog).is_some() || g4.is_some() {
        match pruv_core::mono::specialize_g4(&prog, g4.as_ref()) {
            Ok(result) => plan = Some(result),
            Err(pruv_core::mono::MonoError::Limit(e)) => return Err(Fail::Lang(vec![e])), // no output at all
            Err(pruv_core::mono::MonoError::Internal(m)) => return Err(Fail::Internal(m)),
        }
    }
    if a.kind == Kind::Napi && a.also_llvm.is_none() {
        pruv_core::napi::input_slices(plan.as_mut().map_or(&mut prog, |plan| &mut plan.program));
    }
    let gprog: &Program = plan.as_ref().map_or(&prog, |plan| &plan.program);
    // G2: even after verify, reject array types that do not yet have a code-generation layer.
    // A4, A5: [u8] and [bool] are allowed on every path (rust, llvm, ll, obj, exe, also_llvm).
    let g2_err = pruv_core::typeinfo::g2_unimplemented_error(
        gprog,
        "codegen",
        None,
        &["array_u8", "array_u16", "array_bool", "str"],
        None,
    ); // G2 B2
    if let Some(e) = g2_err {
        return Err(Fail::Lang(vec![e]));
    }
    match a.kind {
        // Stage 7: the Rust-source backend. Like Python compile_file, all the text (rs, and with --also-llvm also ll and bindings)
        // is produced first and only then are files written (on a generator error no file is written). Write order: OUT, LL, RS.
        Kind::Rs | Kind::Napi => {
            // Resolve --napi-async before generation: selected entries convert every argument eagerly.
            let napi_async = if a.kind == Kind::Napi {
                pruv_core::napi::select_async(gprog, &a.napi_sync, &a.napi_async)
                    .map_err(|e| Fail::Lang(vec![e]))?
            } else {
                Default::default()
            };
            let (rs_text, manifest, uses_proc_run) = if a.kind == Kind::Napi {
                pruv_core::codegen::gen_rust_napi_states(
                    gprog,
                    a.verify,
                    a.budget,
                    &a.foreign_checks,
                    &a.rust_extern_specs,
                    &napi_async,
                    &a.napi_state,
                )
            } else {
                pruv_core::codegen::gen_rust_concrete_with_entries(
                    gprog,
                    a.verify,
                    a.trust_callers,
                    a.budget,
                    &a.foreign_checks,
                    &a.rust_extern_specs,
                    a.proven_entries,
                )
                .map(|(s, m)| (s, m, false))
            }
            .map_err(|e| match e {
                // G9 A2: a runtime requires the Rust backend cannot lower yet is a diagnostic (Python PruvError)
                pruv_core::codegen::GenError::Diag(p) => Fail::Lang(vec![p]),
                pruv_core::codegen::GenError::Msg(m) => Fail::Internal(m),
            })?;
            let mut llvm_texts = match &a.also_llvm {
                Some(_) => Some(generate(a, &prog, g4.as_ref(), plan.as_ref())?),
                None => None,
            };
            // WASMOUT: the wasm32 wrappers go after the generated source (cfg-gated, so the file still builds natively)
            let mut rs_text = rs_text;
            if a.kind == Kind::Napi {
                let options = pruv_core::napi::Options {
                    sync: &a.napi_sync,
                    asynchronous: &napi_async,
                    states: &a.napi_state,
                    owned_output: a.napi_owned_output,
                    external_string: a.napi_external_string,
                    uses_proc_run,
                    fs_reader: a.rust_extern.iter().any(|name| name == "pruv_fs"),
                };
                if a.verify && a.foreign_checks != "all" && a.also_llvm.is_none() {
                    pruv_core::napi::specialize_rows(&mut rs_text, gprog, &napi_async);
                }
                let wrappers = pruv_core::napi::node_glue(&mut rs_text, gprog, &options)
                    .map_err(|e| Fail::Lang(vec![e]))?;
                if let Some((_, bindings)) = &mut llvm_texts {
                    let glue = pruv_core::napi::llvm_glue(&rs_text, gprog, &options, a.verify)
                        .map_err(|e| Fail::Lang(vec![e]))?;
                    *bindings = format!("mod pruv_impl {{\n{bindings}\n}}\n{glue}");
                }
                rs_text.push_str(&wrappers);
            }
            let glue = match &a.wasm_glue {
                Some(path) => {
                    let p = Path::new(path);
                    let wasm_file = format!(
                        "{}.wasm",
                        p.file_stem().and_then(|s| s.to_str()).unwrap_or("pruv")
                    );
                    let source = Path::new(&a.input)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or(&a.input)
                        .to_string();
                    let (rs_more, js) = pruv_core::wasm::wasm_glue(
                        &rs_text, gprog, &source, &wasm_file,
                    )
                    .map_err(|m| {
                        Fail::Build(PruvError::new("codegen", 0, 0, "wasm_glue", m, ""), None)
                    })?;
                    rs_text.push_str(&rs_more);
                    Some((path, js))
                }
                None => None,
            };
            // Module paths for the public types of modules (crate::a::T as a::T), after every generated part
            rs_text.push_str(&pruv_core::emit_common::module_type_paths(
                gprog,
                &a.rust_extern,
            ));
            write_text(&a.out, &rs_text)?;
            if let Some((path, js)) = &glue {
                write_text(path, js)?;
            }
            if let Some(m) = &manifest {
                // G6_SPEC 12.4: <out>.foreign.json, only for a program that uses G6
                write_text(&format!("{}.foreign.json", a.out), m)?;
            } else {
                remove_stale_manifest(&a.out)?;
            }
            if let (Some((ll, rs)), Some((ir, bindings))) = (&a.also_llvm, llvm_texts) {
                write_text(ll, &ir)?;
                write_text(rs, &bindings)?;
            }
            Ok(())
        }
        Kind::Ll => {
            let (ir, bindings) = generate(a, &prog, g4.as_ref(), plan.as_ref())?;
            // Same order as Python: IR first, then the bindings
            write_text(&a.out, &ir)?;
            remove_stale_manifest(&a.out)?;
            if let Some(path) = &a.owned_header {
                write_text(path, &pruv_core::bindings::owned_header(gprog))?;
            }
            if let Some(path) = &a.abi_manifest {
                write_text(path, &pruv_core::abi_manifest::abi_manifest(gprog, &ir))?;
            }
            match &a.bindings {
                Some(b) => write_text(b, &bindings),
                None => Err(Fail::Internal("missing bindings path".to_string())),
            }
        }
        #[cfg(not(feature = "llvm"))]
        Kind::Obj | Kind::Exe => unreachable!("native output rejected before loading"),
        #[cfg(feature = "llvm")]
        Kind::Obj => {
            let target = need_target(a)?;
            let (ir, bindings) = generate(a, &prog, g4.as_ref(), plan.as_ref())?;
            // LGD5-S1: a native object is never an LTO input, so raw and `__typed` entries share one entry body
            let ir = pruv_core::llvm_inline::one_entry_body(ir);
            // The object is built in a temporary folder and moved to -o only on success (an existing file is not touched on failure)
            let tmp = tempfile::tempdir().map_err(|e| Fail::Internal(format!("tempdir: {e}")))?;
            let obj = tmp.path().join("out.o");
            pruvc::llvm::compile_ir_to_object(ir.as_bytes(), &a.input, target, &a.cpu, &obj)
                .map_err(codegen_fail)?;
            std::fs::copy(&obj, &a.out).map_err(|e| {
                Fail::Internal(pruv_core::pyio::io_error_message(Path::new(&a.out), &e))
            })?;
            remove_stale_manifest(&a.out)?;
            if let Some(path) = &a.owned_header {
                write_text(path, &pruv_core::bindings::owned_header(gprog))?;
            }
            if let Some(path) = &a.abi_manifest {
                write_text(path, &pruv_core::abi_manifest::abi_manifest(gprog, &ir))?;
            }
            match &a.bindings {
                Some(b) => write_text(b, &bindings),
                None => Ok(()),
            }
        }
        #[cfg(feature = "llvm")]
        Kind::Exe => {
            let target = need_target(a)?;
            // G4 A3: in explicit mode the program main is the root module's `pub fn main` only (its resolved identity,
            // `g4.main`); a child module's `pub fn main` is an ordinary function and never the entry
            let entry_name: &str = match &g4 {
                Some(g) => g.main.as_deref().unwrap_or(""),
                None => "main",
            };
            check_entry(&prog, entry_name)?;
            check_runtime(target)?;
            let (mut ir, _) = generate(a, &prog, g4.as_ref(), plan.as_ref())?;
            if !ir.ends_with('\n') {
                ir.push('\n');
            }
            ir.push('\n');
            ir.push_str(if g4.is_some() {
                MAIN_SHIM_G4
            } else {
                MAIN_SHIM
            });
            let tmp = tempfile::tempdir().map_err(|e| Fail::Internal(format!("tempdir: {e}")))?;
            let obj = tmp.path().join("prog.o");
            pruvc::llvm::compile_ir_to_object(ir.as_bytes(), &a.input, target, &a.cpu, &obj)
                .map_err(codegen_fail)?;
            link::link(&[obj], Path::new(&a.out), target, RuntimeChoice::Malloc)
                .map_err(link_fail)?;
            remove_stale_manifest(&a.out)
        }
    }
}

/// HW2-3: only a Rust-source build of a G6 program writes <out>.foreign.json; any other build to the same -o
/// must not leave the previous build's manifest behind (cli rejects --manifest naming this path)
fn remove_stale_manifest(out: &str) -> Result<(), Fail> {
    let stale = format!("{out}.foreign.json");
    // the output just written may resolve to the manifest path (e.g. -o is a symlink to it): never delete it
    let same_file = match (std::fs::canonicalize(out), std::fs::canonicalize(&stale)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if !same_file && Path::new(&stale).is_file() {
        std::fs::remove_file(&stale).map_err(|e| {
            Fail::Internal(pruv_core::pyio::io_error_message(Path::new(&stale), &e))
        })?;
    }
    Ok(())
}
