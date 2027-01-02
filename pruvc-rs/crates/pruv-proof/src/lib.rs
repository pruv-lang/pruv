//! pruv-proof: a crate porting the z3 layer of the Python `pruvc/verify.py`.
//!
//! Layout (same structure as verify.py):
//! - `sys`        : a small wrapper over z3-sys. **unsafe lives only in this module** (see `deny` below).
//! - `model`      : `Opt`/`Res` Datatype, user struct/enum `Model`, `_MODEL_SEQ`
//! - `symbolic`   : `State`/`Arr`/`FnVerifier`: fresh, wf, havoc, aggregate lemmas, expression `ev`, domain `dom`, statement `exec`, `run`
//! - `obligation` : `prove` (pc → guard → (lemmas) → Not(ob), rlimit-decided with a wall-clock safety net, seen key), counterexample `cex`/`fmt_val`, trace
//! - `witness`    : witnesses for a `forall ... exists` goal (instances of same-shape premises, matched facts)
//! - `samples`    : builders hand-porting the obligations of the 6 sample .pruv files (prototype; used by `pruv-proof-spike`)
//!
//! The public entry point is [`verify_program`]. For the same input, the SMT-LIB text passed to z3 per obligation, the verdicts and the error JSON
//! must be byte-identical to Python (SPEC §6).
//!
//! Why use sys directly instead of the high-level `z3` crate: the SMT text must match z3py character for character
//! (SPEC §6), and the high-level crate may differ from z3py in quantifier weight/qid, how Datatypes are created, etc.
//! The `z3` dependency is kept only to pull in z3-sys/z3-src via `vendored`.
#![deny(unsafe_code)]

#[allow(unsafe_code)]
pub mod sys;

mod fn_cache;
mod fn_key;
pub mod infer;
pub mod model;
pub mod obligation;
mod pool;
mod progress;
pub mod proof_cache;
pub mod samples;
pub mod store;
pub mod symbolic;
mod witness;

use pruv_core::ast::Program;
use pruv_core::diagnostic::PruvError;
use pruv_core::typeinfo::TypeTable;

use crate::model::{decls_from_ast, next_seq, Model, Prelude};
use crate::obligation::Trace;
use crate::sys::Z3;

/// Full version string of the running libz3 (counterpart of Python `z3.get_full_version()`).
pub fn z3_full_version() -> String {
    sys::full_version()
}

/// verify.py `verify_program(prog)` (line 864). Returns the proof errors of a program that passed checking, in function/obligation order.
///
/// - Python creates one `Model` for the whole program (incrementing `_MODEL_SEQ` once) shared by all functions. Here
///   the sequence number is taken once, and for each function the `Model` is rebuilt in a fresh z3 context with the same number (the expression text is identical).
/// - `tt` is unused: Python also builds a fresh `TypeTable(prog)` inside `Model(prog)` (the same table the checker built).
/// - `rec`: adapter trace recording (`Trace::adapter()`). If None, nothing is recorded.
/// - A Python exception (internal failure) becomes `Err(message)` — errors gathered so far are discarded (Python likewise returns no value on an exception).
pub fn verify_program(
    prog: &Program,
    tt: &TypeTable,
    rec: Option<&mut Trace>,
) -> Result<Vec<PruvError>, String> {
    verify_program_opts(prog, tt, rec, &VerifyOptions::default(), None)
}

/// `verify_program` with an optional proof cache (G4b-3).
pub fn verify_program_cached(
    prog: &Program,
    tt: &TypeTable,
    rec: Option<&mut Trace>,
    cache: Option<std::sync::Arc<proof_cache::ProofCache>>,
) -> Result<Vec<PruvError>, String> {
    verify_program_opts(
        prog,
        tt,
        rec,
        &VerifyOptions {
            infer: false,
            proof_cache: cache,
            ..Default::default()
        },
        None,
    )
}

