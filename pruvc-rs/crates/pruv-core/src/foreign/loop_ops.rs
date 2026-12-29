//! The Loop operations of SPEC 6n that extend the first slice (R-6n-3 and later) and the Unix socket
//! operations of 6m. All are checked and proved; those without a runtime yet give runtime_missing.

use super::*;

/// Operations of the Loop. A program may still define a function of the same name (also in a module
/// program, so that code written before these names existed keeps working).
const EV_OPS: [&str; 10] = [
    "ev_write_some",
    "ev_proc_write_some",
    "ev_interest",
    "ev_watch_exit",
    "ev_add_stop",
    "ev_resolve",
    "ev_connect",
    "ev_add_signals",
    "ev_proc_resize",
    "ev_peer_uid",
];
const UNIX_OPS: [&str; 2] = ["net_listen_unix", "net_connect_unix"];
/// The operations after which a wait may report the event codes 6 to 8 or a slot may have kind 5.
const EVENT_OPS: [&str; 4] = ["ev_interest", "ev_watch_exit", "ev_add_stop", "ev_connect"];

pub fn is_loop_op(name: &str) -> bool {
    EV_OPS.contains(&name)
}

pub(super) fn is_added(name: &str) -> bool {
    is_loop_op(name) || UNIX_OPS.contains(&name)
}

/// The first call (line, col, name) of one of `names` that does not mean a function of the program.
fn first_call(prog: &Program, names: &[&str]) -> Option<(i64, i64, String)> {
    let own: HashSet<&str> = prog.functions.iter().map(|f| f.name.as_str()).collect();
    let mut found = None;
    for f in &prog.functions {
        crate::foreign_shim::walk_stmts(&f.body, &mut |node| {
            if let crate::foreign_shim::Node::Expr(Expr::Call(c)) = node {
                if names.contains(&c.name.as_str()) && !own.contains(c.name.as_str()) {
                    found.get_or_insert((c.line, c.col, c.name.clone()));
                }
            }
        });
    }
    found
}

/// Some call is one of these operations; a program's own function of such a name is not.
pub fn calls_added(prog: &Program, names: &[&str]) -> bool {
    first_call(prog, names).is_some()
}

/// The program can see the added event codes and slot kind, which changes the Loop facts of every function.
pub fn loop_events_used(prog: &Program) -> bool {
    first_call(prog, &EVENT_OPS).is_some()
}

/// A Unix listener has no port, so `ok` no longer says that a Listener has one.
pub fn unix_listen_used(prog: &Program) -> bool {
    first_call(prog, &UNIX_OPS[..1]).is_some()
}

/// What the two facts above add to a proof cache or function cache key; empty for other programs. It walks the
/// whole program, so a caller computes it once.
pub fn proof_key_lines(prog: &Program) -> String {
    let mut lines = String::new();
    if loop_events_used(prog) {
        lines.push_str("loop events\n");
    }
    if unix_listen_used(prog) {
        lines.push_str("unix listeners\n");
    }
    lines
}

/// Code generation refuses an operation that has no runtime (both backends; the proof has already run).
pub fn runtime_missing_error(prog: &Program) -> Option<PruvError> {
    let names = [
        "ev_watch_exit",
        "ev_add_stop",
        "ev_resolve",
        "ev_connect",
        "ev_add_signals",
        "ev_proc_resize",
    ];
    let (line, col, name) = first_call(prog, &names)?;
    Some(PruvError::new(
        "codegen",
        line,
        col,
        "runtime_missing",
        format!("this compiler has no runtime for {name} yet"),
        "do not use this operation in a program that has to be built",
    ))
}

/// The catalog rows kept in files of their own.
pub(super) fn split_catalog(name: &str) -> Option<CatFn> {
    super::net::catalog(name).or_else(|| catalog(name))
}

/// A builtin name a function of a module program may not take. The added Loop operations are left free, so that
/// programs written before these names existed keep working.
pub fn reserved_in_modules(name: &str) -> bool {
    super::is_catalog(name) && !super::shadowable_catalog(name) && !is_loop_op(name)
}

fn catalog(name: &str) -> Option<CatFn> {
    let int = |n| p(n, GType::i64(), false);
    let flag = |n| p(n, GType::bool(), false);
    let l = || p("l", loop_t(), true);
    let data = || p("data", GType::array_u8(), false);
    let (params, ret, effects): (Vec<CatParam>, GType, &[&str]) = match name {
        "ev_write_some" | "ev_proc_write_some" => (
            vec![
                l(),
                int("slot"),
                data(),
                int("start"),
                inout("n", GType::i64()),
            ],
            loop_t(),
            if name == "ev_write_some" {
                &["async", "net", "alloc"]
            } else {
                &["async", "proc", "alloc"]
            },
        ),
        "ev_interest" => (
            vec![l(), int("slot"), flag("read"), flag("write")],
            loop_t(),
            &["async"],
        ),
        "ev_watch_exit" => (vec![l(), int("slot")], loop_t(), &["async", "proc"]),
        "ev_add_stop" => (
            vec![l(), p("flag", GType::new("Cancel", vec![]), false)],
            loop_t(),
            &["async", "alloc"],
        ),
        "ev_resolve" => (
            vec![l(), p("host", GType::str(), false)],
            loop_t(),
            &["async", "net", "alloc"],
        ),
        "ev_connect" => (
            vec![l(), p("ip", GType::str(), false), int("port")],
            loop_t(),
            &["async", "net", "alloc"],
        ),
        "ev_add_signals" => (vec![l(), int("set")], loop_t(), &["async", "proc", "alloc"]),
        "ev_proc_resize" => (
            vec![
                l(),
                int("slot"),
                int("cols"),
                int("rows"),
                inout("ok", GType::bool()),
            ],
            loop_t(),
            &["async", "proc"],
        ),
        "ev_peer_uid" => (
            vec![p("l", loop_t(), false), int("slot")],
            GType::i64(),
            &["async"],
        ),
        "net_listen_unix" => (
            vec![p("path", GType::str(), false), int("mode")],
            listener_t(),
            &["net", "fs", "alloc"],
        ),
        "net_connect_unix" => (
            vec![p("path", GType::str(), false)],
            socket_t(),
            &["net", "alloc"],
        ),
        _ => return None,
    };
    Some(CatFn {
        requires: vec![],
        ensures: vec![],
        params,
        ret,
        effects: effects.iter().map(|e| e.to_string()).collect(),
        tparams: vec![],
    })
}
