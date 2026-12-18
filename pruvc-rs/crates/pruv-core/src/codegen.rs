//! Pruv -> Rust source generator (a port of codegen.py's constants, class Gen and gen_rust).
//! Goal: for the same program and mode (verified, trust_callers, budget), byte-identical to Python's gen_rust.
//! The functions at lines 128-272 (rty, cty, conv, emit_public_types, show, match_sorted_requires, rstr) use the ones in emit_common.
//! Rule: mutable state (temp number tmp, contract variable bound, cp dictionary) is changed in the same order as in Python.
//! Places where Python raises an Exception return Err(str(e)) (an AST printed with %r becomes {:?} — an unreachable path).

use crate::ast::*;
use crate::check::field_place;
use crate::diagnostic::PruvError;
use crate::emit_common::{
    emit_public_types_with, fast_forall, fuse_map, is_spec_fn, is_user_key, key_name,
    make_type_table, match_sorted_requires, rstr, rty, rty_g, show, src_name, try_conv, try_conv_g,
    try_cty, try_cty_g,
};
use crate::foreign::{catalog_fn, is_catalog};
use crate::foreign_codegen::ForeignGen;
use crate::gtype::{
    is_g3_key, key_is_collection, key_is_collection_owner, key_is_vec_slice_arg, mk_option, GType,
};
use crate::inline_policy::{inline_policy, PIN_ALWAYS, PIN_INLINE};
use crate::pyrepr::repr_str;
use crate::typeinfo::{array_elem_name, is_array_name, uses_array_type, uses_str, TypeTable};
use std::collections::{HashMap, HashSet};

/// G-DB16-1: an arm of the user-enum match `x` moves one of its own binders (`move tape`; the checker only admits that
/// for an array binder of a plain owned scrutinee that no arm names): the match consumes its scrutinee
pub(crate) fn match_moves_binder(x: &Match) -> bool {
    match_moves_binder_with(x, &|_| false)
}

/// match_moves_binder, where a bare `Some(b)` of a binder `b` whose type `owns` (a record holding buffers) also moves
/// it (SD-LANG-17, b18: Rust moves the binder out of a by-value match, as for `Some(move b)`)
pub(crate) fn match_moves_binder_with(x: &Match, owns: &dyn Fn(&str) -> bool) -> bool {
    if x.borrow {
        return false;
    }
    x.arms.iter().any(|a| {
        let mut found = false;
        if a.enum_name.is_some() && !a.binders.is_empty() {
            crate::foreign_shim::walk_stmts(&a.body, &mut |node| {
                match node {
                    crate::foreign_shim::Node::Expr(Expr::Move(m)) => {
                        // LB9 (R-6g8-4): `move b.f` of a struct binder too
                        if a.binders.iter().any(|b| *b == m.name) {
                            found = true;
                        }
                    }
                    crate::foreign_shim::Node::Expr(Expr::Ctor(c)) if c.name == "Some" => {
                        if let Some(Expr::Var(v)) = c.arg.as_deref() {
                            if a.binders.iter().any(|b| *b == v.name)
                                && v.ty.as_deref().is_some_and(|t| owns(t))
                            {
                                found = true;
                            }
                        }
                    }
                    _ => {}
                }
            });
        }
        found
    })
}

pub type R<T> = Result<T, String>;

pub const ALLOW: &str = "#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]";

// ---------------------------------------------------------------------------
// G6 (docs/G6_SPEC.md section 12): extra attributes and preludes, emitted only for programs that use G6.
// ---------------------------------------------------------------------------

/// ALLOW without its closing `)]`, plus `unused_assignments, unused_comparisons`
pub const ALLOW_G6: &str = "#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]";

const UD_OLD: &str = r##"#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_ud(what: &str) -> ! { panic!("pruv: requires undefined: {}", what) }
"##;

// pruv_ud with a boundary context: a foreign helper sets the context (RAII guard), so that an undefined contract
// inside it reports `pruv: foreign contract undefined: NAME: what`; elsewhere the message is unchanged.
const UD_G6: &str = r##"::std::thread_local! { static PRUV_CTX: ::std::cell::Cell<&'static str> = ::std::cell::Cell::new(""); }
#[allow(dead_code)]
struct PruvCtx;
impl ::std::ops::Drop for PruvCtx { fn drop(&mut self) { PRUV_CTX.with(|c| c.set("")); } }
#[allow(dead_code)]
fn pruv_ctx(name: &'static str) -> PruvCtx { PRUV_CTX.with(|c| c.set(name)); PruvCtx }
#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_ud(what: &str) -> ! {
    let c: &'static str = PRUV_CTX.with(|c| c.get());
    if c.is_empty() { panic!("pruv: requires undefined: {}", what) } else { panic!("pruv: foreign contract undefined: {}: {}", c, what) }
}
"##;

/// CONTRACT_PRELUDE with `pruv_ud` replaced by the context-aware one (Python CONTRACT_PRELUDE_G6)
pub fn contract_prelude_g6() -> String {
    CONTRACT_PRELUDE.replace(UD_OLD, UD_G6)
}

pub const FILE_PRELUDE: &str = "struct pruv_File { file: ::std::option::Option<::std::fs::File>, ok: bool, readable: bool, writable: bool, buf: ::std::vec::Vec<u8> }\n";

/// G10 proc A2 (docs/G10_PROC_SPEC.md section 5): the Process / ProcessArgs runtime (Python PROC_PRELUDE, same text).
/// Lines of the form `//@hook NAME code` are test-only fault paths, dropped unless PRUV_PROC_TEST_HOOK equals NAME.
pub const PROC_PRELUDE: &str = r##"#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
struct pruv_ProcessArgs { args: pruv_ArgStorage }
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
enum PruvProcMsg { Chunk(::std::vec::Vec<u8>), Eof, Err }
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
struct PruvProcStream {
    rx: ::std::sync::mpsc::Receiver<PruvProcMsg>,
    rest: ::std::vec::Vec<u8>,
    off: usize,
    done: bool,
    failed: bool,
    join: ::std::option::Option<::std::thread::JoinHandle<()>>,
    discard: ::std::sync::Arc<::std::sync::atomic::AtomicBool>,
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
pub(crate) struct pruv_Process {
    session: ::std::option::Option<::std::boxed::Box<pruv_interactive::Session>>,
    tree: ::std::option::Option<pruv_tree::Tree>,
    child: ::std::option::Option<::std::process::Child>,
    stdin: ::std::option::Option<::std::process::ChildStdin>,
    outq: ::std::option::Option<PruvProcStream>,
    errq: ::std::option::Option<PruvProcStream>,
    error: i64,
    stdin_open: bool,
    stdout_eof: bool,
    stderr_eof: bool,
    stdout_buf: ::std::vec::Vec<u8>,
    stderr_buf: ::std::vec::Vec<u8>,
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
impl ::std::ops::Drop for pruv_Process {
    fn drop(&mut self) {
        // defensive only (must-consume is the contract): an unconsumed handle still kills and reaps its direct child
        self.stdin = None;
        if let Some(mut c) = self.child.take() {
            if let Some(tree) = &self.tree { let _ = tree.kill(&mut c); }
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(unix)]
fn pruv_proc_sigpipe() {
    unsafe extern "C" { fn signal(signum: i32, handler: usize) -> usize; }
    static PRUV_PROC_ONCE: ::std::sync::Once = ::std::sync::Once::new();
    // a write to a closed pipe is the error 4, never a SIGPIPE death of the Pruv process (SIGPIPE = 13, SIG_IGN = 1)
    PRUV_PROC_ONCE.call_once(|| { unsafe { signal(13, 1); } });
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(not(unix))]
fn pruv_proc_sigpipe() {}"##;

const PROC_PLATFORM: &str = r##"#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(windows)]
fn pruv_proc_batch(program: &str) -> bool {
    // Windows drops trailing dots and spaces from a file name, so x.bat. and x.bat followed by a space name it too
    let path = program.trim_end_matches(['.', ' ']).as_bytes();
    let ext = &path[path.len().saturating_sub(4)..];
    ext.eq_ignore_ascii_case(b".bat") || ext.eq_ignore_ascii_case(b".cmd")
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(not(windows))]
fn pruv_proc_batch(program: &str) -> bool { false }
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(unix)]
fn pruv_proc_status(st: ::std::process::ExitStatus) -> i64 {
    match st.code() {
        Some(c) => c as i64,
        None => match ::std::os::unix::process::ExitStatusExt::signal(&st) { Some(s) => -(s as i64), None => -1 },
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(not(unix))]
fn pruv_proc_status(st: ::std::process::ExitStatus) -> i64 {
    match st.code() { Some(c) => (c as u32) as i64, None => -1 }
}"##;

const PROC_STREAMS: &str = r##"#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_failed(code: i64) -> pruv_Process {
    pruv_Process { session: None, tree: None, child: None, stdin: None, outq: None, errq: None, error: code, stdin_open: false, stdout_eof: false, stderr_eof: false, stdout_buf: ::std::vec::Vec::new(), stderr_buf: ::std::vec::Vec::new() }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_fail(p: &mut pruv_Process, code: i64) {
    if let Some(s) = &mut p.session { s.close_stdin(); }
    // the first published error is kept; an update failure closes stdin and empties the public state
    if p.error == 0 { p.error = code; }
    p.stdin = None;
    p.stdin_open = false;
    p.stdout_buf = ::std::vec::Vec::new();
    p.stderr_buf = ::std::vec::Vec::new();
    p.stdout_eof = false;
    p.stderr_eof = false;
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_reader<R: ::std::io::Read>(mut r: R, tx: ::std::sync::mpsc::Sender<PruvProcMsg>, stream: i64, discard: ::std::sync::Arc<::std::sync::atomic::AtomicBool>) {
    let mut buf: ::std::vec::Vec<u8> = vec![0u8; 8192];
    //@hook read1 if stream == 1 { let _ = tx.send(PruvProcMsg::Err); while let Ok(n) = ::std::io::Read::read(&mut r, &mut buf) { if n == 0 { break; } } return; }
    //@hook read2 if stream == 2 { let _ = tx.send(PruvProcMsg::Err); while let Ok(n) = ::std::io::Read::read(&mut r, &mut buf) { if n == 0 { break; } } return; }
    loop {
        match ::std::io::Read::read(&mut r, &mut buf) {
            Ok(0) => { let _ = tx.send(PruvProcMsg::Eof); return; }
            Ok(n) => {
                // discard mode (wait / kill / setup failure): keep reading to EOF but queue nothing more
                if discard.load(::std::sync::atomic::Ordering::SeqCst) { continue; }
                if tx.send(PruvProcMsg::Chunk(buf[..n].to_vec())).is_err() { return; }
            }
            Err(e) => {
                if e.kind() == ::std::io::ErrorKind::Interrupted { continue; }
                let _ = tx.send(PruvProcMsg::Err);
                return;
            }
        }
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_collector<R: ::std::io::Read + Send + 'static>(r: R, stream: i64) -> ::std::option::Option<PruvProcStream> {
    let (tx, rx) = ::std::sync::mpsc::channel::<PruvProcMsg>();
    let discard = ::std::sync::Arc::new(::std::sync::atomic::AtomicBool::new(false));
    let flag = discard.clone();
    let join = match ::std::thread::Builder::new().spawn(move || pruv_proc_reader(r, tx, stream, flag)) {
        Ok(h) => h,
        Err(_) => return None,
    };
    Some(PruvProcStream { rx, rest: ::std::vec::Vec::new(), off: 0, done: false, failed: false, join: Some(join), discard })
}
// R33: how long finish waits, after reaping the direct child, for its outputs to end before it leaves them to a descendant
#[allow(dead_code)]
const PRUV_PROC_GRACE_MS: u64 = 50;
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn(program: &str, args: &pruv_ProcessArgs, cwd: &str) -> pruv_Process {
    pruv_proc_spawn_in(program, args, cwd, &pruv_ArgStorage::EMPTY, &pruv_ArgStorage::EMPTY, false)
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn_quiet(program: &str, args: &pruv_ProcessArgs, cwd: &str) -> pruv_Process {
    pruv_proc_spawn_in(program, args, cwd, &pruv_ArgStorage::EMPTY, &pruv_ArgStorage::EMPTY, true)
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn_env(program: &str, args: &pruv_ProcessArgs, cwd: &str, names: &pruv_ProcessArgs, values: &pruv_ProcessArgs) -> pruv_Process {
    pruv_proc_spawn_in(program, args, cwd, &names.args, &values.args, false)
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn_env_quiet(program: &str, args: &pruv_ProcessArgs, cwd: &str, names: &pruv_ProcessArgs, values: &pruv_ProcessArgs) -> pruv_Process {
    pruv_proc_spawn_in(program, args, cwd, &names.args, &values.args, true)
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn_in(program: &str, args: &pruv_ProcessArgs, cwd: &str, names: &pruv_ArgStorage, values: &pruv_ArgStorage, quiet: bool) -> pruv_Process {
    pruv_proc_sigpipe();
    let mut cmd = match pruv_proc_command(program, args.args.iter(), cwd, names, values) {
        Ok(c) => c,
        Err(e) => return pruv_proc_failed(e),
    };
    cmd.stdin(::std::process::Stdio::piped());
    cmd.stdout(::std::process::Stdio::piped());
    // L-gaps 14 (4.4v-SN): a quiet spawn hands the child's stderr to the null device
    cmd.stderr(if quiet { ::std::process::Stdio::null() } else { ::std::process::Stdio::piped() });
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => return pruv_proc_failed(2),
    };
    let stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let mut outq: ::std::option::Option<PruvProcStream> = None;
    let mut errq: ::std::option::Option<PruvProcStream> = None;
    let mut bad: bool = stdin.is_none() || stdout.is_none() || (stderr.is_none() && !quiet);
    //@hook setup bad = true;
    if !bad {
        outq = match stdout { Some(r) => pruv_proc_collector(r, 1), None => None };
        // a quiet child has no stderr pipe: stream 2 is at end of file at once, with no reader thread (SD-LANG-18, R27)
        errq = match stderr { Some(r) => pruv_proc_collector(r, 2), None => None };
        bad = outq.is_none() || (!quiet && errq.is_none());
        //@hook setup_late bad = true;
    }
    if bad {
        // setup failed after the spawn: release stdin, kill and reap the direct child, stop and join the started readers
        drop(stdin);
        let _ = child.kill();
        let _ = child.wait();
        let until = ::std::time::Instant::now() + ::std::time::Duration::from_millis(PRUV_PROC_GRACE_MS);
        if let Some(q) = outq.take() { pruv_proc_discard(&q); let _ = pruv_proc_finish_stream(q, until); }
        if let Some(q) = errq.take() { pruv_proc_discard(&q); let _ = pruv_proc_finish_stream(q, until); }
        return pruv_proc_failed(2);
    }
    pruv_Process { session: None, tree: None, child: Some(child), stdin, outq, errq, error: 0, stdin_open: true, stdout_eof: false, stderr_eof: false, stdout_buf: ::std::vec::Vec::new(), stderr_buf: ::std::vec::Vec::new() }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_take(q: &mut PruvProcStream, max: usize) -> ::std::option::Option<::std::vec::Vec<u8>> {
    // at most max bytes of the queue; blocks until bytes, EOF or an error; None = the stream failed
    loop {
        if q.off < q.rest.len() {
            let end: usize = q.off + ::std::cmp::min(q.rest.len() - q.off, max);
            let out: ::std::vec::Vec<u8> = q.rest[q.off..end].to_vec();
            q.off = end;
            if q.off == q.rest.len() {
                q.rest.clear();
                q.off = 0;
            }
            return Some(out);
        }
        if q.done {
            return Some(::std::vec::Vec::new());
        }
        if q.failed {
            return None;
        }
        match q.rx.recv() {
            Ok(PruvProcMsg::Chunk(c)) => { q.rest = c; q.off = 0; }
            Ok(PruvProcMsg::Eof) => { q.done = true; }
            Ok(PruvProcMsg::Err) | Err(_) => { q.failed = true; }
        }
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_collect(q: &mut PruvProcStream, out: &mut ::std::vec::Vec<u8>) -> bool {
    // everything not yet delivered, up to EOF; false = the stream failed
    loop {
        if q.off < q.rest.len() {
            out.extend_from_slice(&q.rest[q.off..]);
            q.rest.clear();
            q.off = 0;
        }
        if q.done {
            return true;
        }
        if q.failed {
            return false;
        }
        match q.rx.recv() {
            Ok(PruvProcMsg::Chunk(c)) => { q.rest = c; q.off = 0; }
            Ok(PruvProcMsg::Eof) => { q.done = true; }
            Ok(PruvProcMsg::Err) | Err(_) => { q.failed = true; }
        }
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_discard(q: &PruvProcStream) {
    q.discard.store(true, ::std::sync::atomic::Ordering::SeqCst);
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_finish_stream(mut q: PruvProcStream, until: ::std::time::Instant) -> bool {
    // discard the rest of a stream up to EOF, then join its reader thread; false = the stream failed. The direct
    // child is reaped already: a stream still open at `until` is held by a descendant, so its reader thread is left
    // to end on its own (discarding) and the stream counts as ended (SD-LANG-18 R33, R-6l-5)
    let mut ok: bool = true;
    loop {
        if q.done { break; }
        if q.failed { ok = false; break; }
        match q.rx.recv_timeout(until.saturating_duration_since(::std::time::Instant::now())) {
            Ok(PruvProcMsg::Chunk(_)) => {}
            Ok(PruvProcMsg::Eof) => { q.done = true; }
            Ok(PruvProcMsg::Err) | Err(::std::sync::mpsc::RecvTimeoutError::Disconnected) => { q.failed = true; }
            Err(::std::sync::mpsc::RecvTimeoutError::Timeout) => { q.join = None; return ok; }
        }
    }
    if let Some(h) = q.join.take() {
        if h.join().is_err() { ok = false; }
    }
    ok
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_write(mut p: pruv_Process, data: &[u8]) -> pruv_Process {
    if p.error != 0 { return p; }
    if let Some(s) = &mut p.session {
        let mut rest = data;
        while !rest.is_empty() {
            match s.write(rest, true) {
                Ok(0) | Err(_) => { pruv_proc_fail(&mut p, 4); break; }
                Ok(n) => rest = &rest[n..],
            }
        }
        return p;
    }
    let ok: bool = match p.stdin.as_mut() {
        Some(w) => ::std::io::Write::write_all(w, data).is_ok(),
        None => false,
    };
    if !ok { pruv_proc_fail(&mut p, 4); }
    p
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_close(mut p: pruv_Process) -> pruv_Process {
    if p.error != 0 { return p; }
    if let Some(s) = &mut p.session {
        s.close_stdin();
        p.stdin_open = false;
        return p;
    }
    let mut bad: bool = p.stdin.is_none();
    //@hook close bad = true;
    p.stdin = None;
    p.stdin_open = false;
    if bad { pruv_proc_fail(&mut p, 4); }
    p
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_read(mut p: pruv_Process, stream: i64, max: i64) -> pruv_Process {
    if stream != 1 && stream != 2 { pruv_g6_repr("stream"); }
    if max <= 0 || max > (1i64 << 40) { pruv_g6_repr("max"); }
    if p.error != 0 { return p; }
    let lim: usize = ::std::cmp::min(max as u64, usize::MAX as u64) as usize;
    let got: ::std::option::Option<::std::vec::Vec<u8>> = if let Some(s) = &mut p.session {
        let mut chunk = vec![0; lim.min(65536)];
        s.read(stream, &mut chunk, true).ok().map(|n| { chunk.truncate(n); chunk })
    } else {
        let q = if stream == 1 { p.outq.as_mut() } else { p.errq.as_mut() };
        // After successful setup, a missing collector denotes the null device.
        match q { Some(q) => pruv_proc_take(q, lim), None => Some(::std::vec::Vec::new()) }
    };
    match got {
        Some(chunk) => {
            let eof: bool = chunk.is_empty();
            if stream == 1 { p.stdout_buf = chunk; p.stdout_eof = eof; } else { p.stderr_buf = chunk; p.stderr_eof = eof; }
        }
        None => { pruv_proc_fail(&mut p, 3); }
    }
    p
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_read_all(mut p: pruv_Process) -> pruv_Process {
    if p.error != 0 { return p; }
    let mut ok: bool = true;
    let mut a: ::std::vec::Vec<u8> = ::std::vec::Vec::new();
    let mut b: ::std::vec::Vec<u8> = ::std::vec::Vec::new();
    if let Some(s) = &mut p.session {
        match s.drain(false) {
            Ok((out, err)) => { a = out; b = err; }
            Err(_) => ok = false,
        }
    }
    // fixed publication order: stdout, then stderr (both are always drained to EOF)
    if let Some(q) = p.outq.as_mut() { if !pruv_proc_collect(q, &mut a) { ok = false; } }
    if let Some(q) = p.errq.as_mut() { if !pruv_proc_collect(q, &mut b) { ok = false; } }
    if ok {
        p.stdout_buf = a;
        p.stderr_buf = b;
        p.stdout_eof = true;
        p.stderr_eof = true;
    } else {
        pruv_proc_fail(&mut p, 3);
    }
    p
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_finish(mut p: pruv_Process, kill: bool) -> ::std::result::Result<i64, i64> {
    if let Some(mut s) = p.session.take() {
        let status = s.finish(kill);
        return if p.error != 0 { Err(p.error) } else { status };
    }
    // wait / kill: release stdin, (kill,) reap the direct child, discard the rest of both outputs and join the readers
    p.stdin = None;
    p.stdin_open = false;
    let mut code: i64 = 0;
    let mut op_err: i64 = 0;
    // both collectors stop queueing before the wait, so output the child writes meanwhile is not held in memory
    if let Some(q) = p.outq.as_ref() { pruv_proc_discard(q); }
    if let Some(q) = p.errq.as_ref() { pruv_proc_discard(q); }
    if let Some(mut c) = p.child.take() {
        let mut kbad: bool = false;
        if kill {
            // Signal the group before reaping its leader. A successful poll has
            // already relinquished the Unix group id and cleared the Tree.
            if let Some(tree) = &p.tree { kbad = tree.kill(&mut c).is_err(); }
            let exited: bool = match c.try_wait() { Ok(Some(_)) => true, _ => false };
            if !exited {
                if c.kill().is_err() {
                    // the child may have exited between the check and the request: that race is not a failure
                    kbad |= match c.try_wait() { Ok(Some(_)) => false, _ => true };
                }
            }
            //@hook kill kbad = true;
        }
        let mut st = c.wait();
        //@hook wait st = Err(::std::io::Error::new(::std::io::ErrorKind::Other, "pruv test wait fault"));
        match st {
            Ok(s) => { code = pruv_proc_status(s); if kbad { op_err = 6; } }
            Err(_) => { op_err = if kbad { 6 } else { 5 }; }
        }
    }
    let mut cbad: bool = false;
    let until = ::std::time::Instant::now() + ::std::time::Duration::from_millis(PRUV_PROC_GRACE_MS);
    if let Some(q) = p.outq.take() { if !pruv_proc_finish_stream(q, until) { cbad = true; } }
    if let Some(q) = p.errq.take() { if !pruv_proc_finish_stream(q, until) { cbad = true; } }
    let err: i64 = if p.error != 0 { p.error } else if op_err != 0 { op_err } else if cbad { 3 } else { 0 };
    if err != 0 { Err(err) } else { Ok(code) }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_buf(p: &pruv_Process, stream: i64) -> &::std::vec::Vec<u8> {
    if stream == 1 { &p.stdout_buf } else if stream == 2 { &p.stderr_buf } else { pruv_g6_repr("stream") }
}"##;

// Contract queries borrow a Vec in the stream runtime and an empty slice
// for direct-only handles. Keep their checks identical.
macro_rules! proc_observers {
    ($buffer:literal) => {
        concat!(r##"#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_wf(p: &pruv_Process) -> bool {
    p.error >= 0 && p.error <= 6 && (p.error == 0 || (!p.stdin_open && p.stdout_buf.is_empty() && p.stderr_buf.is_empty() && !p.stdout_eof && !p.stderr_eof))
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_cproc_buf(p: &pruv_Process, stream: i128) -> "##, $buffer, r##" {
    if stream == 1 { &p.stdout_buf } else if stream == 2 { &p.stderr_buf } else { pruv_ud("process stream outside 1..2") }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_cproc_eof(p: &pruv_Process, stream: i128) -> bool {
    if stream == 1 { p.stdout_eof } else if stream == 2 { p.stderr_eof } else { pruv_ud("process stream outside 1..2") }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_cproc_byte(p: &pruv_Process, stream: i128, i: i128) -> i128 {
    let b = pruv_cproc_buf(p, stream);
    if i >= 0 && i < (b.len() as i128) { b[i as usize] as i128 } else { pruv_ud("process byte index out of range") }
}
"##)
    };
}

const PROC_COMMAND: &str = r#"// ProcessArgs owns its inputs even when the caller reuses a temporary string.
// Keep short lists inline. End offsets preserve empty arguments and embedded NULs
// until command validation. Spill once to the ordinary vector for larger inputs.
#[allow(non_camel_case_types)]
enum pruv_ArgStorage {
    Inline { bytes: [u8; 24], ends: [u8; 5], count: u8 },
    Heap(::std::vec::Vec<::std::string::String>),
}

impl pruv_ArgStorage {
    const EMPTY: Self = Self::Inline { bytes: [0; 24], ends: [0; 5], count: 0 };

    fn len(&self) -> usize {
        match self { Self::Inline { count, .. } => *count as usize, Self::Heap(v) => v.len() }
    }

    fn iter(&self) -> impl ::std::iter::Iterator<Item=&str> + ::std::clone::Clone {
        (0..self.len()).map(move |i| match self {
            Self::Inline { bytes, ends, .. } => {
                let start = if i == 0 { 0 } else { ends[i-1] as usize };
                ::std::str::from_utf8(&bytes[start..ends[i] as usize]).unwrap()
            }
            Self::Heap(v) => v[i].as_str(),
        })
    }
}

#[allow(dead_code)]
fn pruv_proc_args_new() -> pruv_ProcessArgs { pruv_ProcessArgs { args: pruv_ArgStorage::EMPTY } }
#[allow(dead_code)]
fn pruv_proc_args_push(mut a: pruv_ProcessArgs, arg: &str) -> pruv_ProcessArgs {
    match &mut a.args {
        pruv_ArgStorage::Heap(v) => v.push(arg.to_owned()),
        pruv_ArgStorage::Inline { bytes, ends, count } => {
            let n = *count as usize;
            let start = if n == 0 { 0 } else { ends[n-1] as usize };
            if n < ends.len() && arg.len() <= bytes.len() - start {
                let end = start + arg.len();
                bytes[start..end].copy_from_slice(arg.as_bytes());
                ends[n] = end as u8;
                *count += 1;
            } else {
                let mut v = ::std::vec::Vec::with_capacity((n + 1).max(4));
                v.extend(a.args.iter().map(str::to_owned));
                v.push(arg.to_owned());
                a.args = pruv_ArgStorage::Heap(v);
            }
        }
    }
    a
}

fn pruv_proc_command<'a>(program: &str, args: impl ::std::iter::Iterator<Item=&'a str> + ::std::clone::Clone,
    cwd: &str, names: &pruv_ArgStorage, values: &pruv_ArgStorage) -> ::std::result::Result<::std::process::Command, i64> {
    use ::std::result::Result::{Ok, Err};
    if program.is_empty() || program.contains('\0') || cwd.contains('\0') || args.clone().any(|a| a.contains('\0')) {
        return Err(1);
    }
    if names.len() != values.len() || names.iter().any(|k| k.is_empty() || k.contains('=') || k.contains('\0')) || values.iter().any(|v| v.contains('\0')) {
        return Err(1);
    }
    if pruv_proc_batch(program) {
        return Err(1);
    }
    let mut cmd = ::std::process::Command::new(program);
    #[cfg(windows)]
    ::std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x08000000); // CREATE_NO_WINDOW
    cmd.args(args);
    for (k, v) in names.iter().zip(values.iter()) {
        cmd.env(k, v);
    }
    if !cwd.is_empty() {
        cmd.current_dir(cwd);
    }
    Ok(cmd)
}

"#;

const PROC_LAUNCH: &str = r#"#[allow(dead_code)]
fn pruv_proc_poll(p: &mut pruv_Process) -> ::std::io::Result<bool> {
    if let Some(s) = &mut p.session { return s.poll(); }
    let Some(child) = p.child.as_mut() else { return Ok(true) };
    let done = child.try_wait()?.is_some();
    // Reaping relinquishes the Unix group id. Never use a cached id on close.
    #[cfg(unix)]
    if done { p.tree = None; }
    Ok(done)
}
#[allow(dead_code)]
fn pruv_proc_pid(p: &pruv_Process) -> i64 {
    if let Some(s) = &p.session { return s.pid() as i64; }
    p.child.as_ref().map_or(0, |c| c.id() as i64)
}
#[allow(dead_code)]
fn pruv_proc_spawn_detached(program: &str, args: &pruv_ProcessArgs, cwd: &str) -> pruv_Process {
    pruv_proc_spawn_null(program, args, cwd, true, &pruv_ArgStorage::EMPTY, &pruv_ArgStorage::EMPTY)
}
#[allow(dead_code)]
fn pruv_proc_spawn_direct(program: &str, args: &pruv_ProcessArgs, cwd: &str) -> pruv_Process {
    pruv_proc_spawn_null(program, args, cwd, false, &pruv_ArgStorage::EMPTY, &pruv_ArgStorage::EMPTY)
}
fn pruv_proc_spawn_null(program: &str, args: &pruv_ProcessArgs, cwd: &str, detached: bool, names: &pruv_ArgStorage, values: &pruv_ArgStorage) -> pruv_Process {
    use ::std::process::Stdio;
    let mut cmd = match pruv_proc_command(program, args.args.iter(), cwd, names, values) {
        Ok(c) => c,
        Err(e) => return pruv_proc_failed(e),
    };
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut p = pruv_proc_failed(0);
    match pruv_proc_launch(&mut cmd, detached) {
        Ok((child, tree)) => {
            p.child = Some(child);
            p.tree = tree;
            p
        }
        Err(_) => pruv_proc_failed(2),
    }
}
"#;

/// PROC_PRELUDE with the test-only fault line of `hook` switched on (Python proc_prelude); every other `//@hook` line is
/// dropped, so an empty or unknown hook leaves no fault path at all.
pub fn proc_prelude(hook: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for line in [
        PROC_PRELUDE,
        PROC_PLATFORM,
        PROC_STREAMS,
        proc_observers!("&::std::vec::Vec<u8>"),
    ]
    .into_iter()
    .flat_map(|s| s.split('\n'))
    {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("//@hook ") {
            let (name, code) = match rest.find(' ') {
                Some(i) => (&rest[..i], &rest[i + 1..]),
                None => (rest, ""),
            };
            if name == hook {
                out.push(format!("{}{}", &line[..line.len() - t.len()], code));
            }
            continue;
        }
        out.push(line.to_string());
    }
    out.push([PROC_COMMAND, PROC_LAUNCH].concat());
    out.push(include_str!("proc_tree.rs").to_owned());
    out.push(include_str!("proc_interactive.rs").to_owned());
    out.join("\n")
}

/// G10 net A2 (docs/G10_NET_SPEC.md section 5): the Socket / Listener runtime (Python NET_PRELUDE, same text). std::net
/// only; no threads and no queues. Lines of the form `//@hook NAME code` are test-only fault paths, dropped unless
/// PRUV_NET_TEST_HOOK equals NAME and PRUV_TEST_HOOKS is 1.
pub const NET_PRELUDE: &str = r##"#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
struct pruv_Socket {
    stream: ::std::option::Option<::std::net::TcpStream>,
    error: i64,
    write_open: bool,
    eof: bool,
    buf: ::std::vec::Vec<u8>,
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
struct pruv_Listener {
    listener: ::std::option::Option<::std::net::TcpListener>,
    error: i64,
    port: i64,
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_failed(code: i64) -> pruv_Socket {
    pruv_Socket { stream: None, error: code, write_open: false, eof: false, buf: ::std::vec::Vec::new() }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_lfailed(code: i64) -> pruv_Listener {
    pruv_Listener { listener: None, error: code, port: 0 }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_fail(s: &mut pruv_Socket, code: i64) {
    // the first published error is kept; an update failure closes the write side and empties the public state
    if s.error == 0 { s.error = code; }
    s.write_open = false;
    s.buf = ::std::vec::Vec::new();
    s.eof = false;
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_bad_host(host: &str) -> bool {
    host.is_empty() || host.contains('\0')
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_timed_out(e: &::std::io::Error) -> bool {
    e.kind() == ::std::io::ErrorKind::WouldBlock || e.kind() == ::std::io::ErrorKind::TimedOut
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_connect(host: &str, port: i64) -> pruv_Socket {
    if port < 1 || port > 65535 { pruv_g6_repr("port"); }
    if pruv_net_bad_host(host) { return pruv_net_failed(1); }
    let addrs = match ::std::net::ToSocketAddrs::to_socket_addrs(&(host, port as u16)) {
        Ok(a) => a,
        Err(_) => return pruv_net_failed(2),
    };
    for a in addrs {
        if let Ok(st) = ::std::net::TcpStream::connect(a) {
            let _ = st.set_nodelay(true);
            return pruv_Socket { stream: Some(st), error: 0, write_open: true, eof: false, buf: ::std::vec::Vec::new() };
        }
    }
    pruv_net_failed(2)
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_listen(host: &str, port: i64) -> pruv_Listener {
    if port < 0 || port > 65535 { pruv_g6_repr("port"); }
    if pruv_net_bad_host(host) { return pruv_net_lfailed(1); }
    let addrs = match ::std::net::ToSocketAddrs::to_socket_addrs(&(host, port as u16)) {
        Ok(a) => a,
        Err(_) => return pruv_net_lfailed(2),
    };
    for a in addrs {
        if let Ok(l) = ::std::net::TcpListener::bind(a) {
            // the port is read back, so port 0 reports the real one
            let p: i64 = match l.local_addr() { Ok(x) => x.port() as i64, Err(_) => 0 };
            if p >= 1 && p <= 65535 {
                return pruv_Listener { listener: Some(l), error: 0, port: p };
            }
        }
    }
    pruv_net_lfailed(2)
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_accept(l: &pruv_Listener) -> pruv_Socket {
    let mut forced: bool = false;
    //@hook accept forced = true;
    if forced { return pruv_net_failed(5); }
    let lis = match l.listener.as_ref() {
        Some(x) => x,
        None => return pruv_net_failed(5),
    };
    loop {
        match lis.accept() {
            Ok((st, _)) => {
                let _ = st.set_nodelay(true);
                return pruv_Socket { stream: Some(st), error: 0, write_open: true, eof: false, buf: ::std::vec::Vec::new() };
            }
            Err(e) => {
                if e.kind() == ::std::io::ErrorKind::Interrupted { continue; }
                return pruv_net_failed(5);
            }
        }
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_write(mut s: pruv_Socket, data: &[u8]) -> pruv_Socket {
    if s.error != 0 { return s; }
    let mut forced: bool = false;
    //@hook write forced = true;
    let mut code: i64 = if forced { 4 } else { 0 };
    if code == 0 {
        code = match s.stream.as_mut() {
            Some(st) => match ::std::io::Write::write_all(&mut *st, data) {
                Ok(()) => 0,
                Err(e) => if pruv_net_timed_out(&e) { 6 } else { 4 },
            },
            None => 4,
        };
    }
    if code != 0 { pruv_net_fail(&mut s, code); }
    s
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_shutdown(mut s: pruv_Socket) -> pruv_Socket {
    if s.error != 0 { return s; }
    let mut forced: bool = false;
    //@hook shutdown forced = true;
    let ok: bool = !forced && match s.stream.as_ref() {
        Some(st) => st.shutdown(::std::net::Shutdown::Write).is_ok(),
        None => false,
    };
    s.write_open = false;
    if !ok { pruv_net_fail(&mut s, 4); }
    s
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_set_timeout(mut s: pruv_Socket, ms: i64) -> pruv_Socket {
    if ms < 0 || ms > 86400000 { pruv_g6_repr("timeout"); }
    if s.error != 0 { return s; }
    let t: ::std::option::Option<::std::time::Duration> = if ms == 0 { None } else { Some(::std::time::Duration::from_millis(ms as u64)) };
    let ok: bool = match s.stream.as_ref() {
        Some(st) => st.set_read_timeout(t).is_ok() && st.set_write_timeout(t).is_ok(),
        None => false,
    };
    if !ok { pruv_net_fail(&mut s, 4); }
    s
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_read_chunk(s: &mut pruv_Socket, lim: usize) -> ::std::result::Result<::std::vec::Vec<u8>, i64> {
    // one read call into a buffer of lim bytes (retried on Interrupted); zero bytes read is EOF
    let mut forced: bool = false;
    //@hook read forced = true;
    if forced { return Err(3); }
    let st = match s.stream.as_mut() {
        Some(x) => x,
        None => return Err(3),
    };
    let mut b: ::std::vec::Vec<u8> = vec![0u8; lim];
    loop {
        match ::std::io::Read::read(&mut *st, &mut b[..]) {
            Ok(n) => {
                b.truncate(n);
                return Ok(b);
            }
            Err(e) => {
                if e.kind() == ::std::io::ErrorKind::Interrupted { continue; }
                return Err(if pruv_net_timed_out(&e) { 6 } else { 3 });
            }
        }
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_read(mut s: pruv_Socket, max: i64) -> pruv_Socket {
    if max <= 0 || max > (1i64 << 40) { pruv_g6_repr("max"); }
    if s.error != 0 { return s; }
    // a read may return fewer bytes than max, so one call never allocates more than 1 MiB
    let lim: usize = ::std::cmp::min(max as u64, 1u64 << 20) as usize;
    match pruv_net_read_chunk(&mut s, lim) {
        Ok(chunk) => {
            s.eof = chunk.is_empty();
            s.buf = chunk;
        }
        Err(code) => { pruv_net_fail(&mut s, code); }
    }
    s
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_read_all(mut s: pruv_Socket) -> pruv_Socket {
    if s.error != 0 { return s; }
    let mut forced: bool = false;
    //@hook read forced = true;
    let mut code: i64 = if forced { 3 } else { 0 };
    let mut out: ::std::vec::Vec<u8> = ::std::vec::Vec::new();
    if code == 0 {
        match s.stream.as_mut() {
            Some(st) => {
                let mut b: ::std::vec::Vec<u8> = vec![0u8; 65536];
                loop {
                    match ::std::io::Read::read(&mut *st, &mut b[..]) {
                        Ok(0) => break,
                        Ok(n) => {
                            // the buffer cap: more than 2^40 bytes is a read failure
                            if (out.len() as u64) + (n as u64) > (1u64 << 40) { code = 3; break; }
                            out.extend_from_slice(&b[..n]);
                        }
                        Err(e) => {
                            if e.kind() == ::std::io::ErrorKind::Interrupted { continue; }
                            code = if pruv_net_timed_out(&e) { 6 } else { 3 };
                            break;
                        }
                    }
                }
            }
            None => { code = 3; }
        }
    }
    // a failed read publishes none of this call's data
    if code == 0 {
        s.buf = out;
        s.eof = true;
    } else {
        pruv_net_fail(&mut s, code);
    }
    s
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_close(mut s: pruv_Socket) -> ::std::result::Result<i64, i64> {
    // both directions are shut down (errors ignored), then the descriptor is released
    if let Some(st) = s.stream.take() {
        let _ = st.shutdown(::std::net::Shutdown::Both);
        drop(st);
    }
    if s.error != 0 { Err(s.error) } else { Ok(0) }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_lclose(mut l: pruv_Listener) -> ::std::result::Result<i64, i64> {
    drop(l.listener.take());
    if l.error != 0 { Err(l.error) } else { Ok(0) }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_wf(s: &pruv_Socket) -> bool {
    s.error >= 0 && s.error <= 6 && (s.buf.len() as u64) <= (1u64 << 40) && (s.error == 0 || (!s.write_open && s.buf.is_empty() && !s.eof))
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_net_lwf(l: &pruv_Listener) -> bool {
    l.error >= 0 && l.error <= 2 && (if l.error == 0 { l.port >= 1 && l.port <= 65535 } else { l.port == 0 })
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_cnet_byte(s: &pruv_Socket, i: i128) -> i128 {
    if i >= 0 && i < (s.buf.len() as i128) { s.buf[i as usize] as i128 } else { pruv_ud("socket byte index out of range") }
}
"##;

/// NET_PRELUDE with the test-only fault line of `hook` switched on (Python net_prelude); every other `//@hook` line is
/// dropped, so an empty or unknown hook leaves no fault path at all.
pub fn net_prelude(hook: &str) -> String {
    // HW2-3: a stray PRUV_NET_TEST_HOOK in a build environment must not change product code; the hook is honoured only
    // with the explicit switch PRUV_TEST_HOOKS=1 (tests/run_all.py sets both)
    let armed = std::env::var("PRUV_TEST_HOOKS").as_deref() == Ok("1");
    let mut out: Vec<String> = Vec::new();
    for line in NET_PRELUDE.split('\n') {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("//@hook ") {
            let (name, code) = match rest.find(' ') {
                Some(i) => (&rest[..i], &rest[i + 1..]),
                None => (rest, ""),
            };
            if armed && name == hook {
                out.push(format!("{}{}", &line[..line.len() - t.len()], code));
            }
            continue;
        }
        out.push(line.to_string());
    }
    out.join("\n")
}

/// GAPFIX-14b audit C5: generated text reads the `pruv_budget` variable (a whole identifier, so a function name such
/// as `has_pruv_budget` in a message does not count)
fn uses_budget(s: &str) -> bool {
    let b = s.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    s.match_indices("pruv_budget")
        .any(|(i, m)| (i == 0 || !word(b[i - 1])) && b.get(i + m.len()).map_or(true, |&c| !word(c)))
}

pub const G6_PRELUDE: &str = r##"#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_g6_req(name: &str, what: &str) -> ! { panic!("pruv: foreign requires violated: {}: {}", name, what) }
#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_g6_ens(name: &str, what: &str) -> ! { panic!("pruv: foreign ensures violated: {}: {}", name, what) }
#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_g6_repr(what: &str) -> ! { panic!("pruv: invalid representation: {}", what) }
#[allow(dead_code)]
#[inline]
fn pruv_g6_charge(budget: &mut i64, n: usize) { let n: i64 = if n > (i64::MAX as usize) { i64::MAX } else { n as i64 }; *budget = budget.saturating_sub(n); if *budget < 0 { pruv_ud("budget") } }
"##;

pub const SAFE_PRELUDE: &str = r##"#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_oob(i: i64, len: usize) -> ! { panic!("pruv: index out of bounds: {} (len {})", i, len) }
#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_ovf(what: &str) -> ! { panic!("pruv: arithmetic error: {}", what) }
#[allow(dead_code)]
#[inline]
fn pruv_idx(i: i64, len: usize) -> usize { if i >= 0 && (i as u64) < (len as u64) { i as usize } else { pruv_oob(i, len) } }
#[allow(dead_code)]
#[inline]
fn pruv_get(a: &[i64], i: i64) -> i64 { a[pruv_idx(i, a.len())] }
#[allow(dead_code)]
#[inline]
fn pruv_set(a: &mut [i64], i: i64, v: i64) { let k = pruv_idx(i, a.len()); a[k] = v; }
#[allow(dead_code)]
#[inline]
fn pruv_add(a: i64, b: i64) -> i64 { match a.checked_add(b) { Some(v) => v, None => pruv_ovf("overflow in +") } }
#[allow(dead_code)]
#[inline]
fn pruv_sub(a: i64, b: i64) -> i64 { match a.checked_sub(b) { Some(v) => v, None => pruv_ovf("overflow in -") } }
#[allow(dead_code)]
#[inline]
fn pruv_mul(a: i64, b: i64) -> i64 { match a.checked_mul(b) { Some(v) => v, None => pruv_ovf("overflow in *") } }
#[allow(dead_code)]
#[inline]
fn pruv_div(a: i64, b: i64) -> i64 { a.checked_div(b).unwrap_or_else(|| pruv_ovf("division outside domain")) }
#[allow(dead_code)]
#[inline]
fn pruv_rem(a: i64, b: i64) -> i64 { a.checked_rem(b).unwrap_or_else(|| pruv_ovf("division outside domain")) }
#[allow(dead_code)]
#[inline]
fn pruv_neg(a: i64) -> i64 { match a.checked_neg() { Some(v) => v, None => pruv_ovf("overflow in unary -") } }
#[allow(dead_code)]
#[inline]
fn pruv_alloc(n: i64, v: i64) -> ::std::vec::Vec<i64> { if n < 0 || n > (1i64 << 40) { pruv_ovf("alloc length outside 0..2^40") } vec![v; n as usize] }
"##;

pub const CONTRACT_PRELUDE: &str = r##"#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_ud(what: &str) -> ! { panic!("pruv: requires undefined: {}", what) }
#[allow(dead_code)]
#[inline]
fn pruv_cidx(a: &[i64], i: i128) -> i128 { if i >= 0 && i < (a.len() as i128) { a[i as usize] as i128 } else { pruv_ud("array index out of range") } }
#[allow(dead_code)]
#[inline]
fn pruv_cadd(a: i128, b: i128) -> i128 { a.checked_add(b).unwrap_or_else(|| pruv_ud("i128 overflow in +")) }
#[allow(dead_code)]
#[inline]
fn pruv_csub(a: i128, b: i128) -> i128 { a.checked_sub(b).unwrap_or_else(|| pruv_ud("i128 overflow in -")) }
#[allow(dead_code)]
#[inline]
fn pruv_cmul(a: i128, b: i128) -> i128 { a.checked_mul(b).unwrap_or_else(|| pruv_ud("i128 overflow in *")) }
#[allow(dead_code)]
#[inline]
fn pruv_cneg(a: i128) -> i128 { a.checked_neg().unwrap_or_else(|| pruv_ud("i128 overflow in unary -")) }
#[allow(dead_code)]
#[inline]
fn pruv_cdiv(a: i128, b: i128) -> i128 { if b == 0 { pruv_ud("division by zero in /") } a.checked_div_euclid(b).unwrap_or_else(|| pruv_ud("i128 overflow in /")) }
#[allow(dead_code)]
#[inline]
fn pruv_crem(a: i128, b: i128) -> i128 { if b == 0 { pruv_ud("division by zero in %") } if b == -1 { return 0 } a.checked_rem_euclid(b).unwrap_or_else(|| pruv_ud("i128 overflow in %")) }
"##;

/// Appended right after SAFE_PRELUDE only in safe mode for programs that use `[u8]`.
pub const SAFE_PRELUDE_U8: &str = r##"#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_elem_oor(v: i64) -> ! { panic!("pruv: element out of range: {} (u8 0..=255)", v) }
#[allow(dead_code)]
#[inline]
fn pruv_get_u8(a: &[u8], i: i64) -> i64 { a[pruv_idx(i, a.len())] as i64 }
#[allow(dead_code)]
#[inline]
fn pruv_set_u8(a: &mut [u8], i: i64, v: i64) { let k = pruv_idx(i, a.len()); if v < 0 || v > 255 { pruv_elem_oor(v) } a[k] = v as u8; }
#[allow(dead_code)]
#[inline]
fn pruv_alloc_u8(n: i64, v: i64) -> ::std::vec::Vec<u8> { if n < 0 || n > (1i64 << 40) { pruv_ovf("alloc length outside 0..2^40") } if v < 0 || v > 255 { pruv_elem_oor(v) } vec![v as u8; n as usize] }
"##;

const SAFE_PRELUDE_U16: &str = r##"#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_elem_oor_u16(v: i64) -> ! { panic!("pruv: element out of range: {} (u16 0..=65535)", v) }
#[allow(dead_code)]
#[inline]
fn pruv_get_u16(a: &[u16], i: i64) -> i64 { a[pruv_idx(i, a.len())] as i64 }
#[allow(dead_code)]
#[inline]
fn pruv_set_u16(a: &mut [u16], i: i64, v: i64) { let k = pruv_idx(i, a.len()); if v < 0 || v > 65535 { pruv_elem_oor_u16(v) } a[k] = v as u16; }
#[allow(dead_code)]
#[inline]
fn pruv_alloc_u16(n: i64, v: i64) -> ::std::vec::Vec<u16> { if n < 0 || n > (1i64 << 40) { pruv_ovf("alloc length outside 0..2^40") } if v < 0 || v > 65535 { pruv_elem_oor_u16(v) } vec![v as u16; n as usize] }
"##;

fn buffer_elem_check(elem: &str, value: &str) -> String {
    match elem {
        "u8" => format!("if {value} < 0 || {value} > 255 {{ pruv_elem_oor({value}) }} "),
        "u16" => format!("if {value} < 0 || {value} > 65535 {{ pruv_elem_oor_u16({value}) }} "),
        _ => String::new(),
    }
}

/// Appended right after CONTRACT_PRELUDE only for the runtime requires check of programs that use `[u8]`.
pub const CONTRACT_PRELUDE_U8: &str = r##"#[allow(dead_code)]
#[inline]
fn pruv_cidx_u8(a: &[u8], i: i128) -> i128 { if i >= 0 && i < (a.len() as i128) { a[i as usize] as i128 } else { pruv_ud("array index out of range") } }
"##;

// G2 A5: appended after SAFE_PRELUDE_U8 (if present) only in safe mode for programs that use `[bool]`.
pub const SAFE_PRELUDE_BOOL: &str = r##"#[allow(dead_code)]
#[inline]
fn pruv_get_bool(a: &[bool], i: i64) -> bool { a[pruv_idx(i, a.len())] }
#[allow(dead_code)]
#[inline]
fn pruv_set_bool(a: &mut [bool], i: i64, v: bool) { let k = pruv_idx(i, a.len()); a[k] = v; }
#[allow(dead_code)]
#[inline]
fn pruv_alloc_bool(n: i64, v: bool) -> ::std::vec::Vec<bool> { if n < 0 || n > (1i64 << 40) { pruv_ovf("alloc length outside 0..2^40") } vec![v; n as usize] }
"##;

// G2 A5: appended after CONTRACT_PRELUDE_U8 (if present) only for the runtime requires check of programs that use `[bool]`.
pub const CONTRACT_PRELUDE_BOOL: &str = r##"#[allow(dead_code)]
#[inline]
fn pruv_cidx_bool(a: &[bool], i: i128) -> bool { if i >= 0 && i < (a.len() as i128) { a[i as usize] } else { pruv_ud("array index out of range") } }
"##;

// G2 B2: appended after the user types for programs that use str, regardless of mode.
pub const STR_PRELUDE: &str = r##"#[allow(dead_code)]
#[inline]
fn pruv_str_boundary(a: &str, i: i64) -> bool { i >= 0 && (i as u64) <= (a.len() as u64) && a.is_char_boundary(i as usize) }
"##;

// G2 B2: appended after SAFE_PRELUDE_BOOL (if present) only in safe mode for programs that use str.
pub const SAFE_PRELUDE_STR: &str = r##"#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_slice_oob(lo: i64, hi: i64, len: usize) -> ! { panic!("pruv: string slice out of bounds: {}..{} (len {})", lo, hi, len) }
#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_slice_cut(lo: i64, hi: i64, len: usize) -> ! { panic!("pruv: UTF-8 boundary error: {}..{} (len {})", lo, hi, len) }
#[allow(dead_code)]
#[inline]
fn pruv_get_str(a: &str, i: i64) -> i64 { a.as_bytes()[pruv_idx(i, a.len())] as i64 }
#[allow(dead_code)]
#[inline]
fn pruv_substr(a: &str, lo: i64, hi: i64) -> ::std::string::String { if !(lo >= 0 && lo <= hi && (hi as u64) <= (a.len() as u64)) { pruv_slice_oob(lo, hi, a.len()) } if !(a.is_char_boundary(lo as usize) && a.is_char_boundary(hi as usize)) { pruv_slice_cut(lo, hi, a.len()) } ::std::string::String::from(&a[(lo as usize)..(hi as usize)]) }
"##;

// G2 B2: appended after CONTRACT_PRELUDE_BOOL (if present) only for the runtime requires check of programs that use str.
pub const CONTRACT_PRELUDE_STR: &str = r##"#[allow(dead_code)]
#[inline]
fn pruv_cidx_str(a: &str, i: i128) -> i128 { if i >= 0 && i < (a.len() as i128) { a.as_bytes()[i as usize] as i128 } else { pruv_ud("array index out of range") } }
#[allow(dead_code)]
#[inline]
fn pruv_cboundary(a: &str, i: i128) -> bool { i >= 0 && i <= (a.len() as i128) && a.is_char_boundary(i as usize) }
"##;

// ---------------------------------------------------------------------------
// G9 A2: runtime contract helpers for `size` and for equality of extended (buffer-free recursive) values. They are emitted
// only when a runtime requires needs them (see Gen::g9_helper_texts) and share the entry's iteration budget.
// ---------------------------------------------------------------------------
const G9_TICK: &str = r##"#[allow(dead_code)]
#[inline]
fn pruv_g9_tick(pruv_budget: &mut i64) { *pruv_budget -= 1; if *pruv_budget < 0 { pruv_ud("contract iteration budget exceeded") } }
"##;
const G9_HELPER_ALLOW: &str =
    "#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unreachable_patterns)]";

/// names of the user types a field of type t can contribute to `size` / structural equality (Python `nominals_in`)
fn nominals_in(t: &GType) -> Vec<String> {
    if t.owner.is_none() && !t.args.is_empty() && (t.name == "option" || t.name == "result") {
        return t.args.iter().flat_map(nominals_in).collect();
    }
    if t.is_user_type() && !crate::intwidth::is_narrow(&t.name) {
        return vec![t.name.clone()];
    }
    Vec::new()
}

fn is_optres(t: &GType) -> bool {
    t.owner.is_none() && !t.args.is_empty() && (t.name == "option" || t.name == "result")
}

/// G2 B2: string literal spelling LIT (spec 1.2). The bytes are UTF-8, guaranteed by the parser.
/// LB9 SL (R-6g8-3): immutable `let x: str = "lit";` locals whose every read is a borrow (a `str` parameter of a
/// catalog or user call, `len`, an index, or the source of `subview` / `substr`) stay `&'static str`, as hand Rust
/// writes it. Disjoint immutable bindings may share a name.
/// R-6g9-19 (LG1-2 G1): a user fn whose result is `str`, which declares no `alloc` and whose every `return` is a
/// string literal returns the literal's `&'static str`. Its calls may only bind a static text local.
pub(crate) fn static_str_fn(f: &Function) -> bool {
    !f.effects.iter().any(|e| e == "alloc") && (literal_shape(f, true) || static_table_fn(f))
}

/// A literal table stores static str views. Returning a selected cell copies the view.
fn static_table_fn(f: &Function) -> bool {
    if f.ret != "str"
        || f.foreign.is_some()
        || !f.tparams.is_empty()
        || f.borrowed_result
        || f.cost.is_some()
        || f.pred
    {
        return false;
    }
    let [Stmt::Let(table), Stmt::Return(ret)] = f.body.as_slice() else {
        return false;
    };
    !table.mutable
        && GType::from_key(&table.ty).is_fixed_str()
        && matches!(&table.value, Expr::Call(c) if crate::ast::is_array_lit(&c.name))
        && matches!(&ret.value, Some(Expr::Index(i)) if matches!(i.array.as_ref(), Expr::Var(v) if v.name == table.name))
}

/// A `str` fn whose every `return` is a string literal (with at least one byte unless `allow_empty`).
fn literal_shape(f: &Function, allow_empty: bool) -> bool {
    fn literal_returns(stmts: &[Stmt], any: &mut bool, allow_empty: bool) -> bool {
        stmts.iter().all(|st| match st {
            Stmt::Return(r) => {
                *any = true;
                matches!(&r.value, Some(Expr::StrLit(l)) if !l.empty && (allow_empty || !l.value.is_empty()))
            }
            Stmt::If(x) => literal_returns(&x.then, any, allow_empty) && literal_returns(&x.els, any, allow_empty),
            Stmt::While(x) => literal_returns(&x.body, any, allow_empty),
            Stmt::ForMap(x) => literal_returns(&x.body, any, allow_empty),
            Stmt::Match(x) => x.arms.iter().all(|a| literal_returns(&a.body, any, allow_empty)),
            _ => true,
        })
    }
    let mut any = false;
    f.ret == "str"
        && f.foreign.is_none()
        && f.tparams.is_empty()
        && !f.borrowed_result
        && f.cost.is_none()
        && !f.pred
        && literal_returns(&f.body, &mut any, allow_empty)
        && any
}

/// R-6g9-19 (STR-LIT-1): an allocating literal text fn. A `! alloc` user fn of the R-6g9-19 shape (the empty literal
/// allowed) whose parameters are all read scalars keeps its owned `String` result, and verified Rust also emits the
/// private twin `pruv_lit_NAME` returning the literal's `&'static str`. A call in a borrow position (a `str` read
/// argument, `len`, a borrow-only `let x: str`) calls the twin, so it allocates nothing, as hand Rust's `&'static str`
/// const fn; every other use keeps the owned call.
pub(crate) fn lit_text_fn(f: &Function) -> bool {
    f.effects.iter().any(|e| e == "alloc")
        && literal_shape(f, true)
        && f.params.iter().all(|p| {
            !p.take
                && p.mode_pos.is_none()
                && !p.by_ref
                && p.refine.is_none()
                && (p.ty == "bool" || crate::intwidth::of(&p.ty).is_some())
        })
}

/// R-6g9-19: the first call of a static text fn that is not the whole value of one of `statics` (line, col, name).
/// R-6g9-19: the first call of a static text fn inside `e`
pub(crate) fn static_str_call(
    e: &Expr,
    fmap: &HashMap<String, &Function>,
) -> Option<(i64, i64, String)> {
    if let Expr::Call(c) = e {
        if fmap.get(&c.name).is_some_and(|g| static_str_fn(g)) {
            return Some((c.line, c.col, c.name.clone()));
        }
    }
    crate::refine::kids(e)
        .into_iter()
        .find_map(|k| static_str_call(k, fmap))
}

pub(crate) fn static_str_misuse(
    f: &Function,
    fmap: &HashMap<String, &Function>,
    statics: &HashSet<String>,
) -> Option<(i64, i64, String)> {
    use static_str_call as ex;
    /// LG7-12: the value of a static text local: a static call may be a result arm of a value `if` / `match`; its
    /// arguments, conditions, scrutinees and guards keep the rule
    fn arm(e: &Expr, fmap: &HashMap<String, &Function>) -> Option<(i64, i64, String)> {
        match e {
            Expr::Call(c)
                if crate::ast::ValueIf::matches(c) || crate::ast::ValueMatch::matches(c) =>
            {
                ex(&c.args[0], fmap).or_else(|| c.args[1..].iter().find_map(|a| arm(a, fmap)))
            }
            Expr::Call(c) if c.name == crate::ast::ARM_GUARD && c.args.len() == 2 => {
                ex(&c.args[0], fmap).or_else(|| arm(&c.args[1], fmap))
            }
            Expr::Call(c) if fmap.get(&c.name).is_some_and(|g| static_str_fn(g)) => {
                c.args.iter().find_map(|a| ex(a, fmap))
            }
            v => ex(v, fmap),
        }
    }
    fn block(
        stmts: &[Stmt],
        fmap: &HashMap<String, &Function>,
        statics: &HashSet<String>,
    ) -> Option<(i64, i64, String)> {
        stmts.iter().find_map(|st| match st {
            Stmt::Let(x) if statics.contains(&x.name) => arm(&x.value, fmap),
            Stmt::Let(x) => ex(&x.value, fmap),
            Stmt::Assign(x) => ex(&x.value, fmap),
            Stmt::IndexAssign(x) => ex(&x.index, fmap).or_else(|| ex(&x.value, fmap)),
            Stmt::If(x) => ex(&x.cond, fmap)
                .or_else(|| block(&x.then, fmap, statics))
                .or_else(|| block(&x.els, fmap, statics)),
            Stmt::While(x) => ex(&x.cond, fmap)
                .or_else(|| x.invariants.iter().find_map(|i| ex(i, fmap)))
                .or_else(|| ex(&x.decreases, fmap))
                .or_else(|| block(&x.body, fmap, statics)),
            Stmt::ForMap(x) => ex(&x.place, fmap)
                .or_else(|| x.invariants.iter().find_map(|i| ex(i, fmap)))
                .or_else(|| block(&x.body, fmap, statics)),
            Stmt::Break(_) | Stmt::Continue(_) => None,
            Stmt::Return(x) => x.value.as_ref().and_then(|v| ex(v, fmap)),
            Stmt::Assert(x) => ex(&x.cond, fmap),
            Stmt::ExprStmt(x) => ex(&x.expr, fmap),
            Stmt::FieldAssign(x) => ex(&x.value, fmap),
            Stmt::Par(x) => x.calls.iter().find_map(|c| ex(c, fmap)),
            Stmt::Match(x) => ex(&x.scrutinee, fmap)
                .or_else(|| x.arms.iter().find_map(|a| block(&a.body, fmap, statics))),
        })
    }
    f.requires
        .iter()
        .chain(&f.ensures)
        .chain(&f.decreases)
        .chain(&f.cost)
        .find_map(|e| ex(e, fmap))
        .or_else(|| block(&f.body, fmap, statics))
}

/// R-6g8-3 (LG7-12): a static text initialiser: a string literal, a static text call (or, with `lit`, a STR-LIT-1
/// twin call), or a value `if` / value `match` whose every result arm is one. Conditions, scrutinees and guards are
/// not judged here (they keep their own rules).
pub(crate) fn static_init(
    e: &Expr,
    fmap: &HashMap<String, &Function>,
    lit: &HashSet<String>,
) -> bool {
    match e {
        Expr::StrLit(_) => true,
        Expr::Call(c) if crate::ast::ValueIf::matches(c) => {
            c.args[1..].iter().all(|a| static_init(a, fmap, lit))
        }
        // a view match (R-6e-31h, a borrowed `Option<String>` scrutinee) only views its scrutinee; its arms are judged
        Expr::Call(c) if crate::ast::ValueMatch::matches(c) => {
            c.args.len() > 1 && c.args[1..].iter().all(|a| static_init(a, fmap, lit))
        }
        // P9a-7: a guarded arm value before the checker lowers it
        Expr::Call(c) if c.name == crate::ast::ARM_GUARD && c.args.len() == 2 => {
            static_init(&c.args[1], fmap, lit)
        }
        Expr::Call(c) => {
            lit.contains(&c.name) || fmap.get(&c.name).is_some_and(|g| static_str_fn(g))
        }
        _ => false,
    }
}

/// R-6g8-3 (LG7-12): a static text initialiser that selects (a value `if` / `match`), not a bare literal or call
pub(crate) fn static_select(e: &Expr) -> bool {
    matches!(e, Expr::Call(c) if crate::ast::ValueIf::matches(c) || crate::ast::ValueMatch::matches(c))
}

pub(crate) fn static_str_locals(
    f: &Function,
    fmap: &HashMap<String, &Function>,
) -> HashSet<String> {
    static_str_locals_with(f, fmap, &HashSet::new(), false, &HashSet::new()).0
}

/// static_str_locals, where a borrow-only `let x: str = g(..);` of a `lit` fn (STR-LIT-1 twin calls) also counts,
/// and with `mut_lits` (STR-COPY-1, verified Rust only) a borrow-only `let mut x: str = "a";` whose every
/// assignment is a string literal counts too (`let mut x: &'static str`)
pub(crate) fn static_str_locals_with(
    f: &Function,
    fmap: &HashMap<String, &Function>,
    lit: &HashSet<String>,
    mut_lits: bool,
    direct: &HashSet<String>,
) -> (HashSet<String>, HashSet<String>) {
    struct Scan<'m, 'f> {
        // LLVM permits allocating literal tables only as direct initializers, and
        // only at a unique binding. Compound initializers retain their old rules.
        direct: &'m HashSet<String>,
        direct_lets: HashSet<String>,
        mut_lits: bool,
        lit: &'m HashSet<String>,
        fmap: &'m HashMap<String, &'f Function>,
        lets: Vec<String>,
        binders: Vec<String>,
        mutable: HashSet<String>,
        bad: HashSet<String>,
        hidden: Vec<String>,
    }
    impl Scan<'_, '_> {
        fn visit(&mut self, e: &Expr, ok: bool) {
            match e {
                Expr::Var(v) => {
                    if !ok && !self.hidden.contains(&v.name) {
                        self.bad.insert(v.name.clone());
                    }
                }
                Expr::Move(m) => {
                    if !self.hidden.contains(&m.name) {
                        self.bad.insert(m.name.clone());
                    }
                }
                Expr::Quant(q) => {
                    // a quantifier binder shadows a local of the same name (contract expansion may inline one)
                    self.visit(&q.lo, false);
                    self.visit(&q.hi, false);
                    self.hidden.push(q.var.clone());
                    self.visit(&q.body, false);
                    for t in &q.triggers {
                        self.visit(t, false);
                    }
                    self.hidden.pop();
                }
                // Text tests borrow both operands, even before lowering to string_eq.
                Expr::Binary(x) if matches!(x.op.as_str(), "==" | "!=") => {
                    self.visit(&x.left, true);
                    self.visit(&x.right, true);
                }
                Expr::Call(c) if crate::ast::ValueMatch::matches(c) => {
                    // LG7-12: the pattern binders of a value match arm hide outer locals of the same name in its guard
                    // and value
                    self.visit(&c.args[0], true);
                    for (a, v) in crate::ast::ValueMatch::arms(c).iter().zip(&c.args[1..]) {
                        let mut names = HashSet::new();
                        a.binders
                            .iter()
                            .for_each(|b| crate::check::pat_slot_names(b, &mut names));
                        a.pats
                            .iter()
                            .flatten()
                            .for_each(|p| crate::check::pat_tuple_names(p, &mut names));
                        // a slice arm's rest binder (`[_, t @ ..]`) is spelled in its ctor
                        if let Some(Some(r)) = crate::check::slice_arm_shape(&a.ctor) {
                            if !r.is_empty() {
                                names.insert(r.to_string());
                            }
                        }
                        let depth = self.hidden.len();
                        self.hidden.extend(names);
                        self.visit(v, false);
                        self.hidden.truncate(depth);
                    }
                }
                Expr::Index(x) => {
                    self.visit(&x.array, true);
                    self.visit(&x.index, false);
                }
                Expr::Call(c) => {
                    let n = c.name.as_str();
                    let flags: Vec<bool> = if n == "pruv_find" {
                        vec![true; 2]
                    } else if (matches!(n, "len" | "str_bytes") && c.args.len() == 1)
                        || (matches!(
                            n,
                            "subview" | "substr" | "pruv_rfind_char" | "pruv_matches_count"
                        ) && !c.args.is_empty())
                    {
                        (0..c.args.len()).map(|i| i == 0).collect()
                    } else if let Some(g) = self.fmap.get(n) {
                        (0..c.args.len())
                            .map(|i| {
                                g.params.get(i).map_or(false, |p| {
                                    p.ty == "str" && p.mode_pos.is_none() && !p.take
                                })
                            })
                            .collect()
                    } else if let Some(cf) = catalog_fn(n) {
                        (0..c.args.len())
                            .map(|i| {
                                cf.params
                                    .get(i)
                                    .map_or(false, |p| p.ty == GType::str() && !p.inout && !p.take)
                            })
                            .collect()
                    } else {
                        vec![false; c.args.len()]
                    };
                    for (x, ok_x) in c.args.iter().zip(flags) {
                        self.visit(x, ok_x);
                    }
                }
                _ => {
                    for k in crate::refine::kids(e) {
                        self.visit(k, false);
                    }
                }
            }
        }
        fn block(&mut self, stmts: &[Stmt]) {
            for st in stmts {
                match st {
                    Stmt::Let(x) => {
                        self.binders.push(x.name.clone());
                        if !x.mutable && x.ty == "str" && x.refine.is_none() {
                            // Complex argument evaluation stays in the original owned-call
                            // path, including its nested temporaries and cleanup on failure.
                            if matches!(&x.value, Expr::Call(c) if self.direct.contains(&c.name)
                                && c.args.iter().all(|a| matches!(a, Expr::Var(_) | Expr::BoolLit(_) | Expr::IntLit(_))))
                            {
                                self.direct_lets.insert(x.name.clone());
                            } else if static_init(&x.value, self.fmap, self.lit) {
                                self.lets.push(x.name.clone());
                            }
                        } else if self.mut_lits
                            && x.mutable
                            && x.ty == "str"
                            && x.refine.is_none()
                            && matches!(&x.value, Expr::StrLit(l) if !l.empty)
                        {
                            self.lets.push(x.name.clone());
                            self.mutable.insert(x.name.clone());
                        }
                        self.visit(&x.value, false);
                    }
                    Stmt::Assign(x) => {
                        // STR-COPY-1: a mutable static text local takes only string literals
                        if x.deref || !matches!(&x.value, Expr::StrLit(l) if !l.empty) {
                            self.bad.insert(x.name.clone());
                        }
                        self.visit(&x.value, false)
                    }
                    Stmt::IndexAssign(x) => {
                        self.visit(&x.index, false);
                        self.visit(&x.value, false);
                    }
                    Stmt::If(x) => {
                        self.visit(&x.cond, false);
                        self.block(&x.then);
                        self.block(&x.els);
                    }
                    Stmt::While(x) => {
                        self.visit(&x.cond, false);
                        for i in &x.invariants {
                            self.visit(i, false);
                        }
                        self.visit(&x.decreases, false);
                        self.block(&x.body);
                    }
                    Stmt::ForMap(x) => {
                        self.binders.push(x.key.clone());
                        self.binders.push(x.val.clone());
                        self.visit(&x.place, false);
                        for i in &x.invariants {
                            self.visit(i, false);
                        }
                        self.block(&x.body);
                    }
                    Stmt::Break(_) | Stmt::Continue(_) => {}
                    Stmt::Return(x) => {
                        if let Some(v) = &x.value {
                            self.visit(v, false);
                        }
                    }
                    Stmt::Assert(x) => self.visit(&x.cond, false),
                    Stmt::ExprStmt(x) => self.visit(&x.expr, false),
                    Stmt::FieldAssign(x) => self.visit(&x.value, false),
                    Stmt::Par(x) => {
                        for c in &x.calls {
                            self.visit(c, false);
                        }
                    }
                    Stmt::Match(x) => {
                        self.visit(&x.scrutinee, true);
                        for arm in &x.arms {
                            self.binders.extend(arm.binders.iter().cloned());
                            self.block(&arm.body);
                        }
                        self.block(&x.els);
                    }
                }
            }
        }
    }
    let mut sc = Scan {
        direct,
        direct_lets: HashSet::new(),
        mut_lits,
        lit,
        fmap,
        lets: Vec::new(),
        binders: f.params.iter().map(|p| p.name.clone()).collect(),
        mutable: HashSet::new(),
        bad: HashSet::new(),
        hidden: Vec::new(),
    };
    sc.block(&f.body);
    let Scan {
        lets,
        mut direct_lets,
        binders,
        mutable,
        bad,
        ..
    } = sc;
    if !direct_lets.is_empty() {
        direct_lets.retain(|n| !bad.contains(n));
        let mut seen = HashSet::new();
        for name in &binders {
            if direct_lets.contains(name) && !seen.insert(name) {
                direct_lets.remove(name);
            }
        }
    }
    let statics = lets
        .iter()
        .filter(|n| {
            let count = binders.iter().filter(|b| *b == *n).count();
            !bad.contains(*n)
                && (count == 1
                    || !mutable.contains(*n) && lets.iter().filter(|b| *b == *n).count() == count)
        })
        .cloned()
        .collect();
    (statics, direct_lets)
}

fn lit_str(bytes: &[u8]) -> String {
    let mut s = String::from("\"");
    for ch in String::from_utf8_lossy(bytes).chars() {
        let c = ch as u32;
        if (0x20..=0x7E).contains(&c) && ch != '"' && ch != '\\' {
            s.push(ch);
        } else {
            s.push_str(&format!("\\u{{{:x}}}", c));
        }
    }
    s.push('"');
    s
}

/// The payload types of a structured Option or Result constructor.
fn ctor_type(ty: &Option<String>) -> Option<GType> {
    let t = ty.as_deref()?;
    if !is_g3_key(t) {
        return None;
    }
    let g = GType::try_from_key(t).ok()?;
    is_optres(&g).then_some(g)
}

/// P7-1: the fixed-array type of a type key.
fn fixed_key(t: &str) -> Option<GType> {
    if !is_g3_key(t) {
        return None;
    }
    GType::try_from_key(t).ok().filter(GType::is_fixed)
}

/// Arrays whose slots are read and written directly at their declared Rust type.
fn direct_elem(t: &str) -> Option<GType> {
    if array_elem_name(t) == Some("f64") {
        return Some(GType::f64());
    }
    fixed_key(t)?.fixed_parts().map(|(e, _)| e.clone())
}

fn direct_store_elem(t: &str) -> Option<GType> {
    if let Some(elem) = t.strip_prefix("vec<").and_then(|t| t.strip_suffix('>')) {
        return Some(GType::from_key(elem));
    }
    direct_elem(t)
}

/// The array element type name of the expression ("i64" if it is not an array).
/// R-6f-14: the P3 prefilter view of a quantifier. A `-` over an integer literal becomes the negated literal, and a
/// variable of type `Vec<i64>` reads as a plain i64 array (both index as `x[k]` and have `x.len()`), so fast_forall and
/// cfast take entry clauses like `forall q in 0..len(v): -LIMIT <= v[q] && v[q] <= LIMIT`. Only the prefilter sees
/// the view; the scalar loop and the failure message still use the original quantifier.
fn fast_view(q: &Quant) -> Quant {
    fn walk(e: &Expr) -> Expr {
        match e {
            Expr::Unary(u) if u.op == "-" => match &*u.operand {
                Expr::IntLit(l) if !l.value.starts_with('-') && l.value.parse::<i128>().is_ok() => {
                    Expr::IntLit(IntLit {
                        value: format!("-{}", l.value),
                        ..l.clone()
                    })
                }
                _ => e.clone(),
            },
            Expr::Unary(u) => Expr::Unary(Unary {
                operand: Box::new(walk(&u.operand)),
                ..u.clone()
            }),
            Expr::Binary(b) => Expr::Binary(Binary {
                left: Box::new(walk(&b.left)),
                right: Box::new(walk(&b.right)),
                ..b.clone()
            }),
            Expr::Index(ix) => Expr::Index(Index {
                array: Box::new(walk(&ix.array)),
                index: Box::new(walk(&ix.index)),
                ..ix.clone()
            }),
            Expr::Call(c) if c.name == "len" => Expr::Call(Call {
                args: c.args.iter().map(walk).collect(),
                ..c.clone()
            }),
            Expr::Var(v) if v.ty.as_deref() == Some("vec<i64>") => Expr::Var(Var {
                ty: Some("array".to_string()),
                ..v.clone()
            }),
            _ => e.clone(),
        }
    }
    Quant {
        body: Box::new(walk(&q.body)),
        ..q.clone()
    }
}

fn elem_of(e: &Expr) -> &'static str {
    expr_ty(e)
        .as_deref()
        .and_then(array_elem_name)
        .unwrap_or("i64")
}

/// Checked integer operation and its runtime failure message.
fn safe_arith(op: &str) -> Option<(&'static str, &'static str)> {
    const DIV_DOMAIN: &str = "division outside domain";
    match op {
        "+" => Some(("add", "overflow in +")),
        "-" => Some(("sub", "overflow in -")),
        "*" => Some(("mul", "overflow in *")),
        "/" => Some(("div", DIV_DOMAIN)),
        "%" => Some(("rem", DIV_DOMAIN)),
        _ => None,
    }
}

fn safe_small_int_helper(ty: &str, method: &str, message: &str) -> String {
    format!(
        "#[inline]\nfn pruv_{method}_{ty}(a: {ty}, b: {ty}) -> {ty} {{ a.checked_{method}(b).unwrap_or_else(|| pruv_ovf({message:?})) }}\n"
    )
}

/// CONTRACT_ARITH table
fn contract_arith(op: &str) -> Option<&'static str> {
    match op {
        "+" => Some("pruv_cadd"),
        "-" => Some("pruv_csub"),
        "*" => Some("pruv_cmul"),
        "/" => Some("pruv_cdiv"),
        "%" => Some("pruv_crem"),
        _ => None,
    }
}

/// P2: bit builtin -> Rust operator (Python BIT_RUST, same order); later batches add entries. The contract helper
/// pruv_c<name> is emitted only when a contract uses the builtin.
pub(crate) const BIT_RUST: [(&str, &str); 7] = [
    ("band", "&"),
    ("bor", "|"),
    ("bxor", "^"),
    ("wrapping_shl", "<<"),
    ("ushr", ">>"),
    ("wrapping_add", "wrapping_add"),
    ("wrapping_mul", "wrapping_mul"),
];

/// P2 batch 3: wrapping arithmetic is an i64 method call instead of an operator (Python WRAP_RUST).
fn is_wrap_rust(n: &str) -> bool {
    n == "wrapping_add" || n == "wrapping_mul"
}

/// Python CONTRACT_WRAP_HELPER % (name, name, name)
fn contract_wrap_helper(n: &str) -> String {
    format!(
        "#[allow(dead_code)]\n#[inline]\nfn pruv_c{n}(a: i128, b: i128) -> i128 {{ if a < (i64::MIN as i128) || a > (i64::MAX as i128) || b < (i64::MIN as i128) || b > (i64::MAX as i128) {{ pruv_ud(\"argument outside i64 in {n}\") }} ((a as i64).{n}(b as i64)) as i128 }}\n",
        n = n
    )
}

fn bit_rust(n: &str) -> Option<&'static str> {
    BIT_RUST.iter().find(|(k, _)| *k == n).map(|(_, op)| *op)
}

/// P2 batch 4: Python CONTRACT_LOAD_HELPER (load_be in a runtime contract, included only when used)
pub(crate) const CONTRACT_LOAD_HELPER: &str = "#[allow(dead_code)]\n#[inline]\nfn pruv_cload_be(a: &[u8], i: i128, n: usize) -> i128 { if i < 0 || i > (a.len() as i128) - (n as i128) { pruv_ud(\"array index out of range\") } let mut w: u64 = 0; for k in 0..n { w = (w << 8) | (a[(i as usize) + k] as u64); } ((w as i64) as i128) }\n";

/// P2 batch 2: --no-verify helper name of a shift builtin (Python SHIFT_SAFE); None for the other bit builtins.
fn shift_safe(n: &str) -> Option<&'static str> {
    match n {
        "wrapping_shl" => Some("pruv_shl"),
        "ushr" => Some("pruv_ushr"),
        "<<" => Some("pruv_shl_chk"),
        ">>" => Some("pruv_shr_chk"),
        _ => None,
    }
}

/// LG7: Python CONTRACT_OPS (bit operator -> contract helper name part)
fn contract_op_name(op: &str) -> Option<&'static str> {
    match op {
        "&" => Some("and"),
        "|" => Some("or"),
        "^" => Some("xor"),
        "<<" => Some("shl"),
        ">>" => Some("shr"),
        _ => None,
    }
}

/// LG7: Python contract_op_helper(op): i128 contract value of a bit operator, undefined outside i64
fn contract_op_helper(op: &str) -> String {
    let check = if op == "<<" || op == ">>" {
        format!(
            "if b < 0 || b >= 64 {{ pruv_ud(\"shift count outside 0..64 in {}\") }}",
            op
        )
    } else {
        format!("if b < (i64::MIN as i128) || b > (i64::MAX as i128) {{ pruv_ud(\"argument outside i64 in {}\") }}", op)
    };
    let result_check = if op == "<<" {
        "if r < (i64::MIN as i128) || r > (i64::MAX as i128) { pruv_ud(\"overflow in <<\") }"
    } else {
        ""
    };
    format!("#[inline]\nfn pruv_c{}_op(a: i128, b: i128) -> i128 {{ if a < (i64::MIN as i128) || a > (i64::MAX as i128) {{ pruv_ud(\"argument outside i64 in {}\") }} {} let r = a {} b; {} r }}\n",
        contract_op_name(op).unwrap(), op, check, op, result_check)
}

/// Python SAFE_SHIFT_HELPER % (helper, op)
fn safe_shift_helper(helper: &str, op: &str) -> String {
    if matches!(helper, "pruv_shl_chk" | "pruv_shr_chk") {
        let body = if op == "<<" {
            "let r = a.wrapping_shl(k as u32); if (r >> k) != a { pruv_ovf(\"overflow in <<\") } r"
        } else {
            "a >> k"
        };
        return format!("#[inline]\nfn {helper}(a: i64, k: i64) -> i64 {{ if k < 0 || k >= 64 {{ pruv_ovf(\"shift count outside 0..64\") }} {body} }}\n");
    }
    format!(
        "#[allow(dead_code)]\n#[inline]\nfn {helper}(a: i64, k: i64) -> i64 {{ if k < 0 || k >= 64 {{ pruv_ovf(\"shift count outside 0..64\") }} (((a) as u64) {op} ((k) as u32)) as i64 }}\n",
        helper = helper,
        op = op
    )
}

/// Python CONTRACT_SHIFT_HELPER % (name, name, name, op)
fn contract_shift_helper(n: &str, op: &str) -> String {
    format!(
        "#[allow(dead_code)]\n#[inline]\nfn pruv_c{n}(a: i128, b: i128) -> i128 {{ if a < (i64::MIN as i128) || a > (i64::MAX as i128) || b < (i64::MIN as i128) || b > (i64::MAX as i128) {{ pruv_ud(\"argument outside i64 in {n}\") }} if b < 0 || b >= 64 {{ pruv_ud(\"shift count outside 0..64 in {n}\") }} ((((a as i64) as u64) {op} (b as u32)) as i64) as i128 }}\n",
        n = n,
        op = op
    )
}

/// Python CONTRACT_BIT_HELPER % (name, name, op)
fn contract_bit_helper(n: &str, op: &str) -> String {
    format!(
        "#[allow(dead_code)]\n#[inline]\nfn pruv_c{n}(a: i128, b: i128) -> i128 {{ if a < (i64::MIN as i128) || a > (i64::MAX as i128) || b < (i64::MIN as i128) || b > (i64::MAX as i128) {{ pruv_ud(\"argument outside i64 in {n}\") }} ((a as i64) {op} (b as i64)) as i128 }}\n",
        n = n,
        op = op
    )
}

// ---------- helpers ----------

/// In either operand order a positive lower bound hides negative half ties
/// and signed zero. Both versions of round yield NaN for NaN, so max returns
/// the bound. Keep the same evaluation order in bodies and entry contracts.
fn f64_args(n: &str, args: &[Expr], mut emit: impl FnMut(&Expr) -> R<String>) -> R<Vec<String>> {
    let bounded = matches!((n, args),
        ("f64_max", [Expr::Call(r), Expr::IntLit(k)] | [Expr::IntLit(k), Expr::Call(r)])
            if r.name == "f64_round" && k.value.parse::<f64>().is_ok_and(|v| v > 0.0));
    args.iter()
        .map(|e| {
            if let (true, Expr::Call(r)) = (bounded, e) {
                return Ok(format!("({}).round()", emit(arg(&r.args, 0)?)?));
            }
            emit(e)
        })
        .collect()
}

/// P18a (R-6z1): the f64 builtins as Rust f64 methods; `None` when `n` is not one of them
fn f64_method(n: &str, a: &[String]) -> Option<String> {
    let at = |i: usize| a.get(i).cloned().unwrap_or_default();
    Some(match n {
        "f64" => format!("(({}) as f64)", at(0)),
        "f64_is_nan" => format!("({}).is_nan()", at(0)),
        "f64_is_finite" => format!("({}).is_finite()", at(0)),
        "f64_is_infinite" => format!("({}).is_infinite()", at(0)),
        "f64_abs" => format!("({}).abs()", at(0)),
        "f64_fract" => format!("({}).fract()", at(0)),
        // LG-20: JS Math.floor / Math.round (ties toward +inf, a zero result keeps the sign of x)
        "pruv_round_away" => format!("({}).round()", at(0)),
        "f64_ceil" => format!("({}).ceil()", at(0)),
        "f64_floor" => format!("({}).floor()", at(0)),
        "f64_round" => format!(
            "{{ let pruv_rx: f64 = {}; let pruv_rr = pruv_rx.floor(); \
let pruv_rv = if pruv_rx - pruv_rr >= 0.5 {{ pruv_rr + 1.0 }} else {{ pruv_rr }}; \
if pruv_rv == 0.0 {{ pruv_rv.copysign(pruv_rx) }} else {{ pruv_rv }} }}",
            at(0)
        ),
        "f64_pow" => format!("({}).powf({})", at(0), at(1)),
        "f64_ln" => format!("({}).ln()", at(0)),
        "f64_sqrt" => format!("({}).sqrt()", at(0)),
        "f64_min" => format!("({}).min({})", at(0), at(1)),
        "f64_max" => format!("({}).max({})", at(0), at(1)),
        "f64_clamp" => format!("({}).clamp({}, {})", at(0), at(1), at(2)),
        "f64_from_bits" => format!("f64::from_bits({})", at(0)),
        "f64_to_bits" => format!("({}).to_bits()", at(0)),
        _ => return None,
    })
}

/// A whole str_cmp operand compared with integer zero can compare the texts directly.
fn str_cmp_zero(b: &crate::ast::Binary) -> Option<(&Call, &str)> {
    let is_zero = |e: &Expr| matches!(e, Expr::IntLit(lit) if lit.kind != crate::ast::LitKind::Float && lit.value == "0");
    let op = b.op.as_str();
    if !matches!(op, "<" | "<=" | ">" | ">=" | "==" | "!=") {
        return None;
    }
    match (&*b.left, &*b.right) {
        (Expr::Call(call), zero) if call.name == "str_cmp" && is_zero(zero) => Some((call, op)),
        (zero, Expr::Call(call)) if call.name == "str_cmp" && is_zero(zero) => {
            let reverse = match op {
                "<" => ">",
                "<=" => ">=",
                ">" => "<",
                ">=" => "<=",
                _ => op,
            };
            Some((call, reverse))
        }
        _ => None,
    }
}

fn byte_comparison(call: &Call) -> bool {
    call.args
        .iter()
        .any(|e| expr_ty(e).as_deref() == Some("array_u8"))
}

fn expr_ty(e: &Expr) -> &Option<String> {
    match e {
        Expr::Spent(x) => &x.ty,
        Expr::IntLit(x) => &x.ty,
        Expr::BoolLit(x) => &x.ty,
        Expr::StrLit(x) => &x.ty,
        Expr::Var(x) => &x.ty,
        Expr::Unary(x) => &x.ty,
        Expr::Binary(x) => &x.ty,
        Expr::Call(x) => &x.ty,
        Expr::Index(x) => &x.ty,
        Expr::Ctor(x) => &x.ty,
        Expr::Quant(x) => &x.ty,
        Expr::StructLit(x) => &x.ty,
        Expr::EnumCtor(x) => &x.ty,
        Expr::FieldAccess(x) => &x.ty,
        Expr::IsVariant(x) => &x.ty,
        Expr::VariantField(x) => &x.ty,
        Expr::Move(x) => &x.ty,
        Expr::InoutArg(x) => &x.ty,
    }
}

// A Pruv pointer-sized integer is 64 bits. Choose the evaluation width once for
// the whole arithmetic tree, before emitting either side of a comparison.
fn large_size_literal(ty: &str, value: &str) -> bool {
    match ty {
        "usize" => value.parse::<u64>().is_ok_and(|v| v > u32::MAX as u64),
        "isize" => value
            .parse::<i64>()
            .is_ok_and(|v| i32::try_from(v).is_err()),
        _ => false,
    }
}

/// An integer subtree made only of literals (`65536 * 65536`, `usize(1) << 40`).
fn literal_only(e: &Expr) -> bool {
    match e {
        Expr::IntLit(l) => l.kind != LitKind::Float,
        Expr::Unary(u) => u.op == "-" && literal_only(&u.operand),
        Expr::Call(c) if width_call(&c.name) => c.args.iter().all(literal_only),
        Expr::Call(c) => {
            matches!(c.name.as_str(), "usize" | "isize")
                && c.args.len() == 1
                && literal_only(&c.args[0])
        }
        Expr::Binary(b) => literal_only(&b.left) && literal_only(&b.right),
        _ => false,
    }
}

/// The exact value of a literal-only subtree; None when it is not computable here (overflow, division by zero).
fn literal_value(e: &Expr) -> Option<i128> {
    match e {
        Expr::IntLit(l) if l.kind != LitKind::Float => l.value.parse().ok(),
        Expr::Unary(u) if u.op == "-" => literal_value(&u.operand)?.checked_neg(),
        Expr::Call(c) if matches!(c.name.as_str(), "usize" | "isize") && c.args.len() == 1 => {
            literal_value(&c.args[0])
        }
        Expr::Call(c) if width_call(&c.name) && c.args.len() == 2 => {
            let (l, r) = (literal_value(&c.args[0])?, literal_value(&c.args[1])?);
            match c.name.as_str() {
                "pruv_int_min" => Some(l.min(r)),
                "pruv_int_max" => Some(l.max(r)),
                _ if l >= 0 && r > 0 => Some((l + r - 1) / r),
                _ => None,
            }
        }
        Expr::Binary(b) => {
            let (l, r) = (literal_value(&b.left)?, literal_value(&b.right)?);
            match b.op.as_str() {
                "+" => l.checked_add(r),
                "-" => l.checked_sub(r),
                "*" => l.checked_mul(r),
                "/" => l.checked_div(r),
                "%" => l.checked_rem(r),
                "&" => Some(l & r),
                "|" => Some(l | r),
                "^" => Some(l ^ r),
                "<<" if (0..64).contains(&r) => l.checked_mul(1 << r),
                ">>" if (0..64).contains(&r) => Some(l >> r),
                _ => None,
            }
        }
        _ => None,
    }
}

/// A literal-only subtree is 32-bit safe when every usize/isize value in it, intermediates included, fits the 32-bit
/// form of its type. Any other value, or one not computable here, takes the 64-bit evaluation (`isize(1) << 63` is
/// `i64::MIN` there, as in LLVM; `isize(H + H)` with `H = 2^30` is 2^31).
fn literal_fits_32(e: &Expr) -> bool {
    let fits = match expr_ty(e).as_deref() {
        Some("usize") => literal_value(e).is_some_and(|v| (0..=u32::MAX as i128).contains(&v)),
        Some("isize") => {
            literal_value(e).is_some_and(|v| (i32::MIN as i128..=i32::MAX as i128).contains(&v))
        }
        _ => true,
    };
    fits && match e {
        Expr::Unary(u) => literal_fits_32(&u.operand),
        Expr::Call(c) => c.args.iter().all(literal_fits_32),
        Expr::Binary(b) => literal_fits_32(&b.left) && literal_fits_32(&b.right),
        _ => true,
    }
}

/// A shift of a 32-bit usize/isize is exact only for a count known to be below 32; other counts shift at 64 bits.
fn shift_count_below_32(count: &Expr) -> bool {
    literal_only(count) && literal_value(count).is_some_and(|k| (0..32).contains(&k))
}

/// A conversion to usize/isize whose result feeds another conversion: it converts at the wide width.
fn size_conversion(e: &Expr) -> Option<&'static str> {
    match e {
        Expr::Call(c)
            if c.args.len() == 1
                && expr_ty(&c.args[0])
                    .as_deref()
                    .and_then(crate::intwidth::of)
                    .is_some_and(|w| !w.is_char()) =>
        {
            match c.name.as_str() {
                "usize" => Some("u64"),
                "isize" => Some("i64"),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Min, max and div_ceil compute in the evaluation width of their arguments.
fn width_call(name: &str) -> bool {
    matches!(name, "pruv_int_min" | "pruv_int_max" | "pruv_div_ceil")
}

fn wide_size(e: &Expr) -> Option<&'static str> {
    let ty = expr_ty(e).as_deref()?;
    let wide = match ty {
        "usize" => "u64",
        "isize" => "i64",
        _ => return None,
    };
    match e {
        Expr::IntLit(l) if large_size_literal(ty, &l.value) => Some(wide),
        // A literal or constant expression (with min, max, div_ceil and conversions) may leave the 32-bit range in
        // its result or in an intermediate although each literal fits.
        Expr::Binary(_) | Expr::Unary(_) | Expr::Call(_)
            if literal_only(e) && !literal_fits_32(e) =>
        {
            Some(wide)
        }
        // A shift by a count that may reach 32 shifts at 64 bits.
        Expr::Binary(b)
            if matches!(b.op.as_str(), "<<" | ">>") && !shift_count_below_32(&b.right) =>
        {
            Some(wide)
        }
        // Shift counts have their own type and form a separate expression.
        Expr::Binary(b) if matches!(b.op.as_str(), "<<" | ">>") => wide_size(&b.left),
        Expr::Binary(b) => wide_size(&b.left).or_else(|| wide_size(&b.right)),
        Expr::Unary(u) => wide_size(&u.operand),
        Expr::Call(c) if crate::ast::ValueIf::matches(c) || ValueMatch::matches(c) => {
            c.args[1..].iter().find_map(wide_size)
        }
        Expr::Call(c) if width_call(&c.name) => c.args.iter().find_map(wide_size),
        Expr::Call(c) if c.name == ty => match c.args.first()? {
            Expr::IntLit(l) if large_size_literal(ty, &l.value) => Some(wide),
            // A conversion of a pointer-sized conversion (`isize(usize(x))`) keeps the 64-bit value between them.
            Expr::Call(inner)
                if matches!(inner.name.as_str(), "usize" | "isize") && inner.args.len() == 1 =>
            {
                Some(wide)
            }
            // A conversion between the two pointer-sized types keeps the wide source value.
            src if matches!(expr_ty(src).as_deref(), Some("usize" | "isize")) => {
                wide_size(src).map(|_| wide)
            }
            _ => None,
        },
        _ => None,
    }
}

/// G6: (K, V) of a `hashmap<K,V>` typed expression (Python `a.ty.args[0], a.ty.args[1]`)
fn map_type_args(e: &Expr) -> R<(GType, GType)> {
    let t = expr_ty(e)
        .as_deref()
        .ok_or_else(|| "'NoneType' object has no attribute 'args'".to_string())?;
    let g = GType::try_from_key(t)?;
    if g.args.len() < 2 {
        return Err("tuple index out of range".to_string());
    }
    Ok((g.args[0].clone(), g.args[1].clone()))
}

/// The IndexError of Python `a[i]`
fn arg(a: &[Expr], i: usize) -> R<&Expr> {
    a.get(i)
        .ok_or_else(|| "list index out of range".to_string())
}

/// Python `format(n, "_")`: an underscore every three digits.
pub(crate) fn fmt_underscore(n: u64) -> String {
    let digits = n.to_string();
    let len = digits.len();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push('_');
        }
        out.push(ch);
    }
    out
}

/// The KeyError of TypeTable.decl
fn k_decl<'t>(tt: &'t TypeTable, ty: &str) -> R<&'t TypeDecl> {
    tt.decl(ty).ok_or_else(|| repr_str(ty))
}

/// TypeTable.variant (AttributeError for a struct, KeyError if missing)
fn k_variant<'t>(tt: &'t TypeTable, ty: &str, variant: &str) -> R<&'t VariantDecl> {
    match k_decl(tt, ty)? {
        TypeDecl::Enum(e) => e
            .variants
            .iter()
            .find(|v| v.name == variant)
            .ok_or_else(|| repr_str(&format!("{}::{}", ty, variant))),
        TypeDecl::Struct(_) => Err("'StructDecl' object has no attribute 'variants'".to_string()),
    }
}

/// TypeTable.fields
fn k_fields<'t>(tt: &'t TypeTable, ty: &str, variant: Option<&str>) -> R<&'t [FieldDecl]> {
    match k_decl(tt, ty)? {
        TypeDecl::Struct(s) => Ok(&s.fields),
        TypeDecl::Enum(_) => match variant {
            None => Err(repr_str(&format!("enum {} needs a variant", ty))),
            Some(v) => Ok(&k_variant(tt, ty, v)?.fields),
        },
    }
}

/// TypeTable.field_index
fn k_field_index(tt: &TypeTable, ty: &str, name: &str, variant: Option<&str>) -> R<usize> {
    k_fields(tt, ty, variant)?
        .iter()
        .position(|f| f.name == name)
        .ok_or_else(|| repr_str(name))
}

/// Builds `{f.name: f.value for f in e.fields}` once per literal (on duplicates the later one wins = dict).
/// Audit: scanning from the back for every field was quadratic in the field count.
fn init_map(fields: &[FieldInit]) -> std::collections::HashMap<&str, &Expr> {
    let mut m = std::collections::HashMap::new();
    for f in fields {
        m.insert(f.name.as_str(), &f.value);
    }
    m
}

/// init_map lookup (the Python KeyError message if missing)
fn init_value<'a>(m: &std::collections::HashMap<&str, &'a Expr>, name: &str) -> R<&'a Expr> {
    m.get(name).copied().ok_or_else(|| repr_str(name))
}

fn join_map<T>(xs: &[T], sep: &str, f: impl Fn(&T) -> String) -> String {
    xs.iter().map(f).collect::<Vec<_>>().join(sep)
}

// ---------- Gen ----------

/// The leftmost conjunct of a `while` condition when it reads `i < X` (X a literal or another local): `(i, X)`.
fn exit_bound(cond: &Expr) -> Option<(&str, &Expr)> {
    let mut c = cond;
    while let Expr::Binary(b) = c {
        if b.op != "&&" {
            break;
        }
        c = &b.left;
    }
    let Expr::Binary(b) = c else { return None };
    let Expr::Var(i) = &*b.left else { return None };
    if b.op != "<" {
        return None;
    }
    match &*b.right {
        Expr::IntLit(_) => Some((i.name.as_str(), &b.right)),
        Expr::Var(x) if x.name != i.name => Some((i.name.as_str(), &b.right)),
        _ => None,
    }
}

fn same_bound(a: &Expr, b: &Expr) -> bool {
    match (a, b) {
        (Expr::IntLit(x), Expr::IntLit(y)) => x.value == y.value,
        (Expr::Var(x), Expr::Var(y)) => x.name == y.name,
        _ => false,
    }
}

/// P5: the Rust label prefix of a labeled loop, `'name: `.
fn loop_label(label: &Option<String>) -> String {
    label
        .as_ref()
        .map_or(String::new(), |l| format!("'{}: ", l))
}

/// Assignments `i = X` in tail position of a `while i < X && ...` body: nothing runs between them and the next
/// condition test, whose leftmost conjunct is then false, so the emitted Rust leaves the loop with `break;` right
/// away. Hand Rust writes this early exit as `break` (or `iter().all`); the dead re-test kept LLVM from treating the
/// branch as a loop exit (LB5b: the key_eq plain scan ran 1.5x slower than the hand's).
fn loop_exits(w: &While, out: &mut HashSet<usize>) {
    fn tail(stmts: &[Stmt], i: &str, bound: &Expr, out: &mut HashSet<usize>) {
        match stmts.last() {
            Some(st @ Stmt::Assign(a))
                if a.name == i && !a.deref && same_bound(&a.value, bound) =>
            {
                out.insert(st as *const Stmt as usize);
            }
            Some(Stmt::If(x)) => {
                tail(&x.then, i, bound, out);
                tail(&x.els, i, bound, out);
            }
            _ => {}
        }
    }
    if let Some((i, bound)) = exit_bound(&w.cond) {
        tail(&w.body, i, bound, out);
    }
}

/// Two ordered bounds against finite literals exclude NaN and both infinities.
/// Only look ahead through total comparisons. If a later bound fails, the
/// caller checks the original finite clause first to preserve diagnostic order.
pub(crate) fn float_entry_range(e: &Expr, next: &[Expr]) -> Option<(Option<Expr>, usize)> {
    fn literal(e: &Expr) -> bool {
        match e {
            Expr::Unary(u) if u.op == "-" => literal(&u.operand),
            Expr::IntLit(x) if x.ty.as_deref() == Some("f64") => {
                x.value.parse::<f64>().is_ok_and(f64::is_finite)
            }
            _ => false,
        }
    }
    fn collect<'a>(
        e: &'a Expr,
        bounds: &mut HashMap<&'a str, u8>,
        finite: &mut HashSet<&'a str>,
    ) -> Option<()> {
        match e {
            Expr::Binary(b) if b.op == "&&" => {
                collect(&b.left, bounds, finite)?;
                collect(&b.right, bounds, finite)
            }
            Expr::Call(c) if c.name == "f64_is_finite" => {
                let [Expr::Var(v)] = c.args.as_slice() else {
                    return None;
                };
                finite.insert(&v.name);
                Some(())
            }
            Expr::Binary(b) => {
                let (lo, hi) = match b.op.as_str() {
                    "<" | "<=" => (&*b.left, &*b.right),
                    ">" | ">=" => (&*b.right, &*b.left),
                    _ => return None,
                };
                let (v, side) = match (lo, hi) {
                    (Expr::Var(v), n) if literal(n) => (v, 1),
                    (n, Expr::Var(v)) if literal(n) => (v, 2),
                    _ => return None,
                };
                *bounds.entry(&v.name).or_default() |= side;
                Some(())
            }
            _ => None,
        }
    }
    fn prune(e: &Expr, bounds: &HashMap<&str, u8>) -> Option<Expr> {
        match e {
            Expr::Binary(b) if b.op == "&&" => {
                match (prune(&b.left, bounds), prune(&b.right, bounds)) {
                    (Some(l), Some(r)) => Some(Expr::Binary(Binary {
                        line: b.line,
                        col: b.col,
                        op: b.op.clone(),
                        ty: b.ty.clone(),
                        left: Box::new(l),
                        right: Box::new(r),
                    })),
                    (l, r) => l.or(r),
                }
            }
            Expr::Call(c) if matches!(&c.args[0], Expr::Var(v) if bounds.get(v.name.as_str()) == Some(&3)) => {
                None
            }
            _ => Some(e.clone()),
        }
    }
    if !matches!(e, Expr::Binary(b) if b.op == "&&")
        && !matches!(e, Expr::Call(c) if c.name == "f64_is_finite")
    {
        return None;
    }
    let mut bounds = HashMap::new();
    let mut finite = HashSet::new();
    collect(e, &mut bounds, &mut finite)?;
    if finite.is_empty() {
        return None;
    }
    let mut count = 0;
    if !finite.iter().any(|v| bounds.get(v) == Some(&3)) {
        // Never eagerly evaluate a tail of unrelated comparisons. Each clause
        // must contribute a new side of a range for a tested parameter.
        for r in next {
            let mut more = HashMap::new();
            let mut calls = HashSet::new();
            if collect(r, &mut more, &mut calls).is_none() || !calls.is_empty() {
                break;
            }
            if more.iter().any(|(v, side)| {
                !finite.contains(v) || bounds.get(v).is_some_and(|old| old & side != 0)
            }) {
                break;
            }
            for (v, side) in more {
                *bounds.entry(v).or_default() |= side;
            }
            count += 1;
        }
    }
    if !finite.iter().any(|v| bounds.get(v) == Some(&3)) {
        return None;
    }
    Some((prune(e, &bounds), count))
}

/// R-6t-4c: the checker inserts a cast back to the element type for narrow bindings.
pub(crate) fn stored_index<'a>(src: &'a Expr, target: &str) -> Option<&'a Index> {
    let Expr::Index(ix) = src else { return None };
    (matches!(target, "u8" | "u16") && elem_of(&ix.array) == target).then_some(ix)
}

/// R-6rq-1. Both emitters use the same range proof. Only pure leaves can be
/// evaluated here, never a quantifier binder, conversion, or fallible call.
pub(crate) enum EntryLeaf<'a> {
    Lit(i128),
    Param(&'a str, &'static crate::intwidth::IntWidth),
    Len(&'a str),
}

pub(crate) struct EntryOperand<'a> {
    pub first: EntryLeaf<'a>,
    // (addition, right operand, detect unsigned overflow)
    pub steps: Vec<(bool, EntryLeaf<'a>, bool)>,
}

pub(crate) struct EntryCmp<'a> {
    pub left: EntryOperand<'a>,
    pub right: EntryOperand<'a>,
    pub signed: bool,
    pub on_overflow: Option<bool>,
}

fn entry_literal(e: &Expr) -> Option<i128> {
    match e {
        Expr::IntLit(l) if l.kind != LitKind::Float && l.ty.as_deref() != Some("f64") => {
            l.value.replace('_', "").parse().ok()
        }
        Expr::Unary(u) if u.op == "-" => entry_literal(&u.operand)?.checked_neg(),
        _ => None,
    }
}

/// Compare a directly addressed signed field without constructing wide operands.
/// Only literals that already fit the field have the same mathematical ordering.
pub(crate) fn entry_field_cmp(
    x: &Binary,
) -> Option<(&str, &str, &'static crate::intwidth::IntWidth, i128, bool)> {
    let (field, value, reverse) = match (&*x.left, &*x.right) {
        (Expr::FieldAccess(f), rhs) => (f, entry_literal(rhs)?, false),
        (lhs, Expr::FieldAccess(f)) => (f, entry_literal(lhs)?, true),
        _ => return None,
    };
    let Expr::Var(v) = &*field.base else {
        return None;
    };
    let w = crate::intwidth::of(field.ty.as_deref()?)?;
    (is_user_key(v.ty.as_deref()?) && w.signed && w.contains(value)).then_some((
        &v.name,
        &field.field,
        w,
        value,
        reverse,
    ))
}

#[test]
fn entry_field_cmp_keeps_signed_endpoints_only() {
    for w in crate::intwidth::SCALAR_INTS {
        for n in [w.min - 1, w.min, w.max, w.max + 1] {
            let base = Expr::Var(Var {
                line: 1,
                col: 1,
                name: "r".into(),
                ty: Some("Row".into()),
            });
            let field = Expr::FieldAccess(FieldAccess {
                line: 1,
                col: 1,
                field: "x".into(),
                base: Box::new(base),
                ty: Some(w.name.into()),
            });
            let lit = Expr::IntLit(IntLit {
                line: 1,
                col: 1,
                value: n.to_string(),
                ty: None,
                kind: LitKind::Int,
            });
            let mut cmp = Binary {
                line: 1,
                col: 1,
                op: "<=".into(),
                left: Box::new(field),
                right: Box::new(lit),
                ty: Some("bool".into()),
            };
            for rev in [false, true] {
                let expected = (w.signed && w.contains(n)).then_some((w, n, rev));
                assert_eq!(
                    entry_field_cmp(&cmp).map(|(_, _, ty, v, r)| (*ty, v, r)),
                    expected
                );
                std::mem::swap(&mut cmp.left, &mut cmp.right);
            }
        }
    }
}

pub(crate) fn entry_cmp<'a>(x: &'a Binary, param: impl Fn(&str) -> bool) -> Option<EntryCmp<'a>> {
    fn leaf<'a>(e: &'a Expr, param: &impl Fn(&str) -> bool) -> Option<(EntryLeaf<'a>, i128, i128)> {
        match e {
            Expr::Var(v) if param(&v.name) => {
                let w = crate::intwidth::of(v.ty.as_deref()?)?;
                Some((EntryLeaf::Param(&v.name, w), w.min, w.max))
            }
            Expr::Call(c) if c.name == "len" && c.args.len() == 1 => {
                let Expr::Var(v) = &c.args[0] else {
                    return None;
                };
                let t = v.ty.as_deref()?;
                if !param(&v.name) || !(is_array_name(t) || t == "str") {
                    return None;
                }
                Some((EntryLeaf::Len(&v.name), 0, i64::MAX as i128))
            }
            _ => {
                let n = entry_literal(e)?;
                Some((EntryLeaf::Lit(n), n, n))
            }
        }
    }
    let mut signed = true;
    let mut unsigned = true;
    let mut on_overflow = None;
    let mut operand = |mut e: &'a Expr, left: bool| {
        let mut steps = Vec::new();
        while let Expr::Binary(b) = e {
            if !matches!(b.op.as_str(), "+" | "-") {
                return None;
            }
            steps.push((b.op == "+", &*b.right));
            e = &b.left;
        }
        let (first, mut lo, mut hi) = leaf(e, &param)?;
        let fits = |lo, hi| lo >= i64::MIN as i128 && hi <= i64::MAX as i128;
        let nonnegative = |lo, hi| lo >= 0 && hi <= u64::MAX as i128;
        signed &= fits(lo, hi);
        unsigned &= nonnegative(lo, hi);
        let mut result = EntryOperand {
            first,
            steps: Vec::new(),
        };
        let mut overflow = None;
        for (add, rhs) in steps.into_iter().rev() {
            let (term, a, b) = leaf(rhs, &param)?;
            signed &= fits(a, b);
            unsigned &= nonnegative(a, b);
            (lo, hi) = if add {
                (lo.checked_add(a)?, hi.checked_add(b)?)
            } else {
                (lo.checked_sub(b)?, hi.checked_sub(a)?)
            };
            signed &= fits(lo, hi);
            // A carry (borrow) puts this side above (below) every u64.
            // Only further additions (subtractions) preserve that fact.
            unsigned &= overflow.is_none_or(|prev| prev == add);
            let check = unsigned && !nonnegative(lo, hi);
            if check {
                overflow = Some(add);
            }
            result.steps.push((add, term, check));
        }
        if let Some(add) = overflow {
            unsigned &= on_overflow.is_none();
            let greater = left == add;
            on_overflow = Some(match x.op.as_str() {
                "<" | "<=" => !greater,
                ">" | ">=" => greater,
                "==" => false,
                "!=" => true,
                _ => return None,
            });
        }
        Some(result)
    };
    let mut left = operand(&x.left, true)?;
    let mut right = operand(&x.right, false)?;
    if !signed && !unsigned {
        return None;
    }
    if signed && on_overflow.take().is_some() {
        // A difference of small unsigned values may be negative but still fit i64.
        for (_, _, check) in left.steps.iter_mut().chain(&mut right.steps) {
            *check = false;
        }
    }
    Some(EntryCmp {
        left,
        right,
        signed,
        on_overflow,
    })
}

struct ProductInput<'a> {
    value: &'a Expr,
    ty: &'a str,
    as_str_view: bool,
}

struct Gen<'a> {
    prog: &'a Program,
    // A fixed table may mix large and ordinary size constants.
    wide_tables: HashSet<&'a str>,
    /// L-gaps M (R-6g8-5): names a field move takes from in the function being emitted (`mem::take` needs `mut`)
    field_moved: HashSet<String>,
    storage: crate::storage::StoragePlan,
    /// P3-S1: local arrays that live on the stack
    stack: crate::emit_common::BufferStackPlan,
    function_name: String,
    view_wrappers: bool,
    /// P9a-6 remaining: a value `match` printed through the statement form never consumes its scrutinee (the
    /// rest of the enclosing statement may still read it; a value-match arm cannot move a binder)
    value_view: bool,
    /// LG7-4 (R-6g9-24): the arm values of the value `match` being printed are views (`Some(d) => d, None => &a.title`)
    view_yield: bool,
    /// R-6g8-3 (LG7-12): the expression being printed is a result arm of a static text local's value `if` / `match`
    /// (a literal prints as its `&'static str`); `static_yield` carries it to the arm values of a statement-form match
    static_arm: bool,
    static_yield: bool,
    /// Evaluation width inherited only by the tail values of a statement-form value match.
    wide_yield: Option<&'static str>,
    /// the value `match` being printed is the whole value of a `return` (P9a-6 remaining; its dead local may move)
    value_sole: bool,
    budget: u64,
    verified: bool,
    has_trusted: bool,
    /// LG35: the str_from_utf8 call whose bytes the enclosing `if` checked (utf8_checked)
    utf8_ok: usize,
    /// loop exits: tail assignments `i = X` of a `while i < X ...` body, followed by `break;` (loop_exits)
    exits: HashSet<usize>,
    trust: bool,
    out: Vec<String>,
    cost: bool,
    cost_used: bool,
    has_req: HashSet<String>,
    /// T0 (TIDY_SPEC 4.8 item 4): functions without a requires whose public Rust item takes an array or str; they get a
    /// private body `f__pruv_body` and a public wrapper `f` that only checks the lengths (see Gen::new)
    lg: HashSet<String>,
    /// has_req and lg: the functions whose body is `f__pruv_body`
    body_named: HashSet<String>,
    par_callees: HashSet<String>,
    par_hook: String,
    /// During the requires entry check: user-type parameters already converted -> type
    cp: Option<HashMap<String, String>>,
    /// LMAPI-N2: per `requires` clause of the entry being emitted, true when its typed inputs imply it
    req_skip: Vec<bool>,
    /// Quantifier variables in scope (contract evaluation)
    bound: Vec<String>,
    tmp: u64,
    table: TypeTable,
    params: HashSet<String>,
    /// G5 A2: inout parameters of the function being generated (`&mut [T]` bindings)
    inouts: HashSet<String>,
    resize_params: HashSet<(String, usize)>,
    resizable_inouts: HashSet<String>,
    resize_slots: HashSet<String>,
    /// G5 A2: the inout code paths only run for a program that uses inout (unchecked program: assume it may)
    g5: bool,
    /// G5 A2 (legacy mode): a function with an inout parameter has an always-checked private wrapper, also under
    /// trust_callers, so its contract prelude is needed there too
    inout_req: bool,
    /// Variable type table (parameters and let; copied and restored per block)
    vars: HashMap<String, String>,
    /// G6: the program uses G6 (a foreign declaration, a collection, take or move)
    g6: bool,
    g10: bool,
    /// G10 proc A2: the program uses Process / ProcessArgs / proc_* (the Process runtime is emitted)
    proc: bool,
    /// G10 proc A2: compile-time PRUV_PROC_TEST_HOOK (test-only fault line of the Process runtime)
    proc_hook: String,
    /// G10 net A2: the program uses Socket / Listener / net_* (the Socket / Listener runtime is emitted)
    net: bool,
    /// G10 net A2: compile-time PRUV_NET_TEST_HOOK (test-only fault line of the Socket / Listener runtime)
    net_hook: String,
    ev: bool,
    async_hook: String,
    /// the attribute of every emitted function (ALLOW, or ALLOW_G6 for a G6 program)
    allow: &'static str,
    /// function name -> declaration (first one wins)
    fmap: HashMap<String, &'a Function>,
    /// collection parameters of the current function that are borrowed (not `take`)
    borrowed: HashSet<String>,
    /// boundary helpers and manifest data (only for a G6 program)
    fg: Option<ForeignGen>,
    /// G9 A2: the program carries G9 metadata
    g9: bool,
    /// G9 A2: extended declaration names (Clone, never Copy)
    ext: HashSet<String>,
    /// G9 A2: boxed field labels ("Struct.field" / "Enum::Variant.field")
    boxed: HashSet<String>,
    /// G9 A2: names bound to a Rust reference (extended parameters, match payload views, buffer payload views)
    refs: HashSet<String>,
    /// SD-LANG-16 (R-6g9-21): plain (Copy) struct names bound to `&S` (read `ref S` parameters and locals): a value
    /// use reads `(*name)`, a field read stays `name.f`
    struct_refs: HashSet<String>,
    /// SD-LANG-16 (R-6g4-4a, gap 60): array places an earlier `arr_reserve` of this function reserved
    reserved: HashSet<String>,
    /// LB9 SL (R-6g8-3): `str` literal locals emitted as `&'static str`
    static_strs: HashSet<String>,
    /// R-6g9-19 (STR-LIT-1): the lit_text_fn functions that get a `pruv_lit_NAME` twin (verified only)
    lit_fns: HashSet<String>,
    /// STR-LIT-1: emitting a `pruv_lit_NAME` twin body (its literal returns are `&'static str`)
    lit_twin: bool,
    /// LB9 (R-6g8-4): struct binders of a consuming match in the current arm (`move b.f` is the partial move `b.f`)
    owned_binders: HashSet<String>,
    map_views: HashSet<String>,
    string_error_binders: HashSet<String>,
    /// R-6g9-10 (4.4b-NV): locals bound as `Vec<ref str>`, emitted as the hand `Vec<&str>`
    view_lists: HashSet<String>,
    /// L3-VB: the view lists of `[u8]` views (`Vec<&[u8]>`)
    byte_view_lists: HashSet<String>,
    /// `e?` Ok binder -> `e?` text, for the statement that takes the value (try_match)
    try_values: HashMap<String, String>,
    /// owned extended locals the current return statement may move (return_movable)
    moving: HashSet<String>,
    /// names borrowed as the scrutinee of an enclosing match_ext arm
    pinned: HashSet<String>,
    /// enclosing blocks being emitted: (names declared so far, names named later, loop body)
    frames: Vec<(HashSet<String>, HashSet<String>, bool, bool)>,
    take_arrays: HashSet<String>,
    take_ext: HashSet<String>,
    /// P10 (G-B2-L1): take parameters of the function being generated (owned roots a field moves out of)
    take_params: HashSet<String>,
    /// G9 A2: types whose runtime contract helpers (size / equality) are needed
    need_size: HashSet<String>,
    need_eq: HashSet<String>,
    /// P2: band/bor/bxor used in a runtime contract (filled while contracts are generated)
    need_bits: HashSet<String>,
    /// P2 batch 2: shifts used in code under --no-verify (pruv_shl / pruv_ushr helpers)
    need_shift: HashSet<String>,
    unicode_tables: std::collections::BTreeSet<String>,
    small_int_helpers: std::collections::BTreeSet<(&'static str, &'static str, &'static str)>,
    /// P16: the live `iter_mut` slots: (place key `root.f..`, binder, stored element type, binder type). Inside
    /// the body the rewritten `P[K]` reads `*x` and `P[K] = e` stores `*x = e`.
    mut_slots: Vec<(String, String, String, String)>,
    /// P13a.10: print lowers to println!, which panics when stdout fails (raw_unwind_free).
    printed: bool,
    /// P2 batch 4: load_be used in a runtime contract (pruv_cload_be helper)
    need_load_be: bool,
    need_load_le: bool,
    need_cidx_u8: bool,
    has_cidx_u8: bool,
    /// G9 A2: the diagnostic raised by g9_unsupported (the R error is only a marker)
    diag: Option<PruvError>,
    /// G4 A2 (explicit visibility mode, docs/G4_SPEC.md 4): only host entries are `pub`. Verified: just the entries that have
    /// a requires get a checked wrapper (host boundary; none under trust_callers) and every Pruv call goes to the body. Safe
    /// mode (--no-verify): EVERY function with a requires has a checked wrapper and every Pruv call goes through it; under
    /// trust_callers the entry's pub wrapper skips the checks and an extra private checked wrapper `<entry>__pruv_chk`
    /// serves the Pruv callers.
    explicit: bool,
    /// P09: manifest raw_entries ("crate" / "unsafe"), only in explicit mode
    raw: Option<String>,
    proven_entries: bool,
    proven_items: Vec<ProvenEntry>,
    bound_entries: String,
    slice_reads: HashSet<(String, String)>,
    /// P09: (name, params text, return text, parameter names) of each host entry's public item, in emission order
    raw_items: Vec<(String, String, String, Vec<String>)>,
    /// G4 A2: the host entries (Rust names)
    entries: HashSet<String>,
    /// PERFRM4-E1: (function, parameter) whose `Vec<String>` elements are length-checked where they are read
    /// (vec_get) instead of by a per-call loop in the entry glue (see lazy_elem_params)
    lazy_elems: HashSet<(String, String)>,
    napi_streams: HashMap<String, String>,
    napi_states: HashSet<String>,
    /// GAPFIX-12 item 6a (R-6f-9b): the read parts of record / enum entry parameters (missing = no entry walk)
    touch: HashMap<(String, String), crate::elem_touch::Touch>,
    /// R-6f-9a: lazy pairs whose equality-only reads need no length check.
    eq_elems: HashSet<(String, String)>,
    /// G4 A2: some function needs the runtime contract helpers (explicit mode)
    checks_needed: bool,
    /// G4 A2: function name -> its explicit-mode attributes (empty outside explicit mode)
    fmarks: HashMap<String, &'a FnMark>,
    /// KD-M6-3 (docs/SMALL_RESULT_SPEC.md): small array results on the stack, verified mode only
    small: crate::small::SmallPlan,
    /// the local `o` while a `__pruv_small` variant is emitted
    small_o: Option<String>,
    /// P8b: set by a `while let` loop for its head match: the loop label prefix to print `'l: while let P = e {`.
    while_let: Option<String>,
    /// P8b: the next `While` is a cost-mode `while let` whose iteration charge sits in arm 0
    let_tick: bool,
    /// address of the Call being emitted as a rewritten call site (0 = none) and the name of its binding
    small_call: usize,
    small_buf: String,
    /// buffer element of the `__pruv_small` variant being emitted ("i64" or "u8")
    small_elem: &'static str,
    /// P18d: function name -> (K, o) of the by-value fixed-prefix twins (--proven-entries, see plan_fp)
    fp: HashMap<String, (i64, String)>,
}

impl<'a> Gen<'a> {
    /// The Rust arguments of a call of `n` (a user function, a P13 closure call or a builtin taking the
    /// ordinary argument forms), one string per argument (GAPFIX-32: shared with the capturing comparator sort).
    fn user_call_args(
        &mut self,
        n: &str,
        a: &[Expr],
        callee: Option<&'a Function>,
    ) -> R<Vec<String>> {
        let mut args: Vec<String> = Vec::new();
        for (i, xa) in a.iter().enumerate() {
            let is_move = matches!(xa, Expr::Move(_));
            let coll = expr_ty(xa)
                .as_deref()
                .map_or(false, key_is_collection_owner);
            if let Expr::InoutArg(ia) = xa {
                // Mutable borrow / reborrow in source order.
                let (root, path) = field_place(&ia.expr);
                let Expr::Var(v) = root else {
                    return Err(format!(
                        "codegen: inout operand is not a place: {:?}",
                        ia.expr
                    ));
                };
                let ty = v.ty.as_deref().unwrap_or("");
                args.push(if !path.is_empty() {
                    format!("&mut {}.{}", v.name, path.join("."))
                } else if is_array_name(ty) {
                    self.array_mut_arg(&v.name, self.resize_params.contains(&(n.to_string(), i)))
                } else if !self.cost && self.inouts.contains(&v.name) {
                    v.name.clone()
                } else {
                    self.mut_ref(&v.name)
                });
            } else if self.fmap.get(n).is_some_and(|f| {
                f.foreign.is_none()
                    && f.params
                        .get(i)
                        .is_some_and(|p| crate::borrowed::static_str_argument(xa, p))
            }) {
                let Expr::StrLit(lit) = xa else {
                    unreachable!()
                };
                args.push(lit_str(&lit.value));
            } else if is_move && expr_ty(xa).as_deref().is_some_and(is_array_name) {
                args.push(self.e(xa)?);
            } else if callee.is_some_and(|c| c.params.get(i).is_some_and(|p| p.ty == "str"))
                && matches!(expr_ty(xa).as_deref(), Some("string" | "boxed_str"))
            {
                args.push(self.borrowed_map_key(xa)?);
            } else if self
                .fmap
                .get(n)
                .and_then(|c| c.params.get(i))
                .is_some_and(|p| {
                    expr_ty(xa)
                        .as_deref()
                        .is_some_and(|ty| crate::gtype::key_is_fixed_borrow(ty, &p.ty))
                })
            {
                // P7-1 B: a [T; N] borrowed as a read-only [T] for the call
                args.push(format!("&({})[..]", self.e(xa)?));
            } else if callee.and_then(|c| c.params.get(i)).is_some_and(|p| {
                expr_ty(xa)
                    .as_deref()
                    .is_some_and(|ty| key_is_vec_slice_arg(ty, &p.ty))
            }) {
                args.push(format!("{}.as_slice()", self.e(xa)?));
            } else if matches!(xa, Expr::Call(x) if x.name == "subview")
                && callee.is_some_and(|f| f.params.get(i).is_some_and(|p| p.nominal_slice))
            {
                args.push(self.e(xa)?);
            } else if self.g6 && (is_move || coll) {
                let take =
                    is_move || callee.map_or(false, |c| c.params.get(i).map_or(false, |p| p.take));
                if take {
                    args.push(self.e(xa)?);
                } else {
                    args.push(self.cref(xa)?);
                }
            } else if callee.is_some_and(|f| f.params.get(i).is_some_and(|p| p.take)) {
                args.push(self.own_e(xa)?);
            } else if self
                .fmap
                .get(n)
                .is_some_and(|f| f.params.get(i).is_some_and(|p| p.by_ref))
            {
                args.push(self.view(xa)?); // SD-LANG-16 (R-6g9-21): a `ref S` parameter borrows the argument
            } else if !self.ext.is_empty() && self.is_ext(expr_ty(xa).as_deref()) {
                args.push(self.view(xa)?); // G9: an extended argument is a read view; a fresh temporary lives through the call
            } else if expr_ty(xa)
                .as_deref()
                .map_or(false, |t| is_array_name(t) || t == "str")
            {
                args.push(self.arr_ref(xa)?);
            } else if let Expr::IntLit(lit) = xa {
                if self.fmap.get(n).copied().is_some_and(has_struct_inout)
                    && !lit.value.starts_with('-')
                    && lit.kind == crate::ast::LitKind::Int
                {
                    args.push(lit.value.clone());
                } else {
                    args.push(self.e(xa)?);
                }
            } else {
                args.push(self.e(xa)?);
            }
        }
        Ok(args)
    }

    fn new(
        prog: &'a Program,
        verified: bool,
        trust_callers: bool,
        budget: u64,
        foreign_checks: &str,
    ) -> Gen<'a> {
        fn collect_par(stmts: &[Stmt], names: &mut HashSet<String>) {
            for stmt in stmts {
                match stmt {
                    Stmt::Par(p) => {
                        for call in &p.calls {
                            if let Expr::Call(c) = call {
                                names.insert(c.name.clone());
                            }
                        }
                    }
                    Stmt::If(x) => {
                        collect_par(&x.then, names);
                        collect_par(&x.els, names);
                    }
                    Stmt::While(x) => collect_par(&x.body, names),
                    Stmt::ForMap(x) => collect_par(&x.body, names),
                    Stmt::Match(x) => {
                        for arm in &x.arms {
                            collect_par(&arm.body, names);
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut par_callees = HashSet::new();
        for f in &prog.functions {
            collect_par(&f.body, &mut par_callees);
        }
        let g6 = crate::foreign::first_g6_use(prog).is_some();
        let mut has_trusted = false;
        let mut fmap: HashMap<String, &'a Function> = HashMap::new();
        for f in &prog.functions {
            fmap.entry(f.name.clone()).or_insert(f);
            has_trusted = has_trusted || f.trusted();
        }
        let explicit = prog.explicit.is_some();
        let mut fmarks: HashMap<String, &'a FnMark> = HashMap::new();
        if let Some(x) = &prog.explicit {
            for (f, m) in prog.functions.iter().zip(x.fns.iter()) {
                fmarks.entry(f.name.clone()).or_insert(m);
            }
        }
        let is_host = |f: &Function| fmarks.get(&f.name).map_or(false, |m| m.host_entry);
        let entries: HashSet<String> = prog
            .functions
            .iter()
            .filter(|f| is_host(*f))
            .map(|f| f.name.clone())
            .collect();
        let checks_needed = explicit
            && prog.functions.iter().any(|f| {
                !f.requires.is_empty()
                    && f.foreign.is_none()
                    && (!verified || f.borrow_from.is_some() || (is_host(f) && !trust_callers))
            });
        let storage = crate::storage::plan_storage(prog, verified);
        let stack = crate::emit_common::BufferStackPlan::new(prog, &storage, verified);
        let resize_params = crate::check::resize_params(prog);
        let small = if verified && !trust_callers {
            crate::small::plan_small(prog, &fmap, &storage, &stack.base, &resize_params)
        } else {
            Default::default()
        };
        let mut g = Gen {
            storage,
            stack,
            small,
            small_o: None,
            while_let: None,
            let_tick: false,
            small_call: 0,
            small_buf: String::new(),
            small_elem: "i64",
            fp: HashMap::new(),
            function_name: String::new(),
            view_wrappers: false,
            value_view: false,
            view_yield: false,
            static_arm: false,
            static_yield: false,
            wide_yield: None,
            wide_tables: HashSet::new(),
            value_sole: false,
            prog,
            explicit,
            raw: if explicit {
                prog.raw_entries.clone()
            } else {
                None
            },
            proven_entries: false,
            proven_items: Vec::new(),
            bound_entries: String::new(),
            slice_reads: HashSet::new(),
            raw_items: Vec::new(),
            entries,
            checks_needed,
            fmarks,
            budget,
            verified,
            has_trusted,
            utf8_ok: 0,
            exits: HashSet::new(),
            trust: trust_callers,
            out: Vec::new(),
            cost: false,
            cost_used: !verified && prog.functions.iter().any(|f| f.cost.is_some()),
            par_callees,
            par_hook: std::env::var("PRUV_G7_TEST_HOOK").unwrap_or_default(),
            has_req: prog
                .functions
                .iter()
                .filter(|f| !f.requires.is_empty() && f.foreign.is_none())
                .map(|f| f.name.clone())
                .collect(),
            cp: None,
            req_skip: Vec::new(),
            bound: Vec::new(),
            tmp: 0,
            table: make_type_table(prog),
            params: HashSet::new(),
            inouts: HashSet::new(),
            field_moved: HashSet::new(),
            resize_params,
            resizable_inouts: HashSet::new(),
            resize_slots: HashSet::new(),
            g5: prog.uses_inout != Some(false),
            inout_req: prog.uses_inout != Some(false)
                && !explicit
                && prog.functions.iter().any(|f| {
                    !f.requires.is_empty()
                        && f.foreign.is_none()
                        && f.params.iter().any(|p| p.mode_pos.is_some())
                }),
            vars: HashMap::new(),
            g6,
            g10: crate::foreign::uses_files(prog),
            proc: crate::foreign::first_proc_use(prog).is_some(),
            proc_hook: std::env::var("PRUV_PROC_TEST_HOOK").unwrap_or_default(),
            net: crate::foreign::first_net_use(prog).is_some(),
            net_hook: std::env::var("PRUV_NET_TEST_HOOK").unwrap_or_default(),
            ev: crate::foreign::first_async_use(prog).is_some(),
            async_hook: std::env::var("PRUV_ASYNC_TEST_HOOK").unwrap_or_default(),
            allow: if g6 { ALLOW_G6 } else { ALLOW },
            fmap,
            borrowed: HashSet::new(),
            fg: if g6 {
                let mut fg = ForeignGen::new(foreign_checks, budget);
                fg.borrowing = prog
                    .types
                    .iter()
                    .filter(|d| crate::borrowed::borrowing_struct(d))
                    .map(|d| match d {
                        TypeDecl::Struct(s) => s.name.clone(),
                        TypeDecl::Enum(e) => e.name.clone(),
                    })
                    .collect();
                Some(fg)
            } else {
                None
            },
            g9: prog.g9.is_some(),
            ext: prog
                .g9
                .as_ref()
                .map(|m| m.extended.iter().cloned().collect())
                .unwrap_or_default(),
            boxed: prog
                .g9
                .as_ref()
                .map(|m| m.boxed.iter().cloned().collect())
                .unwrap_or_default(),
            refs: HashSet::new(),
            struct_refs: HashSet::new(),
            reserved: HashSet::new(),
            static_strs: HashSet::new(),
            lit_fns: if verified {
                prog.functions
                    .iter()
                    .filter(|f| lit_text_fn(f))
                    .map(|f| f.name.clone())
                    .collect()
            } else {
                HashSet::new()
            },
            lit_twin: false,
            owned_binders: HashSet::new(),
            map_views: HashSet::new(),
            string_error_binders: HashSet::new(),
            view_lists: HashSet::new(),
            byte_view_lists: HashSet::new(),
            try_values: HashMap::new(),
            moving: HashSet::new(),
            pinned: HashSet::new(),
            frames: Vec::new(),
            take_arrays: HashSet::new(),
            take_ext: HashSet::new(),
            take_params: HashSet::new(),
            need_size: HashSet::new(),
            need_eq: HashSet::new(),
            need_bits: HashSet::new(),
            need_shift: HashSet::new(),
            unicode_tables: Default::default(),
            small_int_helpers: Default::default(),
            mut_slots: Vec::new(),
            printed: false,
            need_load_be: false,
            need_load_le: false,
            need_cidx_u8: false,
            has_cidx_u8: false,
            diag: None,
            lg: HashSet::new(),
            lazy_elems: HashSet::new(),
            napi_streams: HashMap::new(),
            napi_states: HashSet::new(),
            touch: HashMap::new(),
            eq_elems: HashSet::new(),
            body_named: HashSet::new(),
        };
        if verified
            || prog
                .functions
                .iter()
                .any(|f| f.params.iter().any(|p| p.ty == "vec<option<string>>"))
        {
            (g.lazy_elems, g.eq_elems) = lazy_elem_params(prog, &g.entries, verified);
        }
        if verified {
            // LG7-8 (R-6f-12b): a read `Vec<Vec<String>>` entry parameter whose cells are read only through row
            // locals: those reads check the 2^40 bound and the entry walks only the outer and row lengths
            for f in prog
                .functions
                .iter()
                .filter(|f| g.entries.contains(&f.name))
            {
                for p in f
                    .params
                    .iter()
                    .filter(|p| crate::llvmgen::host_nested_vec_param(p) == Some("string"))
                {
                    if let Some(rows) = crate::llvmgen::nested_cell_reads(f, &p.name) {
                        g.lazy_elems.insert((f.name.clone(), p.name.clone()));
                        g.lazy_elems
                            .extend(rows.into_iter().map(|r| (f.name.clone(), r)));
                    }
                }
            }
            let rec = |ty: &str| g.is_recursive(ty);
            // PERF-14 S2: EqOnly fields and `take` entry parameters only under the R-6d-2 condition, and not for
            // trust_callers or raw_entries (review B8: those keep the whole walk)
            let ext = g.unchecked_collections() && !trust_callers && prog.raw_entries.is_none();
            let touch = crate::elem_touch::entry_touch(prog, &g.entries, &g.table, &rec, ext);
            g.touch = touch;
        }
        // T0 (TIDY_SPEC 4.8 item 4): `lg` = functions without a requires whose public Rust item takes an array or str
        // (legacy: every non-private function; explicit mode: host entries). Like a function with a requires, such a
        // function has a private body f__pruv_body and a public wrapper f that checks every array / str length against
        // 2^40 (SPEC section 7 item 6) and is not waived by trust_callers; verified Pruv callers call the body, so the
        // check runs once at the host boundary and never on an internal call (TIDY_SPEC 4.3).
        let lg: HashSet<String> = prog
            .functions
            .iter()
            .filter(|f| {
                f.foreign.is_none()
                    && f.requires.is_empty()
                    && (g.raw.as_deref() != Some("crate")
                        && !len_params(f, g.entries.contains(&f.name)).is_empty()
                        || g.entries.contains(&f.name) && !owned_len_guards(f, &g).is_empty())
                    && (if g.explicit {
                        g.entries.contains(&f.name)
                    } else {
                        !g.legacy_private(f)
                    })
            })
            .map(|f| f.name.clone())
            .collect();
        g.body_named = g.has_req.union(&lg).cloned().collect();
        if verified && !explicit {
            for f in &prog.functions {
                if has_struct_inout(f)
                    && !f
                        .params
                        .iter()
                        .any(|p| p.mode_pos.is_some() && GType::from_key(&p.ty).is_array())
                {
                    g.body_named.remove(&f.name);
                }
            }
        }
        g.lg = lg;
        g
    }

    /// P18d: plan the by-value `__pruv_fp` twins; runs after proven_entries is set. The adapter copies the prefix back
    /// only when the core returns, so a panic after a write would lose that write: plan only in a verified build (no
    /// overflow or index panic) without G10 runtime or par groups, and never for a function that can reach a foreign
    /// function, a G6 catalog operation or print (fixed_prefix::may_unwind). Same rule as the Python generator's plan_fp.
    fn plan_fp(&mut self) {
        let prog = self.prog;
        if !(self.verified
            && !self.g10
            && !self.proc
            && !self.net
            && !self.ev
            && self.par_callees.is_empty())
        {
            return;
        }
        let plan = {
            let mut cands: Vec<&Function> = Vec::new();
            for f in &prog.functions {
                if !self.g5
                    || !f.tparams.is_empty()
                    || f.foreign.is_some()
                    || self.entries.contains(&f.name)
                    || self.body_named.contains(&f.name)
                    || self.small.fns.contains_key(&f.name)
                    || f.params.is_empty()
                    || !self
                        .fmap
                        .get(&f.name)
                        .map_or(false, |g| std::ptr::eq(*g, f))
                    || (!self.verified && f.cost.is_some())
                {
                    continue;
                }
                if let Some(p) = f.params.last() {
                    if p.mode_pos.is_some()
                        && p.ty == "array"
                        && format!("&mut {}", &rty(&p.ty, true)[1..]) == "&mut [i64]"
                    {
                        cands.push(f);
                    }
                }
            }
            let unwind = crate::fixed_prefix::may_unwind(prog, &self.fmap);
            crate::fixed_prefix::plan_fp(&cands, &self.fmap, &unwind)
        };
        self.fp = plan;
    }

    /// P18d: the adapter `f` (pinned always) and the by-value twin `f__pruv_fp`; the body follows as `f__pruv_fpb`
    fn fp_items(
        &mut self,
        f: &Function,
        ps: &str,
        ret: &str,
        param_types: &[String],
        k: i64,
        o: &str,
    ) {
        let n = f.params.len() - 1;
        let others: Vec<String> = f.params[..n]
            .iter()
            .zip(&param_types[..n])
            .map(|(p, ty)| format!("{}: {}", p.name, ty))
            .collect();
        let args: Vec<String> = f.params[..n].iter().map(|p| p.name.clone()).collect();
        let rt = if f.ret == "unit" {
            "()".to_string()
        } else {
            ret[4..].to_string()
        };
        let allow = self.allow;
        // one word: (RT, i64) is a scalar pair, returned in registers; (RT, [i64; 1]) is returned through memory
        let one = k == 1;
        let mut adapter_args = args.clone();
        adapter_args.push(if one { "pruv_fa[0]" } else { "pruv_fa" }.to_string());
        adapter_args.push("pruv_fn".to_string());
        let mut fp_params = others;
        fp_params.push(if one {
            "pruv_f0: i64".to_string()
        } else {
            format!("mut pruv_fa: [i64; {}]", k)
        });
        fp_params.push("pruv_fn: usize".to_string());
        let mut fpb_args = args;
        fpb_args.push("&mut pruv_fa[..pruv_fn]".to_string());
        self.emit(0, allow);
        self.emit(0, PIN_ALWAYS);
        self.emit(0, &format!("fn {}({}){} {{", f.name, ps, ret));
        self.emit(
            1,
            &format!("let pruv_fn: usize = if {o}.len() < {k} {{ {o}.len() }} else {{ {k} }};"),
        );
        self.emit(1, &format!("let mut pruv_fa = [0i64; {k}];"));
        self.emit(
            1,
            &format!("pruv_fa[..pruv_fn].copy_from_slice(&{o}[..pruv_fn]);"),
        );
        if one {
            self.emit(
                1,
                &format!(
                    "let (pruv_fr, pruv_f0) = {}__pruv_fp({});",
                    f.name,
                    adapter_args.join(", ")
                ),
            );
            self.emit(1, "pruv_fa[0] = pruv_f0;");
        } else {
            self.emit(
                1,
                &format!(
                    "let (pruv_fr, pruv_fa) = {}__pruv_fp({});",
                    f.name,
                    adapter_args.join(", ")
                ),
            );
        }
        self.emit(
            1,
            &format!("{o}[..pruv_fn].copy_from_slice(&pruv_fa[..pruv_fn]);"),
        );
        self.emit(1, "pruv_fr");
        self.emit(0, "}");
        self.emit(0, "");
        self.emit(0, allow);
        self.emit_inline(f);
        if one {
            self.emit(
                0,
                &format!(
                    "fn {}__pruv_fp({}) -> ({}, i64) {{",
                    f.name,
                    fp_params.join(", "),
                    rt
                ),
            );
            self.emit(1, "let mut pruv_fa = [pruv_f0];");
        } else {
            self.emit(
                0,
                &format!(
                    "fn {}__pruv_fp({}) -> ({}, [i64; {}]) {{",
                    f.name,
                    fp_params.join(", "),
                    rt,
                    k
                ),
            );
        }
        self.emit(
            1,
            &format!(
                "let pruv_fr = {}__pruv_fpb({});",
                f.name,
                fpb_args.join(", ")
            ),
        );
        self.emit(
            1,
            if one {
                "(pruv_fr, pruv_fa[0])"
            } else {
                "(pruv_fr, pruv_fa)"
            },
        );
        self.emit(0, "}");
        self.emit(0, "");
    }

    /// R-6z1-6: `t` holds an f64 somewhere (directly, in a type argument, or in a user type's fields); a NaN breaks
    /// `==`, so the foreign-check copy comparisons of such payloads check presence only.
    fn holds_f64_payload(&self, t: &GType, seen: &mut Vec<String>) -> bool {
        if crate::check::is_f64(t) || t.args.iter().any(|a| self.holds_f64_payload(a, seen)) {
            return true;
        }
        if t.owner.is_some() || seen.contains(&t.name) {
            return false;
        }
        seen.push(t.name.clone());
        self.prog.types.iter().any(|d| {
            let name = match d {
                TypeDecl::Struct(s) => &s.name,
                TypeDecl::Enum(e) => &e.name,
            };
            name == &t.name
                && d.all_fields()
                    .iter()
                    .any(|f| self.holds_f64_payload(&GType::from_key(&f.ty), seen))
        })
    }

    /// G9: some struct field / enum payload has the internal type `name` (array_u8, array_bool, str)
    fn field_uses(&self, name: &str) -> bool {
        self.prog
            .types
            .iter()
            .any(|d| d.all_fields().iter().any(|f| f.ty == name))
    }

    /// t is an extended user type (G9): recursive, or holding a buffer or an extended type
    fn is_recursive(&self, ty: &str) -> bool {
        self.prog.g9.as_ref().is_some_and(|g9| {
            g9.type_sccs
                .iter()
                .any(|scc| scc.iter().any(|name| name == ty))
        })
    }

    /// an extended declaration name (not an Option over one)
    fn is_ext_decl(&self, t: Option<&str>) -> bool {
        !self.ext.is_empty() && t.map_or(false, |t| !is_g3_key(t) && self.ext.contains(t))
    }

    /// SD-LANG-16 (R-6g9-21): a plain (Copy) user struct, the type a `ref S` local or parameter binds as `&S`
    fn plain_record(&self, t: &str) -> bool {
        !self.is_ext(Some(t))
            && self.table.is_struct(t)
            && !self
                .table
                .decl(t)
                .is_some_and(crate::borrowed::borrowing_decl)
    }

    fn is_ext(&self, t: Option<&str>) -> bool {
        !self.ext.is_empty() && t.map_or(false, |t| !is_g3_key(t) && self.ext.contains(t)
            // R-6e-31g: an Option over an extended struct is copied (cloned) and borrowed like the struct
            || key_name(t) == "option" && GType::try_from_key(t).is_ok_and(|g| g.owner.is_none() && g.args.len() == 1
                && g.args[0].args.is_empty() && g.args[0].owner.is_none() && self.ext.contains(&g.args[0].to_key())))
    }

    /// rty, except that an extended parameter is a shared reference `&Name` (read view)
    fn rt(&self, t: &str, param: bool) -> String {
        if param && matches!(self.table.decl(t), Some(TypeDecl::Enum(e)) if e.borrowing) {
            return format!("&{}<'_>", t);
        }
        if param && self.is_ext(Some(t)) {
            return format!("&{}", rty(t, false)); // P6: a tuple name spells as the native tuple
        }
        rty(t, param)
    }

    fn layout(&self, e: &Expr) -> &'static str {
        let width = self.storage.layout_of(e);
        if width == "i64" && !self.storage.contains_node(e) {
            if let Expr::Var(v) = e {
                return self.storage.parameter(&self.function_name, &v.name);
            }
        }
        width
    }
    fn rt_width(&self, t: &str, param: bool, width: &str) -> String {
        if t == "array" && width != "i64" {
            return if param {
                format!("&[{}]", width)
            } else {
                format!("::std::vec::Vec<{}>", width)
            };
        }
        self.rt(t, param)
    }

    /// G9: the diagnostic of a runtime requires the Rust backend cannot lower; the returned String is only a marker
    fn g9_unsupported(&mut self, e: &Expr, what: &str) -> String {
        self.diag = Some(PruvError::new(
            "codegen",
            crate::diagnostic::plain_line(e.line()), // Python raises this without `file`
            e.col(),
            "unsupported_type",
            format!("{} is not supported in a runtime requires by the Rust backend yet", what),
            "compare tags with is_variant and fields with variant_field, or move the check into the body",
        ));
        "G9 unsupported runtime requires".to_string()
    }

    /// the LAST field of the assignment path root.f1.f2... is a Box edge (follows the declared field types)
    /// LG4: the declared type key of the field reached by `fields` from the struct local `root` (None if unknown).
    fn field_path_ty(&self, root: &str, fields: &[String]) -> Option<String> {
        let mut cur: Option<String> = self.vars.get(root).cloned();
        for fname in fields {
            let c = match &cur {
                Some(c) if !is_g3_key(c) => c.clone(),
                _ => return None,
            };
            let TypeDecl::Struct(sd) = self.table.decl(&c)? else {
                return None;
            };
            cur = sd
                .fields
                .iter()
                .find(|fd| fd.name == *fname)
                .map(|fd| fd.ty.clone());
        }
        cur
    }

    fn path_boxed(&self, root: &str, fields: &[String]) -> bool {
        let mut cur: Option<String> = self.vars.get(root).cloned();
        let mut boxed = false;
        for fname in fields {
            let c = match &cur {
                Some(c) if !is_g3_key(c) => c.clone(),
                _ => return false,
            };
            let decl = match self.table.decl(&c) {
                Some(d) => d,
                None => return false,
            };
            let sd = match decl {
                TypeDecl::Struct(s) => s,
                TypeDecl::Enum(_) => return false,
            };
            boxed = self.boxed.contains(&format!("{}.{}", c, fname));
            let mut nxt: Option<String> = None;
            for fd in &sd.fields {
                if fd.name == *fname {
                    nxt = Some(fd.ty.clone());
                }
            }
            cur = nxt;
        }
        boxed
    }

    /// the field `field` of the struct type base_ty is a Box edge
    fn field_boxed(&self, base_ty: &Option<String>, field: &str) -> bool {
        !self.boxed.is_empty()
            && base_ty.as_deref().map_or(false, |t| {
                self.boxed.contains(&format!("{}.{}", key_name(t), field))
            })
    }

    fn fg_mut(&mut self) -> R<&mut ForeignGen> {
        self.fg
            .as_mut()
            .ok_or_else(|| "codegen: foreign helper requested outside a G6 program".to_string())
    }

    /// G3 specializations, G6 collection-bearing functions and (G9) functions with an extended type in their signature
    /// are private Rust items in legacy mode (including their checked entry wrappers).
    fn legacy_private(&self, f: &Function) -> bool {
        is_spec_fn(&f.name)
            || crate::emit_common::has_u16_buffer_sig(f)
            || crate::emit_common::has_narrow_scalar_sig(f, &self.table)
            || f.params.iter().any(|p| {
                key_is_collection_owner(&p.ty) || crate::borrowed::is_option_str_view(&p.ty)
            })
            || key_is_collection_owner(&f.ret)
            || f.params.iter().any(|p| self.is_ext(Some(&p.ty)))
            || self.is_ext(Some(&f.ret))
            || (self.g5 && f.params.iter().any(|p| p.mode_pos.is_some())) // G5: no public API for a mutable borrow
    }

    fn emit_inline(&mut self, f: &Function) {
        match f.attribute {
            Some(FnAttribute::Cold) => {
                self.emit(0, "#[cold]");
                self.emit(0, "#[inline(never)]");
            }
            Some(FnAttribute::Inline) => self.emit(0, PIN_INLINE),
            Some(FnAttribute::InlineAlways) => self.emit(0, PIN_ALWAYS),
            None => self.emit(0, "#[inline]"),
        }
    }

    fn emit(&mut self, ind: usize, line: &str) {
        self.out.push(format!("{}{}", "    ".repeat(ind), line));
    }

    fn prelude(&mut self, defer_proc: bool) -> R<()> {
        if self.g10 {
            self.out.push(FILE_PRELUDE.to_string());
        }
        if !defer_proc && (self.proc || self.ev) {
            self.out.push(if self.ev {
                async_proc_prelude(&self.proc_hook, &self.async_hook)
            } else {
                proc_prelude(&self.proc_hook)
            });
        }
        if self.net || self.ev {
            self.out.push(net_prelude(&self.net_hook));
        }
        if self.ev {
            self.out.push(async_prelude(&self.async_hook));
        }
        let types = emit_public_types_with(self.prog, &self.table);
        if !types.is_empty() {
            self.out.push(types);
        }
        let mut u8_used = uses_array_type(self.prog, "array_u8") || self.g10;
        let mut bool_used = uses_array_type(self.prog, "array_bool"); // G2 A5
        let mut str_used = uses_str(self.prog, !self.verified); // G2 B2; S5: an erased cost bound emits nothing
        if self.g9 {
            // G9: the G2 helpers are emitted by usage; uses_array_type / uses_str look at parameters, results and lets only
            u8_used = u8_used || self.field_uses("array_u8");
            bool_used = bool_used || self.field_uses("array_bool");
            str_used = str_used
                || self.field_uses("str")
                || self.field_uses("string")
                || self.field_uses("boxed_str");
        }
        if self.g6 && !str_used {
            // G6: a String parameter can be indexed in a runtime requires (pruv_cidx_str)
            str_used =
                uses_array_type(self.prog, "string") || uses_array_type(self.prog, "boxed_str");
        }
        if !str_used {
            // R-6f-15: a `Some(r)` arm over an `Option<String>` parameter binds a str (indexed with pruv_get_str);
            // uses_str sees parameter, result and let types only
            str_used = self.prog.functions.iter().any(|f| {
                f.params
                    .iter()
                    .any(|p| GType::from_key(&p.ty).to_key() == "option<string>")
            });
        }
        if str_used {
            self.out.push(STR_PRELUDE.to_string());
        }
        if !self.verified {
            self.out.push(SAFE_PRELUDE.to_string());
            // A match binder or Some(alloc(...)) can be the only byte array.
            if u8_used
                || self
                    .prog
                    .functions
                    .iter()
                    .any(|f| f.ret == "option<array_u8>")
            {
                self.out.push(SAFE_PRELUDE_U8.to_string());
            }
            if uses_array_type(self.prog, "array_u16") || self.field_uses("array_u16") {
                self.out.push(SAFE_PRELUDE_U16.to_string());
            }
            if bool_used {
                self.out.push(SAFE_PRELUDE_BOOL.to_string());
            }
            if str_used {
                self.out.push(SAFE_PRELUDE_STR.to_string());
            }
        }
        let checks = if self.explicit {
            self.checks_needed
        } else {
            !self.has_req.is_empty()
                && (!self.trust
                    || self.inout_req
                    || (!self.par_callees.is_empty() && !self.verified))
        };
        if checks || self.g6 || self.cost_used {
            if self.g6 {
                self.out.push(contract_prelude_g6());
            } else {
                self.out.push(CONTRACT_PRELUDE.to_string());
            }
            if u8_used {
                self.out.push(CONTRACT_PRELUDE_U8.to_string());
                self.has_cidx_u8 = true;
            }
            if bool_used {
                self.out.push(CONTRACT_PRELUDE_BOOL.to_string());
            }
            if str_used {
                self.out.push(CONTRACT_PRELUDE_STR.to_string());
            }
            let ctypes = self.contract_types()?;
            if !ctypes.is_empty() {
                self.out.push(ctypes);
            }
            if self.g6 {
                self.out.push(G6_PRELUDE.to_string());
            }
        }
        Ok(())
    }

    /// The pruv_contract__Name mirror type and the pruv_to_c__Name converter (for requires evaluation only)
    fn contract_types(&self) -> R<String> {
        let attrs = "#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables)]";
        let mut out: Vec<String> = Vec::new();
        let fp = crate::emit_common::f64_types(self.table.ordered());
        for d in self.table.ordered() {
            if self.ext.contains(d.name()) {
                continue; // G9: extended values have no i128 mirror; contracts read them through references (cx)
            }
            if let TypeDecl::Struct(s) = d {
                if crate::gtype::is_tuple_name(&s.name) {
                    // P6: the mirror of a tuple is the tuple of the component mirrors
                    out.push(attrs.to_string());
                    out.push(tuple_contract_converter(s)?);
                    continue;
                }
            }
            let cn = format!("pruv_contract__{}", d.name());
            out.push(attrs.to_string());
            // P18a-2 (RUST_PARITY §16.3): a mirror holding an f64 has no Eq
            out.push(
                if fp.contains(d.name()) {
                    "#[derive(Clone, Copy, PartialEq)]"
                } else {
                    "#[derive(Clone, Copy, PartialEq, Eq)]"
                }
                .to_string(),
            );
            match d {
                TypeDecl::Struct(s) => {
                    let mut fs: Vec<String> = Vec::new();
                    for f in &s.fields {
                        fs.push(format!("{}: {}", f.name, try_cty(&f.ty)?));
                    }
                    out.push(format!("struct {} {{ {} }}", cn, fs.join(", ")));
                    out.push(attrs.to_string());
                    out.push("#[inline]".to_string());
                    let mut inits: Vec<String> = Vec::new();
                    for f in &s.fields {
                        inits.push(format!(
                            "{}: {}",
                            f.name,
                            try_conv(&f.ty, &format!("v.{}", f.name))?
                        ));
                    }
                    out.push(format!(
                        "fn pruv_to_c__{}(v: {}) -> {} {{ {} {{ {} }} }}",
                        s.name,
                        s.name,
                        cn,
                        cn,
                        inits.join(", ")
                    ));
                }
                TypeDecl::Enum(en) => {
                    let mut vs: Vec<String> = Vec::new();
                    let mut arms: Vec<String> = Vec::new();
                    for v in &en.variants {
                        if !v.fields.is_empty() {
                            let mut tys: Vec<String> = Vec::new();
                            for f in &v.fields {
                                tys.push(try_cty(&f.ty)?);
                            }
                            vs.push(format!("{}({})", v.name, tys.join(", ")));
                            let names: Vec<String> = (0..v.fields.len())
                                .map(|i| format!("pruv_a{}", i))
                                .collect();
                            let mut cargs: Vec<String> = Vec::new();
                            for (f, n) in v.fields.iter().zip(names.iter()) {
                                cargs.push(try_conv(&f.ty, n)?);
                            }
                            arms.push(format!(
                                "{}::{}({}) => {}::{}({}),",
                                en.name,
                                v.name,
                                names.join(", "),
                                cn,
                                v.name,
                                cargs.join(", ")
                            ));
                        } else {
                            vs.push(v.name.clone());
                            arms.push(format!("{}::{} => {}::{},", en.name, v.name, cn, v.name));
                        }
                    }
                    out.push(format!("enum {} {{ {} }}", cn, vs.join(", ")));
                    out.push(attrs.to_string());
                    out.push("#[inline]".to_string());
                    out.push(format!(
                        "fn pruv_to_c__{}(v: {}) -> {} {{ match v {{ {} }} }}",
                        en.name,
                        en.name,
                        cn,
                        arms.join(" ")
                    ));
                }
            }
        }
        let mut s = out.join("\n");
        if !out.is_empty() {
            s.push('\n');
        }
        Ok(s)
    }

    fn func(&mut self, f: &Function) -> R<()> {
        self.function_name = f.name.clone();
        self.view_lists.clear();
        self.byte_view_lists.clear();
        self.view_wrappers = crate::borrowed::uses_view_wrappers(f);
        // G4b-2: the package of the function being emitted (identity `@NAME::...` = package NAME, else the program package)
        if let Some(fg) = self.fg.as_mut() {
            fg.cur_pkg = self
                .fmarks
                .get(&f.name)
                .and_then(|m| m.disp.strip_prefix('@'))
                .and_then(|r| r.split_once("::"))
                .map(|(n, _)| n.to_string());
        }
        if f.foreign.is_some() {
            return Ok(()); // G6: a trusted rust fn has no body; its boundary helper is emitted on first use
        }
        self.params = f.params.iter().map(|p| p.name.clone()).collect();
        self.take_arrays = f
            .params
            .iter()
            .filter(|p| p.take && is_array_name(&p.ty))
            .map(|p| p.name.clone())
            .collect();
        self.take_ext = f
            .params
            .iter()
            .filter(|p| p.take && self.is_ext(Some(&p.ty)))
            .map(|p| p.name.clone())
            .collect();
        self.take_params = f
            .params
            .iter()
            .filter(|p| p.take)
            .map(|p| p.name.clone())
            .collect();
        if self.g5 {
            self.inouts = f
                .params
                .iter()
                .filter(|p| p.mode_pos.is_some())
                .map(|p| p.name.clone())
                .collect();
        }
        self.vars = f
            .params
            .iter()
            .map(|p| (p.name.clone(), p.ty.clone()))
            .collect();
        self.borrowed = f
            .params
            .iter()
            .filter(|p| key_is_collection_owner(&p.ty) && !p.take)
            .map(|p| p.name.clone())
            .collect();
        self.refs = f
            .params
            .iter()
            .filter(|p| !p.take && self.is_ext(Some(&p.ty)))
            .map(|p| p.name.clone())
            .collect();
        self.reserved.clear();
        self.struct_refs = f
            .params
            .iter()
            .filter(|p| p.by_ref && !self.is_ext(Some(&p.ty)))
            .map(|p| p.name.clone())
            .collect();
        self.refs.extend(self.struct_refs.iter().cloned());
        self.resizable_inouts = f
            .params
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                is_array_name(&p.ty) && self.resize_params.contains(&(f.name.clone(), *i))
            })
            .map(|(_, p)| p.name.clone())
            .collect();
        let fmap = &self.fmap;
        self.resize_slots =
            crate::check::resize_slot_names_mem(f, &self.resize_params, &|n| !fmap.contains_key(n));
        self.pinned.clear();
        crate::foreign_shim::walk_stmts(&f.body, &mut |node| {
            if let crate::foreign_shim::Node::Let(s) = node {
                if s.borrowed
                    || self
                        .table
                        .decl(&s.ty)
                        .is_some_and(crate::borrowed::borrowing_decl)
                {
                    // A later use of the view keeps its source alive even if the owner is not named again.
                    crate::refine::expr_names(&s.value, &mut self.pinned);
                }
            } else if let crate::foreign_shim::Node::Expr(Expr::Call(c)) = node {
                // A table retains each inserted key, including owners named only at insertion.
                if matches!(c.name.as_str(), "map_insert" | "set_insert")
                    && crate::borrowed::key_call(c)
                {
                    crate::refine::expr_names(&c.args[1], &mut self.pinned);
                }
            }
        });
        let source = f.params.iter().find_map(|p| p.view_source);
        let param_types: Vec<String> = f
            .params
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if crate::borrowed::read_text_list(p) {
                    self.view_lists.insert(p.name.clone());
                    return "&[&str]".into();
                }
                if p.view_source.is_some() {
                    self.view_lists.insert(p.name.clone());
                    return "&mut ::std::vec::Vec<&'a str>".into();
                }
                if source == Some(i) {
                    return "&'a str".into();
                }
                if self.napi_streams.get(&f.name) == Some(&p.name) {
                    return crate::napi::STRINGS.into();
                }
                if let Some(t) = self.closure_type(f, p) {
                    return t;
                }
                let ty = if p.nominal_slice
                    || !self.slice_reads.is_empty()
                        && self.slice_reads.contains(&(f.name.clone(), p.name.clone()))
                {
                    format!(
                        "&{}[{}]",
                        if p.mode_pos.is_some() { "mut " } else { "" },
                        rty_g(&GType::from_key(&p.ty).args[0], false)
                    )
                } else if p.borrowed_keys {
                    format!("&{}", Self::key_table_rty(&p.ty, "&"))
                } else if crate::borrowed::lends_string_vec(f, &p.name) {
                    "&[::std::string::String]".into()
                } else if p.mode_pos.is_some() {
                    // G5 A2: resizable arrays borrow the Vec; other arrays borrow its slice
                    if self.resizable_inouts.contains(&p.name) {
                        format!("&mut {}", rty(&p.ty, false))
                    } else if self
                        .table
                        .decl(&p.ty)
                        .is_some_and(crate::borrowed::borrowing_decl)
                    {
                        // R-6g9-6: leave the lifetime of the borrowed fields free.
                        format!("&mut {}<'_>", p.ty)
                    } else if GType::from_key(&p.ty).is_array() {
                        format!("&mut {}", &rty(&p.ty, true)[1..])
                    } else {
                        format!("&mut {}", rty(&p.ty, false))
                    }
                } else if p.by_ref && p.ty.starts_with("option<") {
                    format!(
                        "::std::option::Option<&{}>",
                        crate::llvmgen::host_option_payload(&p.ty).unwrap()
                    )
                } else if p.by_ref && !self.is_ext(Some(&p.ty)) {
                    format!("&{}", rty(&p.ty, false)) // SD-LANG-16 (R-6g9-21): a read `ref S` of a plain struct
                } else {
                    self.rt_width(&p.ty, !p.take, self.storage.layout_of(p))
                };
                if f.lent_fields(&p.name).next().is_some() {
                    if self
                        .table
                        .decl(&p.ty)
                        .is_some_and(crate::borrowed::borrowing_decl)
                    {
                        format!("&'a {}<'_>", p.ty)
                    } else {
                        format!("&'a {}", p.ty)
                    }
                } else if f
                    .borrow_from
                    .as_ref()
                    .is_some_and(|from| from.contains(&p.name))
                {
                    if self
                        .table
                        .decl(&p.ty)
                        .is_some_and(crate::borrowed::borrowing_decl)
                    {
                        format!("&{}<'a>", p.ty)
                    } else {
                        // LG7-4 (R-6g9-24): a Copy record is passed by value (no leading `&`)
                        format!("&'a {}", ty.strip_prefix('&').unwrap_or(&ty))
                    }
                } else {
                    ty
                }
            })
            .collect();
        // LG9 (G-LG8-3): a take record parameter a consuming field move empties is a `mut` binding
        // L-gaps M (R-6g8-5): so is an immutable local one empties
        let mut moved: HashSet<String> = HashSet::new();
        crate::foreign_shim::walk_stmts(&f.body, &mut |node| {
            if let crate::foreign_shim::Node::Expr(Expr::Move(m)) = node {
                if !m.fields.is_empty() {
                    moved.insert(m.name.clone());
                }
            }
        });
        self.field_moved = moved.clone();
        let ps = f
            .params
            .iter()
            .zip(&param_types)
            .map(|(p, ty)| {
                let m = if ty.starts_with("impl FnMut(")
                    || (p.take && crate::typeinfo::is_user_type(&p.ty) && moved.contains(&p.name))
                {
                    "mut "
                } else {
                    ""
                };
                format!("{m}{}: {ty}", p.name)
            })
            .collect::<Vec<_>>()
            .join(", ");
        let lifetime = if f.borrow_from.is_some() || source.is_some() {
            "<'a>"
        } else {
            ""
        };
        let result = GType::from_key(&f.ret);
        let ret = if let Some(record) = crate::borrowed::record_result(f) {
            format!(" -> ::std::option::Option<&'a {record}>")
        } else if let Some(base) = result.view_payload() {
            format!(
                " -> {}",
                crate::emit_common::view_wrapper_rty(&result, base, "'a ")
            )
        } else if let Some(record) = crate::borrowed::record_list_result(f) {
            format!(" -> ::std::vec::Vec<&'a {record}>")
        } else if crate::borrowed::text_list_result(f) {
            " -> ::std::vec::Vec<&'a str>".into()
        } else if f.borrowed_result && crate::borrowed::table_type(&f.ret) {
            format!(" -> {}", Self::key_table_rty(&f.ret, "&'a "))
        } else if f.borrowed_result {
            format!(" -> &'a {}", &rty(&f.ret, true)[1..])
        } else if f.borrow_from.is_some() {
            format!(" -> {}<'a>", f.ret)
        } else if f.ret == "unit" {
            String::new()
        } else if static_str_fn(f) {
            " -> &'static str".to_string() // R-6g9-19
        } else {
            format!(
                " -> {}",
                self.rt_width(&f.ret, false, self.storage.layout_of(f))
            )
        };
        let has = !f.requires.is_empty();
        let named = self.body_named.contains(&f.name);
        let body_name = if named {
            format!("{}__pruv_body", f.name)
        } else {
            f.name.clone()
        };
        // G3: generic specializations (and G6 collection-bearing functions) are private items; G4 A2: only host entries
        // without a checked wrapper are `pub`
        let host = self.entries.contains(&f.name);
        let vis = if self.explicit {
            if host && !named {
                if self.raw.is_some() {
                    self.raw_items.push((
                        f.name.clone(),
                        ps.clone(),
                        ret.clone(),
                        f.params.iter().map(|p| p.name.clone()).collect(),
                    ));
                }
                self.pub_vis()
            } else {
                ""
            }
        } else if named || self.legacy_private(f) {
            ""
        } else {
            "pub "
        };
        let allow = self.allow;
        // P18d: adapter + by-value twin first, then the unchanged body under its new name
        let fp = self.fp.get(&f.name).cloned();
        let (body_name, vis) = match &fp {
            Some((k, o)) => {
                self.fp_items(f, &ps, &ret, &param_types, *k, o);
                (format!("{}__pruv_fpb", f.name), "")
            }
            None => (body_name, vis),
        };
        self.emit(0, allow);
        // Inline hint on every function body: without it rustc keeps the generated call chains as real calls.
        // inline_policy raises it to #[inline(always)] where the measured policy says so.
        if fp.is_some() {
            self.emit(0, PIN_ALWAYS);
        } else {
            self.emit_inline(f);
        }
        self.emit(0, &format!("{vis}fn {body_name}{lifetime}({ps}){ret} {{"));
        self.cost = !self.verified && f.cost.is_some();
        // R-6g9-3: also metered, the checker charges them no alloc; STR-LIT-1: a twin-call local is one too
        // STR-COPY-1: a mutable literal-only one, verified (unmetered) code only
        self.static_strs = static_str_locals_with(
            f,
            &self.fmap,
            &self.lit_fns,
            !self.cost && self.verified,
            &HashSet::new(),
        )
        .0;
        if self.cost {
            let args = join_map(&f.params, ", ", |p| {
                if self.take_arrays.contains(&p.name)
                    || self.take_ext.contains(&p.name)
                    || p.take && key_is_collection_owner(&p.ty)
                {
                    format!("&{}", p.name)
                } else if p.by_ref && p.mode_pos.is_none() && !self.is_ext(Some(&p.ty)) {
                    // GAPFIX14B-C3: the cost helper takes a `ref S` parameter by value (its body reads it as a value)
                    format!("({}).clone()", p.name)
                } else {
                    p.name.clone()
                }
            });
            self.emit(
                1,
                &format!("let pruv_cost: i128 = {}__pruv_cost({});", f.name, args),
            );
            self.emit(1, "let mut pruv_spent: u128 = 0;");
        }
        let body_start = self.out.len();
        self.block(&f.body, 1)?;
        // Keep the catalog uses recorded by normal emission, including vec_get.
        if let Some((row, value)) =
            crate::emit_common::exact_bool_map(f, &self.table, |n| self.fmap.contains_key(n))
        {
            if self.unchecked_collections() && !self.trust && self.prog.raw_entries.is_none() {
                let expr = self.e(value)?;
                self.out.truncate(body_start);
                self.emit(
                    1,
                    &format!(
                        "return {}.iter().map(|{}| {expr}).collect();",
                        f.params[0].name, row.name
                    ),
                );
            }
        }
        if self.cost && f.ret == "unit" {
            self.emit(1, Self::cost_check());
        }
        self.emit(0, "}");
        self.emit(0, "");
        if self.lit_fns.contains(&f.name) {
            // R-6g9-19 (STR-LIT-1): the borrow-position twin; its literal returns are the `&'static str` itself
            self.emit(0, allow);
            self.emit(0, "#[inline]");
            self.emit(
                0,
                &format!("fn pruv_lit_{}({ps}) -> &'static str {{", f.name),
            );
            self.lit_twin = true;
            let r = self.block(&f.body, 1);
            self.lit_twin = false;
            r?;
            self.emit(0, "}");
            self.emit(0, "");
        }
        if let Some((k, o, elem)) = self.small.fns.get(&f.name).cloned() {
            self.small_fn(f, &ps, k, &o, elem)?;
        }
        if self.cost {
            let take_ext = std::mem::take(&mut self.take_ext); // the cost helper takes every extended parameter as `&Name`
            let cps = join_map(&f.params, ", ", |p| {
                if p.view_source.is_some() || crate::borrowed::read_text_list(p) {
                    format!("{}: &[&str]", p.name)
                } else if p.by_ref && p.ty.starts_with("option<") {
                    format!(
                        "{}: ::std::option::Option<&{}>",
                        p.name,
                        crate::llvmgen::host_option_payload(&p.ty).unwrap()
                    )
                } else if p.nominal_slice {
                    format!(
                        "{}: &[{}]",
                        p.name,
                        rty_g(&GType::from_key(&p.ty).args[0], false)
                    )
                } else if crate::borrowed::lends_string_vec(f, &p.name) {
                    format!("{}: &[::std::string::String]", p.name)
                } else if p.mode_pos.is_some() && !GType::from_key(&p.ty).is_array() {
                    format!("{}: &{}", p.name, self.rt(&p.ty, false))
                } else {
                    format!("{}: {}", p.name, self.rt(&p.ty, true))
                }
            });
            self.emit(0, allow);
            self.emit(0, &format!("fn {}__pruv_cost({}) -> i128 {{", f.name, cps));
            // The bound is evaluated only inside the callee's requires (spec 5: requires before contract_domain).
            let (conversions, checks) = if !f.requires.is_empty() && !self.trust {
                self.req_checks(f)?
            } else {
                (Vec::new(), Vec::new())
            };
            for line in &conversions {
                self.emit(1, line);
            }
            // GAPFIX14B-C3 (C5b): the budget only where a check spends it (a quantifier or aggregate)
            let code = self.c(f.cost.as_ref().unwrap())?;
            if conversions
                .iter()
                .chain(&checks)
                .chain(std::iter::once(&code))
                .any(|l| l.contains("pruv_budget"))
            {
                self.emit(
                    1,
                    &format!(
                        "let mut pruv_budget: i64 = {};",
                        fmt_underscore(self.budget)
                    ),
                );
            }
            for line in &checks {
                self.emit(1, line);
            }
            self.emit(1, &code);
            self.emit(0, "}");
            self.emit(0, "");
            self.take_ext = take_ext;
        }
        if has && named {
            if !self.explicit {
                // G5: a wrapper of an inout function always checks (trust_callers does not waive it)
                let chk = if self.inouts.is_empty() {
                    None
                } else {
                    Some(true)
                };
                self.entry(f, &ps, &param_types, &ret, &body_name, None, None, chk)?;
                if !self.verified
                    && self.trust
                    && self.inouts.is_empty()
                    && self.par_callees.contains(&f.name)
                {
                    let name = format!("{}__pruv_par_chk", f.name);
                    self.entry(
                        f,
                        &ps,
                        &param_types,
                        &ret,
                        &body_name,
                        Some(&name),
                        Some(false),
                        Some(true),
                    )?;
                }
            } else if self.verified {
                if host || f.borrow_from.is_some() {
                    let checked = !host || !self.trust;
                    self.entry(
                        f,
                        &ps,
                        &param_types,
                        &ret,
                        &body_name,
                        Some(f.name.as_str()),
                        Some(host),
                        Some(checked),
                    )?;
                }
            } else if host {
                let checked = !self.trust;
                self.entry(
                    f,
                    &ps,
                    &param_types,
                    &ret,
                    &body_name,
                    Some(f.name.as_str()),
                    Some(true),
                    Some(checked),
                )?;
                if self.trust {
                    // Pruv callers of the entry keep the safe-mode check
                    let chk = format!("{}__pruv_chk", f.name);
                    self.entry(
                        f,
                        &ps,
                        &param_types,
                        &ret,
                        &body_name,
                        Some(chk.as_str()),
                        Some(false),
                        Some(true),
                    )?;
                }
            } else {
                self.entry(
                    f,
                    &ps,
                    &param_types,
                    &ret,
                    &body_name,
                    Some(f.name.as_str()),
                    Some(false),
                    Some(true),
                )?;
            }
        } else if self.lg.contains(&f.name) {
            // T0: only the length guard
            self.entry(
                f,
                &ps,
                &param_types,
                &ret,
                &body_name,
                Some(f.name.as_str()),
                Some(true),
                Some(false),
            )?;
        }
        Ok(())
    }

    /// P09: the visibility of a host entry's public item
    fn pub_vis(&self) -> &'static str {
        if self.raw.is_some() {
            "pub(crate) "
        } else {
            "pub "
        }
    }

    /// KD-M6-3: the variant of a small function that writes its result into the caller's stack buffer
    fn small_fn(&mut self, f: &Function, ps: &str, k: i64, o: &str, elem: &'static str) -> R<()> {
        let allow = self.allow;
        self.emit(0, allow);
        let sep = if ps.is_empty() { "" } else { ", " };
        self.emit(
            0,
            &format!(
                "fn {}__pruv_small(pruv_sb: &mut [{}; {}]{}{}) -> usize {{",
                f.name, elem, k, sep, ps
            ),
        );
        self.small_elem = elem;
        let saved = self.inouts.clone();
        self.inouts.insert(o.to_string());
        self.small_o = Some(o.to_string());
        let r = self.block(&f.body, 1);
        self.small_o = None;
        self.inouts = saved;
        r?;
        self.emit(0, "}");
        self.emit(0, "");
        Ok(())
    }

    fn cost_add(units: &str) -> String {
        format!("pruv_spent = pruv_spent.checked_add({}).unwrap_or_else(|| panic!(\"pruv: cost exceeded\"));", units)
    }

    fn cost_check() -> &'static str {
        "if pruv_cost < 0 || pruv_spent > pruv_cost as u128 { panic!(\"pruv: cost exceeded\"); }"
    }

    fn cost_call(&self, name: &str, args: &[String]) -> String {
        let args: Vec<_> = self.fmap[name]
            .params
            .iter()
            .zip(args)
            .map(|(p, arg)| {
                if p.take
                    && (is_array_name(&p.ty)
                        || key_is_collection_owner(&p.ty)
                        || self.is_ext(Some(&p.ty)))
                {
                    format!("&{arg}")
                } else if p.by_ref && p.mode_pos.is_none() && !self.is_ext(Some(&p.ty)) {
                    format!("({arg}).clone()") // GAPFIX14B-C3: as in the callee's own cost call
                } else {
                    arg.clone()
                }
            })
            .collect();
        format!("let pruv_units = {}__pruv_cost({}); if pruv_units < 0 {{ panic!(\"pruv: cost exceeded\"); }} {}",
            name, args.join(", "), Self::cost_add("(pruv_units as u128).checked_add(1).unwrap_or_else(|| panic!(\"pruv: cost exceeded\"))"))
    }

    fn cost_buffer(&self, result: String) -> String {
        if self.cost {
            format!("{{ let pruv_buffer = {}; {} pruv_buffer }}", result,
                Self::cost_add("(pruv_buffer.len() as u128).checked_add(1).unwrap_or_else(|| panic!(\"pruv: cost exceeded\"))"))
        } else {
            result
        }
    }

    /// the source-qualified name of a function (explicit mode: its identity; otherwise the name itself)
    fn disp_of(&self, name: &str) -> String {
        match self.fmarks.get(name) {
            Some(m) => m.disp.clone(),
            // P9b-2: a method of a single-file program shows as `T::f`, not as its lowered name `T__f`
            None => match self.prog.methods.iter().find(|m| m.func == name) {
                Some(m) => format!("{}::{}", m.shown, m.name),
                None => name.to_string(),
            },
        }
    }

    /// explicit mode: the Rust name a Pruv call of the function `n` invokes (see Gen::new)
    fn callee(&self, n: &str) -> String {
        if !self.has_req.contains(n) {
            // T0: past the entry's length guard
            return if self.verified && self.body_named.contains(n) {
                format!("{}__pruv_body", n)
            } else {
                n.to_string()
            };
        }
        if self.verified {
            return format!("{}__pruv_body", n); // the caller proved requires
        }
        if self.trust && self.entries.contains(n) {
            format!("{}__pruv_chk", n)
        } else {
            n.to_string()
        }
    }

    /// Code of the requires checks (fills cp)
    fn entry_checks(&mut self, f: &Function) -> R<Vec<String>> {
        let mut checks: Vec<String> = Vec::new();
        let disp = self.disp_of(&f.name);
        let guard = |code: &str, r: &Expr| {
            let msg = format!("pruv: requires violated: {}: {}", disp, show(r));
            format!("if !({}) {{ panic!(\"{{}}\", {}); }}", code, rstr(&msg))
        };
        let mut checked_until = 0;
        for (i, r) in f.requires.iter().enumerate() {
            if self.req_skip.get(i) == Some(&true) {
                continue; // LMAPI-N2 (R-6f-13): implied by the entry's typed inputs
            }
            if i < checked_until {
                checks.push(String::new()); // Keep the fused suffix at its original offset.
                continue;
            }
            let range = float_entry_range(r, &f.requires[i + 1..]);
            let (pred, n) = range
                .as_ref()
                .map_or((Some(r), 0), |(p, n)| (p.as_ref(), *n));
            let mut check = String::new();
            if let Some(pred) = pred {
                check = guard(&self.c(pred)?, r);
            }
            if n != 0 {
                checked_until = i + 1 + n;
                let mut flags = Vec::new();
                let mut failure = guard(&self.c(r)?, r);
                for j in i + 1..checked_until {
                    let flag = format!("pruv_range_{j}");
                    check.push_str(&format!(" let {flag} = {};", self.c(&f.requires[j])?));
                    failure.push_str(&guard(&flag, &f.requires[j]));
                    flags.push(flag);
                }
                check.push_str(&format!(" if !({}) {{ {failure} }}", flags.join(" && ")));
            }
            checks.push(check);
        }
        Ok(checks)
    }

    /// (parameter conversion lines, requires check lines) of f's runtime requires
    fn req_checks(&mut self, f: &Function) -> R<(Vec<String>, Vec<String>)> {
        self.cp = Some(HashMap::new());
        let res = self.entry_checks(f);
        let used = self.cp.take().unwrap_or_default();
        let checks = res?;
        let mut conversions = Vec::new();
        for p in &f.params {
            if let Some(ty) = used.get(&p.name) {
                let operand = if (p.mode_pos.is_some() || p.by_ref && !self.is_ext(Some(&p.ty)))
                    && !GType::from_key(&p.ty).is_array()
                {
                    format!("*{}", p.name)
                } else {
                    p.name.clone()
                };
                conversions.push(format!(
                    "let pruv_cp_{}: {} = {};",
                    p.name,
                    try_cty(ty)?,
                    try_conv(ty, &operand)?
                ));
            }
        }
        Ok((conversions, checks))
    }

    /// LMAPI-N2 (R-6f-13): a `requires` clause every conjunct of which the entry's typed inputs already imply (a
    /// comparison of a literal with an integer parameter / plain struct field / `len` of a str or array parameter that
    /// holds on the whole range of its type, or `true`); the host entry does not re-check such a clause
    fn req_implied(&self, f: &Function, r: &Expr, guarded: &[&str]) -> bool {
        match r {
            Expr::Binary(x) if x.op == "&&" => {
                self.req_implied(f, &x.left, guarded) && self.req_implied(f, &x.right, guarded)
            }
            Expr::BoolLit(x) => x.value,
            Expr::Binary(x) => {
                let (Some((ll, lh)), Some((rl, rh))) = (
                    self.typed_range(f, &x.left, guarded),
                    self.typed_range(f, &x.right, guarded),
                ) else {
                    return false;
                };
                match x.op.as_str() {
                    "<=" => lh <= rl,
                    "<" => lh < rl,
                    ">=" => ll >= rh,
                    ">" => ll > rh,
                    "!=" => lh < rl || rh < ll,
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// the range an integer contract operand's type allows: a literal, an integer parameter, an integer field of a plain
    /// struct parameter, or `len` of a str / array parameter (at most 2^40 when the entry's length guard covers it)
    fn typed_range(&self, f: &Function, e: &Expr, guarded: &[&str]) -> Option<(i128, i128)> {
        let width = |t: &str| crate::intwidth::of(key_name(t)).map(|w| (w.min, w.max));
        let param =
            |n: &str| !self.bound.iter().any(|b| b == n) && f.params.iter().any(|p| p.name == n);
        match e {
            Expr::IntLit(x)
                if matches!(
                    x.kind,
                    crate::ast::LitKind::Int | crate::ast::LitKind::Const(_)
                ) =>
            {
                let v: i128 = x.value.replace('_', "").parse().ok()?;
                Some((v, v))
            }
            Expr::Var(x) if param(&x.name) => width(x.ty.as_deref()?),
            Expr::FieldAccess(x) => {
                let Expr::Var(b) = &*x.base else { return None };
                let bty = b.ty.as_deref()?;
                if !param(&b.name)
                    || !is_user_key(bty)
                    || self.is_ext(Some(bty))
                    || !self.table.is_struct(key_name(bty))
                {
                    return None;
                }
                width(x.ty.as_deref()?)
            }
            Expr::Call(x) if x.name == "len" && x.args.len() == 1 => {
                let Expr::Var(v) = &x.args[0] else {
                    return None;
                };
                let ty = f.params.iter().find(|p| p.name == v.name)?.ty.as_str();
                if !param(&v.name) || !(is_array_name(ty) || matches!(ty, "str" | "string")) {
                    return None;
                }
                Some((
                    0,
                    if guarded.contains(&v.name.as_str()) {
                        1i128 << 40
                    } else {
                        i64::MAX as i128
                    },
                ))
            }
            _ => None,
        }
    }

    /// the checked wrapper of f. Legacy (`None` arguments): `pub` unless private, named f.name, checks unless trust_callers.
    /// Explicit mode passes the wrapper name, its visibility and whether it checks.
    #[allow(clippy::too_many_arguments)]
    fn entry(
        &mut self,
        f: &Function,
        ps: &str,
        param_types: &[String],
        ret: &str,
        body_name: &str,
        name: Option<&str>,
        is_pub: Option<bool>,
        checked: Option<bool>,
    ) -> R<()> {
        let name = name.unwrap_or(f.name.as_str());
        let is_pub = is_pub.unwrap_or_else(|| !self.legacy_private(f));
        let checked = checked.unwrap_or(!self.trust);
        // The opaque Node state is created and mutated only by verified entries.
        // Keep the ordinary Rust boundary fully checked. The sibling adapter
        // alone can vouch for the first argument's representation on reentry.
        let state = is_pub
            && self.explicit
            && f.params
                .first()
                .is_some_and(|p| self.napi_states.contains(&p.ty));
        if state && name == f.name {
            let alias = format!("pruv_napi_lease_{}", f.name);
            self.entry(
                f,
                ps,
                param_types,
                ret,
                body_name,
                Some(&alias),
                Some(true),
                Some(checked),
            )?;
        }
        let leased = state && name != f.name && name == format!("pruv_napi_lease_{}", f.name);
        if leased {
            self.emit(0, "/// # Safety");
            self.emit(0, "/// The first argument must be opaque state produced and maintained by verified entries.");
        }
        let allow = self.allow;
        self.emit(0, allow);
        self.emit_inline(f);
        let vis = if leased {
            "pub(super) unsafe "
        } else if is_pub {
            self.pub_vis()
        } else {
            ""
        };
        let lifetime =
            if f.borrow_from.is_some() || f.params.iter().any(|p| p.view_source.is_some()) {
                "<'a>"
            } else {
                ""
            };
        let header = format!("{vis}fn {name}{lifetime}({ps}){ret} {{");
        self.emit(0, &header);
        if is_pub && self.explicit && self.raw.is_some() {
            self.raw_items.push((
                name.to_string(),
                ps.to_string(),
                ret.to_string(),
                f.params.iter().map(|p| p.name.clone()).collect(),
            ));
        }
        // T0 also applies under trust_callers. The same-crate adapter owns it in raw_entries = "crate".
        let host_entry = self.fmarks.get(&f.name).is_some_and(|m| m.host_entry);
        let mut guard = if is_pub && self.raw.as_deref() != Some("crate") {
            len_guard(f, host_entry)
        } else {
            Vec::new()
        };
        let mut owned = if is_pub && host_entry {
            owned_len_guards_from(f, self, usize::from(leased))
        } else {
            Vec::new()
        };
        let guarded: Vec<&str> = if guard.is_empty() {
            Vec::new()
        } else {
            len_params(f, host_entry)
                .iter()
                .map(|p| p.name.as_str())
                .collect()
        };
        let fusion = if checked { self.fuse_plan(f) } else { None };
        self.req_skip = if checked && fusion.is_none() {
            f.requires
                .iter()
                .map(|r| self.req_implied(f, r, &guarded))
                .collect()
        } else {
            Vec::new()
        };
        // A successful length equality can prove one bound. On mismatch
        // diagnose the original representation error before the contract.
        let mut twin_check = None;
        if self.req_skip.first() == Some(&false) && !guarded.is_empty() {
            if let Some((test, direct)) = self.length_equality(f, &guarded, &owned) {
                let msg = rstr(&format!(
                    "pruv: requires violated: {}: {}",
                    self.disp_of(&f.name),
                    show(&f.requires[0])
                ));
                let checks = if direct { &mut guard } else { &mut owned };
                for line in checks.iter_mut() {
                    line.insert_str(0, "    ");
                }
                checks.insert(0, format!("if {test} {{"));
                checks.push(format!("    panic!(\"{{}}\", {msg});"));
                checks.push("}".into());
                if direct && self.proven_entries {
                    twin_check = Some(format!("    if {test} {{ panic!(\"{{}}\", {msg}); }}"));
                }
                self.req_skip[0] = true;
            }
        }
        let checks_start = self.out.len();
        let mut fused_line = None;
        for line in &guard {
            self.emit(1, line);
        }
        let body_start = self.out.len();
        // A proven slice does not establish any of the nested bounds.
        for line in &owned {
            self.emit(1, line);
        }
        if checked {
            let (conversions, checks) = self.req_checks(f)?;
            self.req_skip.clear();
            for line in &conversions {
                self.emit(1, line);
            }
            // GAPFIX-14b S7: the budget only when a generated check reads it (quantifiers, structural ==, sizes)
            if checks.iter().any(|c| uses_budget(c)) || fusion.is_some() {
                let line = format!(
                    "let mut pruv_budget: i64 = {};",
                    fmt_underscore(self.budget)
                );
                self.emit(1, &line);
            }
            match fusion {
                None => {
                    for line in &checks {
                        self.emit(1, line);
                    }
                }
                Some(plan) => {
                    // P3-F1: prefix requires, fused path, then the unchanged trailing requires (the slow path)
                    for line in &checks[..plan.start] {
                        self.emit(1, line);
                    }
                    let text = self.fuse_text(f, &plan)?;
                    fused_line = Some(self.out.len());
                    self.emit(1, &text);
                    for line in &checks[plan.start..] {
                        self.emit(1, line);
                    }
                }
            }
        }
        let args = join_map(&f.params, ", ", |p| {
            if p.mode_pos.is_some() && GType::from_key(&p.ty).is_array() {
                format!("&mut *{}", p.name)
            } else {
                p.name.clone()
            }
        });
        // The closure captures the exact arguments whose representation and
        // preconditions were checked. No replaceable slice or mutable alias escapes.
        if self.proven_entries
            && host_entry
            && is_pub
            && self.verified
            && !self.trust
            && self.raw.is_none()
            && f.borrow_from.is_none()
            && !self.has_trusted
            && param_types.iter().any(|t| t.starts_with('&'))
            && (!f.requires.is_empty() || f.params.iter().any(|p| p.ty.starts_with("vec<")))
            && f.params.iter().zip(param_types).all(|(p, t)| {
                !p.take
                    && p.mode_pos.is_none()
                    && !p.by_ref
                    && (t == "&str"
                        || t.starts_with("&[") && !t[1..].contains('&')
                        || matches!(
                            t.as_str(),
                            "i64" | "usize" | "bool" | "u8" | "u16" | "f64" | "char"
                        ))
            })
        {
            let inputs = f
                .params
                .iter()
                .zip(param_types)
                .map(|(p, t)| {
                    let ty = t
                        .strip_prefix('&')
                        .map_or_else(|| t.clone(), |s| format!("&'a {s}"));
                    format!("{}: {ty}", p.name)
                })
                .collect::<Vec<_>>()
                .join(", ");
            let result = ret.strip_prefix(" -> ").unwrap_or("()");
            self.bound_entries.push_str(&format!(
                "\n{allow}\n#[inline]\npub fn pruv_bind_{name}<'a>({inputs}) -> impl ::std::ops::Fn() -> {result} + 'a {{\n"));
            // The fused branch computes and returns the result. Binding only
            // validates inputs, using the original ordered requires below it.
            for i in checks_start..self.out.len() {
                if Some(i) == fused_line {
                    continue;
                }
                let check = &self.out[i];
                self.bound_entries.push_str(check);
                self.bound_entries.push('\n');
            }
            self.bound_entries
                .push_str(&format!("    move || {body_name}({args})\n}}\n"));
        }
        self.emit(1, &format!("{}({})", body_name, args));
        // P9b: impl functions are not host entries (even `pub` ones, R-6x-5), so they get no proven twin
        if self.proven_entries
            && !guard.is_empty()
            && !self.prog.methods.iter().any(|m| m.func == f.name)
        {
            if let Some(mut twin) =
                ProvenEntry::new(f, param_types, vis, name, ret, header, host_entry)
            {
                twin.body.extend(twin_check);
                twin.body.extend_from_slice(&self.out[body_start..]);
                self.proven_items.push(twin);
            }
        }
        self.emit(0, "}");
        self.emit(0, "");
        Ok(())
    }

    /// Return the mismatch test and whether it subsumes the direct guard.
    /// Only move a whole guard block if equality establishes every bound in it.
    fn length_equality(
        &self,
        f: &Function,
        guarded: &[&str],
        owned: &[String],
    ) -> Option<(String, bool)> {
        fn len(e: &Expr) -> Option<&str> {
            let Expr::Call(c) = e else { return None };
            let [Expr::Var(v)] = c.args.as_slice() else {
                return None;
            };
            (c.name == "len").then_some(&v.name)
        }
        let Expr::Binary(b) = f.requires.first()? else {
            return None;
        };
        if b.op != "==" {
            return None;
        }
        for (lhs, rhs) in [(&*b.left, &*b.right), (&*b.right, &*b.left)] {
            let Some(a) = len(lhs).filter(|a| guarded.contains(a)) else {
                continue;
            };
            if let Some(n) = entry_literal(rhs) {
                if guarded.len() == 1 && owned.is_empty() && (0..=(1i128 << 40)).contains(&n) {
                    return Some((format!("({a}.len() as u64) != {n}u64"), true));
                }
            } else if let Some(v) = len(rhs) {
                // A lazy vector has just its outer bound here. Never move a
                // nested walk or another parameter's representation check.
                if owned.len() == 1
                    && self.lazy_elems.contains(&(f.name.clone(), v.to_string()))
                    && f.params
                        .iter()
                        .any(|p| p.name == v && p.ty.starts_with("vec<"))
                {
                    return Some((format!("{a}.len() != {v}.len()"), false));
                }
            }
        }
        None
    }

    /// P3-F1: fuse_map(f) of a verified build whose result and parameter arrays are plain i64 heap arrays, else None
    fn fuse_plan(&self, f: &Function) -> Option<crate::emit_common::FusePlan> {
        if !self.verified {
            return None;
        }
        let plan = fuse_map(f)?;
        let l = match f.body.first() {
            Some(Stmt::Let(l)) => l,
            _ => return None,
        };
        if self.stack.contains(l) {
            return None;
        }
        if self.layout_node(f) != "i64" || self.layout(&l.value) != "i64" {
            return None;
        }
        if plan
            .arrs
            .iter()
            .any(|x| self.storage.parameter(&f.name, x) != "i64")
        {
            return None;
        }
        Some(plan)
    }

    /// width of a Function node (Python `s.layout(f)`: a non-Var node is its storage layout)
    fn layout_node(&self, f: &Function) -> &'static str {
        self.storage.layout_of(f)
    }

    /// P3-F1: the branch-free forall body of a fused path (like cfast); x[t] reads pruv_fxK, t (var) is pruv_fj
    fn cfuse(&mut self, e: &Expr, var: &str, plan: &crate::emit_common::FusePlan) -> R<String> {
        match e {
            Expr::Unary(u) => Ok(format!("(!{})", self.cfuse(&u.operand, var, plan)?)),
            Expr::Binary(b) if b.op == "&&" || b.op == "||" || b.op == "==>" => {
                let l = self.cfuse(&b.left, var, plan)?;
                let r = self.cfuse(&b.right, var, plan)?;
                if b.op == "==>" {
                    return Ok(format!("((!{}) | {})", l, r));
                }
                Ok(format!(
                    "({} {} {})",
                    l,
                    if b.op == "&&" { "&" } else { "|" },
                    r
                ))
            }
            Expr::Binary(b) => {
                let l = self.cfuse(&b.left, var, plan)?;
                let r = self.cfuse(&b.right, var, plan)?;
                Ok(format!("({} {} {})", l, b.op, r))
            }
            Expr::Index(ix) => {
                let name = match &*ix.array {
                    Expr::Var(v) => v.name.as_str(),
                    _ => return Err("codegen: internal error: fuse array".to_string()),
                };
                match plan.arrs.iter().position(|a| a == name) {
                    Some(k) => Ok(format!("(pruv_fx{} as i128)", k)),
                    None => Err("codegen: internal error: fuse array".to_string()),
                }
            }
            Expr::Var(v) if v.name == var => Ok("(pruv_fj as i128)".to_string()),
            _ => self.c(e),
        }
    }

    /// P3-F1: the map element expression with wrapping i64 arithmetic
    fn fuse_elem(&self, e: &Expr, plan: &crate::emit_common::FusePlan) -> R<String> {
        match e {
            Expr::IntLit(l) => Ok(if l.value.starts_with('-') {
                format!("({}i64)", l.value)
            } else {
                format!("{}i64", l.value)
            }),
            Expr::Index(ix) => {
                let name = match &*ix.array {
                    Expr::Var(v) => v.name.as_str(),
                    _ => return Err("codegen: internal error: fuse array".to_string()),
                };
                match plan.arrs.iter().position(|a| a == name) {
                    Some(k) => Ok(format!("pruv_fx{}", k)),
                    None => Err("codegen: internal error: fuse array".to_string()),
                }
            }
            Expr::Binary(b) => {
                let name = match b.op.as_str() {
                    "+" => "wrapping_add",
                    "-" => "wrapping_sub",
                    "*" => "wrapping_mul",
                    other => return Err(format!("'{}'", other)),
                };
                Ok(format!(
                    "({}).{}({})",
                    self.fuse_elem(&b.left, plan)?,
                    name,
                    self.fuse_elem(&b.right, plan)?
                ))
            }
            other => Err(format!("codegen: internal error: fuse element {:?}", other)),
        }
    }

    /// P3-F1: the one-line fused path (pruv-internal/notes/docs/P3_FUSE_DESIGN.md decision 4)
    fn fuse_text(&mut self, f: &Function, plan: &crate::emit_common::FusePlan) -> R<String> {
        let mut preds: Vec<String> = Vec::new();
        for r in &f.requires[plan.start..] {
            match r {
                Expr::Quant(q) => preds.push(self.cfuse(&q.body, &q.var, plan)?),
                _ => return Err("codegen: internal error: fuse requires".to_string()),
            }
        }
        let mut guards: Vec<String> = plan
            .arrs
            .iter()
            .filter(|x| **x != plan.n_arr)
            .map(|x| format!("{}.len() == pruv_fn", x))
            .collect();
        guards.push(format!(
            "({}i128 * (pruv_fn as i128)) <= (pruv_budget as i128)",
            plan.arrs.len()
        ));
        let mut loads = String::new();
        for (k, x) in plan.arrs.iter().enumerate() {
            loads.push_str(&format!(
                "let pruv_fx{}: i64 = unsafe {{ *{}.get_unchecked(pruv_fj) }}; ",
                k, x
            ));
        }
        let mut ors = String::new();
        for p in &preds {
            ors.push_str(&format!("pruv_fbad |= !({}); ", p));
        }
        let elem = self.fuse_elem(&plan.elem, plan)?;
        Ok(format!(
            "{{ let pruv_fn: usize = {}.len(); if {} {{ let mut pruv_fc: ::std::vec::Vec<i64> = vec![0i64; pruv_fn]; \
             let mut pruv_fbad = false; let mut pruv_fj: usize = 0; while pruv_fj < pruv_fn {{ {}{}\
             unsafe {{ *pruv_fc.get_unchecked_mut(pruv_fj) = {}; }} pruv_fj += 1; }} \
             if !pruv_fbad {{ return pruv_fc; }} }} }}",
            plan.n_arr,
            guards.join(" && "),
            loads,
            ors,
            elem
        ))
    }

    // ---------- contract (requires) evaluation, i128 ----------

    /// P7-1 B: a contract constructor argument. A fixed-length array variable is code storage (`[i64; N]`),
    /// the contract mirror field is `[i128; N]`, so the variable is converted element by element.
    fn cfixed_arg(&mut self, a: &Expr) -> Result<String, String> {
        let s = self.c(a)?;
        if matches!(a, Expr::Var(_)) {
            if let Some(g) = expr_ty(a).as_deref().and_then(fixed_key) {
                return Ok(format!("({})", try_conv_g(&g, &format!("({})", s))?));
            }
        }
        Ok(s)
    }

    fn carr(&mut self, e: &Expr) -> R<String> {
        if let Expr::Call(c) = e {
            if let Some((_, index)) = &c.old {
                if self.vars.contains_key(&format!("pruv_old_{index}")) {
                    return Ok(format!("(&pruv_old_{index})"));
                }
            }
        }
        match e {
            // R03L: an owned take array is read through a borrow
            Expr::Var(x) if self.take_arrays.contains(&x.name) => Ok(format!("(&{})", x.name)),
            Expr::Var(x) => Ok(x.name.clone()),
            Expr::StrLit(x) if x.empty => Ok("&[]".to_string()), // R-6g9-3: the static empty view
            Expr::StrLit(x) => {
                let literal = lit_str(&x.value);
                Ok(if x.ty.as_deref() == Some("array_u8") {
                    format!("({literal}).as_bytes()")
                } else {
                    literal
                })
            }
            Expr::Call(x) if x.name == "err_val" && x.ty.as_deref() == Some("string") => self.c(e),
            Expr::Call(x) if x.name == "str_bytes" => {
                Ok(format!("({}).as_bytes()", self.carr(arg(&x.args, 0)?)?))
            }
            Expr::Call(x)
                if matches!(x.name.as_str(), "some_val" | "ok_val")
                    && x.args
                        .first()
                        .and_then(|arg| expr_ty(arg).as_deref())
                        .is_some_and(crate::borrowed::is_view_wrapper) =>
            {
                self.c(e)
            }
            Expr::Call(x) if x.name == "some_val" && x.ty.as_deref() == Some("boxed_str") => {
                let o = self.c_borrowed(arg(&x.args, 0)?)?;
                Ok(format!(
                    "({o}).as_deref().unwrap_or_else(|| pruv_ud(\"some_val of None\"))"
                ))
            }
            // SD-LANG-2 R-6e-29c: the String payload of an owned `Option<String>` / `Result<String, E>` is borrowed
            // (the contract must not move the parameter)
            Expr::Call(x)
                if matches!(x.name.as_str(), "some_val" | "ok_val")
                    && x.ty.as_deref() == Some("string") =>
            {
                let o = self.c_borrowed(arg(&x.args, 0)?)?;
                Ok(if x.name == "some_val" {
                    format!("({o}).as_ref().map(|pruv_sv| pruv_sv.as_str()).unwrap_or_else(|| pruv_ud(\"some_val of None\"))")
                } else {
                    format!("({o}).as_ref().ok().map(|pruv_sv| pruv_sv.as_str()).unwrap_or_else(|| pruv_ud(\"ok_val of Err\"))")
                })
            }
            // R-6e-31 (SD-LANG-7): the array / Vec payload of an owned `Option<[T]>` / `Option<Vec<T>>` is borrowed; the
            // contract mirror of the option is already `Option<&[T]>` / `Option<&Vec<T>>`
            Expr::Call(x)
                if x.name == "some_val"
                    && x.args
                        .first()
                        .and_then(|arg| expr_ty(arg).as_deref())
                        .is_some_and(|t| {
                            GType::try_from_key(t).is_ok_and(|g| g.has_buffer_value())
                        }) =>
            {
                let o = self.c(arg(&x.args, 0)?)?;
                Ok(format!(
                    "({o}).unwrap_or_else(|| pruv_ud(\"some_val of None\"))"
                ))
            }
            // GAPFIX-29: the Vec payload of an owned `Result<Vec<T>, E>` is borrowed from the active Ok
            Expr::Call(x)
                if x.name == "ok_val"
                    && x.args
                        .first()
                        .and_then(|arg| expr_ty(arg).as_deref())
                        .is_some_and(|t| {
                            GType::try_from_key(t).is_ok_and(|g| g.has_vec_ok_value())
                        }) =>
            {
                let o = self.c_borrowed(arg(&x.args, 0)?)?;
                Ok(format!(
                    "({o}).as_ref().ok().unwrap_or_else(|| pruv_ud(\"ok_val of Err\"))"
                ))
            }
            // R-6t-4: the payload of an `Option<[T; N]>` is a fixed-array value
            Expr::Call(x)
                if x.name == "some_val"
                    && x.ty.as_deref().is_some_and(|t| fixed_key(t).is_some()) =>
            {
                self.c(e)
            }
            // G9: a buffer field of a real (extended) value
            Expr::FieldAccess(_) | Expr::VariantField(_) if self.g9 => self.cx(e),
            // P7-1 B: a fixed-array field of a contract mirror struct is already `[i128; N]`
            Expr::FieldAccess(x) if x.ty.as_deref().is_some_and(|t| fixed_key(t).is_some()) => {
                self.c(e)
            }
            Expr::VariantField(x) if x.ty.as_deref().is_some_and(|t| fixed_key(t).is_some()) => {
                self.c(e)
            }
            Expr::Index(x) if matches!(x.ty.as_deref(), Some("str" | "boxed_str")) => self.c(e),
            // LG7-5 (R-6e-22b): a row of `Vec<Vec<T>>` in a contract is borrowed in place (`&rows[i]`)
            Expr::Index(x)
                if x.ty
                    .as_deref()
                    .and_then(|t| GType::try_from_key(t).ok())
                    .is_some_and(|t| crate::check::nested_row(&t))
                    && expr_ty(&x.array)
                        .as_deref()
                        .is_some_and(|t| key_name(t) == "vec") =>
            {
                let vector = self.carr(&x.array)?;
                let index = self.c(&x.index)?;
                Ok(format!("(&({vector})[<usize as ::std::convert::TryFrom<i128>>::try_from({index}).ok().filter(|pruv_i| *pruv_i < ({vector}).len()).unwrap_or_else(|| pruv_ud(\"vector index out of range\"))])"))
            }
            // P7-1 B: a fixed-array literal in a contract is an array of contract values
            Expr::Call(x) if x.name == "@array" => {
                let mut parts = Vec::new();
                for a in &x.args {
                    parts.push(self.c(a)?);
                }
                Ok(format!("[{}]", parts.join(", ")))
            }
            Expr::Call(x)
                if crate::ast::array_repeat_len(&x.name).is_some() && x.args.len() == 1 =>
            {
                let n = crate::ast::array_repeat_len(&x.name).unwrap_or(0);
                Ok(format!("[{}; {}]", self.c(&x.args[0])?, n))
            }
            other => Err(format!(
                "codegen: unsupported array expression in contract: {:?}",
                other
            )),
        }
    }

    // ---------- G9: contract operands over REAL values ----------

    /// Rust expression of type `&R(T)` for a contract operand of nominal or buffer type, evaluated on the REAL parameter
    /// values (Python `cx`). Supported: a parameter, a field path, variant_field and nullary constructors.
    fn cx(&mut self, e: &Expr) -> R<String> {
        match e {
            Expr::Var(x) => {
                if self.bound.iter().any(|b| b == &x.name) || !self.params.contains(&x.name) {
                    return Err(self.g9_unsupported(e, &format!("the variable {} as an aggregate operand", x.name)));
                }
                if self.is_ext(x.ty.as_deref()) && !self.take_ext.contains(&x.name) {
                    Ok(x.name.clone())
                } else {
                    Ok(format!("(&{})", x.name))
                }
            }
            // GAPFIX-34 (LMAPACN-G1 / LMAPACP-G1): a `Vec<record>` element too (`len(items[j].name)` in a runtime requires)
            Expr::Index(x) if expr_ty(&x.array).as_deref().is_some_and(|t| t.starts_with("vecdeque<") || t.starts_with("vec<")) => {
                let vector = self.carr(&x.array)?;
                let index = self.c(&x.index)?;
                Ok(format!("({vector}).get(<usize as ::std::convert::TryFrom<i128>>::try_from({index}).unwrap_or(usize::MAX)).unwrap_or_else(|| pruv_ud(\"vector index out of range\"))"))
            }
            Expr::FieldAccess(x) => {
                let deref = if self.field_boxed(expr_ty(&x.base), &x.field) { "*" } else { "" };
                let base = self.cx(&x.base)?;
                Ok(format!("(&{}({}).{})", deref, base, x.field))
            }
            Expr::VariantField(x) => {
                if g9_owned(&x.value) {
                    // the selected value is a fresh constructor (or a part of one): select from the OWNED temporary and
                    // borrow the moved-out field, so no reference into a block-local temporary escapes its block
                    return Ok(format!("(&{})", self.g9_owned_expr(e)?));
                }
                self.tmp += 1;
                let tmp = format!("pruv_e{}", self.tmp);
                let nfields = k_variant(&self.table, &x.enum_name, &x.variant)?.fields.len();
                let idx = k_field_index(&self.table, &x.enum_name, &x.field, Some(&x.variant))?;
                let fty = k_variant(&self.table, &x.enum_name, &x.variant)?.fields[idx].ty.clone();
                let pats = (0..nfields).map(|i| if i == idx { "pruv_f" } else { "_" }).collect::<Vec<_>>().join(", ");
                let msg = format!(
                    "variant_field expected {}::{}.{}",
                    src_name(&x.enum_name),
                    x.variant,
                    x.field
                );
                let val = self.cx(&x.value)?;
                Ok(format!(
                    "({{ let {tmp}: &{en} = {val}; match {tmp} {{ {en}::{v}({pats}) => {{ let pruv_r: &{rt} = pruv_f; pruv_r }} _ => pruv_ud({m}) }} }})",
                    tmp = tmp,
                    en = x.enum_name,
                    val = val,
                    v = x.variant,
                    pats = pats,
                    rt = rty(&fty, false),
                    m = rstr(&msg)
                ))
            }
            // Keep a nested record borrowed throughout a checked field projection.
            Expr::Call(x) if x.name == "some_val" && self.is_ext_decl(x.ty.as_deref())
                && self.contract_record_base(e) => {
                let base = self.cx(arg(&x.args, 0)?)?;
                Ok(format!("({base}).as_ref().unwrap_or_else(|| pruv_ud(\"some_val of None\"))"))
            }
            Expr::Call(x) if x.name == "some_val" && x.ty.as_deref()
                .is_some_and(|t| matches!(self.table.decl(t), Some(TypeDecl::Struct(s)) if s.host.is_some())) => {
                let base = self.c_borrowed(arg(&x.args, 0)?)?;
                Ok(format!("({base}).as_ref().unwrap_or_else(|| pruv_ud(\"some_val of None\"))"))
            }
            // a constructor (with or without payload) is a REAL temporary value of the type; a reference to it lives
            // through the enclosing statement. Every i64 field is converted from the i128 contract value (checked).
            Expr::Call(x) if x.name == "some_val" && self.is_ext(x.ty.as_deref())
                && matches!(x.args.first(), Some(Expr::Call(lookup)) if lookup.name == "map_lookup"
                    && !self.fmap.contains_key(&lookup.name)
                    && lookup.args.first().and_then(|m| map_type_args(m).ok()).is_some_and(|(k, _)| k.is_owned_text()))
                => self.c(e),
            Expr::EnumCtor(_) | Expr::StructLit(_) => Ok(format!("(&{})", self.g9_real(e, None)?)),
            _ => Err(self.g9_unsupported(e, "this expression as an aggregate operand")),
        }
    }

    /// OWNED Rust value of `e` (g9_owned(e)): a constructor is built (g9_real); a part is moved out of the owned value of
    /// its base (a Box edge is unboxed). Python `g9_owned_expr`.
    fn g9_owned_expr(&mut self, e: &Expr) -> R<String> {
        match e {
            Expr::EnumCtor(_) | Expr::StructLit(_) => self.g9_real(e, None),
            Expr::FieldAccess(x) => {
                let deref = if self.field_boxed(expr_ty(&x.base), &x.field) {
                    "*"
                } else {
                    ""
                };
                let base = self.g9_owned_expr(&x.base)?;
                Ok(format!("({}({}).{})", deref, base, x.field))
            }
            Expr::VariantField(x) => {
                let nfields = k_variant(&self.table, &x.enum_name, &x.variant)?
                    .fields
                    .len();
                let idx = k_field_index(&self.table, &x.enum_name, &x.field, Some(&x.variant))?;
                let pats = (0..nfields)
                    .map(|i| if i == idx { "pruv_f" } else { "_" })
                    .collect::<Vec<_>>()
                    .join(", ");
                let boxed = self
                    .boxed
                    .contains(&format!("{}::{}.{}", x.enum_name, x.variant, x.field));
                let msg = format!(
                    "variant_field expected {}::{}.{}",
                    src_name(&x.enum_name),
                    x.variant,
                    x.field
                );
                let val = self.g9_owned_expr(&x.value)?;
                Ok(format!(
                    "(match {} {{ {}::{}({}) => {}, _ => pruv_ud({}) }})",
                    val,
                    x.enum_name,
                    x.variant,
                    pats,
                    if boxed { "*pruv_f" } else { "pruv_f" },
                    rstr(&msg)
                ))
            }
            _ => Err(self.g9_unsupported(e, "this expression as an aggregate operand")),
        }
    }

    /// a constructor field of declared type `ty`: the real value, boxed on a recursive edge (Python `g9_field_real`)
    fn g9_field_real(&mut self, x: &Expr, ty: &str, label: &str) -> R<String> {
        let v = self.g9_real(x, Some(ty))?;
        Ok(if self.boxed.contains(label) {
            format!("::std::boxed::Box::new({})", v)
        } else {
            v
        })
    }

    /// Rust expression of the REAL (executed representation) OWNED value of the contract expression `e` (declared type
    /// `ty`, default the type of e); Python `g9_real`.
    fn g9_real(&mut self, e: &Expr, ty: Option<&str>) -> R<String> {
        match e {
            Expr::StructLit(x) => {
                let fs: Vec<FieldDecl> = k_fields(&self.table, &x.name, None)?.to_vec();
                if fs.is_empty() {
                    if crate::llvmgen::sealed_record(&self.table, &x.name).is_some() {
                        return Ok(format!("({} {{ pruv_seal: () }})", x.name));
                    }
                    return Ok(format!("{} {{}}", x.name));
                }
                let vals = init_map(&x.fields);
                let mut parts: Vec<String> = Vec::new();
                for f in &fs {
                    let v = init_value(&vals, &f.name)?;
                    // R-6g9-2: a `ref` field borrows the contract buffer (Rust `&x`): no charge, no copy
                    let fv = if f.borrowed {
                        self.carr(v)?
                    } else {
                        self.g9_field_real(v, &f.ty, &format!("{}.{}", x.name, f.name))?
                    };
                    parts.push(format!("{}: {}", f.name, fv));
                }
                if let Some(t) = tuple_lit(&x.name, &fs, &parts) {
                    return Ok(t);
                }
                return Ok(format!("{} {{ {} }}", x.name, parts.join(", ")));
            }
            Expr::EnumCtor(x) => {
                let ctor = format!("{}::{}", x.enum_name, x.variant);
                if x.args.is_empty() {
                    return Ok(ctor);
                }
                let vf: Vec<FieldDecl> = k_variant(&self.table, &x.enum_name, &x.variant)?
                    .fields
                    .to_vec();
                let mut parts: Vec<String> = Vec::new();
                for (a, fd) in x.args.iter().zip(vf.iter()) {
                    parts.push(self.g9_field_real(
                        a,
                        &fd.ty,
                        &format!("{}::{}.{}", x.enum_name, x.variant, fd.name),
                    )?);
                }
                return Ok(format!("{}({})", ctor, parts.join(", ")));
            }
            _ => {}
        }
        let t: Option<String> = match ty {
            Some(s) => Some(s.to_string()),
            None => expr_ty(e).clone(),
        };
        if let Expr::Ctor(x) = e {
            let g = ctor_type(&t);
            let px = g
                .as_ref()
                .map_or_else(|| "i64".to_string(), |g| g.args[0].to_key());
            let rx = rty(&px, false);
            if x.name == "None" {
                return Ok(format!("None::<{}>", rx));
            }
            let a = match &x.arg {
                Some(a) => a,
                None if x.name == "Ok" => {
                    let re = g
                        .as_ref()
                        .map_or_else(|| "i64".to_string(), crate::emit_common::result_error_rty);
                    return Ok(format!("Ok::<(), {}>(())", re));
                }
                None => return Err("codegen: unsupported expression in requires: None".to_string()),
            };
            if x.name == "Some" {
                return Ok(format!("Some::<{}>({})", rx, self.g9_real(a, Some(&px))?));
            }
            let pe = g
                .as_ref()
                .and_then(GType::result_error)
                .map_or_else(|| "i64".to_string(), GType::to_key);
            let re = g
                .as_ref()
                .map_or_else(|| "i64".to_string(), crate::emit_common::result_error_rty);
            let at = if x.name == "Ok" { &px } else { &pe };
            return Ok(format!(
                "{}::<{}, {}>({})",
                x.name,
                rx,
                re,
                self.g9_real(a, Some(at))?
            ));
        }
        let tk: Option<&str> = t.as_deref();
        if let Some(width) = crate::intwidth::of(tk.unwrap_or("i64")) {
            let ty = width.name;
            return Ok(format!(
                "{ty}::try_from({}).unwrap_or_else(|_| pruv_ud(\"constructor field out of {ty} range\"))",
                self.c(e)?
            ));
        }
        let tk = tk.unwrap_or("i64");
        if matches!(tk, "bool" | "string" | "f64") {
            return self.c(e);
        }
        if matches!(
            e,
            Expr::Var(_) | Expr::FieldAccess(_) | Expr::VariantField(_)
        ) && (is_user_key(tk) || key_name(tk) == "option" || key_name(tk) == "result")
        {
            if is_user_key(tk) && self.table.holds_buffer(tk) {
                return Err(self.g9_unsupported(e, "a copy of a value holding an array or str"));
            }
            // a copy of a named value / part is charged first: its weight (one unit per nominal node)
            let g = GType::from_key(tk);
            let w = self.g9_weight(&g, "pruv_c", "&mut pruv_budget");
            if w == "0i128" {
                return Ok(format!("::std::clone::Clone::clone({})", self.cx(e)?));
            }
            for n in nominals_in(&g) {
                self.need_size.insert(n);
            }
            let r = self.cx(e)?;
            return Ok(format!(
                "({{ let pruv_c: &{} = {}; let _ = {}; ::std::clone::Clone::clone(pruv_c) }})",
                rty(tk, false),
                r,
                w
            ));
        }
        // P7-1 B: a fixed-length array field is a plain copy at code width (it adds nothing to the size)
        if fixed_key(tk).is_some() {
            return match e {
                Expr::Var(_) => self.c(e),
                Expr::FieldAccess(_) | Expr::VariantField(_) => {
                    Ok(format!("::std::clone::Clone::clone({})", self.cx(e)?))
                }
                _ => Err(self.g9_unsupported(
                    e,
                    "this expression as a constructor field of an aggregate operand",
                )),
            };
        }
        if is_array_name(tk) {
            let a = self.carr(e)?;
            // the buffer expression is evaluated once: bound, charged by its length, then copied
            return Ok(format!(
                "({{ let pruv_b: &[_] = {}; {} pruv_b.to_vec() }})",
                a,
                g9_charge("pruv_b.len()")
            ));
        }
        if tk == "str" {
            let a = self.carr(e)?;
            return Ok(format!(
                "({{ let pruv_b: &str = {}; {} pruv_b.to_owned() }})",
                a,
                g9_charge("pruv_b.len()")
            ));
        }
        Err(self.g9_unsupported(
            e,
            "this expression as a constructor field of an aggregate operand",
        ))
    }

    /// `e` reads a part of a REAL (extended) value through references (cx): a variant_field of an extended value, or a
    /// field path below one (Python `g9_real_path`)
    fn g9_real_path(&self, e: &Expr) -> bool {
        match e {
            Expr::VariantField(x) => {
                self.is_ext(expr_ty(&x.value).as_deref()) || self.g9_real_path(&x.value)
            }
            Expr::FieldAccess(x) => {
                self.is_ext(expr_ty(&x.base).as_deref()) || self.g9_real_path(&x.base)
            }
            Expr::Index(x) => expr_ty(&x.array)
                .as_deref()
                .is_some_and(|t| t.starts_with("vecdeque<")),
            _ => false,
        }
    }

    /// contract value of type `ty` from `reference` (a Rust expression of type `&R(ty)`). A value holding nominal parts is
    /// converted whole, so the conversion is charged to the shared budget first: one unit per nominal node visited
    /// (Python `g9_metered`).
    fn g9_metered(&mut self, ty: &str, reference: &str) -> R<String> {
        let g = GType::from_key(ty);
        let noms = nominals_in(&g);
        if noms.is_empty() {
            return try_conv(ty, &format!("(*{})", reference));
        }
        for n in noms {
            self.need_size.insert(n);
        }
        let w = self.g9_weight(&g, "pruv_m", "&mut pruv_budget");
        Ok(format!(
            "({{ let pruv_m: &{} = {}; let _ = {}; {} }})",
            rty(ty, false),
            reference,
            w,
            try_conv(ty, "(*pruv_m)")?
        ))
    }

    // Contracts see Vec<String> for both representations. A view slot already holds &str.
    fn text_slot_suffix(&self, array: &Expr) -> &'static str {
        let name = match array {
            Expr::Var(v) => Some(&v.name),
            Expr::Call(c) => c.old.as_ref().map(|(name, _)| name),
            _ => None,
        };
        if name.is_some_and(|n| self.view_lists.contains(n)) {
            ""
        } else {
            ".as_str()"
        }
    }

    fn ctext_operand(&mut self, e: &Expr, bytes: bool) -> R<String> {
        let value = match e {
            Expr::Call(x) if x.name == "subview" => {
                let text = self.ctext_operand(arg(&x.args, 0)?, false)?;
                let lo = self.c(arg(&x.args, 1)?)?;
                let hi = self.c(arg(&x.args, 2)?)?;
                // Keep both endpoints mathematical until the range check. str::get also checks UTF-8 cuts.
                format!("{{ let (pruv_s, pruv_l, pruv_h): (&str, i128, i128) = ({text}, {lo}, {hi}); \
                    if pruv_l < 0 || pruv_l > pruv_h || pruv_h > pruv_s.len() as i128 {{ pruv_ud(\"invalid subview range\") }} \
                    pruv_s.get(pruv_l as usize..pruv_h as usize).unwrap_or_else(|| pruv_ud(\"invalid subview boundary\")) }}")
            }
            Expr::StrLit(lit) => lit_str(&lit.value),
            Expr::Index(index) if expr_ty(&index.array).as_deref() == Some("vec<string>") => {
                let array = self.carr(&index.array)?;
                let i = self.c(&index.index)?;
                let suffix = self.text_slot_suffix(&index.array);
                format!("{{ let pruv_i = {i}; if pruv_i < 0 || pruv_i >= ({array}).len() as i128 {{ pruv_ud(\"vector index out of range\") }} ({array})[pruv_i as usize]{suffix} }}")
            }
            _ => self.carr(e)?,
        };
        Ok(match expr_ty(e).as_deref() {
            Some("array_u8") => format!("&({value})[..]"),
            _ if bytes => format!("({value}).as_bytes()"),
            Some("string" | "boxed_str") => {
                format!("::core::convert::AsRef::<str>::as_ref(&({value}))")
            }
            // a `take s: str` parameter is an owned String in Rust
            Some("str") if matches!(e, Expr::Var(v) if self.take_params.contains(&v.name)) => {
                format!("::core::convert::AsRef::<str>::as_ref(&({value}))")
            }
            _ => value,
        })
    }

    // Vector and extended option parameters have native storage. Restrict
    // nested option reads to that path so other conversions remain metered.
    fn contract_record_base(&self, e: &Expr) -> bool {
        match e {
            Expr::Index(i) => matches!(&*i.array, Expr::Var(v)
                if v.ty.as_deref().is_some_and(|t| t.starts_with("vec<"))
                && self.params.contains(&v.name) && !self.bound.contains(&v.name)),
            Expr::Call(c) if c.name == "some_val" && self.is_ext_decl(c.ty.as_deref()) => match c
                .args
                .as_slice()
            {
                [Expr::FieldAccess(f)] => self.contract_record_base(&f.base),
                [Expr::Var(v)] => self.params.contains(&v.name) && !self.bound.contains(&v.name),
                _ => false,
            },
            _ => false,
        }
    }

    /// GAPFIX-14b S7: an operand that is only borrowed (`is_some`, `is_ok`, the String payload of `some_val` /
    /// `ok_val`): a parameter whose contract value is a plain `.clone()` of it is read in place, no copy
    fn c_borrowed(&mut self, e: &Expr) -> R<String> {
        // An optional owned text field has the same representation in contracts.
        // Borrow only for tag and text reads. Keep mirrors and metered conversions
        // for other payloads, and evaluate non-parameter expressions as before.
        if let Expr::FieldAccess(x) = e {
            if self.contract_record_base(&x.base)
                && x.ty
                    .as_deref()
                    .and_then(crate::llvmgen::host_option_payload)
                    .is_some_and(|t| t == "string" || self.is_ext_decl(Some(t)))
            {
                return self.cx(e);
            }
            if matches!(
                x.ty.as_deref(),
                Some("option<string>" | "option<boxed_str>")
            ) && matches!(&*x.base, Expr::Var(v) if self.is_ext(v.ty.as_deref())
                    && self.params.contains(&v.name) && !self.bound.contains(&v.name))
            {
                return self.cx(e);
            }
        }
        if let Expr::Var(v) = e {
            let tn = v.ty.as_deref().map(key_name).unwrap_or("");
            // audit C4: the tag and the String payload read the parameter itself, whatever its error type
            if matches!(tn, "option" | "result")
                && self.params.contains(&v.name)
                && !self.bound.iter().any(|b| b == &v.name)
            {
                return Ok(if self.inouts.contains(&v.name) {
                    format!("(*{})", v.name)
                } else {
                    v.name.clone()
                });
            }
        }
        self.c(e)
    }

    fn entry_cmp(&self, x: &Binary) -> Option<String> {
        let param = |n: &str| self.params.contains(n) && !self.bound.iter().any(|b| b == n);
        if let Some((base, field, w, n, reverse)) = entry_field_cmp(x).filter(|p| param(p.0)) {
            // A pointer-sized field compared with a literal beyond 32 bits compares at 64 bits (wasm32).
            let (value, ty) = match w.name {
                "usize" if large_size_literal("usize", &n.to_string()) => {
                    (format!("({base}.{field} as u64)"), "u64")
                }
                "isize" if large_size_literal("isize", &n.to_string()) => {
                    (format!("({base}.{field} as i64)"), "i64")
                }
                t => (format!("{base}.{field}"), t),
            };
            let lit = format!("({n}{ty})");
            return Some(if reverse {
                format!("({lit} {} {value})", x.op)
            } else {
                format!("({value} {} {lit})", x.op)
            });
        }
        let plan = entry_cmp(x, param)?;
        let ty = if plan.signed { "i64" } else { "u64" };
        let leaf = |v: EntryLeaf| match v {
            EntryLeaf::Lit(n) if n < 0 => format!("({n}{ty})"),
            EntryLeaf::Lit(n) => format!("{n}{ty}"),
            EntryLeaf::Len(n) => format!("({n}.len() as {ty})"),
            EntryLeaf::Param(n, w) => {
                let name = if self.inouts.contains(n) {
                    format!("(*{n})")
                } else {
                    n.to_string()
                };
                if w.name == ty {
                    name
                } else {
                    format!("({name} as {ty})")
                }
            }
        };
        let mut prefix = String::new();
        let mut flags = Vec::new();
        let mut operand = |v: EntryOperand| {
            let mut value = leaf(v.first);
            for (add, rhs, check) in v.steps {
                let rhs = leaf(rhs);
                if check {
                    let op = if add {
                        "overflowing_add"
                    } else {
                        "overflowing_sub"
                    };
                    let i = flags.len();
                    prefix.push_str(&format!(
                        "let (pruv_v{i}, pruv_o{i}) = {value}.{op}({rhs}); "
                    ));
                    flags.push(format!("pruv_o{i}"));
                    value = format!("pruv_v{i}");
                } else {
                    value = format!("({value} {} {rhs})", if add { "+" } else { "-" });
                }
            }
            value
        };
        let cmp = format!("({} {} {})", operand(plan.left), x.op, operand(plan.right));
        Some(match plan.on_overflow {
            None => cmp,
            Some(true) => format!("({{ {prefix}{} || {cmp} }})", flags.join(" || ")),
            Some(false) => format!("({{ {prefix}!({}) && {cmp} }})", flags.join(" || ")),
        })
    }

    fn c(&mut self, e: &Expr) -> R<String> {
        match e {
            Expr::Call(c)
                if c.old
                    .as_ref()
                    .is_some_and(|(_, i)| self.vars.contains_key(&format!("pruv_old_{i}"))) =>
            {
                let (_, i) = c.old.as_ref().unwrap();
                try_conv(c.ty.as_deref().unwrap_or("i64"), &format!("pruv_old_{i}"))
            }
            Expr::Spent(_) => {
                Err("cost_unavailable: Stage 5 cost verification is not implemented yet".into())
            }
            Expr::IntLit(x) if x.ty.as_deref() == Some("f64") => {
                if let crate::ast::LitKind::Const(name) = &x.kind {
                    Ok(name.clone())
                } else {
                    Ok(format!("({}_f64)", x.value))
                }
            }
            Expr::IntLit(x) => Ok(if x.value.starts_with('-') {
                format!("({}i128)", x.value)
            } else {
                format!("{}i128", x.value)
            }),
            Expr::BoolLit(x) => Ok((if x.value { "true" } else { "false" }).to_string()),
            Expr::StrLit(x) if x.empty => Ok("&[]".to_string()), // R-6g9-3: the static empty view
            Expr::StrLit(x) => {
                let literal = lit_str(&x.value);
                Ok(if x.ty.as_deref() == Some("array_u8") {
                    format!("({literal}).as_bytes()")
                } else {
                    literal
                })
            }
            Expr::Var(x) => {
                if self.bound.iter().any(|b| b == &x.name) {
                    return Ok(x.name.clone());
                }
                if self.is_ext(x.ty.as_deref()) {
                    // G9: an extended value is only an operand of size / == / is_variant / field access
                    return Err(self.g9_unsupported(
                        e,
                        &format!("the extended value {} as a plain operand", x.name),
                    ));
                }
                if let Some(ty) = &x.ty {
                    if self.cp.is_some() && is_user_key(ty) && self.params.contains(&x.name) {
                        if let Some(cp) = self.cp.as_mut() {
                            cp.insert(x.name.clone(), ty.clone());
                        }
                        return Ok(format!("pruv_cp_{}", x.name));
                    }
                }
                let t = x.ty.as_deref().unwrap_or("i64");
                let tn = key_name(t);
                let name = if self.inouts.contains(&x.name)
                    && (crate::intwidth::of(tn).is_some() || tn == "bool" || self.plain_record(t))
                {
                    format!("(*{})", x.name)
                } else {
                    x.name.clone()
                };
                if crate::intwidth::of(tn).is_some()
                    || tn == "option"
                    || tn == "result"
                    || is_user_key(t)
                {
                    return try_conv(t, &name);
                }
                Ok(name)
            }
            Expr::Unary(x) => {
                if matches!(x.op.as_str(), "!" | "~") {
                    Ok(format!("(!{})", self.c(&x.operand)?))
                } else if expr_ty(&x.operand).as_deref() == Some("f64") {
                    Ok(format!("(-{})", self.c(&x.operand)?))
                } else {
                    Ok(format!("pruv_cneg({})", self.c(&x.operand)?))
                }
            }
            Expr::Binary(x) => {
                if let Some((call, op)) = str_cmp_zero(x) {
                    let bytes = byte_comparison(call);
                    let a = self.ctext_operand(arg(&call.args, 0)?, bytes)?;
                    let b = self.ctext_operand(arg(&call.args, 1)?, bytes)?;
                    return Ok(format!("({a} {op} {b})"));
                }
                let op = x.op.as_str();
                if (op == "==" || op == "!=") && self.is_ext(expr_ty(&x.left).as_deref()) {
                    // G9: structural equality of buffer-free extended aggregates, visited lazily on the real values;
                    // every visited node pair costs one budget unit; only the active variant's fields are compared
                    let tn = key_name(expr_ty(&x.left).as_deref().unwrap_or("")).to_string();
                    self.need_eq.insert(tn.clone());
                    let l = self.cx(&x.left)?;
                    let r = self.cx(&x.right)?;
                    let code = format!("pruv_ceq__{}({}, {}, &mut pruv_budget)", tn, l, r);
                    return Ok(if op == "==" {
                        code
                    } else {
                        format!("(!{})", code)
                    });
                }
                if matches!(op, "<" | "<=" | ">" | ">=" | "==" | "!=") && self.cp.is_some() {
                    if let Some(cmp) = self.entry_cmp(x) {
                        return Ok(cmp);
                    }
                }
                if op == "==>" {
                    let l = self.c(&x.left)?;
                    let r = self.c(&x.right)?;
                    return Ok(format!("(!{} || {})", l, r));
                }
                let l = self.c(&x.left)?;
                let r = self.c(&x.right)?;
                if expr_ty(&x.left).as_deref() == Some("f64") {
                    // P18a: IEEE f64 operators, no i128 widening and no overflow
                    return Ok(format!("({} {} {})", l, op, r));
                }
                if let Some(w) =
                    x.ty.as_deref()
                        .and_then(crate::intwidth::native_bit_width)
                        .filter(|_| contract_op_name(op).is_some())
                {
                    let ty = w.name;
                    // usize and isize operate at 64 bits on every target (LLVM does too), never at 32 bits.
                    let rty = match ty {
                        "usize" => "u64",
                        "isize" => "i64",
                        t => t,
                    };
                    let (min, max, bits) = (w.min, w.max, w.bits);
                    let right = if matches!(op, "<<" | ">>") {
                        format!("if b < 0 || b >= {bits} {{ pruv_ud(\"shift count outside 0..{bits} in {op}\") }}")
                    } else {
                        format!("if b < {min} || b > {max} {{ pruv_ud(\"argument outside {ty} in {op}\") }}")
                    };
                    return Ok(format!("{{ let (a, b): (i128, i128) = ({l}, {r}); if a < {min} || a > {max} {{ pruv_ud(\"argument outside {ty} in {op}\") }} {right} ((a as {rty}) {op} (b as {rty})) as i128 }}"));
                }
                if contract_op_name(op).is_some() && x.ty.as_deref() == Some("u64") {
                    // SD-LANG-4 (R-6p-20): the low 64 bits as the proof's int2bv(64); `<<` drops high bits as bvshl
                    if matches!(op, "<<" | ">>") {
                        return Ok(format!("{{ let pruv_k: i128 = {r}; if pruv_k < 0 || pruv_k >= 64 {{ pruv_ud(\"shift count outside 0..64 in {op}\") }} ((({l}) as u64) {op} (pruv_k as u32)) as i128 }}"));
                    }
                    return Ok(format!("((({l}) as u64) {op} (({r}) as u64)) as i128"));
                }
                if let Some(name) = contract_op_name(op) {
                    self.need_bits.insert(op.to_string());
                    return Ok(format!("pruv_c{}_op({}, {})", name, l, r));
                }
                if matches!(op, "@div" | "@rem") {
                    let method = if op == "@div" {
                        "checked_div"
                    } else {
                        "checked_rem"
                    };
                    let ty = x.ty.as_deref().ok_or("missing signed division type")?;
                    return Ok(format!("{{ let (pruv_l, pruv_r): (i128, i128) = ({l}, {r}); {ty}::try_from(pruv_l).ok().and_then(|a| {ty}::try_from(pruv_r).ok().and_then(|b| a.{method}(b))).unwrap_or_else(|| pruv_ud(\"division outside domain\")) as i128 }}"));
                }
                if let Some(f) = contract_arith(op) {
                    return Ok(format!("{}({}, {})", f, l, r));
                }
                Ok(format!("({} {} {})", l, op, r))
            }
            Expr::Index(x) => {
                let aty = expr_ty(&x.array).as_deref();
                if aty.is_some_and(|t| t.starts_with("vecdeque<")) {
                    let ty =
                        x.ty.as_deref()
                            .ok_or_else(|| "codegen: deque index without a type".to_string())?;
                    let ptr = self.cx(e)?;
                    return self.g9_metered(ty, &ptr);
                }
                let a = self.carr(&x.array)?;
                let i = self.c(&x.index)?;
                if aty.map_or(false, |t| key_name(t) == "vec") {
                    // G6: checked read of a vector element
                    let et =
                        x.ty.as_deref()
                            .ok_or_else(|| "codegen: vector index without a type".to_string())?;
                    if et == "boxed_str" {
                        return Ok(format!(
                            "({{ let pruv_i: i128 = {i}; if pruv_i >= 0 && pruv_i < ({a}.len() as i128) {{ &*({a})[pruv_i as usize] }} else {{ pruv_ud(\"vector index out of range\") }} }})"
                        ));
                    }
                    if matches!(et, "str" | "string") {
                        // LMAPEI-C3 (R-6-6): a text element is read in place as a `&str` (no copy)
                        let suffix = self.text_slot_suffix(&x.array);
                        return Ok(format!(
                            "({{ let pruv_i: i128 = {}; if pruv_i >= 0 && pruv_i < ({}.len() as i128) {{ {}[pruv_i as usize]{suffix} }} else {{ pruv_ud(\"vector index out of range\") }} }})",
                            i, a, a
                        ));
                    }
                    return Ok(format!(
                        "({{ let pruv_i: i128 = {}; if pruv_i >= 0 && pruv_i < ({}.len() as i128) {{ let pruv_x: {} = {}[pruv_i as usize]; {} }} else {{ pruv_ud(\"vector index out of range\") }} }})",
                        i,
                        a,
                        rty(et, false),
                        a,
                        try_conv(et, "pruv_x")?
                    ));
                }
                if let Some(et) = aty.and_then(direct_elem) {
                    // P7-1 B: a fixed-length array read in a runtime contract, through a shared borrow
                    if let Some(fields) = crate::gtype::tuple_components(&et.name) {
                        let values = fields
                            .iter()
                            .enumerate()
                            .map(|(k, ty)| try_conv(ty, &format!("pruv_row.{k}")))
                            .collect::<R<Vec<_>>>()?
                            .join(", ");
                        return Ok(format!("{{ let pruv_a = &({a}); let pruv_i: i128 = {i}; if pruv_i >= 0 && pruv_i < pruv_a.len() as i128 {{ let pruv_row = pruv_a[pruv_i as usize]; ({values}) }} else {{ pruv_ud(\"array index out of range\") }} }}"));
                    }
                    let conv = if matches!(et.name.as_str(), "bool" | "str" | "f64") {
                        ""
                    } else {
                        " as i128"
                    };
                    return Ok(format!("{{ let pruv_a = &({}); let pruv_i: i128 = {}; if pruv_i >= 0 && pruv_i < pruv_a.len() as i128 {{ pruv_a[pruv_i as usize]{} }} else {{ pruv_ud(\"array index out of range\") }} }}", a, i, conv));
                }
                if matches!(aty, Some("string" | "boxed_str")) {
                    // G6
                    return Ok(format!("pruv_cidx_str(&{}, {})", a, i));
                }
                if expr_ty(&x.array).as_deref() == Some("str") {
                    // G2 B2: split before reaching elem_of
                    return Ok(format!("pruv_cidx_str({}, {})", a, i));
                }
                if elem_of(&x.array) == "u8" {
                    self.need_cidx_u8 = true;
                    return Ok(format!("pruv_cidx_u8({}, {})", a, i));
                }
                if elem_of(&x.array) == "bool" {
                    // G2 A5
                    return Ok(format!("pruv_cidx_bool({}, {})", a, i));
                }
                if elem_of(&x.array) == "u16" || self.layout(&x.array) != "i64" {
                    return Ok(format!("{{ let pruv_a = {}; let pruv_i: i128 = {}; if pruv_i >= 0 && pruv_i < pruv_a.len() as i128 {{ pruv_a[pruv_i as usize] as i128 }} else {{ pruv_ud(\"array index out of range\") }} }}", a, i));
                }
                Ok(format!("pruv_cidx({}, {})", a, i))
            }
            Expr::Ctor(x) => {
                if let Some(g) = ctor_type(&x.ty).filter(|g| g.has_buffer_value()) {
                    // R-6e-31a (SD-LANG-7): an owned-buffer option built in a contract borrows its payload like the
                    // option mirror (`Option<&[T]>` / `Option<&Vec<T>>`); a typed `let` coerces `&X` through derefs
                    let oty = try_cty_g(&g)?;
                    if x.name == "None" {
                        return Ok(format!(
                            "{{ let pruv_n: {oty} = ::std::option::Option::None; pruv_n }}"
                        ));
                    }
                    let a = self
                        .c(x.arg
                            .as_deref()
                            .ok_or_else(|| "codegen: Some without payload".to_string())?)?;
                    let inner = oty
                        .strip_prefix("::std::option::Option<")
                        .and_then(|t| t.strip_suffix('>'))
                        .ok_or_else(|| "codegen: owned buffer option mirror".to_string())?
                        .to_string();
                    return Ok(format!(
                        "{{ let pruv_p: {inner} = &{a}; ::std::option::Option::Some(pruv_p) }}"
                    ));
                }
                if let Some(g) = ctor_type(&x.ty) {
                    // LB8: the Ok payload of Result<(), E> mirrors to ()
                    let cx = if g.args[0].name == "unit" && g.args[0].owner.is_none() {
                        "()".to_string()
                    } else {
                        try_cty_g(&g.args[0])?
                    };
                    if x.name == "None" {
                        return Ok(format!("None::<{}>", cx));
                    }
                    let a = match &x.arg {
                        Some(a) if g.ctor_owns_string(&x.name) => format!("{}.clone()", self.c(a)?),
                        Some(a) if x.name != "Err" && g.view_payload().is_some() => self.carr(a)?,
                        Some(a) => self.c(a)?,
                        None if x.name == "Ok" => "()".to_string(),
                        None => {
                            return Err(
                                "codegen: unsupported expression in requires: None".to_string()
                            )
                        }
                    };
                    if x.name == "Some" {
                        return Ok(format!("Some::<{}>({})", cx, a));
                    }
                    let ce = g
                        .result_error()
                        .map(try_cty_g)
                        .transpose()?
                        .unwrap_or_else(|| "i128".to_string());
                    return Ok(format!("{}::<{}, {}>({})", x.name, cx, ce, a));
                }
                if x.name == "None" {
                    return Ok("None::<i128>".to_string());
                }
                let ctor = match x.name.as_str() {
                    "Some" => "Some",
                    "Ok" => "Ok::<i128, i128>",
                    "Err" => "Err::<i128, i128>",
                    other => return Err(repr_str(other)),
                };
                match &x.arg {
                    Some(a) => Ok(format!("{}({})", ctor, self.c(a)?)),
                    None => Err("codegen: unsupported expression in requires: None".to_string()),
                }
            }
            Expr::Quant(_) => self.cquant(e),
            Expr::StructLit(x) => {
                // Evaluate in declaration order (Rust evaluates literal fields in the order written)
                let fs: Vec<FieldDecl> = k_fields(&self.table, &x.name, None)?.to_vec();
                let vals = init_map(&x.fields);
                let mut parts: Vec<String> = Vec::new();
                for f in &fs {
                    let v = init_value(&vals, &f.name)?;
                    parts.push(format!("{}: {}", f.name, self.cfixed_arg(v)?));
                }
                if let Some(t) = tuple_lit(&x.name, &fs, &parts) {
                    return Ok(t);
                }
                let body = parts.join(", ");
                if !fs.is_empty() {
                    Ok(format!("(pruv_contract__{} {{ {} }})", x.name, body))
                } else {
                    Ok(format!("(pruv_contract__{} {{}})", x.name))
                }
            }
            Expr::EnumCtor(x) => {
                let ctor = format!("pruv_contract__{}::{}", x.enum_name, x.variant);
                if x.args.is_empty() {
                    return Ok(ctor);
                }
                let mut parts: Vec<String> = Vec::new();
                for a in &x.args {
                    parts.push(self.cfixed_arg(a)?);
                }
                Ok(format!("{}({})", ctor, parts.join(", ")))
            }
            Expr::FieldAccess(x) => {
                if self.is_ext(expr_ty(&x.base).as_deref()) || self.g9_real_path(&x.base) {
                    // G9: a field of a real value (extended struct, or a part of one) is read from the original
                    // reference; only the field itself is converted (a nominal field is converted whole and charged)
                    let fty = expr_ty(e);
                    if self.is_ext(fty.as_deref())
                        || fty
                            .as_deref()
                            .map_or(false, |t| is_array_name(t) || t == "str")
                    {
                        return Err(self.g9_unsupported(
                            e,
                            &format!("the aggregate field {} as a plain operand", x.field),
                        ));
                    }
                    let t = fty
                        .as_deref()
                        .ok_or_else(|| "'NoneType' object has no attribute 'owner'".to_string())?;
                    if !nominals_in(&GType::from_key(t)).is_empty() {
                        let r = self.cx(e)?;
                        return self.g9_metered(t, &r);
                    }
                    let base = self.cx(&x.base)?;
                    return try_conv(t, &format!("({}).{}", base, x.field));
                }
                // R-6f-14: an integer or bool field of a plain struct parameter in an entry check is read from the
                // parameter itself; only that field is widened, not the whole struct through the i128 mirror copy
                if let (Expr::Var(v), Some(ft)) = (&*x.base, expr_ty(e)) {
                    let tn = key_name(&ft);
                    if self.cp.is_some()
                        && !self.bound.iter().any(|b| b == &v.name)
                        && self.params.contains(&v.name)
                        && v.ty.as_deref().is_some_and(is_user_key)
                        && (crate::intwidth::of(tn).is_some() || tn == "bool")
                    {
                        return try_conv(&ft, &format!("{}.{}", v.name, x.field));
                    }
                }
                Ok(format!("{}.{}", self.c(&x.base)?, x.field))
            }
            Expr::IsVariant(x) => {
                if self.is_ext(expr_ty(&x.value).as_deref()) || self.g9_real_path(&x.value) {
                    let v = self.cx(&x.value)?;
                    return Ok(format!(
                        "matches!({}, {}::{} {{ .. }})",
                        v, x.enum_name, x.variant
                    ));
                }
                Ok(format!(
                    "matches!({}, pruv_contract__{}::{} {{ .. }})",
                    self.c(&x.value)?,
                    x.enum_name,
                    x.variant
                ))
            }
            // G6 A0: `move` is checked but never lowered (the driver's A0 guard stops the program earlier)
            Expr::Move(_) => Err("G6 move reached the Rust generator".to_string()),
            // G5 A0: an inout marker is checked but never lowered (the driver's A0 guard stops the program earlier)
            Expr::InoutArg(_) => Err("G5 inout argument reached the Rust generator".to_string()),
            // P9a-3: Rust's own value `if`; only the chosen block runs
            Expr::Call(c) if crate::ast::ValueIf::matches(c) => Ok(format!(
                "(if {} {{ {} }} else {{ {} }})",
                self.c(&c.args[0])?,
                self.c(&c.args[1])?,
                self.c(&c.args[2])?
            )),
            Expr::Call(c) if crate::ast::ValueMatch::matches(c) => {
                // P9a-5: Rust's own value `match`; only the chosen arm runs
                let mut out = format!("(match {} {{", self.c(&c.args[0])?);
                for (a, v) in crate::ast::ValueMatch::arms(c)
                    .iter()
                    .zip(c.args[1..].iter())
                {
                    out.push_str(&format!(
                        " {} => {{ {} }},",
                        value_arm_pattern(a),
                        self.c(v)?
                    ));
                }
                out.push_str(" })");
                Ok(out)
            }
            Expr::VariantField(x)
                if self.is_ext(expr_ty(&x.value).as_deref()) || self.g9_real_path(&x.value) =>
            {
                let fty = expr_ty(e);
                if self.is_ext(fty.as_deref())
                    || fty
                        .as_deref()
                        .map_or(false, |t| is_array_name(t) || t == "str")
                {
                    return Err(self.g9_unsupported(
                        e,
                        &format!("the aggregate field {} as a plain operand", x.field),
                    ));
                }
                self.tmp += 1;
                let tmp = format!("pruv_e{}", self.tmp);
                let nfields = k_variant(&self.table, &x.enum_name, &x.variant)?
                    .fields
                    .len();
                let idx = k_field_index(&self.table, &x.enum_name, &x.field, Some(&x.variant))?;
                let pats = (0..nfields)
                    .map(|i| if i == idx { "pruv_f" } else { "_" })
                    .collect::<Vec<_>>()
                    .join(", ");
                let msg = format!(
                    "variant_field expected {}::{}.{}",
                    src_name(&x.enum_name),
                    x.variant,
                    x.field
                );
                let val = self.cx(&x.value)?;
                let t = fty
                    .as_deref()
                    .ok_or_else(|| "'NoneType' object has no attribute 'owner'".to_string())?;
                let cv = self.g9_metered(t, "pruv_f")?;
                Ok(format!(
                    "({{ let {tmp}: &{en} = {val}; match {tmp} {{ {en}::{v}({pats}) => {cv}, _ => pruv_ud({m}) }} }})",
                    tmp = tmp,
                    en = x.enum_name,
                    val = val,
                    v = x.variant,
                    pats = pats,
                    cv = cv,
                    m = rstr(&msg)
                ))
            }
            Expr::VariantField(x) => {
                self.tmp += 1;
                let tmp = format!("pruv_e{}", self.tmp);
                let cn = format!("pruv_contract__{}", x.enum_name);
                let nfields = k_variant(&self.table, &x.enum_name, &x.variant)?
                    .fields
                    .len();
                let idx = k_field_index(&self.table, &x.enum_name, &x.field, Some(&x.variant))?;
                let pats = (0..nfields)
                    .map(|i| if i == idx { "pruv_f" } else { "_" })
                    .collect::<Vec<_>>()
                    .join(", ");
                // G4: source-qualified in explicit mode
                let en = if self.explicit {
                    src_name(&x.enum_name)
                } else {
                    x.enum_name.clone()
                };
                let msg = format!("variant_field expected {}::{}.{}", en, x.variant, x.field);
                let val = self.c(&x.value)?;
                Ok(format!(
                    "({{ let {tmp}: {cn} = {val}; match {tmp} {{ {cn}::{v}({pats}) => pruv_f, _ => pruv_ud({m}) }} }})",
                    tmp = tmp,
                    cn = cn,
                    val = val,
                    v = x.variant,
                    pats = pats,
                    m = rstr(&msg)
                ))
            }
            Expr::Call(x) => {
                let n = x.name.as_str();
                let a = &x.args;
                if let Some(f) = self.fmap.get(n).copied().filter(|f| f.ens_sym) {
                    // R-6-2h (GAPFIX-14b S5): an ensures-symbol application runs F's verified body; opaque_inline put
                    // the argument ranges and F's requires in front of it as the undefined guard
                    let mut xs = Vec::new();
                    for (p, v) in f.params.iter().zip(a) {
                        xs.push(match p.ty.as_str() {
                            "bool" => self.c(v)?,
                            "str" => self.ctext_operand(v, false)?,
                            t if crate::intwidth::of(t).is_some() => {
                                format!("(({}) as {})", self.c(v)?, t)
                            }
                            t if crate::llvmgen::fieldless_enum(&self.table, t) => {
                                let value = self.c(v)?;
                                let Some(TypeDecl::Enum(en)) = self.table.decl(t) else {
                                    unreachable!()
                                };
                                let arms = en
                                    .variants
                                    .iter()
                                    .map(|variant| {
                                        let name = &variant.name;
                                        format!("pruv_contract__{t}::{name} => {t}::{name}")
                                    })
                                    .collect::<Vec<_>>()
                                    .join(", ");
                                format!("match {value} {{ {arms} }}")
                            }
                            "vec<string>" => format!("&({})", self.carr(v)?),
                            _ => format!("&({})[..]", self.carr(v)?),
                        });
                    }
                    // GAPFIX-14b3 audit: `self::` so a parameter named like F does not shadow the fn item
                    let call = format!("self::{}({})", self.callee(n), xs.join(", "));
                    return Ok(if f.ret == "bool" {
                        call
                    } else {
                        format!("(({}) as i128)", call)
                    });
                }
                if n == "f64_sat" {
                    let t = x.ty.as_deref().ok_or("missing f64_sat result type")?;
                    return Ok(format!("({} as {t} as i128)", self.c(arg(a, 0)?)?));
                }
                if f64_method(n, &[]).is_some() {
                    let xs = f64_args(n, a, |s| self.c(s))?;
                    if n == "f64" {
                        let w = expr_ty(arg(a, 0)?)
                            .as_deref()
                            .and_then(crate::intwidth::of)
                            .unwrap_or(&crate::intwidth::I64);
                        return Ok(format!("({{ let pruv_cv: i128 = {}; if pruv_cv < ({}i128) || pruv_cv > ({}i128) {{ pruv_ud({}) }} pruv_cv as f64 }})",
                            xs[0], w.min, w.max, rstr("f64 cast operand outside its integer range")));
                    }
                    if n == "f64_to_bits" {
                        // SD-LANG-4: the u64 pattern as a contract integer
                        return Ok(format!(
                            "(({}).to_bits() as i128)",
                            xs.first().cloned().unwrap_or_default()
                        ));
                    }
                    if n == "f64_from_bits" {
                        // SD-LANG-3 audit: contract integers are i128; the low 64 bits, as the proof's int2bv(64)
                        return Ok(format!(
                            "f64::from_bits(({}) as u64)",
                            xs.first().cloned().unwrap_or_default()
                        ));
                    }
                    return Ok(f64_method(n, &xs).unwrap_or_default());
                }
                if let Some(target) = crate::intwidth::of(n) {
                    // Widening casts preserve the mathematical integer used in contracts.
                    let a0 = arg(a, 0)?;
                    let v = self.c(a0)?;
                    let source = expr_ty(a0)
                        .as_deref()
                        .and_then(crate::intwidth::of)
                        .unwrap_or(&crate::intwidth::I64);
                    if !source.fits_in(target) && !(source.bits == 64 && target.bits == 64) {
                        // R-6p-5f (GAPFIX-14b S1f): a narrowing cast keeps the value and is undefined outside the target
                        return Ok(format!("({{ let pruv_cv: i128 = {v}; if pruv_cv < ({lo}i128) || pruv_cv > ({hi}i128) {{ pruv_ud({m}) }} pruv_cv }})",
                            lo = target.min, hi = target.max, m = rstr(&format!("{} cast outside its range", target.name))));
                    }
                    return Ok(v);
                }
                if n == "div_euclid" || n == "rem_euclid" {
                    // R-6-2e (GAPFIX-14b S1c): contract `/` and `%` are already the Euclidean operations
                    let f = if n == "div_euclid" {
                        "pruv_cdiv"
                    } else {
                        "pruv_crem"
                    };
                    return Ok(format!(
                        "{}({}, {})",
                        f,
                        self.c(arg(a, 0)?)?,
                        self.c(arg(a, 1)?)?
                    ));
                }
                if n == "len" {
                    if let Expr::Call(old) = arg(a, 0)? {
                        if let Some((_, i)) = &old.old {
                            let length = format!("pruv_old_len_{i}");
                            if self.vars.contains_key(&length) {
                                return Ok(format!("({length} as i128)"));
                            }
                        }
                    }
                    return Ok(format!("({}.len() as i128)", self.carr(arg(a, 0)?)?));
                }
                if n == "sorted" {
                    // P19 (R-6z2-1): a[i] <= a[j] for i <= j, checked on adjacent pairs
                    return Ok(format!(
                        "({}.windows(2).all(|pruv_w| pruv_w[0] <= pruv_w[1]))",
                        self.carr(arg(a, 0)?)?
                    ));
                }
                if n == "size" {
                    // G9: structural size on the real value, checked i128 additions, one budget unit per node visited
                    let a0 = arg(a, 0)?;
                    let tn =
                        key_name(expr_ty(a0).as_deref().ok_or_else(|| {
                            "'NoneType' object has no attribute 'name'".to_string()
                        })?)
                        .to_string();
                    self.need_size.insert(tn.clone());
                    let v = self.cx(a0)?;
                    return Ok(format!("pruv_csize__{}({}, &mut pruv_budget)", tn, v));
                }
                if matches!(n, "file_ok" | "file_readable" | "file_writable") {
                    return Ok(format!("({}).{}", self.c(arg(a, 0)?)?, &n[5..]));
                }
                if n == "file_size" {
                    return Ok(format!("(({}).buf.len() as i128)", self.c(arg(a, 0)?)?));
                }
                if n == "file_byte" {
                    return Ok(format!(
                        "pruv_cidx_u8(&({}).buf, {})",
                        self.c(arg(a, 0)?)?,
                        self.c(arg(a, 1)?)?
                    ));
                }
                // G10 proc A2: observers over the public state of the handle (never the OS or the queues)
                if n == "ev_ok" {
                    return Ok(format!("(({}).error == 0)", self.c(arg(a, 0)?)?));
                }
                if n == "ev_error" {
                    return Ok(format!("((({}).error) as i128)", self.c(arg(a, 0)?)?));
                }
                if n == "ev_cap" {
                    return Ok(format!(
                        "((({}).public.len() as i64) as i128)",
                        self.c(arg(a, 0)?)?
                    ));
                }
                if n == "ev_count" {
                    return Ok(format!(
                        "((({}).public.iter().filter(|p|p.kind!=0).count() as i64) as i128)",
                        self.c(arg(a, 0)?)?
                    ));
                }
                if n == "ev_last" {
                    return Ok(format!("((({}).last) as i128)", self.c(arg(a, 0)?)?));
                }
                if n == "ev_event_slot" {
                    return Ok(format!("((({}).event_slot) as i128)", self.c(arg(a, 0)?)?));
                }
                if n == "ev_event_kind" {
                    return Ok(format!("((({}).event_kind) as i128)", self.c(arg(a, 0)?)?));
                }
                if n == "ev_size" {
                    return Ok(format!(
                        "((({}).buf.len() as i64) as i128)",
                        self.c(arg(a, 0)?)?
                    ));
                }
                if n == "ev_exit" {
                    return Ok(format!("((({}).exit) as i128)", self.c(arg(a, 0)?)?));
                }
                if n == "ev_now_ms" {
                    return Ok(format!("((({}).now) as i128)", self.c(arg(a, 0)?)?));
                }
                if n == "ev_kind" {
                    return Ok(format!(
                        "(({}).public[pruv_cev_slot(&({}), {})].kind as i128)",
                        self.c(arg(a, 0)?)?,
                        self.c(arg(a, 0)?)?,
                        self.c(arg(a, 1)?)?
                    ));
                }
                if n == "ev_eof" {
                    return Ok(format!(
                        "({}).public[pruv_cev_slot(&({}), {})].eof",
                        self.c(arg(a, 0)?)?,
                        self.c(arg(a, 0)?)?,
                        self.c(arg(a, 1)?)?
                    ));
                }
                if n == "ev_write_open" {
                    return Ok(format!(
                        "({}).public[pruv_cev_slot(&({}), {})].open",
                        self.c(arg(a, 0)?)?,
                        self.c(arg(a, 0)?)?,
                        self.c(arg(a, 1)?)?
                    ));
                }
                if n == "ev_byte" {
                    return Ok(format!(
                        "(pruv_cidx_u8(&({}).buf, {}) as i128)",
                        self.c(arg(a, 0)?)?,
                        self.c(arg(a, 1)?)?
                    ));
                }
                if n == "proc_ok" {
                    return Ok(format!("(({}).error == 0)", self.c(arg(a, 0)?)?));
                }
                if n == "proc_error" {
                    return Ok(format!("(({}).error as i128)", self.c(arg(a, 0)?)?));
                }
                if n == "proc_stdin_open" {
                    return Ok(format!("({}).stdin_open", self.c(arg(a, 0)?)?));
                }
                if n == "proc_args_len" {
                    return Ok(format!("(({}).args.len() as i128)", self.c(arg(a, 0)?)?));
                }
                if n == "proc_eof" {
                    return Ok(format!(
                        "pruv_cproc_eof(&({}), {})",
                        self.c(arg(a, 0)?)?,
                        self.c(arg(a, 1)?)?
                    ));
                }
                if n == "proc_size" {
                    return Ok(format!(
                        "(pruv_cproc_buf(&({}), {}).len() as i128)",
                        self.c(arg(a, 0)?)?,
                        self.c(arg(a, 1)?)?
                    ));
                }
                if n == "proc_byte" {
                    return Ok(format!(
                        "pruv_cproc_byte(&({}), {}, {})",
                        self.c(arg(a, 0)?)?,
                        self.c(arg(a, 1)?)?,
                        self.c(arg(a, 2)?)?
                    ));
                }
                // G10 net A2: observers over the public state of the handle (never the OS)
                if n == "net_ok" || n == "net_listener_ok" {
                    return Ok(format!("(({}).error == 0)", self.c(arg(a, 0)?)?));
                }
                if n == "net_error" || n == "net_listener_error" {
                    return Ok(format!("(({}).error as i128)", self.c(arg(a, 0)?)?));
                }
                if n == "net_write_open" {
                    return Ok(format!("({}).write_open", self.c(arg(a, 0)?)?));
                }
                if n == "net_eof" {
                    return Ok(format!("({}).eof", self.c(arg(a, 0)?)?));
                }
                if n == "net_size" {
                    return Ok(format!("(({}).buf.len() as i128)", self.c(arg(a, 0)?)?));
                }
                if n == "net_byte" {
                    return Ok(format!(
                        "pruv_cnet_byte(&({}), {})",
                        self.c(arg(a, 0)?)?,
                        self.c(arg(a, 1)?)?
                    ));
                }
                if n == "net_listener_port" {
                    return Ok(format!("(({}).port as i128)", self.c(arg(a, 0)?)?));
                }
                if n == "set_contains" {
                    let s = self.carr(arg(a, 0)?)?;
                    let k = arg(a, 1)?;
                    if crate::foreign_shim::inst_types(x).0[0] == GType::i64() {
                        return Ok(format!(
                            "i64::try_from({}).ok().is_some_and(|pruv_k| ({s}).contains(&pruv_k))",
                            self.c(k)?
                        ));
                    }
                    if expr_ty(k).as_deref() == Some("array_u8") {
                        return Ok(format!("({s}).contains(&({})[..])", self.carr(k)?));
                    }
                    // contract text: the key renders with the contract printer, borrowed like map_lookup
                    let key = self.carr(k)?;
                    let borrowed = if expr_ty(k).as_deref() == Some("boxed_str") {
                        format!("({key}).as_ref()")
                    } else if expr_ty(k).as_deref() == Some("string")
                        || matches!(k, Expr::FieldAccess(_) | Expr::VariantField(_))
                    {
                        format!("{key}.as_str()")
                    } else {
                        key
                    };
                    return Ok(format!("({s}).contains({borrowed})"));
                }
                if n == "map_contains" {
                    // LGSET1-F1: contract text of the membership test, keys rendered as for set_contains
                    let m0 = self.carr(arg(a, 0)?)?;
                    let k = arg(a, 1)?;
                    let kt = crate::foreign_shim::inst_types(x).0[0].clone();
                    if kt == GType::i64() {
                        return Ok(format!("i64::try_from({}).ok().is_some_and(|pruv_k| ({m0}).contains_key(&pruv_k))", self.c(k)?));
                    }
                    if kt == GType::array_u8() {
                        return Ok(format!("({m0}).contains_key(&({})[..])", self.carr(k)?));
                    }
                    if kt.is_owned_text() {
                        let key = self.carr(k)?;
                        let borrowed = if expr_ty(k).as_deref() == Some("boxed_str") {
                            format!("({key}).as_ref()")
                        } else if expr_ty(k).as_deref() == Some("string")
                            || matches!(k, Expr::FieldAccess(_) | Expr::VariantField(_))
                        {
                            // a field may be an owned String or a borrowed `ref str` (&str): coerce both to &str
                            format!("::core::convert::AsRef::<str>::as_ref(&({key}))")
                        } else {
                            key
                        };
                        return Ok(format!("({m0}).contains_key({borrowed})"));
                    }
                    return Ok(format!("({m0}).contains_key(&({}))", self.c(k)?));
                }
                if n == "map_lookup" {
                    // G6: finite-map lookup, Option mirror of the stored value
                    let (kt, vt) = map_type_args(arg(a, 0)?)?;
                    let key_arg = arg(a, 1)?;
                    let text_key = kt.is_owned_text();
                    let key = if text_key || kt == GType::array_u8() {
                        self.carr(key_arg)?
                    } else {
                        self.c(key_arg)?
                    };
                    let m0 = self.carr(arg(a, 0)?)?;
                    let look = if kt == GType::i64() {
                        format!(
                            "i64::try_from({}).ok().and_then(|pruv_k| {}.get(&pruv_k).copied())",
                            key, m0
                        )
                    } else if kt == GType::array_u8() {
                        format!("{m0}.get(&({key})[..]).copied()")
                    } else if text_key {
                        let borrowed = if expr_ty(key_arg).as_deref() == Some("boxed_str") {
                            format!("({key}).as_ref()")
                        } else if expr_ty(key_arg).as_deref() == Some("string")
                            || matches!(key_arg, Expr::FieldAccess(_) | Expr::VariantField(_))
                        {
                            format!("{key}.as_str()")
                        } else {
                            key
                        };
                        let lookup = format!("{m0}.get({borrowed})");
                        if self.is_ext(Some(&vt.to_key())) {
                            return Ok(lookup);
                        }
                        format!("{lookup}.copied()")
                    } else {
                        format!("{}.get(&{}).copied()", m0, key)
                    };
                    return Ok(format!(
                        "({})",
                        try_conv_g(&mk_option(vt), &format!("({})", look))?
                    ));
                }
                if n == "map_updated" {
                    // G6: generated scan helper; shares the entry's iteration budget
                    let (kt, vt) = map_type_args(arg(a, 0)?)?;
                    let src: Vec<GType> = match x.inst.as_ref().and_then(|i| i.src_args.clone()) {
                        Some(s) => s,
                        None => crate::foreign_shim::inst_types(x).0,
                    };
                    let helper = self.fg_mut()?.map_updated_helper(&kt, &vt, &src)?;
                    let a0 = self.carr(arg(a, 0)?)?;
                    let a1 = self.carr(arg(a, 1)?)?;
                    let a2 = self.c(arg(a, 2)?)?;
                    let a3 = self.c(arg(a, 3)?)?;
                    return Ok(format!(
                        "{}(&{}, &{}, {}, {}, &mut pruv_budget)",
                        helper, a0, a1, a2, a3
                    ));
                }
                if n == "is_char_boundary" {
                    // G2 B2
                    let s0 = self.carr(arg(a, 0)?)?;
                    let i0 = self.c(arg(a, 1)?)?;
                    // `&` lets an owned `String` (a take parameter) and a `&str` both reach `&str`
                    return Ok(format!("pruv_cboundary(&({}), {})", s0, i0));
                }
                if matches!(n, "load_be" | "load_le") {
                    if n == "load_le" {
                        self.need_load_le = true;
                    } else {
                        self.need_load_be = true;
                    }
                    let nb = crate::check::word_width(arg(a, 2)?).unwrap_or(0);
                    let a0 = self.carr(arg(a, 0)?)?;
                    let a1 = self.c(arg(a, 1)?)?;
                    let a0 = if expr_ty(arg(a, 0)?).as_deref().and_then(fixed_key).is_some() {
                        format!("&{a0}[..]")
                    } else {
                        a0
                    };
                    let value = format!("pruv_c{n}({a0}, {a1}, {nb})");
                    return Ok(if x.ty.as_deref() == Some("u64") {
                        format!("({value} as u64 as i128)")
                    } else {
                        value
                    });
                }
                if n == "utf8_valid" {
                    return Ok(format!(
                        "::core::str::from_utf8({}).is_ok()",
                        self.carr(arg(a, 0)?)?
                    ));
                }
                if n == "utf8_valid_span" {
                    // LG26 (R-6b-3): the --no-verify requires check; false outside the range
                    let b = self.carr(arg(a, 0)?)?;
                    let lo = self.c(arg(a, 1)?)?;
                    let hi = self.c(arg(a, 2)?)?;
                    return Ok(format!(
                        "match (&{}, {}, {}) {{ (pruv_b, pruv_lo, pruv_hi) => pruv_lo >= 0 && pruv_lo <= pruv_hi && \
pruv_hi <= (pruv_b.len() as i128) && \
::core::str::from_utf8(&pruv_b[(pruv_lo as usize)..(pruv_hi as usize)]).is_ok() }}",
                        b, lo, hi
                    ));
                }
                if n == "eq_range" {
                    // R-6-2f (GAPFIX-14b S3): a[i..i+n] == b[j..j+n] in a run-time requires; outside the operands it is
                    // undefined, as the contract domain says
                    let bytes = |e: &Expr| {
                        matches!(
                            expr_ty(e).as_deref(),
                            Some("array_u8" | "str" | "string" | "boxed_str")
                        ) || matches!(e, Expr::StrLit(_))
                    };
                    // GAPFIX-14b audit B-02: a string literal operand is compared by its UTF-8 bytes
                    let mut bop = |g: &mut Self, e: &Expr| -> R<String> {
                        match e {
                            Expr::StrLit(x) if !x.empty => {
                                Ok(format!("({}).as_bytes()", lit_str(&x.value)))
                            }
                            _ => g.ctext_operand(e, true),
                        }
                    };
                    let (l, r) = if bytes(arg(a, 0)?) || bytes(arg(a, 2)?) {
                        (bop(self, arg(a, 0)?)?, bop(self, arg(a, 2)?)?)
                    } else {
                        (
                            format!("&({})[..]", self.carr(arg(a, 0)?)?),
                            format!("&({})[..]", self.carr(arg(a, 2)?)?),
                        )
                    };
                    let (i, j, m) = (
                        self.c(arg(a, 1)?)?,
                        self.c(arg(a, 3)?)?,
                        self.c(arg(a, 4)?)?,
                    );
                    return Ok(format!(
                        "match ({l}, {i}, {r}, {j}, {m}) {{ (pruv_a, pruv_i, pruv_b, pruv_j, pruv_n) => {{ \
if pruv_i < 0 || pruv_j < 0 || pruv_n < 0 || pruv_i > (pruv_a.len() as i128) - pruv_n || pruv_j > (pruv_b.len() as i128) - pruv_n \
{{ pruv_ud(\"eq_range outside its operands\") }} \
pruv_a[(pruv_i as usize)..((pruv_i + pruv_n) as usize)] == pruv_b[(pruv_j as usize)..((pruv_j + pruv_n) as usize)] }} }}"
                    ));
                }
                if matches!(n, "pruv_starts_with" | "pruv_ends_with") {
                    let lhs = self.ctext_operand(arg(a, 0)?, true)?;
                    let rhs = self.ctext_operand(arg(a, 1)?, true)?;
                    return Ok(format!("({lhs}).{}({rhs})", &n[5..]));
                }
                if matches!(n, "str_cmp" | "string_eq") {
                    let bytes = n == "string_eq" || byte_comparison(x);
                    let lhs = self.ctext_operand(arg(a, 0)?, bytes)?;
                    let rhs = self.ctext_operand(arg(a, 1)?, bytes)?;
                    return Ok(if n == "string_eq" {
                        format!("({lhs} == {rhs})")
                    } else {
                        format!("(({lhs}).cmp({rhs}) as i128)")
                    });
                }
                if bit_rust(n).is_some() {
                    // P2: i128 arguments checked inside i64 by the helper
                    self.need_bits.insert(n.to_string());
                    let a0 = self.c(arg(a, 0)?)?;
                    let a1 = self.c(arg(a, 1)?)?;
                    return Ok(format!("pruv_c{}({}, {})", n, a0, a1));
                }
                if n == "is_some" {
                    return Ok(format!("{}.is_some()", self.c_borrowed(arg(a, 0)?)?));
                }
                if n == "is_ok" {
                    return Ok(format!("{}.is_ok()", self.c_borrowed(arg(a, 0)?)?));
                }
                if n == "some_val" {
                    return Ok(format!(
                        "{}.unwrap_or_else(|| pruv_ud(\"some_val of None\"))",
                        self.c(arg(a, 0)?)?
                    ));
                }
                if n == "ok_val" {
                    return Ok(format!(
                        "{}.ok().unwrap_or_else(|| pruv_ud(\"ok_val of Err\"))",
                        self.c(arg(a, 0)?)?
                    ));
                }
                if n == "err_val" {
                    return Ok(format!(
                        "{}.err().unwrap_or_else(|| pruv_ud(\"err_val of Ok\"))",
                        self.c(arg(a, 0)?)?
                    ));
                }
                Err(format!(
                    "codegen: unsupported expression in requires: {:?}",
                    e
                ))
            }
        }
    }

    /// P3: a fast_forall body without branches (& and | instead of && and ||); array reads are unchecked because the
    /// prefilter guard has shown every read in bounds; j is the i64 loop counter holding var
    fn cfast(&mut self, e: &Expr, var: &str, j: &str) -> R<String> {
        match e {
            Expr::Unary(u) => Ok(format!("(!{})", self.cfast(&u.operand, var, j)?)),
            Expr::Binary(b) if b.op == "&&" || b.op == "||" || b.op == "==>" => {
                let l = self.cfast(&b.left, var, j)?;
                let r = self.cfast(&b.right, var, j)?;
                if b.op == "==>" {
                    return Ok(format!("((!{}) | {})", l, r));
                }
                Ok(format!(
                    "({} {} {})",
                    l,
                    if b.op == "&&" { "&" } else { "|" },
                    r
                ))
            }
            Expr::Binary(b) => {
                let l = self.cfast(&b.left, var, j)?;
                let r = self.cfast(&b.right, var, j)?;
                Ok(format!("({} {} {})", l, b.op, r))
            }
            Expr::Index(ix) => {
                let i = match &*ix.index {
                    Expr::Binary(b) => match &*b.right {
                        Expr::IntLit(l) => format!(
                            "({} {} {}) as usize",
                            j,
                            b.op,
                            l.value.parse::<i128>().map_err(|x| x.to_string())?
                        ),
                        _ => return Err("codegen: internal error: fast_forall index".to_string()),
                    },
                    _ => format!("{} as usize", j),
                };
                let name = match &*ix.array {
                    Expr::Var(v) => v.name.clone(),
                    _ => return Err("codegen: internal error: fast_forall array".to_string()),
                };
                Ok(format!(
                    "((unsafe {{ *{}.get_unchecked({}) }}) as i128)",
                    name, i
                ))
            }
            _ => self.c(e),
        }
    }

    fn cquant(&mut self, e: &Expr) -> R<String> {
        let q0 = match e {
            Expr::Quant(q) => q,
            other => {
                return Err(format!(
                    "codegen: unsupported expression in requires: {:?}",
                    other
                ))
            }
        };
        // A sorted requires is rewritten into its O(n) equivalent form (pruv-internal/notes/docs/M0_CONTRACTS.md C):
        // forall pruv_sk in 1..len(a): a[pruv_sk-1] <= a[pruv_sk]
        let owned: Quant;
        // Type of the original array variable: the ty of the Var argument of `len(a)` in e.hi
        let arr_ty0: Option<String> = match &*q0.hi {
            Expr::Call(c) => c.args.first().and_then(|x| expr_ty(x).clone()),
            _ => None,
        };
        // G2 B2: the sorted fast path is not used for str arrays (general path)
        // Float elements also take the general path: `a[i] <= a[i]` is false for NaN, so the adjacent form (which never
        // compares a one-element array) would let a NaN host input through (LLVM has the same exclusion)
        let float_elements = arr_ty0
            .as_deref()
            .is_some_and(|k| crate::gtype::GType::from_key(k).mentions_f64());
        let sorted = if arr_ty0.as_deref() == Some("str") || float_elements {
            None
        } else {
            match_sorted_requires(e)
        };
        let q: &Quant = match sorted {
            Some(arr) => {
                let (line, col) = (e.line(), e.col());
                let arr_ty: Option<String> = arr_ty0.clone();
                let var = |n: &str| {
                    Expr::Var(Var {
                        line,
                        col,
                        name: n.to_string(),
                        ty: None,
                    })
                };
                let one = Expr::IntLit(IntLit {
                    line,
                    col,
                    value: "1".to_string(),
                    ty: None,
                    kind: Default::default(),
                });
                let kv = var("pruv_sk");
                let idx = |ix: Expr| {
                    Expr::Index(Index {
                        line,
                        col,
                        array: Box::new(Expr::Var(Var {
                            line,
                            col,
                            name: arr.clone(),
                            ty: arr_ty.clone(),
                        })),
                        index: Box::new(ix),
                        ty: Some("i64".to_string()),
                    })
                };
                let prev = Expr::Binary(Binary {
                    line,
                    col,
                    op: "-".to_string(),
                    left: Box::new(kv.clone()),
                    right: Box::new(one.clone()),
                    ty: None,
                });
                let body = Expr::Binary(Binary {
                    line,
                    col,
                    op: "<=".to_string(),
                    left: Box::new(idx(prev)),
                    right: Box::new(idx(kv)),
                    ty: None,
                });
                owned = Quant {
                    line,
                    col,
                    kind: "forall".to_string(),
                    var: "pruv_sk".to_string(),
                    lo: Box::new(one),
                    hi: q0.hi.clone(),
                    body: Box::new(body),
                    ty: None,
                    triggers: Vec::new(),
                };
                &owned
            }
            None => q0,
        };
        self.tmp += 1;
        let n = self.tmp;
        let lo = self.c(&q.lo)?; // the bounds see only the outer scope
        let hi = self.c(&q.hi)?;
        self.bound.push(q.var.clone());
        let body = self.c(&q.body)?;
        self.bound.pop();
        let k = format!("pruv_k{}", n);
        let r = format!("pruv_r{}", n);
        let h = format!("pruv_hi{}", n);
        let head = format!(
            "{{ let pruv_lo{n}: i128 = {lo}; let {h}: i128 = {hi}; let mut {k}: i128 = pruv_lo{n}; ",
            n = n,
            lo = lo,
            h = h,
            hi = hi,
            k = k
        );
        let lp = format!(
            "while {k} < {h} {{ pruv_budget -= 1; if pruv_budget < 0 {{ pruv_ud(\"contract iteration budget exceeded\"); }} let {v}: i128 = {k}; ",
            k = k,
            h = h,
            v = q.var
        );
        let tail = format!("{} += 1; }} ", k);
        let kind = q.kind.as_str();
        // R-6f-14: the prefilter also takes `Vec<i64>` reads and negated literals (`-LIMIT` after constant inlining)
        let view = if self.verified {
            Some(fast_view(q))
        } else {
            None
        };
        let reads = match &view {
            Some(v) => {
                let me = &*self;
                let ok = |x: &Expr| me.layout(x) == "i64" || matches!(elem_of(x), "u8" | "u16");
                fast_forall(v, &ok)
            }
            None => None,
        };
        if let Some(reads) = reads {
            // P3: branch-free prefilter over the whole range (fast_forall); the scalar loop runs only when it fails
            let view = view.expect("fast view");
            self.bound.push(q.var.clone());
            let fb = self.cfast(&view.body, &q.var, &format!("pruv_j{}", n))?;
            self.bound.pop();
            let lo_ = format!("pruv_lo{}", n);
            let hi_ = h.clone();
            let off = |x: &str, c: i128| {
                if c == 0 {
                    x.to_string()
                } else {
                    format!("{} {} {}i128", x, if c > 0 { "+" } else { "-" }, c.abs())
                }
            };
            let mut guards = vec![
                format!("{} >= -9223372036854775808i128", lo_),
                format!("{} <= 9223372036854775807i128", hi_),
                format!("{} - {} <= (pruv_budget as i128)", hi_, lo_),
            ];
            for (a, c) in &reads {
                guards.push(format!("{} >= 0i128", off(&lo_, *c)));
                guards.push(format!("{} <= ({}.len() as i128)", off(&hi_, *c), a));
            }
            let fast = format!(
                "{{ let mut pruv_a{n} = true; let mut pruv_j{n}: i64 = {lo} as i64; let pruv_e{n}: i64 = {hi} as i64; \
                 while pruv_j{n} < pruv_e{n} {{ let {v}: i128 = pruv_j{n} as i128; pruv_a{n} &= {fb}; pruv_j{n} += 1; }} pruv_a{n} }}",
                n = n, lo = lo_, hi = hi_, v = q.var, fb = fb
            );
            return Ok(format!(
                "{head}let mut {r} = true; if !({lo} >= {hi} || ({g} && {fast})) {{ {lp}if !({body}) {{ {r} = false; break; }} {tail}\
                 }} else if {hi} > {lo} {{ let pruv_b = &mut pruv_budget; *pruv_b -= ({hi} - {lo}) as i64; }} {r} }}",
                head = head, r = r, lo = lo_, hi = hi_, g = guards.join(" && "), fast = fast, lp = lp, body = body, tail = tail
            ));
        }
        if kind == "forall" {
            return Ok(format!(
                "{}let mut {} = true; {}if !({}) {{ {} = false; break; }} {}{} }}",
                head, r, lp, body, r, tail, r
            ));
        }
        if kind == "exists" {
            return Ok(format!(
                "{}let mut {} = false; {}if {} {{ {} = true; break; }} {}{} }}",
                head, r, lp, body, r, tail, r
            ));
        }
        if kind == "sum" {
            return Ok(format!(
                "{}let mut {}: i128 = 0; {}{} = pruv_cadd({}, {}); {}{} }}",
                head, r, lp, r, r, body, tail, r
            ));
        }
        if kind == "count" {
            return Ok(format!(
                "{}let mut {}: i128 = 0; {}if {} {{ {} += 1; }} {}{} }}",
                head, r, lp, body, r, tail, r
            ));
        }
        // max / min
        let cmp = if kind == "max" { ">" } else { "<" };
        Ok(format!(
            "{head}let mut {r}: ::std::option::Option<i128> = None; {lp}let pruv_v: i128 = {body}; {r} = Some(match {r} {{ None => pruv_v, Some(pruv_a) => if pruv_v {cmp} pruv_a {{ pruv_v }} else {{ pruv_a }} }}); {tail}{r}.unwrap_or_else(|| pruv_ud(\"{kind} over an empty range\")) }}",
            head = head,
            r = r,
            lp = lp,
            body = body,
            cmp = cmp,
            tail = tail,
            kind = kind
        ))
    }

    // ---------- G9: generated contract helpers (size, structural equality) ----------

    /// Rust i128 expression for weight(value) (G9_SPEC 3); x names a variable of type `&R(t)`.
    /// Scalars, arrays and str weigh 0; a nominal value weighs its size; constructors weigh their active payload.
    /// `bud` is the budget argument expression (`pruv_budget` inside a helper, where it is a `&mut i64`).
    fn g9_weight(&self, t: &GType, x: &str, bud: &str) -> String {
        if let Some(elem) = self.vec_size_element(t) {
            return format!(
                "({x}).iter().fold(0i128, |pruv_sum, pruv_w| pruv_cadd(pruv_sum, pruv_csize__{}(pruv_w, {bud})))",
                elem.name,
            );
        }
        if is_optres(t) {
            let inner = self.g9_weight(&t.args[0], "pruv_w", bud);
            let error = t
                .result_error()
                .map_or_else(|| "0i128".to_string(), |e| self.g9_weight(e, "pruv_w", bud));
            if inner == "0i128" && error == "0i128" {
                return "0i128".to_string();
            }
            if t.name == "option" {
                return format!(
                    "match {} {{ ::std::option::Option::Some(pruv_w) => {}, ::std::option::Option::None => 0i128 }}",
                    x, inner
                );
            }
            let err_bind = if error == "0i128" { "_" } else { "pruv_w" };
            return format!(
                "match {} {{ ::std::result::Result::Ok(pruv_w) => {}, ::std::result::Result::Err({}) => {} }}",
                x, inner, err_bind, error
            );
        }
        if t.is_user_type() && !crate::intwidth::is_narrow(&t.name) {
            return format!("pruv_csize__{}({}, {})", t.name, x, bud);
        }
        "0i128".to_string()
    }

    /// equality has to walk into t (a nominal value, or Option / Result of one)
    fn g9_walks(&self, t: &GType) -> bool {
        if is_optres(t) {
            return t.args.iter().any(|a| self.g9_walks(a));
        }
        t.is_user_type() && !crate::intwidth::is_narrow(&t.name)
    }

    /// Rust bool expression: structural equality of the values behind the references x and y (type `&R(t)`)
    fn g9_eq(&self, t: &GType, x: &str, y: &str) -> String {
        if is_optres(t) && self.g9_walks(t) {
            let inner = self.g9_eq(&t.args[0], "pruv_p", "pruv_q");
            if t.name == "option" {
                return format!(
                    "(match ({}, {}) {{ (::std::option::Option::Some(pruv_p), ::std::option::Option::Some(pruv_q)) => {}, (::std::option::Option::None, ::std::option::Option::None) => true, _ => false }})",
                    x, y, inner
                );
            }
            let error = t.result_error().map_or_else(
                || "(*pruv_p == *pruv_q)".to_string(),
                |e| self.g9_eq(e, "pruv_p", "pruv_q"),
            );
            return format!(
                "(match ({}, {}) {{ (::std::result::Result::Ok(pruv_p), ::std::result::Result::Ok(pruv_q)) => {}, (::std::result::Result::Err(pruv_p), ::std::result::Result::Err(pruv_q)) => {}, _ => false }})",
                x, y, inner, error
            );
        }
        if t.is_user_type() && !crate::intwidth::is_narrow(&t.name) {
            return format!("pruv_ceq__{}({}, {}, pruv_budget)", t.name, x, y);
        }
        format!("(*{} == *{})", x, y)
    }

    fn vec_size_element<'t>(&self, ty: &'t GType) -> Option<&'t GType> {
        let ("vec", [elem]) = (ty.name.as_str(), ty.args.as_slice()) else {
            return None;
        };
        if ty.owner.is_some() || elem.owner.is_some() || !elem.args.is_empty() {
            return None;
        }
        // An element qualifies if a vector field inside its SCC refers to it.
        let group = self
            .prog
            .g9
            .as_ref()?
            .type_sccs
            .iter()
            .find(|scc| scc.contains(&elem.name))?;
        let key = ty.to_key();
        group
            .iter()
            .filter_map(|name| self.table.decl(name))
            .any(|d| d.all_fields().iter().any(|f| f.ty == key))
            .then_some(elem)
    }

    /// pruv_csize__Name: 1 + sum of the weights of the ACTIVE fields, one budget unit per call (= per node)
    fn g9_size_text(&self, d: &TypeDecl) -> String {
        let n = d.name();
        let mut lines: Vec<String> = vec![
            G9_HELPER_ALLOW.to_string(),
            format!(
                "fn pruv_csize__{}(v: &{}, pruv_budget: &mut i64) -> i128 {{",
                n,
                rty(n, false)
            ),
            "    pruv_g9_tick(pruv_budget);".to_string(),
        ];
        let unit = |fields: &[FieldDecl]| -> (Vec<String>, Vec<String>) {
            let mut binds: Vec<String> = Vec::new();
            let mut ws: Vec<String> = Vec::new();
            for (i, f) in fields.iter().enumerate() {
                let w = self.g9_weight(
                    &GType::from_key(&f.ty),
                    &format!("pruv_a{}", i),
                    "pruv_budget",
                );
                if w == "0i128" {
                    binds.push("_".to_string());
                } else {
                    binds.push(format!("pruv_a{}", i));
                    ws.push(w);
                }
            }
            (binds, ws)
        };
        // sequential accumulator statements (linear text, no nested pruv_cadd(pruv_cadd(..)..) chain)
        let stmts = |ws: &[String]| -> Vec<String> {
            let mut v: Vec<String> = vec!["let mut pruv_s: i128 = 1i128;".to_string()];
            for w in ws {
                v.push(format!("pruv_s = pruv_cadd(pruv_s, {});", w));
            }
            v
        };
        let fold = |ws: &[String]| -> String {
            match ws.len() {
                0 => "1i128".to_string(),
                1 => format!("pruv_cadd(1i128, {})", ws[0]),
                _ => format!("{{ {} pruv_s }}", stmts(ws).join(" ")),
            }
        };
        match d {
            TypeDecl::Struct(s) => {
                let (binds, ws) = unit(&s.fields);
                if !s.fields.is_empty() {
                    let parts: Vec<String> = s
                        .fields
                        .iter()
                        .zip(binds.iter())
                        .map(|(f, b)| format!("{}: {}", f.name, b))
                        .collect();
                    if crate::gtype::is_tuple_name(n) {
                        lines.push(format!("    let ({}) = v;", binds.join(", ")));
                    // P6: a native tuple
                    } else {
                        lines.push(format!("    let {} {{ {} }} = v;", n, parts.join(", ")));
                    }
                }
                if ws.len() >= 2 {
                    for x in stmts(&ws) {
                        lines.push(format!("    {}", x));
                    }
                    lines.push("    pruv_s".to_string());
                } else {
                    lines.push(format!("    {}", fold(&ws)));
                }
            }
            TypeDecl::Enum(en) => {
                lines.push("    match v {".to_string());
                for v in &en.variants {
                    if v.fields.is_empty() {
                        lines.push(format!("        {}::{} => 1i128,", n, v.name));
                        continue;
                    }
                    let (binds, ws) = unit(&v.fields);
                    lines.push(format!(
                        "        {}::{}({}) => {},",
                        n,
                        v.name,
                        binds.join(", "),
                        fold(&ws)
                    ));
                }
                lines.push("    }".to_string());
            }
        }
        lines.push("}".to_string());
        format!("{}\n", lines.join("\n"))
    }

    /// pruv_ceq__Name: structural equality; fields are compared left to right and only for the same active variant
    fn g9_eq_text(&self, d: &TypeDecl) -> String {
        let n = d.name();
        let mut lines: Vec<String> = vec![
            G9_HELPER_ALLOW.to_string(),
            format!(
                "fn pruv_ceq__{}(a: &{}, b: &{}, pruv_budget: &mut i64) -> bool {{",
                n,
                rty(n, false),
                rty(n, false)
            ),
            "    pruv_g9_tick(pruv_budget);".to_string(),
        ];
        let conj = |fields: &[FieldDecl]| -> String {
            if fields.is_empty() {
                return "true".to_string();
            }
            fields
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    self.g9_eq(
                        &GType::from_key(&f.ty),
                        &format!("pruv_a{}", i),
                        &format!("pruv_b{}", i),
                    )
                })
                .collect::<Vec<_>>()
                .join(" && ")
        };
        match d {
            TypeDecl::Struct(s) => {
                if !s.fields.is_empty() {
                    for (side, var) in [("a", "pruv_a"), ("b", "pruv_b")] {
                        let parts: Vec<String> = s
                            .fields
                            .iter()
                            .enumerate()
                            .map(|(i, f)| format!("{}: {}{}", f.name, var, i))
                            .collect();
                        if crate::gtype::is_tuple_name(n) {
                            let vs: Vec<String> = (0..s.fields.len())
                                .map(|i| format!("{}{}", var, i))
                                .collect();
                            lines.push(format!("    let ({}) = {};", vs.join(", "), side));
                        // P6: a native tuple
                        } else {
                            lines.push(format!(
                                "    let {} {{ {} }} = {};",
                                n,
                                parts.join(", "),
                                side
                            ));
                        }
                    }
                }
                lines.push(format!("    {}", conj(&s.fields)));
            }
            TypeDecl::Enum(en) => {
                lines.push("    match (a, b) {".to_string());
                for v in &en.variants {
                    if v.fields.is_empty() {
                        lines.push(format!(
                            "        ({}::{}, {}::{}) => true,",
                            n, v.name, n, v.name
                        ));
                        continue;
                    }
                    let pa = (0..v.fields.len())
                        .map(|i| format!("pruv_a{}", i))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let pb = (0..v.fields.len())
                        .map(|i| format!("pruv_b{}", i))
                        .collect::<Vec<_>>()
                        .join(", ");
                    lines.push(format!(
                        "        ({}::{}({}), {}::{}({})) => {},",
                        n,
                        v.name,
                        pa,
                        n,
                        v.name,
                        pb,
                        conj(&v.fields)
                    ));
                }
                lines.push("        _ => false,".to_string());
                lines.push("    }".to_string());
            }
        }
        lines.push("}".to_string());
        format!("{}\n", lines.join("\n"))
    }

    /// the helpers the runtime requires of this program need, in declaration order (size, then equality, per type).
    /// need_size / need_eq hold the operand types seen; both are closed over the nominal types of the fields.
    fn g9_helper_texts(&self) -> Vec<String> {
        if self.need_size.is_empty() && self.need_eq.is_empty() {
            return Vec::new();
        }
        let close = |seed: &HashSet<String>| -> HashSet<String> {
            let mut out: HashSet<String> = HashSet::new();
            let mut work: Vec<String> = seed.iter().cloned().collect();
            work.sort();
            while let Some(n) = work.pop() {
                if out.contains(&n) {
                    continue;
                }
                let d = match self.table.decl(&n) {
                    Some(d) => d,
                    None => continue,
                };
                out.insert(n);
                for f in d.all_fields() {
                    let ft = GType::from_key(&f.ty);
                    if let Some(elem) = self.vec_size_element(&ft) {
                        work.push(elem.name.clone());
                    } else {
                        work.extend(nominals_in(&ft));
                    }
                }
            }
            out
        };
        let sizes = close(&self.need_size);
        let eqs = close(&self.need_eq);
        let mut texts: Vec<String> = vec![G9_TICK.to_string()];
        for d in &self.table.decls {
            if sizes.contains(d.name()) {
                texts.push(self.g9_size_text(d));
            }
            if eqs.contains(d.name()) {
                texts.push(self.g9_eq_text(d));
            }
        }
        texts
    }

    // ---------- G9: owning and viewing extended values (executable code) ----------

    /// Rust `&T` for an extended expression in a READ position (argument, match scrutinee): no clone, no alloc.
    fn view(&mut self, e: &Expr) -> R<String> {
        match e {
            // A metered call saves the read in a local, just as in cref.
            Expr::Var(x) if self.cost && self.inouts.contains(&x.name) => {
                Ok(format!("&*{}", x.name))
            }
            Expr::Var(x) => Ok(if self.refs.contains(&x.name) {
                x.name.clone()
            } else {
                format!("&{}", x.name)
            }),
            Expr::FieldAccess(x) => {
                let deref = if self.field_boxed(expr_ty(&x.base), &x.field) {
                    "*"
                } else {
                    ""
                };
                Ok(format!("&{}{}", deref, self.e(e)?))
            }
            _ => Ok(format!("&({})", self.e(e)?)),
        }
    }

    /// an expression in an OWNING position (let, assignment, constructor field, return). A named value or a field path is
    /// cloned explicitly; a fresh temporary (constructor, literal, call) moves. Other types: plain self.e.
    fn own_e(&mut self, e: &Expr) -> R<String> {
        if matches!(e, Expr::FieldAccess(f) if f.ty.as_deref().and_then(crate::llvmgen::option_record_vec_element).is_some())
        {
            return Ok(format!("::std::clone::Clone::clone(&{})", self.e(e)?));
        }
        if let Expr::Var(v) = e {
            if !self.ext.is_empty()
                && self.is_ext(expr_ty(e).as_deref())
                && self.moving.contains(&v.name)
            {
                return self.e(e);
            }
        }
        if !self.ext.is_empty()
            && self.is_ext(expr_ty(e).as_deref())
            && matches!(e, Expr::Var(_) | Expr::FieldAccess(_))
        {
            return Ok(format!("::std::clone::Clone::clone({})", self.view(e)?));
        }
        self.e(e)
    }

    /// names of owned extended locals that the returned expression e may move instead of clone: a return is the last
    /// use of every local, so a local named exactly once in e (no other move or borrow of it in e) that is not a
    /// reference (parameter / payload view) and not the scrutinee of an enclosing match arm moves.
    fn return_movable(&self, e: Option<&Expr>) -> HashSet<String> {
        let mut out = HashSet::new();
        if self.view_wrappers {
            return out;
        }
        let e = match e {
            Some(e) => e,
            None => return out,
        };
        if self.ext.is_empty() {
            // P2 batch 4: `return truncate(x, m)` of an owned local array shortens x in place in every program
            if !self.cost {
                if let Expr::Call(c) = e {
                    if c.name == "truncate" && c.args.len() == 2 {
                        if let Expr::Var(v) = &c.args[0] {
                            if self.vars.contains_key(&v.name)
                                && !self.params.contains(&v.name)
                                && !self.refs.contains(&v.name)
                                && !self.inouts.contains(&v.name)
                                && !self.pinned.contains(&v.name)
                            {
                                let mut m_names = HashSet::new();
                                crate::refine::expr_names(&c.args[1], &mut m_names);
                                if !m_names.contains(&v.name) {
                                    out.insert(v.name.clone());
                                }
                            }
                        }
                    }
                }
            }
            return out;
        }
        fn walk(x: &Expr, counts: &mut HashMap<String, usize>) {
            match x {
                Expr::Var(v) => *counts.entry(v.name.clone()).or_insert(0) += 1,
                Expr::Move(v) => *counts.entry(v.name.clone()).or_insert(0) += 1,
                _ => {}
            }
            for k in crate::refine::kids(x) {
                walk(k, counts);
            }
        }
        let mut counts = HashMap::new();
        walk(e, &mut counts);
        for (n, c) in counts {
            if c == 1
                && !self.inouts.contains(&n)
                && !self.refs.contains(&n)
                && !self.params.contains(&n)
                && !self.pinned.contains(&n)
            {
                out.insert(n);
            }
        }
        out
    }

    /// the value stored into the field `label` of a constructor / literal: owned, boxed on a recursive edge
    fn field_value(&mut self, x: &Expr, label: &str) -> R<String> {
        let v = self.own_e(x)?;
        Ok(if self.boxed.contains(label) {
            format!("::std::boxed::Box::new({})", v)
        } else {
            v
        })
    }

    // ---------- statements / code expressions ----------

    fn block(&mut self, stmts: &[Stmt], ind: usize) -> R<()> {
        self.block_in(stmts, ind, &[], false)
    }

    /// P4: a lowered `for` (`if true { let ..; while .. }`, parser `for_loop`) is emitted as the native Rust loop hand
    /// Rust writes: `for i in a..b` (bounds evaluated once) or `for &x in v.iter()` (no index or bound check). The
    /// lets and the step statement only feed the proof; the body runs between them unchanged.
    fn for_loop(&mut self, x: &If, ind: usize) -> R<()> {
        let w = crate::check::for_loop_of(x).expect("for loop");
        let head = w.for_head.as_ref().expect("for head");
        let saved_vars = self.vars.clone();
        let (header, inner, binder_cast) = if head.kind == ForKind::Split {
            let Stmt::Let(hi) = &w.body[0] else {
                unreachable!("split offset")
            };
            let Expr::Call(call) = &hi.value else {
                unreachable!("split scan")
            };
            let text = self.e(&call.args[0])?;
            let mut members = Vec::new();
            let captures = if call.name.ends_with("_ref") {
                0
            } else {
                call.args.len() - 2
            };
            for stmt in &x.then[..captures] {
                let Stmt::Let(p) = stmt else {
                    unreachable!("split pattern binding")
                };
                members.push(if p.ty == "str" {
                    self.borrowed_value(&p.value)?
                } else {
                    self.e(&p.value)?
                });
            }
            let bytes = call.name.ends_with("_byte");
            let iter = if bytes {
                let Stmt::Let(p) = &x.then[0] else {
                    unreachable!("byte delimiter")
                };
                self.emit(ind, &format!("let {}: u8 = {};", p.name, members[0]));
                format!("split(|&b| b == {})", p.name)
            } else if call.name.ends_with("_lines") {
                "lines()".into()
            } else {
                let pattern = if call.name.ends_with("_ref") {
                    format!("&{}", self.e(&call.args[2])?)
                } else if call.name.ends_with("_set") {
                    format!("[{}]", members.join(", "))
                } else {
                    members.remove(0)
                };
                format!("split({pattern})")
            };
            self.vars.insert(
                head.var.clone(),
                if bytes { "array_u8" } else { "str" }.into(),
            );
            self.refs.insert(head.var.clone());
            (
                format!("for {} in ({text}).{iter} {{", head.var),
                &w.body[3..w.body.len() - 1],
                None,
            )
        } else if head.kind == ForKind::Lowercase {
            let Stmt::Let(copy) = &x.then[0] else {
                unreachable!("copied scalar")
            };
            let scalar = self.e(&copy.value)?;
            self.vars.insert(head.var.clone(), "char".into());
            (
                format!("for {} in ({scalar}).to_lowercase() {{", head.var),
                &w.body[1..w.body.len() - 1],
                None,
            )
        } else if matches!(
            head.kind,
            ForKind::Chars | ForKind::CharIndices | ForKind::Utf16
        ) {
            // R-6q-6: `for c in P.chars()` (R-6q-6c: `for u in P.encode_utf16()`); the hidden offset lets and step
            // only feed the proof
            let (place, _) = crate::check::for_element_read_at(&w.body, 0);
            let Stmt::Let(binder) = &w.body[0] else {
                unreachable!("lowered for element binder")
            };
            let p = self.e(place)?;
            self.vars.insert(binder.name.clone(), binder.ty.clone());
            if head.kind == ForKind::CharIndices {
                let Stmt::Let(i) = &w.body[1] else {
                    unreachable!("lowered byte offset")
                };
                self.vars.insert(i.name.clone(), i.ty.clone());
                (
                    format!(
                        "for ({}, {}) in {}.char_indices() {{",
                        i.name, binder.name, p
                    ),
                    &w.body[2..w.body.len() - 1],
                    Some(format!("let {} = {} as i64;", i.name, i.name)),
                )
            } else {
                let method = if head.kind == ForKind::Utf16 {
                    "encode_utf16"
                } else {
                    "chars"
                };
                (
                    format!("for {} in {}.{}() {{", binder.name, p, method),
                    &w.body[1..w.body.len() - 1],
                    None,
                )
            }
        } else if head.slice {
            // P15: one iterated place per element let (`zip` has two); the header is the iterator chain hand Rust
            // writes, so the element reads carry no index or bound check
            let mut iters = Vec::new();
            let mut casts = Vec::new();
            for k in 0..head.kind.element_lets() {
                let (place, _) = crate::check::for_element_read_at(&w.body, k);
                let Stmt::Let(binder) = &w.body[k] else {
                    unreachable!("lowered for element binder")
                };
                let place_ty = GType::from_key(expr_ty(place).as_deref().unwrap_or(""));
                let base = place_ty.view_base().cloned().unwrap_or(place_ty);
                let stored =
                    if base.name == "vec" || (base.name == "array" && !base.args.is_empty()) {
                        base.args[0].to_key()
                    } else if self.layout(place) != "i64" {
                        // a narrow storage layout (`[i64 | 0..=9]` kept as u8) yields its stored width, like the index read
                        self.layout(place).to_string()
                    } else if let Some((elem, _)) = base.fixed_parts() {
                        // a fixed array `[T; N]` stores its elements at T
                        elem.to_key()
                    } else {
                        array_elem_name(&base.name).unwrap_or("i64").to_string()
                    };
                let p = self.e(place)?;
                self.vars.insert(binder.name.clone(), binder.ty.clone());
                if k == 0 && head.mutable {
                    // P16: the slot binder `x: &mut T`; the body's rewritten `P[K]` reads and stores go through it
                    self.mut_slots.push((
                        place_key(place),
                        binder.name.clone(),
                        stored.clone(),
                        binder.ty.clone(),
                    ));
                    iters.push((binder.name.clone(), format!("{}.iter_mut()", p)));
                    continue;
                }
                if binder.borrowed {
                    self.refs.insert(binder.name.clone());
                    iters.push((binder.name.clone(), format!("{}.iter()", p)));
                    continue;
                }
                if stored != binder.ty {
                    casts.push(format!(
                        "let {} = {} as {};",
                        binder.name, binder.name, binder.ty
                    ));
                }
                iters.push((format!("&{}", binder.name), format!("{}.iter()", p)));
            }
            let header = match head.kind {
                ForKind::Plain | ForKind::Shared => {
                    format!("for {} in {} {{", iters[0].0, iters[0].1)
                }
                ForKind::Rev => format!("for {} in {}.rev() {{", iters[0].0, iters[0].1),
                ForKind::Enumerate => {
                    let Stmt::Let(i) = &w.body[1] else {
                        unreachable!("lowered enumerate index")
                    };
                    self.vars.insert(i.name.clone(), i.ty.clone());
                    casts.insert(0, format!("let {} = {} as i64;", i.name, i.name));
                    format!(
                        "for ({}, {}) in {}.enumerate() {{",
                        i.name, iters[0].0, iters[0].1
                    )
                }
                ForKind::Zip => format!(
                    "for ({}, {}) in {}.zip({}) {{",
                    iters[0].0, iters[1].0, iters[0].1, iters[1].1
                ),
                ForKind::Chars
                | ForKind::CharIndices
                | ForKind::Utf16
                | ForKind::Split
                | ForKind::Lowercase => unreachable!("text loop handled above"),
            };
            let cast = (!casts.is_empty()).then(|| casts.join(" "));
            (
                header,
                &w.body[head.kind.binder_lets()..w.body.len() - 1],
                cast,
            )
        } else {
            let (Stmt::Let(start), Stmt::Let(end)) = (&x.then[0], &x.then[1]) else {
                unreachable!("lowered for range")
            };
            let a = self.e(&start.value)?;
            let b = self.e(&end.value)?;
            self.vars.insert(head.var.clone(), start.ty.clone());
            if head.rev {
                // L-gaps 14 (4.4t-RV): the body binder `i = K - 1` and the step only feed the proof
                (
                    format!("for {} in ({}..{}).rev() {{", head.var, a, b),
                    &w.body[1..w.body.len() - 1],
                    None,
                )
            } else {
                (
                    format!("for {} in {}..{} {{", head.var, a, b),
                    &w.body[..w.body.len() - 1],
                    None,
                )
            }
        };
        self.emit(ind, &format!("{}{}", loop_label(&w.label), header));
        if self.cost {
            self.emit(ind + 1, &Self::cost_add("1"));
        }
        if let Some(c) = binder_cast {
            self.emit(ind + 1, &c);
        }
        let r = self.block_in(inner, ind + 1, &[], true);
        if head.kind == ForKind::Split
            || head.kind == ForKind::Shared && matches!(&w.body[0], Stmt::Let(l) if l.borrowed)
        {
            self.refs.remove(&head.var);
        }
        self.vars = saved_vars;
        if head.slice && head.mutable {
            self.mut_slots.pop();
        }
        r?;
        self.emit(ind, "}");
        Ok(())
    }

    /// P16: the live `iter_mut` slot of a place key (innermost first).
    fn mut_slot(&self, key: &str) -> Option<(String, String, String)> {
        self.mut_slots
            .iter()
            .rev()
            .find(|s| s.0 == key)
            .map(|s| (s.1.clone(), s.2.clone(), s.3.clone()))
    }

    fn product_shape(&self, first: &str) -> Option<&'a ProductShape> {
        if !first.starts_with("pruv_pat") {
            return None;
        }
        self.fmap
            .get(&self.function_name)?
            .products
            .iter()
            .find(|p| p.first == first)
    }

    fn product_scrutinee(
        &mut self,
        shape: &ProductShape,
        inputs: &[ProductInput<'_>],
    ) -> R<String> {
        if shape.whole {
            self.e(inputs[0].value)
        } else if shape.literal || inputs.iter().any(|i| i.as_str_view) {
            let values = inputs
                .iter()
                .map(|i| {
                    let v = self.e(i.value)?;
                    Ok(if i.as_str_view {
                        format!("{v}.as_deref()")
                    } else {
                        v
                    })
                })
                .collect::<R<Vec<_>>>()?;
            Ok(format!("({})", values.join(", ")))
        } else if let Expr::FieldAccess(f) = inputs[0].value {
            self.e(&f.base)
        } else {
            Err("expected tuple projection in a product match".into())
        }
    }

    fn product_pattern(
        &mut self,
        pat: &SubPat,
        ty: &GType,
        borrowed: bool,
        copies: &mut Vec<String>,
        guards: &mut Vec<String>,
    ) -> R<String> {
        if borrowed {
            if let SubPat::Bind(name) | SubPat::At(name, _) = pat {
                let value = if ty.int_width().is_some() || *ty == GType::bool() || ty.name == "f64"
                {
                    format!("*{name}")
                } else {
                    format!("(*{name}).clone()")
                };
                copies.push(format!("let {name} = {value};"));
            }
        }
        Ok(match pat {
            SubPat::Wild => "_".into(),
            SubPat::Bool(b) => b.to_string(),
            // A usize/isize literal past 32 bits is not a valid Rust pattern on
            // wasm32, so it binds the component and tests it at 64 bits in a guard.
            SubPat::Int(n) if large_size_literal(&ty.name, n) => {
                let wide = if ty.name == "usize" { "u64" } else { "i64" };
                let bind = format!("pruv_wide{}", guards.len());
                guards.push(format!("({bind}.clone() as {wide}) == ({n}{wide})"));
                bind
            }
            SubPat::Range(lo, hi)
                if large_size_literal(&ty.name, lo) || large_size_literal(&ty.name, hi) =>
            {
                let wide = if ty.name == "usize" { "u64" } else { "i64" };
                let bind = format!("pruv_wide{}", guards.len());
                guards.push(format!(
                    "({lo}{wide}..=({hi}{wide})).contains(&({bind}.clone() as {wide}))"
                ));
                bind
            }
            SubPat::Int(n) => n.clone(),
            SubPat::Range(lo, hi) => format!("{lo}..={hi}"),
            SubPat::Str(bytes) => lit_str(bytes),
            SubPat::Bind(n) => {
                if let Some(base) = ty.view_base() {
                    self.vars.insert(n.clone(), base.to_key());
                    self.refs.insert(n.clone());
                } else {
                    self.vars.insert(n.clone(), ty.to_key());
                }
                n.clone()
            }
            SubPat::At(n, sub) => {
                self.vars.insert(n.clone(), ty.to_key());
                format!(
                    "{} @ {}",
                    n,
                    self.product_pattern(sub, ty, borrowed, copies, guards)?
                )
            }
            SubPat::Variant(en, ctor, subs) => {
                // The constructor's type comes from the specialized scrutinee.
                let name = if en.is_some() {
                    format!("{}::{}", ty.name, ctor)
                } else {
                    ctor.clone()
                };
                if subs.is_empty() {
                    return Ok(if en.is_none() && ctor == "Ok" {
                        "Ok(())".into()
                    } else {
                        name
                    });
                }
                let fields = if en.is_some() {
                    k_fields(&self.table, &ty.name, Some(ctor))?
                        .iter()
                        .map(|f| GType::from_key(&f.ty))
                        .collect()
                } else if ctor == "Err" {
                    vec![ty
                        .result_error()
                        .cloned()
                        .unwrap_or_else(|| GType::from_key("i64"))]
                } else {
                    vec![ty.args.first().cloned().unwrap_or_else(GType::i64)]
                };
                let pats = subs
                    .iter()
                    .zip(&fields)
                    .map(|(p, t)| self.product_pattern(p, t, borrowed, copies, guards))
                    .collect::<R<Vec<_>>>()?;
                format!("{}({})", name, pats.join(", "))
            }
        })
    }

    fn product_arm_pattern(
        &mut self,
        shape: &ProductShape,
        copies: &mut Vec<String>,
        arm: &ProductArm,
        inputs: &[ProductInput<'_>],
    ) -> R<String> {
        let mut parts = Vec::new();
        let mut guards = Vec::new();
        let constructed = shape.literal || inputs.iter().any(|i| i.as_str_view);
        for (p, input) in arm.patterns.iter().zip(inputs) {
            let viewed = constructed
                && self.is_ext(Some(input.ty))
                && matches!(input.value, Expr::Var(v) if self.refs.contains(&v.name));
            parts.push(self.product_pattern(
                p,
                &GType::from_key(input.ty),
                viewed,
                copies,
                &mut guards,
            )?);
        }
        if guards.is_empty() {
            Ok(format!("({})", parts.join(", ")))
        } else {
            Ok(format!("({}) if {}", parts.join(", "), guards.join(" && ")))
        }
    }

    fn product_stmt(&mut self, shape: &ProductShape, stmts: &[Stmt], ind: usize) -> R<()> {
        let n = shape.columns + usize::from(shape.whole);
        let mut inputs = Vec::new();
        for st in &stmts[..n] {
            let Stmt::Let(l) = st else {
                return Err("expected product input".into());
            };
            inputs.push(ProductInput {
                value: &l.value,
                ty: &l.ty,
                as_str_view: crate::borrowed::option_str_place_view(l),
            });
        }
        let scrutinee = self.product_scrutinee(shape, &inputs)?;
        self.emit(ind, &format!("match {scrutinee} {{"));
        let saved = self.vars.clone();
        let refs = self.refs.clone();
        for arm in &shape.arms {
            let mut copies = Vec::new();
            let pat = self.product_arm_pattern(
                shape,
                &mut copies,
                arm,
                &inputs[usize::from(shape.whole)..],
            )?;
            self.emit(ind + 1, &format!("{pat} => {{"));
            for binding in copies {
                self.emit(ind + 2, &binding);
            }
            let mut body = &stmts[n..n + 1];
            for &side in &arm.path {
                body = match &body[0] {
                    Stmt::If(s) => {
                        if side == 0 {
                            &s.then
                        } else {
                            &s.els
                        }
                    }
                    Stmt::Match(m) => &m.arms[side].body,
                    _ => return Err("expected a product decision".into()),
                };
            }
            if arm.renames.is_empty() {
                self.block(body, ind + 2)?;
            } else {
                let mut body = body.to_vec();
                crate::check::rename_stmts_all(&mut body, &arm.renames);
                self.block(&body, ind + 2)?;
            }
            self.vars.clone_from(&saved);
            self.refs.clone_from(&refs);
            self.emit(ind + 1, "}");
        }
        self.emit(ind, "}");
        Ok(())
    }

    fn product_value(
        &mut self,
        shape: &ProductShape,
        root: &Expr,
        wide: Option<&'static str>,
    ) -> R<String> {
        let mut tree = root;
        let mut inputs = Vec::new();
        for _ in 0..shape.columns + usize::from(shape.whole) {
            let Expr::Call(c) = tree else {
                return Err("expected a product binding".into());
            };
            let v = &c.args[0];
            inputs.push(ProductInput {
                value: v,
                ty: expr_ty(v).as_deref().ok_or("untyped product input")?,
                as_str_view: false,
            });
            tree = &c.args[1];
        }
        let static_arm = std::mem::take(&mut self.static_arm);
        self.value_sole = false;
        let mut out = format!("(match {} {{", self.product_scrutinee(shape, &inputs)?);
        let saved = self.vars.clone();
        let refs = self.refs.clone();
        for arm in &shape.arms {
            let mut copies = Vec::new();
            let pat = self.product_arm_pattern(
                shape,
                &mut copies,
                arm,
                &inputs[usize::from(shape.whole)..],
            )?;
            let mut value = tree;
            for &side in &arm.path {
                let Expr::Call(c) = value else {
                    return Err("expected a product value decision".into());
                };
                value = &c.args[side + 1];
            }
            let mut wrapper;
            if !arm.renames.is_empty() {
                wrapper = [Stmt::Return(Return {
                    line: value.line(),
                    col: value.col(),
                    value: Some(value.clone()),
                })];
                crate::check::rename_stmts_all(&mut wrapper, &arm.renames);
                let Stmt::Return(r) = &wrapper[0] else {
                    unreachable!()
                };
                value = r.value.as_ref().unwrap();
            }
            let v = if static_arm {
                self.static_arm_e(value)?
            } else if wide.is_some() {
                self.e_inner(value, wide)?
            } else {
                self.e(value)?
            };
            out.push_str(&format!(" {pat} => {{ "));
            for binding in copies {
                out.push_str(&binding);
                out.push(' ');
            }
            out.push_str(&format!("{v} }},"));
            self.vars.clone_from(&saved);
            self.refs.clone_from(&refs);
        }
        out.push_str(" })");
        Ok(out)
    }

    fn block_in(&mut self, stmts: &[Stmt], ind: usize, decls: &[String], lp: bool) -> R<()> {
        let saved = self.vars.clone();
        let saved_refs = self.refs.clone();
        let saved_inouts = self.inouts.clone();
        let saved_struct_refs = self.struct_refs.clone();
        // SD-LANG-17 (A10): a reserve inside this block does not reach a resize after it
        let saved_reserved = self.reserved.clone();
        let mut later: Vec<HashSet<String>> = vec![HashSet::new(); stmts.len() + 1];
        for i in (0..stmts.len()).rev() {
            let mut n = later[i + 1].clone();
            crate::refine::stmt_names(std::slice::from_ref(&stmts[i]), &mut n);
            later[i] = n;
        }
        self.frames
            .push((decls.iter().cloned().collect(), HashSet::new(), lp, false));
        // P6: a destructuring group (the temp let and its field lets), folded into one `let (a, b) = e;`
        let mut group: Option<(usize, usize, usize)> = None; // (first and last statement index, first output line)
        let mut prev_start: Option<usize> = None; // first output line of the previous statement
        let mut next = 0;
        for (i, st) in stmts.iter().enumerate() {
            if i < next {
                continue;
            }
            let top = self.frames.len() - 1;
            if let Stmt::Let(l) = st {
                if let Some(shape) = self.product_shape(&l.name) {
                    next = i + shape.columns + usize::from(shape.whole) + 1;
                    self.frames[top].1 = std::mem::take(&mut later[next]);
                    self.frames[top].3 = matches!(stmts.get(next), Some(Stmt::Return(_)));
                    self.product_stmt(shape, &stmts[i..next], ind)?;
                    prev_start = None;
                    continue;
                }
            }
            self.frames[top].1 = std::mem::take(&mut later[i + 1]);
            self.frames[top].3 = matches!(stmts.get(i + 1), Some(Stmt::Return(_)));
            if group.is_none() {
                if let Some(n) = destructure_group(&stmts[i..]) {
                    group = Some((i, i + n - 1, self.out.len()));
                }
            }
            let start = self.out.len();
            let r = self.stmt(st, ind);
            if r.is_err() {
                self.frames.pop();
                return r;
            }
            // the fold needs exactly the let's one line followed by the reserve's one line (a statement may rewrite
            // or drop earlier output, so the saved start is only trusted when the counts line up)
            let pair = start.checked_sub(1) == prev_start && self.out.len() == start + 1;
            if let (true, Some(ps), Some(prev)) =
                (pair, prev_start, i.checked_sub(1).map(|k| &stmts[k]))
            {
                if let Some(line) = fold_with_capacity(prev, st, &self.out[ps..]) {
                    self.out.truncate(ps);
                    self.out.push(line);
                }
            }
            prev_start = Some(start);
            if let Some((lo, last, from)) = group {
                if i == last {
                    group = None;
                    if let Some(line) = fold_destructure(&stmts[lo..=i], &self.out[from..]) {
                        self.out.truncate(from);
                        self.emit(ind, &line);
                    }
                }
            }
            if self.exits.contains(&(st as *const Stmt as usize)) {
                self.emit(ind, "break;");
            }
            if let Stmt::Let(x) = st {
                let top = self.frames.len() - 1;
                self.frames[top].0.insert(x.name.clone());
            }
        }
        self.frames.pop();
        self.vars = saved;
        self.refs = saved_refs;
        self.inouts = saved_inouts;
        self.struct_refs = saved_struct_refs; // SD-LANG-16 (R-6g9-21): a `ref S` local ends with its block
        self.reserved = saved_reserved;
        Ok(())
    }

    /// the statement being emitted is the last use of local `name`: no later statement of any enclosing block up to
    /// the one declaring it names it, and no loop body lies between (a parameter or binder view is never dead here).
    fn dead_after(&self, name: &str) -> bool {
        if self.refs.contains(name)
            || self.inouts.contains(name)
            || self.params.contains(name)
            || self.pinned.contains(name)
        {
            return false;
        }
        for (decls, later, lp, _) in self.frames.iter().rev() {
            if later.contains(name) {
                return false;
            }
            if decls.contains(name) {
                return true;
            }
            if *lp {
                return false;
            }
        }
        false
    }

    // A following return can end the lifetime even inside a loop body.
    fn return_next(&self, name: &str) -> bool {
        !self.refs.contains(name)
            && !self.inouts.contains(name)
            && !self.params.contains(name)
            && !self.pinned.contains(name)
            && self
                .frames
                .last()
                .is_some_and(|(_, later, _, returns)| *returns && !later.contains(name))
    }

    /// a let / assignment whose value is copy(v) of an owned local v at its last use moves v (see dead_after)
    fn last_copy(&self, target: &str, e: &Expr) -> HashSet<String> {
        let mut out = HashSet::new();
        if !self.cost && !self.view_wrappers {
            if let Expr::Call(c) = e {
                if c.name == "truncate" && c.args.len() == 2 {
                    if let Expr::Var(v) = &c.args[0] {
                        // the length argument naming the array again (e.g. len(truncate(a, 1))) keeps it borrowed: no move
                        let mut m_names = HashSet::new();
                        crate::refine::expr_names(&c.args[1], &mut m_names);
                        if self.vars.contains_key(&v.name)
                            && v.name != target
                            && (self.dead_after(&v.name) || self.return_next(&v.name))
                            && !m_names.contains(&v.name)
                        {
                            out.insert(v.name.clone());
                        }
                    }
                }
                // LG33 (G-DB54-2): str_from_utf8 of a dead owned local [u8] moves the vector into the String (no second copy)
                if c.name == "str_from_utf8" && c.args.len() == 1 {
                    if let Expr::Var(v) = &c.args[0] {
                        if self.vars.contains_key(&v.name)
                            && v.name != target
                            && (self.dead_after(&v.name) || self.return_next(&v.name))
                        {
                            out.insert(v.name.clone());
                        }
                    }
                }
                if !self.ext.is_empty() && c.name == "copy" && c.args.len() == 1 {
                    if let Expr::Var(v) = &c.args[0] {
                        if v.name != target && self.dead_after(&v.name) {
                            out.insert(v.name.clone());
                        }
                    }
                    // copy(v.f) of an unboxed field of an owned local v at its last use moves the field out of v
                    if let Expr::FieldAccess(x) = &c.args[0] {
                        if let Expr::Var(v) = &*x.base {
                            if v.name != target
                                && !self.field_boxed(&v.ty, &x.field)
                                && self.dead_after(&v.name)
                            {
                                out.insert(v.name.clone());
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// match on an extended enum: the scrutinee is borrowed (a view, never cloned) and every payload binder is an
    /// arm-local view, unless the match consumes the scrutinee (below).
    /// P9a-6 remaining: a value `match` whose scrutinee holds owned or borrowed data (an extended enum, an
    /// Option/Result with a non-scalar payload) or is a direct map/vec accessor call prints through the statement form.
    fn value_match_stmt(&self, s: &Expr) -> bool {
        if let Expr::Call(call) = s {
            if !self.fmap.contains_key(&call.name)
                && matches!(
                    call.name.as_str(),
                    "map_get" | "map_get_mut" | "map_take" | "vec_at_mut" | "vec_get"
                )
            {
                return true;
            }
        }
        let Some(ty) = expr_ty(s) else { return false };
        if self.is_ext(Some(ty.as_str())) {
            return true;
        }
        let t = GType::from_key(&ty);
        matches!(t.name.as_str(), "option" | "result")
            && t.args
                .iter()
                .any(|a| a.int_width().is_none() && a.name != "bool" && a.name != "unit")
    }

    fn map_match_call<'b>(&self, stmt: &'b Match) -> Option<&'b Call> {
        let Expr::Call(call) = &stmt.scrutinee else {
            return None;
        };
        if self.fmap.contains_key(&call.name) {
            return None;
        }
        let (types, _) = crate::foreign_shim::inst_types(call);
        (matches!(
            call.name.as_str(),
            "map_get_mut" | "map_take" | "vec_pop_front" | "vec_at_mut"
        ) || (call.name == "map_get"
            && (types
                .get(1)
                .is_some_and(|t| self.is_ext(Some(&t.to_key())) || crate::check::text_value(t))
                || self.nested_record_map_read(&call.args[0]))))
        .then_some(call)
    }

    fn nested_record_map_read(&self, place: &Expr) -> bool {
        if !expr_ty(place)
            .as_deref()
            .is_some_and(|t| GType::from_key(t).string_record_map_value().is_some())
        {
            return false;
        }
        let mut root = place;
        while let Expr::FieldAccess(field) = root {
            root = &field.base;
        }
        !std::ptr::eq(root, place)
            && matches!(root, Expr::Var(v) if self.inouts.contains(&v.name) && !self.params.contains(&v.name))
    }

    fn match_map(&mut self, stmt: &Match, ind: usize) -> R<()> {
        let call = self.map_match_call(stmt).unwrap();
        let pop = call.name == "vec_pop_front";
        let vector = pop || call.name == "vec_at_mut";
        let take = pop || call.name == "map_take";
        let mutable = call.name == "vec_at_mut" || call.name == "map_get_mut";
        let place = match &call.args[0] {
            Expr::InoutArg(arg) => arg.expr.as_ref(),
            expr => expr,
        };
        let receiver = self.e(place)?;
        let (types, src) = crate::foreign_shim::inst_types(call);
        // SD-LANG-31 R-6e-5a: a [u16] key is borrowed as a `&[u16]` view like a String key as `&str`
        let text_key = !vector
            && matches!(
                types[0].to_key().as_str(),
                "string" | "boxed_str" | "array_u16"
            );
        let mut key = if pop {
            String::new()
        } else if text_key {
            self.borrowed_map_key(&call.args[1])?
        } else {
            self.e(&call.args[1])?
        };
        self.fg_mut()?.record_inline_catalog(&call.name, &src);
        let simple = if pop {
            true
        } else if text_key {
            matches!(
                &call.args[1],
                Expr::Var(_) | Expr::FieldAccess(_) | Expr::StrLit(_)
            )
        } else {
            matches!(
                &call.args[1],
                Expr::Var(_) | Expr::IntLit(_) | Expr::BoolLit(_)
            )
        };
        let scoped = mutable && !simple;
        if scoped {
            self.emit(ind, "{");
            self.emit(ind + 1, &format!("let pruv_key = {};", key));
            key = "pruv_key".to_string();
        }
        let depth = ind + usize::from(scoped);
        let method = if pop {
            "pop_front"
        } else if take {
            "remove"
        } else if mutable {
            "get_mut"
        } else {
            "get"
        };
        let receiver = if matches!(place, Expr::Var(_) | Expr::FieldAccess(_)) {
            receiver
        } else {
            format!("({})", receiver)
        };
        let key = if pop {
            key
        } else if vector {
            format!(
                "<usize as ::std::convert::TryFrom<i64>>::try_from({key}).unwrap_or(usize::MAX)"
            )
        } else if text_key {
            key
        } else {
            format!("&{key}")
        };
        // LG16-F2: a String map value read is viewed as `&str` (no copy)
        let str_view = !take && !mutable && !vector && types[1].to_key() == "string";
        let view = if str_view {
            ".map(::std::string::String::as_str)"
        } else {
            ""
        };
        self.emit(
            depth,
            &format!("match {}.{}({}){} {{", receiver, method, key, view),
        );
        let ty = if str_view {
            "str".to_string()
        } else {
            types[usize::from(!vector)].to_key()
        };
        for arm in &stmt.arms {
            let pattern = if let Some(name) = arm.binders.first() {
                self.vars.insert(name.clone(), ty.clone());
                if take {
                    format!("Some(mut {})", name)
                } else if str_view {
                    // the `&str` view is used like a `str` parameter, not a deref'd map reference
                    format!("Some({})", name)
                } else {
                    self.refs.insert(name.clone());
                    if mutable {
                        self.inouts.insert(name.clone());
                    }
                    if !self.is_ext(Some(&ty)) {
                        self.map_views.insert(name.clone());
                    }
                    format!("Some({})", name)
                }
            } else {
                "None".to_string()
            };
            self.emit(depth + 1, &format!("{} => {{", pattern));
            self.block_in(&arm.body, depth + 2, &arm.binders, false)?;
            if let Some(name) = arm.binders.first() {
                self.vars.remove(name);
                self.refs.remove(name);
                self.inouts.remove(name);
                self.map_views.remove(name);
            }
            self.emit(depth + 1, "}");
        }
        self.emit(depth, "}");
        if scoped {
            self.emit(ind, "}");
        }
        Ok(())
    }

    /// the checker's lowering of `e?` (check::try_arms): `match e { Ok(v) => { rest } Err(__pruv_try_eN) =>
    /// { return Err(__pruv_try_eN); } }` with the same error type, where the value is unit or the first statement
    /// of rest takes v whole (`let x: T = v;` / `x = v;`). Not under cost metering (its return adds a check).
    fn try_match(&self, x: &Match) -> bool {
        if self.cost || x.arms.len() != 2 {
            return false;
        }
        let (ok, fail) = (&x.arms[0], &x.arms[1]);
        if ok.enum_name.is_some()
            || fail.enum_name.is_some()
            || ok.ctor != "Ok"
            || fail.ctor != "Err"
        {
            return false;
        }
        if fail.binders.len() != 1
            || !fail.binders[0].starts_with("__pruv_try_e")
            || fail.body.len() != 1
        {
            return false;
        }
        let returns_err = matches!(&fail.body[0], Stmt::Return(Return { value: Some(Expr::Ctor(c)), .. })
            if c.name == "Err" && matches!(c.arg.as_deref(), Some(Expr::Var(v)) if v.name == fail.binders[0]));
        if !returns_err {
            return false;
        }
        let Some(binder) = ok.binders.first() else {
            return true;
        };
        let view_payload = expr_ty(&x.scrutinee)
            .as_deref()
            .is_some_and(crate::borrowed::is_view_wrapper);
        let value = match ok.body.first() {
            Some(Stmt::Let(l)) if (l.borrowed && !view_payload) || self.stack.contains(l) => {
                return false
            }
            Some(Stmt::Let(l)) => &l.value,
            Some(Stmt::Assign(a)) => &a.value,
            _ => return false,
        };
        matches!(value, Expr::Var(v) if &v.name == binder)
            && !self.is_ext(expr_ty(value).as_deref())
    }

    /// `e?` as the hand-written Rust `?` (`From` is the identity: try_arms requires the same error type). The Ok
    /// arm holds the rest of the block, so it follows at the same level: `f(..)?;` for a unit Ok, else the first
    /// statement of the rest takes `f(..)?` in place of the binder (`let x: T = f(..)?;` / `x = f(..)?;`).
    fn try_stmt(&mut self, x: &Match, ind: usize) -> R<()> {
        let ok = &x.arms[0];
        let value = format!("{}?", self.e(&x.scrutinee)?);
        match ok.binders.first() {
            Some(binder) => {
                self.try_values.insert(binder.clone(), value);
            }
            None => self.emit(ind, &format!("{value};")),
        }
        self.block(&ok.body, ind)
    }

    fn match_ext(&mut self, x: &Match, ind: usize) -> R<()> {
        let sty = key_name(expr_ty(&x.scrutinee).as_deref().unwrap_or("")).to_string();
        // Consuming match: a match on an owned local that no arm and no later statement names again (dead_after) is
        // that local's last use, so it is matched by value and payloads bind as owned values a return or copy moves.
        let mut consume = !x.borrow
            && match &x.scrutinee {
                // G-DB16-1: an arm that moves an array binder consumes the scrutinee, also under cost metering
                Expr::Var(v) => {
                    match_moves_binder_with(x, &|t| self.is_ext(Some(t)))
                        || (!self.cost
                            && !self.view_wrappers
                            && !self.value_view
                            && self.dead_after(&v.name))
                }
                _ => false,
            };
        if consume {
            let mut named = HashSet::new();
            for a in &x.arms {
                named.extend(a.binders.iter().cloned());
                crate::refine::stmt_names(&a.body, &mut named);
            }
            if let Expr::Var(v) = &x.scrutinee {
                consume = consume && !named.contains(&v.name);
            }
        }
        let sv = if consume {
            self.e(&x.scrutinee)?
        } else {
            self.view(&x.scrutinee)?
        };
        self.emit(ind, &format!("match {} {{", sv));
        for a in &x.arms {
            let name = match &a.enum_name {
                None => a.ctor.clone(),
                Some(en) => format!("{}::{}", en, a.ctor),
            };
            let pat = if a.binders.is_empty() && a.enum_name.is_none() && a.ctor == "Ok" {
                "Ok(())".to_string()
            } else if a.binders.is_empty() {
                name
            } else {
                format!("{}({})", name, a.binders.join(", "))
            };
            self.emit(ind + 1, &format!("{} => {{", pat));
            let saved_vars = self.vars.clone();
            let saved_refs = self.refs.clone();
            let saved_pinned = self.pinned.clone();
            let saved_owned = self.owned_binders.clone();
            // the local a field-path scrutinee (h.e) borrows from is pinned too
            let mut root = &x.scrutinee;
            while let Expr::FieldAccess(f) = root {
                root = &*f.base;
            }
            let root = match root {
                Expr::Var(v) => Some(v.name.as_str()),
                Expr::Call(call)
                    if call.name == "vec_get"
                        && !self.fmap.contains_key(&call.name)
                        && call
                            .ty
                            .as_deref()
                            .is_some_and(|ty| self.is_recursive(ty) || self.is_ext(Some(ty))) =>
                {
                    crate::check::place_root(&call.args[0])
                }
                _ => None,
            };
            if let Some(root) = root {
                self.pinned.insert(root.to_string());
            }
            let fields: Vec<FieldDecl> = k_variant(&self.table, &sty, &a.ctor)?.fields.clone();
            for (b, fd) in a.binders.iter().zip(fields.iter()) {
                let ft = fd.ty.as_str();
                if crate::check::mutable_variant_vector(x, a, ft) {
                    self.refs.insert(b.clone());
                    self.inouts.insert(b.clone());
                } else if self.is_ext(Some(ft)) && consume {
                    let boxed = self
                        .boxed
                        .contains(&format!("{}::{}.{}", sty, a.ctor, fd.name));
                    // P8a: a tuple key spells as a native Rust tuple, a user type as its name (rty covers both)
                    self.emit(
                        ind + 2,
                        &format!(
                            "let {}: {} = {}{};",
                            b,
                            rty(ft, false),
                            if boxed { "*" } else { "" },
                            b
                        ),
                    );
                    self.refs.remove(b);
                    self.owned_binders.insert(b.clone()); // LB9 (R-6g8-4)
                } else if self.is_ext(Some(ft)) {
                    self.emit(ind + 2, &format!("let {}: &{} = {};", b, rty(ft, false), b));
                    self.refs.insert(b.clone());
                } else if !consume
                    && (is_array_name(ft) || ft == "str" || key_is_collection_owner(ft))
                {
                    self.emit(ind + 2, &format!("let {}: {} = {};", b, rty(ft, true), b));
                    self.refs.insert(b.clone());
                } else if consume {
                    self.emit(ind + 2, &format!("let {}: {} = {};", b, rty(ft, false), b));
                    self.refs.remove(b);
                } else {
                    self.emit(ind + 2, &format!("let {}: {} = *{};", b, rty(ft, false), b));
                    self.refs.remove(b);
                }
                self.vars.insert(b.clone(), fd.ty.clone());
            }
            self.block_in(&a.body, ind + 2, &a.binders, false)?;
            if x.borrow {
                for b in &a.binders {
                    self.inouts.remove(b);
                }
            }
            self.vars = saved_vars;
            self.refs = saved_refs;
            self.pinned = saved_pinned;
            self.owned_binders = saved_owned;
            self.emit(ind + 1, "}");
        }
        self.emit(ind, "}");
        Ok(())
    }

    /// P3-S1: Rust element type of a stack array declaration
    fn stack_elem(&self, x: &Let) -> String {
        match x.ty.as_str() {
            "array_bool" => "bool".to_string(),
            "array_u8" => "u8".to_string(),
            "array_u16" => "u16".to_string(),
            _ => self.storage.layout_of(x).to_string(),
        }
    }

    fn stack_type(&self, x: &Let) -> String {
        format!("[{}; {}]", self.stack_elem(x), self.stack.length(x))
    }

    /// P3-S1: fixed-size array initializer; the fill value is evaluated first, once (n is a literal)
    fn stack_init(&mut self, x: &Let) -> R<String> {
        let n = self.stack.length(x);
        let elem = self.stack_elem(x);
        let v = match &x.value {
            Expr::Call(c) if c.name == "sha256" => {
                let bytes = self.arr_ref(&c.args[0])?;
                return Ok(format!(
                    "<::sha2::Sha256 as ::sha2::Digest>::digest({bytes}).into()"
                ));
            }
            Expr::Call(c) => self.e(&c.args[1])?,
            _ => return Err("stack array without alloc".to_string()),
        };
        if elem == "bool" {
            return Ok(format!("{{ let pruv_v: bool = {}; [pruv_v; {}] }}", v, n));
        }
        let chk = if self.verified || x.ty == "array" {
            String::new()
        } else {
            buffer_elem_check(&elem, "pruv_v")
        };
        let cast = if elem == "i64" {
            String::new()
        } else {
            format!(" as {}", elem)
        };
        Ok(format!(
            "{{ let pruv_v: i64 = {}; {}[pruv_v{}; {}] }}",
            v, chk, cast, n
        ))
    }

    fn place_path(&self, place: &Expr) -> R<String> {
        let (root, path) = crate::check::field_place(place);
        let Expr::Var(root) = root else {
            return Err("invalid place root".into());
        };
        if path.is_empty() && self.inouts.contains(&root.name) {
            return Ok(format!("(*{})", root.name));
        }
        Ok(std::iter::once(root.name.as_str())
            .chain(path.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join("."))
    }

    fn place_ref(&mut self, place: &Expr) -> R<String> {
        match place {
            Expr::Call(c) if crate::ast::PlaceIf::matches(c) => Ok(format!(
                "if {} {{ {} }} else {{ {} }}",
                self.e(&c.args[0])?,
                self.place_ref(&c.args[1])?,
                self.place_ref(&c.args[2])?
            )),
            Expr::Index(i) => {
                let arr = self.place_path(&i.array)?;
                let idx = if self.verified {
                    self.idx_usize(&i.index)?
                } else {
                    self.idx_i64(&i.index)?
                };
                if self.verified {
                    Ok(format!(
                        "{{ let pruv_pi = {idx}; unsafe {{ {arr}.get_unchecked_mut(pruv_pi) }} }}"
                    ))
                } else {
                    Ok(format!(
                        "{{ let pruv_pi = pruv_idx({idx}, {arr}.len()); &mut {arr}[pruv_pi] }}"
                    ))
                }
            }
            Expr::Var(v) if self.inouts.contains(&v.name) => Ok(format!("&mut *{}", v.name)),
            _ => Ok(format!("&mut {}", self.place_path(place)?)),
        }
    }

    fn stmt(&mut self, st: &Stmt, ind: usize) -> R<()> {
        if matches!(st,Stmt::ExprStmt(s) if matches!(&s.expr,Expr::Call(c) if self.prog.closures.havocs.contains(&c.name)))
        {
            return Ok(());
        }
        match st {
            Stmt::Let(x) if x.is_place() => {
                let Expr::InoutArg(arg) = &x.value else {
                    unreachable!()
                };
                let place = self.place_ref(&arg.expr)?;
                let mutable = if x.mutable { "mut " } else { "" };
                self.emit(ind, &format!("let {mutable}{} = {place};", x.name));
                self.vars.insert(x.name.clone(), x.ty.clone());
                self.refs.remove(&x.name);
                self.inouts.insert(x.name.clone());
            }
            Stmt::Let(x) if self.stack.contains(x) && !self.resize_slots.contains(&x.name) => {
                let init = self.stack_init(x)?;
                let line = format!(
                    "let {}{}: {} = {};",
                    if x.mutable { "mut " } else { "" },
                    x.name,
                    self.stack_type(x),
                    init
                );
                self.emit(ind, &line);
                self.vars.insert(x.name.clone(), x.ty.clone());
                self.refs.remove(&x.name);
            }
            Stmt::Let(x) if self.small_o.as_deref() == Some(x.name.as_str()) => {
                let (n0, v0) = match &x.value {
                    Expr::Call(c) if c.args.len() == 2 => {
                        let n0 = self.idx_i64(&c.args[0])?;
                        let v0 = self.e(&c.args[1])?;
                        (n0, v0)
                    }
                    _ => return Err("codegen: internal error: small alloc".to_string()),
                };
                let el = self.small_elem;
                let cast = if el == "i64" {
                    String::new()
                } else {
                    format!(" as {}", el)
                };
                self.emit(
                    ind,
                    &format!(
                        "let {}: &mut [{}] = {{ let pruv_n: i64 = {}; let pruv_v: i64 = {}; let pruv_s: &mut [{}] = &mut pruv_sb[..pruv_n as usize]; pruv_s.fill(pruv_v{}); pruv_s }};",
                        x.name, el, n0, v0, el, cast
                    ),
                );
                self.vars.insert(x.name.clone(), x.ty.clone());
                self.refs.remove(&x.name);
            }
            Stmt::Let(x) if self.small.sites.contains_key(&(x as *const Let as usize)) => {
                let (_, k, el) = self.small.sites[&(x as *const Let as usize)].clone();
                if let Expr::Call(c) = &x.value {
                    self.small_call = c as *const Call as usize;
                }
                self.small_buf = x.name.clone();
                let call = self.e(&x.value);
                self.small_call = 0;
                let call = call?;
                self.emit(
                    ind,
                    &format!(
                        "let mut pruv_sb_{}: [{}; {}] = [0{}; {}];",
                        x.name, el, k, el, k
                    ),
                );
                self.emit(ind, &format!("let pruv_sl_{}: usize = {};", x.name, call));
                self.emit(
                    ind,
                    &format!(
                        "let {}: &[{}] = &pruv_sb_{}[..pruv_sl_{}];",
                        x.name, el, x.name, x.name
                    ),
                );
                self.vars.insert(x.name.clone(), x.ty.clone());
                self.refs.remove(&x.name);
            }
            Stmt::Let(x) if self.static_strs.contains(&x.name) => {
                // LB9 SL (R-6g8-3): `let x = "lit";`
                if let Expr::StrLit(v) = &x.value {
                    let m = if x.mutable { "mut " } else { "" }; // STR-COPY-1
                    self.emit(
                        ind,
                        &format!("let {m}{}: &'static str = {};", x.name, lit_str(&v.value)),
                    );
                } else if let Some(v) = self.lit_call(&x.value)? {
                    self.emit(ind, &format!("let {}: &'static str = {};", x.name, v));
                // STR-LIT-1
                } else if static_select(&x.value) {
                    // LG7-12: a value `if` / `match` choosing static text, hand `let x: &'static str = if c { "a" } else { "b" };`
                    let v = self.static_arm_e(&x.value)?;
                    let v = v
                        .strip_prefix('(')
                        .and_then(|v| v.strip_suffix(')'))
                        .map_or(v.clone(), str::to_string);
                    self.emit(ind, &format!("let {}: &'static str = {};", x.name, v));
                } else {
                    // R-6g9-19: the call of a static text fn
                    let v = self.e(&x.value)?;
                    self.emit(ind, &format!("let {}: &'static str = {};", x.name, v));
                }
                self.vars.insert(x.name.clone(), x.ty.clone());
                self.refs.insert(x.name.clone());
            }
            Stmt::Let(x) if crate::borrowed::key_table(x) => {
                let ty = Self::key_table_rty(&x.ty, "&");
                let value = if matches!(&x.value, Expr::Call(c) if crate::borrowed::key_call(c) && matches!(c.name.as_str(), "map_new" | "set_new"))
                {
                    "::std::default::Default::default()".into()
                } else {
                    self.e(&x.value)?
                };
                let mutable = if x.mutable { "mut " } else { "" };
                self.emit(ind, &format!("let {mutable}{}: {ty} = {value};", x.name));
                self.vars.insert(x.name.clone(), x.ty.clone());
                self.refs.remove(&x.name);
            }
            Stmt::Let(x)
                if crate::borrowed::is_view_list(x) || crate::borrowed::is_record_view_list(x) =>
            {
                // R-6g9-10 (4.4b-NV): a local list of borrowed str views is the hand `Vec<&str>`
                let elem = if crate::borrowed::is_record_view_list(x) {
                    self.rt(&GType::from_key(&x.ty).args[0].to_key(), false)
                } else if crate::borrowed::is_byte_view_list(x) {
                    "[u8]".into()
                } else {
                    "str".into()
                };
                self.emit(
                    ind,
                    &format!(
                        "let mut {}: ::std::vec::Vec<&{elem}> = ::std::vec::Vec::new();",
                        x.name
                    ),
                );
                self.vars.insert(x.name.clone(), x.ty.clone());
                self.refs.remove(&x.name);
                self.view_lists.insert(x.name.clone());
                if elem == "[u8]" {
                    self.byte_view_lists.insert(x.name.clone());
                }
            }
            Stmt::Let(x) => {
                self.moving = self.last_copy(&x.name, &x.value);
                let v = if x.borrowed && !crate::borrowed::is_view_wrapper(&x.ty) {
                    self.borrowed_value(&x.value)
                } else if crate::borrowed::option_str_place_view(x) {
                    // SD-LANG-30 (R-6e-31l): the view of an `Option<String>` place
                    self.e(&x.value).map(|p| format!("{p}.as_deref()"))
                } else {
                    self.own_e(&x.value)
                };
                self.moving.clear();
                let v = v?;
                let mutable = x.mutable || self.field_moved.contains(&x.name);
                let mut binding = format!("{}{}", if mutable { "mut " } else { "" }, x.name);
                if !matches!(&x.value, Expr::Move(m) if !m.fields.is_empty()) {
                    binding.push_str(": ");
                    if x.borrowed && self.plain_record(&x.ty) {
                        binding.push_str(&format!("&{}", rty(&x.ty, false))); // R-6g9-21: a `ref S` local of a plain struct
                    } else {
                        binding.push_str(&self.rt_width(
                            &x.ty,
                            x.borrowed,
                            self.storage.layout_of(x),
                        ));
                    }
                }
                self.emit(ind, &format!("let {binding} = {v};"));
                self.vars.insert(x.name.clone(), x.ty.clone());
                if x.borrowed && !crate::borrowed::is_view_wrapper(&x.ty) {
                    self.refs.insert(x.name.clone());
                } else {
                    self.refs.remove(&x.name);
                }
                if x.borrowed && self.plain_record(&x.ty) {
                    self.struct_refs.insert(x.name.clone());
                } else {
                    self.struct_refs.remove(&x.name);
                }
            }
            Stmt::Assign(x) if self.static_strs.contains(&x.name) => {
                // STR-COPY-1: a mutable static text local takes the literal's &'static str
                let Expr::StrLit(v) = &x.value else {
                    return Err(format!("internal: static text assign {}", x.name).into());
                };
                self.emit(ind, &format!("{} = {};", x.name, lit_str(&v.value)));
            }
            Stmt::Assign(x) => {
                self.moving = self.last_copy(&x.name, &x.value);
                if let Expr::Call(call) = &x.value {
                    if !self.cost
                        && self.moving.is_empty()
                        && matches!(call.name.as_str(), "resize" | "truncate")
                        && !self.fmap.contains_key(&call.name)
                        && !self.refs.contains(&x.name)
                        && (!self.params.contains(&x.name)
                            || self.take_arrays.contains(&x.name)
                            || self.resizable_inouts.contains(&x.name))
                    {
                        let source = arg(&call.args, 0)?;
                        let same_place = match source {
                            Expr::Var(v) => v.name == x.name,
                            Expr::Move(m) => m.name == x.name && m.fields.is_empty(),
                            _ => false,
                        };
                        if same_place && expr_ty(source).as_deref().is_some_and(is_array_name) {
                            let v = self.array_resize_expr(&x.value, call, &x.name)?;
                            self.emit(ind, &v);
                            return Ok(());
                        }
                    }
                }
                if let Expr::Call(call) = &x.value {
                    // LG1 MI: `m = map_insert::<K, V>(move m, k, v)` inserts in place on the local
                    if self.map_insert_in_place(ind, &x.name, &[], call)? {
                        self.moving.clear();
                        return Ok(());
                    }
                    if self.push_char_in_place(ind, &x.name, &[], call)? {
                        self.moving.clear();
                        return Ok(());
                    }
                    // VEC-PUSH-1: `w = vec_push::<T>(move w, x)` on a local pushes in place, like the field place
                    let pushed = self.vec_push_in_place(ind, &x.name, &[], call);
                    if !matches!(pushed, Ok(false)) {
                        self.moving.clear();
                        pushed?;
                        return Ok(());
                    }
                }
                let v = self.own_e(&x.value);
                self.moving.clear();
                let v = v?;
                // A straight-line replacement starts a new lifetime. A nested
                // write must still update the binding visible after the join.
                let target = if self.inouts.contains(&x.name) {
                    format!("*{}", x.name)
                } else if self.frames.len() == 1
                    && self
                        .vars
                        .get(&x.name)
                        .is_some_and(|ty| crate::borrowed::is_option_str_view(ty))
                {
                    format!("let mut {}", x.name)
                } else {
                    x.name.clone()
                };
                self.emit(ind, &format!("{} = {};", target, v));
            }
            Stmt::FieldAssign(x) => {
                // R-6g9-6: store a slice or str view directly, without an owned temporary.
                if x.ref_store
                    && expr_ty(&x.value)
                        .as_deref()
                        .is_some_and(crate::borrowed::is_view_base)
                {
                    let value = self.borrowed_value(&x.value)?;
                    self.emit(
                        ind,
                        &format!("{}.{} = {};", x.name, x.fields.join("."), value),
                    );
                    return Ok(());
                }
                if let Expr::Call(call) = &x.value {
                    // LG1 MI: `P.f = map_insert::<K, V>(move P.f, k, v)` inserts in place on the field
                    if self.map_insert_in_place(ind, &x.name, &x.fields, call)? {
                        return Ok(());
                    }
                    if self.push_char_in_place(ind, &x.name, &x.fields, call)? {
                        return Ok(());
                    }
                    if self.vec_push_in_place(ind, &x.name, &x.fields, call)? {
                        return Ok(());
                    }
                    if !self.cost
                        && matches!(call.name.as_str(), "resize" | "truncate")
                        && !self.fmap.contains_key(&call.name)
                        && expr_ty(&x.value).as_deref().is_some_and(is_array_name)
                        && same_field_path(arg(&call.args, 0)?, &x.name, &x.fields)
                        && !(!self.boxed.is_empty() && self.path_boxed(&x.name, &x.fields))
                    {
                        // LG34 (G-LG32-3): `x.f = resize(x.f, n, v)` grows the field in place, like the plain-name assign
                        let place = format!("{}.{}", x.name, x.fields.join("."));
                        let v = self.array_resize_expr(&x.value, call, &place)?;
                        self.emit(ind, &v);
                        return Ok(());
                    }
                }
                if expr_ty(&x.value).as_deref().is_some_and(key_is_collection)
                    || (self.inouts.contains(&x.name) && !self.path_boxed(&x.name, &x.fields))
                {
                    let v = self.own_e(&x.value)?;
                    self.emit(ind, &format!("{}.{} = {};", x.name, x.fields.join("."), v));
                    return Ok(());
                }
                // Fully evaluate the right-hand side into a temporary, then store
                let decl = match expr_ty(&x.value) {
                    Some(t) => format!("let pruv_v: {} = ", rty(t, false)),
                    None => "let pruv_v = ".to_string(),
                };
                let mut stored = "pruv_v".to_string();
                if !self.boxed.is_empty() && self.path_boxed(&x.name, &x.fields) {
                    stored = "::std::boxed::Box::new(pruv_v)".to_string(); // the assigned field is a recursive (Box) edge
                }
                let v = self.own_e(&x.value)?;
                self.emit(
                    ind,
                    &format!(
                        "{{ {}{}; {}.{} = {}; }}",
                        decl,
                        v,
                        x.name,
                        x.fields.join("."),
                        stored
                    ),
                );
            }
            Stmt::IndexAssign(x)
                if !self.mut_slots.is_empty()
                    && self
                        .mut_slot(
                            &std::iter::once(x.name.as_str())
                                .chain(x.fields.iter().map(|f| f.as_str()))
                                .collect::<Vec<_>>()
                                .join("."),
                        )
                        .is_some() =>
            {
                // P16: the rewritten `*x = e` of an iter_mut body
                let key = std::iter::once(x.name.as_str())
                    .chain(x.fields.iter().map(|f| f.as_str()))
                    .collect::<Vec<_>>()
                    .join(".");
                let (binder, stored, ty) = self.mut_slot(&key).unwrap();
                let v = self.e(&x.value)?;
                if stored != ty {
                    // safe mode checks the element range like `pruv_set_u8` / `pruv_set_u16` of the index store
                    let chk = if self.verified {
                        String::new()
                    } else {
                        buffer_elem_check(&stored, "pruv_v")
                    };
                    if chk.is_empty() {
                        self.emit(ind, &format!("*{binder} = ({v}) as {stored};"));
                    } else {
                        self.emit(
                            ind,
                            &format!(
                                "{{ let pruv_v: i64 = {v}; {chk}*{binder} = pruv_v as {stored}; }}"
                            ),
                        );
                    }
                } else {
                    self.emit(ind, &format!("*{binder} = {v};"));
                }
            }
            Stmt::IndexAssign(x) if !x.fields.is_empty() => {
                // LG4: `p.a.b[i] = e` on the place `p.a.b` (auto-deref through `&mut S` and Box edges)
                let i = self.idx_i64(&x.index)?;
                let v = self.own_e(&x.value)?;
                let place = format!("{}.{}", x.name, x.fields.join("."));
                let fty = self.field_path_ty(&x.name, &x.fields);
                if let Some(elem) = fty.as_deref().and_then(direct_store_elem) {
                    let elem = rty_g(&elem, false);
                    let text = if self.verified {
                        format!("{{ let pruv_i: i64 = {i}; let pruv_x: {elem} = {v}; unsafe {{ *{place}.get_unchecked_mut(pruv_i as usize) = pruv_x; }} }}")
                    } else {
                        format!("{{ let pruv_i: i64 = {i}; let pruv_x: {elem} = {v}; let pruv_k = pruv_idx(pruv_i, {place}.len()); {place}[pruv_k] = pruv_x; }}")
                    };
                    self.emit(ind, &text);
                    return Ok(());
                }
                let elem = fty.as_deref().and_then(array_elem_name).unwrap_or("i64");
                let is_bool = fty.as_deref() == Some("array_bool");
                let text = if is_bool {
                    if self.verified {
                        format!("{{ let pruv_i: i64 = {}; let pruv_x: bool = {}; unsafe {{ *{}.get_unchecked_mut(pruv_i as usize) = pruv_x; }} }}", i, v, place)
                    } else {
                        format!("{{ let pruv_i: i64 = {}; let pruv_x: bool = {}; pruv_set_bool(&mut {}, pruv_i, pruv_x); }}", i, v, place)
                    }
                } else if matches!(elem, "u8" | "u16") {
                    if self.verified {
                        format!("{{ let pruv_i: i64 = {}; let pruv_x: i64 = {}; unsafe {{ *{}.get_unchecked_mut(pruv_i as usize) = pruv_x as {elem}; }} }}", i, v, place)
                    } else {
                        format!("{{ let pruv_i: i64 = {}; let pruv_x: i64 = {}; pruv_set_{elem}(&mut {}, pruv_i, pruv_x); }}", i, v, place)
                    }
                } else if self.verified {
                    format!("{{ let pruv_i: i64 = {}; let pruv_x: i64 = {}; unsafe {{ *{}.get_unchecked_mut(pruv_i as usize) = pruv_x; }} }}", i, v, place)
                } else {
                    format!("{{ let pruv_i: i64 = {}; let pruv_x: i64 = {}; pruv_set(&mut {}, pruv_i, pruv_x); }}", i, v, place)
                };
                self.emit(ind, &text);
            }
            Stmt::IndexAssign(x)
                if self
                    .vars
                    .get(&x.name)
                    .and_then(|t| direct_store_elem(t))
                    .is_some() =>
            {
                // P7-1: index and value first, then the store (the value may read the array)
                let elem = rty_g(&direct_store_elem(&self.vars[&x.name]).unwrap(), false);
                let v = |s: &mut Self| s.own_e(&x.value);
                if self.verified {
                    let i = self.idx_usize(&x.index)?;
                    let v = v(self)?;
                    self.emit(ind, &format!("{{ let pruv_i: usize = {i}; let pruv_x: {elem} = {v}; unsafe {{ *{}.get_unchecked_mut(pruv_i) = pruv_x; }} }}", x.name));
                } else {
                    let i = self.idx_i64(&x.index)?;
                    let v = v(self)?;
                    self.emit(ind, &format!("{{ let pruv_i: i64 = {i}; let pruv_x: {elem} = {v}; let pruv_k = pruv_idx(pruv_i, {}.len()); {}[pruv_k] = pruv_x; }}", x.name, x.name));
                }
            }
            Stmt::IndexAssign(x) => {
                let elem = self
                    .vars
                    .get(&x.name)
                    .and_then(|t| array_elem_name(t))
                    .unwrap_or("i64");
                if self.verified
                    && expr_ty(&x.index).as_deref() == Some("usize")
                    && matches!(elem, "u8" | "u16")
                {
                    let index = self.e(&x.index)?;
                    let value = match &x.value {
                        Expr::IntLit(lit)
                            if lit
                                .value
                                .parse::<u64>()
                                .is_ok_and(|v| v <= if elem == "u8" { 255 } else { 65535 }) =>
                        {
                            format!("{}{elem}", lit.value)
                        }
                        other => format!("({}) as {elem}", self.e(other)?),
                    };
                    self.emit(ind, &format!("{{ let pruv_i = {index}; let pruv_v = {value}; unsafe {{ *{}.get_unchecked_mut(pruv_i) = pruv_v; }} }}", x.name));
                    return Ok(());
                }
                let i = self.idx_i64(&x.index)?;
                let v = self.e(&x.value)?;
                let is_bool = self.vars.get(&x.name).map(|t| t.as_str()) == Some("array_bool"); // G2 A5
                if is_bool {
                    if self.verified {
                        self.emit(
                            ind,
                            &format!(
                                "{{ let pruv_i: i64 = {}; let pruv_x: bool = {}; unsafe {{ *{}.get_unchecked_mut(pruv_i as usize) = pruv_x; }} }}",
                                i, v, x.name
                            ),
                        );
                    } else {
                        self.emit(
                            ind,
                            &format!(
                                "{{ let pruv_i: i64 = {}; let pruv_x: bool = {}; pruv_set_bool({}, pruv_i, pruv_x); }}",
                                i, v, self.mut_ref(&x.name)
                            ),
                        );
                    }
                } else if matches!(elem, "u8" | "u16") {
                    if self.verified {
                        self.emit(
                            ind,
                            &format!(
                                "{{ let pruv_i: i64 = {}; let pruv_x: i64 = {}; unsafe {{ *{}.get_unchecked_mut(pruv_i as usize) = pruv_x as {elem}; }} }}",
                                i, v, x.name
                            ),
                        );
                    } else {
                        self.emit(
                            ind,
                            &format!(
                                "{{ let pruv_i: i64 = {}; let pruv_x: i64 = {}; pruv_set_{elem}({}, pruv_i, pruv_x); }}",
                                i, v, self.mut_ref(&x.name)
                            ),
                        );
                    }
                } else if self.verified {
                    self.emit(
                        ind,
                        &format!(
                            "{{ let pruv_i: i64 = {}; let pruv_x: i64 = {}; unsafe {{ *{}.get_unchecked_mut(pruv_i as usize) = pruv_x{}; }} }}",
                            i, v, x.name, if self.storage.layout_of(x) != "i64" { format!(" as {}", self.storage.layout_of(x)) } else { String::new() }
                        ),
                    );
                } else {
                    // Temporaries first: `&mut a` must not be alive while the index and value read `a`
                    self.emit(
                        ind,
                        &format!(
                            "{{ let pruv_i: i64 = {}; let pruv_x: i64 = {}; pruv_set({}, pruv_i, pruv_x); }}",
                            i, v, self.mut_ref(&x.name)
                        ),
                    );
                }
            }
            Stmt::If(x) if crate::check::for_loop_of(x).is_some() => self.for_loop(x, ind)?,
            Stmt::If(x) => {
                let c = self.e(&x.cond)?;
                self.emit(ind, &format!("if {} {{", c));
                let prev = std::mem::replace(&mut self.utf8_ok, utf8_checked(x));
                self.block(&x.then, ind + 1)?;
                self.utf8_ok = prev;
                if x.capacity_guard {
                    self.emit(ind, "} else {");
                    self.emit(
                        ind + 1,
                        r#"panic!("pruv: arithmetic error: push length exceeds 2^40");"#,
                    );
                } else if !x.els.is_empty() {
                    self.emit(ind, "} else {");
                    self.block(&x.els, ind + 1)?;
                }
                self.emit(ind, "}");
            }
            Stmt::Break(j) | Stmt::Continue(j) => {
                let kw = if matches!(st, Stmt::Break(_)) {
                    "break"
                } else {
                    "continue"
                };
                match &j.label {
                    Some(l) => self.emit(ind, &format!("{} '{};", kw, l)),
                    None => self.emit(ind, &format!("{};", kw)),
                }
            }
            Stmt::While(x)
                if x.let_head().is_some_and(|m| {
                    !self.cost
                        && m.arms.len() >= 2
                        && self.map_match_call(m).is_none()
                        && !self.is_ext(expr_ty(&m.scrutinee).as_deref())
                        && !self.try_match(m)
                }) =>
            {
                // P8b: `'l: while let P = e { B }`; the head match prints the loop line (Stmt::Match, WhileLet)
                let mut exits = HashSet::new();
                loop_exits(x, &mut exits);
                self.exits.extend(exits.iter().copied());
                self.while_let = Some(loop_label(&x.label));
                let r = self.block_in(&x.body, ind, &[], true);
                self.while_let = None;
                self.exits.retain(|a| !exits.contains(a));
                r?;
            }
            Stmt::While(x) if self.cost && x.let_head().is_some() && !self.let_tick => {
                // P8b: a failed `while let` head costs no iteration; arm 0 charges instead (While::cost_let_loop)
                let w = x.cost_let_loop().expect("let head");
                self.let_tick = true;
                let r = self.stmt(&Stmt::While(w), ind);
                self.let_tick = false;
                r?;
            }
            Stmt::While(x) => {
                if x.bare {
                    // SD-LANG-4 (R-6r-4): rustc sees a `loop` with no `break` as diverging, as the checker does
                    self.emit(ind, &format!("{}loop {{", loop_label(&x.label)));
                } else {
                    let c = self.e(&x.cond)?;
                    self.emit(ind, &format!("{}while {} {{", loop_label(&x.label), c));
                }
                let tick = !std::mem::take(&mut self.let_tick);
                if self.cost && tick {
                    self.emit(ind + 1, &Self::cost_add("1"));
                }
                let mut exits = HashSet::new();
                if !self.cost {
                    loop_exits(x, &mut exits);
                }
                self.exits.extend(exits.iter().copied());
                let r = self.block_in(&x.body, ind + 1, &[], true);
                self.exits.retain(|a| !exits.contains(a));
                r?;
                self.emit(ind, "}");
            }
            Stmt::ForMap(x) => {
                let place = self.e(&x.place)?;
                let place_ty = GType::from_key(expr_ty(&x.place).as_deref().unwrap_or(""));
                let val_ty = place_ty.args[1].to_key();
                let scalar = matches!(val_ty.as_str(), "i64" | "bool" | "u32");
                let consuming = matches!(x.place, Expr::Move(_));
                let pattern = if scalar && !consuming { "&" } else { "" };
                let iter = if consuming { "" } else { ".iter()" };
                self.emit(
                    ind,
                    &format!(
                        "for ({}, {}{}) in {}{} {{",
                        x.key, pattern, x.val, place, iter
                    ),
                );
                let saved_vars = self.vars.clone();
                let saved_refs = self.refs.clone();
                self.vars.insert(x.key.clone(), place_ty.args[0].to_key());
                self.vars.insert(x.val.clone(), val_ty.clone());
                if !consuming {
                    self.refs.insert(x.key.clone());
                }
                if !scalar && !consuming {
                    self.refs.insert(x.val.clone());
                    if !self.is_ext(Some(&val_ty)) {
                        self.map_views.insert(x.val.clone());
                    }
                }
                let result = self.block_in(&x.body, ind + 1, &[], true);
                self.map_views.remove(&x.val);
                self.vars = saved_vars;
                self.refs = saved_refs;
                result?;
                self.emit(ind, "}");
            }
            Stmt::Return(x)
                if self.small_o.is_some()
                    && matches!(&x.value, Some(Expr::Var(v)) if Some(v.name.as_str()) == self.small_o.as_deref()) =>
            {
                let o = self.small_o.clone().unwrap_or_default();
                self.emit(ind, &format!("return {}.len();", o));
            }
            Stmt::Return(x) if self.cost => {
                self.moving = self.return_movable(x.value.as_ref());
                if let Some(v) = &x.value {
                    let t = if self.returns_view() {
                        self.borrowed_value(v)?
                    } else {
                        self.own_e(v)?
                    };
                    self.emit(ind, &format!("let pruv_return = {};", t));
                }
                self.moving.clear();
                self.emit(ind, Self::cost_check());
                self.emit(
                    ind,
                    if x.value.is_some() {
                        "return pruv_return;"
                    } else {
                        "return;"
                    },
                );
            }
            Stmt::Return(Return {
                value: Some(Expr::StrLit(v)),
                ..
            }) if self.lit_twin
                || self
                    .fmap
                    .get(&self.function_name)
                    .is_some_and(|f| static_str_fn(f)) =>
            {
                self.emit(ind, &format!("return {};", lit_str(&v.value))); // R-6g9-19
            }
            Stmt::Return(Return {
                value: Some(v @ Expr::Index(_)),
                ..
            }) if self
                .fmap
                .get(&self.function_name)
                .is_some_and(|f| static_table_fn(f)) =>
            {
                let text = self.borrowed_value(v)?;
                self.emit(ind, &format!("return {text};"));
            }
            Stmt::Return(Return {
                value: Some(Expr::Ctor(c)),
                ..
            }) if self
                .fmap
                .get(&self.function_name)
                .is_some_and(|f| crate::borrowed::record_result(f).is_some()) =>
            {
                if let Some(a) = &c.arg {
                    let place = self.e(a)?;
                    self.emit(
                        ind,
                        &format!("return ::std::option::Option::Some(&({place}));"),
                    );
                } else {
                    self.emit(ind, "return ::std::option::Option::None;");
                }
            }
            Stmt::Return(x) => match &x.value {
                None => self.emit(ind, "return;"),
                Some(v) => {
                    self.moving = self.return_movable(Some(v));
                    self.value_sole = !self.returns_view()
                        && matches!(v, Expr::Call(c) if crate::ast::ValueMatch::matches(c));
                    let t = if self.returns_view() {
                        self.borrowed_value(v)
                    } else {
                        self.own_e(v)
                    };
                    self.value_sole = false;
                    let t = t?;
                    self.moving.clear();
                    self.emit(ind, &format!("return {};", t));
                }
            },
            Stmt::Assert(_) => {}
            Stmt::Par(p) => self.parallel(p, ind)?,
            Stmt::ExprStmt(ExprStmt {
                expr: Expr::Call(c),
                ..
            }) if crate::ast::ValueMatch::is_yield(c) => {
                // P9a-6 remaining: the arm value of a value `match` printed through the statement form (tail expression)
                let view = std::mem::take(&mut self.view_yield);
                let st = std::mem::take(&mut self.static_yield); // LG7-12
                let t = if view {
                    self.borrowed_value(&c.args[0])
                } else if st {
                    self.static_arm_e(&c.args[0])
                } else if self.wide_yield.is_some() {
                    self.e_inner(&c.args[0], self.wide_yield)
                } else {
                    self.e(&c.args[0])
                };
                self.static_yield = st;
                self.view_yield = view;
                let t = t?;
                self.emit(ind, &t);
            }
            Stmt::ExprStmt(x) => {
                let t = self.e(&x.expr)?;
                self.emit(ind, &format!("{};", t));
            }
            Stmt::Match(x) if self.map_match_call(x).is_some() => {
                self.match_map(x, ind)?;
            }
            Stmt::Match(x) if self.is_ext_decl(expr_ty(&x.scrutinee).as_deref()) => {
                self.match_ext(x, ind)?;
            }
            Stmt::Match(x) if self.try_match(x) => {
                self.try_stmt(x, ind)?;
            }
            Stmt::Match(x) => {
                let scrutinee_ty = expr_ty(&x.scrutinee).as_deref().map(GType::from_key);
                let owned_result =
                    !x.borrow && scrutinee_ty.as_ref().is_some_and(GType::owns_string);
                let s = self.e(&x.scrutinee)?;
                // R-6e-31h (SD-LANG-12): a borrowed read views the payload (`&str` / `&[T]`) and moves nothing
                // (SD-LANG-14: an `Option<Vec<T>>` payload is viewed as `&Vec<T>`, `as_ref()`)
                let vec_view = scrutinee_ty
                    .as_ref()
                    .and_then(|t| t.args.first())
                    .is_some_and(|a| {
                        a.owner.is_none() && a.name == "vec"
                    // GAPFIX-18 (LMAPVZ-G1): an `Option<R>` / `Option<E>` field payload is viewed as `&R` / `&E`
                    || !a.is_array() && !a.is_owned_text() && !a.has_string_value()
                    });
                let s = if x.mutable_option {
                    format!("({s}).as_mut()")
                } else if x.borrow {
                    format!("{}.{}()", s, if vec_view { "as_ref" } else { "as_deref" })
                } else {
                    s
                };
                // P8: `if let` / `let ... else` print as written; arm 0 is the pattern, the other arms all carry a copy
                // of the else block (check::expand_match_forms)
                let form = if x.arms.len() >= 2 {
                    x.form
                } else {
                    MatchForm::Match
                };
                // P8b: a `while let` head prints as the loop line only when its loop asked for it (else full match)
                let while_let = self.while_let.take();
                let form = if form == MatchForm::WhileLet && while_let.is_none() {
                    MatchForm::Match
                } else {
                    form
                };
                if form == MatchForm::Match {
                    self.emit(ind, &format!("match {} {{", s));
                }
                for (k, a) in x.arms.iter().enumerate() {
                    if form != MatchForm::Match && k > 1 {
                        break;
                    }
                    let name = match &a.enum_name {
                        None => a.ctor.clone(),
                        Some(en) => format!("{}::{}", en, a.ctor),
                    };
                    let string_error_arm = owned_result
                        && scrutinee_ty
                            .as_ref()
                            .is_some_and(|t| t.ctor_owns_string(&a.ctor));
                    let view_arm = matches!(a.ctor.as_str(), "Some" | "Ok")
                        && scrutinee_ty
                            .as_ref()
                            .and_then(GType::view_payload)
                            .is_some();
                    // P8: a tuple pattern of scalar components prints as written in place of its lowered lets
                    let fold = a.pat_lets > 0 && !string_error_arm && !view_arm;
                    let binders: Vec<String> = a.binders.iter().enumerate().map(|(i, b)| match a.pats.get(i) {
                        Some(Some(p)) if fold => tuple_pat_text(p),
                        _ if a.ctor == "Some" && scrutinee_ty.as_ref().and_then(|t| t.args.first())
                            .is_some_and(|t| matches!(self.table.decl(&t.name), Some(TypeDecl::Struct(s)) if s.is_handle()))
                            => format!("mut {b}"),
                        _ => b.clone(),
                    }).collect();
                    let pat = if a.binders.is_empty() && a.enum_name.is_none() && a.ctor == "Ok" {
                        "Ok(())".to_string()
                    } else if a.binders.is_empty() {
                        name
                    } else {
                        format!("{}({})", name, binders.join(", "))
                    };
                    match (form, k) {
                        (MatchForm::Match, _) => self.emit(ind + 1, &format!("{} => {{", pat)),
                        (MatchForm::IfLet, 0) => {
                            self.emit(ind, &format!("if let {} = {} {{", pat, s))
                        }
                        (MatchForm::LetElse, 0) => {
                            // the pattern arm's body is the rest of the block: print the else block first
                            self.emit(ind, &format!("let {} = {} else {{", pat, s));
                            self.block(&x.arms[1].body, ind + 1)?;
                            self.emit(ind, "};");
                        }
                        (MatchForm::IfLet, _) => {
                            if a.body.is_empty() {
                                break;
                            }
                            self.emit(ind, "} else {");
                        }
                        (MatchForm::LetElse, _) => break,
                        (MatchForm::WhileLet, 0) => self.emit(
                            ind,
                            &format!(
                                "{}while let {} = {} {{",
                                while_let.as_deref().unwrap_or(""),
                                pat,
                                s
                            ),
                        ),
                        (MatchForm::WhileLet, _) => break,
                    }
                    let saved_vars = fold.then(|| self.vars.clone());
                    let body: &[Stmt] = if fold {
                        for st in &a.body[..a.pat_lets] {
                            if let Stmt::Let(l) = st {
                                self.vars.insert(l.name.clone(), l.ty.clone());
                            }
                        }
                        &a.body[a.pat_lets..]
                    } else {
                        &a.body
                    };
                    let string_error = a.binders.first().filter(|_| string_error_arm);
                    if let Some(binder) = string_error {
                        self.string_error_binders.insert(binder.clone());
                    }
                    let view_binder = a.binders.first().filter(|_| {
                        matches!(a.ctor.as_str(), "Some" | "Ok")
                            && (x.borrow
                                || scrutinee_ty
                                    .as_ref()
                                    .and_then(GType::view_payload)
                                    .is_some())
                    });
                    if let Some(binder) = view_binder {
                        if x.mutable_option {
                            self.inouts.insert(binder.clone());
                        }
                        self.refs.insert(binder.clone());
                    }
                    // An owned Some([u8]) introduces a fresh Vec in this arm. Track its
                    // lifetime like a local so last_copy can hand it to str_from_utf8.
                    let depth = match form {
                        MatchForm::Match => ind + 2,
                        MatchForm::IfLet | MatchForm::WhileLet => ind + 1,
                        MatchForm::LetElse => ind,
                    };
                    if let Some(b) = a.binders.first().filter(|_| {
                        !x.borrow
                            && a.ctor == "Some"
                            && expr_ty(&x.scrutinee).as_deref() == Some("option<array_u8>")
                    }) {
                        let old = self.vars.insert(b.clone(), "array_u8".into());
                        self.block_in(body, depth, &a.binders, false)?;
                        if let Some(ty) = old {
                            self.vars.insert(b.clone(), ty);
                        } else {
                            self.vars.remove(b);
                        }
                    } else {
                        self.block(body, depth)?;
                    }
                    if let Some(v) = saved_vars {
                        self.vars = v;
                    }
                    if let Some(binder) = view_binder {
                        if x.mutable_option {
                            self.inouts.remove(binder);
                        }
                        self.refs.remove(binder);
                    }
                    if let Some(binder) = string_error {
                        self.string_error_binders.remove(binder);
                    }
                    if form == MatchForm::Match {
                        self.emit(ind + 1, "}");
                    }
                }
                if form != MatchForm::LetElse {
                    self.emit(ind, "}");
                }
            }
        }
        Ok(())
    }

    /// G5: a mutable borrow of the array `name`: a reborrow for an inout parameter (already `&mut [T]`)
    fn parallel(&mut self, st: &Par, ind: usize) -> R<()> {
        self.emit(ind, "{");
        let hook = matches!(self.par_hook.as_str(), "spawn" | "panic" | "overlap");
        if hook {
            self.emit(ind + 1, "let pruv_gate = &(::std::sync::Mutex::new((false, 0usize, 0usize)), ::std::sync::Condvar::new());");
        }
        let ind = ind + 1;
        self.emit(ind, "::std::thread::scope(|pruv_scope| {");
        let d = ind + 1;
        let mut prepared = Vec::new();
        for (i, expr) in st.calls.iter().enumerate() {
            let call = match expr {
                Expr::Call(c) => c,
                _ => return Err("codegen: par branch is not a call".into()),
            };
            let mut args = Vec::new();
            for (j, x) in call.args.iter().enumerate() {
                let n = format!("pruv_arg_{}_{}", i, j);
                let (ty, val) = if let Expr::InoutArg(ia) = x {
                    let name = match ia.expr.as_ref() {
                        Expr::Var(v) => &v.name,
                        _ => return Err("codegen: inout operand is not a variable".into()),
                    };
                    let actual = &self.vars[name];
                    let array = is_array_name(actual);
                    let resize = array && self.resize_params.contains(&(call.name.clone(), j));
                    let rust_ty = rty(actual, array && !resize);
                    let pointee = if array && !resize {
                        &rust_ty[1..]
                    } else {
                        &rust_ty
                    };
                    let value = if array {
                        self.array_mut_arg(name, resize)
                    } else {
                        self.mut_ref(name)
                    };
                    (format!("&mut {}", pointee), value)
                } else {
                    let ty = expr_ty(x)
                        .as_deref()
                        .ok_or("codegen: par argument has no type")?;
                    if is_array_name(&ty) {
                        (self.rt_width(ty, true, self.layout(x)), self.arr_ref(x)?)
                    } else {
                        (rty(ty, false), self.e(x)?)
                    }
                };
                self.emit(d, &format!("let {}: {} = {};", n, ty, val));
                args.push(n);
            }
            let mut n = if self.explicit {
                self.callee(&call.name)
            } else {
                call.name.clone()
            };
            if !self.explicit && self.body_named.contains(&call.name) {
                if self.verified {
                    n.push_str("__pruv_body");
                } else if self.has_req.contains(&call.name)
                    && self.trust
                    && !call.args.iter().any(|x| matches!(x, Expr::InoutArg(_)))
                {
                    n.push_str("__pruv_par_chk");
                }
            }
            if self.cost {
                self.emit(d, &self.cost_call(&call.name, &args));
            }
            prepared.push(format!("{}({});", n, args.join(", ")));
        }
        self.emit(d, "let mut pruv_handles = ::std::vec::Vec::new();");
        self.emit(d, "let mut pruv_spawn_failed = false;");
        for (i, call) in prepared.iter().enumerate() {
            self.emit(d, "if !pruv_spawn_failed {");
            if self.par_hook == "spawn" && i == 1 {
                self.emit(d + 1, "pruv_spawn_failed = true;");
            } else {
                self.emit(
                    d + 1,
                    "match ::std::thread::Builder::new().spawn_scoped(pruv_scope, move || {",
                );
                if hook {
                    self.emit(d + 2, "let mut gate = pruv_gate.0.lock().unwrap();");
                    self.emit(d + 2, "gate.1 += 1; pruv_gate.1.notify_all();");
                    self.emit(d + 2, "while !gate.0 || gate.1 < gate.2 { gate = pruv_gate.1.wait(gate).unwrap(); }");
                    self.emit(d + 2, "::std::mem::drop(gate);");
                    if self.par_hook == "panic" && i == 0 {
                        self.emit(d + 2, "panic!(\"pruv test worker panic\");");
                    }
                }
                self.emit(d + 2, call);
                self.emit(d + 1, "}) {");
                self.emit(
                    d + 2,
                    "::std::result::Result::Ok(h) => pruv_handles.push(h),",
                );
                self.emit(
                    d + 2,
                    "::std::result::Result::Err(_) => pruv_spawn_failed = true,",
                );
                self.emit(d + 1, "}");
            }
            self.emit(d, "}");
        }
        if hook {
            self.emit(d, "{ let mut gate = pruv_gate.0.lock().unwrap(); gate.0 = true; gate.2 = pruv_handles.len(); pruv_gate.1.notify_all(); }");
        }
        self.emit(d, "let mut pruv_panicked = false;");
        self.emit(d, "for h in pruv_handles {");
        self.emit(d + 1, "if h.join().is_err() { pruv_panicked = true; }");
        if hook {
            self.emit(d + 1, "eprintln!(\"pruv test joined\");");
        }
        self.emit(d, "}");
        self.emit(d, "if pruv_spawn_failed { eprintln!(\"pruv: parallel spawn failed\"); ::std::process::exit(101); }");
        self.emit(d, "if pruv_panicked { ::std::process::exit(101); }");
        self.emit(ind, "});");
        self.emit(ind - 1, "}");
        Ok(())
    }

    /// R-6g9-12: `swap(inout P, inout Q)` -> `::std::mem::swap(&mut P, &mut Q)`, `replace(inout P, e)` ->
    /// `::std::mem::replace(&mut P, e)` (an array place is a whole `&mut Vec<T>`)
    fn mem_call(&mut self, n: &str, a: &[Expr]) -> R<String> {
        if let Some(Expr::InoutArg(ia)) = a.first() {
            if let Expr::Index(p) = ia.expr.as_ref() {
                return self.mem_index_call(n, p, a);
            }
        }
        let place = |this: &mut Self, e: &Expr| -> R<String> {
            let Expr::InoutArg(ia) = e else {
                return Err(format!("codegen: {n} expects an inout place"));
            };
            let (root, path) = field_place(&ia.expr);
            let Expr::Var(v) = root else {
                return Err(format!(
                    "codegen: inout operand is not a place: {:?}",
                    ia.expr
                ));
            };
            let ty = v.ty.as_deref().unwrap_or("");
            Ok(if !path.is_empty() {
                format!("&mut {}.{}", v.name, path.join("."))
            } else if is_array_name(ty) {
                this.array_mut_arg(&v.name, true)
            } else if !this.cost && this.inouts.contains(&v.name) {
                v.name.clone()
            } else {
                this.mut_ref(&v.name)
            })
        };
        let p = place(self, arg(a, 0)?)?;
        if n == "swap" {
            let q = place(self, arg(a, 1)?)?;
            return Ok(format!("::std::mem::swap({p}, {q})"));
        }
        let v = self.own_e(arg(a, 1)?)?;
        Ok(format!("::std::mem::replace({p}, {v})"))
    }

    /// L-gaps 8 (P10-M1): `swap(inout v[i], inout v[j])` -> `v.swap(i, j)`, `replace(inout v[i], x)` ->
    /// `::std::mem::replace(&mut v[i], x)` (unchecked when verified). The checker keeps the indexes pure and free of
    /// v; under --no-verify the index and element range checks are the shared `pruv_idx` / `pruv_set_*` helpers.
    fn mem_index_call(&mut self, n: &str, p: &Index, a: &[Expr]) -> R<String> {
        let elem = elem_of(&p.array);
        let arr = self.e(&p.array)?;
        if n == "swap" {
            let Some(Expr::InoutArg(qa)) = a.get(1) else {
                return Err("codegen: swap expects two element places".into());
            };
            let Expr::Index(q) = qa.expr.as_ref() else {
                return Err("codegen: swap expects two element places".into());
            };
            if self.verified {
                let (i, j) = (self.idx_usize(&p.index)?, self.idx_usize(&q.index)?);
                return Ok(format!("{arr}.swap({i}, {j})"));
            }
            let (i, j) = (self.idx_i64(&p.index)?, self.idx_i64(&q.index)?);
            let distinct = if expr_ty(&p.array)
                .as_deref()
                .is_some_and(|ty| ty.starts_with("vec<"))
            {
                r#" if pruv_a == pruv_b { panic!("pruv: foreign requires violated: swap: i != j"); }"#
            } else {
                ""
            };
            return Ok(format!(
                "{{ let pruv_i: i64 = {i}; let pruv_j: i64 = {j}; let pruv_n = {arr}.len(); let pruv_a = pruv_idx(pruv_i, pruv_n); let pruv_b = pruv_idx(pruv_j, pruv_n);{distinct} {arr}.swap(pruv_a, pruv_b); }}"
            ));
        }
        let x = self.own_e(arg(a, 1)?)?;
        let narrow = matches!(elem, "u8" | "u16");
        if self.verified {
            let i = self.idx_usize(&p.index)?;
            let x = if narrow {
                format!("({x}) as {elem}")
            } else {
                x
            };
            let r = format!("{{ let pruv_i = {i}; let pruv_x = {x}; ::std::mem::replace(unsafe {{ {arr}.get_unchecked_mut(pruv_i) }}, pruv_x) }}");
            return Ok(if narrow { format!("({r} as i64)") } else { r });
        }
        let i = self.idx_i64(&p.index)?;
        if expr_ty(&p.array)
            .as_deref()
            .is_some_and(|ty| ty.starts_with("vec<"))
        {
            return Ok(format!(
                "{{ let pruv_i: i64 = {i}; let pruv_x = {x}; let pruv_k = pruv_idx(pruv_i, {arr}.len()); ::std::mem::replace(&mut {arr}[pruv_k], pruv_x) }}"
            ));
        }
        let (xt, get, set) = match elem {
            "bool" => (
                "bool",
                "pruv_get_bool".to_string(),
                "pruv_set_bool".to_string(),
            ),
            "i64" => ("i64", "pruv_get".to_string(), "pruv_set".to_string()),
            e => ("i64", format!("pruv_get_{e}"), format!("pruv_set_{e}")),
        };
        let name = match p.array.as_ref() {
            Expr::Var(v) => v.name.clone(),
            _ => return Err("codegen: element place root".into()),
        };
        let r = self.arr_ref(&p.array)?;
        Ok(format!(
            "{{ let pruv_i: i64 = {i}; let pruv_x: {xt} = {x}; let pruv_o = {get}({r}, pruv_i); {set}({}, pruv_i, pruv_x); pruv_o }}",
            self.mut_ref(&name)
        ))
    }

    fn mut_ref(&self, name: &str) -> String {
        if self.inouts.contains(name) {
            format!("&mut *{}", name)
        } else {
            format!("&mut {}", name)
        }
    }

    fn array_mut_arg(&self, name: &str, resize: bool) -> String {
        if self.resizable_inouts.contains(name) {
            if !resize {
                format!("&mut {name}[..]")
            } else if self.cost {
                self.mut_ref(name) // the cost wrapper binds the argument before calling
            } else {
                name.to_string()
            }
        } else {
            self.mut_ref(name)
        }
    }

    /// R-6g9-10: the `Vec<ref str>` local a catalog call works on, if any
    fn view_list_arg(&self, x: &Call) -> Option<String> {
        let first = match x.args.first()? {
            Expr::InoutArg(a) => a.expr.as_ref(),
            other => other,
        };
        match first {
            Expr::Var(v) if self.view_lists.contains(&v.name) => Some(v.name.clone()),
            _ => None,
        }
    }

    fn borrowed_value(&mut self, e: &Expr) -> R<String> {
        if let Expr::StrLit(x) = e {
            if x.empty {
                return Ok("&[]".to_string()); // R-6g9-3: the static empty view, hand `&[]`
            }
            return Ok(lit_str(&x.value));
        }
        if let Expr::Var(v) = e {
            if self.struct_refs.contains(&v.name) {
                return Ok(v.name.clone()); // R-6g9-21: a `ref S` name is already `&S`
            }
            if self.vars.get(&v.name).is_some_and(|t| self.plain_record(t)) {
                // R-6g9-21: a struct held by value (a value parameter or local) is borrowed with `&`; a struct read
                // parameter Rust passes as `&S` coerces from `&&S`
                return Ok(format!("&{}", v.name));
            }
        }
        if let Expr::Call(c) = e {
            if c.name == "vec_get" && self.view_list_arg(c).is_some() {
                return self.e(e);
            }
            if crate::ast::ValueIf::matches(c) {
                // GAPFIX-14a S3 (R-6w-9): every arm is a view, hand `if c { err } else if d { &r.name } else { "" }`
                let els = match &c.args[2] {
                    Expr::Call(x) if crate::ast::ValueIf::matches(x) => {
                        self.borrowed_value(&c.args[2])?
                    }
                    x => format!("{{ {} }}", self.borrowed_value(x)?),
                };
                return Ok(format!(
                    "if {} {{ {} }} else {}",
                    self.e(&c.args[0])?,
                    self.borrowed_value(&c.args[1])?,
                    els
                ));
            }
            if crate::ast::ValueMatch::is_view(c) {
                // LG7-4 (R-6g9-24): the statement `match` over the viewed place whose arms end in their views
                let saved = std::mem::take(&mut self.out);
                let view = std::mem::replace(&mut self.value_view, true);
                let yield_view = std::mem::replace(&mut self.view_yield, true);
                let r = self.stmt(&Stmt::Match(crate::ast::ValueMatch::as_match(c)), 0);
                self.view_yield = yield_view;
                self.value_view = view;
                let body = std::mem::replace(&mut self.out, saved);
                r?;
                return Ok(format!(
                    "({})",
                    body.iter()
                        .map(|l| l.trim_start())
                        .collect::<Vec<_>>()
                        .join(" ")
                ));
            }
        }
        self.arr_ref(e)
    }

    fn returns_view(&self) -> bool {
        self.fmap.get(&self.function_name).is_some_and(|f| {
            f.borrowed_result && (f.ret == "array_u16" || crate::borrowed::is_view_base(&f.ret))
        })
    }

    fn is_ref_value(&self, e: &Expr) -> bool {
        match e {
            Expr::Call(x) => {
                x.name == "str_bytes"
                    || self.fmap.get(&x.name).is_some_and(|f| {
                        f.borrowed_result
                            && (f.ret == "array_u16" || crate::borrowed::is_view_base(&f.ret))
                    })
            }
            Expr::Index(x) => expr_ty(&x.array)
                .as_deref()
                .and_then(fixed_key)
                .is_some_and(|ty| ty.is_fixed_str()),
            Expr::FieldAccess(x) => expr_ty(&x.base)
                .as_deref()
                .and_then(|name| self.table.fields(name, None))
                .is_some_and(|fields| fields.iter().any(|f| f.name == x.field && f.borrowed)),
            _ => false,
        }
    }

    /// An array expression used as a borrowed slice
    /// LB6 SB (R-6g5-1): the source of a [u8] copy; a str is borrowed as its bytes.
    /// A str is bound first (so a temporary String lives to the end of the block), then shadowed by its bytes.
    fn byte_bind(&mut self, name: &str, e: &Expr) -> R<String> {
        // a read-only compare borrows the source of a `copy(x)` operand (hand Rust compares `x`, no clone)
        if let Expr::Call(c) = e {
            if c.name == "copy"
                && c.args.len() == 1
                && matches!(c.args[0], Expr::Var(_) | Expr::FieldAccess(_))
            {
                return self.byte_bind(name, &c.args[0]);
            }
        }
        let r = self.arr_ref(e)?;
        if !matches!(e, Expr::StrLit(_)) && crate::check::expr_ty(e).as_deref() == Some("str") {
            // a plain path borrows in place (hand `a.as_bytes()`); a temporary is bound first so it lives
            if r.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '&')
            {
                return Ok(format!("let {name} = {r}.as_bytes(); "));
            }
            return Ok(format!(
                "let {name} = {r}; let {name} = {name}.as_bytes(); "
            ));
        }
        Ok(format!("let {name} = {r}; "))
    }

    /// R-6g9-19 (STR-LIT-1): a call of a lit_text_fn in a borrow position is its `&'static str` twin
    /// R-6g8-3 (LG7-12): a result arm of a static text local's value: a literal, a static text call, a STR-LIT-1 twin
    /// call, or a nested value `if` / `match` whose arms are printed the same way
    fn static_arm_e(&mut self, e: &Expr) -> R<String> {
        if let Some(s) = self.lit_call(e)? {
            return Ok(s);
        }
        self.static_arm = matches!(e, Expr::StrLit(_)) || static_select(e);
        let r = self.e(e);
        self.static_arm = false;
        r
    }

    fn lit_call(&mut self, e: &Expr) -> R<Option<String>> {
        match e {
            Expr::Call(c) if self.lit_fns.contains(&c.name) => {
                let args = c.args.iter().map(|a| self.e(a)).collect::<R<Vec<_>>>()?;
                Ok(Some(format!("pruv_lit_{}({})", c.name, args.join(", "))))
            }
            _ => Ok(None),
        }
    }

    fn arr_ref(&mut self, e: &Expr) -> R<String> {
        if let Some(s) = self.lit_call(e)? {
            return Ok(s);
        }
        // STR-COPY-1: `string_to_str(s)` of a String local read in a borrow position borrows it (hand `&s`), no copy.
        // Verified code only; `--foreign-checks all` keeps the helper, which charges the contract budget.
        let borrow_ok = self.verified && self.fg.as_ref().is_some_and(|fg| fg.mode != "all");
        if let Expr::Call(c) = e {
            if borrow_ok
                && c.name == "string_to_str"
                && !self.cost
                && !self.fmap.contains_key(&c.name)
                && c.args.len() == 1
            {
                if let Some(a @ Expr::Var(_)) = c.args.first() {
                    let (_, src) = crate::foreign_shim::inst_types(c);
                    self.fg_mut()?.record_inline_catalog(&c.name, &src);
                    return Ok(format!("({}).as_str()", self.e(a)?));
                }
            }
        }
        if let Expr::StrLit(x) = e {
            if x.empty {
                return Ok("&[]".to_string()); // R-6g9-3: the static empty view, hand `&[]`
            }
            if x.ty.as_deref() == Some("array_u8") {
                return Ok(format!("({}).as_bytes()", lit_str(&x.value)));
            }
            if !self.cost {
                return Ok(lit_str(&x.value)); // a string literal is borrowed as its &'static str (no alloc)
            }
        }
        if let Expr::Var(x) = e {
            if self.refs.contains(&x.name) || self.try_values.contains_key(&x.name) {
                return self.e(e); // A buffer payload view is already a reference
            }
            if self.inouts.contains(&x.name) {
                return Ok(format!("&*{}", x.name)); // G5: a shared reborrow of an inout parameter
            }
            // A checked subview binds its input before evaluating the range.
            // Borrow owned take parameters so the range can still read them.
            if !self.params.contains(&x.name)
                || self.take_arrays.contains(&x.name)
                || self.take_params.contains(&x.name)
                    && self.vars.get(&x.name).is_some_and(|t| {
                        matches!(t.as_str(), "string" | "boxed_str") || t.starts_with("vec<")
                    })
            {
                return Ok(format!("&{}", x.name));
            }
            return Ok(x.name.clone());
        }
        if self.is_ref_value(e)
            || matches!(e, Expr::Call(x) if matches!(x.name.as_str(), "subview" | "string_trim_char" | "string_trim"))
        {
            return self.e(e);
        }
        if matches!(e, Expr::Call(x) if x.name == "vec_get" && x.ty.as_deref() == Some("str") && !self.fmap.contains_key(&x.name))
        {
            return self.e(e);
        }
        Ok(format!("&{}", self.e(e)?))
    }

    /// a collection expression in a borrow position (G6 section 12.1)
    fn cref(&mut self, x: &Expr) -> R<String> {
        if let Expr::Var(v) = x {
            // Metered calls bind arguments to locals before passing them on.
            // Keep the mutable reference usable after this shared read.
            if self.cost && self.inouts.contains(&v.name) {
                return Ok(format!("&*{}", v.name));
            }
            return Ok(
                if self.borrowed.contains(&v.name) || self.refs.contains(&v.name) {
                    v.name.clone()
                } else {
                    format!("&{}", v.name)
                },
            );
        }
        Ok(format!("&({})", self.e(x)?))
    }

    fn unchecked_collections(&self) -> bool {
        self.verified && self.fg.as_ref().is_some_and(|fg| fg.mode != "all") && !self.has_trusted
    }

    fn key_table_rty(ty: &str, borrow: &str) -> String {
        let t = GType::from_key(ty);
        let base = if t.args[0] == GType::array_u8() {
            "[u8]"
        } else {
            "str"
        };
        let key = format!("{borrow}{base}");
        if t.name == "hashmap" {
            let suffix = if t.is_fx_map() {
                ", ::std::hash::BuildHasherDefault<pruv_FxHasher>"
            } else {
                ""
            };
            format!(
                "::std::collections::HashMap<{key}, {}{suffix}>",
                rty_g(&t.args[1], false)
            )
        } else {
            format!("::std::collections::HashSet<{key}>")
        }
    }

    /// LG1 MI (R-6e-26): `P = map_insert::<K, V>(move P, k, v)` on one place emits `P.insert(k, v)` on the place
    /// instead of moving the map through the by-value catalog helper. Without the R-6d-2 condition the
    /// `k in m || len(m) < 2^40` requires is checked inline (length first, as the helper does). Mode `all`
    /// keeps the helper (it snapshots the map for the postconditions).
    fn map_insert_in_place(
        &mut self,
        ind: usize,
        name: &str,
        fields: &[String],
        call: &Call,
    ) -> R<bool> {
        let borrowed = crate::borrowed::key_call(call);
        if (self.cost && !borrowed)
            || call.name != "map_insert"
            || call.args.len() != 3
            || self.fmap.contains_key(&call.name)
            || !matches!(call.args.first(), Some(Expr::Move(m)) if m.name == name && m.fields == fields)
            || (!borrowed && !self.fg.as_ref().is_some_and(|fg| fg.mode != "all"))
            || (!self.boxed.is_empty()
                && (1..=fields.len()).any(|i| self.path_boxed(name, &fields[..i])))
        {
            return Ok(false);
        }
        let (_, src) = crate::foreign_shim::inst_types(call);
        let string_key = src.first().is_some_and(|k| k.to_key() == "string");
        self.fg_mut()?.record_inline_catalog(&call.name, &src);
        let place = if fields.is_empty() {
            name.to_string()
        } else {
            format!("{}.{}", name, fields.join("."))
        };
        let key = if borrowed {
            self.borrowed_map_key(&call.args[1])?
        } else {
            self.e(&call.args[1])?
        };
        let value = self.e(&call.args[2])?;
        let checked = !self.unchecked_collections() && self.fg.as_ref().is_some_and(|fg| fg.req);
        if !checked {
            self.emit(ind, &format!("let _ = {place}.insert({key}, {value});"));
            return Ok(true);
        }
        let kref = if borrowed {
            "pruv_k"
        } else if string_key {
            "pruv_k.as_str()"
        } else {
            "&pruv_k"
        };
        self.emit(ind, &format!(
            "{{ let pruv_k = {key}; let pruv_v = {value}; if !(({place}.len() as u64) < (1u64 << 40) || {place}.contains_key({kref})) {{ pruv_g6_req(\"map_insert\", \"k in m || len(m) < 2^40\"); }} let _ = {place}.insert(pruv_k, pruv_v); }}"
        ));
        Ok(true)
    }

    fn borrowed_map_key(&mut self, key: &Expr) -> R<String> {
        if expr_ty(key).as_deref() == Some("array_u8") {
            // Lookup must infer Borrow<[u8]> even for an owned Vec<u8> place.
            if matches!(key, Expr::Var(v) if self.refs.contains(&v.name)) {
                return self.e(key);
            }
            Ok(format!("&({})[..]", self.arr_ref(key)?))
        } else if expr_ty(key).as_deref() == Some("boxed_str") {
            Ok(format!("({}).as_ref()", self.e(key)?))
        } else if expr_ty(key).as_deref() == Some("string") {
            Ok(format!("{}.as_str()", self.e(key)?))
        } else if matches!(key, Expr::Var(v) if v.ty.as_deref() == Some("str") && !self.params.contains(&v.name)
                && !self.refs.contains(&v.name) && !self.try_values.contains_key(&v.name))
        {
            // A str local is either an owned String or a borrowed &str (e.g. a map_get Some binder).
            // Generic lookups need &str; AsRef covers both (str::as_str is unstable).
            Ok(format!(
                "::core::convert::AsRef::<str>::as_ref(&{})",
                self.e(key)?
            ))
        } else {
            self.arr_ref(key)
        }
    }

    fn str_cmp_operands(&mut self, call: &Call) -> R<(String, String)> {
        let (_, src) = crate::foreign_shim::inst_types(call);
        self.fg_mut()?.record_inline_catalog(&call.name, &src);
        let bytes = byte_comparison(call);
        let mut operand = |e: &Expr| -> R<String> {
            if let Expr::StrLit(lit) = e {
                let value = lit_str(&lit.value);
                return Ok(if bytes {
                    format!("{value}.as_bytes()")
                } else {
                    value
                });
            }
            if let Some(value) = self.lit_call(e)? {
                return Ok(if bytes {
                    format!("({value}).as_bytes()")
                } else {
                    value
                });
            }
            let value = self.e(e)?;
            Ok(if expr_ty(e).as_deref() == Some("array_u8") {
                format!("&({value})[..]")
            } else if bytes {
                format!("({value}).as_bytes()")
            } else if matches!(e, Expr::Var(v) if expr_ty(e).as_deref() == Some("str")
                && (self.refs.contains(&v.name) || self.params.contains(&v.name)
                    && !self.take_params.contains(&v.name) && !self.inouts.contains(&v.name)))
            {
                value
            } else {
                format!("::core::convert::AsRef::<str>::as_ref(&({value}))")
            })
        };
        Ok((operand(arg(&call.args, 0)?)?, operand(arg(&call.args, 1)?)?))
    }

    fn string_eq(&mut self, call: &Call) -> R<String> {
        let mut operands = Vec::with_capacity(2);
        for arg in &call.args {
            let operand = if let Expr::StrLit(lit) = arg {
                format!("{}.as_bytes()", lit_str(&lit.value))
            } else if let Some(s) = self.lit_call(arg)? {
                // R-6g9-19 (STR-LIT-1): a literal-only text fn is compared through its `&'static str` twin
                format!("{s}.as_bytes()")
            } else {
                let value = self.e(arg)?;
                if expr_ty(arg).as_deref() == Some("array_u8") {
                    format!("&({value})[..]")
                } else {
                    format!("({value}).as_bytes()")
                }
            };
            operands.push(operand);
        }
        Ok(format!("({} == {})", operands[0], operands[1]))
    }

    /// executable catalog operation -> call of its private boundary helper
    fn catalog_call(&mut self, x: &Call) -> R<String> {
        let base = self.catalog_call_base(x)?;
        // PERFRM4-E1: check the length at the read, except for equality-only pairs (R-6f-9a).
        if x.name == "vec_get" && x.ty.as_deref() == Some("str") {
            if let Some(Expr::Var(v)) = x.args.first() {
                let key = (self.function_name.clone(), v.name.clone());
                if self.lazy_elems.contains(&key) && !self.eq_elems.contains(&key) {
                    return Ok(format!("(match {base} {{ pruv_e => {{ if (pruv_e.len() as u64) > (1u64 << 40) {{ panic!(\"pruv: invalid representation: {{}} (str length)\", pruv_e.len()); }} pruv_e }} }})"));
                }
            }
        }
        Ok(base)
    }

    fn catalog_call_base(&mut self, x: &Call) -> R<String> {
        if x.name == "vec_pop" {
            if let Some(list) = self.view_list_arg(x) {
                // L3-VP: hand `parts.pop();` (the verifier proves `len(parts) >= 1`); not a catalog helper
                if self.verified {
                    return Ok(format!("{{ {list}.pop(); }}"));
                }
                return Ok(format!(
                    r#"{{ if {list}.pop().is_none() {{ pruv_g6_req("vec_pop", "len(v) >= 1"); }} }}"#
                ));
            }
        }
        let cat = catalog_fn(&x.name).ok_or_else(|| repr_str(&x.name))?;
        let (low, src) = crate::foreign_shim::inst_types(x);
        if matches!(
            x.name.as_str(),
            "string_into_boxed_str" | "boxed_str_into_string"
        ) {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let method = if x.name == "string_into_boxed_str" {
                "into_boxed_str"
            } else {
                "into_string"
            };
            return Ok(format!("({}).{method}()", self.e(&x.args[0])?));
        }
        // SD-LANG-17 (R-6e-32b, gap 57): hand the deque to Vec::from unless the checked wrapper is needed.
        if x.name == "vec_from_deque" && !self.cost && !self.fg_mut()?.ens {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            return Ok(format!(
                "::std::vec::Vec::from({})",
                self.e(arg(&x.args, 0)?)?
            ));
        }
        if x.name == "map_get" && crate::borrowed::key_call(x) {
            let map = self.e(&x.args[0])?;
            let key = self.borrowed_map_key(&x.args[1])?;
            return Ok(format!("({map}).get({key}).copied()"));
        }
        if matches!(
            x.name.as_str(),
            "vec_with_capacity" | "map_with_capacity" | "set_with_capacity"
        ) || x.name == "string_with_capacity" && expr_ty(&x.args[0]).as_deref() == Some("usize")
        {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let n = self.e(&x.args[0])?;
            if x.name == "map_with_capacity" && low.len() == 3 {
                let map = GType::new("hashmap", low);
                let ty = if crate::borrowed::key_call(x) {
                    Self::key_table_rty(&map.to_key(), "&")
                } else {
                    rty_g(&map, false)
                };
                let ctor = format!("<{ty}>::with_capacity_and_hasher");
                if self.verified {
                    return Ok(format!("{ctor}({n}, Default::default())"));
                }
                return Ok(format!(
                    r#"{{ let n = {n}; if n as u64 > (1u64 << 40) {{ pruv_g6_req("map_with_capacity", "0 <= n && n <= 2^40"); }} {ctor}(n, Default::default()) }}"#
                ));
            }
            let constructor = match x.name.as_str() {
                "vec_with_capacity" => format!(
                    "::std::vec::Vec::<{}>::with_capacity",
                    rty_g(&low[0], false)
                ),
                "map_with_capacity" | "set_with_capacity" if crate::borrowed::key_call(x) => {
                    if x.name == "map_with_capacity" {
                        "::std::collections::HashMap::with_capacity".into()
                    } else {
                        "::std::collections::HashSet::with_capacity".into()
                    }
                }
                "map_with_capacity" => format!(
                    "::std::collections::HashMap::<{}, {}>::with_capacity",
                    rty_g(&low[0], false),
                    rty_g(&low[1], false)
                ),
                "set_with_capacity" => format!(
                    "::std::collections::HashSet::<{}>::with_capacity",
                    rty_g(&low[0], false)
                ),
                _ => "::std::string::String::with_capacity".into(),
            };
            if self.verified {
                return Ok(format!("{constructor}({n})"));
            }
            return Ok(format!(
                r#"{{ let n = {n}; if n as u64 > (1u64 << 40) {{ pruv_g6_req("{}", "0 <= n && n <= 2^40"); }} {constructor}(n) }}"#,
                x.name
            ));
        }
        if x.name == "set_new" {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            return Ok(format!(
                "::std::collections::HashSet::<{}>::new()",
                rty_g(&low[0], false)
            ));
        }
        if x.name == "set_contains" {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let s = self.e(&x.args[0])?;
            let k = if crate::borrowed::key_call(x) || low[0].to_key() == "string" {
                self.borrowed_map_key(&x.args[1])?
            } else {
                format!("&({})", self.e(&x.args[1])?)
            };
            return Ok(format!("({s}).contains({k})"));
        }
        if x.name == "map_contains" {
            // LGSET1-F1: Rust `m.contains_key(k)`, the key borrowed as for map_get
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let m = self.e(&x.args[0])?;
            let k = if crate::borrowed::key_call(x)
                || matches!(
                    low[0].to_key().as_str(),
                    "string" | "boxed_str" | "array_u16"
                ) {
                self.borrowed_map_key(&x.args[1])?
            } else {
                format!("&({})", self.e(&x.args[1])?)
            };
            return Ok(format!("({m}).contains_key({k})"));
        }
        if x.name == "set_insert" {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let Expr::InoutArg(place) = &x.args[0] else {
                return Err("missing inout place".into());
            };
            let s = self.e(&place.expr)?;
            let text = low[0].to_key() == "string";
            let borrowed = crate::borrowed::key_call(x);
            let k = if borrowed {
                self.borrowed_map_key(&x.args[1])?
            } else if text && !matches!(&x.args[1], Expr::Move(_) | Expr::Call(_)) {
                format!("({}).to_owned()", self.borrowed_map_key(&x.args[1])?)
            } else {
                self.e(&x.args[1])?
            };
            let checked =
                !self.unchecked_collections() && self.fg.as_ref().is_some_and(|fg| fg.req);
            if !checked {
                return Ok(format!("{s}.insert({k})"));
            }
            let kr = if borrowed {
                "pruv_k"
            } else if text {
                "pruv_k.as_str()"
            } else {
                "&pruv_k"
            };
            return Ok(format!(
                r#"{{ let pruv_k = {k}; if !(({s}.len() as u64) < (1u64 << 40) || {s}.contains({kr})) {{ pruv_g6_req("set_insert", "k in s || len(s) < 2^40"); }} {s}.insert(pruv_k) }}"#
            ));
        }
        if matches!(x.name.as_str(), "map_remove" | "set_remove") {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            if let Expr::InoutArg(place) = &x.args[0] {
                let key = if matches!(
                    low[0].to_key().as_str(),
                    "string" | "boxed_str" | "array_u16"
                ) {
                    self.borrowed_map_key(&x.args[1])?
                } else {
                    format!("&{}", self.e(&x.args[1])?)
                };
                let suffix = if x.name == "set_remove" {
                    ""
                } else {
                    ".is_some()"
                };
                return Ok(format!("{}.remove({}){suffix}", self.e(&place.expr)?, key));
            }
        }
        if let Some(list) = self.view_list_arg(x) {
            // R-6g9-10 (4.4b-NV): push a view, read a view back (`Vec<&str>`, no String)
            let record = self
                .vars
                .get(&list)
                .filter(|t| *t != "vec<string>")
                .map(|t| self.rt(&GType::from_key(t).args[0].to_key(), false));
            let elem = record
                .as_deref()
                .unwrap_or(if self.byte_view_lists.contains(&list) {
                    "[u8]"
                } else {
                    "str"
                });
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            if x.name == "vec_push" {
                let v = match arg(&x.args, 1)? {
                    Expr::Call(get) if record.is_some() && get.name == "vec_get" => {
                        // A Copy record read normally produces a temporary. Borrow the slot itself.
                        let (_, types) = crate::foreign_shim::inst_types(get);
                        self.fg_mut()?.record_inline_catalog(&get.name, &types);
                        let source = self.e(&get.args[0])?;
                        if expr_ty(&get.args[0])
                            .as_deref()
                            .is_some_and(|t| t.starts_with("vecdeque<"))
                        {
                            let i = self.checked_vec_index(&get.args[1])?;
                            format!("&({source})[{i}]")
                        } else if self.unchecked_collections() {
                            let i = self.idx_usize(&get.args[1])?;
                            format!("unsafe {{ ({source}).get_unchecked({i}) }}")
                        } else {
                            let i = self.checked_vec_index(&get.args[1])?;
                            format!(
                                r#"({source}).get({i}).unwrap_or_else(|| pruv_g6_req("vec_get", "0 <= i && i < len(v)"))"#
                            )
                        }
                    }
                    Expr::StrLit(l) if l.empty => "&[]".to_string(),
                    Expr::StrLit(l) => lit_str(&l.value),
                    // a `str` parameter or a view local is already `&str` (an `inout` `str` is rejected earlier)
                    // GAPFIX-14a: a `take` String parameter is owned, so it is borrowed like a local (`l.push(&t)`)
                    Expr::Var(v)
                        if self.refs.contains(&v.name)
                            || (self.params.contains(&v.name)
                                && !(self.take_params.contains(&v.name)
                                    && self.vars.get(&v.name).is_some_and(|t| {
                                        matches!(t.as_str(), "string" | "boxed_str")
                                    }))) =>
                    {
                        v.name.clone()
                    }
                    // an owned `String` local or field is borrowed, as hand `parts.push(&head)`
                    a @ Expr::Var(_) => format!("&{}", self.e(a)?),
                    a @ Expr::FieldAccess(_) if !self.is_ref_value(a) => format!("&{}", self.e(a)?),
                    other => self.e(other)?,
                };
                // LG7-B4: a view list never crosses a function or foreign boundary, so its checks key on `verified` only
                if self.verified {
                    return Ok(format!("{list}.push({v})"));
                }
                return Ok(format!(
                    "{{ let pruv_v: &{elem} = {v}; if ({list}.len() as u64) >= (1u64 << 40) {{ pruv_g6_req(\"vec_push\", \"len(v) < 2^40\"); }} {list}.push(pruv_v) }}"
                ));
            }
            if x.name == "vec_get" {
                let pos = arg(&x.args, 1)?;
                // LG7-B4: view-list checks key on `verified` (not `--foreign-checks` / `trusted rust fn`)
                if self.verified {
                    let index = self.idx_usize(pos)?;
                    return Ok(format!("(*unsafe {{ {list}.get_unchecked({index}) }})"));
                }
                let index = self.checked_vec_index(pos)?;
                if self.verified {
                    return Ok(format!("{list}[{index}]"));
                }
                return Ok(format!(
                    r#"(*{list}.get({index}).unwrap_or_else(|| pruv_g6_req("vec_get", "0 <= i && i < len(v)")))"#
                ));
            }
        }
        if crate::foreign::is_vec_sort(&x.name) {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let (place, callback, captures) = match x.args.as_slice() {
                [Expr::InoutArg(place), Expr::Var(callback)] => (place, &callback.name, &[][..]),
                // GAPFIX-32: a lifted comparator closure with its read captures
                [Expr::InoutArg(place), Expr::Call(lit)] => (place, &lit.name, lit.args.as_slice()),
                _ => return Err("invalid comparator sort arguments".into()),
            };
            let f = self.fmap[callback];
            let name = if self.explicit {
                self.callee(callback)
            } else if self.verified && self.body_named.contains(callback) {
                format!("{}__pruv_body", callback)
            } else {
                callback.clone()
            };
            // the captures pass as the call's own read arguments would; they are the callback's first parameters
            // and the elements follow them
            let caps = captures.len();
            let extra: String = self
                .user_call_args(callback, captures, self.g6.then_some(f))?
                .iter()
                .map(|a| format!("{a}, "))
                .collect();
            let p = self.e(&place.expr)?;
            // the closure binders are reserved names (`pruv_` prefix), so they never shadow a capture
            let operand = |i: usize, binding: &str| {
                let p = &f.params[caps + i];
                if p.by_ref
                    || self
                        .rt_width(&p.ty, true, self.storage.layout_of(p))
                        .starts_with('&')
                {
                    binding.to_string()
                } else if self.view_list_arg(x).is_some() {
                    format!("**{binding}")
                } else {
                    format!("*{binding}")
                }
            };
            let method = x.name.trim_start_matches("vec_");
            if method.ends_with("_by_key") {
                return Ok(format!(
                    "({p}).{method}(|pruv_e| self::{name}({extra}{}))",
                    operand(0, "pruv_e")
                ));
            }
            return Ok(format!(
                "({p}).{method}(|pruv_a, pruv_b| self::{name}({extra}{}, {}).cmp(&0))",
                operand(0, "pruv_a"),
                operand(1, "pruv_b")
            ));
        }
        if matches!(x.name.as_str(), "vec_truncate" | "vec_reverse") {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            if let Expr::InoutArg(place) = &x.args[0] {
                let p = self.e(&place.expr)?;
                if x.name == "vec_reverse" {
                    return Ok(format!("({p}).reverse()"));
                }
                let count = self.e(&x.args[1])?;
                if self.unchecked_collections() {
                    return Ok(format!("({p}).truncate(({count}) as usize)"));
                }
                return Ok(format!(
                    r#"{{ let pruv_n: i64 = {count}; if pruv_n < 0 {{ pruv_g6_req("vec_truncate", "n >= 0"); }} ({p}).truncate(pruv_n as usize) }}"#
                ));
            }
        }
        if x.name == "vec_clear" {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            if let Expr::InoutArg(place) = &x.args[0] {
                return Ok(format!("{}.clear()", self.e(&place.expr)?));
            }
        }
        if matches!(
            x.name.as_str(),
            "vec_remove" | "vec_insert" | "vec_pop_owned"
        ) {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let Expr::InoutArg(place) = &x.args[0] else {
                return Err("expected a vector place".into());
            };
            let p = self.e(&place.expr)?;
            if x.name == "vec_pop_owned" {
                return Ok(format!("({p}).pop()"));
            }
            let i = self.idx_i64(&x.args[1])?;
            let insert = x.name == "vec_insert";
            let mut prep = format!("let pruv_i: i64 = {i};");
            if insert {
                let value = self.own_e(&x.args[2])?;
                prep.push_str(&format!(" let pruv_x = {value};"));
            }
            if !self.unchecked_collections() {
                let (test, requirement) = if insert {
                    (
                        format!("pruv_i > pruv_n || pruv_n >= {}", (1i64 << 40)),
                        "0 <= i && i <= len(v) && len(v) < MAX_LEN",
                    )
                } else {
                    ("pruv_i >= pruv_n".into(), "0 <= i && i < len(v)")
                };
                prep.push_str(&format!(r#" let pruv_n = ({p}).len() as i64; if pruv_i < 0 || {test} {{ pruv_g6_req("{}", "{requirement}"); }}"#, x.name));
            }
            let call = if insert {
                "insert(pruv_i as usize, pruv_x)"
            } else {
                "remove(pruv_i as usize)"
            };
            return Ok(format!("{{ {prep} ({p}).{call} }}"));
        }
        if x.name == "vec_drain" {
            // SD-LANG-13 (qwen gap 32): hand `v.drain(a..b);`, `..b` for a literal 0 start
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            if let Expr::InoutArg(place) = &x.args[0] {
                let (p, a, b) = (
                    self.e(&place.expr)?,
                    self.e(&x.args[1])?,
                    self.e(&x.args[2])?,
                );
                let zero = matches!(&x.args[1], Expr::IntLit(l) if l.value == "0");
                if self.unchecked_collections() {
                    let start = if zero {
                        String::new()
                    } else {
                        format!("({a}) as usize")
                    };
                    return Ok(format!("{p}.drain({start}..({b}) as usize)"));
                }
                return Ok(format!(
                    "{{ let pruv_a: i64 = {a}; let pruv_b: i64 = {b}; if pruv_a < 0 || pruv_a > pruv_b || pruv_b > ({p}.len() as i64) {{ pruv_g6_req(\"vec_drain\", \"0 <= a && a <= b && b <= len(v)\"); }} {p}.drain((pruv_a as usize)..(pruv_b as usize)); }}"
                ));
            }
        }
        if x.name == "vec_reserve" {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            if let Expr::InoutArg(place) = &x.args[0] {
                let (p, count) = (self.e(&place.expr)?, self.e(&x.args[1])?);
                // LG12-RS (L-gaps 13): a view list's reserve bound keys on `verified` only, like LG7-B4
                let unchecked = if self.view_list_arg(x).is_some() {
                    self.verified
                } else {
                    self.unchecked_collections()
                };
                if unchecked {
                    return Ok(format!("{}.reserve(({}) as usize)", p, count));
                }
                return Ok(format!(
                    "{{ let pruv_n: i64 = {}; if pruv_n < 0 || pruv_n > (1i64 << 40) {{ pruv_g6_req(\"vec_reserve\", \"0 <= n && n <= 2^40\"); }} {}.reserve((pruv_n) as usize) }}",
                    count, p
                ));
            }
        }
        if x.name == "vec_extend_from_slice" {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            if let Expr::InoutArg(place) = &x.args[0] {
                let p = self.e(&place.expr)?;
                let slice = if expr_ty(&x.args[1]).as_deref().is_some_and(|t| {
                    t.strip_prefix("vec<")
                        .and_then(|v| v.strip_suffix('>'))
                        .is_some_and(|v| self.table.is_struct(v))
                }) {
                    self.cref(&x.args[1])?
                } else {
                    format!("&({})[..]", self.e(&x.args[1])?)
                };
                if self.unchecked_collections() {
                    return Ok(format!("{p}.extend_from_slice({slice})"));
                }
                return Ok(format!(
                    "{{ let pruv_s = {}; if (({}.len() as u64) + (pruv_s.len() as u64)) > (1u64 << 40) {{ pruv_g6_req(\"vec_extend_from_slice\", \"len(v) + len(s) <= 2^40\"); }} {}.extend_from_slice(pruv_s) }}",
                    slice, p, p
                ));
            }
        }
        if matches!(
            x.name.as_str(),
            "string_from_utf8_lossy"
                | "string_lowercase"
                | "string_nfc"
                | "string_replace"
                | "string_contains_char"
                | "string_contains_text"
                | "string_trim_char"
                | "string_trim"
        ) {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let text = self.arr_ref(&x.args[0])?;
            let method = match x.name.as_str() {
                "string_from_utf8_lossy" => {
                    return Ok(format!(
                        r#"{{ let pruv_bytes: &[u8] = {text}; let pruv_out = ::std::string::String::from_utf8_lossy(pruv_bytes); if pruv_out.len() as u64 > (1u64 << 40) {{ panic!("pruv: invalid representation: string length exceeds 2^40") }} pruv_out.into_owned() }}"#
                    ));
                }
                "string_nfc" => {
                    self.unicode_tables.insert("nfc".into());
                    let normalize = crate::unicode::NFC;
                    return Ok(format!(
                        r#"{{ let pruv_text: &str = {text}; let pruv_out = {normalize}; if pruv_out.len() as u64 > (1u64 << 40) {{ panic!("pruv: invalid representation: string length exceeds 2^40") }} pruv_out }}"#
                    ));
                }
                "string_lowercase" => {
                    return Ok(format!(
                        r#"{{ let pruv_out = ({text}).to_lowercase(); if pruv_out.len() as u64 > (1u64 << 40) {{ panic!("pruv: invalid representation: string length exceeds 2^40") }} pruv_out }}"#
                    ));
                }
                "string_replace" => {
                    let is_char = expr_ty(&x.args[1]).as_deref() == Some("char");
                    let (pat, ty, width) = if is_char {
                        (self.e(&x.args[1])?, "char", "pruv_p.len_utf8()")
                    } else {
                        (self.arr_ref(&x.args[1])?, "&str", "pruv_p.len()")
                    };
                    let to = self.arr_ref(&x.args[2])?;
                    if self.verified {
                        if is_char {
                            return Ok(format!("({text}).replace({pat}, {to})"));
                        }
                        return Ok(format!("({text}).replace(&({pat})[..], {to})"));
                    }
                    return Ok(format!(
                        r#"{{ let pruv_t: &str = {text}; let pruv_p: {ty} = {pat}; let pruv_r: &str = {to}; if pruv_r.len() > {width} {{ let count = pruv_t.matches(pruv_p).count() as u64; if (pruv_t.len() as u64).saturating_add(count.saturating_mul((pruv_r.len() - {width}) as u64)) > (1u64 << 40) {{ pruv_g6_req("string_replace", "total length <= 2^40"); }} }} pruv_t.replace(pruv_p, pruv_r) }}"#
                    ));
                }
                "string_contains_text" => format!("contains(&({})[..])", self.arr_ref(&x.args[1])?),
                "string_contains_char" => format!("contains({})", self.e(&x.args[1])?),
                "string_trim" => "trim()".into(),
                _ => format!("trim_matches({})", self.e(&x.args[1])?),
            };
            return Ok(format!("({text}).{method}"));
        }
        if x.name == "str_cmp" {
            let (a, b) = self.str_cmp_operands(x)?;
            return Ok(format!("(({a}).cmp({b}) as i64)"));
        }
        if x.name == "string_eq" {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            return self.string_eq(x);
        }
        // PERFRM4-E2: verified code proved `len(s) + len(text) <= 2^40` at the call (symbolic.rs call_requires), so
        // `string_push_str(move s, t)` is hand `{ let mut s = s; s.push_str(t); s }` without the wrapper's re-check.
        // Other code (unverified, `--foreign-checks all`, a trusted function, cost mode) keeps the wrapper.
        if x.name == "string_push_str"
            && x.args.len() == 2
            && !self.cost
            && !self.fmap.contains_key(&x.name)
            && self.unchecked_collections()
        {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let s = self.e(&x.args[0])?;
            let t = self.arr_ref(&x.args[1])?;
            return Ok(format!(
                "{{ let mut pruv_s: ::std::string::String = {s}; pruv_s.push_str({t}); pruv_s }}"
            ));
        }
        if x.name == "vec_get" && x.ty.as_deref() == Some("str") {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let v = self.e(&x.args[0])?;
            let pos = &x.args[1];
            let view = if low[0].name == "boxed_str" {
                "as_ref"
            } else {
                "as_str"
            };
            if self.napi_streams.get(&self.function_name) == Some(&v) {
                return Ok(format!("({v}.read({} as u32).as_str())", self.e(pos)?));
            }
            if self.unchecked_collections() {
                let i = self.idx_usize(pos)?;
                return Ok(format!("(unsafe {{ ({v}).get_unchecked({i}) }}.{view}())"));
            }
            let index = self.checked_vec_index(pos)?;
            if self.verified {
                return Ok(format!("(({v})[{index}].{view}())"));
            }
            return Ok(format!(
                r#"(({v}).get({index}).unwrap_or_else(|| pruv_g6_req("vec_get", "0 <= i && i < len(v)")).{view}())"#
            ));
        }
        if x.name == "vec_get"
            && low
                .first()
                .is_some_and(|elem| elem.is_text_option() || self.is_recursive(&elem.to_key()))
        {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let v = self.e(arg(&x.args, 0)?)?;
            let pos = arg(&x.args, 1)?;
            if self.unchecked_collections() {
                let i = self.idx_usize(pos)?;
                return Ok(format!("(*unsafe {{ ({v}).get_unchecked({i}) }})"));
            }
            let fail = if self.fg.as_ref().is_some_and(|fg| fg.req) {
                r#"pruv_g6_req("vec_get", "0 <= i && i < len(v)")"#
            } else {
                r#"pruv_g6_repr("index")"#
            };
            let index = self.checked_vec_index(pos)?;
            return Ok(format!("(*({v}).get({index}).unwrap_or_else(|| {fail}))"));
        }
        // A bound proof can depend on an unchecked user foreign postcondition.
        let deque = x.ty.as_deref().is_some_and(|t| t.starts_with("vecdeque<"))
            || x.args.first().is_some_and(|a| {
                expr_ty(a)
                    .as_deref()
                    .is_some_and(|t| t.starts_with("vecdeque<"))
            });
        if x.name == "vec_get" && deque {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let v = self.e(arg(&x.args, 0)?)?;
            let pos = arg(&x.args, 1)?;
            let index = self.checked_vec_index(pos)?;
            return Ok(format!("({v})[{index}]"));
        }
        if x.name == "vec_get" && self.unchecked_collections() {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let v = self.e(arg(&x.args, 0)?)?;
            let pos = arg(&x.args, 1)?;
            let i = self.idx_usize(pos)?;
            // LG7-5 (R-6e-22b): a row of `Vec<Vec<T>>` is a place too (hand `&rows[i]`)
            if low
                .first()
                .is_some_and(|t| self.is_ext(Some(&t.to_key())) || crate::check::nested_row(t))
            {
                // L-gaps 13 (R-6e-3): an owned aggregate element is a place, borrowed by `&` at a read-only argument
                return Ok(format!("(*unsafe {{ ({v}).get_unchecked({i}) }})"));
            }
            return Ok(format!("(unsafe {{ *({v}).get_unchecked({i}) }})"));
        }
        if x.name == "vec_get"
            && matches!(x.args.first(), Some(Expr::Var(v))
            if self.fmap.get(&self.function_name).is_some_and(|f| f.params.iter().any(|p| p.nominal_slice && p.name == v.name)))
        {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let v = self.e(arg(&x.args, 0)?)?;
            let index = self.checked_vec_index(arg(&x.args, 1)?)?;
            return Ok(format!(
                r#"(*({v}).get({index}).unwrap_or_else(|| pruv_g6_req("vec_get", "0 <= i && i < len(v)")))"#
            ));
        }
        if x.name == "vec_get"
            && low
                .first()
                .is_some_and(|t| self.is_ext(Some(&t.to_key())) || crate::check::nested_row(t))
        {
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            let v = self.e(arg(&x.args, 0)?)?;
            let pos = arg(&x.args, 1)?;
            let index = self.checked_vec_index(pos)?;
            return Ok(format!("({v})[{index}]"));
        }
        if x.name == "vec_push"
            && !deque
            && matches!(x.args.first(), Some(Expr::Call(call)) if call.name == "vec_new")
            && self.unchecked_collections()
        {
            self.fg_mut()?.record_inline_catalog("vec_new", &src[..1]);
            self.fg_mut()?.record_inline_catalog(&x.name, &src);
            return Ok(format!("::std::vec![{}]", self.e(arg(&x.args, 1)?)?));
        }
        let owned_payload = low
            .get(usize::from(x.name.starts_with("map_")))
            .is_some_and(|t| {
                self.is_ext(Some(&t.to_key())) || self.holds_f64_payload(t, &mut Vec::new())
            });
        let name = self
            .fg_mut()?
            .catalog_helper(&x.name, &low, &src, owned_payload, deque)?;
        // string_to_str of an owned local that the enclosing return moves: the String itself is the copy.
        // STRCOPY-F1: `--foreign-checks all` keeps the helper, which charges the contract budget.
        if x.name == "string_to_str"
            && !self.cost
            && self.fg.as_ref().is_none_or(|fg| fg.mode != "all")
        {
            if let Some(a @ Expr::Var(v)) = x.args.first() {
                if self.moving.contains(&v.name) || self.string_error_binders.contains(&v.name) {
                    return self.e(a);
                }
            }
        }
        // R-6e-23b (SD-LANG-15): str_into_string hands the owned str (a Rust String) over as is, hand `v`
        // SD-LANG-17 (19.31): only in verified code, which proved `len(v) <= 2^40`; `--no-verify`, `--foreign-checks
        // all` and a trusted function keep the wrapper, which checks the requires as LLVM does
        if x.name == "str_into_string" && !self.cost && self.unchecked_collections() {
            if let Some(a) = x.args.first() {
                return self.e(a);
            }
        }
        let mut args: Vec<String> = Vec::new();
        for (p, xa) in cat.params.iter().zip(x.args.iter()) {
            if let Expr::InoutArg(arg) = xa {
                if let Expr::Var(v) = arg.expr.as_ref() {
                    let borrow =
                        if self.inouts.contains(&v.name) && p.ty == GType::i64() && !self.cost {
                            v.name.clone()
                        } else {
                            self.array_mut_arg(&v.name, false)
                        };
                    args.push(borrow);
                    continue;
                }
            }
            if x.name == "map_get"
                && p.name == "k"
                && matches!(
                    low[0].to_key().as_str(),
                    "string" | "boxed_str" | "array_u16"
                )
            {
                args.push(self.borrowed_map_key(xa)?);
            } else if x.name == "proc_run" && p.name == "args" {
                args.push(format!("({}).iter().map(|s| s.as_str())", self.cref(xa)?));
            } else if p.ty.is_collection() {
                if p.take {
                    args.push(self.e(xa)?);
                } else {
                    args.push(self.cref(xa)?);
                }
            } else if p.ty == GType::str() && p.take {
                args.push(self.e(xa)?); // R-6e-23b: an owned str moved into the call
            } else if p.ty == GType::str()
                || ((x.name == "file_write_bytes"
                    || x.name == "proc_write_bytes"
                    || x.name == "net_write_bytes"
                    || x.name == "ev_write"
                    || x.name == "ev_proc_write"
                    || x.name == "ev_proc_write_for")
                    && p.ty == GType::new("array_u8", vec![]))
            {
                args.push(self.arr_ref(xa)?);
            } else if x.name == "vec_get" && p.ty == GType::i64() {
                args.push(self.idx_i64(xa)?);
            } else if matches!(x.name.as_str(), "string_push_char" | "string_prepend_char")
                && p.name == "c"
                && expr_ty(xa).as_deref() == Some("u8")
            {
                let byte = self.e(xa)?;
                let op = &x.name;
                let fail = if self.fg.as_ref().is_some_and(|fg| fg.req) {
                    format!(r#"pruv_g6_req({op:?}, "a u8 pushed as a char must be ASCII (< 128)")"#)
                } else {
                    r#"pruv_g6_repr("char")"#.into()
                };
                args.push(format!(
                    "{{ let pruv_b = {byte}; if pruv_b >= 128 {{ {fail}; }} pruv_b as i64 }}"
                ));
            } else if p.name == "c" && is_char_key(expr_ty(xa).as_deref()) {
                args.push(format!("(({}) as i64)", self.e(xa)?)); // R-6g8-2b: a char code point for the i64 shim
            } else {
                args.push(self.e(xa)?);
            }
        }
        Ok(format!("{}({})", name, args.join(", ")))
    }

    /// R-6g8-2b (r1): `x = string_push_char(move x, c)` with a `char` c is hand `x.push(c);`. The char is a
    /// scalar value by type and verified code proved `len(x) + 4 <= 2^40`. Like LG1 MI, other code (unverified,
    /// `--foreign-checks all`, a trusted function in the program, cost mode) keeps the R-6g8-2 wrapper, which
    /// checks the requires and postconditions and charges the budget.
    /// SD-LANG-13: a field place `P.f = string_push_char(move P.f, c)` is `P.f.push(c);` and
    /// `string_prepend_char` is `P.insert(0, c);` (same requires `len + 4 <= 2^40`, same result string).
    /// VEC-PUSH-1: `P = string_push_str(move P, t)` on the same place is `P.push_str(t);` (PERFRM4-E2's proof of
    /// `len(s) + len(t) <= 2^40`) instead of moving the string through `{ let mut pruv_s = P; ..; pruv_s }`.
    /// PERF-RS-1: the push / prepend with an `i64` scalar is in place too (verified code proved the scalar-value
    /// requires): a literal is a char literal (`P.push('[')`), other values `from_u32_unchecked(c as u32)`.
    /// VEC-PUSH-1: emit `P.push(x);` for a builtin self-assigned push. An inout Vec uses its caller's
    /// storage in every mode. In checked modes it retains the catalog checks and budget charges.
    fn vec_push_in_place(
        &mut self,
        ind: usize,
        name: &str,
        fields: &[String],
        call: &Call,
    ) -> R<bool> {
        let inout = fields.is_empty() && self.inouts.contains(name);
        if call.name != "vec_push"
            || call.args.len() != 2
            || self.fmap.contains_key(&call.name)
            || !matches!(call.args.first(), Some(Expr::Move(m)) if m.name == name && m.fields == fields)
            || (!inout && !self.unchecked_collections())
            || (fields.is_empty()
                && ((!inout && self.refs.contains(name)) || self.view_lists.contains(name)))
        {
            return Ok(false);
        }
        let (low, src) = crate::foreign_shim::inst_types(call);
        self.fg_mut()?.record_inline_catalog(&call.name, &src);
        let value = self.own_e(&call.args[1])?;
        let method = if call
            .ty
            .as_deref()
            .is_some_and(|t| t.starts_with("vecdeque<"))
        {
            "push_back"
        } else {
            "push"
        };
        let place = if fields.is_empty() {
            name.to_string()
        } else {
            format!("{}.{}", name, fields.join("."))
        };
        if self.unchecked_collections() {
            self.emit(ind, &format!("{place}.{method}({value});"));
        } else {
            let all = self.fg.as_ref().is_some_and(|fg| fg.ens);
            let requires = self.fg.as_ref().is_some_and(|fg| fg.req);
            let compare = all
                && low.first().is_some_and(|t| {
                    !self.is_ext(Some(&t.to_key())) && !self.holds_f64_payload(t, &mut Vec::new())
                });
            // LG7-5 (R-6e-22b): a moved row is not compared after the push (pruv_x is gone)
            let compare_last = compare
                && low.first().is_some_and(|t| {
                    !t.is_owned_text() && !t.is_text_option() && !crate::check::nested_row(t)
                });
            let mut code = format!("{{ let pruv_x = {value}; let pruv_n = {place}.len();");
            if requires {
                code.push_str(r#" if (pruv_n as u64) >= (1u64 << 40) { pruv_g6_req("vec_push", "len(v) < 2^40"); }"#);
            }
            if all {
                code.push_str(&format!(
                    r#" let _pruv_ctx = pruv_ctx("vec_push"); let mut pruv_budget: i64 = {};
                    pruv_g6_charge(&mut pruv_budget, pruv_n);"#,
                    self.budget
                ));
            }
            if compare {
                code.push_str(&format!(" let pruv_snap = {place}.clone();"));
            }
            code.push_str(&format!(" {place}.{method}(pruv_x);"));
            if all {
                code.push_str(&format!(r#" if {place}.len() != pruv_n + 1 {{ pruv_g6_ens("vec_push", "len(result) == len(v) + 1"); }}
                    pruv_g6_charge(&mut pruv_budget, pruv_n);"#));
                if compare {
                    code.push_str(&format!(
                        r#" if {place}[..pruv_n] != pruv_snap[..] {{
                        pruv_g6_ens("vec_push", "result[..len(v)] == v"); }}"#
                    ));
                }
                code.push_str(" pruv_g6_charge(&mut pruv_budget, 1);");
                if compare_last {
                    code.push_str(&format!(r#" if {place}[pruv_n] != pruv_x {{ pruv_g6_ens("vec_push", "result[len(v)] == x"); }}"#));
                } else {
                    code.push_str(&format!(r#" if {place}.get(pruv_n).is_none() {{ pruv_g6_ens("vec_push", "result contains the pushed value"); }}"#));
                }
            }
            code.push_str(" }");
            self.emit(ind, &code);
        }
        Ok(true)
    }

    fn push_char_in_place(
        &mut self,
        ind: usize,
        name: &str,
        fields: &[String],
        call: &Call,
    ) -> R<bool> {
        let method = match call.name.as_str() {
            "string_push_char" => "push",
            "string_push_str" => "push_str",
            "string_prepend_char" => "insert",
            "string_truncate" => "truncate",
            "string_push_int" | "string_push_int_pad" | "string_push_uint" => "int",
            _ => return Ok(false),
        };
        // With a trusted crate, keep representation checks even in off mode.
        // Appending text or an integer needs no temporary owner of the buffer.
        let unchecked = self.unchecked_collections();
        let checked_append = self.verified
            && self.fg.as_ref().is_some_and(|fg| fg.mode == "off")
            && (matches!(method, "push_str" | "push") || call.name == "string_push_int");
        if self.fmap.contains_key(&call.name)
            || self.cost
            || !(unchecked || checked_append)
            || !matches!(call.args.first(), Some(Expr::Move(m)) if m.name == name && m.fields == fields)
            || !call.args.get(1).is_some_and(|c| {
                matches!(method, "truncate" | "push_str")
                    || is_char_key(expr_ty(c).as_deref())
                    || matches!(expr_ty(c).as_deref(), Some("i64" | "u8"))
                    || call.name == "string_push_uint"
            })
            || (!self.boxed.is_empty()
                && (1..=fields.len()).any(|i| self.path_boxed(name, &fields[..i])))
        {
            return Ok(false);
        }
        let (_, src) = crate::foreign_shim::inst_types(call);
        self.fg_mut()?.record_inline_catalog(&call.name, &src);
        let place = if fields.is_empty() {
            name.to_string()
        } else {
            format!("{}.{}", name, fields.join("."))
        };
        if method == "int" {
            // LMAPFN-P1: the decimal (zero-padded) text of `x` written in place from a stack digit buffer; verified code
            // proved `len(s) + 20 <= 2^40` and, for the pad form, `0 <= x` (the width is a literal 1..=19, P17)
            let x = self.e(&call.args[1])?;
            if !unchecked {
                self.emit(ind, &format!(
                    r#"{{ use ::std::fmt::Write as _; let _ = ::std::write!({place}, "{{}}", {x}); }}"#
                ));
                return Ok(true);
            }
            let tail = match call.args.get(2) {
                Some(Expr::IntLit(w)) => {
                    let Some(w) = w
                        .value
                        .parse::<usize>()
                        .ok()
                        .filter(|w| (1..=19).contains(w))
                    else {
                        return Ok(false);
                    };
                    format!("if pruv_k > {} {{ pruv_k = {}; }}", 20 - w, 20 - w)
                }
                Some(_) => return Ok(false),
                None if call.name == "string_push_uint" => String::new(),
                None => format!("if pruv_x < 0 {{ {place}.push('-'); }}"),
            };
            // GAPFIX-18 (LMAPWD-G2): string_push_uint takes the usize as its own magnitude (no sign)
            let (xty, mag) = if call.name == "string_push_uint" {
                ("usize", "pruv_x as u64")
            } else {
                ("i64", "pruv_x.unsigned_abs()")
            };
            self.emit(ind, &format!(
                "{{ let pruv_x: {xty} = {x}; let mut pruv_v: u64 = {mag}; let mut pruv_b: [u8; 20] = [b'0'; 20]; \
                 let mut pruv_k: usize = 20; loop {{ pruv_k -= 1; pruv_b[pruv_k] = b'0' + (pruv_v % 10) as u8; pruv_v /= 10; \
                 if pruv_v == 0 {{ break; }} }} {tail} \
                 {place}.push_str(unsafe {{ ::std::str::from_utf8_unchecked(&pruv_b[pruv_k..]) }}); }}"
            ));
            return Ok(true);
        }
        let c = if method == "push_str" {
            self.arr_ref(&call.args[1])?
        } else if matches!(method, "push" | "insert")
            && expr_ty(&call.args[1]).as_deref() == Some("u8")
        {
            let byte = self.e(&call.args[1])?;
            if unchecked {
                format!("{byte} as char")
            } else {
                format!(
                    r#"{{ let pruv_b = {byte}; if pruv_b >= 128 {{ pruv_g6_repr("char"); }} pruv_b as char }}"#
                )
            }
        } else if method != "truncate" && expr_ty(&call.args[1]).as_deref() == Some("i64") {
            // PERF-RS-1: an `i64` scalar; verified code proved it is a Unicode scalar value (R-6g8-2 requires)
            match &call.args[1] {
                Expr::IntLit(l)
                    if l.value
                        .parse::<u32>()
                        .ok()
                        .and_then(char::from_u32)
                        .is_some() =>
                {
                    let ch = l
                        .value
                        .parse::<u32>()
                        .ok()
                        .and_then(char::from_u32)
                        .unwrap_or('\0');
                    format!("'{}'", ch.escape_default())
                }
                e if !unchecked => format!(
                    r#"u32::try_from({}).ok().and_then(::std::char::from_u32).unwrap_or_else(|| pruv_g6_repr("char"))"#,
                    self.e(e)?
                ),
                e => format!(
                    "unsafe {{ ::std::char::from_u32_unchecked(({}) as u32) }}",
                    self.e(e)?
                ),
            }
        } else {
            self.e(&call.args[1])?
        };
        let args = match method {
            "insert" => format!("0, {c}"),
            // SD-LANG-16 (R-6g8-2d): verified code proved 0 <= m <= len at a char boundary
            "truncate" => format!("({c}) as usize"),
            _ => c,
        };
        self.emit(ind, &format!("{place}.{method}({args});"));
        Ok(true)
    }

    /// private helper `NAME` of a `trusted rust fn`: selected requires, a cold drop guard around the Rust call, selected
    /// ensures. Emitted once, on first use.
    fn trusted_helper(&mut self, f: &Function) -> R<()> {
        if self.fg_mut()?.has_item(&f.name) {
            return Ok(());
        }
        self.fg_mut()?.set_op(&f.name);
        let mut new_params: HashSet<String> = f.params.iter().map(|p| p.name.clone()).collect();
        new_params.insert("result".to_string());
        let new_vars: HashMap<String, String> = f
            .params
            .iter()
            .map(|p| (p.name.clone(), p.ty.clone()))
            .collect();
        let saved_params = std::mem::replace(&mut self.params, new_params);
        let saved_vars = std::mem::replace(&mut self.vars, new_vars);
        let saved_cp = self.cp.take();
        let saved_bound = std::mem::take(&mut self.bound);
        let saved_tmp = std::mem::replace(&mut self.tmp, 0);
        let saved_borrowed = std::mem::take(&mut self.borrowed);
        // not the caller's inout names (R-6g-4 deref)
        let new_inouts: HashSet<String> = f
            .params
            .iter()
            .filter(|p| p.mode_pos.is_some())
            .map(|p| p.name.clone())
            .collect();
        let saved_inouts = std::mem::replace(&mut self.inouts, new_inouts);
        let res = self.trusted_text(f);
        self.inouts = saved_inouts;
        self.params = saved_params;
        self.vars = saved_vars;
        self.cp = saved_cp;
        self.bound = saved_bound;
        self.tmp = saved_tmp;
        self.borrowed = saved_borrowed;
        let text = res?;
        self.fg_mut()?.add_item(&f.name, text);
        Ok(())
    }

    fn closure_arg_type(&self, p: &Param) -> String {
        if p.mode_pos.is_some() {
            if is_array_name(&p.ty) {
                return format!("&mut {}", rty(&p.ty, false));
            }
            let t = self.rt(&p.ty, true);
            format!("&mut {}", t.strip_prefix('&').unwrap_or(&t))
        } else {
            self.rt(&p.ty, true)
        }
    }
    fn closure_type(&self, f: &Function, p: &Param) -> Option<String> {
        let s = self
            .prog
            .closures
            .parameters
            .get(&(f.name.clone(), p.name.clone()))?;
        let prefix = if f.trusted() { "&mut dyn" } else { "impl" };
        let ret = if s.ret == "unit" {
            String::new()
        } else {
            format!(" -> {}", self.rt(&s.ret, false))
        };
        Some(format!(
            "{prefix} {}({}){ret}",
            s.kind,
            s.params
                .iter()
                .map(|p| self.closure_arg_type(p))
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
    fn trusted_text(&mut self, f: &Function) -> R<String> {
        let (req, ens) = {
            let fg = self.fg_mut()?;
            (fg.req, fg.ens)
        };
        let name = f.name.as_str();
        // G4 A2: messages name the source identity, the helper keeps its stem
        let disp = self.disp_of(name);
        let mut body: Vec<String> = Vec::new();
        // requires/ensures lines: only they can reach pruv_ud, the one reader of the ctx
        let mut checks = 0usize;
        if req {
            for r in &f.requires {
                let range = float_entry_range(r, &[]).and_then(|(e, _)| e);
                let code = self.c(range.as_ref().unwrap_or(r))?;
                body.push(format!(
                    "if !({}) {{ pruv_g6_req({}, {}); }}",
                    code,
                    rstr(&disp),
                    rstr(&show(r))
                ));
                checks += 1;
            }
        }
        if ens {
            // Count direct len(old(v)) uses separately. Mixed uses still need the full value.
            let mut uses = std::collections::BTreeMap::<usize, (usize, usize)>::new();
            for e in &f.ensures {
                crate::foreign_shim::walk_expr(e, &mut |node| {
                    if let crate::foreign_shim::Node::Expr(Expr::Call(call)) = node {
                        if let Some((_, index)) = &call.old {
                            uses.entry(*index).or_default().0 += 1;
                        }
                        if call.name == "len" {
                            if let [Expr::Call(arg)] = call.args.as_slice() {
                                if let Some((_, index)) = &arg.old {
                                    uses.entry(*index).or_default().1 += 1;
                                }
                            }
                        }
                    }
                });
            }
            for (i, (total, lengths)) in uses {
                let p = &f.params[i];
                if total == lengths && (p.ty == "array_u8" || GType::from_key(&p.ty).is_vector()) {
                    self.vars
                        .insert(format!("pruv_old_len_{i}"), "usize".into());
                    body.push(format!("let pruv_old_len_{i} = {}.len();", p.name));
                } else {
                    self.vars.insert(format!("pruv_old_{i}"), p.ty.clone());
                    if p.ty == "array_u8" {
                        body.push(format!("let pruv_old_{i} = {}.to_vec();", p.name));
                    } else {
                        body.push(format!("let pruv_old_{i} = (*{}).clone();", p.name));
                    }
                }
            }
        }
        let args = join_map(&f.params, ", ", |p| p.name.clone());
        let source = f
            .borrow_from
            .as_deref()
            .and_then(|names| names.first())
            .filter(|_| !crate::foreign::host_view(f));
        let rt = if crate::foreign::host_view(f) {
            "&'static str".to_string()
        } else if let Some(handle) = f.scoped_option() {
            format!("::std::option::Option<{handle}<'a>>")
        } else if source.is_some() && crate::borrowed::is_option_str_view(&f.ret) {
            "::std::option::Option<&'a str>".to_string()
        } else if source.is_some() && f.borrowed_result {
            "&'a str".to_string()
        } else if source.is_some() {
            format!("{}<'a>", f.ret)
        } else {
            rty(&f.ret, false)
        };
        let (path, check_each) = match &f.foreign {
            Some(i) => (i.path.as_str(), i.kind == ForeignKind::CheckEach),
            None => return Err("'NoneType' object is not subscriptable".to_string()),
        };
        // P19c: no catch_unwind frame on the happy path. On an unwind out of the foreign call the guard's Drop
        // prints the Pruv line and the unwind continues unchanged (Rust backend: exit 101 from main, PruvStore
        // stays poisoned; LLVM G6: the shim's pruv_g6_guard exits 101). On unix the line goes through a fresh
        // /dev/stderr handle, not std's stderr lock, so another thread holding that lock cannot block the unwind
        // (safe code only: --no-verify output has no `unsafe`); if the open fails it falls back to stderr().
        // Under panic=abort nothing changes.
        body.push("struct pruv_ForeignGuard;".to_string());
        body.push(format!(
            "impl ::std::ops::Drop for pruv_ForeignGuard {{ #[cold] fn drop(&mut self) {{ let m: &str = {}; #[cfg(unix)] {{ if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open(\"/dev/stderr\") {{ let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; }} }} let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); }} }}",
            rstr(&format!("pruv: foreign panic: {}\n", disp))
        ));
        body.push("let pruv_fg = pruv_ForeignGuard;".to_string());
        let foreign_call = body.len();
        body.push(format!("let result: {} = {}({});", rt, path, args));
        body.push("::std::mem::forget(pruv_fg);".to_string());
        if f.borrowed_result && crate::borrowed::is_option_str_view(&f.ret) {
            body.push(format!(
                "if result.is_some_and(|s| (s.len() as u128) > (1u128 << 40)) {{ pruv_g6_repr({}); }}",
                rstr(&format!("{}: result length", disp))
            ));
        } else if f.ret == "option<array_u8>" {
            body.push(format!(
                "if result.as_ref().is_some_and(|s| (s.len() as u128) > (1u128 << 40)) {{ pruv_g6_repr({}); }}",
                rstr(&format!("{}: result length", disp))
            ));
        } else if f.ret == "array_u8" || key_is_collection(&f.ret) || f.borrowed_result {
            // G6b: an owned result's length fits the 2^40 model in every check mode
            body.push(format!(
                "if (result.len() as u128) > (1u128 << 40) {{ pruv_g6_repr({}); }}",
                rstr(&format!("{}: result length", disp))
            ));
        }
        for p in &f.params {
            if p.mode_pos.is_some() && GType::from_key(&p.ty).is_vector() {
                body.push(format!(
                    "if ({}.len() as u128) > (1u128 << 40) {{ pruv_g6_repr({}); }}",
                    p.name,
                    rstr(&format!("{}: {} length", disp, p.name))
                ));
            }
        }
        let result_ty = GType::from_key(&f.ret);
        if let ("option" | "vec", [elem]) = (result_ty.name.as_str(), result_ty.args.as_slice()) {
            if let Some(TypeDecl::Struct(s)) = self.table.decl(&elem.name) {
                if s.host.is_some() {
                    let checks: Vec<String> = s
                        .fields
                        .iter()
                        .filter(|field| key_is_collection(&field.ty))
                        .map(|field| {
                            format!("(pruv_value.{}.len() as u128) > (1u128 << 40)", field.name)
                        })
                        .collect();
                    if !checks.is_empty() {
                        let condition = checks.join(" || ");
                        let message = rstr(&format!("{}: result field length", disp));
                        if check_each {
                            let sep = if args.is_empty() { "" } else { ", " };
                            body[foreign_call] = format!(
                                "let result: {rt} = {path}_checked({args}{sep}|pruv_value| {{ if {condition} {{ pruv_g6_repr({message}); }} }});"
                            );
                        } else {
                            body.push(format!("if result.iter().any(|pruv_value| {condition}) {{ pruv_g6_repr({message}); }}"));
                        }
                    }
                }
            }
        }
        if f.ret == "vec<string>" {
            body.push(format!(
                "if result.iter().any(|s| (s.len() as u128) > (1u128 << 40)) {{ pruv_g6_repr({}); }}",
                rstr(&format!("{}: result element length", disp))
            ));
        }
        if ens {
            for x in &f.ensures {
                let code = self.c(x)?;
                body.push(format!(
                    "if !({}) {{ pruv_g6_ens({}, {}); }}",
                    code,
                    rstr(&disp),
                    rstr(&show(x))
                ));
                checks += 1;
            }
        }
        body.push("result".to_string());
        // R-6d-4: a host record is lent as `&T` (the caller passes `&r`) or moved with `take`
        let host = |ty: &str| {
            matches!(
                self.table.decl(ty),
                Some(TypeDecl::Struct(StructDecl { host: Some(_), .. }))
            )
        };
        let ps = join_map(&f.params, ", ", |p| {
            if source == Some(&p.name) {
                let mode = if p.mode_pos.is_some() { "mut " } else { "" };
                format!("{}: &'a {mode}{}", p.name, p.ty)
            } else if p.mode_pos.is_some() && p.ty == "array_u8" {
                format!("{}: &mut [u8]", p.name)
            } else if let Some(t) = self.closure_type(f, p) {
                format!("{}: {t}", p.name)
            } else if p.mode_pos.is_some() {
                format!("{}: &mut {}", p.name, rty(&p.ty, false))
            } else if host(&p.ty) && !p.take {
                format!("{}: &{}", p.name, rty(&p.ty, true))
            } else {
                format!("{}: {}", p.name, rty(&p.ty, true))
            }
        });
        let ret: Option<&str> = if f.ret == "unit" {
            None
        } else {
            Some(rt.as_str())
        };
        let helper = if source.is_some() {
            format!("{name}<'a>")
        } else {
            name.to_string()
        };
        Ok(self
            .fg_mut()?
            .fn_trusted(&helper, &ps, ret, &body, &disp, checks > 0))
    }

    fn array_resize_expr(&mut self, e: &Expr, call: &Call, place: &str) -> R<String> {
        if call.name == "resize" {
            return self.resize_expr(e, &call.args, Some(place));
        }
        let m = self.e(arg(&call.args, 1)?)?;
        let check = if self.verified {
            String::new()
        } else {
            format!("if pruv_m < 0 || (pruv_m as u64) > ({place}.len() as u64) {{ pruv_oob(pruv_m, {place}.len()) }} ")
        };
        Ok(format!(
            "{{ let pruv_m: i64 = {m}; {check}{place}.truncate(pruv_m as usize); }}"
        ))
    }

    fn resize_expr(&mut self, e: &Expr, args: &[Expr], place: Option<&str>) -> R<String> {
        let elem = elem_of(arg(args, 0)?);
        let vty = if elem == "bool" { "bool" } else { "i64" };
        let fill = if matches!(elem, "u8" | "u16") {
            format!("pruv_v as {elem}")
        } else if elem == "bool" || !self.verified || self.layout(e) == "i64" {
            "pruv_v".to_string()
        } else {
            format!("pruv_v as {}", self.layout(e))
        };
        let mut chk = String::new();
        if !self.verified {
            if self.fmap.get(&self.function_name).is_some_and(|f| {
                f.borrows_inout_buffer(&args[0]) && place.is_some_and(|p| f.resize_scratch(p, args))
            }) {
                chk.push_str("if pruv_n < 0 || pruv_n > (1i64 << 40) { pruv_ovf(\"resize length outside 0..2^40\") } ");
            } else {
                chk.push_str("if pruv_n < (pruv_a.len() as i64) || pruv_n > (1i64 << 40) { pruv_ovf(\"resize length outside len..2^40\") } ");
            }
            chk.push_str(&buffer_elem_check(elem, "pruv_v"));
        }
        if let Some(place) = place {
            let n = self.e(arg(args, 1)?)?;
            let v = self.e(arg(args, 2)?)?;
            let chk = chk.replace("pruv_a.len()", &format!("{place}.len()"));
            // SD-LANG-16 (R-6g4-4a, gap 60): a place this function already reserved resizes into that capacity
            // (hand `p.reserve_exact(..)` once, then `p.resize(..)`), with no second exact reserve
            let exact = if self.reserved.contains(place) {
                String::new()
            } else {
                format!("{place}.reserve_exact((pruv_n as usize).saturating_sub({place}.len())); ")
            };
            return Ok(format!(
                "{{ let pruv_n: i64 = {n}; let pruv_v: {vty} = {v}; {chk}{exact}{place}.resize(pruv_n as usize, {fill}); }}"
            ));
        }
        // source order: a, n, v
        let a0 = self.arr_ref(arg(args, 0)?)?;
        let n0 = self.e(arg(args, 1)?)?;
        let v0 = self.e(arg(args, 2)?)?;
        let result = format!(
            "{{ let pruv_a = {}; let pruv_n: i64 = {}; let pruv_v: {} = {}; {}let mut pruv_t = ::std::vec::Vec::with_capacity(pruv_n as usize); pruv_t.extend_from_slice(pruv_a); pruv_t.resize(pruv_n as usize, {}); pruv_t }}",
            a0, n0, vty, v0, chk, fill
        );
        Ok(result)
    }

    /// P3: an index as an i64 expression (the shared checked/--no-verify helpers take i64).
    /// A u64/usize index above i64::MAX becomes negative and still fails the bounds check.
    fn checked_vec_index(&mut self, e: &Expr) -> R<String> {
        if expr_ty(e).as_deref() == Some("usize") {
            return self.e(e);
        }
        let i = self.idx_i64(e)?;
        Ok(format!(
            "<usize as ::std::convert::TryFrom<i64>>::try_from({i}).unwrap_or(usize::MAX)"
        ))
    }

    fn idx_i64(&mut self, e: &Expr) -> R<String> {
        let i = self.e(e)?;
        Ok(match expr_ty(e).as_deref().and_then(crate::intwidth::of) {
            Some(w) if w.name != "i64" => format!("(({}) as i64)", i),
            _ => i,
        })
    }

    /// P3: an index as a usize expression for a proven access; a usize index is used as is (hand-Rust shape).
    fn idx_usize(&mut self, e: &Expr) -> R<String> {
        let i = self.e(e)?;
        Ok(match expr_ty(e).as_deref() {
            Some("usize") => i,
            _ => format!("({}) as usize", i),
        })
    }

    fn e(&mut self, e: &Expr) -> R<String> {
        if let Expr::Binary(b) = e {
            if b.ty.as_deref() == Some("bool") {
                let wide = wide_size(&b.left).or_else(|| wide_size(&b.right));
                return self.e_inner(e, wide);
            }
        }
        if let Some(wide) = wide_size(e) {
            let value = self.e_inner(e, Some(wide))?;
            // The ABI and storage still use usize/isize. Never silently truncate a
            // wide result at that boundary on a 32-bit target.
            let ty = if wide == "u64" { "usize" } else { "isize" };
            return Ok(format!("<{ty} as ::std::convert::TryFrom<{wide}>>::try_from({value}).expect(\"size out of range\")"));
        }
        self.e_inner(e, None)
    }

    // A conversion consumes the arithmetic result directly, without a pointer-sized temporary.
    fn cast_operand(&mut self, src: &Expr) -> R<String> {
        self.e_inner(src, wide_size(src).or_else(|| size_conversion(src)))
    }

    fn e_inner(&mut self, e: &Expr, wide: Option<&'static str>) -> R<String> {
        // Only the numeric operands inherit this width. Calls, indices and
        // conditions inside a leaf start independent expressions.
        let operand = |g: &mut Self, v: &Expr| {
            if matches!(expr_ty(v).as_deref(), Some("usize" | "isize")) {
                g.e_inner(v, wide)
            } else {
                g.e(v)
            }
        };
        if let Some(ty) = wide {
            match e {
                Expr::Binary(_) | Expr::Unary(_) => {}
                Expr::Call(c)
                    if crate::ast::ValueIf::matches(c)
                        || ValueMatch::matches(c)
                        || width_call(&c.name) => {}
                Expr::Call(c)
                    if matches!(c.name.as_str(), "usize" | "isize")
                        && expr_ty(&c.args[0]).as_deref() == Some(c.name.as_str()) =>
                {
                    return self.e_inner(&c.args[0], wide)
                }
                // A large literal (also a typed constant) is written at the wide width, never stored in usize/isize.
                Expr::Call(c)
                    if matches!(c.name.as_str(), "usize" | "isize")
                        && matches!(&c.args[0], Expr::IntLit(l) if large_size_literal(&c.name, &l.value)) =>
                {
                    let Expr::IntLit(l) = &c.args[0] else {
                        unreachable!()
                    };
                    let own = if c.name == "usize" { "u64" } else { "i64" };
                    let lit = if l.value.starts_with('-') {
                        format!("({}{own})", l.value)
                    } else {
                        format!("{}{own}", l.value)
                    };
                    return Ok(if own == ty {
                        lit
                    } else {
                        format!("({lit} as {ty})")
                    });
                }
                // Any other integer conversion to a pointer-sized type converts straight to the wide type, with
                // the 64-bit range check, instead of passing through a 32-bit usize/isize.
                Expr::Call(c)
                    if matches!(c.name.as_str(), "usize" | "isize")
                        && c.args.len() == 1
                        && expr_ty(&c.args[0])
                            .as_deref()
                            .and_then(crate::intwidth::of)
                            .is_some_and(|w| !w.is_char()) =>
                {
                    let src = &c.args[0];
                    let source = expr_ty(src)
                        .as_deref()
                        .and_then(crate::intwidth::of)
                        .unwrap();
                    let value = match source.name {
                        "usize" => self.e_inner(src, Some("u64"))?,
                        "isize" => self.e_inner(src, Some("i64"))?,
                        _ => self.cast_operand(src)?,
                    };
                    let target = crate::intwidth::of(&c.name).unwrap();
                    return Ok(if !self.verified && !source.fits_in(target) {
                        format!("{ty}::try_from({value}).unwrap_or_else(|_| pruv_ovf(\"cast out of range\"))")
                    } else {
                        format!("({value} as {ty})")
                    });
                }
                Expr::IntLit(l) => {
                    return Ok(if l.value.starts_with('-') {
                        format!("({}{ty})", l.value)
                    } else {
                        format!("{}{ty}", l.value)
                    })
                }
                _ => return Ok(format!("({} as {ty})", self.e_inner(e, None)?)),
            }
        }
        match e {
            Expr::Spent(_) => {
                Err("cost_unavailable: Stage 5 cost verification is not implemented yet".into())
            }
            Expr::Var(x) if self.try_values.contains_key(&x.name) => {
                Ok(self.try_values.remove(&x.name).unwrap_or_default())
            }
            // GAPFIX-25: an inout String hands its buffer over in `*s = f(move s, ..)` (the result is stored back)
            Expr::Move(x)
                if x.fields.is_empty()
                    && (self.resizable_inouts.contains(&x.name)
                        || self.inouts.contains(&x.name)
                            && x.ty
                                .as_deref()
                                .is_some_and(|t| t == "string" || t.starts_with("hashmap<"))) =>
            {
                Ok(format!("::std::mem::take({})", x.name))
            }
            Expr::Move(x) if x.fields.is_empty() => Ok(x.name.clone()),
            // LB9 (R-6g8-4): a consuming match binder owns its payload
            Expr::Move(x) if self.owned_binders.contains(&x.name) => {
                Ok(format!("{}.{}", x.name, x.fields.join(".")))
            }
            // P6: a destructuring temp, or a tuple-typed component of an owned local, moves out by a partial move
            // (`mem::take` would need `Default`, which a tuple holding a struct or an enum lacks)
            Expr::Move(x)
                if x.name.starts_with("pruv_tup_d")
                    || (x.ty.as_deref().is_some_and(crate::gtype::is_tuple_name)
                        && !self.inouts.contains(&x.name)) =>
            {
                Ok(format!("{}.{}", x.name, x.fields.join(".")))
            }
            // P10 (G-B2-L1): a field of an owned root (a take parameter or a local, not a place or a view) moves out
            // by a partial move, as hand Rust writes it; Rust allows the restore that reassigns it
            Expr::Move(x)
                if !self.inouts.contains(&x.name)
                    && !self.refs.contains(&x.name)
                    && (self.take_params.contains(&x.name) || !self.params.contains(&x.name)) =>
            {
                Ok(format!("{}.{}", x.name, x.fields.join(".")))
            }
            Expr::Move(x) => Ok(format!(
                "::std::mem::take(&mut {}.{})",
                x.name,
                x.fields.join(".")
            )),
            // G5 A0: never reaches the generator (the driver's A0 guard stops the program earlier)
            Expr::InoutArg(_) => Err("G5 inout argument reached the Rust generator".to_string()),
            Expr::Call(c) if crate::ast::ValueIf::matches(c) && self.static_arm => {
                // LG7-12 (R-6g8-3): only the result arms of a static text local's value are static
                self.static_arm = false;
                let yields = std::mem::take(&mut self.static_yield);
                let cond = self.e(&c.args[0]);
                self.static_yield = yields;
                let then = self.static_arm_e(&c.args[1])?;
                let els = self.static_arm_e(&c.args[2])?;
                // a nested arm `if` or `match` prints without parentheses, an `else if` chain as hand Rust writes it
                let bare = |v: &str| {
                    v.strip_prefix('(')
                        .and_then(|v| v.strip_suffix(')'))
                        .map(str::to_string)
                };
                let then = if static_select(&c.args[1]) {
                    bare(&then).unwrap_or(then)
                } else {
                    then
                };
                let els = match bare(&els) {
                    Some(v) if matches!(&c.args[2], Expr::Call(x) if crate::ast::ValueIf::matches(x)) => {
                        v
                    }
                    Some(v) if static_select(&c.args[2]) => format!("{{ {v} }}"),
                    _ => format!("{{ {els} }}"),
                };
                Ok(format!("(if {} {{ {} }} else {})", cond?, then, els))
            }
            Expr::Call(c) if crate::ast::ValueIf::matches(c) => Ok(format!(
                "(if {} {{ {} }} else {{ {} }})",
                self.e(&c.args[0])?,
                operand(self, &c.args[1])?,
                operand(self, &c.args[2])?
            )),
            Expr::Call(c) if ValueMatch::product_binding(c).is_some() => {
                let name = ValueMatch::product_binding(c).unwrap();
                let shape = self
                    .product_shape(name)
                    .ok_or("missing product match shape")?;
                self.product_value(shape, e, wide)
            }
            Expr::Call(c) if crate::ast::ValueMatch::matches(c) => {
                // LG7-12 (R-6g8-3): the arms of a static text local's value match are static, its scrutinee is not
                let st = std::mem::take(&mut self.static_arm);
                let yields = std::mem::replace(&mut self.static_yield, st);
                // P9a-5: Rust's own value `match`; only the chosen arm runs. The `return` flag belongs to this match
                // only (a nested match in its scrutinee or arms is not the whole value)
                let sole_flag = std::mem::take(&mut self.value_sole);
                if self.value_match_stmt(&c.args[0]) {
                    // P9a-6 remaining: a scrutinee holding owned or borrowed data, or a map/vec accessor call, prints
                    // as the statement `match` (consume vs view, binder preludes, accessor shapes) whose arm bodies
                    // end in the arm value as their tail expression
                    let saved = std::mem::take(&mut self.out);
                    // the whole value of a `return`: a dead owned local is consumed as by the statement form (no other
                    // operand of the statement reads it); elsewhere the scrutinee is viewed
                    let sole = sole_flag
                        && matches!(&c.args[0], Expr::Var(v)
                        if c.args[1..].iter().all(|a| { let mut n = HashSet::new(); crate::refine::expr_names(a, &mut n); !n.contains(&v.name) }));
                    let view = std::mem::replace(&mut self.value_view, !sole);
                    let outer = std::mem::replace(&mut self.wide_yield, wide);
                    let r = self.stmt(&Stmt::Match(crate::ast::ValueMatch::as_match(c)), 0);
                    self.wide_yield = outer;
                    self.value_view = view;
                    self.static_yield = yields;
                    let body = std::mem::replace(&mut self.out, saved);
                    r?;
                    return Ok(format!(
                        "({})",
                        body.iter()
                            .map(|l| l.trim_start())
                            .collect::<Vec<_>>()
                            .join(" ")
                    ));
                }
                self.static_yield = yields;
                let mut out = format!("(match {} {{", self.e(&c.args[0])?);
                for (a, v) in crate::ast::ValueMatch::arms(c)
                    .iter()
                    .zip(c.args[1..].iter())
                {
                    let v = if st && static_select(v) {
                        let t = self.static_arm_e(v)?;
                        t.strip_prefix('(')
                            .and_then(|v| v.strip_suffix(')'))
                            .map_or(t.clone(), str::to_string)
                    } else if st {
                        self.static_arm_e(v)?
                    } else {
                        operand(self, v)?
                    };
                    out.push_str(&format!(" {} => {{ {} }},", value_arm_pattern(a), v));
                }
                out.push_str(" })");
                Ok(out)
            }
            Expr::IntLit(x) => {
                // P7: char/byte literals and constant uses keep the hand-Rust spelling
                match &x.kind {
                    crate::ast::LitKind::Char => return Ok(rust_char_lit(&x.value, false)),
                    crate::ast::LitKind::Byte => return Ok(rust_char_lit(&x.value, true)),
                    crate::ast::LitKind::Const(name) => {
                        // Large cells were handled above. A small cell of a widened table still fits.
                        if !self.wide_tables.is_empty()
                            && name
                                .split_once('[')
                                .is_some_and(|(id, _)| self.wide_tables.contains(id))
                        {
                            return Ok(format!("({name} as {})", x.ty.as_deref().unwrap()));
                        }
                        return Ok(name.clone());
                    }
                    crate::ast::LitKind::Float => return Ok(format!("{}_f64", x.value)),
                    crate::ast::LitKind::Int => {}
                }
                let width =
                    x.ty.as_deref()
                        .and_then(crate::intwidth::of)
                        .unwrap_or(&crate::intwidth::I64);
                let ty = width.name;
                if width.signed && x.value.starts_with('-') && x.value == width.min.to_string() {
                    return Ok(format!("{ty}::MIN"));
                }
                Ok(if x.value.starts_with('-') {
                    format!("({}{ty})", x.value)
                } else {
                    format!("{}{}", x.value, ty)
                })
            }
            Expr::BoolLit(x) => Ok((if x.value { "true" } else { "false" }).to_string()),
            Expr::StrLit(x) if std::mem::take(&mut self.static_arm) => Ok(lit_str(&x.value)), // LG7-12
            Expr::StrLit(x) => Ok(format!(
                "::std::string::String::from({})",
                lit_str(&x.value)
            )), // G2 B2
            Expr::Var(x)
                if self.map_views.contains(&x.name)
                    || (self.inouts.contains(&x.name)
                        && x.ty.as_deref().is_some_and(|t| {
                            !GType::from_key(t).is_array()
                                && !key_is_collection(t)
                                && !self.is_ext(Some(t))
                        })) =>
            {
                Ok(format!("(*{})", x.name))
            }
            Expr::Var(x) if self.struct_refs.contains(&x.name) => Ok(format!("(*{})", x.name)),
            Expr::Var(x) => Ok(x.name.clone()),
            Expr::Unary(x) => {
                if !self.verified && x.op == "-" && expr_ty(&x.operand).as_deref() != Some("f64") {
                    return Ok(format!("pruv_neg({})", operand(self, &x.operand)?));
                }
                Ok(format!(
                    "({}{})",
                    if x.op == "~" { "!" } else { &x.op },
                    operand(self, &x.operand)?
                ))
            }
            Expr::Binary(x)
                if x.ty
                    .as_deref()
                    .and_then(crate::intwidth::native_bit_width)
                    .is_some()
                    && contract_op_name(&x.op).is_some() =>
            {
                let l = operand(self, &x.left)?;
                let op = &x.op;
                let r = if matches!(op.as_str(), "<<" | ">>") {
                    self.e(&x.right)?
                } else {
                    operand(self, &x.right)?
                };
                if self.verified || !matches!(op.as_str(), "<<" | ">>") {
                    return Ok(format!("({l} {op} {r})"));
                }
                let width = x.ty.as_deref().and_then(crate::intwidth::of).unwrap();
                let (ty, bits) = (wide.unwrap_or(width.name), width.bits);
                Ok(format!("{{ let (a, k): ({ty}, _) = ({l}, {r}); if (k as u128) >= {bits} {{ pruv_ovf(\"shift count outside 0..{bits}\") }} a.wrapping_{}(k as u32) }}", if op == "<<" { "shl" } else { "shr" }))
            }
            Expr::Binary(x)
                if x.ty.as_deref() == Some("u64")
                    && matches!(x.op.as_str(), "&" | "|" | "^" | "<<" | ">>") =>
            {
                // SD-LANG-4 (R-6p-20): u64 bit operations are Rust's; without verification a shift checks its count and
                // `<<` checks that no bit is lost (the proof obligations)
                let l = self.e(&x.left)?;
                let r = self.e(&x.right)?;
                if self.verified || !matches!(x.op.as_str(), "<<" | ">>") {
                    return Ok(format!("({} {} {})", l, x.op, r));
                }
                let lost = if x.op == "<<" {
                    " if (pruv_r >> pruv_k) != pruv_a { pruv_ovf(\"overflow in <<\") }"
                } else {
                    ""
                };
                Ok(format!("{{ let (pruv_a, pruv_k): (u64, i64) = ({l}, ({r}) as i64); if pruv_k < 0 || pruv_k >= 64 {{ pruv_ovf(\"shift count outside 0..64\") }} let pruv_r: u64 = pruv_a {} pruv_k;{lost} pruv_r }}", x.op))
            }
            Expr::Binary(x) => {
                if let Some((call, op)) = str_cmp_zero(x) {
                    let (a, b) = self.str_cmp_operands(call)?;
                    return Ok(format!("({a} {op} {b})"));
                }
                if !self.verified && expr_ty(&x.left).as_deref() != Some("f64") {
                    if let Some(f) = shift_safe(&x.op) {
                        let l = self.e(&x.left)?;
                        let r = self.e(&x.right)?;
                        let r = if expr_ty(&x.right).as_deref().is_some_and(|t| t != "i64") {
                            format!("({r} as i64)")
                        } else {
                            r
                        };
                        self.need_shift.insert(x.op.clone());
                        return Ok(format!("{}({}, {})", f, l, r));
                    }
                    if let Some((method, message)) = safe_arith(&x.op) {
                        let l = operand(self, &x.left)?;
                        let r = operand(self, &x.right)?;
                        if let Some(width) = wide
                            .or(x.ty.as_deref())
                            .and_then(crate::intwidth::of)
                            .filter(|width| width.name != "i64")
                        {
                            self.small_int_helpers.insert((method, width.name, message));
                            return Ok(format!("pruv_{method}_{}({l}, {r})", width.name));
                        }
                        return Ok(format!("pruv_{method}({l}, {r})"));
                    }
                }
                let l = operand(self, &x.left)?;
                let r = operand(self, &x.right)?;
                Ok(format!("({} {} {})", l, x.op, r))
            }
            Expr::Index(x)
                if !self.mut_slots.is_empty() && self.mut_slot(&place_key(&x.array)).is_some() =>
            {
                // P16: the rewritten `*x` of an iter_mut body
                let (binder, stored, ty) = self.mut_slot(&place_key(&x.array)).unwrap();
                // R-6p-5e: a byte compare retypes the read to its stored u8, so no widening then
                if stored != ty && x.ty.as_deref() != Some(stored.as_str()) {
                    return Ok(format!("((*{binder}) as {ty})"));
                }
                Ok(format!("(*{binder})"))
            }
            Expr::Index(x)
                if matches!(
                    expr_ty(&x.array).as_deref(),
                    Some("str" | "string" | "boxed_str")
                ) =>
            {
                let byte = x.ty.as_deref() == Some("u8");
                if !self.verified {
                    let a = self.arr_ref(&x.array)?;
                    let i = self.idx_i64(&x.index)?;
                    let value = format!("pruv_get_str({a}, {i})");
                    return Ok(if byte {
                        format!("({value} as u8)")
                    } else {
                        value
                    });
                }
                let a = self.e(&x.array)?;
                let i = self.idx_usize(&x.index)?;
                let value = format!("(unsafe {{ *{a}.as_bytes().get_unchecked({i}) }})");
                Ok(if byte {
                    value
                } else {
                    format!("({value} as i64)")
                })
            }
            Expr::Index(x) if expr_ty(&x.array).as_deref().and_then(direct_elem).is_some() => {
                // A fixed array or f64 element is read at its own type (no widening)
                let a = self.e(&x.array)?;
                if !self.verified {
                    let i = self.idx_i64(&x.index)?;
                    return Ok(format!(
                        "{{ let pruv_fa = &{a}; pruv_fa[pruv_idx({i}, pruv_fa.len())] }}"
                    ));
                }
                let i = self.idx_usize(&x.index)?;
                Ok(format!("(unsafe {{ *{a}.get_unchecked({i}) }})"))
            }
            Expr::Index(x) => {
                let elem = elem_of(&x.array);
                if !self.verified {
                    let a = self.arr_ref(&x.array)?;
                    let i = self.idx_i64(&x.index)?;
                    if elem != "i64" {
                        let value = format!("pruv_get_{elem}({a}, {i})");
                        return Ok(if x.ty.as_deref() == Some("u8") {
                            format!("({value} as u8)")
                        } else {
                            value
                        });
                    }
                    return Ok(format!("pruv_get({}, {})", a, i));
                }
                let a = self.e(&x.array)?;
                let i = self.idx_usize(&x.index)?;
                if x.ty.as_deref() != Some("u8")
                    && (matches!(elem, "u8" | "u16") || self.layout(&x.array) != "i64")
                {
                    return Ok(format!(
                        "((unsafe {{ *{}.get_unchecked({}) }}) as i64)",
                        a, i
                    ));
                }
                Ok(format!("(unsafe {{ *{}.get_unchecked({}) }})", a, i))
            }
            Expr::Ctor(x) => {
                // G3: explicit payload type, never left to Rust inference
                if let Some(g) = ctor_type(&x.ty) {
                    let rx = rty_g(&g.args[0], false);
                    if x.name == "None" {
                        return Ok(format!("None::<{}>", rx));
                    }
                    let a = match &x.arg {
                        Some(a) if x.name != "Err" && g.view_payload().is_some() => {
                            self.borrowed_value(a)?
                        }
                        Some(a) => self.e(a)?,
                        // R-6g7-1: Ok(()) of a Result<(), E>
                        None if x.name == "Ok" => "()".to_string(),
                        None => {
                            return Err(
                                "codegen: contract-only expression in code: None".to_string()
                            )
                        }
                    };
                    if x.name == "Some" {
                        return Ok(format!("Some::<{}>({})", rx, a));
                    }
                    let re = crate::emit_common::result_error_rty(&g);
                    return Ok(format!("{}::<{}, {}>({})", x.name, rx, re, a));
                }
                // P9a-6: the legacy `option` / `result` keys are Option<i64> / Result<i64, i64>; spell the type so a
                // bare `None` / `Err(e)` (for example a match scrutinee) is never left to Rust inference (E0282)
                let legacy = match x.ty.as_deref() {
                    Some("option") => "::<i64>",
                    Some("result") => "::<i64, i64>",
                    _ => "",
                };
                if x.name == "None" {
                    return Ok(format!("None{legacy}"));
                }
                match &x.arg {
                    Some(a) => Ok(format!("{}{}({})", x.name, legacy, self.e(a)?)),
                    None => Err("codegen: contract-only expression in code: None".to_string()),
                }
            }
            Expr::StructLit(x) => {
                // Declaration order = left-to-right evaluation; wrap in parentheses so that `if S { .. }.x` parses
                let fs: Vec<FieldDecl> = k_fields(&self.table, &x.name, None)?.to_vec();
                if fs.is_empty() {
                    if crate::llvmgen::sealed_record(&self.table, &x.name).is_some() {
                        return Ok(format!("({} {{ pruv_seal: () }})", x.name));
                    }
                    return Ok(format!("({} {{}})", x.name));
                }
                let vals = init_map(&x.fields);
                let mut parts: Vec<String> = Vec::new();
                for f in &fs {
                    let v = init_value(&vals, &f.name)?;
                    if f.borrowed {
                        parts.push(format!("{}: {}", f.name, self.borrowed_value(v)?));
                    } else if !self.ext.is_empty() {
                        // G9: constructor fields are owning positions; a recursive edge is boxed
                        let fv = self.field_value(v, &format!("{}.{}", x.name, f.name))?;
                        parts.push(format!("{}: {}", f.name, fv));
                    } else {
                        parts.push(format!("{}: {}", f.name, self.e(v)?));
                    }
                }
                if let Some(t) = tuple_lit(&x.name, &fs, &parts) {
                    return Ok(t);
                }
                Ok(format!("({} {{ {} }})", x.name, parts.join(", ")))
            }
            Expr::EnumCtor(x) => {
                let ctor = format!("{}::{}", x.enum_name, x.variant);
                if x.args.is_empty() {
                    return Ok(ctor);
                }
                let mut parts: Vec<String> = Vec::new();
                if !self.ext.is_empty() {
                    // G9
                    let vf: Vec<FieldDecl> = k_variant(&self.table, &x.enum_name, &x.variant)?
                        .fields
                        .clone();
                    for (a, fd) in x.args.iter().zip(vf.iter()) {
                        parts.push(self.field_value(
                            a,
                            &format!("{}::{}.{}", x.enum_name, x.variant, fd.name),
                        )?);
                    }
                } else {
                    for a in &x.args {
                        parts.push(self.e(a)?);
                    }
                }
                Ok(format!("{}({})", ctor, parts.join(", ")))
            }
            Expr::FieldAccess(x) => {
                // D90: a nested field path stays one place inside the block
                let mut base = x.base.as_ref();
                let mut path = vec![x.field.as_str()];
                while let Expr::FieldAccess(inner) = base {
                    path.insert(0, inner.field.as_str());
                    base = inner.base.as_ref();
                }
                if let Expr::Call(call) = base {
                    if call.name == "vec_get"
                        && !self.fmap.contains_key(&call.name)
                        && self.is_ext(expr_ty(base).as_deref())
                        && self.unchecked_collections()
                        && !expr_ty(&call.args[0])
                            .as_deref()
                            .is_some_and(|ty| ty.starts_with("vecdeque<"))
                        && !expr_ty(base)
                            .as_deref()
                            .is_some_and(|ty| self.is_recursive(ty))
                    {
                        let (_, types) = crate::foreign_shim::inst_types(call);
                        self.fg_mut()?.record_inline_catalog(&call.name, &types);
                        let v = self.e(&call.args[0])?;
                        let i = self.e(&call.args[1])?;
                        let field = format!(
                            "(*({}).get_unchecked(({}) as usize)).{}",
                            v,
                            i,
                            path.join(".")
                        );
                        return Ok(
                            if self.is_ext(expr_ty(e).as_deref())
                                || expr_ty(e).as_deref().is_some_and(|ty| {
                                    let t = GType::from_key(ty);
                                    key_is_collection(ty)
                                        || t.is_array()
                                        || t.owns_string()
                                        || t.has_buffer_value()
                                })
                            {
                                // an extended or collection field (R-6e-31h: or an owned Option<String> / Option<[T]>) stays a place so a read view borrows it once, in place (no move out of the Vec; LMAPST-G2: a `&(unsafe { &x })` argument was E0308)
                                format!(
                                    "(*unsafe {{ ({}).get_unchecked(({}) as usize) }}).{}",
                                    v,
                                    i,
                                    path.join(".")
                                )
                            } else {
                                format!("(unsafe {{ {} }})", field)
                            },
                        );
                    }
                }
                if let Expr::Var(v) = x.base.as_ref() {
                    if self.struct_refs.contains(&v.name) {
                        return Ok(format!("{}.{}", v.name, x.field)); // R-6g9-21: auto-deref of a `&S`
                    }
                }
                Ok(format!("{}.{}", self.e(&x.base)?, x.field))
            }
            Expr::Call(x) if crate::check::is_array_lit(&x.name) => {
                // P7-1: `[a, b]` / `[x; N]` literals (the let annotation spells the element type)
                let static_str =
                    x.ty.as_deref()
                        .and_then(fixed_key)
                        .is_some_and(|ty| ty.is_fixed_str());
                let mut element = |a: &Expr| {
                    if static_str {
                        self.borrowed_value(a)
                    } else {
                        self.e(a)
                    }
                };
                if let Some(n) = crate::ast::array_repeat_len(&x.name) {
                    let v = element(arg(&x.args, 0)?)?;
                    return Ok(format!("[{v}; {n}]"));
                }
                let vs = x.args.iter().map(element).collect::<R<Vec<_>>>()?;
                Ok(format!("[{}]", vs.join(", ")))
            }
            Expr::Call(x) => {
                let n = x.name.as_str();
                let a = &x.args;
                if matches!(n, "pruv_iter_position" | "pruv_iter_all" | "pruv_iter_any") {
                    let [receiver, Expr::Call(closure)] = a.as_slice() else {
                        return Err("invalid iterator predicate".into());
                    };
                    let callback = self.fmap[&closure.name];
                    let name = if self.explicit {
                        self.callee(&closure.name)
                    } else if self.verified && self.body_named.contains(&closure.name) {
                        format!("{}__pruv_body", closure.name)
                    } else {
                        closure.name.clone()
                    };
                    let place = self.e(receiver)?;
                    let mut args =
                        self.user_call_args(&closure.name, &closure.args, Some(callback))?;
                    let ty = callback
                        .params
                        .last()
                        .ok_or("missing iterator element")?
                        .ty
                        .as_str();
                    let item = match ty {
                        "str" => "pruv_e.as_str()".to_string(),
                        "i64" => "(*pruv_e as i64)".to_string(),
                        _ => "*pruv_e".to_string(),
                    };
                    args.push(item);
                    let method = n.trim_start_matches("pruv_iter_");
                    return Ok(format!(
                        "({place}).iter().{method}(|pruv_e| self::{name}({}))",
                        args.join(", ")
                    ));
                }
                if let Some(target) = crate::intwidth::of(n).filter(|_| {
                    a.first()
                        .is_some_and(|src| expr_ty(src).as_deref() == Some("f64"))
                }) {
                    // P18a: Rust `as` saturates and maps NaN to 0; the proof rules both out, --no-verify panics instead
                    let value = self.e(arg(a, 0)?)?;
                    return Ok(if self.verified {
                        format!("({value} as {n})")
                    } else {
                        let (lo, hi) = (target.min, target.max + 1);
                        format!("{{ let pruv_f: f64 = {value}; if pruv_f.is_finite() && pruv_f >= {lo}.0_f64 && pruv_f < {hi}.0_f64 {{ pruv_f as {n} }} else {{ pruv_ovf(\"cast out of range\") }} }}")
                    });
                }
                if n == "f64_clamp" && !self.verified {
                    // P18a: Rust clamp panics on lo > hi or a NaN bound; keep the pruv overflow exit instead
                    let (v, lo, hi) = (
                        self.e(arg(a, 0)?)?,
                        self.e(arg(a, 1)?)?,
                        self.e(arg(a, 2)?)?,
                    );
                    // operands in source order, each once, then the bound check
                    return Ok(format!("{{ let (pruv_x, pruv_lo, pruv_hi): (f64, f64, f64) = ({v}, {lo}, {hi}); if !(pruv_lo <= pruv_hi) {{ pruv_ovf(\"f64_clamp bounds\") }} pruv_x.clamp(pruv_lo, pruv_hi) }}"));
                }
                if n == "f64_sat" {
                    let t = x.ty.as_deref().ok_or("missing f64_sat result type")?;
                    return Ok(format!("({} as {t})", self.e(arg(a, 0)?)?));
                }
                if f64_method(n, &[]).is_some() {
                    let xs = f64_args(n, a, |s| {
                        if n == "f64" {
                            self.cast_operand(s)
                        } else {
                            self.e(s)
                        }
                    })?;
                    return Ok(f64_method(n, &xs).unwrap_or_default());
                }
                if let Some(target) = crate::intwidth::of(n) {
                    let src = arg(a, 0)?;
                    if self.verified {
                        if let Some(ix) = stored_index(src, n) {
                            if !self.mut_slots.is_empty() {
                                if let Some((binder, stored, _)) =
                                    self.mut_slot(&place_key(&ix.array))
                                {
                                    if stored == n {
                                        return Ok(format!("(*{binder})"));
                                    }
                                }
                            }
                            let a = self.e(&ix.array)?;
                            let i = self.idx_usize(&ix.index)?;
                            return Ok(format!("(unsafe {{ *{a}.get_unchecked({i}) }})"));
                        }
                    }
                    let source = expr_ty(src)
                        .as_deref()
                        .and_then(crate::intwidth::of)
                        .unwrap_or(&crate::intwidth::I64);
                    let value = self.cast_operand(src)?;
                    return if target.name == "usize"
                        && matches!(src, Expr::Call(c) if c.name == "len" && source == target)
                    {
                        Ok(value)
                    } else if !self.verified && !source.fits_in(target) {
                        Ok(format!("{}::try_from({value}).unwrap_or_else(|_| pruv_ovf(\"cast out of range\"))", target.name))
                    } else if target.is_char() && !source.fits_in(target) {
                        // P7: a proven u32 -> char (R-6t-2); Rust `as char` only takes u8
                        Ok(format!(
                            "(unsafe {{ ::std::char::from_u32_unchecked({value}) }})"
                        ))
                    } else {
                        Ok(format!("({value} as {})", target.name))
                    };
                }
                if n == "len" {
                    if let Expr::StrLit(lit) = arg(a, 0)? {
                        // GAPFIX15-1 (LMAPVO-G4): the byte length of a literal is a constant (no String)
                        let k = lit.value.len();
                        return Ok(if x.ty.as_deref() == Some("usize") {
                            format!("{k}usize")
                        } else {
                            format!("{k}i64")
                        });
                    }
                    let value = match self.lit_call(arg(a, 0)?)? {
                        Some(s) => s,
                        None => self.e(arg(a, 0)?)?,
                    };
                    return Ok(if x.ty.as_deref() == Some("usize") {
                        format!("{value}.len()")
                    } else {
                        format!("({value}.len() as i64)")
                    });
                }
                if n == "alloc" {
                    let elem = x.ty.as_deref().and_then(array_elem_name).unwrap_or("i64");
                    if !self.verified {
                        let n0 = self.idx_i64(arg(a, 0)?)?;
                        let v0 = self.e(arg(a, 1)?)?;
                        if elem == "f64" {
                            // P18a-3: inline, so the shared prelude (and every golden) stays unchanged
                            return Ok(self.cost_buffer(format!(
                                "{{ let pruv_n: i64 = {}; let pruv_v: f64 = {}; if pruv_n < 0 || pruv_n > (1i64 << 40) {{ pruv_ovf(\"alloc length outside 0..2^40\") }} vec![pruv_v; pruv_n as usize] }}",
                                n0, v0
                            )));
                        }
                        let f = if elem == "i64" {
                            "pruv_alloc".to_string()
                        } else {
                            format!("pruv_alloc_{elem}")
                        };
                        return Ok(self.cost_buffer(format!("{}({}, {})", f, n0, v0)));
                    }
                    // Source order: n first, v later (vec![v; n] evaluates v first)
                    let n0 = self.e(arg(a, 0)?)?;
                    let v0 = self.e(arg(a, 1)?)?;
                    if expr_ty(&a[0]).as_deref() == Some("usize") {
                        let layout = if elem == "i64" { self.layout(e) } else { elem };
                        let fill = match &a[1] {
                            Expr::IntLit(lit)
                                if crate::intwidth::of(layout).is_some_and(|w| {
                                    lit.value
                                        .parse::<i128>()
                                        .is_ok_and(|v| w.min <= v && v <= w.max)
                                }) =>
                            {
                                format!("{}{layout}", lit.value)
                            }
                            _ if matches!(layout, "bool" | "f64" | "i64") => v0,
                            _ => format!("({v0}) as {layout}"),
                        };
                        return Ok(format!(
                            "{{ let pruv_n: usize = {n0}; vec![{fill}; pruv_n] }}"
                        ));
                    }
                    if matches!(elem, "bool" | "f64") {
                        return Ok(format!(
                            "{{ let pruv_n: i64 = {}; let pruv_v: {elem} = {}; vec![pruv_v; pruv_n as usize] }}",
                            n0, v0
                        ));
                    }
                    return Ok(format!(
                        "{{ let pruv_n: i64 = {}; let pruv_v: i64 = {}; vec![pruv_v{}; pruv_n as usize] }}",
                        n0,
                        v0,
                        {
                            let layout = if elem == "i64" { self.layout(e) } else { elem };
                            if layout == "i64" { String::new() } else { format!(" as {layout}") }
                        }
                    ));
                }
                if n == "copy" {
                    // copy of an owned local that the enclosing return moves: the local itself is the copy.
                    if !self.cost {
                        if let a0 @ Expr::Var(v) = arg(a, 0)? {
                            // a borrowed binder (a viewing match arm) is not the copy (P9a-6 remaining); a fixed array
                            // `[T; N]` is a plain value, its copy is a new `Vec` (R-6t-4e, gap 11b)
                            if self.moving.contains(&v.name)
                                && !self.refs.contains(&v.name)
                                && !v.ty.as_deref().is_some_and(|t| fixed_key(t).is_some())
                            {
                                return self.e(a0);
                            }
                        }
                        if let a0 @ Expr::FieldAccess(x) = arg(a, 0)? {
                            if let Expr::Var(v) = &*x.base {
                                if self.moving.contains(&v.name)
                                    && !self.field_boxed(&v.ty, &x.field)
                                    && !self.is_ref_value(a0)
                                    && !x.ty.as_deref().is_some_and(|t| fixed_key(t).is_some())
                                {
                                    return self.e(a0);
                                }
                            }
                        }
                    }
                    if expr_ty(arg(a, 0)?).as_deref() == Some("str") {
                        // G2 B2
                        let result = format!("{}.to_owned()", self.e(arg(a, 0)?)?);
                        return Ok(self.cost_buffer(result));
                    }
                    if matches!(arg(a, 0)?, Expr::Call(x) if x.name == "subview") {
                        // LG8: copy(subview(a, lo, hi))
                        let result = format!("({}).to_vec()", self.e(arg(a, 0)?)?);
                        return Ok(self.cost_buffer(result));
                    }
                    let result = format!("{}.to_vec()", self.e(arg(a, 0)?)?);
                    return Ok(self.cost_buffer(result));
                }
                if n == "truncate" {
                    // truncate of an owned local at its last use shortens the local in place; otherwise copy the prefix (R03L: a shortened
                    // vector with over half its capacity unused releases the rest)
                    if !self.cost {
                        if let a0 @ Expr::Var(v) = arg(a, 0)? {
                            if self.moving.contains(&v.name) {
                                let m0 = self.e(arg(a, 1)?)?;
                                let t0 = self.e(a0)?;
                                let chk = if self.verified {
                                    ""
                                } else {
                                    "if pruv_m < 0 || (pruv_m as u64) > (pruv_t.len() as u64) { pruv_oob(pruv_m, pruv_t.len()) } "
                                };
                                return Ok(format!(
                                    "{{ let pruv_m: i64 = {}; let mut pruv_t = {}; {}pruv_t.truncate(pruv_m as usize); if pruv_t.capacity() / 2 > pruv_t.len() {{ pruv_t.shrink_to_fit(); }} pruv_t }}",
                                    m0, t0, chk
                                ));
                            }
                        }
                    }
                    let a0 = self.arr_ref(arg(a, 0)?)?;
                    let m0 = self.e(arg(a, 1)?)?;
                    let result = if !self.verified {
                        format!("{{ let pruv_a = {}; let pruv_m: i64 = {}; if pruv_m < 0 || (pruv_m as u64) > (pruv_a.len() as u64) {{ pruv_oob(pruv_m, pruv_a.len()) }} pruv_a[..(pruv_m as usize)].to_vec() }}", a0, m0)
                    } else {
                        format!("{{ let pruv_a = {}; let pruv_m: i64 = {}; unsafe {{ pruv_a.get_unchecked(..(pruv_m as usize)) }}.to_vec() }}", a0, m0)
                    };
                    return Ok(self.cost_buffer(result));
                }
                if n == "resize" {
                    let result = self.resize_expr(e, a, None)?;
                    return Ok(self.cost_buffer(result));
                }
                if n == "arr_binary_search" {
                    // P19 (R-6z2-2): std binary_search; the indices come back as i64. A value outside the storage
                    // layout of a narrowed [i64] cannot be an element: it is the insertion point 0 or len(a).
                    let a0 = self.arr_ref(arg(a, 0)?)?;
                    let x0 = self.e(arg(a, 1)?)?;
                    let declared = expr_ty(arg(a, 0)?)
                        .as_deref()
                        .and_then(array_elem_name)
                        .unwrap_or("i64")
                        .to_string();
                    let layout = if declared == "i64" {
                        self.layout(arg(a, 0)?)
                    } else {
                        declared.as_str()
                    }
                    .to_string();
                    let mut head = format!("{{ let pruv_a = {a0}; let pruv_x: i64 = {x0}; ");
                    if !self.verified {
                        head.push_str(&buffer_elem_check(&declared, "pruv_x"));
                        head.push_str("if !pruv_a.windows(2).all(|pruv_w| pruv_w[0] <= pruv_w[1]) { panic!(\"pruv: arr_binary_search needs a sorted array\") } ");
                    }
                    let search = |x: &str| {
                        format!("pruv_a.binary_search(&{x}).map(|pruv_i| pruv_i as i64).map_err(|pruv_i| pruv_i as i64)")
                    };
                    if layout == "i64" {
                        return Ok(format!("{head}{} }}", search("pruv_x")));
                    }
                    if declared != "i64" {
                        return Ok(format!(
                            "{head}{} }}",
                            search(&format!("(pruv_x as {layout})"))
                        ));
                    }
                    return Ok(format!(
                        "{head}if pruv_x < ({layout}::MIN as i64) {{ Err(0) }} else if pruv_x > ({layout}::MAX as i64) {{ Err(pruv_a.len() as i64) }} else {{ {} }} }}",
                        search(&format!("(pruv_x as {layout})"))
                    ));
                }
                if n == "find_byte" {
                    // LB6 MC (R-6g5-3): the first b in a[lo..hi], or hi; source order a, b, lo, hi (codegen.py)
                    let a0 = self.byte_bind("pruv_fa", arg(a, 0)?)?;
                    let b0 = self.e(arg(a, 1)?)?;
                    let lo0 = self.e(arg(a, 2)?)?;
                    let hi0 = self.e(arg(a, 3)?)?;
                    let mut head = format!(
                        "{{ {}let pruv_b: i64 = {}; let pruv_lo: i64 = {}; let pruv_hi: i64 = {}; ",
                        a0, b0, lo0, hi0
                    );
                    let rng = "(pruv_lo as usize)..(pruv_hi as usize)";
                    let sl = if self.verified {
                        format!("unsafe {{ pruv_fa.get_unchecked({}) }}", rng)
                    } else {
                        head.push_str("if pruv_lo < 0 || pruv_lo > pruv_hi || pruv_hi > (pruv_fa.len() as i64) { pruv_oob(pruv_hi, pruv_fa.len()) } if pruv_b < 0 || pruv_b > 255 { panic!(\"pruv: element out of range: {} (u8 0..=255)\", pruv_b) } ");
                        format!("&pruv_fa[{}]", rng)
                    };
                    // SD-LANG-32 (R-6g5-3a): libc memchr as on LLVM and in hand std `read_until` (std links libc; no
                    // crate); an empty range has no match and never reaches memchr
                    return Ok(format!(
                        "{}let pruv_s: &[u8] = {}; if pruv_s.is_empty() {{ pruv_hi }} else {{ #[cfg(target_arch = \"wasm32\")] {{ pruv_s.iter().position(|&b| b == pruv_b as u8).map_or(pruv_hi, |i| pruv_lo + i as i64) }} #[cfg(not(target_arch = \"wasm32\"))] {{ unsafe extern \"C\" {{ fn memchr(s: *const u8, c: i32, n: usize) -> *const u8; }} let pruv_q = unsafe {{ memchr(pruv_s.as_ptr(), (pruv_b as u8) as i32, pruv_s.len()) }}; if pruv_q.is_null() {{ pruv_hi }} else {{ pruv_lo + (pruv_q as usize - pruv_s.as_ptr() as usize) as i64 }} }} }} }}",
                        head, sl
                    ));
                }
                if n == "eq_range" {
                    // L3-10: eq_range: slice equality of a[i..i+n] and b[j..j+n]; unchecked slices when verified
                    // the five arguments are bound once each, in source order a, i, b, j, n (SPEC.md eq_range)
                    // 4.3f-S (R-6b-4): a `str` operand compares its bytes (`as_bytes()`)
                    let a0 = self.byte_bind("pruv_ea", arg(a, 0)?)?;
                    let i0 = self.e(arg(a, 1)?)?;
                    let b0 = self.byte_bind("pruv_eb", arg(a, 2)?)?;
                    let j0 = self.e(arg(a, 3)?)?;
                    let n0 = self.e(arg(a, 4)?)?;
                    let head = format!(
                        "{{ {}let pruv_i: i64 = {}; {}let pruv_j: i64 = {}; let pruv_n: i64 = {}; ",
                        a0, i0, b0, j0, n0
                    );
                    if self.verified {
                        return Ok(format!(
                            "{}(unsafe {{ pruv_ea.get_unchecked((pruv_i as usize)..((pruv_i + pruv_n) as usize)) }}) == (unsafe {{ pruv_eb.get_unchecked((pruv_j as usize)..((pruv_j + pruv_n) as usize)) }}) }}",
                            head
                        ));
                    }
                    return Ok(format!(
                        "{}if pruv_i < 0 || pruv_j < 0 || pruv_n < 0 || pruv_i > (pruv_ea.len() as i64) - pruv_n || pruv_j > (pruv_eb.len() as i64) - pruv_n {{ pruv_oob(pruv_i, pruv_ea.len()) }} pruv_ea[(pruv_i as usize)..((pruv_i + pruv_n) as usize)] == pruv_eb[(pruv_j as usize)..((pruv_j + pruv_n) as usize)] }}",
                        head
                    ));
                }
                if crate::check::array_grow_builtin(n) {
                    let Expr::InoutArg(dest) = arg(a, 0)? else {
                        return Err("missing inout place".into());
                    };
                    if n == "arr_append" {
                        let place = self.e(&dest.expr)?;
                        let fixed_src = crate::check::expr_ty(arg(a, 1)?)
                            .as_deref()
                            .is_some_and(|t| crate::gtype::GType::from_key(t).is_fixed());
                        let src = if fixed_src {
                            // a fixed `[T; N]` source is borrowed in place, not copied
                            format!("let pruv_src = &{}; ", self.e(arg(a, 1)?)?)
                        } else {
                            self.byte_bind("pruv_src", arg(a, 1)?)?
                        };
                        let start = self.e(arg(a, 2)?)?;
                        let cnt = self.e(arg(a, 3)?)?;
                        let mut head =
                            format!("{{ {src}let pruv_s: i64 = {start}; let pruv_n: i64 = {cnt}; ");
                        if !self.verified {
                            head.push_str(&format!(concat!(
                                "if pruv_s < 0 || pruv_n < 0 || pruv_s > (pruv_src.len() as i64) - pruv_n ",
                                "{{ pruv_oob(pruv_s, pruv_src.len()) }} ",
                                "if pruv_n > (1i64 << 40) - ({}.len() as i64) {{ pruv_ovf(\"arr_append length exceeds 2^40\") }} "
                            ), place));
                        }
                        let span = "(pruv_s as usize)..((pruv_s + pruv_n) as usize)";
                        let tail = if self.verified {
                            format!("unsafe {{ pruv_src.get_unchecked({span}) }}")
                        } else {
                            format!("&pruv_src[{span}]")
                        };
                        let src_ty = crate::check::expr_ty(arg(a, 1)?);
                        // SD-LANG-16 (R-6g4-6a, gap 61): a fixed `[T; N]` source copies like the `[T]` buffer of T
                        let src_ty = src_ty.clone().map(|t| {
                            let g = crate::gtype::GType::from_key(&t);
                            g.fixed_shape()
                                .and_then(|(el, _)| crate::gtype::GType::array_of(el))
                                .map_or(t, |b| b.to_key())
                        });
                        if dest.ty.as_deref() == src_ty.as_deref()
                            || src_ty.as_deref() == Some("str")
                        {
                            // LB6 SB
                            return Ok(format!("{head}{place}.extend_from_slice({tail}) }}"));
                        }
                        return Ok(format!(
                            "{head}{place}.extend(({tail}).iter().map(|&x| x as i64)) }}"
                        ));
                    }
                    let place = &self.e(&dest.expr)?; // LB6 IF (R-6g5-2): a field place grows in place
                    let value = if a.len() == 2 {
                        self.e(arg(a, 1)?)?
                    } else {
                        String::new()
                    };
                    if n == "arr_truncate" {
                        // SD-LANG-37 (R-6g4-7): hand `Vec::truncate` through the place; unverified code stops on n < 0
                        // with the same message as `vec_truncate` (no G6 prelude needed in an array-only program)
                        if self.verified {
                            return Ok(format!("{place}.truncate(({value}) as usize)"));
                        }
                        return Ok(format!(
                            r#"{{ let pruv_n: i64 = {value}; if pruv_n < 0 {{ panic!("pruv: foreign requires violated: arr_truncate: n >= 0") }} {place}.truncate(pruv_n as usize) }}"#
                        ));
                    }
                    if n == "arr_reserve" {
                        let check = if self.verified {
                            ""
                        } else {
                            "if pruv_n < 0 || pruv_n > (1i64 << 40) { pruv_ovf(\"arr_reserve length outside 0..2^40\") } "
                        };
                        self.reserved.insert(place.clone());
                        return Ok(format!("{{ let pruv_n: i64 = {value}; {check}{place}.reserve_exact((pruv_n) as usize) }}"));
                    }
                    let declared = dest
                        .ty
                        .as_deref()
                        .and_then(array_elem_name)
                        .unwrap_or("i64");
                    let vty = if declared == "bool" { "bool" } else { "i64" };
                    let layout = if declared == "i64" {
                        self.layout(arg(a, 0)?)
                    } else {
                        declared
                    };
                    let elem = if layout == "i64" || vty == "bool" {
                        "pruv_v".into()
                    } else {
                        format!("pruv_v as {layout}")
                    };
                    if a.len() > 2 {
                        // LB6 SX (R-6g5-5): k values in one step, from a stack array as hand Rust does
                        if self.verified {
                            // WASMOUT: compared in u64, so the stop is 2^40 on a 32-bit usize target (wasm32) too
                            // R-6g4-2a: the 2^40 length stop stays in verified code (hand capacity overflow stop);
                            // values that may call are evaluated first (arguments before the call, as unverified
                            // code and LLVM); call-free values stay inline as in hand Rust `extend_from_slice(&[..])`
                            let srcs = a[1..]
                                .iter()
                                .map(|v| self.e(v))
                                .collect::<Result<Vec<_>, _>>()?;
                            let k = a.len() - 1;
                            let mut head = String::new();
                            let vals: Vec<String> = if srcs.iter().all(|s| !s.contains('(')) {
                                srcs.iter()
                                    .map(|s| {
                                        if elem == "pruv_v" {
                                            s.clone()
                                        } else {
                                            format!("({s}) as {layout}")
                                        }
                                    })
                                    .collect()
                            } else {
                                for (i, s) in srcs.iter().enumerate() {
                                    head.push_str(&format!("let pruv_v{i}: {vty} = {s}; "));
                                }
                                (0..k)
                                    .map(|i| elem.replace("pruv_v", &format!("pruv_v{i}")))
                                    .collect()
                            };
                            return Ok(format!("{{ {head}if ({place}.len() as u64) > (1u64 << 40) - {k} {{ panic!(\"pruv: arithmetic error: arr_push length exceeds 2^40\") }} {place}.extend_from_slice(&[{}]) }}", vals.join(", ")));
                        }
                        let mut head = String::new();
                        for (i, v) in a[1..].iter().enumerate() {
                            head.push_str(&format!("let pruv_v{i}: {vty} = {}; ", self.e(v)?));
                        }
                        let k = a.len() - 1;
                        let mut check = format!("if ({place}.len() as u64) > (1u64 << 40) - {k} {{ pruv_ovf(\"arr_push length exceeds 2^40\") }} ");
                        for i in 0..k {
                            check.push_str(&buffer_elem_check(declared, &format!("pruv_v{i}")));
                        }
                        let vals: Vec<String> = (0..k)
                            .map(|i| elem.replace("pruv_v", &format!("pruv_v{i}")))
                            .collect();
                        return Ok(format!(
                            "{{ {head}{check}{place}.extend_from_slice(&[{}]) }}",
                            vals.join(", ")
                        ));
                    }
                    // WASMOUT: compared in u64, so the stop is 2^40 on a 32-bit usize target (wasm32) too
                    // R-6g4-2a: the 2^40 length stop is emitted in verified code too (hand capacity overflow stop)
                    // (the verified prelude has no pruv_ovf, so the stop is the same panic text inline)
                    let mut check = format!("if ({place}.len() as u64) >= (1u64 << 40) {{ panic!(\"pruv: arithmetic error: arr_push length exceeds 2^40\") }} ");
                    if !self.verified {
                        check.push_str(&buffer_elem_check(declared, "pruv_v"));
                    }
                    return Ok(format!(
                        "{{ let pruv_v: {vty} = {value}; {check}{place}.push({elem}) }}"
                    ));
                }
                if let Some(method) = n.strip_prefix("pruv_unicode_") {
                    let c = self.e(&a[0])?;
                    if crate::unicode::ranges(method).is_some() {
                        self.unicode_tables.insert(method.to_string());
                        return Ok(format!("{n}({c})"));
                    }
                    return Ok(format!("({c}).{method}()"));
                }
                if n == "sha256" {
                    let bytes = self.arr_ref(arg(a, 0)?)?;
                    return Ok(self.cost_buffer(format!(
                        "<::sha2::Sha256 as ::sha2::Digest>::digest({bytes}).to_vec()"
                    )));
                }
                if n == "pruv_chars_count" {
                    let text = self.borrowed_value(arg(a, 0)?)?;
                    if x.ty.as_deref() == Some("usize") {
                        return Ok(format!("({text}).chars().count()"));
                    }
                    return Ok(format!("(({text}).chars().count() as i64)"));
                }
                if width_call(n) && wide.is_some() {
                    // Inside a widened tree (see wide_size) both arguments compute at the wide width.
                    let (lhs, rhs) = (operand(self, &a[0])?, operand(self, &a[1])?);
                    return Ok(match n {
                        "pruv_int_max" => format!("::core::cmp::max({lhs}, {rhs})"),
                        "pruv_int_min" => format!("::core::cmp::min({lhs}, {rhs})"),
                        _ if self.verified => format!("({lhs}).div_ceil({rhs})"),
                        _ => format!("{{ let (pruv_a, pruv_b): ({0}, {0}) = ({lhs}, {rhs}); if pruv_b == 0 {{ pruv_ovf(\"division outside domain\") }} pruv_a.div_ceil(pruv_b) }}", wide.unwrap()),
                    });
                }
                if n == "pruv_int_max" {
                    return Ok(format!(
                        "::core::cmp::max({}, {})",
                        self.e(&a[0])?,
                        self.e(&a[1])?
                    ));
                }
                if n == "pruv_int_min" {
                    return Ok(format!(
                        "::core::cmp::min({}, {})",
                        self.e(&a[0])?,
                        self.e(&a[1])?
                    ));
                }
                if n == "pruv_div_ceil" {
                    let ty = x.ty.as_deref().ok_or("missing div_ceil type")?;
                    let (lhs, rhs) = (self.e(&a[0])?, self.e(&a[1])?);
                    return Ok(if self.verified {
                        format!("({lhs}).div_ceil({rhs})")
                    } else {
                        format!("{{ let (pruv_a, pruv_b): ({ty}, {ty}) = ({lhs}, {rhs}); if pruv_b == 0 {{ pruv_ovf(\"division outside domain\") }} pruv_a.div_ceil(pruv_b) }}")
                    });
                }
                if matches!(n, "pruv_slice_sum" | "pruv_slice_count") {
                    let place = self.e(&a[0])?;
                    if n == "pruv_slice_count" {
                        return Ok(format!("({place}).iter().count()"));
                    }
                    if !self.verified {
                        return Ok(format!(
                            "({place}).iter().fold(0i64, |acc, &item| pruv_add(acc, item as i64))"
                        ));
                    }
                    if self.layout(&a[0]) != "i64" {
                        return Ok(format!(
                            "({place}).iter().map(|&item| item as i64).sum::<i64>()"
                        ));
                    }
                    return Ok(format!("({place}).iter().sum::<i64>()"));
                }
                if matches!(n, "pruv_find" | "pruv_starts_with" | "pruv_ends_with") {
                    let op = n.trim_start_matches("pruv_");
                    let text = self.borrowed_value(&a[0])?;
                    let pattern = self.borrowed_value(&a[1])?;
                    return Ok(format!("({text}).{op}(&({pattern})[..])"));
                }
                if matches!(n, "pruv_matches_count" | "pruv_rfind_char") {
                    let text = self.borrowed_value(&a[0])?;
                    let pattern = self.e(&a[1])?;
                    return Ok(if n == "pruv_matches_count" {
                        format!("({text}).matches({pattern}).count()")
                    } else {
                        format!("({text}).rfind({pattern})")
                    });
                }
                if n == "pruv_utf16_count" {
                    return Ok(format!(
                        "({}).encode_utf16().count()",
                        self.borrowed_value(&a[0])?
                    ));
                }
                if n == "pruv_lines_count" {
                    return Ok(format!(
                        "({}).lines().count()",
                        self.borrowed_value(arg(a, 0)?)?
                    ));
                }
                if n == "pruv_slice_fill" {
                    let Expr::InoutArg(dst) = arg(a, 0)? else {
                        return Err("expected fill destination".into());
                    };
                    let place = self.e(&dst.expr)?;
                    let value = self.e(arg(a, 1)?)?;
                    let elem = dst.ty.as_deref().and_then(array_elem_name).unwrap_or("f64");
                    let layout = if elem == "i64" {
                        self.layout(&dst.expr)
                    } else {
                        elem
                    };
                    if matches!(layout, "i64" | "f64" | "bool") {
                        return Ok(format!("{place}.fill({value})"));
                    }
                    if self.verified {
                        return Ok(format!("{place}.fill(({value}) as {layout})"));
                    }
                    let guard = buffer_elem_check(elem, "pruv_v");
                    return Ok(format!(
                        "{{ let pruv_v: i64 = {value}; {guard}{place}.fill(pruv_v as {layout}) }}"
                    ));
                }
                if n == "arr_sort" {
                    // P19 (R-6z2-3): std sort_unstable in place
                    let Expr::InoutArg(dst) = arg(a, 0)? else {
                        return Err("codegen: expected an inout sort destination".into());
                    };
                    let name = self.e(&dst.expr)?;
                    return Ok(format!("{name}.sort_unstable()"));
                }
                if n == "pruv_copy_slices" {
                    let Expr::InoutArg(dst) = &a[0] else {
                        return Err("expected copy destination".into());
                    };
                    let target = self.e(&dst.expr)?;
                    let src = self.e(&a[3])?;
                    let (lo, hi) = (self.e(&a[1])?, self.e(&a[2])?);
                    let (start, end) = (self.e(&a[4])?, self.e(&a[5])?);
                    return Ok(format!(
                        "({target})[{lo}..{hi}].copy_from_slice(&({src})[{start}..{end}])"
                    ));
                }
                if matches!(n, "copy_range" | "copy_within") {
                    // L-copy-range: dst[i..i+n].copy_from_slice(&src[j..j+n]); i, src, j, n bound once in source order
                    let Expr::InoutArg(dst) = arg(a, 0)? else {
                        return Err("codegen: expected an inout copy destination".into());
                    };
                    let name = self.e(&dst.expr)?;
                    let i0 = self.e(arg(a, 1)?)?;
                    if n == "copy_range" && crate::check::same_place(&dst.expr, arg(a, 2)?) {
                        let j0 = self.e(arg(a, 3)?)?;
                        let n0 = self.e(arg(a, 4)?)?;
                        let checks = if self.verified {
                            String::new()
                        } else {
                            format!("if pruv_i < 0 || pruv_n < 0 || pruv_i > ({name}.len() as i64) - pruv_n {{ pruv_oob(pruv_i, {name}.len()) }} if pruv_j < 0 || pruv_j > ({name}.len() as i64) - pruv_n {{ pruv_oob(pruv_j, {name}.len()) }} ")
                        };
                        return Ok(format!(
                            "{{ let pruv_i: i64 = {i0}; let pruv_j: i64 = {j0}; let pruv_n: i64 = {n0}; {checks}{name}.copy_within((pruv_j as usize)..((pruv_j + pruv_n) as usize), pruv_i as usize); }}"
                        ));
                    }
                    if n == "copy_within" {
                        let j0 = self.e(arg(a, 2)?)?;
                        let n0 = self.e(arg(a, 3)?)?;
                        let head = format!(
                            "{{ let pruv_i: i64 = {}; let pruv_j: i64 = {}; let pruv_n: i64 = {}; ",
                            i0, j0, n0
                        );
                        if self.verified {
                            return Ok(format!(
                                "{}unsafe {{ let pa = {}.as_mut_ptr(); ::core::ptr::copy(pa.add((pruv_j) as usize), pa.add((pruv_i) as usize), (pruv_n) as usize) }}; }}",
                                head, name
                            ));
                        }
                        return Ok(format!(
                            "{}if pruv_i < 0 || pruv_n < 0 || pruv_i > ({}.len() as i64) - pruv_n {{ pruv_oob(pruv_i, {}.len()) }} if pruv_j < 0 || pruv_j > ({}.len() as i64) - pruv_n {{ pruv_oob(pruv_j, {}.len()) }} {}.copy_within((pruv_j) as usize..((pruv_j) + (pruv_n)) as usize, (pruv_i) as usize); }}",
                            head, name, name, name, name, name
                        ));
                    }
                    let s0 = self.byte_bind("pruv_cs", arg(a, 2)?)?;
                    let j0 = self.e(arg(a, 3)?)?;
                    let n0 = self.e(arg(a, 4)?)?;
                    let head = format!(
                        "{{ let pruv_i: i64 = {}; {}let pruv_j: i64 = {}; let pruv_n: i64 = {}; ",
                        i0, s0, j0, n0
                    );
                    if self.verified {
                        return Ok(format!(
                            "{}unsafe {{ {}.get_unchecked_mut((pruv_i as usize)..((pruv_i + pruv_n) as usize)) }}.copy_from_slice(unsafe {{ pruv_cs.get_unchecked((pruv_j as usize)..((pruv_j + pruv_n) as usize)) }}); }}",
                            head, name
                        ));
                    }
                    // P13i2a.audit-1: a bad destination range reports (i, len(dst)), a bad source range (j, len(src))
                    return Ok(format!(
                        "{}if pruv_i < 0 || pruv_n < 0 || pruv_i > ({}.len() as i64) - pruv_n {{ pruv_oob(pruv_i, {}.len()) }} if pruv_j < 0 || pruv_j > (pruv_cs.len() as i64) - pruv_n {{ pruv_oob(pruv_j, pruv_cs.len()) }} {}[(pruv_i as usize)..((pruv_i + pruv_n) as usize)].copy_from_slice(&pruv_cs[(pruv_j as usize)..((pruv_j + pruv_n) as usize)]); }}",
                        head, name, name, name
                    ));
                }
                if matches!(n, "load_be" | "load_le") {
                    let order = &n[n.len() - 2..];
                    let nb = crate::check::word_width(arg(a, 2)?).unwrap_or(0);
                    let chk = if self.verified {
                        String::new()
                    } else {
                        format!("if pruv_i < 0 || (pruv_i as u64) + {} > (pruv_a.len() as u64) {{ pruv_oob(pruv_i, pruv_a.len()) }} ", nb)
                    };
                    let rng = format!("(pruv_i as usize)..((pruv_i as usize) + {})", nb);
                    let sl = if self.verified {
                        format!("unsafe {{ pruv_a.get_unchecked({}) }}", rng)
                    } else {
                        format!("&pruv_a[{}]", rng)
                    };
                    let tail = if order == "le" && matches!(nb, 1 | 2 | 4 | 8) {
                        let ty = if nb == 8 && x.ty.as_deref() != Some("u64") {
                            "i64".into()
                        } else {
                            format!("u{}", 8 * nb)
                        };
                        let word = format!("{ty}::from_le_bytes(<[u8; {nb}] as ::std::convert::TryFrom<&[u8]>>::try_from({sl}).unwrap())");
                        if x.ty.as_deref() == Some("i64") && nb < 8 {
                            format!("{word} as i64")
                        } else {
                            word
                        }
                    } else if nb == 8 {
                        format!("i64::from_{}_bytes(<[u8; 8] as ::std::convert::TryFrom<&[u8]>>::try_from({}).unwrap())", order, sl)
                    } else {
                        let byte_range = if order == "le" {
                            format!("..{}", nb)
                        } else {
                            format!("{}..", 8 - nb)
                        };
                        format!(
                            "let mut pruv_w = [0u8; 8]; pruv_w[{}].copy_from_slice({}); u64::from_{}_bytes(pruv_w) as i64",
                            byte_range, sl, order
                        )
                    };
                    let buf = arg(a, 0)?;
                    let a0 = if let Expr::Var(v) = buf {
                        if expr_ty(buf).as_deref().and_then(fixed_key).is_some() {
                            format!("&{}[..]", v.name)
                        } else {
                            self.arr_ref(buf)?
                        }
                    } else {
                        self.arr_ref(buf)?
                    };
                    let a1 = self.e(arg(a, 1)?)?;
                    return Ok(format!(
                        "{{ let pruv_a: &[u8] = {}; let pruv_i: i64 = {}; {}{} }}",
                        a0, a1, chk, tail
                    ));
                }
                if matches!(n, "store_be" | "store_le") {
                    let order = &n[n.len() - 2..];
                    let nb = crate::check::word_width(arg(a, 3)?).unwrap_or(0);
                    let name = match arg(a, 0)? {
                        Expr::InoutArg(ia) => match ia.expr.as_ref() {
                            Expr::Var(v) => v.name.clone(),
                            place => self.e(place)?,
                        },
                        other => {
                            return Err(format!(
                                "codegen: inout operand is not a variable: {:?}",
                                other
                            ))
                        }
                    };
                    let chk = if self.verified {
                        String::new()
                    } else {
                        format!(
                            "if pruv_i < 0 || (pruv_i as u64) + {} > ({}.len() as u64) {{ pruv_oob(pruv_i, {}.len()) }} ",
                            nb, name, name
                        )
                    };
                    let rng = format!("(pruv_i as usize)..((pruv_i as usize) + {})", nb);
                    let dst = if self.verified {
                        format!("unsafe {{ {}.get_unchecked_mut({}) }}", name, rng)
                    } else {
                        format!("{}[{}]", name, rng)
                    };
                    let a1 = self.e(arg(a, 1)?)?;
                    let a2 = self.e(arg(a, 2)?)?;
                    if order == "le" && matches!(nb, 1 | 2 | 4 | 8) {
                        return Ok(format!("{{ let pruv_i: i64 = {a1}; let pruv_w: i64 = {a2}; {chk}{dst}.copy_from_slice(&(pruv_w as u{}).to_le_bytes()); }}", nb * 8));
                    }
                    let byte_range = if order == "le" {
                        format!("..{}", nb)
                    } else {
                        format!("{}..", 8 - nb)
                    };
                    return Ok(format!(
                        "{{ let pruv_i: i64 = {}; let pruv_w: i64 = {}; {}{}.copy_from_slice(&(pruv_w as u64).to_{}_bytes()[{}]); }}",
                        a1, a2, chk, dst, order, byte_range
                    ));
                }
                if n == "print" {
                    self.printed = true;
                    let input = arg(a, 0)?;
                    let mut value = self.e(input)?;
                    // P3: u64/usize values above i64::MAX print as themselves, so only widths inside i64 are widened
                    if expr_ty(input)
                        .as_deref()
                        .and_then(crate::intwidth::of)
                        .is_some_and(|w| w.name != "i64" && w.fits_in(&crate::intwidth::I64))
                    {
                        value = format!("({value} as {})", crate::intwidth::I64.name);
                    }
                    return Ok(format!("println!(\"{{}}\", {value})"));
                }
                if n == "div_euclid" || n == "rem_euclid" {
                    // R-6p-5c (SD-LANG-1): Rust's own Euclidean operations; --no-verify checks the domain
                    let a0 = self.e(arg(a, 0)?)?;
                    let a1 = self.e(arg(a, 1)?)?;
                    if self.verified {
                        return Ok(format!("i64::{}({}, {})", n, a0, a1));
                    }
                    return Ok(format!(
                        "match i64::checked_{}({}, {}) {{ Some(pruv_v) => pruv_v, None => pruv_ovf(\"{} outside domain: need divisor != 0 and not i64::MIN / -1\") }}",
                        n, a0, a1, n
                    ));
                }
                if n == "trailing_zeros" {
                    let input = arg(a, 0)?;
                    let ty = crate::check::expr_ty(input)
                        .as_deref()
                        .ok_or_else(|| "missing trailing_zeros argument type".to_string())?;
                    // usize and isize count 64 bits (R-6p-20b) on every target, without a 32-bit temporary.
                    let (value, ty) = match ty {
                        "usize" => (self.cast_operand(input)?, "u64"),
                        "isize" => (self.cast_operand(input)?, "i64"),
                        _ => (self.e(input)?, ty),
                    };
                    return Ok(format!("(({value} as {ty}).trailing_zeros() as i64)"));
                }
                if n == "is_char_boundary" {
                    // G2 B2
                    // SD-LANG-16 (R-6g8-2d): a `String` argument is read as its `&str`
                    let s0 = if crate::check::expr_ty(arg(a, 0)?).as_deref() == Some("string") {
                        format!("({}).as_str()", self.e(arg(a, 0)?)?)
                    } else {
                        self.arr_ref(arg(a, 0)?)?
                    };
                    let i0 = self.e(arg(a, 1)?)?;
                    if expr_ty(&a[1]).as_deref() == Some("usize") {
                        return Ok(format!("({s0}).is_char_boundary({i0})"));
                    }
                    return Ok(format!("pruv_str_boundary({}, {})", s0, i0));
                }
                if n == "floor_char_boundary" {
                    // SD-LANG-20 (R-6b-5b): hand Rust `str::floor_char_boundary`; --no-verify checks 0 <= i
                    let s0 = if crate::check::expr_ty(arg(a, 0)?).as_deref() == Some("string") {
                        format!("({}).as_str()", self.e(arg(a, 0)?)?)
                    } else {
                        self.arr_ref(arg(a, 0)?)?
                    };
                    let i0 = self.e(arg(a, 1)?)?;
                    let chk = if self.verified {
                        ""
                    } else {
                        "if pruv_fi < 0 { pruv_oob(pruv_fi, pruv_fs.len()) } "
                    };
                    return Ok(format!(
                        // match scrutinee: a temporary String argument lives to the end of the match (no E0716)
                        "(match ({}, ({}) as i64) {{ (pruv_fs, pruv_fi) => {{ let pruv_fs: &str = pruv_fs; {}pruv_fs.floor_char_boundary(pruv_fi as usize) as i64 }} }})",
                        s0, i0, chk
                    ));
                }
                if let (Some(op), Some(helper)) = (bit_rust(n), shift_safe(n)) {
                    // P2 batch 2: --no-verify checks the count in a helper; verified relies on shift_range
                    let a0 = self.e(arg(a, 0)?)?;
                    let a1 = self.e(arg(a, 1)?)?;
                    if !self.verified {
                        self.need_shift.insert(n.to_string());
                        return Ok(format!("{}({}, {})", helper, a0, a1));
                    }
                    return Ok(format!(
                        "(((({}) as u64) {} (({}) as u32)) as i64)",
                        a0, op, a1
                    ));
                }
                if is_wrap_rust(n) {
                    // P2 batch 3: wraps by definition, same text with and without --no-verify
                    let a0 = self.e(arg(a, 0)?)?;
                    let a1 = self.e(arg(a, 1)?)?;
                    return Ok(format!("({}).{}({})", a0, n, a1));
                }
                if let Some(op) = bit_rust(n) {
                    // P2: no overflow possible, same text with and without --no-verify
                    let a0 = self.e(arg(a, 0)?)?;
                    let a1 = self.e(arg(a, 1)?)?;
                    return Ok(format!("({} {} {})", a0, op, a1));
                }
                if n == "str_from_utf8_view" {
                    return Ok(format!(
                        "::core::str::from_utf8({}).ok()",
                        self.arr_ref(arg(a, 0)?)?
                    ));
                }
                if n == "utf8_valid" {
                    return Ok(format!(
                        "::core::str::from_utf8({}).is_ok()",
                        self.arr_ref(arg(a, 0)?)?
                    ));
                }
                if n == "str_from_utf8" {
                    let checked = self.verified
                        || matches!(e, Expr::Call(c) if c as *const Call as usize == self.utf8_ok);
                    // LG33 (G-DB54-2): the owned local at its last use (last_copy) becomes the String's buffer
                    if !self.cost {
                        if let a0 @ Expr::Var(v) = arg(a, 0)? {
                            if self.moving.contains(&v.name) {
                                let t0 = self.e(a0)?;
                                if checked {
                                    return Ok(format!("{{ let pruv_v: ::std::vec::Vec<u8> = {}; unsafe {{ ::std::string::String::from_utf8_unchecked(pruv_v) }} }}", t0));
                                }
                                return Ok(format!(concat!(
                                    "{{ let pruv_v: ::std::vec::Vec<u8> = {}; match ::std::string::String::from_utf8(pruv_v) {{ ",
                                    "Ok(pruv_s) => pruv_s, ",
                                    "Err(pruv_e) => panic!(\"pruv: invalid UTF-8 (len {{}})\", pruv_e.as_bytes().len()), }} }}"
                                ), t0));
                            }
                        }
                    }
                    let b = self.arr_ref(arg(a, 0)?)?;
                    if checked {
                        return Ok(format!("{{ let pruv_b: &[u8] = {}; unsafe {{ ::std::string::String::from_utf8_unchecked(pruv_b.to_vec()) }} }}", b));
                    }
                    return Ok(format!(
                        concat!(
                        "{{ let pruv_b: &[u8] = {}; match ::core::str::from_utf8(pruv_b) {{ ",
                        "Ok(pruv_s) => ::std::string::String::from(pruv_s), ",
                        "Err(_) => panic!(\"pruv: invalid UTF-8 (len {{}})\", pruv_b.len()), }} }}"
                    ),
                        b
                    ));
                }
                if n == "str_into_bytes" {
                    return Ok(format!("({}).into_bytes()", self.e(arg(a, 0)?)?));
                }
                if n == "str_bytes" {
                    return Ok(format!("({}).as_bytes()", self.borrowed_value(arg(a, 0)?)?));
                }
                if n == "subview" {
                    let source = arg(a, 0)?;
                    let b = self.arr_ref(source)?;
                    let lo = self.idx_i64(arg(a, 1)?)?;
                    let hi = self.idx_i64(arg(a, 2)?)?;
                    if x.ty.as_deref() == Some("str") {
                        let string_source = matches!(
                            expr_ty(source).as_deref(),
                            Some("str" | "string" | "boxed_str")
                        );
                        if self.verified && !string_source {
                            return Ok(format!("unsafe {{ ::core::str::from_utf8_unchecked(({}).get_unchecked((({}) as usize)..(({}) as usize))) }}", b, lo, hi));
                        }
                        if !self.verified {
                            let checks = if string_source {
                                concat!(
                                    "pruv_slice_oob(pruv_lo, pruv_hi, pruv_a.len()) } ",
                                    "if !(pruv_a.is_char_boundary(pruv_lo as usize) && pruv_a.is_char_boundary(pruv_hi as usize)) ",
                                    "{ pruv_slice_cut(pruv_lo, pruv_hi, pruv_a.len()) } ",
                                    "&pruv_a[(pruv_lo as usize)..(pruv_hi as usize)]"
                                )
                            } else {
                                concat!(
                                    "pruv_oob(pruv_lo, pruv_a.len()) } ",
                                    "let pruv_span: &[u8] = &pruv_a[(pruv_lo as usize)..(pruv_hi as usize)]; ",
                                    "match ::core::str::from_utf8(pruv_span) { Ok(pruv_t) => pruv_t, ",
                                    "Err(_) => panic!(\"pruv: invalid UTF-8 (len {})\", pruv_span.len()), }"
                                )
                            };
                            return Ok(format!(concat!(
                                "match ({}, {}, {}) {{ (pruv_a, pruv_lo, pruv_hi) => {{ ",
                                "if !(pruv_lo >= 0 && pruv_lo <= pruv_hi && (pruv_hi as u64) <= (pruv_a.len() as u64)) ",
                                "{{ {} }} }}"
                            ), b, lo, hi, checks));
                        }
                    }
                    if !self.verified {
                        return Ok(format!(concat!(
                            "match ({}, {}, {}) {{ (pruv_a, pruv_lo, pruv_hi) => {{ ",
                            "if !(pruv_lo >= 0 && pruv_lo <= pruv_hi && (pruv_hi as u64) <= (pruv_a.len() as u64)) ",
                            "{{ pruv_oob(pruv_lo, pruv_a.len()) }} ",
                            "&pruv_a[(pruv_lo as usize)..(pruv_hi as usize)] }} }}"
                        ), b, lo, hi));
                    }
                    return Ok(format!(
                        "unsafe {{ ({}).get_unchecked((({}) as usize)..(({}) as usize)) }}",
                        b, lo, hi
                    ));
                }
                if n == "substr" {
                    // G2 B2: argument evaluation order s -> lo -> hi
                    let s0 = self.arr_ref(arg(a, 0)?)?;
                    let lo = self.e(arg(a, 1)?)?;
                    let hi = self.e(arg(a, 2)?)?;
                    if !self.verified {
                        return Ok(format!("pruv_substr({}, {}, {})", s0, lo, hi));
                    }
                    return Ok(format!(
                        "{{ let pruv_s: &str = {}; let pruv_lo: i64 = {}; let pruv_hi: i64 = {}; ::std::string::String::from(unsafe {{ pruv_s.get_unchecked((pruv_lo as usize)..(pruv_hi as usize)) }}) }}",
                        s0, lo, hi
                    ));
                }
                if self.g6 && is_catalog(n) && !self.fmap.contains_key(n) {
                    return self.catalog_call(x); // G6: executable catalog operation
                }
                if n == "vec_pop" && !self.fmap.contains_key(n) && self.view_list_arg(x).is_some() {
                    return self.catalog_call(x); // L3-VP: pop a view list
                }
                if matches!(n, "pruv_vec_join" | "vec_join") && !self.fmap.contains_key(n) {
                    if let Some(list) = self.view_list_arg(x).or_else(|| match x.args.first() {
                        Some(Expr::Var(v)) if v.ty.as_deref() == Some("vec<string>") => {
                            Some(v.name.clone())
                        }
                        _ => None,
                    }) {
                        // LG6-VJ (R-6g9-16): hand `parts.join(sep)` (a String for str views, a Vec<u8> for [u8]);
                        // the verifier proves the total length <= 2^40. LG8-A4: unverified code sums a saturating u64
                        // total before joining, as LLVM does, so an oversized join stops before it allocates
                        let sep = self.arr_ref(&a[1])?;
                        if self.verified {
                            return Ok(format!("{list}.join(&({sep})[..])"));
                        }
                        return Ok(format!(
                            r#"{{ let pruv_l = &{list}; let pruv_s = &({sep})[..]; let mut pruv_t: u64 = (pruv_s.len() as u64).saturating_mul(pruv_l.len().saturating_sub(1) as u64); for pruv_p in pruv_l.iter() {{ pruv_t = pruv_t.saturating_add(pruv_p.len() as u64); }} if pruv_t > (1u64 << 40) {{ pruv_g6_req("vec_join", "total length <= 2^40"); }} pruv_l.join(pruv_s) }}"#
                        ));
                    }
                }
                if matches!(n, "swap" | "replace")
                    && !self.fmap.contains_key(n)
                    && matches!(a.first(), Some(Expr::InoutArg(_)))
                {
                    return self.mem_call(n, a); // R-6g9-12: std::mem::swap / std::mem::replace
                }
                if let Some(adapter) = self.prog.closures.values.get(n) {
                    let prefix = if adapter.trusted { "&mut " } else { "" };
                    let mut args = Vec::new();
                    let mut params = Vec::new();
                    for (i, p) in adapter.params.iter().enumerate() {
                        let arg = format!("pruv_arg_{i}");
                        params.push(format!("{arg}: {}", self.closure_arg_type(p)));
                        args.push(arg);
                    }
                    for p in &adapter.captures {
                        let e = Expr::Var(Var {
                            line: x.line,
                            col: x.col,
                            name: p.name.clone(),
                            ty: Some(p.ty.clone()),
                        });
                        args.push(if p.mode_pos.is_some() {
                            self.mut_ref(&p.name)
                        } else if p.take {
                            p.name.clone()
                        } else if key_is_collection_owner(&p.ty) {
                            self.cref(&e)?
                        } else if self.is_ext(Some(&p.ty)) {
                            self.view(&e)?
                        } else if is_array_name(&p.ty) || p.ty == "str" {
                            self.arr_ref(&e)?
                        } else {
                            self.e(&e)?
                        });
                    }
                    return Ok(format!(
                        "{prefix}|{}| {}({})",
                        params.join(", "),
                        adapter.target,
                        args.join(", ")
                    ));
                }
                let callee: Option<&'a Function> = if self.g6 {
                    self.fmap.get(n).copied()
                } else {
                    None
                };
                if let Some(cf) = callee {
                    if cf.trusted() {
                        if let Some(fg) = self.fg.as_mut() {
                            fg.called.insert(n.to_string());
                        }
                        self.trusted_helper(cf)?; // emitted on first use; the helper checks the selected requires itself
                    }
                }
                let mut args: Vec<String> = self.user_call_args(n, a, callee)?;
                if let Some(p) = self.prog.closures.calls.get(n) {
                    return Ok(format!("{p}({})", args.join(", ")));
                }
                let mut captured = Vec::new();
                if self.cost && self.fmap.contains_key(n) {
                    for (i, arg) in args.iter().enumerate() {
                        captured.push(format!("let pruv_cost_arg_{} = {};", i, arg));
                    }
                    args = (0..args.len())
                        .map(|i| format!("pruv_cost_arg_{}", i))
                        .collect();
                    captured.push(self.cost_call(n, &args));
                }
                if self.small_call == x as *const Call as usize {
                    let extra: String = args.iter().map(|a| format!(", {}", a)).collect();
                    return Ok(format!(
                        "{}__pruv_small(&mut pruv_sb_{}{})",
                        n, self.small_buf, extra
                    ));
                }
                let mut name = n.to_string();
                if self.explicit {
                    name = self.callee(&name); // G4 A2
                } else if self.verified && self.body_named.contains(&name) {
                    name.push_str("__pruv_body"); // the caller proved the requires (T0: or passes the length guard)
                }
                let base = name.split("::<").next().unwrap_or("").to_string();
                if !base.contains("::")
                    && (self.vars.contains_key(&base) || self.bound.contains(&base))
                {
                    // HC-3: a parameter or local named like the callee shadows the fn item in Rust
                    name.insert_str(0, "self::");
                }
                let call = format!("{}({})", name, args.join(", "));
                Ok(if captured.is_empty() {
                    call
                } else {
                    format!("{{ {} {} }}", captured.join(" "), call)
                })
            }
            other => Err(format!(
                "codegen: contract-only expression in code: {:?}",
                other
            )),
        }
    }
}

pub(crate) fn tuple_contract_converter(s: &StructDecl) -> R<String> {
    let mut fields = Vec::new();
    for f in &s.fields {
        fields.push(try_conv(&f.ty, &format!("v.{}", f.name))?);
    }
    Ok(format!(
        "#[inline]\nfn pruv_to_c__{}(v: {}) -> {} {{ ({}) }}",
        s.name,
        rty(&s.name, false),
        try_cty(&s.name)?,
        fields.join(", ")
    ))
}

/// G6 A3 (foreign_shim.py build_shim): the A2 boundary helpers of a concrete G6 program, discovered by generating every
/// function with a Gen created for the same program and check mode (trust=True: the entry checks of the Rust source
/// backend are not emitted, the LLVM entries evaluate requires themselves): (helper name, text) in first-use order.
pub fn shim_helpers(
    prog: &Program,
    verified: bool,
    budget: u64,
    foreign_checks: &str,
    observers: &[(String, Vec<GType>, Vec<GType>)],
) -> R<Vec<(String, String)>> {
    let mut g = Gen::new(prog, verified, true, budget, foreign_checks);
    for f in &prog.functions {
        g.func(f)?;
    }
    if let Some(fg) = g.fg.as_mut() {
        for (op, low, src) in observers {
            fg.catalog_helper(op, low, src, false, false)?;
        }
    }
    match g.fg.as_ref() {
        Some(fg) => Ok(fg.items().to_vec()),
        None => Ok(Vec::new()),
    }
}

/// LG34 (G-LG32-3): the expression x reads exactly the field path `name.fields` (a FieldAccess chain on the local
/// `name`, or `move name.fields`); shared with the LLVM backend
pub fn same_field_path(x: &Expr, name: &str, fields: &[String]) -> bool {
    if let Expr::Move(m) = x {
        return m.name == name && m.fields == fields;
    }
    let mut path: Vec<&str> = Vec::new();
    let mut cur = x;
    while let Expr::FieldAccess(fa) = cur {
        path.push(fa.field.as_str());
        cur = &*fa.base;
    }
    match cur {
        Expr::Var(v) => {
            v.name == name
                && path.len() == fields.len()
                && path
                    .iter()
                    .rev()
                    .zip(fields.iter())
                    .all(|(a, b)| *a == b.as_str())
        }
        _ => false,
    }
}

/// Failure of `gen_rust_any`: a diagnostic (PruvError, the specialization limit) or Python's str(Exception).
#[derive(Debug, Clone)]
pub enum GenError {
    Diag(crate::diagnostic::PruvError),
    Msg(String),
}

/// Pruv -> Rust source for any checked program (Python `gen_rust`): a program that uses generics is specialized first
/// (shared plan, mono.rs) and generated from the concrete program; any other program is generated directly.
/// LG35 (G-DB56-3): the `str_from_utf8(x)` call that is the whole value of the first statement of the `if` st when st's
/// condition is an `&&` chain with a conjunct `utf8_valid(x)` and no `inout` argument. The condition has just checked
/// those same bytes and nothing ran in between that could change x, so a --no-verify build does not check them a second
/// time (as an address, 0 = none; Python `codegen.utf8_checked`).
pub(crate) fn utf8_checked(st: &If) -> usize {
    let v = match st.then.first() {
        Some(Stmt::Let(f)) => Some(&f.value),
        Some(Stmt::Assign(f)) if !f.deref => Some(&f.value),
        Some(Stmt::Return(f)) => f.value.as_ref(),
        _ => None,
    };
    let (c, x) = match v {
        Some(Expr::Call(c)) if c.name == "str_from_utf8" && c.args.len() == 1 => match &c.args[0] {
            Expr::Var(x) => (c, &x.name),
            _ => return 0,
        },
        _ => return 0,
    };
    fn inout(e: &Expr) -> bool {
        matches!(e, Expr::InoutArg(_)) || crate::refine::kids(e).into_iter().any(inout)
    }
    if inout(&st.cond) {
        return 0;
    }
    let mut todo = vec![&st.cond];
    while let Some(e) = todo.pop() {
        match e {
            Expr::Binary(b) if b.op == "&&" => {
                todo.push(&b.left);
                todo.push(&b.right);
            }
            Expr::Call(u)
                if u.name == "utf8_valid"
                    && u.args.len() == 1
                    && matches!(&u.args[0], Expr::Var(y) if &y.name == x) =>
            {
                return c as *const Call as usize
            }
            _ => {}
        }
    }
    0
}

pub fn gen_rust_any(
    prog: &Program,
    verified: bool,
    trust_callers: bool,
    budget: u64,
) -> Result<String, GenError> {
    gen_rust_ex(prog, verified, trust_callers, budget, "requires", &[]).map(|(text, _)| text)
}

/// `gen_rust_any` for a checked program of explicit visibility mode (`g4` = Some; None is `gen_rust_any`).
pub fn gen_rust_any_g4(
    prog: &Program,
    g4: Option<&crate::modules::G4>,
    verified: bool,
    trust_callers: bool,
    budget: u64,
) -> Result<String, GenError> {
    gen_rust_ex_g4(prog, g4, verified, trust_callers, budget, "requires", &[]).map(|(text, _)| text)
}

/// Python `gen_rust_ex`: (rust text, manifest text or None). The manifest (G6_SPEC 12.4) exists only for a program that
/// uses G6; externs: (name, path) as given with --rust-extern.
pub fn gen_rust_ex(
    prog: &Program,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    foreign_checks: &str,
    externs: &[(String, String)],
) -> Result<(String, Option<String>), GenError> {
    gen_rust_ex_g4(
        prog,
        None,
        verified,
        trust_callers,
        budget,
        foreign_checks,
        externs,
    )
}

/// `gen_rust_ex` for a program of explicit visibility mode (G4 A2): it always goes through the specialization plan, which
/// names every function and type by its Rust stem. `g4` = None is the legacy entry point.
pub fn gen_rust_ex_g4(
    prog: &Program,
    g4: Option<&crate::modules::G4>,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    foreign_checks: &str,
    externs: &[(String, String)],
) -> Result<(String, Option<String>), GenError> {
    gen_rust_ex_g4_with_entries(
        prog,
        g4,
        verified,
        trust_callers,
        budget,
        foreign_checks,
        externs,
        false,
    )
}

pub fn gen_rust_ex_g4_with_entries(
    prog: &Program,
    g4: Option<&crate::modules::G4>,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    foreign_checks: &str,
    externs: &[(String, String)],
    proven_entries: bool,
) -> Result<(String, Option<String>), GenError> {
    if !matches!(foreign_checks, "requires" | "all" | "off") {
        return Err(GenError::Msg(
            "foreign_checks must be requires, all or off".to_string(),
        ));
    }
    if crate::typeinfo::first_g3_use(prog).is_some() || g4.is_some() {
        // GAPFIX-12 R-6f-9b: mono drops `decreases` from specialised copies, so proof reads are marked first (OR-only;
        // already done when the caller ran check::opaque_inline)
        let marked;
        let prog = if verified {
            let mut p = prog.clone();
            crate::elem_touch::mark_proof_reads(&mut p);
            marked = p;
            &marked
        } else {
            prog
        };
        let plan = crate::mono::specialize_g4(prog, g4).map_err(|e| match e {
            crate::mono::MonoError::Limit(p) => GenError::Diag(p),
            crate::mono::MonoError::Internal(m) => GenError::Msg(m),
        })?;
        return gen_rust_concrete_with_entries(
            &plan.program,
            verified,
            trust_callers,
            budget,
            foreign_checks,
            externs,
            proven_entries,
        );
    }
    gen_rust_concrete_with_entries(
        prog,
        verified,
        trust_callers,
        budget,
        foreign_checks,
        externs,
        proven_entries,
    )
}

/// Pruv -> Rust source. Err is the str(e) at the place where Python raises an Exception. A generic program is
/// specialized first; a specialization limit is reported as "specialization_limit: <message>".
pub fn gen_rust(
    prog: &Program,
    verified: bool,
    trust_callers: bool,
    budget: u64,
) -> Result<String, String> {
    gen_rust_any(prog, verified, trust_callers, budget).map_err(|e| match e {
        GenError::Msg(m) => m,
        GenError::Diag(p) => format!("{}: {}", p.code, p.message),
    })
}

/// The generator proper, for a CONCRETE program (no type parameters; a plan.program of mono.rs, or a program without G3).
pub fn gen_rust_concrete(
    prog: &Program,
    verified: bool,
    trust_callers: bool,
    budget: u64,
) -> Result<String, String> {
    gen_rust_concrete_ex(prog, verified, trust_callers, budget, "requires", &[])
        .map(|(text, _)| text)
        .map_err(|e| match e {
            GenError::Msg(m) => m,
            GenError::Diag(p) => format!("{}: {}", p.code, p.message),
        })
}

/// `gen_rust_concrete` with the G6 boundary check mode and the --rust-extern specs; also returns the manifest text
/// (only for a program that uses G6).
pub fn gen_rust_concrete_ex(
    prog: &Program,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    foreign_checks: &str,
    externs: &[(String, String)],
) -> Result<(String, Option<String>), GenError> {
    gen_rust_concrete_with_entries(
        prog,
        verified,
        trust_callers,
        budget,
        foreign_checks,
        externs,
        false,
    )
}

pub fn gen_rust_concrete_with_entries(
    prog: &Program,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    foreign_checks: &str,
    externs: &[(String, String)],
    proven_entries: bool,
) -> Result<(String, Option<String>), GenError> {
    gen_rust_concrete_core(
        prog,
        verified,
        trust_callers,
        budget,
        foreign_checks,
        externs,
        proven_entries,
        None,
    )
    .map(|(s, m, _)| (s, m))
}

/// G4b-2: one `trusted rust fn` of the concrete program, as the trust report lists it.
#[derive(Debug, Clone)]
pub struct TrustedFnInfo {
    /// the identity (`crate::m::f`, `@pkg::f`); the plain name in a legacy program
    pub item: String,
    /// package name of a dependency item; None = the program package
    pub pkg: Option<String>,
    /// display file of the declaration; None = legacy program (the caller supplies the input basename)
    pub file: Option<String>,
    /// plain line (no file tag)
    pub line: i64,
    /// the function is in the generator's `called` set
    pub reachable: bool,
}

/// G4b-2: the trust data the Rust-source generator collects (what the foreign manifest is built from, plus per package).
#[derive(Debug, Clone, Default)]
pub struct TrustData {
    pub trusted: Vec<TrustedFnInfo>,
    /// package name ("" = program package) -> sorted, deduplicated (op, type_args)
    pub catalog:
        std::collections::BTreeMap<String, std::collections::BTreeSet<(String, Vec<String>)>>,
}

/// G4b-2: runs the Rust-source generator in memory for a CONCRETE program and keeps only its trust data.
pub fn gen_rust_trust_data(
    prog: &Program,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    foreign_checks: &str,
    externs: &[(String, String)],
) -> Result<TrustData, GenError> {
    gen_rust_concrete_core(
        prog,
        verified,
        trust_callers,
        budget,
        foreign_checks,
        externs,
        false,
        None,
    )
    .map(|(_, _, t)| t)
}

pub fn gen_rust_napi(
    prog: &Program,
    verified: bool,
    budget: u64,
    foreign_checks: &str,
    externs: &[(String, String)],
    asynchronous: &HashSet<String>,
) -> Result<(String, Option<String>), GenError> {
    gen_rust_napi_states(
        prog,
        verified,
        budget,
        foreign_checks,
        externs,
        asynchronous,
        &[],
    )
    .map(|(s, m, _)| (s, m))
}

/// Return the generated source, manifest and whether the emitted catalog uses proc_run.
pub fn gen_rust_napi_states(
    prog: &Program,
    verified: bool,
    budget: u64,
    foreign_checks: &str,
    externs: &[(String, String)],
    asynchronous: &HashSet<String>,
    states: &[String],
) -> Result<(String, Option<String>, bool), GenError> {
    gen_rust_concrete_core(
        prog,
        verified,
        false,
        budget,
        foreign_checks,
        externs,
        false,
        Some((asynchronous, states)),
    )
    .map(|(s, m, trust)| (s, m, trust.uses_proc_run()))
}

fn gen_rust_concrete_core(
    prog: &Program,
    verified: bool,
    trust_callers: bool,
    budget: u64,
    foreign_checks: &str,
    externs: &[(String, String)],
    proven_entries: bool,
    // Some under --emit napi, with the entries selected by --napi-async.
    napi: Option<(&HashSet<String>, &[String])>,
) -> Result<(String, Option<String>, TrustData), GenError> {
    if !matches!(foreign_checks, "requires" | "all" | "off") {
        return Err(GenError::Msg(
            "foreign_checks must be requires, all or off".to_string(),
        ));
    }
    if let Some(e) = crate::typeinfo::g2_unimplemented_error(
        prog,
        "codegen",
        None,
        &["array_u8", "array_u16", "array_bool", "str"],
        None,
    ) {
        // G2 B2
        return Err(GenError::Msg(format!("unsupported_type: {}", e.message)));
    }
    if prog.raw_entries.as_deref() == Some("c") {
        if let Some(e) = crate::bindings::struct_inout_abi_error(prog, true, None) {
            return Err(GenError::Diag(e));
        }
        if let Some(explicit) = &prog.explicit {
            let tt = crate::emit_common::make_type_table(prog);
            for (f, mark) in prog
                .functions
                .iter()
                .zip(&explicit.fns)
                .filter(|(_, m)| m.host_entry)
            {
                if f.borrowed_result || static_str_fn(f) {
                    // R-6f-7: a borrowed view result (or a static text result) has no C ABI
                    return Err(GenError::Diag(PruvError::new(
                        "codegen",
                        f.line,
                        f.col,
                        "unsupported_type",
                        format!(
                            "host entry {} returns a borrowed view, which has no C ABI",
                            mark.disp
                        ),
                        "use Rust raw_entries crate or unsafe",
                    )));
                }
                if f.ret == "option<array_u8>" || tt.decl(&f.ret).is_some_and(|d|
                    d.all_fields().iter().any(|a| a.ty == "hashmap<string,i64>" || a.ty.starts_with("hashmap<i64,")))
                    || crate::llvmgen::host_record_result(&tt, &f.ret).is_some()
                    || f.params.iter().any(|p| crate::llvmgen::host_record_param(&tt, p).is_some()
                        || p.mode_pos.is_some() && p.ty.starts_with("option<"))
                    || crate::llvmgen::host_tuple(&tt,&f.ret).is_some() || f.params.iter().any(|p| crate::llvmgen::host_tuple(&tt,&p.ty).is_some()) || crate::llvmgen::host_enum(&tt, &f.ret).is_some() || key_is_collection(&f.ret)
                    // R-6f-8: a `Result<String, E>` result owns a String, so it has no raw C ABI either
                    || crate::llvmgen::host_string_sum(&tt, &f.ret).is_some() || f.params.iter().any(|p| key_is_collection(&p.ty)
                    || prog.g9.as_ref().is_some_and(|g| g.extended.contains(&p.ty)))
                {
                    return Err(GenError::Diag(PruvError::new(
                        "codegen",
                        f.line,
                        f.col,
                        "unsupported_type",
                        format!(
                            "host entry {} has a collection-bearing signature, which has no C ABI",
                            mark.disp
                        ),
                        "use Rust raw_entries crate or unsafe",
                    )));
                }
            }
        }
    }
    if proven_entries {
        let names = prog
            .types
            .iter()
            .map(|d| d.name())
            .chain(prog.functions.iter().map(|f| f.name.as_str()));
        for name in names {
            if PROVEN_NAMES.contains(&name) {
                return Err(GenError::Diag(PruvError::new(
                    "codegen",
                    0,
                    0,
                    "proven_name_clash",
                    format!("--proven-entries conflicts with Rust name {name}"),
                    "rename the item or omit --proven-entries",
                )));
            }
        }
    }
    // G4 A2: the identities behind the Rust names (panic text); cleared again when the generator returns
    struct DispGuard;
    impl Drop for DispGuard {
        fn drop(&mut self) {
            crate::emit_common::set_type_disp(HashMap::new());
        }
    }
    let _disp_guard = DispGuard;
    crate::emit_common::set_type_disp(
        prog.explicit
            .as_ref()
            .map(|x| x.tdisp.clone())
            .unwrap_or_default(),
    );
    let mut g = Gen::new(prog, verified, trust_callers, budget, foreign_checks);
    g.proven_entries = proven_entries;
    if let Some((asynchronous, states)) =
        napi.filter(|_| g.unchecked_collections() && prog.raw_entries.is_none())
    {
        g.napi_states = crate::napi::select_states(prog, states)
            .map_err(GenError::Diag)?
            .into_keys()
            .collect();
        g.napi_streams = crate::napi::streams(prog, &g.lazy_elems);
        // R-7-9a: a pool task cannot read a JS array, so selected entries convert eagerly.
        g.napi_streams.retain(|f, _| !asynchronous.contains(f));
    }
    // PERF-14 S1 (R-6d-2): Rust source helpers drop catalog range obligations the verifier proved at each call site.
    // Not under trust_callers (host values reach the body unchecked), raw_entries, or for LLVM shims (other Gen::new).
    if g.unchecked_collections() && !trust_callers && prog.raw_entries.is_none() {
        if let Some(fg) = g.fg.as_mut() {
            fg.proved = true;
        }
    }
    if proven_entries {
        if g.unchecked_collections() && !trust_callers && prog.raw_entries.is_none() {
            g.slice_reads = slice_reads(prog, &g.fmap);
        }
        g.plan_fp();
    }
    let node_process = napi.is_some() && prog.functions.iter().any(|f| f.ret == "process");
    let mut mark = 0usize;
    let res: R<()> = (|| {
        g.prelude(node_process)?;
        mark = g.out.len();
        // P7: module constants, by their evaluated value, in declaration order
        if !prog.consts.is_empty() {
            g.out.push(String::new());
        }
        for c in &prog.consts {
            if let Some(cells) = &c.cells {
                let ty = GType::from_key(&c.ty);
                let (elem, len) = ty.fixed_parts().unwrap();
                let (item, values) = if *elem == GType::str() {
                    (
                        "&str",
                        cells
                            .iter()
                            .map(|s| lit_str(s.as_bytes()))
                            .collect::<Vec<_>>()
                            .join(", "),
                    )
                } else if matches!(elem.name.as_str(), "usize" | "isize")
                    && cells.iter().any(|v| large_size_literal(&elem.name, v))
                {
                    g.wide_tables.insert(c.name.as_str());
                    (
                        if elem.name == "usize" { "u64" } else { "i64" },
                        cells.join(", "),
                    )
                } else {
                    (elem.name.as_str(), cells.join(", "))
                };
                let values = if cells.len() == 1 && len != 1 {
                    format!("{values}; {len}")
                } else {
                    values
                };
                g.out.push(format!(
                    "#[allow(dead_code)]\nconst {}: [{item}; {len}] = [{values}];",
                    c.name
                ));
                continue;
            }
            let v = match (c.ty.as_str(), c.value.as_str()) {
                ("char", v) => rust_char_lit(v, false),
                ("f64", "-NaN") => "(-f64::NAN)".into(),
                ("f64", "NaN") => "f64::NAN".into(),
                ("f64", "inf") => "f64::INFINITY".into(),
                ("f64", "-inf") => "f64::NEG_INFINITY".into(),
                _ => c.value.clone(),
            };
            let ty = match c.ty.as_str() {
                "usize" if large_size_literal("usize", &v) => "u64",
                "isize" if large_size_literal("isize", &v) => "i64",
                ty => ty,
            };
            g.out.push(format!(
                "#[allow(dead_code)]\nconst {}: {} = {};",
                c.name, ty, v
            ));
        }
        // P9: the used non-generic aliases of scalar, fixed-array and tuple types (uses print expanded, row P9a-2)
        for a in &prog.aliases {
            if a.params.is_empty()
                && alias_name_free(&a.name)
                && alias_printable(&GType::from_key(&a.rhs))
            {
                g.out.push(format!(
                    "#[allow(dead_code)]\ntype {} = {};",
                    a.name,
                    rty(&a.rhs, false)
                ));
            }
        }
        for f in &prog.functions {
            g.func(f)?;
        }
        Ok(())
    })();
    if let Err(msg) = res {
        // G9: a runtime requires the Rust backend cannot lower is a diagnostic (Python PruvError)
        return Err(match g.diag.take() {
            Some(p) => GenError::Diag(p),
            None => GenError::Msg(msg),
        });
    }
    if node_process {
        // Decide after emitting every body, including helpers in other packages.
        // Only pure direct launches can transfer just the child to the host.
        let direct = !g.ev
            && g.proc_hook.is_empty()
            && g.fg.as_ref().is_some_and(|fg| {
                let mut ops = fg
                    .pkg_catalog()
                    .values()
                    .flatten()
                    .map(|(op, _)| op.as_str());
                fg.called.is_empty()
                    && ops.clone().any(|op| op == "proc_spawn_direct")
                    && ops.all(|op| {
                        !op.starts_with("proc_")
                            || matches!(
                                op,
                                "proc_spawn_direct"
                                    | "proc_args_new"
                                    | "proc_args_push"
                                    | "proc_args_len"
                                    | "proc_start_marker"
                                    | "proc_start_id"
                                    | "proc_signal_raw"
                                    | "proc_signal"
                                    | "proc_alive"
                                    | "proc_group_gone"
                                    | "proc_pause"
                                    | "proc_pid"
                            )
                    })
            });
        let runtime = if direct {
            [
                PROC_PLATFORM,
                proc_observers!("&[u8]"),
                PROC_COMMAND,
                include_str!("proc_tree.rs"),
            ]
            .join("\n")
        } else if g.ev {
            crate::napi::process_runtime(async_proc_prelude(&g.proc_hook, &g.async_hook))
        } else {
            crate::napi::process_runtime(proc_prelude(&g.proc_hook))
        };
        g.out.insert(mark, runtime);
        mark += 1;
        g.out
            .insert(mark, crate::napi::process_access(g.ev, direct));
        mark += 1;
    }
    // G9: size / equality helpers discovered while the requires checks were generated go in front of the functions
    // (declaration order); nothing at all is added when no runtime requires needs them
    if g.need_cidx_u8 && !g.has_cidx_u8 {
        g.out.insert(mark, CONTRACT_PRELUDE_U8.to_string());
    }
    let g9_texts = g.g9_helper_texts();
    drop(g.out.splice(mark..mark, g9_texts));
    // P2: contract helpers of the bit builtins the requires checks used, in table order
    let bit_texts: Vec<String> = BIT_RUST
        .iter()
        .filter(|(k, _)| g.need_bits.contains(*k))
        .map(|(k, op)| {
            if shift_safe(k).is_some() {
                contract_shift_helper(k, op)
            } else if is_wrap_rust(k) {
                contract_wrap_helper(k)
            } else {
                contract_bit_helper(k, op)
            }
        })
        .collect();
    drop(g.out.splice(mark..mark, bit_texts));
    // P2 batch 2: --no-verify shift helpers used by the code, in table order
    let shift_texts: Vec<String> = BIT_RUST
        .iter()
        .filter(|(k, _)| g.need_shift.contains(*k))
        .filter_map(|(k, op)| shift_safe(k).map(|h| safe_shift_helper(h, op)))
        .collect();
    drop(g.out.splice(mark..mark, shift_texts));
    // LG7: --no-verify helpers of the `<<` / `>>` operators (Python SHIFT_OP_HELPER), then the contract
    // helpers of the bit operators (Python contract_op_helper), in table order
    let op_shift_texts: Vec<String> = [("<<", "<<"), (">>", ">>")]
        .iter()
        .filter(|(k, _)| g.need_shift.contains(*k))
        .filter_map(|(k, op)| shift_safe(k).map(|h| safe_shift_helper(h, op)))
        .collect();
    drop(g.out.splice(mark..mark, op_shift_texts));
    let op_bit_texts: Vec<String> = ["&", "|", "^", "<<", ">>"]
        .iter()
        .filter(|k| g.need_bits.contains(**k))
        .map(|k| contract_op_helper(k))
        .collect();
    drop(g.out.splice(mark..mark, op_bit_texts));
    if !g.unicode_tables.is_empty() {
        g.out.insert(mark, crate::unicode::NOTICE.to_string());
    }
    for method in &g.unicode_tables {
        g.out.insert(mark, crate::unicode::rust_helper(method));
    }
    drop(
        g.out.splice(
            mark..mark,
            std::mem::take(&mut g.small_int_helpers)
                .into_iter()
                .map(|(method, ty, message)| safe_small_int_helper(ty, method, message)),
        ),
    );
    // P2 batch 4: the load_be contract helper, when a runtime contract used it
    if g.need_load_le {
        let helper = CONTRACT_LOAD_HELPER
            .replace("pruv_cload_be", "pruv_cload_le")
            .replace("for k in 0..n", "for k in (0..n).rev()");
        drop(g.out.splice(mark..mark, vec![helper]));
    }
    if g.need_load_be {
        drop(
            g.out
                .splice(mark..mark, vec![CONTRACT_LOAD_HELPER.to_string()]),
        );
    }
    let mut manifest: Option<String> = None;
    let mut trust = TrustData::default();
    if g.g6 {
        // helpers are discovered while the functions are generated; they go in front of them, in first-use order
        let (texts, m) = match g.fg.as_ref() {
            Some(fg) => (fg.helper_texts(), fg.manifest(prog, externs)),
            None => (Vec::new(), String::new()),
        };
        if let Some(fg) = g.fg.as_ref() {
            for (fi, f) in prog.functions.iter().enumerate() {
                if !f.trusted() {
                    continue;
                }
                let (item, pkg): (String, Option<String>) = match &prog.explicit {
                    Some(x) => {
                        let d = x.fns[fi].disp.clone();
                        let p = d
                            .strip_prefix('@')
                            .and_then(|r| r.split_once("::"))
                            .map(|(n, _)| n.to_string());
                        (d, p)
                    }
                    None => (f.name.clone(), None),
                };
                trust.trusted.push(TrustedFnInfo {
                    item,
                    pkg,
                    file: crate::diagnostic::file_of_tag(crate::diagnostic::line_tag(f.line)),
                    line: crate::diagnostic::plain_line(f.line),
                    reachable: fg.called.contains(&f.name),
                });
            }
            trust.catalog = fg.pkg_catalog().clone();
        }
        drop(g.out.splice(mark..mark, texts));
        if crate::foreign::uses_fx_map(prog) {
            g.out.insert(mark, include_str!("fx_hasher.rs").to_string());
        }
        manifest = Some(m);
    }
    let mut s = g.out.join("\n");
    s.push('\n');
    let mut text = inline_policy(s);
    if let Some(raw) = &g.raw {
        // P09: after inline_policy, so the module never changes an inlining decision
        text.push_str(&raw_module_with(
            raw,
            &g.raw_items,
            raw_unwind_free(&g),
            raw == "crate",
        ));
        text.push('\n');
    }
    if !g.proven_items.is_empty() {
        text.push_str(&proven_module(&text, &g.proven_items, g.allow));
    }
    text.push_str(&g.bound_entries);
    // P9b: last, so the modules above (which find items by their generated headers and copy bodies) are shaped too
    let text = crate::impl_shape::impl_shape(text, prog);
    let text = hide_bodies(text);
    Ok((text, manifest, trust))
}

// A host macro_rules! defined before the generated file is in textual scope inside it and would replace
// the std macro the checks use (a host `panic!` that returns lets a violated requires run the body).
// Local forwarders shadow any host definition; the list is every macro the generator calls unqualified.
// Forward through the extern prelude: core:: for macros core has (no_std hosts keep compiling); no leading ::
// because in edition 2015 that names the crate root.
const HIDE_MACROS: &[(&str, &str)] = &[
    ("assert", "core"),
    ("eprintln", "std"),
    ("format_args", "core"),
    ("matches", "core"),
    ("panic", "core"),
    ("println", "std"),
    ("unreachable", "core"),
    ("vec", "std"),
];

fn hide_bodies(text: String) -> String {
    // Hosts reach only re-exported pub items. Even a crate-root include! cannot name
    // unchecked __pruv_body fns or other private items. Keep lines unindented for
    // R-7-3 and line-anchored checks. Module boundaries do not change inlining.
    let mut out = String::from("mod pruv_impl {\n");
    for (m, c) in HIDE_MACROS {
        out.push_str(&format!("#[allow(unused_macros)]\nmacro_rules! {m} {{ ($($t:tt)*) => {{ {c}::{m}!($($t)*) }} }}\n"));
    }
    format!("{out}{text}}}\n#[allow(unused_imports)]\npub use self::pruv_impl::*;\n")
}

fn has_struct_inout(f: &Function) -> bool {
    f.params
        .iter()
        .any(|p| p.mode_pos.is_some() && !GType::from_key(&p.ty).is_array())
}

const PROVEN_NAMES: &[&str] = &[
    "PruvArr",
    "PruvStr",
    "pruv_arr_slow",
    "pruv_str_slow",
    "pruv_proven",
];

// The child module keeps the fields private even when the generated file is included at the host's crate root.
const PROVEN_ARR: &str = r#"mod pruv_proven_types {
    /// P18b (--proven-entries): a slice whose length was checked against 2^40 by `new` or `new_mut`.
    #[repr(transparent)]
    pub struct PruvArr<T>([T]);
    #[cold]
    #[inline(never)]
    fn pruv_arr_slow(n: usize) -> ! { panic!("pruv: invalid representation: {} (array length)", n) }
    #[allow(dead_code)]
    impl<T> PruvArr<T> {
        // The transparent casts preserve the slice metadata and the original borrow.
        #[inline]
        pub fn new(a: &[T]) -> &PruvArr<T> { if (a.len() as u64) > (1u64 << 40) { pruv_arr_slow(a.len()) } unsafe { &*(a as *const [T] as *const PruvArr<T>) } }
        #[inline]
        pub fn new_mut(a: &mut [T]) -> &mut PruvArr<T> { if (a.len() as u64) > (1u64 << 40) { pruv_arr_slow(a.len()) } unsafe { &mut *(a as *mut [T] as *mut PruvArr<T>) } }
        // The private field and the checked constructors establish the bound for both accessors.
        #[inline(always)]
        pub fn get(&self) -> &[T] { unsafe { ::std::hint::assert_unchecked((self.0.len() as u64) <= (1u64 << 40)) }; &self.0 }
        #[inline(always)]
        pub fn get_mut(&mut self) -> &mut [T] { unsafe { ::std::hint::assert_unchecked((self.0.len() as u64) <= (1u64 << 40)) }; &mut self.0 }
    }
"#;

const PROVEN_STR: &str = r#"    /// P18b (--proven-entries): a string whose byte length was checked against 2^40 by `new`.
    #[repr(transparent)]
    pub struct PruvStr(str);
    #[cold]
    #[inline(never)]
    fn pruv_str_slow(n: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", n) }
    #[allow(dead_code)]
    impl PruvStr {
        #[inline]
        pub fn new(s: &str) -> &PruvStr { if (s.len() as u64) > (1u64 << 40) { pruv_str_slow(s.len()) } unsafe { &*(s as *const str as *const PruvStr) } }
        #[inline(always)]
        pub fn get(&self) -> &str { unsafe { ::std::hint::assert_unchecked((self.0.len() as u64) <= (1u64 << 40)) }; &self.0 }
    }
"#;

struct ProvenEntry {
    header: String,
    signature: String,
    body: Vec<String>,
    has_str: bool,
    val: Option<String>,
}

impl ProvenEntry {
    fn new(
        f: &Function,
        param_types: &[String],
        vis: &str,
        name: &str,
        ret: &str,
        header: String,
        host_entry: bool,
    ) -> Option<Self> {
        let checked = len_params(f, host_entry);
        let mut params = Vec::new();
        let mut body = Vec::new();
        let mut has_str = false;
        for (p, ty) in f.params.iter().zip(param_types) {
            let mapped = if checked.iter().any(|q| q.name == p.name) {
                // R-6f-7: a `from` parameter of a borrowed view result keeps its `'a` (`&'a PruvStr::get` is `&'a str`)
                let (lt, ty) = match ty.strip_prefix("&'a ") {
                    Some(rest) => ("'a ", format!("&{rest}")),
                    None => ("", ty.clone()),
                };
                let (mapped, accessor) = if ty == "&str" {
                    has_str = true;
                    (format!("&{lt}PruvStr"), "get")
                } else if let Some(elem) =
                    ty.strip_prefix("&mut [").and_then(|t| t.strip_suffix(']'))
                {
                    (format!("&mut PruvArr<{elem}>"), "get_mut")
                } else if let Some(elem) = ty.strip_prefix("&[").and_then(|t| t.strip_suffix(']')) {
                    (format!("&{lt}PruvArr<{elem}>"), "get")
                } else {
                    // Owned length-checked parameters need ownership transfer, so skip this entry.
                    return None;
                };
                body.push(format!(
                    "    let {n}: {ty} = {n}.{accessor}();",
                    n = p.name,
                    ty = param_types[params.len()]
                ));
                mapped
            } else {
                ty.clone()
            };
            params.push(format!("{}: {mapped}", p.name));
        }
        let lifetime = if f.borrow_from.is_some() { "'a" } else { "" };
        let signature = format!(
            "{vis}fn {name}{}({}){ret} {{",
            if lifetime.is_empty() {
                String::new()
            } else {
                format!("<{lifetime}>")
            },
            params.join(", ")
        );
        let val = if f.params.last().is_some_and(|p| p.mode_pos.is_some())
            && param_types.last().is_some_and(|ty| ty == "&mut [i64]")
        {
            let last = params.len() - 1;
            let inputs = params[..last].join(", ");
            let rt = ret.strip_prefix(" -> ").unwrap_or("()");
            let args = f.params[..last]
                .iter()
                .map(|p| p.name.as_str())
                .chain(std::iter::once("PruvArr::new_mut(&mut pruv_res)"))
                .collect::<Vec<_>>()
                .join(", ");
            Some(format!(concat!(
                "        #[inline(always)]\n",
                "        {vis}fn {name}<{lt}const PRUV__K: usize>({inputs}) -> ({rt}, [i64; PRUV__K]) {{\n",
                "            const {{ assert!((PRUV__K as u64) <= (1u64 << 40), \"pruv: by-value result longer than 2^40\") }};\n",
                "            let mut pruv_res = [0i64; PRUV__K];\n",
                "            let pruv_r = super::{name}({args});\n",
                "            (pruv_r, pruv_res)\n",
                "        }}\n",
            ), vis = vis, name = name, lt = if lifetime.is_empty() { "" } else { "'a, " }, inputs = inputs, rt = rt, args = args))
        } else {
            None
        };
        Some(Self {
            header,
            signature,
            body,
            has_str,
            val,
        })
    }
}

fn proven_module(text: &str, items: &[ProvenEntry], allow: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    // The policy pass has already normalized explicit inline directives.
    let mut attrs: HashMap<&str, Vec<&str>> = lines
        .windows(2)
        .filter(|w| matches!(w[0], "#[inline]" | "#[inline(always)]"))
        .map(|w| (w[1], vec![w[0]]))
        .collect();
    // R-7-3: a `#[cold]` fn is emitted as `#[cold]` then `#[inline(never)]`; its proven entry keeps both.
    attrs.extend(
        lines
            .windows(3)
            .filter(|w| w[0] == "#[cold]" && w[1] == "#[inline(never)]")
            .map(|w| (w[2], vec![w[0], w[1]])),
    );
    let has_str = items.iter().any(|item| item.has_str);
    let mut module = String::from("\n");
    module.push_str(PROVEN_ARR);
    if has_str {
        module.push_str(PROVEN_STR);
    }
    module.push_str("}\n#[allow(unused_imports)]\npub use self::pruv_proven_types::PruvArr;\n");
    if has_str {
        module.push_str("pub use self::pruv_proven_types::PruvStr;\n");
    }
    module.push_str("\n/// P18b (--proven-entries): entries with lengths checked once by their parameter constructors.\npub mod pruv_proven {\n    use super::*;\n");
    for item in items {
        let attr = &attrs[item.header.as_str()];
        for line in std::iter::once(allow)
            .chain(attr.iter().copied())
            .chain(std::iter::once(item.signature.as_str()))
        {
            module.push_str("    ");
            module.push_str(line);
            module.push('\n');
        }
        for line in item.body.iter().flat_map(|item| item.split('\n')) {
            module.push_str("    ");
            module.push_str(line);
            module.push('\n');
        }
        module.push_str("    }\n");
    }
    if items.iter().any(|item| item.val.is_some()) {
        module.push_str(concat!(
            "    /// P18c (--proven-entries): by-value results, see SPEC.md \"By-value results\".\n",
            "    pub mod val {\n",
            "        #[allow(unused_imports)]\n",
            "        use super::super::*;\n",
        ));
        for val in items.iter().filter_map(|item| item.val.as_deref()) {
            module.push_str("        ");
            module.push_str(allow);
            module.push('\n');
            module.push_str(val);
        }
        module.push_str("    }\n");
    }
    module.push_str("}\n");
    module
}

const RAW_STORE: &str = "    /// The store was poisoned by a panic inside `PruvStore::with`; its state is never observed or reused.
    #[derive(Debug)]
    pub struct PruvPoisoned {}
    /// Owns resident state for the raw entries. Every call runs through `with`: the poison flag is set before the
    /// call and cleared only when it returns normally, so a caught panic leaves the store poisoned and every later
    /// `with` refuses without touching the state. Dropping a poisoned store only releases its buffers.
    /// Two rules the types cannot enforce are the adapter's: `T` owns the state (no reference or shared handle to it
    /// outside the store), and the closure given to `with` never catches a panic (no `catch_unwind` inside it).
    pub struct PruvStore<T> {
        data: T,
        poisoned: bool,
    }
    impl<T> PruvStore<T> {
        #[inline(always)]
        pub fn new(data: T) -> Self {
            PruvStore { data, poisoned: false }
        }
        #[inline(always)]
        pub fn is_poisoned(&self) -> bool {
            self.poisoned
        }
        #[inline(always)]
        pub fn with<R>(&mut self, f: impl FnOnce(&mut T) -> R) -> Result<R, PruvPoisoned> {
            if self.poisoned {
                return Err(PruvPoisoned {});
            }
            self.poisoned = true;
            let r = f(&mut self.data);
            self.poisoned = false;
            Ok(r)
        }
    }";

/// P13a.10: the store of a program whose entries cannot unwind (`raw_unwind_free`). Same API, no poison flag: a
/// verified entry either panics in its entry length or requires checks, before it writes anything, or returns normally, so the
/// state in the store is always the result of complete entry calls.
const RAW_STORE_FREE: &str = "    /// Never produced for this program: its entries cannot unwind (kept so adapters written against the poisoning
    /// store compile unchanged).
    #[derive(Debug)]
    pub struct PruvPoisoned {}
    /// Owns resident state for the raw entries. Every call runs through `with`. This program was verified and calls
    /// no foreign or runtime code, so an entry either panics in its entry length or `requires` checks, before it
    /// writes, or returns normally: the state is always the result of complete entry calls and the store has no poison flag
    /// (`with` always runs the closure, `is_poisoned` is always false). Two rules the types cannot enforce are the
    /// adapter's: `T` owns the state (no reference or shared handle to it outside the store), and the closure changes
    /// `T` only through the entries (a host write followed by a host panic is not caught here).
    pub struct PruvStore<T> {
        data: T,
    }
    impl<T> PruvStore<T> {
        #[inline(always)]
        pub fn new(data: T) -> Self {
            PruvStore { data }
        }
        #[inline(always)]
        pub fn is_poisoned(&self) -> bool {
            false
        }
        #[inline(always)]
        pub fn with<R>(&mut self, f: impl FnOnce(&mut T) -> R) -> Result<R, PruvPoisoned> {
            Ok(f(&mut self.data))
        }
    }";

/// P13a.10: no host entry of the program can unwind after it starts writing. Verified explicit mode erases every
/// check inside bodies (Pruv callers call f__pruv_body, the caller proved requires; no cost counters) and every
/// operation the verifier accepted is total on the proved domain (get_unchecked, plain arithmetic, lengths <= 2^40),
/// so the only panics left are the entry's own length and requires checks, which run before the body. Foreign code (G6 boundary
/// checks, trusted Rust), print (println! panics when stdout fails), the G10 file / process / socket / event runtimes
/// and par groups (threads, locks) keep the poisoning store. Same rule as the Python generator's raw_unwind_free.
fn raw_unwind_free(g: &Gen) -> bool {
    g.verified
        && !g.printed
        && !g.g6
        && !g.g10
        && !g.proc
        && !g.net
        && !g.ev
        && g.par_callees.is_empty()
}

/// `RAW_FORWARD` of the Python generator with its `%s` slots: name, name, params, return, name, argument names.
fn raw_forward(name: &str, ps: &str, ret: &str, names: &[String]) -> String {
    format!(
        "        /// Raw entry `{n}` (manifest raw_entries = \"unsafe\").
        ///
        /// # Safety
        ///
        /// The caller upholds every precondition of the entry: its `requires` (checked at run time unless the
        /// program was built with --trust-callers; array and str lengths above 2^40 are always rejected), and every array that carries resident state was produced by this
        /// program's entries and was not changed by other code since. A state that was being changed when a panic
        /// unwound must never be passed again; keep it in a `PruvStore`, which refuses reuse after a panic.
        #[inline(always)]
        pub unsafe fn {n}{lt}({ps}){ret} {{
            super::super::{n}({args})
        }}",
        n = name,
        // R-6f-7: a borrowed view result ties the result to its `from` parameters; the forwarder keeps the lifetime
        lt = if ret.contains("'a") || ps.contains("'a") { "<'a>" } else { "" },
        ps = ps,
        ret = ret,
        args = names.join(", ")
    )
}

/// P09: the pruv_raw module of a program with manifest raw_entries = mode ("crate" or "unsafe"), without a trailing
/// newline. items: (name, params text, return text, parameter names) of the host entries' public items in emission order.
pub fn raw_module(mode: &str, items: &[(String, String, String, Vec<String>)]) -> String {
    raw_module_with(mode, items, false, false)
}

/// `raw_module` with the P13a.10 choice: unwind_free (raw_unwind_free) emits the store without a poison flag.
/// adapter_len (T0): the Rust backend under manifest "crate" (not "c"): the entries have no length check and the header
/// states the adapter's length obligation.
pub fn raw_module_with(
    mode: &str,
    items: &[(String, String, String, Vec<String>)],
    unwind_free: bool,
    adapter_len: bool,
) -> String {
    let store = if unwind_free {
        RAW_STORE_FREE
    } else {
        RAW_STORE
    };
    let mut parts: Vec<String> = Vec::new();
    if mode == "crate" || mode == "c" {
        // P10: "c" is "crate" on the Rust backend (the pruv_c adapter exists only in the LLVM bindings)
        parts.push("// P09: manifest raw_entries = \"crate\": the host entries above are pub(crate); a host adapter in this crate keeps".to_string());
        parts.push(if unwind_free {
            "// resident state in pruv_raw::PruvStore; the entries cannot unwind, so the store has no poison flag."
        } else {
            "// resident state in pruv_raw::PruvStore, which refuses every reuse after a panic."
        }.to_string());
        if adapter_len {
            parts.push("// T0: these entries do not check array / str lengths. The adapter passes only arrays whose element count, and str".to_string());
            parts.push("// values whose byte length, is in 0..=2^40; breaking that is undefined behavior (SPEC section 7, host length bound).".to_string());
        }
        parts.push("#[allow(dead_code)]".to_string());
        parts.push("pub mod pruv_raw {".to_string());
        parts.push(store.to_string());
        parts.push("}".to_string());
        return parts.join("\n");
    }
    parts.push("// P09: manifest raw_entries = \"unsafe\": the host entries above are pub(crate) and exported only as the documented".to_string());
    parts.push(if unwind_free {
        "// pub unsafe fn forwarders in pruv_raw; resident state lives in pruv_raw::PruvStore (no poison flag: no unwind)."
    } else {
        "// pub unsafe fn forwarders in pruv_raw; resident state lives in pruv_raw::PruvStore, which refuses reuse after a panic."
    }.to_string());
    parts.push("#[allow(dead_code)]".to_string());
    parts.push("pub mod pruv_raw {".to_string());
    parts.push(store.to_string());
    // the forwarders sit in a private child module so the program's own type names (which the glob import brings in)
    // never meet PruvStore, PruvPoisoned or the prelude names the store uses
    for l in [
        "    #[allow(unused_imports)]",
        "    pub use self::entries::*;",
        "    mod entries {",
        "        #[allow(unused_imports)]",
        "        use super::super::*;",
    ] {
        parts.push(l.to_string());
    }
    for (n, ps, ret, names) in items {
        parts.push(raw_forward(n, ps, ret, names));
    }
    parts.push("    }".to_string());
    parts.push("}".to_string());
    parts.join("\n")
}

/// Validate host-built state and vectors in place. Flat elements need no loop.
fn owned_len_guards(f: &Function, g: &Gen) -> Vec<String> {
    owned_len_guards_from(f, g, 0)
}

fn owned_len_guards_from(f: &Function, g: &Gen, start: usize) -> Vec<String> {
    use crate::elem_touch::Touch;
    // GAPFIX-12 item 6a: `touch` = the parts some code reads (R-6f-9b); an unread field or payload is not walked
    fn visit(
        ty: &GType,
        path: &str,
        g: &Gen,
        helpers: &mut std::collections::BTreeMap<String, String>,
        touch: &Touch,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        let kind = match ty.name.as_str() {
            "string" | "boxed_str" | "str" => Some("str"),
            "vec" | "vecdeque" | "hashmap" | "hashset" => Some("array"),
            _ if ty.is_array() => Some("array"),
            _ => None,
        };
        if let Some(kind) = kind {
            lines.push(format!("if ({path}.len() as u64) > (1u64 << 40) {{ panic!(\"pruv: invalid representation: {{}} ({kind} length)\", {path}.len()); }}"));
        }
        match (ty.name.as_str(), ty.args.as_slice()) {
            ("vec" | "vecdeque" | "hashset", [elem]) => {
                let inner = visit(elem, "pruv_elem", g, helpers, touch);
                if !inner.is_empty() {
                    lines.push(format!(
                        "for pruv_elem in {path}.iter() {{ {} }}",
                        inner.join(" ")
                    ));
                }
            }
            ("hashmap", [key, value]) => {
                let mut inner = visit(key, "pruv_key", g, helpers, &Touch::All);
                inner.extend(visit(value, "pruv_value", g, helpers, &Touch::All));
                if !inner.is_empty() {
                    lines.push(format!(
                        "for (pruv_key, pruv_value) in {path}.iter() {{ {} }}",
                        inner.join(" ")
                    ));
                }
            }
            // GAPFIX-21: a payload read only through a match binder's projections walks just those parts
            ("option", [elem]) if !touch.is_all() => {
                if let Some(t) = touch.field(crate::elem_touch::SOME) {
                    let inner = visit(elem, "pruv_part", g, helpers, t);
                    if !inner.is_empty() {
                        lines.push(format!(
                            "if let Some(pruv_part) = {path}.as_ref() {{ {} }}",
                            inner.join(" ")
                        ));
                    }
                }
            }
            ("option" | "result", _) if !touch.is_all() => {}
            ("option" | "result", _) => {
                let tag = if ty.name == "option" { "Some" } else { "Ok" };
                for (tag, elem) in [(tag, ty.args.first()), ("Err", ty.result_error())] {
                    if let Some(elem) = elem {
                        let inner = visit(elem, "pruv_part", g, helpers, &Touch::All);
                        if !inner.is_empty() {
                            lines.push(format!(
                                "if let {tag}(pruv_part) = {path}.as_ref() {{ {} }}",
                                inner.join(" ")
                            ));
                        }
                    }
                }
            }
            _ => {
                let Some(decl) = g.table.decl(&ty.name) else {
                    return lines;
                };
                let recursive = g.is_recursive(&ty.name);
                let helper = format!("pruv_check_len__{}", ty.name);
                let base = if recursive {
                    if !g.table.holds_buffer(&ty.name) {
                        return lines;
                    }
                    lines.push(format!("{helper}(&{path});"));
                    if helpers.contains_key(&helper) {
                        return lines;
                    }
                    helpers.insert(helper.clone(), String::new());
                    "pruv_node"
                } else {
                    path
                };
                let mut fields = Vec::new();
                match decl {
                    TypeDecl::Struct(s) => {
                        for field in &s.fields {
                            let Some(t) = (if recursive {
                                Some(&Touch::All)
                            } else {
                                touch.field(&field.name)
                            }) else {
                                continue;
                            };
                            fields.extend(visit(
                                &GType::from_key(&field.ty),
                                &format!("{base}.{}", field.name),
                                g,
                                helpers,
                                t,
                            ));
                        }
                    }
                    TypeDecl::Enum(_) if !recursive && !touch.is_all() => {}
                    TypeDecl::Enum(e) => {
                        for v in &e.variants {
                            let mut inner = Vec::new();
                            let mut names = Vec::new();
                            for (i, field) in v.fields.iter().enumerate() {
                                let name = format!("pruv_field_{i}");
                                inner.extend(visit(
                                    &GType::from_key(&field.ty),
                                    &name,
                                    g,
                                    helpers,
                                    &Touch::All,
                                ));
                                names.push(name);
                            }
                            if !inner.is_empty() {
                                fields.push(format!(
                                    "if let {}::{}({}) = &{base} {{ {} }}",
                                    e.name,
                                    v.name,
                                    names.join(", "),
                                    inner.join(" ")
                                ));
                            }
                        }
                    }
                }
                if recursive {
                    helpers.insert(
                        helper.clone(),
                        format!(
                            "fn {helper}(pruv_node: &{}) {{ {} }}",
                            ty.name,
                            fields.join(" ")
                        ),
                    );
                } else {
                    lines.extend(fields);
                }
            }
        }
        lines
    }
    // R-6f-17: a `HashMap<String, V>` parameter checks its length and every key and value
    let owned_boundary = |key: &str| {
        key == "string" || key.starts_with("vec<") || key.starts_with("hashmap<string,")
    };
    // R-6f-11: a read `Option<[u16]>` entry parameter checks the `Some` array length too;
    // R-6f-15 (LMAPAS-G1): a read `Option<String>` one the `Some` string length.
    let read_option = |key: &str| {
        crate::borrowed::is_option_str_view(key)
            || GType::from_key(key) == GType::new("option", vec![GType::array_u16()])
            || key == "option<string>"
            || crate::llvmgen::host_opt_vec_ret(key)
            || crate::llvmgen::owning_record_option(&g.table, key)
    };
    // GAPFIX-24 (LMAPWXWY-C1): a record / enum passed directly checks its (touched) buffers too (any it reaches,
    // `Option<String>` fields included)
    if !owned_boundary(&f.ret)
        && !f.params.iter().any(|p| {
            owned_boundary(&p.ty)
                || read_option(&p.ty)
                || g.table.decl(&p.ty).is_some()
                    && (p.mode_pos.is_some()
                        || crate::elem_touch::reaches_buffer(
                            &g.table,
                            &p.ty,
                            &mut Default::default(),
                        ))
        })
    {
        return Vec::new();
    }
    let mut helpers = std::collections::BTreeMap::new();
    // Other public entries already check direct String parameters in len_guard.
    let mut lines: Vec<_> = f.params.iter().skip(start).filter(|p| p.ty.starts_with("vec<") || p.ty.starts_with("hashmap<string,")
        || p.ty == "string" && g.raw.as_deref() == Some("crate")
        || g.table.decl(&p.ty).is_some() || GType::from_key(&p.ty).owns_string() || read_option(&p.ty))
        .flat_map(|p| {
            if crate::borrowed::is_option_str_view(&p.ty) {
                return visit(&GType::new("option", vec![GType::str()]), &p.name, g, &mut helpers, &Touch::All);
            }
            if matches!(g.table.decl(&p.ty), Some(TypeDecl::Struct(s)) if s.sealed) { return Vec::new(); }
            if crate::llvmgen::host_nested_vec_param(p).is_some() && g.lazy_elems.contains(&(f.name.clone(), p.name.clone())) {
                // LG7-8 (R-6f-12b): the outer and row lengths; each cell is checked where a row local reads it
                return vec![format!("if ({0}.len() as u64) > (1u64 << 40) {{ panic!(\"pruv: invalid representation: {{}} (array length)\", {0}.len()); }}", p.name),
                    format!("for pruv_elem in {}.iter() {{ if (pruv_elem.len() as u64) > (1u64 << 40) {{ panic!(\"pruv: invalid representation: {{}} (array length)\", pruv_elem.len()); }} }}", p.name)];
            }
            if g.lazy_elems.contains(&(f.name.clone(), p.name.clone())) {
                // PERFRM4-E1: the elements are checked where they are read; only the vector length here
                return vec![format!("if ({}.len() as u64) > (1u64 << 40) {{ panic!(\"pruv: invalid representation: {{}} (array length)\", {}.len()); }}", p.name, p.name)];
            }
            let touch = g.touch.get(&(f.name.clone(), p.name.clone())).cloned().unwrap_or(Touch::All);
            visit(&GType::from_key(&p.ty), &p.name, g, &mut helpers, &touch)
        }).collect();
    lines.extend(helpers.into_values());
    lines
}

/// R-6f-9a: classify direct equality operands by AST identity, so the same
/// expression written in two different contexts is classified independently.
pub(crate) fn eq_elem_reads(
    f: &Function,
    q: &str,
    fns: &HashMap<&str, &Function>,
) -> (HashSet<*const Expr>, bool) {
    use crate::foreign_shim::{walk_expr, walk_stmts, Node};

    let vec_get = |e: &Expr| {
        matches!(e, Expr::Call(c) if c.name == "vec_get"
        && c.ty.as_deref() == Some("str") && !fns.contains_key(c.name.as_str())
        && match c.args.first() {
            Some(Expr::Var(v)) => v.name == q,
            Some(Expr::Move(v)) => v.name == q,
            _ => false,
        })
    };
    let index = |e: &Expr| {
        matches!(e, Expr::Index(x)
        if matches!(&*x.array, Expr::Var(v) if v.name == q))
    };
    let mut reads = 0;
    let mut eq_reads = 0;
    let mut eq_indices = HashSet::new();
    let mut lets = Vec::new();
    let mut bindings = HashMap::new();
    let mut uses = HashMap::new();
    let mut eq_uses = HashMap::new();
    for p in &f.params {
        *bindings.entry(p.name.clone()).or_insert(0) += 1;
    }
    let mut visit = |node: Node<'_>| {
        let e = match node {
            Node::Let(l) => {
                *bindings.entry(l.name.clone()).or_insert(0) += 1;
                if !l.mutable && matches!(l.ty.as_str(), "str" | "ref str") && vec_get(&l.value) {
                    lets.push(l.name.clone());
                }
                return;
            }
            Node::ForMap(w) => {
                *bindings.entry(w.key.clone()).or_insert(0) += 1;
                *bindings.entry(w.val.clone()).or_insert(0) += 1;
                return;
            }
            Node::Expr(e) => e,
        };
        if vec_get(e) || index(e) {
            reads += 1;
        }
        match e {
            Expr::Var(v) => *uses.entry(v.name.clone()).or_insert(0) += 1,
            Expr::Move(v) => *uses.entry(v.name.clone()).or_insert(0) += 1,
            Expr::Quant(x) => *bindings.entry(x.var.clone()).or_insert(0) += 1,
            _ => {}
        }
        let mut operand = |a: &Expr| {
            if vec_get(a) || index(a) {
                eq_reads += 1;
            }
            if index(a) {
                eq_indices.insert(a as *const Expr);
            }
            if let Expr::Var(v) = a {
                *eq_uses.entry(v.name.clone()).or_insert(0) += 1;
            }
        };
        match e {
            Expr::Call(c) if c.name == "string_eq" && !fns.contains_key(c.name.as_str()) => {
                c.args.iter().for_each(operand);
            }
            Expr::Binary(b) if matches!(b.op.as_str(), "==" | "!=") => {
                if let Some((call, _)) = str_cmp_zero(b) {
                    call.args.iter().for_each(operand);
                } else {
                    operand(&b.left);
                    operand(&b.right);
                }
            }
            _ => {}
        }
    };
    for e in f.requires.iter().chain(&f.ensures) {
        walk_expr(e, &mut visit);
    }
    walk_stmts(&f.body, &mut visit);
    // Match binders cannot shadow a let in scope. The assignment walk also
    // excludes a reused name assigned elsewhere in the function.
    crate::check::walk_assignments(&f.body, &mut |name, _| {
        bindings.insert(name.to_owned(), 2);
    });
    for name in lets {
        if bindings[&name] == 1 && uses.get(&name) == eq_uses.get(&name) {
            eq_reads += 1;
        }
    }
    (eq_indices, reads == eq_reads)
}

/// Optional text vectors qualify for length-only uses. A matched slot needs payload guards.
/// PERFRM4-E1: the `Vec<String>` parameters of host entries whose elements need no per-call loop in the entry glue.
/// The model bounds every str by 2^40, and the entry glue used to establish that for each element of a host vector with
/// an O(n) loop that hand Rust does not have. An element that the program never reads cannot change its result, so it
/// is enough to check each element where it is read. A parameter qualifies when every mention of it (requires, ensures,
/// body) is `len(p)`, `vec_get(p, i)` (a str read), an equality index, or the whole `p` passed to a user function
/// parameter that qualifies in turn. Every function in the closure checks its `vec_get` reads unless R-6f-9a applies.
fn lazy_elem_params(
    prog: &Program,
    entries: &HashSet<String>,
    verified: bool,
) -> (HashSet<(String, String)>, HashSet<(String, String)>) {
    use crate::foreign_shim::{walk_expr, walk_stmts, Node};
    let fns: HashMap<&str, &Function> = prog
        .functions
        .iter()
        .map(|f| (f.name.as_str(), f))
        .collect();
    let plain = |f: &Function, q: &str| -> bool {
        f.foreign.is_none()
            && !f.trusted()
            && f.params.iter().any(|p| {
                p.name == q
                    && (p.ty == "vec<option<string>>" || verified && p.ty == "vec<string>")
                    && !p.take
                    && !p.by_ref
                    && (p.mode_pos.is_none() || p.view_source.is_some() && !p.proof_read)
            })
    };
    // the callee parameters `q` is passed to whole, or None when some mention does not qualify
    let local = |f: &Function, q: &str| -> Option<(Vec<(String, String)>, bool)> {
        // A view output may skip the walk only when no existing text is read, including in proofs.
        let output = f
            .params
            .iter()
            .any(|p| p.name == q && p.view_source.is_some());
        let (eq_indices, eq_only) = if output {
            (HashSet::new(), false)
        } else {
            eq_elem_reads(f, q, &fns)
        };
        let (mut total, mut ok, mut bad) = (0usize, 0usize, false);
        let mut edges = Vec::new();
        let mut visit = |n: Node<'_>| match n {
            Node::Let(l) if l.name == q => bad = true,
            Node::ForMap(_) | Node::Let(_) => {}
            Node::Expr(e) => match e {
                Expr::Var(v) if v.name == q => total += 1,
                Expr::Move(v) if v.name == q => total += 1,
                Expr::Index(_) if eq_indices.contains(&(e as *const Expr)) => ok += 1,
                Expr::Call(c) => {
                    let whole = |a: &Expr| {
                        matches!(a, Expr::Var(v) if v.name == q)
                            || matches!(a, Expr::Move(v) if v.name == q)
                            || output
                                && matches!(a, Expr::InoutArg(x) if matches!(&*x.expr, Expr::Var(v) if v.name == q))
                    };
                    if (c.name == "len" && c.args.len() == 1
                        || !output && c.name == "vec_get" && c.ty.as_deref() == Some("str")
                        || output
                            && matches!(
                                c.name.as_str(),
                                "vec_push" | "vec_clear" | "vec_reserve" | "vec_pop"
                            ))
                        && c.args.first().is_some_and(whole)
                        && !fns.contains_key(c.name.as_str())
                    {
                        ok += 1;
                        return;
                    }
                    if let Some(h) = fns.get(c.name.as_str()) {
                        for (k, a) in c.args.iter().enumerate() {
                            if whole(a) {
                                match h.params.get(k) {
                                    Some(hp) if plain(h, &hp.name) => {
                                        ok += 1;
                                        edges.push((h.name.clone(), hp.name.clone()));
                                    }
                                    _ => bad = true,
                                }
                            }
                        }
                    }
                }
                _ => {}
            },
        };
        for e in f.requires.iter().chain(f.ensures.iter()) {
            walk_expr(e, &mut visit);
        }
        walk_stmts(&f.body, &mut visit);
        (!bad && ok == total).then_some((edges, eq_only))
    };
    let mut out = HashSet::new();
    let mut eq_elems = HashSet::new();
    for f in prog.functions.iter().filter(|f| entries.contains(&f.name)) {
        for p in &f.params {
            if !plain(f, &p.name) {
                continue;
            }
            let mut closure: Vec<(String, String)> = vec![(f.name.clone(), p.name.clone())];
            let mut eq = Vec::new();
            let mut i = 0;
            let mut fine = true;
            while i < closure.len() {
                let (fname, q) = closure[i].clone();
                i += 1;
                match fns
                    .get(fname.as_str())
                    .filter(|g| plain(g, &q))
                    .and_then(|g| local(g, &q))
                {
                    Some((edges, eq_only)) => {
                        if eq_only {
                            eq.push((fname, q));
                        }
                        for e in edges {
                            if !closure.contains(&e) {
                                closure.push(e);
                            }
                        }
                    }
                    None => {
                        fine = false;
                        break;
                    }
                }
            }
            if fine {
                out.extend(closure);
                eq_elems.extend(eq);
            }
        }
    }
    (out, eq_elems)
}

/// A shared vector can use a slice when every use reads the length, indexes,
/// iterates, or forwards to another such parameter. Propagate any incompatible
/// use back to its callers, including through cycles.
fn slice_reads(prog: &Program, fns: &HashMap<String, &Function>) -> HashSet<(String, String)> {
    use crate::foreign_shim::{walk_expr, walk_stmts, Node};
    let mut reads = HashSet::new();
    let mut edges = Vec::new();
    for f in prog.functions.iter().filter(|f| f.foreign.is_none()) {
        for p in f.params.iter().filter(|p| {
            p.ty.starts_with("vec<")
                && !p.take
                && !p.by_ref
                && p.mode_pos.is_none()
                && !p.nominal_slice
                && !crate::borrowed::read_text_list(p)
        }) {
            let key = (f.name.clone(), p.name.clone());
            let whole = |e: &Expr| matches!(e, Expr::Var(v) if v.name == p.name);
            let (mut uses, mut allowed) = (0, 0);
            let mut visit = |node: Node<'_>| match node {
                Node::Expr(e) if whole(e) => uses += 1,
                Node::ForMap(w) if whole(&w.place) => allowed += 1,
                Node::Expr(Expr::Index(x)) if whole(&x.array) => allowed += 1,
                Node::Expr(Expr::Call(c)) => {
                    if let Some(h) = fns.get(&c.name) {
                        for (arg, dest) in c.args.iter().zip(&h.params) {
                            if whole(arg) && dest.ty == p.ty {
                                allowed += 1;
                                edges.push((key.clone(), (h.name.clone(), dest.name.clone())));
                            }
                        }
                    } else if matches!(c.name.as_str(), "len" | "vec_get")
                        && c.args.first().is_some_and(whole)
                    {
                        allowed += 1;
                    }
                }
                _ => {}
            };
            for r in &f.requires {
                walk_expr(r, &mut visit);
            }
            walk_stmts(&f.body, &mut visit);
            if uses == allowed {
                reads.insert(key);
            }
        }
    }
    loop {
        let count = reads.len();
        for (src, dst) in &edges {
            if !reads.contains(dst) {
                reads.remove(src);
            }
        }
        if count == reads.len() {
            return reads;
        }
    }
}

/// T0: the parameters whose length the public entry checks against 2^40 (arrays, including inout arrays, and str)
fn len_params(f: &Function, host_entry: bool) -> Vec<&Param> {
    f.params
        .iter()
        .filter(|p| is_array_name(&p.ty) || p.ty == "str" || host_entry && p.ty == "string")
        .collect()
}

/// T0: the length guard lines of a public entry (SPEC section 7 item 6). The fast path is one branch on the
/// non-short-circuit OR (`|`) of one compare per array / str length against 2^40, so it is taken exactly when some length
/// is above 2^40; a cold, never-inlined, diverging local fn takes lengths and comparison bits and panics on the first
/// parameter above 2^40, in parameter order, with the LLVM ABI wrapper's message (`array length` / `str length`). The
/// slow fn must diverge: a returning one leaves the optimizer no length bound after the guard and measured +9-18% on the
/// budget M4 default lane (an OR of the lengths, whose false positives such as 2^40 and 1 force a returning slow fn).
/// Manifest raw_entries = "crate" leaves the check to the same-crate adapter.
fn len_guard(f: &Function, host_entry: bool) -> Vec<String> {
    let ps = len_params(f, host_entry);
    if ps.is_empty() {
        return Vec::new();
    }
    // Pass the comparison bits to the cold path. If all earlier bits
    // are clear the last descriptor must be the offending one.
    let mut lines = Vec::new();
    let mut decl = Vec::new();
    let mut args = Vec::new();
    let mut flags = Vec::new();
    let mut checks = Vec::new();
    for (i, p) in ps.iter().enumerate() {
        let n = &p.name;
        let kind = if matches!(p.ty.as_str(), "str" | "string") {
            "str"
        } else {
            "array"
        };
        let flag = format!("pruv_big_{i}");
        lines.push(format!("let {flag} = ({n}.len() as u64) > (1u64 << 40);"));
        decl.push(format!("{n}: usize"));
        args.push(format!("{n}.len()"));
        let panic = format!("panic!(\"pruv: invalid representation: {{}} ({kind} length)\", {n})");
        if i + 1 == ps.len() {
            checks.push(panic);
        } else {
            decl.push(format!("{flag}: bool"));
            args.push(flag.clone());
            checks.push(format!("if {flag} {{ {panic} }}"));
        }
        flags.push(flag);
    }
    lines.push(format!(
        "#[cold] #[inline(never)] fn pruv_len_slow({}) -> ! {{ {} }}",
        decl.join(", "),
        checks.join(" ")
    ));
    lines.push(format!(
        "if {} {{ pruv_len_slow({}) }}",
        flags.join(" | "),
        args.join(", ")
    ));
    lines
}

/// `e` denotes a fresh constructor value, or a field / variant_field part of one (Python `Gen.g9_owned`)
fn g9_owned(e: &Expr) -> bool {
    match e {
        Expr::EnumCtor(_) | Expr::StructLit(_) => true,
        Expr::VariantField(x) => g9_owned(&x.value),
        Expr::FieldAccess(x) => g9_owned(&x.base),
        _ => false,
    }
}

/// charge the shared contract budget `n` units (a Rust usize expression) before a buffer copy (Python `Gen.g9_charge`)
fn g9_charge(n: &str) -> String {
    format!(
        "{{ let pruv_n: usize = {}; pruv_budget = pruv_budget.saturating_sub(i64::try_from(pruv_n).unwrap_or(i64::MAX)); if pruv_budget < 0 {{ pruv_ud(\"contract iteration budget exceeded\") }} }}",
        n
    )
}

/// P6: the number of statements of the destructuring group that starts `stmts` (the parser's `pruv_tup_d<N>` temp
/// let followed by the field lets that read it, nested temps included), or None.
/// P8: the Rust text of a match-arm tuple pattern.
fn tuple_pat_text(p: &TuplePat) -> String {
    match p {
        TuplePat::Wild => "_".to_string(),
        TuplePat::Bind(_, _, n, m) => format!("{}{}", if *m { "mut " } else { "" }, n),
        TuplePat::Tuple(_, _, ps) => format!(
            "({})",
            ps.iter().map(tuple_pat_text).collect::<Vec<_>>().join(", ")
        ),
    }
}

fn destructure_group(stmts: &[Stmt]) -> Option<usize> {
    let Some(Stmt::Let(t)) = stmts.first() else {
        return None;
    };
    if !t.name.starts_with("pruv_tup_d") || !crate::gtype::is_tuple_name(&t.ty) {
        return None;
    }
    let mut temps = vec![t.name.clone()];
    let mut n = 1;
    while let Some(Stmt::Let(l)) = stmts.get(n) {
        let Some((base, _)) = tuple_read(&l.value) else {
            break;
        };
        if !temps.iter().any(|t| t == base) {
            break;
        }
        if l.name.starts_with("pruv_tup_d") {
            temps.push(l.name.clone());
        }
        n += 1;
    }
    Some(n)
}

/// LMAPFM-P1: `let mut v: Vec<T> = vec_new::<T>(); vec_reserve::<T>(inout v, n);` folds into
/// `Vec::with_capacity(n)` as hand Rust writes it (one allocation the optimizer sees, no grow call). Only the unchecked
/// reserve (verified code proved `0 <= n <= 2^40`) folds; `vec_new` has no effect, so evaluating `n` first is the same.
/// `lines` holds exactly the let line and the reserve line, or nothing is folded.
fn fold_with_capacity(prev: &Stmt, st: &Stmt, lines: &[String]) -> Option<String> {
    let Stmt::Let(l) = prev else { return None };
    if !l.mutable
        || l.ghost
        || !matches!(&l.value, Expr::Call(c) if c.name == "vec_new" && c.args.is_empty())
    {
        return None;
    }
    let Stmt::ExprStmt(x) = st else { return None };
    let Expr::Call(r) = &x.expr else { return None };
    if r.name != "vec_reserve"
        || r.args.len() != 2
        || !matches!(&r.args[0], Expr::InoutArg(a) if matches!(&*a.expr, Expr::Var(v) if v.name == l.name))
    {
        return None;
    }
    let [let_line, reserve_line] = lines else {
        return None;
    };
    let ind = &let_line[..let_line.len() - let_line.trim_start().len()];
    let head = let_line
        .trim_start()
        .strip_prefix(&format!("let mut {}: ", l.name))?;
    let (ty, _) = head.split_once(" = ")?;
    if !ty.starts_with("::std::vec::Vec<") {
        return None;
    }
    let count = reserve_line
        .strip_prefix(ind)?
        .strip_prefix(&format!("{}.reserve(", l.name))?
        .strip_suffix(");")?;
    Some(format!(
        "{ind}let mut {}: {ty} = ::std::vec::Vec::with_capacity({count});",
        l.name
    ))
}

/// Folds the emitted lines of a destructuring group into `let PAT: T = e;` when every field let was emitted as the
/// plain `let [mut ]x: T = tmp.i;`; otherwise None (the lowered lets stay, same meaning).
fn fold_destructure(group: &[Stmt], lines: &[String]) -> Option<String> {
    if lines.len() != group.len() {
        return None;
    }
    let Stmt::Let(t) = &group[0] else { return None };
    let first = lines[0].trim_start();
    let head = first
        .strip_prefix(&format!("let {}: ", t.name))
        .or_else(|| first.strip_prefix(&format!("let mut {}: ", t.name)))?;
    for (st, line) in group[1..].iter().zip(&lines[1..]) {
        let Stmt::Let(l) = st else { return None };
        let (base, field) = tuple_read(&l.value)?;
        let line = line.trim_start();
        let rest = line
            .strip_prefix(&format!("let mut {}", l.name))
            .or_else(|| line.strip_prefix(&format!("let {}", l.name)))?;
        // a plain read `: T = tmp.i;`, or the component move `= tmp.i;` (a partial move of the temp)
        let read = rest.starts_with(": ") && rest.ends_with(&format!(" = {}.{};", base, field));
        if !read && rest != format!(" = {}.{};", base, field) {
            return None;
        }
    }
    fn pat(tmp: &str, ty: &str, group: &[Stmt]) -> Option<String> {
        let arity = crate::gtype::tuple_components(ty)?.len();
        let mut ps = Vec::new();
        for i in 0..arity {
            let l = group.iter().find_map(|st| match st {
                Stmt::Let(l) => match tuple_read(&l.value) {
                    Some((b, f)) if b == tmp && f == i.to_string() => Some(l),
                    _ => None,
                },
                _ => None,
            });
            ps.push(match l {
                None => "_".to_string(),
                Some(l) if l.name.starts_with("pruv_tup_d") => pat(&l.name, &l.ty, group)?,
                Some(l) => format!("{}{}", if l.mutable { "mut " } else { "" }, l.name),
            });
        }
        Some(format!("({})", ps.join(", ")))
    }
    Some(format!("let {}: {}", pat(&t.name, &t.ty, group)?, head))
}

/// The (temporary, component) a lowered destructuring let reads: `tmp.i` or `move tmp.i`.
fn tuple_read(e: &Expr) -> Option<(&str, &str)> {
    match e {
        Expr::FieldAccess(fa) => match &*fa.base {
            Expr::Var(v) => Some((v.name.as_str(), fa.field.as_str())),
            _ => None,
        },
        Expr::Move(m) if m.fields.len() == 1 => Some((m.name.as_str(), m.fields[0].as_str())),
        _ => None,
    }
}

/// P6: a tuple literal is the native `(v0, v1, ..)`; `parts` are the `i: value` field inits in declaration order.
fn tuple_lit(name: &str, fs: &[FieldDecl], parts: &[String]) -> Option<String> {
    if !crate::gtype::is_tuple_name(name) {
        return None;
    }
    let vs: Vec<&str> = fs
        .iter()
        .zip(parts)
        .map(|(f, p)| &p[f.name.len() + 2..])
        .collect();
    Some(format!("({})", vs.join(", ")))
}

/// P7: the Rust spelling of a char literal (`'a'`, `'\\n'`, `'\\u{1f600}'`) or a byte literal (`b'a'`, `b'\\xff'`).
pub(crate) fn rust_char_lit(value: &str, byte: bool) -> String {
    let v: u32 = value.parse().unwrap_or(0);
    if byte {
        let esc: String = std::ascii::escape_default(v as u8)
            .map(char::from)
            .collect();
        let esc = if esc == "\\\"" { "\"".to_string() } else { esc };
        return format!("b'{}'", esc);
    }
    let c = char::from_u32(v).unwrap_or('\0');
    let esc: String = if c == '"' {
        "\"".to_string()
    } else {
        c.escape_debug().collect()
    };
    format!("'{}'", esc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn napi_command_scope_uses_catalog_not_module_spelling() {
        let src = r#"
            pub fn capture(file: str, args: Vec<String>) -> Result<String, i64> ! proc, alloc {
                return proc_run(file, args, "", proc_args_new(), proc_args_new(), 1000, 200000, false);
            }
        "#;
        let mut unit = crate::modules::load_source(std::path::Path::new("main.pruv"), src)
            .unwrap_or_else(|_| panic!("load"));
        crate::check::check_explicit(&mut unit.prog, unit.g4.as_mut().unwrap(), &[]).unwrap();
        let p = crate::mono::specialize_g4(&unit.prog, unit.g4.as_ref())
            .unwrap()
            .program;
        let asynchronous = HashSet::new();
        let (source, _, uses_proc_run) =
            gen_rust_napi_states(&p, true, 100, "requires", &[], &asynchronous, &[]).unwrap();
        assert!(uses_proc_run);
        let options = crate::napi::Options {
            sync: &[],
            asynchronous: &asynchronous,
            states: &[],
            owned_output: false,
            external_string: true,
            uses_proc_run,
            fs_reader: false,
        };
        let indented = source.replace(
            "pub(crate) mod pruv_proc_output",
            "    pub(crate) mod pruv_proc_output",
        );
        let glue = crate::napi::glue(&indented, &p, &options).unwrap();
        assert!(glue.contains("pruv_proc_output::enter()"));
        assert!(glue.contains("output.recycler("));
        assert!(glue.contains("submit_output(env, queue"));
    }

    #[test]
    fn check_each_rejects_invalid_records_and_internal_paths() {
        for (field, result, path, marker, code) in [
            (
                "i64",
                "Vec<Row>",
                "::host::rows",
                "check_each",
                "foreign_signature",
            ),
            (
                "String",
                "Option<Row>",
                "::host::rows",
                "check_each",
                "foreign_signature",
            ),
            (
                "String",
                "Vec<Row>",
                "@closure",
                "check_each",
                "foreign_path",
            ),
            ("String", "Vec<Row>", "@trait", "check_each", "foreign_path"),
            ("String", "Vec<Row>", "@closure", "", "foreign_path"),
            ("String", "Vec<Row>", "@trait", "", "foreign_path"),
        ] {
            let mut p = crate::parse(&format!(
                r#"
                trusted rust struct Row {{ label: {field} }} = "::host::Row";
                trusted rust fn rows() -> {result} ! alloc ensures true = "{path}" {marker};
            "#
            ))
            .unwrap();
            let error = crate::check::check_with_externs(&mut p, &["host".into()])
                .err()
                .unwrap();
            assert_eq!(error.code, code, "{result} {path} {marker}");
        }
    }

    #[test]
    fn check_each_selects_the_companion_only_when_declared() {
        let src = r#"
            trusted rust struct Row { label: String, ids: Vec<i64> } = "::host::Row";
            trusted rust fn rows() -> Vec<Row> ! alloc ensures true = "::host::rows" check_each;
            trusted rust fn plain() -> Vec<Row> ! alloc ensures true = "::host::rows";
            fn count() -> i64 ! alloc {
                let a: Vec<Row> = rows();
                let b: Vec<Row> = plain();
                let check_each: i64 = len(a);
                return check_each + len(b);
            }
        "#;
        let dump = crate::dump::parse_dump_line(src.as_bytes());
        assert_eq!(dump.matches(r#""check_each": true"#).count(), 1);
        let mut p = crate::parse(src).unwrap();
        crate::check::check_with_externs(&mut p, &["host".into()]).unwrap();
        let (rust, manifest) = gen_rust_ex(&p, true, false, 1 << 30, "off", &[]).unwrap();
        assert_eq!(
            manifest
                .unwrap()
                .matches(r#""path": "::host::rows""#)
                .count(),
            2
        );
        let guard = "(pruv_value.label.len() as u128) > (1u128 << 40) || (pruv_value.ids.len() as u128) > (1u128 << 40)";
        assert!(rust.contains(&format!("::host::rows_checked(|pruv_value| {{ if {guard}")));
        assert!(rust.contains("::host::rows();"));
        assert_eq!(
            rust.matches(&format!("result.iter().any(|pruv_value| {guard})"))
                .count(),
            1
        );
        for name in ["rows", "plain"] {
            let bound = format!(
                r#"if (result.len() as u128) > (1u128 << 40) {{ pruv_g6_repr("{name}: result length"); }}"#
            );
            assert_eq!(rust.matches(&bound).count(), 1, "{name}");
        }
    }

    #[test]
    fn unmarked_readdir_cancel_scans_after_the_call() {
        let mut p = crate::parse(
            r#"
            trusted rust struct Entry { name: String } = "::pruv_fs::Entry";
            trusted rust fn readdir_cancel(path: str) -> Vec<Entry> ! fs, alloc
                ensures true = "::pruv_fs::readdir_cancel";
            fn count(path: str) -> i64 ! fs, alloc {
                let entries: Vec<Entry> = readdir_cancel(path);
                return len(entries);
            }
        "#,
        )
        .unwrap();
        crate::check::check_with_externs(&mut p, &["pruv_fs".into()]).unwrap();
        let (rust, _) = gen_rust_ex(&p, true, false, 1 << 30, "off", &[]).unwrap();
        assert!(!rust.contains("::pruv_fs::readdir_cancel_checked"));
        let (_, after) = rust.split_once("::pruv_fs::readdir_cancel(path);").unwrap();
        assert_eq!(after.matches("result.iter().any(|pruv_value| (pruv_value.name.len() as u128) > (1u128 << 40))").count(), 1);
    }

    #[test]
    fn check_each_resolves_module_alias() {
        let src = r#"
            trusted rust struct Row { label: String } = "::host::Row";
            type Rows = Vec<Row>;
            trusted rust fn rows() -> crate::Rows ! alloc ensures true = "::host::rows" check_each;
            pub fn count() -> i64 ! alloc {
                let v: Rows = rows();
                return len(v);
            }
        "#;
        let mut unit = crate::modules::load_source(std::path::Path::new("main.pruv"), src)
            .unwrap_or_else(|_| panic!("load"));
        crate::check::check_explicit(&mut unit.prog, unit.g4.as_mut().unwrap(), &["host".into()])
            .unwrap();
        let (rust, _) = gen_rust_ex_g4(
            &unit.prog,
            unit.g4.as_ref(),
            true,
            false,
            1 << 30,
            "off",
            &[],
        )
        .unwrap();
        assert!(rust.contains("::host::rows_checked(|pruv_value|"));
    }

    #[test]
    fn owned_byte_payload_last_use() {
        let mut p = crate::parse(
            r#"
            fn load(b: [u8]) -> Option<[u8]> ! alloc { return Some(copy(b)); }
            fn decode(b: [u8]) -> str ! alloc {
                let Some(bytes) = load(b) else { return ""; };
                if !utf8_valid(bytes) { return ""; }
                let text: str = str_from_utf8(bytes);
                return text;
            }
            fn read(o: Option<[u8]>) -> str ! alloc {
                match o {
                    Some(view) => {
                        if !utf8_valid(view) { return ""; }
                        let text: str = str_from_utf8(view);
                        return text;
                    }
                    None => { return ""; }
                }
            }
            fn keep(b: [u8]) -> i64 ! alloc {
                let Some(live) = load(b) else { return 0; };
                if !utf8_valid(live) { return 0; }
                let text: str = str_from_utf8(live);
                return len(live) - len(text);
            }
        "#,
        )
        .unwrap();
        crate::check::check(&mut p).unwrap();
        for verified in [true, false] {
            let rust = gen_rust(&p, verified, false, 1 << 30).unwrap();
            assert!(rust.contains("let pruv_v: ::std::vec::Vec<u8> = bytes;"));
            assert!(rust.contains("let pruv_b: &[u8] = &live;"));
            assert!(rust.contains("let pruv_b: &[u8] = view;"));
            assert_eq!(
                rust.contains("String::from_utf8_unchecked(pruv_v)"),
                verified
            );
        }
    }

    #[test]
    fn local_digest_storage_respects_ownership() {
        let mut p = crate::parse(
            "fn first(b: [u8]) -> i64 ! alloc {
            let d: [u8] = sha256(b);
            return d[0];
        }
        fn owned(b: [u8]) -> [u8] ! alloc {
            let d: [u8] = sha256(b);
            return d;
        }",
        )
        .unwrap();
        crate::check::check(&mut p).unwrap();
        for verified in [true, false] {
            let rust = gen_rust(&p, verified, false, 1 << 30).unwrap();
            assert!(rust.contains(
                "let d: [u8; 32] = <::sha2::Sha256 as ::sha2::Digest>::digest(b).into()"
            ));
            assert_eq!(rust.matches("digest(b).to_vec()").count(), 1);
        }
    }

    #[test]
    fn raw_module_crate_text() {
        let t = raw_module("crate", &[]);
        assert!(t.starts_with("// P09: manifest raw_entries = \"crate\": the host entries above are pub(crate); a host adapter in this crate keeps\n// resident state in pruv_raw::PruvStore, which refuses every reuse after a panic.\n#[allow(dead_code)]\npub mod pruv_raw {\n    /// The store was poisoned"));
        assert!(t.ends_with("            Ok(r)\n        }\n    }\n}"));
        assert!(!t.contains("pub unsafe fn"));
    }

    #[test]
    fn raw_module_unsafe_text() {
        let items = vec![(
            "put".to_string(),
            "st: &mut [i64], i: i64".to_string(),
            " -> i64".to_string(),
            vec!["st".to_string(), "i".to_string()],
        )];
        let t = raw_module("unsafe", &items);
        assert!(
            t.contains("#[allow(dead_code)]\npub mod pruv_raw {\n    /// The store was poisoned")
        );
        assert!(t.contains("    }\n    #[allow(unused_imports)]\n    pub use self::entries::*;\n    mod entries {\n        #[allow(unused_imports)]\n        use super::super::*;\n        /// Raw entry `put`"));
        assert!(t.contains("        /// Raw entry `put` (manifest raw_entries = \"unsafe\").\n        ///\n        /// # Safety\n"));
        assert!(t.contains("        #[inline(always)]\n        pub unsafe fn put(st: &mut [i64], i: i64) -> i64 {\n            super::super::put(st, i)\n        }\n    }\n}"));
        assert!(!t.contains("\n    use super::*;"));
    }

    #[test]
    fn raw_module_unwind_free_text() {
        let t = raw_module_with("crate", &[], true, false);
        assert!(t.contains("// resident state in pruv_raw::PruvStore; the entries cannot unwind, so the store has no poison flag.\n#[allow(dead_code)]\npub mod pruv_raw {\n    /// Never produced"));
        assert!(t.ends_with("            Ok(f(&mut self.data))\n        }\n    }\n}"));
        assert!(!t.contains("poisoned: bool"));
        let u = raw_module_with("unsafe", &[], true, false);
        assert!(u.contains("(no poison flag: no unwind)."));
        assert!(!u.contains("poisoned: bool"));
    }

    fn var(n: &str, ty: &str) -> Expr {
        Expr::Var(Var {
            line: 1,
            col: 1,
            name: n.into(),
            ty: Some(ty.into()),
        })
    }
    fn int(v: &str) -> Expr {
        Expr::IntLit(IntLit {
            line: 1,
            col: 1,
            value: v.into(),
            ty: Some("i64".into()),
            kind: Default::default(),
        })
    }
    fn bin(op: &str, l: Expr, r: Expr) -> Expr {
        Expr::Binary(Binary {
            line: 1,
            col: 1,
            op: op.into(),
            left: Box::new(l),
            right: Box::new(r),
            ty: Some("i64".into()),
        })
    }
    fn prog(requires: Vec<Expr>) -> Program {
        let f = Function {
            products: Vec::new(),
            borrow_from: None,
            borrowed_result: false,
            line: 1,
            col: 1,
            name: "f".into(),
            params: vec![Param {
                nominal_slice: false,
                proof_read: false,
                borrowed_keys: false,
                view_source: None,
                by_ref: false,
                name: "x".into(),
                ty: "i64".into(),
                refine: None,
                take: false,
                mode_pos: None,
            }],
            ret: "i64".into(),
            effects: vec![],
            requires,
            ensures: vec![],
            body: vec![Stmt::Return(Return {
                line: 1,
                col: 1,
                value: Some(bin("+", var("x", "i64"), int("1"))),
            })],
            ret_refine: None,
            tparams: vec![],
            foreign: None,
            cost: None,
            decreases: None,
            small_bound: None,
            x_auto: None,
            opaque: false,
            pred: false,
            lemma: false,
            ens_sym: false,
            attribute: None,
        };
        Program {
            traits: Default::default(),
            functions: vec![f],
            types: vec![],
            refined: false,
            g9: None,
            explicit: None,
            uses_inout: None,
            contract_vec_slice: None,
            raw_entries: None,
            pkg_name: None,
            consts: Vec::new(),
            aliases: Vec::new(),
            methods: Vec::new(),
            impls: Vec::new(),
            closures: Default::default(),
        }
    }

    #[test]
    fn verified_plain() {
        let s = gen_rust(&prog(vec![]), true, false, 1 << 30).unwrap();
        assert_eq!(
            s,
            hide_bodies(format!(
                "{}\n#[inline(always)]\npub fn f(x: i64) -> i64 {{\n    return (x + 1i64);\n}}\n\n",
                ALLOW
            ))
        );
    }

    #[test]
    fn safe_mode_and_requires() {
        let p = prog(vec![bin(">", var("x", "i64"), int("0"))]);
        // the prelude helpers keep `#[inline]` in the constant; inline_policy may raise them to always
        let s = gen_rust(&p, false, false, 1 << 30)
            .unwrap()
            .replace("#[inline(always)]", "#[inline]");
        let head = hide_bodies(String::new());
        let head = head
            .strip_suffix("}\n#[allow(unused_imports)]\npub use self::pruv_impl::*;\n")
            .unwrap();
        assert!(s.starts_with(&format!("{head}{SAFE_PRELUDE}")));
        assert!(s.contains(CONTRACT_PRELUDE));
        assert!(s.contains("fn f__pruv_body(x: i64) -> i64 {\n    return pruv_add(x, 1i64);\n}\n"));
        // GAPFIX-14b S7: no budget without a reader, and an i64 compare of a param and a literal
        assert!(!s.contains("    let mut pruv_budget: i64 = 1_073_741_824;\n"));
        assert!(s.contains(
            "    if !((x > 0i64)) { panic!(\"{}\", \"pruv: requires violated: f: (x > 0)\"); }\n    f__pruv_body(x)\n}\n"
        ));
        // with trust_callers there is no check or budget
        let t = gen_rust(&p, true, true, 5).unwrap();
        assert!(!t.contains("pruv_budget") && t.contains("    f__pruv_body(x)\n"));
    }

    fn arr_prog(aty: &str) -> Program {
        let idx = Expr::Index(Index {
            line: 1,
            col: 1,
            array: Box::new(var("a", aty)),
            index: Box::new(int("0")),
            ty: Some("i64".into()),
        });
        let f = Function {
            products: Vec::new(),
            borrow_from: None,
            borrowed_result: false,
            line: 1,
            col: 1,
            name: "g".into(),
            params: vec![Param {
                nominal_slice: false,
                proof_read: false,
                borrowed_keys: false,
                view_source: None,
                by_ref: false,
                name: "a".into(),
                ty: aty.into(),
                refine: None,
                take: false,
                mode_pos: None,
            }],
            ret: "i64".into(),
            effects: vec![],
            requires: vec![],
            ensures: vec![],
            body: vec![Stmt::Return(Return {
                line: 1,
                col: 1,
                value: Some(idx),
            })],
            ret_refine: None,
            tparams: vec![],
            foreign: None,
            cost: None,
            decreases: None,
            small_bound: None,
            x_auto: None,
            opaque: false,
            pred: false,
            lemma: false,
            ens_sym: false,
            attribute: None,
        };
        Program {
            traits: Default::default(),
            functions: vec![f],
            types: vec![],
            refined: false,
            g9: None,
            explicit: None,
            uses_inout: None,
            contract_vec_slice: None,
            raw_entries: None,
            pkg_name: None,
            consts: Vec::new(),
            aliases: Vec::new(),
            methods: Vec::new(),
            impls: Vec::new(),
            closures: Default::default(),
        }
    }

    #[test]
    fn optional_text_field_contract_borrows_without_cloning() {
        let mut p = crate::parser::parse_source(
            "
            pub struct Facts { note: Option<String> }
            pub fn valid(f: Facts) -> bool
              requires !is_some(f.note) || len(some_val(f.note)) <= 256
            { return true; }
        ",
        )
        .unwrap();
        crate::check::check(&mut p).unwrap();
        p.explicit = Some(Explicit {
            fns: vec![FnMark {
                is_pub: true,
                host_entry: true,
                disp: "valid".into(),
            }],
            type_pub: vec![true],
            ..Explicit::default()
        });
        let rust = gen_rust_concrete(&p, true, false, 100).unwrap();
        let wrapper = rust
            .lines()
            .find(|line| line.contains(".note") && line.contains(".is_some()"))
            .unwrap_or_else(|| panic!("missing optional field guard: {rust}"));
        assert!(
            wrapper.contains(".is_some()") && wrapper.contains("some_val of None"),
            "{wrapper}"
        );
        assert!(
            wrapper.contains("256") && !wrapper.contains("clone"),
            "{wrapper}"
        );
    }

    #[test]
    fn native_round_needs_a_positive_lower_bound() {
        for (expr, native) in [
            ("f64_max(f64_round(x), 1.0)", true),
            ("f64_max(0.25, f64_round(x))", true),
            ("f64_max(f64_round(x), 0.0)", false),
            ("f64_max(-1.0, f64_round(x))", false),
            ("f64_max(f64_round(x), x)", false),
            ("f64_min(f64_round(x), 1.0)", false),
            ("f64_round(x)", false),
        ] {
            let mut p = crate::parse(&format!(
                "pub fn test(x: f64) -> f64 requires {expr} >= 0.0 {{ return {expr}; }}"
            ))
            .unwrap();
            crate::check::check(&mut p).unwrap();
            let rust = gen_rust(&p, true, false, 100).unwrap();
            assert_eq!(
                rust.matches(".round()").count(),
                if native { 2 } else { 0 },
                "{expr}"
            );
            assert_eq!(
                rust.matches(".copysign(").count(),
                if native { 0 } else { 2 },
                "{expr}"
            );
        }
    }

    #[test]
    fn bounded_float_and_stored_element_emission() {
        let mut p = crate::parse(
            "
            pub fn bounded(x: f64) -> f64
              requires f64_is_finite(x) && 0.0 <= x && x <= 1000.0 { return x; }
            pub fn lower(x: f64) -> f64
              requires f64_is_finite(x) && x >= 0.0 { return x; }
            pub fn apart(x: f64, y: f64) -> f64
              requires f64_is_finite(x)
              requires 0.0 <= x
              requires x <= 10.0
              requires y > 0.0
              requires y <= 42.0 { return x; }
            pub fn extremes(x: f64, y: f64) -> f64 { return f64_min(x, f64_max(x, y)); }
            pub fn byte(a: [u8]) -> u8 requires len(a) > 0 { let b: u8 = a[0]; return b; }
            pub fn unit(a: [u16]) -> u16 requires len(a) > 0 { return u16(a[0]); }
        ",
        )
        .unwrap();
        crate::check::check(&mut p).unwrap();
        p.explicit = Some(Explicit {
            fns: p
                .functions
                .iter()
                .map(|f| FnMark {
                    is_pub: true,
                    host_entry: true,
                    disp: f.name.clone(),
                })
                .collect(),
            ..Explicit::default()
        });
        let rust = gen_rust(&p, true, false, 100).unwrap();
        let ir = crate::llvmgen::gen_llvm(&p, true, false, 100).unwrap().0;
        let body = |name: &str| {
            ir.split_once(&format!("@{name}("))
                .unwrap()
                .1
                .split_once("\n}")
                .unwrap()
                .0
        };
        let apart = body("apart__pruv_entry");
        let hot = apart.split_once("label %ranges_failed").unwrap().0;
        assert_eq!(hot.matches("fcmp ").count(), 2, "{hot}");
        assert!(!hot.contains("@llvm.fabs.f64"));
        let wrapper = rust
            .split_once("pub fn apart(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        assert_eq!(wrapper.matches("let pruv_range_").count(), 2, "{wrapper}");
        assert_eq!(rust.matches(".is_finite()").count(), 2);
        let bounded = body("bounded__pruv_entry");
        assert_eq!(bounded.matches("fcmp ").count(), 2, "{bounded}");
        assert!(body("lower__pruv_entry").contains("@llvm.fabs.f64"));
        let extrema = body("extremes__pruv_body");
        assert!(
            extrema.contains("@llvm.minimumnum.f64") && extrema.contains("@llvm.maximumnum.f64")
        );
        assert!(!extrema.contains("fcmp uno"));
        for (name, ty) in [("byte", "i8"), ("unit", "i16")] {
            let code = body(&format!("{name}__pruv_body"));
            assert!(
                code.contains(&format!("load {ty},"))
                    && !code.contains("zext")
                    && !code.contains("trunc"),
                "{code}"
            );
            let code = rust
                .split_once(&format!("fn {name}__pruv_body("))
                .unwrap()
                .1
                .split_once("\n}")
                .unwrap()
                .0;
            assert!(
                code.contains("get_unchecked") && !code.contains("as i64"),
                "{code}"
            );
        }
    }

    #[test]
    fn length_equality_preserves_diagnostics_and_proven_contracts() {
        for (pred, fold) in [
            ("len(s) == 7", true),
            ("1099511627776 == len(s)", true),
            ("len(s) == 1099511627777", false),
            ("len(s) == -1", false),
            ("len(s) <= 7", false),
            ("len(s) % 4 == 0", false),
        ] {
            let mut p = crate::parse(&format!(
                "pub fn check_text(s: str) -> i64 requires {pred} {{ return 0; }}"
            ))
            .unwrap();
            crate::check::check(&mut p).unwrap();
            for (verified, trust) in [(true, false), (false, false), (true, true)] {
                let code =
                    gen_rust_concrete_with_entries(&p, verified, trust, 100, "requires", &[], true)
                        .unwrap()
                        .0;
                let (entry, twins) = code.split_once("pub mod pruv_proven {").unwrap();
                assert_eq!(
                    entry.contains("if (s.len() as u64) !="),
                    fold && !trust,
                    "{pred}"
                );
                assert!(entry.contains("fn pruv_len_slow("));
                assert!(!twins.contains("pruv_len_slow"));
                assert_eq!(twins.contains("pruv: requires violated:"), !trust);
                if !trust {
                    assert!(
                        entry.find("fn pruv_len_slow(").unwrap()
                            < entry.find("pruv: requires violated:").unwrap()
                    );
                }
            }
        }
    }

    #[test]
    fn matched_lengths_only_subsume_a_lazy_outer_bound() {
        let mut p = crate::parse(
            "
            pub fn paired(s: [u8], v: Vec<String>) -> i64
              requires len(v) == len(s) { return 0; }
            pub fn more(s: [u8], v: Vec<String>, w: Vec<i64>) -> i64
              requires len(s) == len(v) { return 0; }
        ",
        )
        .unwrap();
        crate::check::check(&mut p).unwrap();
        p.explicit = Some(Explicit {
            fns: p
                .functions
                .iter()
                .map(|f| FnMark {
                    is_pub: true,
                    host_entry: true,
                    disp: f.name.clone(),
                })
                .collect(),
            ..Explicit::default()
        });
        let rust = gen_rust_concrete(&p, true, false, 100).unwrap();
        let paired = rust
            .split_once("pub fn paired(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        let more = rust
            .split_once("pub fn more(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        let (direct, mismatch) = paired.split_once("if s.len() != v.len() {").unwrap();
        assert!(direct.contains("pruv_len_slow"));
        assert!(mismatch.contains("if (v.len() as u64) > (1u64 << 40)"));
        assert!(!more.contains("if s.len() != v.len() {"));
        assert!(more.contains("if (w.len() as u64) > (1u64 << 40)"));
    }

    #[test]
    fn native_entry_comparisons_and_single_length_guards() {
        let mut p = crate::parse(
            "
            pub fn diff(n: usize, b: usize) -> usize requires n >= b { return n - b; }
            pub fn relay(n: usize, b: usize) -> usize requires n >= b { return diff(n, b); }
            pub fn count(a: [u16], b: [u16], n: usize) -> usize
              requires n <= len(a) && len(b) == n { return n; }
            pub fn signed(x: i64, y: i64) -> i64 requires -42 <= x && x < y { return x; }
            pub fn wide(x: i64, y: i64) -> i64 requires x + y > 0 { return x; }
            pub fn small(x: i8, y: u32) -> i8 requires x < 0 && y >= 2147483648 { return x; }
            pub fn mixed(x: usize, y: i64) -> usize requires x > y { return x; }
        ",
        )
        .unwrap();
        crate::check::check(&mut p).unwrap();
        p.explicit = Some(Explicit {
            fns: p
                .functions
                .iter()
                .map(|f| FnMark {
                    is_pub: true,
                    host_entry: true,
                    disp: f.name.clone(),
                })
                .collect(),
            ..Explicit::default()
        });
        let rust = gen_rust(&p, true, false, 100).unwrap();
        let ir = crate::llvmgen::gen_llvm(&p, true, false, 100).unwrap().0;
        let body = |name: &str| {
            ir.split_once(&format!("@{name}("))
                .unwrap_or_else(|| panic!("missing {name}"))
                .1
                .split_once("\n}")
                .unwrap()
                .0
        };
        for name in ["diff", "relay", "count", "signed", "small"] {
            let wrapper = rust
                .split_once(&format!("pub fn {name}("))
                .unwrap()
                .1
                .split_once("\n}")
                .unwrap()
                .0;
            assert!(!wrapper.contains("i128"), "{wrapper}");
            let entry = body(&format!("{name}__pruv_entry"));
            assert!(!entry.contains("i128"), "{entry}");
        }
        assert!(body("diff__pruv_entry").contains("icmp uge i64"));
        assert!(body("signed__pruv_entry").contains("icmp slt i64"));
        assert!(body("wide__pruv_entry").contains("icmp sgt i128"));
        assert!(body("small__pruv_entry").contains("sext i8 %p.x to i64"));
        assert!(body("small__pruv_entry").contains("zext i32 %p.y to i64"));
        assert!(body("mixed__pruv_entry").contains("icmp sgt i128"));
        assert!(rust.contains("pruv_cadd((x as i128), (y as i128))"));
        assert!(rust.contains("return diff__pruv_body(n, b);"));
        assert!(body("relay__pruv_body").contains("@diff__pruv_body("));
        assert_eq!(rust.matches("1u64 << 40").count(), 2);
        for suffix in ["", "__typed"] {
            let abi = body(&format!("pruv_abi_count{suffix}"));
            assert_eq!(abi.matches("1099511627776").count(), 2, "{abi}");
        }
        assert!(!body("count__pruv_body").contains("1099511627776"));
        let safe_rust = gen_rust(&p, false, false, 100).unwrap();
        let safe_ir = crate::llvmgen::gen_llvm(&p, false, false, 100).unwrap().0;
        assert!(safe_rust.contains("return diff(n, b);"));
        let relay = safe_ir
            .split_once("@relay__pruv_body(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        assert!(relay.contains("@diff__pruv_entry("));
    }

    // L3-10: eq_range
    #[test]
    fn eq_range_emitted_rust() {
        let src = "fn same(a: [u8], i: i64, b: [u8], j: i64, n: i64) -> bool { return eq_range(a, i, b, j, n); }";
        let mut p = crate::parse(src).expect("parse");
        crate::check::check(&mut p).expect("check");
        let v = gen_rust(&p, true, false, 1 << 30).unwrap();
        assert!(
            v.contains("{ let pruv_ea = a; let pruv_i: i64 = i; let pruv_eb = b; let pruv_j: i64 = j; let pruv_n: i64 = n; (unsafe { pruv_ea.get_unchecked((pruv_i as usize)..((pruv_i + pruv_n) as usize)) }) == (unsafe { pruv_eb.get_unchecked((pruv_j as usize)..((pruv_j + pruv_n) as usize)) }) }"),
            "{}",
            v
        );
        let s = gen_rust(&p, false, false, 1 << 30).unwrap();
        assert!(
            s.contains("{ let pruv_ea = a; let pruv_i: i64 = i; let pruv_eb = b; let pruv_j: i64 = j; let pruv_n: i64 = n; if pruv_i < 0 || pruv_j < 0 || pruv_n < 0 || pruv_i > (pruv_ea.len() as i64) - pruv_n || pruv_j > (pruv_eb.len() as i64) - pruv_n { pruv_oob(pruv_i, pruv_ea.len()) } pruv_ea[(pruv_i as usize)..((pruv_i + pruv_n) as usize)] == pruv_eb[(pruv_j as usize)..((pruv_j + pruv_n) as usize)] }"),
            "{}",
            s
        );
    }

    #[test]
    fn copy_within_emitted_rust() {
        let mut p = crate::parse("fn put(inout a: [u8], dst: i64, src: i64, n: i64) -> () { copy_within(inout a, dst, src, n); }").unwrap();
        crate::check::check(&mut p).unwrap();
        let verified = gen_rust(&p, true, false, 1 << 30).unwrap();
        assert!(verified.contains("unsafe { let pa = a.as_mut_ptr(); ::core::ptr::copy(pa.add((pruv_j) as usize), pa.add((pruv_i) as usize), (pruv_n) as usize) };"));
        let checked = gen_rust(&p, false, false, 1 << 30).unwrap();
        let dst = checked.find("pruv_oob(pruv_i, a.len())").unwrap();
        let src = checked.find("pruv_oob(pruv_j, a.len())").unwrap();
        let copy = checked.find("a.copy_within((pruv_j) as usize..((pruv_j) + (pruv_n)) as usize, (pruv_i) as usize);").unwrap();
        assert!(dst < src && src < copy);
    }

    // L-copy-range
    #[test]
    fn copy_range_emitted_rust() {
        let src = "fn put(inout d: [u8], i: i64, s: [u8], j: i64, n: i64) -> () { copy_range(inout d, i, s, j, n); }";
        let mut p = crate::parse(src).expect("parse");
        crate::check::check(&mut p).expect("check");
        let v = gen_rust(&p, true, false, 1 << 30).unwrap();
        assert!(
            v.contains("{ let pruv_i: i64 = i; let pruv_cs = s; let pruv_j: i64 = j; let pruv_n: i64 = n; unsafe { d.get_unchecked_mut((pruv_i as usize)..((pruv_i + pruv_n) as usize)) }.copy_from_slice(unsafe { pruv_cs.get_unchecked((pruv_j as usize)..((pruv_j + pruv_n) as usize)) }); }"),
            "{}",
            v
        );
        let s = gen_rust(&p, false, false, 1 << 30).unwrap();
        assert!(
            s.contains("{ let pruv_i: i64 = i; let pruv_cs = s; let pruv_j: i64 = j; let pruv_n: i64 = n; if pruv_i < 0 || pruv_n < 0 || pruv_i > (d.len() as i64) - pruv_n { pruv_oob(pruv_i, d.len()) } if pruv_j < 0 || pruv_j > (pruv_cs.len() as i64) - pruv_n { pruv_oob(pruv_j, pruv_cs.len()) } d[(pruv_i as usize)..((pruv_i + pruv_n) as usize)].copy_from_slice(&pruv_cs[(pruv_j as usize)..((pruv_j + pruv_n) as usize)]); }"),
            "{}",
            s
        );
    }

    #[test]
    fn u8_prelude_only_when_used() {
        // the prelude helpers keep `#[inline]` in the constant; inline_policy may raise them to always
        let u = gen_rust(&arr_prog("array_u8"), false, false, 1 << 30)
            .unwrap()
            .replace("#[inline(always)]", "#[inline]");
        assert!(u.contains(SAFE_PRELUDE_U8));
        assert!(u.contains(&format!("{}\n{}", SAFE_PRELUDE, SAFE_PRELUDE_U8)));
        assert!(u.contains("pruv_get_u8(a, 0i64)"));
        let v = gen_rust(&arr_prog("array_u8"), true, false, 1 << 30).unwrap();
        assert!(!v.contains(SAFE_PRELUDE_U8));
        assert!(v.contains("((unsafe { *a.get_unchecked((0i64) as usize) }) as i64)"));
        let i = gen_rust(&arr_prog("array"), false, false, 1 << 30).unwrap();
        assert!(!i.contains(SAFE_PRELUDE_U8));
        assert!(i.contains("pruv_get(a, 0i64)"));
    }

    #[test]
    fn u16_buffers_in_both_backends() {
        // Type-check the byte-buffer equivalent and retag it at the backend boundary.
        let mut p = crate::parse(
            r#"
            fn sum(a: [u8]) -> i64
              requires forall k in 0..len(a): a[k] <= 65535
            {
              let mut i: i64 = 0;
              let mut total: i64 = 0;
              while i < len(a)
                invariant 0 <= i && i <= len(a)
                decreases len(a) - i
              {
                total = wrapping_add(total, a[i]);
                i = i + 1;
              }
              return total;
            }

            fn clear_first(inout a: [u8]) -> () { a[0] = 0; }

            fn sample(a: [u8], n: i64) -> i64 ! alloc {
              let mut b: [u8] = alloc(n, 253);
              clear_first(inout b);
              b[0] = 255;
              b[1] = 0;
              copy_range(inout b, 1, a, 0, 1);
              copy_within(inout b, 2, 0, 1);
              arr_reserve(inout b, 3);
              arr_push(inout b, 255, 253);
              arr_append(inout b, a, 0, 2);
              b = resize(b, n + 5, 253);
              let t: [u8] = truncate(b, n + 1);
              let z: [u8] = resize(t, n + 3, 253);
              let view: [u8] = copy(subview(b, 0, n));
              let mut c: [u8] = copy(view);
              if eq_range(c, 0, b, 0, n) {
                c[0] = 254;
                if eq_range(c, 0, b, 0, 1) { return 0; }
                return sum(view) + t[0] + z[n + 2] + b[n] + b[n + 1] + b[n + 2] + b[n + 4];
              }
              return 0;
            }

            fn run() -> i64 ! alloc {
              let a: [u8] = alloc(3, 253);
              return sample(a, 3);
            }
        "#,
        )
        .unwrap();
        crate::check::check(&mut p).unwrap();

        fn ty(t: &mut String) {
            if t == "array_u8" {
                *t = "array_u16".into();
            }
        }

        fn expr(e: &mut Expr) {
            let t = match e {
                Expr::IntLit(l) => {
                    match l.value.as_str() {
                        "253" => l.value = "4660".into(),
                        "254" => l.value = "255".into(),
                        "255" => l.value = "65535".into(),
                        _ => {}
                    }
                    &mut l.ty
                }
                Expr::Var(v) => &mut v.ty,
                Expr::InoutArg(a) => {
                    expr(&mut a.expr);
                    &mut a.ty
                }
                Expr::Index(i) => {
                    expr(&mut i.array);
                    expr(&mut i.index);
                    &mut i.ty
                }
                Expr::Binary(b) => {
                    expr(&mut b.left);
                    expr(&mut b.right);
                    &mut b.ty
                }
                Expr::Call(c) => {
                    c.args.iter_mut().for_each(expr);
                    &mut c.ty
                }
                Expr::Quant(q) => {
                    expr(&mut q.lo);
                    expr(&mut q.hi);
                    expr(&mut q.body);
                    &mut q.ty
                }
                _ => panic!("unexpected test expression: {e:?}"),
            };
            if let Some(t) = t {
                ty(t);
            }
        }

        fn block(stmts: &mut [Stmt]) {
            for s in stmts {
                match s {
                    Stmt::Let(l) => {
                        ty(&mut l.ty);
                        if l.name == "view" {
                            let Expr::Call(copy) = &mut l.value else {
                                unreachable!()
                            };
                            l.value = copy.args.remove(0);
                            l.borrowed = true;
                        }
                        expr(&mut l.value);
                    }
                    Stmt::Assign(a) => expr(&mut a.value),
                    Stmt::IndexAssign(a) => {
                        expr(&mut a.index);
                        expr(&mut a.value);
                    }
                    Stmt::ExprStmt(s) => expr(&mut s.expr),
                    Stmt::Return(r) => expr(r.value.as_mut().unwrap()),
                    Stmt::If(i) => {
                        expr(&mut i.cond);
                        block(&mut i.then);
                        block(&mut i.els);
                    }
                    Stmt::While(w) => {
                        expr(&mut w.cond);
                        block(&mut w.body);
                    }
                    _ => panic!("unexpected test statement: {s:?}"),
                }
            }
        }
        for f in &mut p.functions {
            f.params.iter_mut().for_each(|p| ty(&mut p.ty));
            f.requires.iter_mut().for_each(expr);
            block(&mut f.body);
        }

        for verified in [true, false] {
            let rust = gen_rust(&p, verified, false, 1 << 30).unwrap();
            assert!(rust.contains("a: &[u16]"));
            assert!(rust.contains("a: &mut [u16]"));
            assert!(rust.contains("let view: &[u16]"));
            assert!(rust.contains("b: ::std::vec::Vec<u16>"));
            assert!(rust.contains("a: [u16; 3]"));
            if verified {
                assert!(rust.contains("*a.get_unchecked((i) as usize) }) as i64"));
                assert!(rust.contains("pruv_x: i64 = 65535i64; unsafe { *b.get_unchecked_mut(pruv_i as usize) = pruv_x as u16; }"));
            } else {
                assert!(rust.contains("pruv_get_u16(a, i)"));
                assert!(rust.contains("pruv_set_u16(&mut b, pruv_i, pruv_x)"));
            }
            let (ir, bindings) = crate::llvmgen::gen_llvm(&p, verified, false, 1 << 30).unwrap();
            for expected in [
                "alloca [3 x i16], align 2",
                "i64 3, i64 4660, i64 2)",
                "i64 4660, i64 2, i64 2)",
                "zext i16 ",
                "trunc i64 65535 to i16",
                "call ptr @pruv_resize_narrow(ptr ",
                "call ptr @pruv_regrow_narrow(ptr ",
                "call ptr @pruv_regrow_v2(ptr ",
                "call ptr @pruv_copy_v2(ptr ",
                "call void @pruv_free_v2_nn(ptr ",
                "@llvm.memmove.p0.p0.i64(",
                "call i32 @memcmp(",
            ] {
                assert!(ir.contains(expected), "missing {expected}");
            }
            assert!(ir.contains("mul nuw nsw i64 1, 2"));
            assert!(bindings
                .contains("fn pruv_abi_sample__typed(p0: *const u16, p1: i64, p2: i64) -> i64"));
            assert!(!ir.contains("call ptr @pruv_alloc_u8("));
        }
    }

    fn call(name: &str, args: Vec<Expr>, ty: &str) -> Expr {
        Expr::Call(Call {
            line: 1,
            col: 1,
            name: name.into(),
            args,
            ty: Some(ty.into()),
            targs: None,
            inst: None,
            old: None,
            opaque_c: false,
            ens_c: false,
        })
    }

    fn small_func(name: &str, ret: &str, ensures: Vec<Expr>, body: Vec<Stmt>) -> Function {
        Function {
            products: Vec::new(),
            borrow_from: None,
            borrowed_result: false,
            line: 1,
            col: 1,
            name: name.into(),
            params: vec![Param {
                nominal_slice: false,
                proof_read: false,
                borrowed_keys: false,
                view_source: None,
                by_ref: false,
                name: "n".into(),
                ty: "i64".into(),
                refine: None,
                take: false,
                mode_pos: None,
            }],
            ret: ret.into(),
            effects: vec![],
            requires: vec![],
            ensures,
            body,
            ret_refine: None,
            tparams: vec![],
            foreign: None,
            cost: None,
            decreases: None,
            small_bound: None,
            x_auto: None,
            opaque: false,
            pred: false,
            lemma: false,
            ens_sym: false,
            attribute: None,
        }
    }

    // Model the checker's P1 output while exercising both concrete generators.
    fn narrow_scalars_program() -> Program {
        let literal = |value: &str, ty: &str| {
            Expr::IntLit(IntLit {
                line: 1,
                col: 1,
                value: value.into(),
                ty: Some(ty.into()),
                kind: Default::default(),
            })
        };
        let binary = |op: &str, left, right, ty: &str| {
            Expr::Binary(Binary {
                line: 1,
                col: 1,
                op: op.into(),
                left: Box::new(left),
                right: Box::new(right),
                ty: Some(ty.into()),
            })
        };
        let cast = |ty: &str, input| call(ty, vec![input], ty);
        let field = || {
            Expr::FieldAccess(FieldAccess {
                line: 1,
                col: 1,
                base: Box::new(var("pair", "Pair")),
                field: "byte".into(),
                ty: Some("u8".into()),
            })
        };
        let make_field = |name: &str, value| FieldInit {
            line: 1,
            col: 1,
            name: name.into(),
            value,
        };
        let pair = Expr::StructLit(StructLit {
            line: 1,
            col: 1,
            name: "Pair".into(),
            ty: Some("Pair".into()),
            targs: None,
            inst: None,
            fields: vec![
                make_field("byte", cast("u8", var("word", "u16"))),
                make_field("word", var("word", "u16")),
            ],
        });
        let binding = |name: &str, ty: &str, value| {
            Stmt::Let(Let {
                ghost: false,
                line: 1,
                col: 1,
                borrowed: false,
                name: name.into(),
                mutable: true,
                ty: ty.into(),
                value,
                refine: None,
            })
        };
        let ret = |value| {
            Stmt::Return(Return {
                line: 1,
                col: 1,
                value: Some(value),
            })
        };
        let mut narrow = small_func(
            "narrow",
            "u8",
            vec![],
            vec![
                binding("word", "u16", var("n", "u16")),
                binding("pair", "Pair", pair),
                Stmt::ExprStmt(ExprStmt {
                    line: 1,
                    col: 1,
                    expr: call("print", vec![field()], "unit"),
                }),
                ret(binary("+", field(), literal("1", "u8"), "u8")),
            ],
        );
        narrow.params[0].ty = "u16".into();
        narrow
            .requires
            .push(binary(">", cast("i64", var("n", "u16")), int("0"), "bool"));
        let run = small_func(
            "run",
            "i64",
            vec![],
            vec![ret(cast(
                "i64",
                call("narrow", vec![cast("u16", var("n", "i64"))], "u8"),
            ))],
        );
        Program {
            functions: vec![narrow, run],
            types: vec![TypeDecl::Struct(StructDecl {
                sealed: false,
                line: 1,
                col: 1,
                name: "Pair".into(),
                tparams: vec![],
                invariants: vec![],
                invariant_lines: vec![],
                host: None,
                fields: [("byte", "u8"), ("word", "u16")]
                    .into_iter()
                    .map(|(name, ty)| FieldDecl {
                        line: 1,
                        col: 1,
                        borrowed: false,
                        name: name.into(),
                        ty: ty.into(),
                    })
                    .collect(),
            })],
            explicit: Some(Explicit {
                fns: vec![
                    FnMark {
                        is_pub: false,
                        host_entry: false,
                        disp: "narrow".into(),
                    },
                    FnMark {
                        is_pub: true,
                        host_entry: true,
                        disp: "run".into(),
                    },
                ],
                type_pub: vec![false],
                ..Explicit::default()
            }),
            ..Program::default()
        }
    }

    #[test]
    fn narrow_scalars_in_both_backends() {
        use crate::abi::AbiTarget;
        use crate::intwidth::{U16, U8};

        let p = narrow_scalars_program();
        let narrow = U8.llvm();
        let wide = U16.llvm();
        let rust = |verified| gen_rust_concrete(&p, verified, false, 100).unwrap();
        let llvm = |verified| {
            crate::llvmgen::gen_llvm_concrete(&p, verified, false, 100, AbiTarget::SysV)
                .unwrap()
                .0
        };

        let checked = rust(false);
        assert!(checked.contains("struct Pair { byte: u8, word: u16 }"));
        assert!(checked.contains("let mut word: u16 = n;"));
        assert!(checked
            .contains("u8::try_from(word).unwrap_or_else(|_| pruv_ovf(\"cast out of range\"))"));
        assert!(checked.contains("println!(\"{}\", (pair.byte as i64))"));
        assert!(checked.contains("((n as i128) > 0i128)"));
        assert!(checked.contains("pruv_add_u8(pair.byte, 1u8)"));
        let checked = llvm(false);
        assert!(checked.contains(&format!("%pruv_t_Pair = type {{ {narrow}, {wide} }}")));
        assert!(checked.contains(&format!("alloca {wide}")));
        assert!(checked.contains(&format!("zext {wide} %p.n to i128")));
        assert!(checked.contains(&format!("icmp ule {wide}")));
        assert!(checked.contains(&format!("trunc {wide}")));
        assert!(checked.contains(&format!("zext {narrow}")));
        assert!(checked.contains(&format!(
            "declare {{ {narrow}, i1 }} @llvm.uadd.with.overflow.{narrow}"
        )));
        assert!(checked.contains("cast out of range"));

        let verified = rust(true);
        assert!(verified.contains("(word as u8)"));
        assert!(verified.contains("(pair.byte + 1u8)"));
        assert!(!verified.contains("pruv_add_u8"));
        let verified = llvm(true);
        assert!(verified.contains(&format!("add nuw {narrow}")));
        assert!(!verified.contains(&format!("@llvm.uadd.with.overflow.{narrow}")));
        assert!(!verified.contains("cast out of range"));

        let mut invalid = p;
        invalid.explicit.as_mut().unwrap().fns[0].host_entry = true;
        assert!(gen_rust_concrete(&invalid, false, false, 100)
            .unwrap()
            .contains("pub fn narrow("));
        assert!(
            crate::llvmgen::gen_llvm_concrete(&invalid, false, false, 100, AbiTarget::SysV)
                .unwrap()
                .0
                .contains("define zeroext i8 @pruv_abi_narrow(i16 zeroext")
        );
        assert_eq!(
            crate::bindings::gen_bindings(&invalid).unwrap_err(),
            crate::emit_common::SMALL_INT_HOST_ERROR
        );
    }

    /// `mk(n) -> [i64] ensures len(result) <= k` building `o` with alloc, and `g(n) -> i64` binding `let r = mk(n)`
    fn small_prog(k: &str) -> Program {
        let bound = bin(
            "<=",
            call("len", vec![var("result", "array")], "i64"),
            int(k),
        );
        let mk = small_func(
            "mk",
            "array",
            vec![bound],
            vec![
                Stmt::Let(Let {
                    ghost: false,
                    borrowed: false,
                    line: 1,
                    col: 1,
                    name: "o".into(),
                    mutable: true,
                    ty: "array".into(),
                    value: call("alloc", vec![var("n", "i64"), int("0")], "array"),
                    refine: None,
                }),
                Stmt::Return(Return {
                    line: 1,
                    col: 1,
                    value: Some(var("o", "array")),
                }),
            ],
        );
        let g = small_func(
            "g",
            "i64",
            vec![],
            vec![
                Stmt::Let(Let {
                    ghost: false,
                    borrowed: false,
                    line: 1,
                    col: 1,
                    name: "r".into(),
                    mutable: false,
                    ty: "array".into(),
                    value: call("mk", vec![var("n", "i64")], "array"),
                    refine: None,
                }),
                Stmt::Return(Return {
                    line: 1,
                    col: 1,
                    value: Some(call("len", vec![var("r", "array")], "i64")),
                }),
            ],
        );
        Program {
            traits: Default::default(),
            functions: vec![mk, g],
            types: vec![],
            refined: false,
            g9: None,
            explicit: None,
            uses_inout: None,
            contract_vec_slice: None,
            raw_entries: None,
            pkg_name: None,
            consts: Vec::new(),
            aliases: Vec::new(),
            methods: Vec::new(),
            impls: Vec::new(),
            closures: Default::default(),
        }
    }

    #[test]
    fn small_result_variant_and_call_site() {
        let s = gen_rust(&small_prog("8"), true, false, 1 << 30).unwrap();
        assert!(s.contains("fn mk__pruv_small(pruv_sb: &mut [i64; 8], n: i64) -> usize {\n"));
        assert!(s.contains(
            "    let o: &mut [i64] = { let pruv_n: i64 = n; let pruv_v: i64 = 0i64; let pruv_s: &mut [i64] = \
             &mut pruv_sb[..pruv_n as usize]; pruv_s.fill(pruv_v); pruv_s };\n    return o.len();\n}\n"
        ));
        assert!(s.contains(
            "    let mut pruv_sb_r: [i64; 8] = [0i64; 8];\n    let pruv_sl_r: usize = mk__pruv_small(&mut pruv_sb_r, n);\n    \
             let r: &[i64] = &pruv_sb_r[..pruv_sl_r];\n    return (r.len() as i64);\n"
        ));
        // the heap body stays, right before the variant
        assert!(s.contains("fn mk(n: i64) -> ::std::vec::Vec<i64> {\n"));
    }

    #[test]
    fn small_result_off_outside_verified_mode_and_above_the_limit() {
        for (verified, trust) in [(false, false), (true, true), (false, true)] {
            let s = gen_rust(&small_prog("8"), verified, trust, 1 << 30).unwrap();
            assert!(
                !s.contains("__pruv_small") && !s.contains("pruv_sb"),
                "verified={} trust={}",
                verified,
                trust
            );
        }
        let s = gen_rust(&small_prog("65"), true, false, 1 << 30).unwrap();
        assert!(!s.contains("__pruv_small") && !s.contains("pruv_sb"));
        let s = gen_rust(&small_prog("0"), true, false, 1 << 30).unwrap();
        assert!(!s.contains("__pruv_small"));
    }

    #[test]
    fn small_bound_is_read_from_the_declaration() {
        let p = small_prog("17");
        assert_eq!(crate::small::declared_bound(&p.functions[0]), Some(17));
        assert_eq!(crate::small::declared_bound(&p.functions[1]), None);
        let mut generic = p.functions[0].clone();
        generic.tparams.push(TParam {
            line: 1,
            col: 1,
            name: "T".into(),
            bound: None,
            const_limit: None,
        });
        assert_eq!(crate::small::declared_bound(&generic), None);
    }

    #[test]
    fn underscore_format() {
        assert_eq!(fmt_underscore(0), "0");
        assert_eq!(fmt_underscore(999), "999");
        assert_eq!(fmt_underscore(1000), "1_000");
        assert_eq!(fmt_underscore(1 << 30), "1_073_741_824");
        assert_eq!(fmt_underscore(100), "100");
    }

    // R-6l-5e (SD-LANG-24, per-target O_NONBLOCK): the runtime's O_NONBLOCK is per target; every target_os a value is claimed for is listed in
    // the fallback (0 = not claimed), so exactly one constant exists on every target, and the values are the libc ones
    #[test]
    fn async_prelude_nonblock_targets() {
        let lines: Vec<&str> = ASYNC_PRELUDE
            .lines()
            .filter(|l| l.contains("pub const O_NONBLOCK: i32"))
            .collect();
        assert_eq!(lines.len(), 6);
        let oses = |l: &str| -> std::collections::BTreeSet<String> {
            l.split("target_os=\"")
                .skip(1)
                .map(|s| s.split('"').next().unwrap().to_string())
                .collect()
        };
        let fallback = lines
            .iter()
            .find(|l| l.contains("O_NONBLOCK: i32 = 0;"))
            .expect("fallback");
        assert!(fallback.contains("#[cfg(not(any("));
        let mut claimed = std::collections::BTreeSet::new();
        for l in lines.iter().filter(|l| !l.contains("O_NONBLOCK: i32 = 0;")) {
            claimed.extend(oses(l));
        }
        assert_eq!(claimed, oses(fallback));
        let has = |os: &str, v: &str| {
            lines.iter().any(|l| {
                l.contains(&format!("target_os=\"{}\"", os))
                    && l.ends_with(&format!("O_NONBLOCK: i32 = {};", v))
            })
        };
        assert!(has("linux", "0o4000") && has("linux", "0o200") && has("linux", "0x4000"));
        assert!(
            has("macos", "4") && has("freebsd", "4") && has("openbsd", "4") && has("netbsd", "4")
        );
        assert!(has("solaris", "0x80") && has("illumos", "0x80"));
        // the MIPS / SPARC values apply only to those architectures; the generic Linux line excludes both
        let generic = lines.iter().find(|l| l.ends_with("0o4000;")).unwrap();
        assert!(
            generic.contains("not(any(target_arch=\"mips\"")
                && generic.contains("target_arch=\"sparc64\"")
        );
        // the MIPS line names only MIPS architectures and the SPARC line only SPARC ones (SD-LANG-25, 19.49 (6))
        let mips = lines.iter().find(|l| l.ends_with("0o200;")).unwrap();
        assert!(
            mips.contains("any(target_arch=\"mips\"")
                && mips.contains("target_arch=\"mips64r6\"")
                && !mips.contains("sparc")
                && !mips.contains("not(any(target_arch")
        );
        let sparc = lines.iter().find(|l| l.ends_with("0x4000;")).unwrap();
        assert!(
            sparc.contains("any(target_arch=\"sparc\",target_arch=\"sparc64\")")
                && !sparc.contains("mips")
                && !sparc.contains("not(any(target_arch")
        );
        // nfds_t: unsigned long on Linux / Android / Solaris / illumos, unsigned int elsewhere (19.49 (7))
        let nf: Vec<&str> = ASYNC_PRELUDE
            .lines()
            .filter(|l| l.contains("pub type Nfds"))
            .collect();
        assert_eq!(nf.len(), 2);
        let ul = nf.iter().find(|l| l.ends_with("c_ulong;")).unwrap();
        let ui = nf.iter().find(|l| l.ends_with("c_uint;")).unwrap();
        assert!(!ul.contains("not(any(") && ui.contains("not(any("));
        let want: std::collections::BTreeSet<String> = ["linux", "android", "solaris", "illumos"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(oses(ul), want);
        assert_eq!(oses(ui), want);
    }
}

pub const ASYNC_PRELUDE: &str = r###"#[derive(Clone, Default)]
struct PruvEvPublic { kind: i64, open: bool, eof: bool, failed: bool, ends: [bool;2] }
// R28 (SD-LANG-19): received bytes are kept as the reader's own read buffers (whole chunks, moved, not copied);
// the only copy is chunk -> caller buffer, as the hand's `pending.extend_from_slice` of a received line
#[derive(Default)]
struct PruvEvBuf { chunks: ::std::collections::VecDeque<Vec<u8>>, off: usize, len: usize }
impl PruvEvBuf {
    fn len(&self) -> usize { self.len }
    fn is_empty(&self) -> bool { self.len == 0 }
    fn push(&mut self, v: Vec<u8>) { if !v.is_empty() { self.len += v.len(); self.chunks.push_back(v); } }
    fn push_front(&mut self, v: Vec<u8>) { if !v.is_empty() { if self.off > 0 { if let Some(f) = self.chunks.front_mut() { f.drain(..self.off); } self.off = 0; } self.len += v.len(); self.chunks.push_front(v); } }
    fn copy_out(&mut self, dst: &mut [u8]) -> usize {
        let mut n = 0;
        while n < dst.len() {
            let Some(f) = self.chunks.front() else { break };
            let flen = f.len();
            let m = (flen - self.off).min(dst.len() - n);
            dst[n..n + m].copy_from_slice(&f[self.off..self.off + m]);
            n += m; self.off += m;
            if self.off == flen { self.chunks.pop_front(); self.off = 0; }
        }
        self.len -= n; n
    }
    fn take_front(&mut self) -> Vec<u8> {
        let Some(mut f) = self.chunks.pop_front() else { return Vec::new() };
        if self.off > 0 { f.drain(..self.off); self.off = 0; }
        self.len -= f.len(); f
    }
    fn clear(&mut self) { self.chunks.clear(); self.off = 0; self.len = 0; }
}
// R28: a reader reads up to 64 KiB into its buffer; a large read moves the buffer itself into the queue (a new one
// takes its place), a small one is copied out at its size so a short line never holds a 64 KiB allocation
const PRUV_EV_CHUNK: usize = 65536;
fn pruv_ev_chunk(buf: &mut Vec<u8>, n: usize) -> Vec<u8> {
    if n * 4 < PRUV_EV_CHUNK { return buf[..n].to_vec(); }
    let mut v = ::std::mem::replace(buf, vec![0u8; PRUV_EV_CHUNK]); v.truncate(n); v
}
#[derive(Default)]
struct PruvEvQueue { bytes: [PruvEvBuf;2], ended: [bool;2], err: i64, closing: bool, accepting: bool, reported: bool, seen: [u8;2], pending: ::std::collections::VecDeque<::std::net::TcpStream> }
struct PruvEvShared { state: ::std::sync::Mutex<Vec<PruvEvQueue>>, cv: ::std::sync::Condvar }
enum PruvEvResource { Free, Socket(::std::net::TcpStream, Option<::std::thread::JoinHandle<()>>), Listener(::std::net::SocketAddr, Option<::std::thread::JoinHandle<()>>, ::std::net::TcpListener), Process(pruv_Process), Timer(::std::time::Instant) }
#[allow(non_camel_case_types)]
struct pruv_Loop { shared: ::std::sync::Arc<PruvEvShared>, slots: Vec<PruvEvResource>, public: Vec<PruvEvPublic>, error: i64, first_err: i64, last: i64, event_slot: i64, event_kind: i64, cursor: usize, buf: Vec<u8>, exit: i64, writers: Vec<Option<PruvEvWriter>>, now: i64 }
struct PruvEvJob { data: Vec<u8>, off: usize, busy: bool, err: bool, stop: bool, done: bool }
// R33: the writer marks `done` and wakes the job condvar as its last step (also when it panics), so a close waits on
// the condvar and then joins, with no sleep poll
struct PruvEvWriterDone<'a>(&'a (::std::sync::Mutex<PruvEvJob>, ::std::sync::Condvar));
impl Drop for PruvEvWriterDone<'_> { fn drop(&mut self) { let (m,cv)=self.0; m.lock().unwrap_or_else(|e| e.into_inner()).done=true; cv.notify_all(); } }
// test hook: the slot end announces it is about to wait, so the writer ends 300 us after the wait starts
//@hook slow_writer_end static PRUV_HOOK_ENDING: ::std::sync::atomic::AtomicBool = ::std::sync::atomic::AtomicBool::new(false);
type PruvEvJobRef = ::std::sync::Arc<(::std::sync::Mutex<PruvEvJob>, ::std::sync::Condvar)>;
struct PruvEvWriter { job: PruvEvJobRef, h: Option<::std::thread::JoinHandle<()>>, left: bool }
pub static PRUV_ASYNC_THREADS: ::std::sync::atomic::AtomicUsize = ::std::sync::atomic::AtomicUsize::new(0);
// test hook: the queue length the first read of a stream finds (usize::MAX until a read records it; the driver resets it)
//@hook queue_len pub static PRUV_HOOK_QUEUED: ::std::sync::atomic::AtomicUsize = ::std::sync::atomic::AtomicUsize::new(usize::MAX);
//@hook queue_len pub static PRUV_HOOK_SPLIT: ::std::sync::atomic::AtomicUsize = ::std::sync::atomic::AtomicUsize::new(usize::MAX);
// test hook: the longest stream queue of the loop, read under the loop lock where ev_proc_wait / ev_proc_wait_for / ev_proc_write_for return
//@hook queue_len fn pruv_hook_queued(l: &pruv_Loop) { let q=l.shared.state.lock().unwrap(); let m=q.iter().map(|s| s.bytes[0].len().max(s.bytes[1].len())).max().unwrap_or(0); PRUV_HOOK_QUEUED.store(m, ::std::sync::atomic::Ordering::SeqCst); }
struct PruvEvThread;
impl PruvEvThread { fn new() -> Self { PRUV_ASYNC_THREADS.fetch_add(1, ::std::sync::atomic::Ordering::SeqCst); Self } }
impl Drop for PruvEvThread { fn drop(&mut self) { PRUV_ASYNC_THREADS.fetch_sub(1, ::std::sync::atomic::Ordering::SeqCst); } }
fn pruv_ev_remember(l: &mut pruv_Loop, e: i64) { if l.first_err == 0 { l.first_err = e; } }
fn pruv_ev_fail(l: &mut pruv_Loop, e: i64) { if l.error == 0 { l.error=e; } pruv_ev_remember(l,e); l.last=-1; l.event_slot=-1; l.event_kind=0; l.buf.clear(); }
fn pruv_ev_mark(l: &mut pruv_Loop, i: usize, e: i64) { pruv_ev_remember(l,e); l.public[i].failed=true; l.public[i].open=false; l.public[i].eof=false; l.shared.state.lock().unwrap()[i].reported=true; }
fn pruv_ev_new(cap: i64) -> pruv_Loop {
    let n = cap.clamp(1,4096) as usize;
    let mut l=pruv_Loop { shared: ::std::sync::Arc::new(PruvEvShared { state: ::std::sync::Mutex::new((0..n).map(|_| PruvEvQueue::default()).collect()), cv: ::std::sync::Condvar::new() }), slots: (0..n).map(|_| PruvEvResource::Free).collect(), public: vec![PruvEvPublic::default();n], error:0, first_err:0, last:-1, event_slot:-1, event_kind:0, cursor:n-1, buf:Vec::new(), exit:0, writers:(0..n).map(|_| None).collect(), now:pruv_ev_clock() };
    if cap<1 || cap>4096 { pruv_ev_fail(&mut l,1); } l
}
fn pruv_ev_count(l: &pruv_Loop) -> i64 { l.public.iter().filter(|p|p.kind!=0).count() as i64 }
fn pruv_ev_valid(l: &pruv_Loop, slot: i64, kind: i64) -> bool { l.error==0 && slot>=0 && (slot as usize)<l.slots.len() && (kind==0 || l.public[slot as usize].kind==kind) }
fn pruv_ev_free(l: &pruv_Loop) -> Option<usize> { l.public.iter().position(|p|p.kind==0) }
fn pruv_ev_spawn<F: FnOnce()+Send+'static>(f: F) -> Option<::std::thread::JoinHandle<()>> {
    //@hook spawn return None;
    let guard=PruvEvThread::new();
    ::std::thread::Builder::new().spawn(move || { let _guard=guard; f(); }).ok()
}
const PRUV_EV_READ_CAP: usize = 1048576;
fn pruv_ev_reader(mut s: ::std::net::TcpStream, sh: ::std::sync::Arc<PruvEvShared>, i: usize) {
    let result=::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| {
        //@hook read { let mut q=sh.state.lock().unwrap(); q[i].err=3; sh.cv.notify_all(); return; }
        let mut b = vec![0u8; PRUV_EV_CHUNK];
        loop {
            let mut q=sh.state.lock().unwrap();
            while q[i].bytes[0].len()>=PRUV_EV_READ_CAP && !q[i].closing { q=sh.cv.wait(q).unwrap(); }
            if q[i].closing { return; }
            let limit = b.len().min(PRUV_EV_READ_CAP - q[i].bytes[0].len());
            drop(q);
            let r = ::std::io::Read::read(&mut s, &mut b[..limit]);
            let mut q=sh.state.lock().unwrap(); if q[i].closing { return; }
            match r { Ok(0)=>q[i].ended[0]=true, Ok(n)=>{let c=pruv_ev_chunk(&mut b,n);q[i].bytes[0].push(c);}, Err(e) if e.kind()==::std::io::ErrorKind::Interrupted=>continue, Err(_)=>q[i].err=3 }
            sh.cv.notify_all(); if q[i].ended[0] || q[i].err!=0 { return; }
        }
    }));
    if result.is_err() { sh.state.lock().unwrap()[i].err=3; sh.cv.notify_all(); }
}
// G10-ASYNC-DEADLINE: the stdin writer of a process slot; it writes 4096-byte pieces and checks stop between them
fn pruv_ev_writer(s: ::std::process::ChildStdin, job: PruvEvJobRef) {
    let (m,cv)=&*job;
    // declared before the stdin handle so the handle is released first and `done` is the very last step
    let _done=PruvEvWriterDone(&*job); let mut s=s;
    let result=::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| {
        //@hook write_for { let mut j=m.lock().unwrap(); j.err=true; j.busy=false; cv.notify_all(); return; }
        //@hook writer_panic panic!("pruv test hook: writer_panic");
        //@hook writer_left_panic { let mut j=m.lock().unwrap(); while !j.stop { j=cv.wait(j).unwrap(); } drop(j); panic!("pruv test hook: writer_left_panic"); }
        let mut scratch=[0u8;4096];
        loop {
            let mut j=m.lock().unwrap_or_else(|e| e.into_inner());
            while !j.busy && !j.stop { j=cv.wait(j).unwrap_or_else(|e| e.into_inner()); }
            //@hook writer_past_grace if j.stop { j.data=Vec::new(); drop(j); ::std::thread::sleep(::std::time::Duration::from_millis(300)); return; }
            //@hook slow_writer_end if j.stop { j.data=Vec::new(); drop(j); let t=::std::time::Instant::now(); while !PRUV_HOOK_ENDING.swap(false,::std::sync::atomic::Ordering::SeqCst) && t.elapsed()<::std::time::Duration::from_secs(1) { ::std::thread::yield_now(); } ::std::thread::sleep(::std::time::Duration::from_micros(300)); return; }
            if j.stop { j.data=Vec::new(); return; }
            let a=j.off; let end=j.data.len(); let b=(a+scratch.len()).min(end);
            // A blocked writer may outlive the deadline. Own at most one piece outside
            // the lock so the caller can release the remaining request on timeout.
            let small;
            let piece=if end<=scratch.len() {
                small=::std::mem::take(&mut j.data);
                &small[..]
            } else {
                scratch[..b-a].copy_from_slice(&j.data[a..b]);
                &scratch[..b-a]
            };
            drop(j);
            let r=::std::io::Write::write_all(&mut s,piece);
            let mut j=m.lock().unwrap_or_else(|e| e.into_inner());
            match r { Ok(())=>{ j.off=b; if b==end { j.busy=false; j.data=Vec::new(); j.off=0; } cv.notify_all(); }, Err(_)=>{ j.err=true; j.busy=false; j.data=Vec::new(); cv.notify_all(); return; } }
        }
    }));
    if let Err(p)=result { { let mut j=m.lock().unwrap_or_else(|e| e.into_inner()); j.err=true; j.busy=false; j.data=Vec::new(); cv.notify_all(); } ::std::panic::resume_unwind(p); }
}
fn pruv_ev_writer_start(l: &mut pruv_Loop, i: usize) -> bool {
    if l.writers[i].is_some() { return true; }
    let s=match &mut l.slots[i] { PruvEvResource::Process(p)=>p.stdin.take(), _=>None };
    let s=match s { Some(s)=>s, None=>return false };
    let job: PruvEvJobRef=::std::sync::Arc::new((::std::sync::Mutex::new(PruvEvJob { data: Vec::new(), off: 0, busy: false, err: false, stop: false, done: false }), ::std::sync::Condvar::new()));
    let j2=job.clone();
    match pruv_ev_spawn(move || pruv_ev_writer(s,j2)) { Some(h)=>{ l.writers[i]=Some(PruvEvWriter { job, h: Some(h), left: false }); true }, None=>false }
}
fn pruv_ev_writer_stop(l: &mut pruv_Loop, i: usize) { if let Some(w)=&l.writers[i] { let (m,cv)=&*w.job; m.lock().unwrap_or_else(|e| e.into_inner()).stop=true; cv.notify_all(); } }
// half-close: the slot keeps running and is not failed; stdin is released (by the writer after its current piece)
fn pruv_ev_half(l: &mut pruv_Loop, i: usize) { pruv_ev_writer_stop(l,i); if let PruvEvResource::Process(p)=&mut l.slots[i] { p.stdin=None; p.stdin_open=false; } l.public[i].open=false; }
fn pruv_ev_socket(mut l: pruv_Loop, mut s: pruv_Socket) -> pruv_Loop {
    l.last=-1;
    let i=match pruv_ev_free(&l) { Some(i) if l.error==0 && s.error==0=>i, _=>{ pruv_ev_fail(&mut l,1); return l; } };
    let stream=match s.stream.take() { Some(s)=>s, None=>{pruv_ev_fail(&mut l,2); return l;} };
    let reader=match stream.try_clone() { Ok(r) if stream.set_read_timeout(None).is_ok()=>r, _=>{pruv_ev_fail(&mut l,2);return l;} };
    l.shared.state.lock().unwrap()[i]=PruvEvQueue::default();
    let sh=l.shared.clone();
    let h=match pruv_ev_spawn(move || pruv_ev_reader(reader,sh,i)) {Some(h)=>h,None=>{pruv_ev_fail(&mut l,2);return l;}};
    l.slots[i]=PruvEvResource::Socket(stream,Some(h)); l.public[i]=PruvEvPublic {kind:1,open:s.write_open,..Default::default()}; l.last=i as i64; l
}
fn pruv_ev_listener(mut l: pruv_Loop, mut x: pruv_Listener) -> pruv_Loop {
    l.last=-1;
    let i=match pruv_ev_free(&l) {Some(i) if l.error==0 && x.error==0=>i,_=>{pruv_ev_fail(&mut l,1);return l;}};
    let lis=match x.listener.take() {Some(x)=>x,None=>{pruv_ev_fail(&mut l,2);return l;}};
    let local=match lis.local_addr() {Ok(a)=>a,Err(_)=>{pruv_ev_fail(&mut l,2);return l;}};
    let own=lis; let lis=match own.try_clone() {Ok(a)=>a,Err(_)=>{pruv_ev_fail(&mut l,2);return l;}};
    l.shared.state.lock().unwrap()[i]=PruvEvQueue::default(); let sh=l.shared.clone();
    let h=pruv_ev_spawn(move || {
        let result=::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| {
            //@hook accept { sh.state.lock().unwrap()[i].err=6; sh.cv.notify_all(); return; }
            loop { let mut q=sh.state.lock().unwrap(); while q[i].pending.len()>=64 && !q[i].closing {q=sh.cv.wait(q).unwrap();} if q[i].closing{return;} q[i].accepting=true; drop(q);
                let r=lis.accept(); let mut q=sh.state.lock().unwrap(); q[i].accepting=false; if q[i].closing{return;}
                match r {Ok((s,_))=>{let _=s.set_nodelay(true);q[i].pending.push_back(s);},Err(e) if e.kind()==::std::io::ErrorKind::Interrupted=>continue,Err(_)=>q[i].err=6} sh.cv.notify_all(); if q[i].err!=0{return;}
            }
        })); if result.is_err(){sh.state.lock().unwrap()[i].err=6;sh.cv.notify_all();}
    });
    match h {Some(h)=>{l.slots[i]=PruvEvResource::Listener(local,Some(h),own);l.public[i].kind=2;l.last=i as i64;},None=>pruv_ev_fail(&mut l,2)} l
}
fn pruv_ev_timer(mut l: pruv_Loop, ms: i64) -> pruv_Loop { l.last=-1; if let Some(i)=pruv_ev_free(&l) {if l.error==0 && (0..=86400000).contains(&ms) {l.slots[i]=PruvEvResource::Timer(::std::time::Instant::now()+::std::time::Duration::from_millis(ms as u64));l.public[i].kind=4;l.last=i as i64;return l;}} pruv_ev_fail(&mut l,1);l }
fn pruv_ev_process(mut l: pruv_Loop, mut p: pruv_Process) -> pruv_Loop {
    l.last=-1; let i=match pruv_ev_free(&l){Some(i) if l.error==0 && p.error==0 && p.session.is_none()=>i,_=>{let _=pruv_proc_finish(p,true);pruv_ev_fail(&mut l,1);return l;}};
    let mut forced=false;
    //@hook spawn forced=true;
    if forced {let _=pruv_proc_finish(p,true);pruv_ev_fail(&mut l,2);return l;}
    // Null streams have no route to attach. Only null stderr is publicly observed
    // on registration (R-6l-3); stdout EOF is still published by the first read.
    l.shared.state.lock().unwrap()[i]=PruvEvQueue{ended:[p.outq.is_none(),p.errq.is_none()],..Default::default()};
    for (k,q) in [&mut p.outq,&mut p.errq].into_iter().enumerate() { if let Some(q)=q { q.rx.attach(l.shared.clone(),i,k); if q.off<q.rest.len(){let mut state=l.shared.state.lock().unwrap(); let tail=if q.off==0 {::std::mem::take(&mut q.rest)} else {q.rest[q.off..].to_vec()}; state[i].bytes[k].push_front(tail);q.rest.clear();q.off=0;} } }
    // R-6l-5e: a direct pipe is non-blocking while the slot reads it; one that cannot be switched starts its reader
    // (a reader that cannot start is the setup error 2, reported by the next wait as a slot error)
    #[allow(unused_mut)] let mut bad=false;
    #[cfg(unix)]
    for q in [&mut p.outq,&mut p.errq] { if let Some(q)=q { if let Some(f)=q.pipe.as_ref() { if !pruv_ev_sys::set_nonblocking(::std::os::unix::io::AsRawFd::as_raw_fd(f),true) && !pruv_proc_start(q) { bad=true; } } } }
    if bad { l.shared.state.lock().unwrap()[i].err=2; }
    l.public[i]=PruvEvPublic{kind:3,open:p.stdin_open,ends:[false,p.errq.is_none()],..Default::default()};l.slots[i]=PruvEvResource::Process(p);l.last=i as i64;l
}
// R-6r-4a: one monotonic clock for every loop, in milliseconds since its first reading
fn pruv_ev_clock() -> i64 { static T0: ::std::sync::OnceLock<::std::time::Instant> = ::std::sync::OnceLock::new(); T0.get_or_init(::std::time::Instant::now).elapsed().as_millis().min(1u128 << 62) as i64 }
// R-6r-4a: wait for one event until the reading d; with no event the stored reading has reached d (a poll that ends
// early waits again), and the reading never goes back
fn pruv_ev_wait_until(mut l: pruv_Loop, d: i64) -> pruv_Loop {
    if l.error!=0 || d > l.now.saturating_add(86400000) { l.last=-1; pruv_ev_fail(&mut l,1); return l; }
    let start=l.now;
    loop {
        let t=pruv_ev_clock().max(start);
        l=pruv_ev_wait(l,(d.saturating_sub(t)).clamp(0,86400000));
        let t=pruv_ev_clock().max(start); l.now=t;
        if l.error!=0 || l.event_kind!=0 || t>=d { return l; }
    }
}
fn pruv_ev_wait(mut l: pruv_Loop, ms: i64) -> pruv_Loop {
    l.last=-1; if l.error!=0 || !(-1..=86400000).contains(&ms){pruv_ev_fail(&mut l,1);return l;}
    l.event_slot=-1;l.event_kind=0; let deadline=if ms<0 {None}else{Some(::std::time::Instant::now()+::std::time::Duration::from_millis(ms as u64))};
    pruv_ev_direct_mixed(&mut l);
    loop {
        let sh=l.shared.clone(); let mut q=sh.state.lock().unwrap(); let now=::std::time::Instant::now(); let mut next=deadline; let mut event=None; let mut switch=false;
        for step in 1..=l.slots.len() {let i=(l.cursor+step)%l.slots.len();if l.public[i].failed{continue;}
            let mut kind=match &l.slots[i] {
                PruvEvResource::Free=>0,
                PruvEvResource::Timer(t)=>{next=Some(next.map_or(*t,|x|x.min(*t)));if *t<=now{4}else{0}},
                PruvEvResource::Listener(..)=>if !q[i].pending.is_empty(){2}else if q[i].err!=0 && !q[i].reported {5}else{0},
                _=>if q[i].bytes.iter().any(|b|!b.is_empty()){1}else if q[i].err!=0 && !q[i].reported {5}else if q[i].ended[0] && (l.public[i].kind==1 || q[i].ended[1]) && !q[i].reported {3}else{0},
            };
            // R-6l-5e: a direct process slot with nothing queued looks at its pipes (no wait)
            // (also with bytes queued: a stream the caller leaves unread keeps filling its queue up to the cap)
            if kind<=1 { if let PruvEvResource::Process(p)=&mut l.slots[i] { if pruv_ev_probe(p,&mut q[i],&mut switch) {kind=1;} else if q[i].bytes.iter().any(|b|!b.is_empty()){kind=1;}else if q[i].err!=0 && !q[i].reported {kind=5;}else if q[i].ended[0] && q[i].ended[1] && !q[i].reported {kind=3;} } }
            if kind!=0 {event=Some((i,kind));break;}
        }
        // a probe poll that failed: the direct slots go to their reader threads (outside the queue lock) and the loop looks again
        if switch { drop(q); pruv_ev_direct_threads(&mut l); continue; }
        if let Some((i,k))=event {l.cursor=i;l.event_slot=i as i64;l.event_kind=k;if k==3 {q[i].reported=true;} let err=q[i].err;drop(q);if k==5{pruv_ev_mark(&mut l,i,err);}if k==4{l.slots[i]=PruvEvResource::Free;l.public[i]=PruvEvPublic::default();}return l;}
        if deadline.map_or(false,|d|now>=d){return l;}
        // R-6l-5e: with direct pipes (and so no thread-fed slot) the wait is a poll on them until the deadline or the
        // next timer, not the condvar
        #[cfg(unix)]
        {
            let mut fds: Vec<pruv_ev_sys::PollFd>=Vec::new();
            for (i,s) in l.slots.iter().enumerate() { if l.public[i].failed {continue;} if let PruvEvResource::Process(p)=s { for (k,st) in [&p.outq,&p.errq].into_iter().enumerate() { if let Some(f)=pruv_ev_pipe_of(st) { if !q[i].ended[k] && q[i].err==0 { fds.push(pruv_ev_sys::PollFd { fd: ::std::os::unix::io::AsRawFd::as_raw_fd(f), events: pruv_ev_sys::POLLIN, revents: 0 }); } } } } }
            if !fds.is_empty() {
                drop(q);
                let ms=next.map_or(-1,|d| ((d.saturating_duration_since(now).as_micros()+999)/1000).min(i32::MAX as u128) as i32);
                // a poll that fails (not EINTR) is not retried at once: the direct slots start their reader threads
                // and the loop waits on the condvar from then on, as a thread-fed loop does
                let mut bad=false;
                //@hook poll_fail bad=true;
                if !bad { bad=unsafe { pruv_ev_sys::poll(fds.as_mut_ptr(),fds.len() as pruv_ev_sys::Nfds,ms) }<0 && ::std::io::Error::last_os_error().kind()!=::std::io::ErrorKind::Interrupted; }
                if bad { pruv_ev_direct_threads(&mut l); }
                continue;
            }
        }
        q=if let Some(d)=next {sh.cv.wait_timeout(q,d.saturating_duration_since(now)).unwrap().0}else{sh.cv.wait(q).unwrap()};drop(q);
    }
}
fn pruv_ev_read(mut l: pruv_Loop, slot: i64, stream: i64, max: i64, proc: bool) -> pruv_Loop {
    l.buf.clear();
    if !(1..=(1i64<<40)).contains(&max) { pruv_ev_fail(&mut l, 1); return l; }
    pruv_ev_read_queue(l, slot, stream, max.min(1048576) as usize, proc, None).0
}
fn pruv_ev_read_into(l: pruv_Loop, slot: i64, stream: i64, dst: &mut [u8], n: &mut i64, proc: bool) -> pruv_Loop {
    let (l, count) = pruv_ev_read_queue(l, slot, stream, dst.len(), proc, Some(dst));
    *n = count as i64;
    l
}
fn pruv_ev_read_queue(mut l: pruv_Loop, slot: i64, stream: i64, max: usize, proc: bool, dst: Option<&mut [u8]>) -> (pruv_Loop, usize) {
    l.last = -1;
    if !pruv_ev_valid(&l, slot, if proc { 3 } else { 1 }) || !(1..=2).contains(&stream) {
        pruv_ev_fail(&mut l, 1);
        return (l, 0);
    }
    let i = slot as usize;
    let k = (stream - 1) as usize;
    if l.public[i].failed { return (l, 0); }
    let sh = l.shared.clone();
    let mut q = sh.state.lock().unwrap();
    let bytes = &mut q[i].bytes[k];
    let n = max.min(bytes.len());
    if n > 0 {
        q[i].seen[k] = 0;
        let bytes = &mut q[i].bytes[k];
        if let Some(dst) = dst {
            bytes.copy_out(&mut dst[..n]);
        } else if bytes.off == 0 && bytes.chunks.front().map(Vec::len) == Some(n) {
            // The loop owns the destination, so a complete queued chunk can move intact.
            l.buf = bytes.take_front();
        } else {
            let start = l.buf.len();
            l.buf.resize(start + n, 0);
            bytes.copy_out(&mut l.buf[start..]);
        }
        sh.cv.notify_all();
    } else if bytes.is_empty() {
        // R-6l-5e: a direct pipe with nothing queued is read now, on the caller thread, straight into the caller's
        // buffer (ev_proc_read: into the loop buffer, at most one chunk); nothing ready gives 0 bytes, as an empty queue
        if q[i].err == 0 && !q[i].ended[k] {
            if let PruvEvResource::Process(p) = &mut l.slots[i] {
                let st = if k == 0 { &mut p.outq } else { &mut p.errq };
                // an empty destination still observes end of file (as the reader thread's queue did): the pipe is read
                // once into the queue (bytes stay queued for the next read), an end of file is published below
                if max == 0 && pruv_ev_pipe_of(st).is_some() { pruv_ev_pipe_fill(st, &mut q[i], k); }
                else if pruv_ev_pipe_of(st).is_some() {
                    q[i].seen[k] = 0;
                    let lim = max.min(PRUV_EV_READ_CAP);
                    let r = match dst {
                        Some(dst) => pruv_ev_pipe_read(st, &mut dst[..lim]),
                        None => {
                            let lim = lim.min(PRUV_EV_CHUNK);
                            l.buf.resize(lim, 0);
                            let r = pruv_ev_pipe_read(st, &mut l.buf[..lim]);
                            l.buf.truncate(match r { Ok(Some(m)) => m, _ => 0 });
                            r
                        }
                    };
                    match r {
                        Ok(Some(0)) => q[i].ended[k] = true,
                        Ok(Some(m)) => return (l, m),
                        Ok(None) => return (l, 0),
                        Err(()) => q[i].err = 7,
                    }
                }
            }
        }
        if q[i].err != 0 {
            let e = q[i].err;
            drop(q);
            pruv_ev_mark(&mut l, i, e);
            return (l, 0);
        }
        if q[i].ended[k] {
            // SD-LANG-37 (R-6n-2a): test-only `end_defer` hook: the first empty process read of each stream after the end
            // event returns zero bytes without publishing its end once (one bit per slot index and stream for all 4096 slots, per program run)
            //@hook end_defer { const Z: ::std::sync::atomic::AtomicU64 = ::std::sync::atomic::AtomicU64::new(0); static D: [::std::sync::atomic::AtomicU64; 128] = [Z; 128]; let x = i * 2 + k; let b = 1u64 << (x % 64); if proc && q[i].reported && !l.public[i].ends[k] && D[x / 64].fetch_or(b, ::std::sync::atomic::Ordering::SeqCst) & b == 0 { return (l, 0); } }
            l.public[i].ends[k] = true;
            l.public[i].eof = l.public[i].ends[0] && (!proc || l.public[i].ends[1]);
            if l.public[i].eof { q[i].reported = true; }
        }
    }
    (l, n)
}
fn pruv_ev_write(mut l: pruv_Loop, slot: i64, data: &[u8], action: i64) -> pruv_Loop {
    l.last=-1;let proc=action>=2; if !pruv_ev_valid(&l,slot,if proc{3}else{1}) || !l.public[slot as usize].open {pruv_ev_fail(&mut l,1);return l;}let i=slot as usize;let mut code=0;
    //@hook write if !proc {code=4;}
    //@hook write_timeout if !proc {code=5;}
    //@hook proc_io if proc {code=7;}
    if code==0 && proc && l.writers[i].is_some() {
        let job=l.writers[i].as_ref().unwrap().job.clone(); let (m,cv)=&*job; let mut j=m.lock().unwrap_or_else(|e| e.into_inner());
        if action==3 { j.stop=true; cv.notify_all(); } else if j.err { code=7; } else if !data.is_empty() { j.data=data.to_vec(); j.off=0; j.busy=true; cv.notify_all(); while j.busy && !j.err { j=cv.wait(j).unwrap_or_else(|e| e.into_inner()); } if j.err { code=7; } }
    } else if code==0 {
      // a write to a thread-read slot while another slot reads its pipes directly also reads those pipes as it waits
      let others=l.slots.iter().enumerate().any(|(j,s)| j!=i && !l.public[j].failed && matches!(s,PruvEvResource::Process(o) if pruv_ev_direct(o)));
      match &mut l.slots[i] {
        PruvEvResource::Socket(s,_)=>{let r=if action==1{s.shutdown(::std::net::Shutdown::Write)}else{::std::io::Write::write_all(s,data)};if let Err(e)=r{code=if action==0 && pruv_net_timed_out(&e){5}else{4};}},
        PruvEvResource::Process(p)=>{if action==3 {p.stdin=None;}else if pruv_ev_direct(p) || others {code=-1;}else if p.stdin.as_mut().map_or(true,|s|::std::io::Write::write_all(s,data).is_err()){code=7;}},_=>{}
    }}
    // R-6l-5e: a blocking stdin write on a direct slot also reads the slot's pipes while it waits for room
    #[cfg(unix)]
    if code==-1 { code=if pruv_ev_write_slot(&mut l,i,data,None)==0 {0} else {7}; } if code!=0{let eof=l.public[i].eof;pruv_ev_mark(&mut l,i,code);l.public[i].eof=eof;}else if action==1 || action==3 {l.public[i].open=false;}l
}
// R30/R31 (SD-LANG-23): on unix ev_proc_write_for writes the caller's borrowed bytes on the caller thread, as the hand
// does: the pipe is non-blocking for the call (its flags are restored after) and `poll(POLLOUT)` waits for room until
// the deadline. No copy of the request and no thread; a write that misses the deadline half-closes stdin at once, so
// nothing of the request outlives the call. Other targets keep the stdin writer thread above.
#[cfg(unix)]
mod pruv_ev_sys {
    #[repr(C)] pub struct PollFd { pub fd: i32, pub events: i16, pub revents: i16 }
    // nfds_t: unsigned long on Linux / Android and Solaris / illumos, unsigned int on the Apple and BSD targets
    #[cfg(any(target_os="linux",target_os="android",target_os="solaris",target_os="illumos"))] pub type Nfds = ::std::os::raw::c_ulong;
    #[cfg(not(any(target_os="linux",target_os="android",target_os="solaris",target_os="illumos")))] pub type Nfds = ::std::os::raw::c_uint;
    // the O_NONBLOCK bit of each unix target the direct paths claim (R-6l-5d, R-6l-5e); 0 = not claimed: that target
    // keeps the writer / reader threads. F_GETFL 3, F_SETFL 4 and the poll bits are the same on all of them
    #[cfg(all(any(target_os="linux",target_os="android"),not(any(target_arch="mips",target_arch="mips64",target_arch="mips32r6",target_arch="mips64r6",target_arch="sparc",target_arch="sparc64"))))] pub const O_NONBLOCK: i32 = 0o4000;
    #[cfg(all(any(target_os="linux",target_os="android"),any(target_arch="mips",target_arch="mips64",target_arch="mips32r6",target_arch="mips64r6")))] pub const O_NONBLOCK: i32 = 0o200;
    #[cfg(all(any(target_os="linux",target_os="android"),any(target_arch="sparc",target_arch="sparc64")))] pub const O_NONBLOCK: i32 = 0x4000;
    #[cfg(any(target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos",target_os="freebsd",target_os="netbsd",target_os="openbsd",target_os="dragonfly"))] pub const O_NONBLOCK: i32 = 4;
    #[cfg(any(target_os="solaris",target_os="illumos"))] pub const O_NONBLOCK: i32 = 0x80;
    #[cfg(not(any(target_os="linux",target_os="android",target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos",target_os="freebsd",target_os="netbsd",target_os="openbsd",target_os="dragonfly",target_os="solaris",target_os="illumos")))] pub const O_NONBLOCK: i32 = 0;
    pub const F_GETFL: i32 = 3; pub const F_SETFL: i32 = 4; pub const POLLIN: i16 = 1; pub const POLLOUT: i16 = 4; pub const POLLERR: i16 = 8; pub const POLLHUP: i16 = 0x10; pub const POLLNVAL: i16 = 0x20;
    // the blocking flag of a pipe read end the runtime owns alone: true = done (or already so)
    pub fn set_nonblocking(fd: i32, on: bool) -> bool {
        if O_NONBLOCK == 0 { return false; }
        loop {
            let fl = unsafe { fcntl(fd, F_GETFL) };
            if fl < 0 { if ::std::io::Error::last_os_error().kind() == ::std::io::ErrorKind::Interrupted { continue; } return false; }
            let want = if on { fl | O_NONBLOCK } else { fl & !O_NONBLOCK };
            if want == fl { return true; }
            if unsafe { fcntl(fd, F_SETFL, want) } >= 0 { return true; }
            if ::std::io::Error::last_os_error().kind() != ::std::io::ErrorKind::Interrupted { return false; }
        }
    }
    unsafe extern "C" { pub fn fcntl(fd: i32, cmd: i32, ...) -> i32; pub fn poll(fds: *mut PollFd, n: Nfds, timeout: i32) -> i32; pub fn read(fd: i32, buf: *mut ::std::ffi::c_void, n: usize) -> isize; }
}
// 0: all written, 1: write error, 2: deadline passed with bytes left
#[cfg(unix)]
// R-6l-5e: while the write waits for room, the slot's direct output pipes are polled too and read into the slot queue
// (up to the 1 MiB cap, as the reader thread would), so a child that answers as it reads is never stalled by the write
fn pruv_ev_write_direct(s: &mut ::std::process::ChildStdin, data: &[u8], deadline: Option<::std::time::Instant>, rd: &mut dyn FnMut(&mut Vec<pruv_ev_sys::PollFd>, bool)) -> u8 {
    use pruv_ev_sys::*;
    let fd=::std::os::unix::io::AsRawFd::as_raw_fd(s);
    let fl=unsafe { fcntl(fd,F_GETFL) };
    if fl<0 || (fl & O_NONBLOCK==0 && unsafe { fcntl(fd,F_SETFL,fl | O_NONBLOCK) }<0) { return 1; }
    let mut off=0usize; let mut r=0u8;
    //@hook write_for r=1;
    // the first write is always tried; every later one (after a partial write, EINTR or a poll return) only before
    // the deadline, so a write never succeeds past it
    let mut first=true;
    while r==0 && off<data.len() {
        if !first && deadline.map_or(false,|d| ::std::time::Instant::now()>=d) { r=2; break; }
        first=false;
        match ::std::io::Write::write(s,&data[off..]) {
            Ok(0)=>r=1, Ok(n)=>off+=n,
            Err(e) if e.kind()==::std::io::ErrorKind::Interrupted=>{},
            Err(e) if e.kind()==::std::io::ErrorKind::WouldBlock=>{
                let now=::std::time::Instant::now(); if deadline.map_or(false,|d| now>=d) { r=2; break; }
                let ms=deadline.map_or(-1,|d| (((d-now).as_micros()+999)/1000).min(i32::MAX as u128) as i32);
                let mut fds=vec![PollFd { fd, events: POLLOUT, revents: 0 }]; rd(&mut fds,false);
                let pr=unsafe { poll(fds.as_mut_ptr(),fds.len() as Nfds,ms) };
                if pr<0 && ::std::io::Error::last_os_error().kind()!=::std::io::ErrorKind::Interrupted { r=1; } else if pr>0 && fds.len()>1 { rd(&mut fds,true); }
            },
            Err(_)=>r=1,
        }
    }
    // a failed restore must not leave a non-blocking stdin behind: it counts as a write error (the caller half-closes)
    if fl & O_NONBLOCK==0 {
        loop { if unsafe { fcntl(fd,F_SETFL,fl) }>=0 { break; } if ::std::io::Error::last_os_error().kind()!=::std::io::ErrorKind::Interrupted { if r==0 { r=1; } break; } }
    }
    r
}
#[cfg(unix)]
fn pruv_ev_write_for(mut l: pruv_Loop, slot: i64, data: &[u8], ms: i64) -> pruv_Loop {
    if pruv_ev_sys::O_NONBLOCK == 0 { return pruv_ev_write_for_thread(l, slot, data, ms); }
    l.last=-1; if !pruv_ev_valid(&l,slot,3) || !l.public[slot as usize].open || !(0..=86400000).contains(&ms) {pruv_ev_fail(&mut l,1);return l;}
    let i=slot as usize; if data.is_empty() {return l;}
    let deadline=::std::time::Instant::now()+::std::time::Duration::from_millis(ms as u64);
    let r=pruv_ev_write_slot(&mut l,i,data,Some(deadline));
    if r!=0 { pruv_ev_half(&mut l,i); }
    //@hook queue_len pruv_hook_queued(&l);
    l
}
#[cfg(unix)]
fn pruv_ev_write_slot(l: &mut pruv_Loop, i: usize, data: &[u8], deadline: Option<::std::time::Instant>) -> u8 {
    let sh=l.shared.clone(); let public=&l.public;
    let (head,rest)=l.slots.split_at_mut(i);
    let Some((me,tail))=rest.split_first_mut() else { return 1 };
    match me {
        PruvEvResource::Process(p)=>{
            let pruv_Process { stdin, outq, errq, .. } = p;
            // the other direct process slots are read while the write waits too, as their reader threads would
            match stdin.as_mut() { Some(s)=>{ let mut rd=|fds: &mut Vec<pruv_ev_sys::PollFd>, after: bool| {
                let mut cur=1usize;
                pruv_ev_pipe_rd([&mut *outq,&mut *errq],&sh,i,fds,after,&mut cur);
                for (j,r) in head.iter_mut().enumerate().chain(tail.iter_mut().enumerate().map(|(t,r)| (i+1+t,r))) { if public[j].failed { continue; } if let PruvEvResource::Process(o)=r { pruv_ev_pipe_rd([&mut o.outq,&mut o.errq],&sh,j,fds,after,&mut cur); } }
            }; pruv_ev_write_direct(s,data,deadline,&mut rd) }, None=>1 }
        }
        _=>1
    }
}
// R28/R29 (SD-LANG-24, R-6l-5e): the direct receive path. On unix a process slot whose output pipes no reader thread
// reads (`PruvProcStream.pipe`) is read on the caller thread: ev_wait polls the pipes (POLLIN) until the deadline or the
// next timer, ev_proc_read_into reads the pipe straight into the caller's buffer, with no queue copy and no thread.
// The queue only takes bytes read to tell data from end of file on a hang-up, bytes of a stream ev_wait already reported
// ready twice that the caller did not read (and behind any queued bytes), and bytes read while ev_proc_wait_for or a stdin write
// waits (each up to the 1 MiB cap, as the reader thread did). A loop that also has a thread-fed slot (socket,
// listener, a process already read by its threads) starts the reader threads of its direct slots at the next ev_wait,
// so one condvar wait serves all slots again.
fn pruv_ev_pipe_of(st: &Option<PruvProcStream>) -> Option<&::std::fs::File> { st.as_ref().and_then(|q| q.pipe.as_ref()) }
fn pruv_ev_direct(p: &pruv_Process) -> bool { pruv_ev_pipe_of(&p.outq).is_some() || pruv_ev_pipe_of(&p.errq).is_some() }
// one non-blocking read of a direct pipe: Ok(Some(n)) bytes (0 = end of file), Ok(None) nothing now or no pipe,
// Err = read error. The pipe is released at end of file or on an error.
fn pruv_ev_pipe_read(st: &mut Option<PruvProcStream>, dst: &mut [u8]) -> Result<Option<usize>,()> {
    let Some(q)=st.as_mut() else { return Ok(None) };
    let Some(f)=q.pipe.as_ref() else { return Ok(None) };
    loop {
        match ::std::io::Read::read(&mut &*f, dst) {
            Ok(0) if !dst.is_empty()=>{ q.pipe=None; return Ok(Some(0)); }
            Ok(n)=>return Ok(Some(n)),
            Err(e) if e.kind()==::std::io::ErrorKind::Interrupted=>{},
            Err(e) if e.kind()==::std::io::ErrorKind::WouldBlock=>return Ok(None),
            Err(_)=>{ q.pipe=None; return Err(()); }
        }
    }
}
// one read of a direct pipe into the slot queue (at most one chunk, under the cap); false = nothing read now
fn pruv_ev_pipe_fill(st: &mut Option<PruvProcStream>, qi: &mut PruvEvQueue, k: usize) -> bool {
    if qi.ended[k] || qi.err!=0 || qi.bytes[k].len()>PRUV_EV_READ_CAP || pruv_ev_pipe_of(st).is_none() { return false; }
    // at the cap one more byte is read, so an end of file right at the cap is still seen (the reader thread reports it
    // with a full queue too); a small read is queued at its size (pruv_ev_chunk), not in a 64 KiB allocation
    // (the read goes to a stack buffer, so a read that finds nothing allocates nothing; the queue gets the bytes read)
    // (on unix the stack buffer is not zero-filled: the raw read writes it and only the n bytes read are copied out)
    let room=(PRUV_EV_READ_CAP-qi.bytes[k].len()).clamp(1,PRUV_EV_CHUNK);
    #[cfg(unix)]
    let mut b=::std::mem::MaybeUninit::<[u8; PRUV_EV_CHUNK]>::uninit();
    #[cfg(unix)]
    let r=pruv_ev_pipe_read_raw(st,b.as_mut_ptr() as *mut u8,room);
    #[cfg(not(unix))]
    let mut b=[0u8; PRUV_EV_CHUNK];
    #[cfg(not(unix))]
    let r=pruv_ev_pipe_read(st,&mut b[..room]);
    match r {
        Ok(Some(0))=>{ qi.ended[k]=true; true }
        // SAFETY (unix): the read initialised b[..n], n <= room <= PRUV_EV_CHUNK
        Ok(Some(n))=>{ qi.bytes[k].push(unsafe { ::std::slice::from_raw_parts(b.as_ptr() as *const u8,n) }.to_vec()); true }
        Ok(None)=>false,
        Err(())=>{ qi.err=7; true }
    }
}
// pruv_ev_pipe_read into an uninitialised buffer of len bytes (no zero-fill): the same results and pipe release
#[cfg(unix)]
fn pruv_ev_pipe_read_raw(st: &mut Option<PruvProcStream>, dst: *mut u8, len: usize) -> Result<Option<usize>,()> {
    let Some(q)=st.as_mut() else { return Ok(None) };
    let Some(f)=q.pipe.as_ref() else { return Ok(None) };
    let fd=::std::os::unix::io::AsRawFd::as_raw_fd(f);
    loop {
        let n=unsafe { pruv_ev_sys::read(fd,dst.cast(),len) };
        if n>0 { return Ok(Some(n as usize)); }
        if n==0 { q.pipe=None; return Ok(Some(0)); }
        match ::std::io::Error::last_os_error().kind() {
            ::std::io::ErrorKind::Interrupted=>{},
            ::std::io::ErrorKind::WouldBlock=>return Ok(None),
            _=>{ q.pipe=None; return Err(()); }
        }
    }
}
#[cfg(unix)]
// before the poll (after=false) a stream's fd is pushed; after it, the same calls in the same order walk the array with
// the cursor `cur` (fds[0] is the caller's own fd), so each stream finds its entry in O(1)
fn pruv_ev_pipe_rd(st: [&mut Option<PruvProcStream>;2], sh: &PruvEvShared, i: usize, fds: &mut Vec<pruv_ev_sys::PollFd>, after: bool, cur: &mut usize) {
    let mut q=sh.state.lock().unwrap();
    for (k,s) in st.into_iter().enumerate() {
        let Some(fd)=pruv_ev_pipe_of(s).map(|f| ::std::os::unix::io::AsRawFd::as_raw_fd(f)) else { continue };
        if !after { if !q[i].ended[k] && q[i].err==0 && q[i].bytes[k].len()<=PRUV_EV_READ_CAP { fds.push(pruv_ev_sys::PollFd { fd, events: pruv_ev_sys::POLLIN, revents: 0 }); } }
        else if *cur<fds.len() && fds[*cur].fd==fd { let r=fds[*cur].revents; *cur+=1; if r!=0 && pruv_ev_pipe_fill(s,&mut q[i],k) { sh.cv.notify_all(); } }
    }
}
// ev_wait's look at a direct process slot: a poll with no wait. A readable pipe (writer still open) is reported as data
// without reading it the first time; a hang-up (or error) is read once into the queue to tell data from end of file
#[cfg(unix)]
fn pruv_ev_probe(p: &mut pruv_Process, qi: &mut PruvEvQueue, switch: &mut bool) -> bool {
    use pruv_ev_sys::*;
    let mut fds=[PollFd { fd: -1, events: POLLIN, revents: 0 }, PollFd { fd: -1, events: POLLIN, revents: 0 }];
    let mut ks=[0usize;2]; let mut n=0usize;
    for k in 0..2 { if !qi.ended[k] && qi.err==0 && qi.bytes[k].len()<=PRUV_EV_READ_CAP { if let Some(f)=pruv_ev_pipe_of(if k==0 {&p.outq} else {&p.errq}) { fds[n].fd=::std::os::unix::io::AsRawFd::as_raw_fd(f); ks[n]=k; n+=1; } } }
    if n==0 { return false; }
    let mut bad=false;
    //@hook poll_fail bad=true;
    let pr=if bad { -1 } else { unsafe { poll(fds.as_mut_ptr(),n as Nfds,0) } };
    // a poll that fails (not EINTR) has ev_wait switch the direct slots to their reader threads (also for ev_wait(0))
    if pr<0 && (bad || ::std::io::Error::last_os_error().kind()!=::std::io::ErrorKind::Interrupted) { *switch=true; return false; }
    if pr<=0 { return false; }
    let mut ready=false;
    for j in 0..n {
        let r=fds[j].revents; let k=ks[j]; if r==0 { continue; }
        // a stream already reported ready twice with no read since (a caller may poll once more before it reads), or
        // with bytes queued ahead, is not being read directly: its bytes go to the queue (up to the cap, as the reader
        // thread did), so its writer is not held at the pipe size
        if r & (POLLHUP|POLLERR|POLLNVAL)!=0 || r & POLLIN==0 || qi.seen[k]>=2 || !qi.bytes[k].is_empty() { pruv_ev_pipe_fill(if k==0 {&mut p.outq} else {&mut p.errq},qi,k); }
        else { qi.seen[k]+=1; ready=true; }
    }
    ready
}
#[cfg(not(unix))]
fn pruv_ev_probe(p: &mut pruv_Process, qi: &mut PruvEvQueue, switch: &mut bool) -> bool { false }
// R-6l-5e: a loop with a thread-fed slot starts the reader threads of its direct slots (attached to their slot queues)
fn pruv_ev_direct_mixed(l: &mut pruv_Loop) {
    let threaded=|q: &Option<PruvProcStream>| q.as_ref().map_or(false,|q| q.pipe.is_none() && q.join.as_ref().map_or(false,|h| !h.is_finished()));
    let mut fed=false; let mut direct=false;
    for s in &l.slots { match s { PruvEvResource::Socket(..) | PruvEvResource::Listener(..)=>fed=true, PruvEvResource::Process(p)=>{ if threaded(&p.outq) || threaded(&p.errq) { fed=true; } if pruv_ev_direct(p) { direct=true; } }, _=>{} } }
    if fed && direct { pruv_ev_direct_threads(l); }
}
// start the reader threads of every direct process slot; a slot whose thread cannot start gets setup error 2
fn pruv_ev_direct_threads(l: &mut pruv_Loop) {
    for i in 0..l.slots.len() {
        let mut skip=false;
        //@hook direct_spawn_fail skip=true;
        // the hook fails the start as a failed spawn does: the pipe and the thread's sender are dropped
        // (a slot with no direct pipe starts nothing and does not fail, as pruv_proc_start)
        let ok=match &mut l.slots[i] { PruvEvResource::Process(p) if skip=>{ let mut had=false; for q in [&mut p.outq,&mut p.errq].into_iter().flatten() { if q.pipe.take().is_some() { had=true; drop(PruvEvTx {route:q.rx.route.clone(),discard:q.discard.clone()}); } } !had }, PruvEvResource::Process(p)=>{ let a=p.outq.as_mut().map_or(true,|q| pruv_proc_start(q)); let b=p.errq.as_mut().map_or(true,|q| pruv_proc_start(q)); a && b }, _=>true };
        // reported as a slot error event (kind 5) by the next wait, as a reader thread's own error is
        // (the dropped sender of a thread that did not start records the read error 7 first: the setup error replaces it)
        if !ok && !l.public[i].failed { let mut q=l.shared.state.lock().unwrap(); if q[i].err==0 || q[i].err==7 { q[i].err=2; } l.shared.cv.notify_all(); }
    }
}
// R-6l-5g (SD-LANG-36): on windows ev_proc_write_for writes the caller's borrowed bytes on the caller thread too, as the
// hand does (`write_all` on the caller thread, no writer thread). std opens the runtime's end of a piped stdin with
// FILE_FLAG_OVERLAPPED, so each WriteFile is overlapped: the call waits on its event until the deadline; a write still
// pending then is cancelled (CancelIoEx) and always waited out (GetOverlappedResult) before the bytes are released, and
// the caller half-closes stdin. No copy of the request and no thread. The output pipes keep their reader threads (the
// hand reads with a thread on every target), so the child is never stalled by a full output pipe while the write waits.
#[cfg(windows)]
mod pruv_ev_win {
    pub type H = *mut ::std::ffi::c_void;
    #[repr(C)] pub struct Overlapped { pub internal: usize, pub internal_high: usize, pub offset: u32, pub offset_high: u32, pub event: H }
    pub const ERROR_IO_PENDING: u32 = 997; pub const WAIT_OBJECT_0: u32 = 0; pub const WAIT_TIMEOUT: u32 = 258; pub const INFINITE: u32 = 0xFFFF_FFFF;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn WriteFile(h: H, buf: *const u8, n: u32, done: *mut u32, ov: *mut Overlapped) -> i32;
        pub fn CreateEventW(attr: *mut ::std::ffi::c_void, manual: i32, initial: i32, name: *const u16) -> H;
        pub fn WaitForSingleObject(h: H, ms: u32) -> u32;
        pub fn CancelIoEx(h: H, ov: *mut Overlapped) -> i32;
        pub fn GetOverlappedResult(h: H, ov: *mut Overlapped, done: *mut u32, wait: i32) -> i32;
        pub fn CloseHandle(h: H) -> i32;
        pub fn GetLastError() -> u32;
    }
}
// 0: all written, 1: write error, 2: deadline passed with bytes left
#[cfg(windows)]
fn pruv_ev_write_direct(s: &mut ::std::process::ChildStdin, data: &[u8], deadline: ::std::time::Instant) -> u8 {
    use pruv_ev_win::*;
    let h=::std::os::windows::io::AsRawHandle::as_raw_handle(s) as H;
    let ev=unsafe { CreateEventW(::std::ptr::null_mut(),1,0,::std::ptr::null()) };
    if ev.is_null() { return 1; }
    let mut off=0usize; let mut r=0u8;
    //@hook write_for r=1;
    // the first write is always tried; every later one only before the deadline, so a write never succeeds past it
    let mut first=true;
    while r==0 && off<data.len() {
        let now=::std::time::Instant::now();
        if !first && now>=deadline { r=2; break; }
        first=false;
        let n=(data.len()-off).min(1<<30) as u32;
        let mut ov=Overlapped { internal: 0, internal_high: 0, offset: 0, offset_high: 0, event: ev };
        let mut done=0u32;
        if unsafe { WriteFile(h,data[off..].as_ptr(),n,&mut done,&mut ov) }==0 {
            if unsafe { GetLastError() }!=ERROR_IO_PENDING { r=1; break; }
            // the wait is measured from after the WriteFile call, so it never runs past the absolute deadline
            let left=deadline.saturating_duration_since(::std::time::Instant::now());
            let ms=((left.as_nanos()+999_999)/1_000_000).min((INFINITE-1) as u128) as u32;
            let w=unsafe { WaitForSingleObject(ev,ms) };
            if w!=WAIT_OBJECT_0 { unsafe { CancelIoEx(h,&mut ov); } }
            // the pending write is waited out in every case: `ov` and the borrowed bytes stay alive until it ends
            let ok=unsafe { GetOverlappedResult(h,&mut ov,&mut done,1) }!=0;
            off+=done as usize;
            // a missed deadline is 2 even when the cancelled write finished meanwhile (stdin is half-closed, as on
            // unix); a failed wait is a write error
            if w==WAIT_TIMEOUT { r=2; break; }
            if w!=WAIT_OBJECT_0 || !ok { r=1; break; }
        } else { off+=done as usize; }
        if done==0 && r==0 && off<data.len() { r=1; }
    }
    unsafe { CloseHandle(ev); }
    r
}
#[cfg(windows)]
fn pruv_ev_write_for(mut l: pruv_Loop, slot: i64, data: &[u8], ms: i64) -> pruv_Loop {
    l.last=-1; if !pruv_ev_valid(&l,slot,3) || !l.public[slot as usize].open || !(0..=86400000).contains(&ms) {pruv_ev_fail(&mut l,1);return l;}
    let i=slot as usize; if data.is_empty() {return l;}
    let deadline=::std::time::Instant::now()+::std::time::Duration::from_millis(ms as u64);
    let r=match &mut l.slots[i] { PruvEvResource::Process(p)=>match p.stdin.as_mut() { Some(s)=>pruv_ev_write_direct(s,data,deadline), None=>1 }, _=>1 };
    if r!=0 { pruv_ev_half(&mut l,i); }
    //@hook queue_len pruv_hook_queued(&l);
    l
}
#[cfg(not(any(unix,windows)))]
fn pruv_ev_write_for(l: pruv_Loop, slot: i64, data: &[u8], ms: i64) -> pruv_Loop { pruv_ev_write_for_thread(l, slot, data, ms) }
// the stdin writer thread path: targets without the direct write (neither unix nor windows, or a unix target with no
// claimed O_NONBLOCK)
#[allow(dead_code)]
fn pruv_ev_write_for_thread(mut l: pruv_Loop, slot: i64, data: &[u8], ms: i64) -> pruv_Loop {
    l.last=-1; if !pruv_ev_valid(&l,slot,3) || !l.public[slot as usize].open || !(0..=86400000).contains(&ms) {pruv_ev_fail(&mut l,1);return l;}
    let i=slot as usize; if data.is_empty() {return l;}
    let mut ok=pruv_ev_writer_start(&mut l,i); let mut timed=false;
    if ok {
        let job=l.writers[i].as_ref().unwrap().job.clone(); let (m,cv)=&*job; let mut j=m.lock().unwrap_or_else(|e| e.into_inner());
        if j.err { ok=false; } else {
            j.data=data.to_vec(); j.off=0; j.busy=true; cv.notify_all();
            let deadline=::std::time::Instant::now()+::std::time::Duration::from_millis(ms as u64);
            loop { if j.err {ok=false;break;} if !j.busy {break;} let now=::std::time::Instant::now(); if now>=deadline {ok=false;timed=true;j.stop=true;j.data=Vec::new();cv.notify_all();break;} j=cv.wait_timeout(j,deadline-now).unwrap_or_else(|e| e.into_inner()).0; }
        }
    }
    if !ok { pruv_ev_half(&mut l,i); }
    // a writer still blocked after the deadline is left to end on its own: a later finish (also `ev_proc_wait_for(.., 0)`)
    // does not grant it the R33 grace (R-6l-5b); one that already ended by then still reports a panic (code 8)
    if timed { if let Some(w)=l.writers[i].as_mut() { w.left=true; } }
    //@hook writer_left_panic if timed { if let Some(h)=l.writers[i].as_ref().and_then(|w| w.h.as_ref()) { while !h.is_finished() { ::std::thread::yield_now(); } } }
    //@hook queue_len pruv_hook_queued(&l);
    l
}
fn pruv_ev_wait_for(mut l: pruv_Loop, slot: i64, ms: i64) -> pruv_Loop {
    l.last=-1; if !pruv_ev_valid(&l,slot,3) || !(0..=86400000).contains(&ms) {pruv_ev_fail(&mut l,1);return l;}
    // SD21-G1: stdin stays open while waiting (hand: `try_wait` with stdin open); it closes on an explicit close or when
    // the slot ends below (a child that waits for stdin end before exiting keeps running until the deadline)
    let i=slot as usize;
    if l.public[i].failed { pruv_ev_end(&mut l,i,true); return l; }
    // test-only ordering: the loop's earliest timer (and any due within 1 s of it) expires and the waited child exits before
    // this wait looks at them, so an exit and that timer land in the same wait (SD-LANG-27 transport tests; up to 5 s for the exit)
    //@hook exit_timer { let t0=::std::time::Instant::now(); let first=l.slots.iter().filter_map(|s| if let PruvEvResource::Timer(d)=s { Some(*d) } else { None }).min(); if let Some(m)=first { for s in l.slots.iter_mut() { if let PruvEvResource::Timer(d)=s { if *d<=m+::std::time::Duration::from_secs(1) { *d=t0; } } } } while t0.elapsed()<::std::time::Duration::from_secs(5) && match &mut l.slots[i] { PruvEvResource::Process(p)=>!pruv_proc_poll(p).unwrap_or(true), _=>false } { ::std::thread::sleep(::std::time::Duration::from_millis(1)); } }
    let deadline=::std::time::Instant::now()+::std::time::Duration::from_millis(ms as u64); let mut step: u64=1;
    loop {
        let exited=match &mut l.slots[i] { PruvEvResource::Process(p)=>pruv_proc_poll(p).unwrap_or(true), _=>true };
        let sh=l.shared.clone(); let mut q=sh.state.lock().unwrap();
        // R-6l-5e: the direct pipes of every process slot are read into their slot queues here (up to the cap), as
        // their reader threads would, so no other slot's child is held at the pipe size while this one is waited for
        let mut fds: Vec<i32>=Vec::new();
        for j in 0..l.slots.len() { if l.public[j].failed { continue; } if let PruvEvResource::Process(p)=&mut l.slots[j] { for k in 0..2 { let st=if k==0 {&mut p.outq} else {&mut p.errq}; if j==i { while pruv_ev_pipe_fill(st,&mut q[j],k) {} } else { pruv_ev_pipe_fill(st,&mut q[j],k); } if q[j].err==0 && !q[j].ended[k] && q[j].bytes[k].len()<=PRUV_EV_READ_CAP { if let Some(f)=pruv_ev_pipe_of(st) { #[cfg(unix)] fds.push(::std::os::unix::io::AsRawFd::as_raw_fd(f)); } } } } }
        if exited && (q[i].err!=0 || (q[i].ended[0] && q[i].ended[1])) { drop(q); pruv_ev_end(&mut l,i,true); return l; }
        let now=::std::time::Instant::now(); if now>=deadline { return l; }
        let wait=::std::time::Duration::from_millis(step).min(deadline-now); step=(step*2).min(10);
        #[cfg(unix)]
        if !fds.is_empty() {
            drop(q); let mut p: Vec<pruv_ev_sys::PollFd>=fds.iter().map(|&fd| pruv_ev_sys::PollFd { fd, events: pruv_ev_sys::POLLIN, revents: 0 }).collect();
            // a poll that fails (not EINTR) waits out the slice instead of returning at once (no busy retry)
            let mut bad=false;
            //@hook poll_fail bad=true;
            if !bad { bad=unsafe { pruv_ev_sys::poll(p.as_mut_ptr(),p.len() as pruv_ev_sys::Nfds,((wait.as_micros()+999)/1000) as i32) }<0 && ::std::io::Error::last_os_error().kind()!=::std::io::ErrorKind::Interrupted; }
            if bad { ::std::thread::sleep(wait); }
            continue;
        }
        let q=sh.cv.wait_timeout(q,wait).unwrap().0; drop(q);
    }
}
fn pruv_ev_accept(mut l: pruv_Loop, slot: i64) -> pruv_Loop {l.last=-1;if !pruv_ev_valid(&l,slot,2) || pruv_ev_free(&l).is_none(){pruv_ev_fail(&mut l,1);return l;}let i=slot as usize;if l.public[i].failed{return l;}let sh=l.shared.clone();let mut q=sh.state.lock().unwrap();let s=q[i].pending.pop_front();let err=q[i].err;sh.cv.notify_all();drop(q);if let Some(s)=s {return pruv_ev_socket(l,pruv_Socket{stream:Some(s),error:0,write_open:true,eof:false,buf:Vec::new()});}if err!=0{pruv_ev_mark(&mut l,i,err);}l}
fn pruv_ev_end(l: &mut pruv_Loop, i: usize, wait: bool) {
    let accepting={let mut q=l.shared.state.lock().unwrap();q[i].closing=true;l.shared.cv.notify_all();q[i].accepting};
    let mut code=0;
    match ::std::mem::replace(&mut l.slots[i],PruvEvResource::Free) {
        PruvEvResource::Socket(s,h)=>{let _=s.shutdown(::std::net::Shutdown::Both);if h.map_or(false,|h|h.join().is_err()){code=3;}},
        PruvEvResource::Listener(mut a,h,own)=>{if a.ip().is_unspecified(){a.set_ip(if a.is_ipv4(){"127.0.0.1".parse().unwrap()}else{"::1".parse().unwrap()});}if accepting && ::std::net::TcpStream::connect_timeout(&a,::std::time::Duration::from_secs(1)).is_err(){code=2;}else if h.map_or(false,|h|h.join().is_err()){code=6;}drop(own);},
        PruvEvResource::Process(mut p)=>{pruv_ev_writer_stop(l,i);let w=l.writers[i].take();let kill=!wait || l.public[i].failed;
            // R-6l-5e: a blocking wait for a running child has the other direct slots read by their reader threads meanwhile
            if !kill && !pruv_proc_poll(&mut p).unwrap_or(true) { pruv_ev_direct_threads(l); }let r=pruv_proc_finish(p,kill);match r {Ok(n)=>if wait{l.exit=n;},Err(_)=>{code=8;if wait{l.exit=0;}}}
            // R33: a writer still blocked on a pipe a descendant holds past the grace is left to end on its own
            if let Some(mut w)=w {if let Some(h)=w.h.take() {let until=::std::time::Instant::now()+::std::time::Duration::from_millis(if w.left {0} else {PRUV_PROC_GRACE_MS});
                //@hook slow_writer_end PRUV_HOOK_ENDING.store(true,::std::sync::atomic::Ordering::SeqCst);
                let (m,cv)=&*w.job; let mut j=m.lock().unwrap_or_else(|e| e.into_inner());
                while !j.done { let now=::std::time::Instant::now(); if now>=until {break;} j=cv.wait_timeout(j,until-now).unwrap_or_else(|e| e.into_inner()).0; }
                let done=j.done; drop(j); if done && h.join().is_err(){code=8;}}}
            //@hook reap code=8;
        },_=>{}
    }
    l.public[i]=PruvEvPublic::default();l.shared.state.lock().unwrap()[i]=PruvEvQueue::default();if code!=0{pruv_ev_remember(l,code);if code==2 {pruv_ev_fail(l,2);}}
    //@hook queue_len if wait { pruv_hook_queued(l); }
}
fn pruv_ev_remove(mut l: pruv_Loop, slot: i64, wait: bool) -> pruv_Loop {l.last=-1;if !pruv_ev_valid(&l,slot,if wait{3}else{0}) || l.public[slot as usize].kind==0 {pruv_ev_fail(&mut l,1);return l;}pruv_ev_end(&mut l,slot as usize,wait);l}
fn pruv_ev_close(mut l: pruv_Loop) -> Result<i64,i64> {let n=pruv_ev_count(&l);for i in 0..l.slots.len(){if l.public[i].kind!=0{pruv_ev_end(&mut l,i,false);}}if l.first_err!=0 {Err(l.first_err)}else{Ok(n)}}
impl Drop for pruv_Loop {fn drop(&mut self){for i in 0..self.slots.len(){if self.public[i].kind!=0{pruv_ev_end(self,i,false);}}}}
fn pruv_ev_post(op:&str, s:&PruvEvSnapshot, r:&pruv_Loop, slot:i64)->bool {
    if !pruv_ev_wf(r) || r.public.len()!=s.public.len(){return false;}
    if op=="ev_refresh" {
        return (s.now..=(1i64 << 62)).contains(&r.now)
            && r.error==s.error && r.last==s.last
            && r.event_slot==s.event_slot && r.event_kind==s.event_kind
            && r.exit==s.exit && r.buf==s.buf
            && s.public.iter().zip(&r.public).all(|(a,b)| a.kind==b.kind && a.open==b.open && a.eof==b.eof);
    }
    if r.error!=0{return r.last == -1 && r.event_slot == -1 && r.event_kind == 0 && r.buf.is_empty();}
    let wait=op=="ev_wait" || op=="ev_wait_until";
    if if op=="ev_wait_until" {r.now<s.now} else {r.now!=s.now} {return false;}
    if !wait && (r.event_slot!=s.event_slot || r.event_kind!=s.event_kind){return false;}
    if op!="ev_proc_wait" && op!="ev_proc_wait_for" && r.exit!=s.exit{return false;}
    if op!="ev_read" && op!="ev_proc_read" && r.buf!=s.buf{return false;}
    if !op.starts_with("ev_add_") && op!="ev_accept" && r.last != -1{return false;}
    let changed=if op.starts_with("ev_add_") || op=="ev_accept" {r.last}else if wait{if r.event_kind==4 || r.event_kind==5{r.event_slot}else{-1}}else{slot};
    for (i,(a,b)) in s.public.iter().zip(&r.public).enumerate(){if i as i64!=changed && (a.kind!=b.kind || a.open!=b.open || a.eof!=b.eof){return false;}}
    true
}

// The route mutex serializes collector attachment only; attached bytes and readiness use the loop mutex.
// Before attachment, standalone proc operations retain their unbounded collector semantics.
type PruvEvRoute = ::std::sync::Arc<::std::sync::Mutex<(::std::sync::Arc<PruvEvShared>,usize,usize,bool)>>;
struct PruvEvRx { route: PruvEvRoute }
struct PruvEvTx { route: PruvEvRoute, discard: ::std::sync::Arc<::std::sync::atomic::AtomicBool> }
impl PruvEvTx {
    fn send(&self, mut msg: Result<Option<Vec<u8>>, ()>) {
        loop {
            let route = self.route.lock().unwrap();
            let (sh, i, k, attached) = &*route;
            let sh = sh.clone();
            let mut q = sh.state.lock().unwrap();
            match &mut msg {
                Ok(Some(bytes)) => {
                    if self.discard.load(::std::sync::atomic::Ordering::SeqCst) || q[*i].closing { return; }
                    // A batch larger than the room left under the cap queues the part that fits (so the queue reaches the
                    // cap, as the direct read and the socket reader do) and keeps the rest in the reader until there is room.
                    if *attached && q[*i].bytes[*k].len() + bytes.len() > PRUV_EV_READ_CAP {
                        let room = PRUV_EV_READ_CAP.saturating_sub(q[*i].bytes[*k].len());
                        if room > 0 {
                            let rest = bytes.split_off(room);
                            // test hook: the length of the first remainder kept back by a split
                            //@hook queue_len { let _ = PRUV_HOOK_SPLIT.compare_exchange(usize::MAX, rest.len(), ::std::sync::atomic::Ordering::SeqCst, ::std::sync::atomic::Ordering::SeqCst); }
                            q[*i].bytes[*k].push(::std::mem::replace(bytes, rest)); sh.cv.notify_all();
                        }
                        drop(route);
                        drop(sh.cv.wait_timeout(q, ::std::time::Duration::from_millis(10)).unwrap());
                        continue;
                    }
                    q[*i].bytes[*k].push(::std::mem::take(bytes));
                }
                Ok(None) => q[*i].ended[*k] = true,
                // the first error of a slot stays (a setup error 2 is not replaced by a later read error)
                Err(()) => if q[*i].err == 0 { q[*i].err = 7; },
            }
            sh.cv.notify_all();
            return;
        }
    }
}
impl Drop for PruvEvTx {
    fn drop(&mut self) {
        let route = self.route.lock().unwrap();
        let (sh, i, k, _) = &*route;
        let mut q = sh.state.lock().unwrap();
        if !q[*i].ended[*k] && q[*i].err == 0 {
            q[*i].err = 7;
            sh.cv.notify_all();
        }
    }
}
impl PruvEvRx {
    fn attach(&mut self, target: ::std::sync::Arc<PruvEvShared>, slot: usize, stream: usize) {
        let mut route=self.route.lock().unwrap();let (sh,i,k,_)=&*route;let mut old=sh.state.lock().unwrap();let mut q=target.state.lock().unwrap();
        q[slot].bytes[stream]=::std::mem::take(&mut old[*i].bytes[*k]);q[slot].ended[stream]=old[*i].ended[*k];if old[*i].err!=0{q[slot].err=7;}drop(q);drop(old);
        *route=(target.clone(),slot,stream,true);target.cv.notify_all();
    }
    // the reader thread is left running: its later messages go to a private queue, never to a reused loop slot
    fn detach(&self) { let mut route=self.route.lock().unwrap(); *route=(pruv_ev_new(1).shared.clone(),0,0,false); }
    fn recv_until(&self, until: ::std::time::Instant) -> Result<Option<PruvProcMsg>,()> {
        loop {let route=self.route.lock().unwrap();let (shared,i,k,_)=&*route;let sh=shared.clone();let mut q=sh.state.lock().unwrap();
            if !q[*i].bytes[*k].is_empty(){q[*i].bytes[*k].clear();sh.cv.notify_all();return Ok(Some(PruvProcMsg::Chunk(Vec::new())));}
            if q[*i].err!=0{return Ok(Some(PruvProcMsg::Err));}if q[*i].ended[*k]{return Ok(Some(PruvProcMsg::Eof));}
            let now=::std::time::Instant::now(); if now>=until {return Ok(None);}
            let sh=sh.clone();drop(route);q=sh.cv.wait_timeout(q,until-now).unwrap().0;drop(q);
        }
    }
    fn recv(&self) -> Result<PruvProcMsg,()> {
        loop {let route=self.route.lock().unwrap();let (shared,i,k,attached)=&*route;let sh=shared.clone();let mut q=sh.state.lock().unwrap();
            if !q[*i].bytes[*k].is_empty(){let b=q[*i].bytes[*k].take_front();sh.cv.notify_all();return Ok(PruvProcMsg::Chunk(b));}
            if q[*i].err!=0{return Ok(PruvProcMsg::Err);}if q[*i].ended[*k]{return Ok(PruvProcMsg::Eof);}
            let sh=sh.clone();drop(route);q=sh.cv.wait(q).unwrap();drop(q);
        }
    }
}
#[derive(Clone)]
struct PruvEvSnapshot { public: Vec<PruvEvPublic>, error:i64, last:i64, event_slot:i64, event_kind:i64, buf:Vec<u8>, exit:i64, now:i64 }
fn pruv_ev_snapshot(l:&pruv_Loop)->PruvEvSnapshot {PruvEvSnapshot{public:l.public.clone(),error:l.error,last:l.last,event_slot:l.event_slot,event_kind:l.event_kind,buf:l.buf.clone(),exit:l.exit,now:l.now}}
fn pruv_ev_wf(l:&pruv_Loop)->bool {(0..=2).contains(&l.error) && l.slots.len()>=1 && l.slots.len()<=4096 && l.last>=-1 && l.last<(l.slots.len() as i64) && l.event_slot>=-1 && l.event_slot<(l.slots.len() as i64) && (0..=5).contains(&l.event_kind) && (l.event_slot == -1)==(l.event_kind==0) && l.now>=0 && l.public.iter().all(|p| (0..=4).contains(&p.kind) && (!p.open && !p.eof || p.kind==1 || p.kind==3))}
fn pruv_cev_slot(l:&pruv_Loop,i:i128)->usize {if i<0 || i>=l.public.len() as i128 {pruv_ud("loop slot out of range");}i as usize}
"###;
pub const ASYNC_PROC_PRELUDE: &str = r###"#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
struct pruv_ProcessArgs { args: pruv_ArgStorage }
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
enum PruvProcMsg { Chunk(::std::vec::Vec<u8>), Eof, Err }
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
struct PruvProcStream {
    rx: PruvEvRx,
    rest: ::std::vec::Vec<u8>,
    off: usize,
    done: bool,
    failed: bool,
    join: ::std::option::Option<::std::thread::JoinHandle<()>>,
    discard: ::std::sync::Arc<::std::sync::atomic::AtomicBool>,
    // R28/R29 (SD-LANG-24, R-6l-5e): on unix the pipe read end is kept here and no reader thread runs until one is
    // needed; a loop slot reads it on the caller thread (direct), other uses start the reader (`pruv_proc_start`)
    pipe: ::std::option::Option<::std::fs::File>,
    stream: i64,
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
pub(crate) struct pruv_Process {
    session: ::std::option::Option<::std::boxed::Box<pruv_interactive::Session>>,
    tree: ::std::option::Option<pruv_tree::Tree>,
    child: ::std::option::Option<::std::process::Child>,
    stdin: ::std::option::Option<::std::process::ChildStdin>,
    outq: ::std::option::Option<PruvProcStream>,
    errq: ::std::option::Option<PruvProcStream>,
    error: i64,
    stdin_open: bool,
    stdout_eof: bool,
    stderr_eof: bool,
    stdout_buf: ::std::vec::Vec<u8>,
    stderr_buf: ::std::vec::Vec<u8>,
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
impl ::std::ops::Drop for pruv_Process {
    fn drop(&mut self) {
        // defensive only (must-consume is the contract): an unconsumed handle still kills and reaps its direct child
        self.stdin = None;
        if let Some(mut c) = self.child.take() {
            if let Some(tree) = &self.tree { let _ = tree.kill(&mut c); }
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(unix)]
fn pruv_proc_sigpipe() {
    unsafe extern "C" { fn signal(signum: i32, handler: usize) -> usize; }
    static PRUV_PROC_ONCE: ::std::sync::Once = ::std::sync::Once::new();
    // a write to a closed pipe is the error 4, never a SIGPIPE death of the Pruv process (SIGPIPE = 13, SIG_IGN = 1)
    PRUV_PROC_ONCE.call_once(|| { unsafe { signal(13, 1); } });
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(not(unix))]
fn pruv_proc_sigpipe() {}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(windows)]
fn pruv_proc_batch(program: &str) -> bool {
    // Windows drops trailing dots and spaces from a file name, so x.bat. and x.bat followed by a space name it too
    let path = program.trim_end_matches(['.', ' ']).as_bytes();
    let ext = &path[path.len().saturating_sub(4)..];
    ext.eq_ignore_ascii_case(b".bat") || ext.eq_ignore_ascii_case(b".cmd")
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(not(windows))]
fn pruv_proc_batch(program: &str) -> bool { false }
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(unix)]
fn pruv_proc_status(st: ::std::process::ExitStatus) -> i64 {
    match st.code() {
        Some(c) => c as i64,
        None => match ::std::os::unix::process::ExitStatusExt::signal(&st) { Some(s) => -(s as i64), None => -1 },
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(not(unix))]
fn pruv_proc_status(st: ::std::process::ExitStatus) -> i64 {
    match st.code() { Some(c) => (c as u32) as i64, None => -1 }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_failed(code: i64) -> pruv_Process {
    pruv_Process { session: None, tree: None, child: None, stdin: None, outq: None, errq: None, error: code, stdin_open: false, stdout_eof: false, stderr_eof: false, stdout_buf: ::std::vec::Vec::new(), stderr_buf: ::std::vec::Vec::new() }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_fail(p: &mut pruv_Process, code: i64) {
    if let Some(s) = &mut p.session { s.close_stdin(); }
    // the first published error is kept; an update failure closes stdin and empties the public state
    if p.error == 0 { p.error = code; }
    p.stdin = None;
    p.stdin_open = false;
    p.stdout_buf = ::std::vec::Vec::new();
    p.stderr_buf = ::std::vec::Vec::new();
    p.stdout_eof = false;
    p.stderr_eof = false;
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_reader<R: ::std::io::Read>(mut r: R, tx: PruvEvTx, stream: i64) {
    let mut buf: ::std::vec::Vec<u8> = vec![0u8; PRUV_EV_CHUNK];
    // test hook: fixed 3000-byte batches (reads until 3000 bytes or end of file), so the batch that reaches the 1 MiB
    // queue cap is split (1048576 = 349 * 3000 + 1576: 1576 bytes queued, 1424 kept back; R-6l-5f) whatever the load
    //@async_hook queue_len { let mut buf=[0u8; 3000]; loop { let mut n=0; while n<buf.len() { match ::std::io::Read::read(&mut r,&mut buf[n..]) { Ok(0)=>break, Ok(m)=>n+=m, Err(e) if e.kind()==::std::io::ErrorKind::Interrupted=>{}, Err(_)=>{ tx.send(Err(())); return; } } } if n>0 { tx.send(Ok(Some(buf[..n].to_vec()))); } if n<buf.len() { tx.send(Ok(None)); return; } } }
    //@hook read1 if stream == 1 { tx.send(Err(())); while let Ok(n) = ::std::io::Read::read(&mut r, &mut buf) { if n == 0 { break; } } return; }
    //@hook read2 if stream == 2 { tx.send(Err(())); while let Ok(n) = ::std::io::Read::read(&mut r, &mut buf) { if n == 0 { break; } } return; }
    //@async_hook proc_io { tx.send(Err(())); return; }
    loop {
        match ::std::io::Read::read(&mut r, &mut buf) {
            Ok(0) => { tx.send(Ok(None)); return; }
            Ok(n) => { let c = pruv_ev_chunk(&mut buf, n); tx.send(Ok(Some(c))) }
            Err(e) => {
                if e.kind() == ::std::io::ErrorKind::Interrupted { continue; }
                tx.send(Err(()));
                return;
            }
        }
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(not(unix))]
fn pruv_proc_collector<R: ::std::io::Read + Send + 'static>(r: R, stream: i64) -> ::std::option::Option<PruvProcStream> {
    let discard = ::std::sync::Arc::new(::std::sync::atomic::AtomicBool::new(false));
    let shared=pruv_ev_new(1).shared.clone();
    let route=::std::sync::Arc::new(::std::sync::Mutex::new((shared,0,0,false)));
    let rx=PruvEvRx {route:route.clone()};
    let tx=PruvEvTx {route,discard:discard.clone()};
    let join = match ::std::thread::Builder::new().spawn(move || { let _guard=PruvEvThread::new(); pruv_proc_reader(r, tx, stream) }) {
        Ok(h) => h,
        Err(_) => return None,
    };
    Some(PruvProcStream { rx, rest: ::std::vec::Vec::new(), off: 0, done: false, failed: false, join: Some(join), discard, pipe: None, stream })
}
// R-6l-5e: on unix the stream keeps the pipe; the reader thread starts only when a use needs one
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(unix)]
fn pruv_proc_collector<R: Into<::std::os::unix::io::OwnedFd>>(r: R, stream: i64) -> ::std::option::Option<PruvProcStream> {
    let discard = ::std::sync::Arc::new(::std::sync::atomic::AtomicBool::new(false));
    let shared=pruv_ev_new(1).shared.clone();
    let route=::std::sync::Arc::new(::std::sync::Mutex::new((shared,0,0,false)));
    let pipe=::std::fs::File::from(r.into());
    let mut q=PruvProcStream { rx: PruvEvRx {route}, rest: ::std::vec::Vec::new(), off: 0, done: false, failed: false, join: None, discard, pipe: Some(pipe), stream };
    // a target with no claimed O_NONBLOCK has no direct read: its reader starts at once, as before
    if (pruv_ev_sys::O_NONBLOCK == 0 || pruv_proc_hooked(stream)) && !pruv_proc_start(&mut q) { return None; }
    Some(q)
}
// the test hooks that fail a stream's reader: such a stream always runs its reader thread (the hook is in the reader)
#[allow(dead_code)]
fn pruv_proc_hooked(stream: i64) -> bool {
    //@hook read1 if stream == 1 { return true; }
    //@hook read2 if stream == 2 { return true; }
    //@async_hook proc_io { return true; }
    false
}
// start the reader thread of a stream that still holds its pipe (blocking again); its messages go to the stream's
// route (a private queue, or the loop slot it is attached to). false = the thread did not start (the dropped sender
// records the read error 7 on the route)
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_start(q: &mut PruvProcStream) -> bool {
    let Some(f) = q.pipe.take() else { return true };
    let tx=PruvEvTx {route:q.rx.route.clone(),discard:q.discard.clone()};
    // HW2-3: a pipe left non-blocking would make the blocking reader fail at random; a failed restore is the read
    // error 7 (dropping the sender records it), not a silently non-blocking reader. It returns true: false means a
    // thread that could not start, which a loop slot reports as setup error 2 in place of the 7
    #[cfg(unix)]
    {
        if pruv_ev_sys::O_NONBLOCK != 0 && !pruv_ev_sys::set_nonblocking(::std::os::unix::io::AsRawFd::as_raw_fd(&f), false) {
            drop(tx);
            return true;
        }
    }
    let stream=q.stream;
    match ::std::thread::Builder::new().spawn(move || { let _guard=PruvEvThread::new(); pruv_proc_reader(f, tx, stream) }) {
        Ok(h) => { q.join = Some(h); true }
        Err(_) => false,
    }
}
// R33: how long finish waits, after reaping the direct child, for its outputs to end before it leaves them to a descendant
#[allow(dead_code)]
const PRUV_PROC_GRACE_MS: u64 = 50;
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn(program: &str, args: &pruv_ProcessArgs, cwd: &str) -> pruv_Process {
    pruv_proc_spawn_in(program, args, cwd, &pruv_ArgStorage::EMPTY, &pruv_ArgStorage::EMPTY, false)
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn_quiet(program: &str, args: &pruv_ProcessArgs, cwd: &str) -> pruv_Process {
    pruv_proc_spawn_in(program, args, cwd, &pruv_ArgStorage::EMPTY, &pruv_ArgStorage::EMPTY, true)
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn_env(program: &str, args: &pruv_ProcessArgs, cwd: &str, names: &pruv_ProcessArgs, values: &pruv_ProcessArgs) -> pruv_Process {
    pruv_proc_spawn_in(program, args, cwd, &names.args, &values.args, false)
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn_env_quiet(program: &str, args: &pruv_ProcessArgs, cwd: &str, names: &pruv_ProcessArgs, values: &pruv_ProcessArgs) -> pruv_Process {
    pruv_proc_spawn_in(program, args, cwd, &names.args, &values.args, true)
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn_in(program: &str, args: &pruv_ProcessArgs, cwd: &str, names: &pruv_ArgStorage, values: &pruv_ArgStorage, quiet: bool) -> pruv_Process {
    pruv_proc_sigpipe();
    let mut cmd = match pruv_proc_command(program, args.args.iter(), cwd, names, values) {
        Ok(c) => c,
        Err(e) => return pruv_proc_failed(e),
    };
    cmd.stdin(::std::process::Stdio::piped());
    cmd.stdout(::std::process::Stdio::piped());
    // L-gaps 14 (4.4v-SN): a quiet spawn hands the child's stderr to the null device
    cmd.stderr(if quiet { ::std::process::Stdio::null() } else { ::std::process::Stdio::piped() });
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => return pruv_proc_failed(2),
    };
    let stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let mut outq: ::std::option::Option<PruvProcStream> = None;
    let mut errq: ::std::option::Option<PruvProcStream> = None;
    let mut bad: bool = stdin.is_none() || stdout.is_none() || (stderr.is_none() && !quiet);
    //@hook setup bad = true;
    if !bad {
        outq = match stdout { Some(r) => pruv_proc_collector(r, 1), None => None };
        // a quiet child has no stderr pipe: stream 2 is at end of file at once, with no reader thread (SD-LANG-18, R27)
        errq = match stderr { Some(r) => pruv_proc_collector(r, 2), None => None };
        bad = outq.is_none() || (!quiet && errq.is_none());
        //@hook setup_late bad = true;
    }
    if bad {
        // setup failed after the spawn: release stdin, kill and reap the direct child, stop and join the started readers
        drop(stdin);
        let _ = child.kill();
        let _ = child.wait();
        let until = ::std::time::Instant::now() + ::std::time::Duration::from_millis(PRUV_PROC_GRACE_MS);
        if let Some(q) = outq.take() { pruv_proc_discard(&q); let _ = pruv_proc_finish_stream(q, until); }
        if let Some(q) = errq.take() { pruv_proc_discard(&q); let _ = pruv_proc_finish_stream(q, until); }
        return pruv_proc_failed(2);
    }
    pruv_Process { session: None, tree: None, child: Some(child), stdin, outq, errq, error: 0, stdin_open: true, stdout_eof: false, stderr_eof: false, stdout_buf: ::std::vec::Vec::new(), stderr_buf: ::std::vec::Vec::new() }
}
// a standalone (not loop) use reads both outputs with their reader threads, so neither pipe stalls the child
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_start_all(p: &mut pruv_Process) {
    if let Some(q) = p.outq.as_mut() { pruv_proc_start(q); }
    if let Some(q) = p.errq.as_mut() { pruv_proc_start(q); }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_take(q: &mut PruvProcStream, max: usize) -> ::std::option::Option<::std::vec::Vec<u8>> {
    // at most max bytes of the queue; blocks until bytes, EOF or an error; None = the stream failed
    loop {
        if q.off < q.rest.len() {
            let end: usize = q.off + ::std::cmp::min(q.rest.len() - q.off, max);
            let out: ::std::vec::Vec<u8> = q.rest[q.off..end].to_vec();
            q.off = end;
            if q.off == q.rest.len() {
                q.rest.clear();
                q.off = 0;
            }
            return Some(out);
        }
        if q.done {
            return Some(::std::vec::Vec::new());
        }
        if q.failed {
            return None;
        }
        match q.rx.recv() {
            Ok(PruvProcMsg::Chunk(c)) => { q.rest = c; q.off = 0; }
            Ok(PruvProcMsg::Eof) => { q.done = true; }
            Ok(PruvProcMsg::Err) | Err(_) => { q.failed = true; }
        }
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_collect(q: &mut PruvProcStream, out: &mut ::std::vec::Vec<u8>) -> bool {
    // everything not yet delivered, up to EOF; false = the stream failed
    loop {
        if q.off < q.rest.len() {
            out.extend_from_slice(&q.rest[q.off..]);
            q.rest.clear();
            q.off = 0;
        }
        if q.done {
            return true;
        }
        if q.failed {
            return false;
        }
        match q.rx.recv() {
            Ok(PruvProcMsg::Chunk(c)) => { q.rest = c; q.off = 0; }
            Ok(PruvProcMsg::Eof) => { q.done = true; }
            Ok(PruvProcMsg::Err) | Err(_) => { q.failed = true; }
        }
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_discard(q: &PruvProcStream) {
    q.discard.store(true, ::std::sync::atomic::Ordering::SeqCst);
}
// R-6l-5e: the rest of a pipe no reader thread ever read, after the direct child is reaped: read and dropped on the
// caller thread until end of file or `until`; one still open then is held by a descendant and is left to a discard
// thread that ends on its own (R-6l-5). false = a read error
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(unix)]
fn pruv_proc_drain(f: ::std::fs::File, until: ::std::time::Instant) -> bool {
    use pruv_ev_sys::*;
    let fd = ::std::os::unix::io::AsRawFd::as_raw_fd(&f);
    if set_nonblocking(fd, true) {
        let mut buf = [0u8; 16384]; // discarded bytes: a stack buffer, no heap
        loop {
            let r = ::std::io::Read::read(&mut &f, &mut buf);
            //@async_hook drain_busy let r = match r { Err(e) if e.kind() == ::std::io::ErrorKind::WouldBlock => Ok(1), r => r };
            // a descendant that keeps writing, or reads cut short by signals, do not hold the caller past `until`
            let late = ::std::time::Instant::now() >= until;
            match r {
                Ok(0) => return true,
                Ok(_) => { if late { break; } }
                Err(e) if e.kind() == ::std::io::ErrorKind::Interrupted => { if late { break; } }
                Err(e) if e.kind() == ::std::io::ErrorKind::WouldBlock => {
                    let now = ::std::time::Instant::now(); if now >= until { break; }
                    let ms = ((until - now).as_micros() + 999) / 1000;
                    let mut p = PollFd { fd, events: POLLIN, revents: 0 };
                    unsafe { poll(&mut p, 1, ms.min(i32::MAX as u128) as i32) };
                }
                Err(_) => return false,
            }
        }
        let _ = set_nonblocking(fd, false);
    }
    // a discard thread that cannot start is reported (the stream fails), not dropped silently
    let r = ::std::thread::Builder::new().spawn(move || {
        let _guard = PruvEvThread::new();
        let mut buf = [0u8; 16384]; // discarded bytes: a stack buffer, no heap
        loop { match ::std::io::Read::read(&mut &f, &mut buf) { Ok(0) => break, Ok(_) => {}, Err(e) if e.kind() == ::std::io::ErrorKind::Interrupted => {}, Err(_) => break } }
    });
    r.is_ok()
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_finish_stream(mut q: PruvProcStream, until: ::std::time::Instant) -> bool {
    // discard the rest of a stream up to EOF, then join its reader thread; false = the stream failed. The direct
    // child is reaped already: a stream still open at `until` is held by a descendant, so its reader thread is left
    // to end on its own (discarding) and the stream counts as ended (SD-LANG-18 R33, R-6l-5)
    let mut ok: bool = true;
    // a direct stream (R-6l-5e) may have its end or error in the loop queue it is attached to
    while q.pipe.is_some() && !q.done && !q.failed {
        match q.rx.recv_until(::std::time::Instant::now()) {
            Ok(Some(PruvProcMsg::Chunk(_))) => {}
            Ok(Some(PruvProcMsg::Eof)) => { q.done = true; }
            Ok(Some(PruvProcMsg::Err)) | Err(_) => { q.failed = true; }
            Ok(None) => break,
        }
    }
    if q.done { q.pipe = None; } else if q.failed { q.pipe = None; return false; }
    #[cfg(unix)]
    if let Some(f) = q.pipe.take() { return pruv_proc_drain(f, until); }
    loop {
        if q.done { break; }
        if q.failed { ok = false; break; }
        match q.rx.recv_until(until) {
            Ok(Some(PruvProcMsg::Chunk(_))) => {}
            Ok(Some(PruvProcMsg::Eof)) => { q.done = true; }
            Ok(Some(PruvProcMsg::Err)) | Err(_) => { q.failed = true; }
            Ok(None) => { q.rx.detach(); q.join = None; return ok; }
        }
    }
    if let Some(h) = q.join.take() {
        // the slot error is shared by both streams: a stream that reports another stream's failure may still be
        // held open by a descendant, so its reader is joined only once it has ended, else left as above
        if q.done || h.is_finished() { if h.join().is_err() { ok = false; } } else { q.rx.detach(); }
    }
    ok
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_write(mut p: pruv_Process, data: &[u8]) -> pruv_Process {
    if p.error != 0 { return p; }
    // the readers drain both outputs while the write blocks (a child that answers as it reads keeps going)
    pruv_proc_start_all(&mut p);
    if let Some(s) = &mut p.session {
        let mut rest = data;
        while !rest.is_empty() {
            match s.write(rest, true) {
                Ok(0) | Err(_) => { pruv_proc_fail(&mut p, 4); break; }
                Ok(n) => rest = &rest[n..],
            }
        }
        return p;
    }
    let ok: bool = match p.stdin.as_mut() {
        Some(w) => ::std::io::Write::write_all(w, data).is_ok(),
        None => false,
    };
    if !ok { pruv_proc_fail(&mut p, 4); }
    p
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_close(mut p: pruv_Process) -> pruv_Process {
    if p.error != 0 { return p; }
    if let Some(s) = &mut p.session {
        s.close_stdin();
        p.stdin_open = false;
        return p;
    }
    let mut bad: bool = p.stdin.is_none();
    //@hook close bad = true;
    p.stdin = None;
    p.stdin_open = false;
    if bad { pruv_proc_fail(&mut p, 4); }
    p
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_read(mut p: pruv_Process, stream: i64, max: i64) -> pruv_Process {
    if stream != 1 && stream != 2 { pruv_g6_repr("stream"); }
    if max <= 0 || max > (1i64 << 40) { pruv_g6_repr("max"); }
    if p.error != 0 { return p; }
    pruv_proc_start_all(&mut p);
    let lim: usize = ::std::cmp::min(max as u64, usize::MAX as u64) as usize;
    let got: ::std::option::Option<::std::vec::Vec<u8>> = if let Some(s) = &mut p.session {
        let mut chunk = vec![0; lim.min(65536)];
        s.read(stream, &mut chunk, true).ok().map(|n| { chunk.truncate(n); chunk })
    } else {
        let q = if stream == 1 { p.outq.as_mut() } else { p.errq.as_mut() };
        // After successful setup, a missing collector denotes the null device.
        match q { Some(q) => pruv_proc_take(q, lim), None => Some(::std::vec::Vec::new()) }
    };
    match got {
        Some(chunk) => {
            let eof: bool = chunk.is_empty();
            if stream == 1 { p.stdout_buf = chunk; p.stdout_eof = eof; } else { p.stderr_buf = chunk; p.stderr_eof = eof; }
        }
        None => { pruv_proc_fail(&mut p, 3); }
    }
    p
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_read_all(mut p: pruv_Process) -> pruv_Process {
    if p.error != 0 { return p; }
    pruv_proc_start_all(&mut p);
    let mut ok: bool = true;
    let mut a: ::std::vec::Vec<u8> = ::std::vec::Vec::new();
    let mut b: ::std::vec::Vec<u8> = ::std::vec::Vec::new();
    if let Some(s) = &mut p.session {
        match s.drain(false) {
            Ok((out, err)) => { a = out; b = err; }
            Err(_) => ok = false,
        }
    }
    // fixed publication order: stdout, then stderr (both are always drained to EOF)
    if let Some(q) = p.outq.as_mut() { if !pruv_proc_collect(q, &mut a) { ok = false; } }
    if let Some(q) = p.errq.as_mut() { if !pruv_proc_collect(q, &mut b) { ok = false; } }
    if ok {
        p.stdout_buf = a;
        p.stderr_buf = b;
        p.stdout_eof = true;
        p.stderr_eof = true;
    } else {
        pruv_proc_fail(&mut p, 3);
    }
    p
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_finish(mut p: pruv_Process, kill: bool) -> ::std::result::Result<i64, i64> {
    if let Some(mut s) = p.session.take() {
        let status = s.finish(kill);
        return if p.error != 0 { Err(p.error) } else { status };
    }
    // wait / kill: release stdin, (kill,) reap the direct child, discard the rest of both outputs and join the readers
    p.stdin = None;
    p.stdin_open = false;
    let mut code: i64 = 0;
    let mut op_err: i64 = 0;
    // both collectors stop queueing before the wait, so output the child writes meanwhile is not held in memory
    if let Some(q) = p.outq.as_ref() { pruv_proc_discard(q); }
    if let Some(q) = p.errq.as_ref() { pruv_proc_discard(q); }
    // R-6l-5e: a wait (no kill) on a child whose output no reader drains yet starts the readers first, so a child
    // blocked on a full pipe still ends; a kill drains on this thread after the reap (`pruv_proc_drain`)
    if !kill { pruv_proc_start_all(&mut p); }
    if let Some(mut c) = p.child.take() {
        let mut kbad: bool = false;
        if kill {
            // Signal the group before reaping its leader. A successful poll has
            // already relinquished the Unix group id and cleared the Tree.
            if let Some(tree) = &p.tree { kbad = tree.kill(&mut c).is_err(); }
            let exited: bool = match c.try_wait() { Ok(Some(_)) => true, _ => false };
            if !exited {
                if c.kill().is_err() {
                    // the child may have exited between the check and the request: that race is not a failure
                    kbad |= match c.try_wait() { Ok(Some(_)) => false, _ => true };
                }
            }
            //@hook kill kbad = true;
        }
        let mut st = c.wait();
        //@hook wait st = Err(::std::io::Error::new(::std::io::ErrorKind::Other, "pruv test wait fault"));
        match st {
            Ok(s) => { code = pruv_proc_status(s); if kbad { op_err = 6; } }
            Err(_) => { op_err = if kbad { 6 } else { 5 }; }
        }
    }
    let mut cbad: bool = false;
    let until = ::std::time::Instant::now() + ::std::time::Duration::from_millis(PRUV_PROC_GRACE_MS);
    if let Some(q) = p.outq.take() { if !pruv_proc_finish_stream(q, until) { cbad = true; } }
    if let Some(q) = p.errq.take() { if !pruv_proc_finish_stream(q, until) { cbad = true; } }
    let err: i64 = if p.error != 0 { p.error } else if op_err != 0 { op_err } else if cbad { 3 } else { 0 };
    if err != 0 { Err(err) } else { Ok(code) }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_buf(p: &pruv_Process, stream: i64) -> &::std::vec::Vec<u8> {
    if stream == 1 { &p.stdout_buf } else if stream == 2 { &p.stderr_buf } else { pruv_g6_repr("stream") }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_wf(p: &pruv_Process) -> bool {
    p.error >= 0 && p.error <= 6 && (p.error == 0 || (!p.stdin_open && p.stdout_buf.is_empty() && p.stderr_buf.is_empty() && !p.stdout_eof && !p.stderr_eof))
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_cproc_buf(p: &pruv_Process, stream: i128) -> &::std::vec::Vec<u8> {
    if stream == 1 { &p.stdout_buf } else if stream == 2 { &p.stderr_buf } else { pruv_ud("process stream outside 1..2") }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_cproc_eof(p: &pruv_Process, stream: i128) -> bool {
    if stream == 1 { p.stdout_eof } else if stream == 2 { p.stderr_eof } else { pruv_ud("process stream outside 1..2") }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_cproc_byte(p: &pruv_Process, stream: i128, i: i128) -> i128 {
    let b = pruv_cproc_buf(p, stream);
    if i >= 0 && i < (b.len() as i128) { b[i as usize] as i128 } else { pruv_ud("process byte index out of range") }
}
"###;
pub fn async_filter(src: &str, hook: &str, prefix: &str) -> String {
    src.split('\n')
        .filter_map(|line| {
            let stripped = line.trim_start();
            if let Some(rest) = stripped.strip_prefix(&format!("{} ", prefix)) {
                let (name, code) = rest.split_once(' ')?;
                if name == hook {
                    Some(format!("{}{}", &line[..line.len() - stripped.len()], code))
                } else {
                    None
                }
            } else {
                Some(line.to_string())
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
pub fn async_prelude(hook: &str) -> String {
    async_filter(ASYNC_PRELUDE, hook, "//@hook")
}
pub fn async_proc_prelude(proc_hook: &str, hook: &str) -> String {
    async_filter(
        &async_filter(ASYNC_PROC_PRELUDE, proc_hook, "//@hook"),
        hook,
        "//@async_hook",
    ) + "\n"
        + PROC_COMMAND
        + PROC_LAUNCH
        + include_str!("proc_tree.rs")
        + include_str!("proc_interactive.rs")
}

/// P9: a type alias right side the Rust module can name as written: no user type with type arguments or parameters.
fn alias_printable(g: &GType) -> bool {
    // scalars, fixed arrays of scalars and tuples of these: their Rust spelling is the same at every use and
    // carries no lifetime; buffers, str, views, Option/Result and user types print only expanded (row P9a-2)
    if let Some((e, _)) = g.fixed_parts() {
        return alias_printable(e);
    }
    if let Some(cs) = crate::gtype::tuple_components(&g.name) {
        return cs.iter().all(|c| alias_printable(&GType::from_key(c)));
    }
    g.owner.is_none()
        && g.args.is_empty()
        && (g.name == "bool" || crate::intwidth::of(&g.name).is_some())
}

/// P9: an alias item lives in `mod pruv_impl` next to the runtime prelude, which spells std prelude names unqualified
/// (`impl Drop`, `F: FnOnce() + Send`, `Default::default()`) and has no `use` items, so an item must not take a name
/// of the Rust 2021 prelude, a common std type, or a generated `Pruv..` name.
fn alias_name_free(name: &str) -> bool {
    const STD_NAMES: &[&str] = &[
        // the Rust 2021 prelude (types and traits)
        "Copy",
        "Send",
        "Sized",
        "Sync",
        "Unpin",
        "Drop",
        "Fn",
        "FnMut",
        "FnOnce",
        "Box",
        "ToOwned",
        "Clone",
        "PartialEq",
        "PartialOrd",
        "Eq",
        "Ord",
        "AsRef",
        "AsMut",
        "Into",
        "From",
        "Default",
        "Iterator",
        "Extend",
        "IntoIterator",
        "DoubleEndedIterator",
        "ExactSizeIterator",
        "Option",
        "Result",
        "String",
        "ToString",
        "Vec",
        "TryFrom",
        "TryInto",
        "FromIterator",
        // std names the generated code may spell, and `Self`
        "HashMap",
        "HashSet",
        "BTreeMap",
        "Rc",
        "Arc",
        "Cell",
        "RefCell",
        "Ordering",
        "Self",
    ];
    !name.starts_with("Pruv") && !STD_NAMES.contains(&name)
}

/// P9a-5: the Rust pattern of a value `match` arm (as a statement match arm prints it).
fn value_arm_pattern(a: &crate::ast::ValueArm) -> String {
    let name = match &a.enum_name {
        None => a.ctor.clone(),
        Some(en) => format!("{}::{}", en, a.ctor),
    };
    if a.binders.is_empty() && a.enum_name.is_none() && a.ctor == "Ok" {
        "Ok(())".to_string()
    } else if a.binders.is_empty() {
        name
    } else {
        format!("{}({})", name, a.binders.join(", "))
    }
}

/// P16: the key `root.f..` of a binding or field-path place (empty for other expressions).
fn place_key(e: &Expr) -> String {
    match e {
        Expr::Var(v) => v.name.clone(),
        Expr::FieldAccess(f) => {
            let b = place_key(&f.base);
            if b.is_empty() {
                b
            } else {
                format!("{b}.{}", f.field)
            }
        }
        _ => String::new(),
    }
}

/// R-6g8-2b: a `char`-typed expression
fn is_char_key(ty: Option<&str>) -> bool {
    ty == Some("char")
}