/// Verification options.
#[derive(Clone, Debug, Default)]
pub struct VerifyOptions {
    pub jobs: Option<usize>,
    /// `--infer`: per function, run template Houdini invariant inference (infer.rs) and verify together with the surviving candidates.
    pub infer: bool,
    /// `--proof-cache DIR` (G4b-3). None: no extra work.
    pub proof_cache: Option<std::sync::Arc<proof_cache::ProofCache>>,
    /// `--module-cache DIR` (docs/G4B_SPEC.md 7.8): skip and record whole modules. None: no extra work.
    pub modules: Option<std::rc::Rc<proof_cache::ModulePlan>>,
}

/// verify.py `verify_program(prog, rec, infer, report)`. `infer=false` keeps the existing path unchanged.
/// If `report` is Some, per-loop report records (docs/STAGE1_B_INFER.md §5) are pushed in function order, then loop number order
/// (after finishing each function: even if a later function fails internally, earlier functions' records remain).
/// In inference mode a fresh z3 context (+Prelude, Model with the same seq) is created per function, per search round and per final verification.
pub fn verify_program_opts(
    prog: &Program,
    _tt: &TypeTable,
    rec: Option<&mut Trace>,
    opts: &VerifyOptions,
    report: Option<&mut Vec<pruv_core::pyjson::Json>>,
) -> Result<Vec<PruvError>, String> {
    let _drain = progress::Drain;
    // G3: the verifier handles generics (no guard here); the code generators and the driver still reject them.
    // The structured `[T]` is never a G2 hit (the plain `[i64]` is not either), so "array" needs no skip entry.
    if let Some(e) = pruv_core::typeinfo::g2_unimplemented_error(
        prog,
        "verify",
        None,
        &["array_u8", "array_u16", "array_bool", "str"],
        None,
    ) {
        return Ok(vec![e]);
    } // G2
      // Module records apply only without a trace and without an inference report (as in Python).
      // A plan is used once: consumed here even when trace/report turn records off, so a later call cannot reuse its keys.
    let plan = opts.modules.as_deref().filter(|p| !p.spent.replace(true));
    let records = rec.is_none() && report.is_none();
    let plan = if records { plan } else { None };
    let mut local = Trace::off();
    let trace: &mut Trace = match rec {
        Some(t) => t,
        None => &mut local,
    };
    trace.reruns = 0;
    let decls = decls_from_ast(&prog.types);
    let seq = next_seq();
    let g9model = {
        // Python builds the Model first regardless of the function count: a model construction failure occurs even with no functions.
        let z = Z3::new();
        let pre = Prelude::new(&z);
        Model::for_program(&z, &pre, &decls, prog, seq)?.is_g9()
    };
    let shared = symbolic::ProgramInput::new(prog);
    let sh = pool::FnShared {
        prog,
        shared: &shared,
        decls: &decls,
        seq,
        infer: opts.infer,
        adapter: trace.adapter,
        record: trace.record,
        report: report.is_some(),
        cache: None,
    };
    fn_cache::Run {
        prog,
        shared: &shared,
        cache: opts.proof_cache.as_ref(),
        plan,
        records,
        infer: opts.infer,
        g9model,
    }
    .verify(sh, trace, report, opts.jobs)
}

pub fn parse_jobs(value: &str) -> Result<usize, String> {
    value
        .parse::<usize>()
        .ok()
        .filter(|&n| n > 0)
        .ok_or_else(|| format!("argument --jobs: invalid int value: '{value}'"))
}

pub fn resolve_jobs(flag: Option<usize>, todo: usize) -> Result<usize, String> {
    let jobs = match flag {
        Some(0) => return Err("--jobs must be positive".into()),
        Some(n) => n,
        None => match std::env::var_os("PRUV_JOBS") {
            Some(v) => parse_jobs(&v.to_string_lossy())
                .map_err(|_| "PRUV_JOBS must be a positive integer")?,
            None if todo <= 1 => todo,
            None => std::thread::available_parallelism().map_or(1, usize::from),
        },
    };
    // This is an admission estimate, not an upper bound on a Z3 context.
    const PER_FN_MB: usize = 64;
    let cap = std::env::var("PRUV_PROOF_MEM_MB")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .map_or(8, |mb| (mb / PER_FN_MB).clamp(1, 8));
    Ok(jobs.min(cap).min(todo))
}
