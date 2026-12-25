use super::*;
use crate::ast::Expr;
use crate::foreign_shim::{walk_stmts, Node};

// Follow helper calls too, without changing how unrelated state entries run.
pub(super) fn readers(program: &Program) -> HashSet<String> {
    let mut readers = HashSet::new();
    if !program.types.iter().any(|d| d.name() == "LiveProcess") {
        return readers;
    }
    let mut callers = HashMap::<String, Vec<&str>>::new();
    for f in &program.functions {
        walk_stmts(&f.body, &mut |node| {
            if let Node::Expr(Expr::Call(c)) = node {
                callers.entry(c.name.clone()).or_default().push(&f.name);
            }
        });
    }
    let mut work = vec!["proc_live_read"];
    while let Some(entry) = work.pop() {
        if let Some(names) = callers.remove(entry) {
            for name in names {
                if readers.insert(name.to_string()) {
                    work.push(name);
                }
            }
        }
    }
    readers
}

impl Emitter<'_> {
    pub(super) fn cooperative_submit(
        &mut self,
        serial: bool,
        (state, output): (bool, bool),
        name: &str,
    ) -> (String, &'static str) {
        if !serial {
            return ("pruv_async::start(env, ".into(), "");
        }
        if self.live_readers.contains(name) {
            self.emitted.insert("#live".into());
            // A private key per export retains the ordinary serial entry's FIFO.
            // Node waits for libuv tasks before invoking environment cleanup hooks.
            let watch = match (state, output) {
                (true, _) => "hold.1",
                (false, true) => "hold.0",
                (false, false) => "hold",
            };
            return (format!("pruv_async::live(env, \"live:{name}\", watch.flag.clone(), |hold| {watch}.discard(), "), "");
        }
        self.emitted.insert("#proc_state".into());
        (
            "pruv_async::serial(env, &QUEUE, |env| advance(&QUEUE, env), ".into(),
            "        thread_local! { static QUEUE: Queue = Default::default(); }\n",
        )
    }
}
