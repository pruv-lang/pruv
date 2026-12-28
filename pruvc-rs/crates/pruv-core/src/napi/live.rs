use super::*;
use crate::ast::Expr;
use crate::foreign_shim::{walk_stmts, Node};
use crate::napi_exec::Lane;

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
    pub(super) fn state_submit(&mut self, selected: Option<&Lane>) -> (String, &'static str) {
        if let Some(lane) = selected {
            self.emitted.insert("#live".into());
            let submit = format!("pruv_async::live(env, {}, None, |_| {{}}, ", lane.key());
            return (submit, "");
        }
        self.emitted.insert("#proc_state".into());
        (
            "pruv_async::serial(env, &QUEUE, |env| advance(&QUEUE, env), ".into(),
            "        thread_local! { static QUEUE: Queue = Default::default(); }\n",
        )
    }

    pub(super) fn cooperative_submit(
        &mut self,
        serial: bool,
        (state, output): (bool, bool),
        name: &str,
        selected: Option<&Lane>,
    ) -> (String, &'static str) {
        if !serial {
            return ("pruv_async::start(env, ".into(), "");
        }
        let key = match selected {
            Some(lane) => lane.key(),
            // A private key per export retains the ordinary serial entry's FIFO.
            None if self.live_readers.contains(name) => {
                format!("Some(pruv_exec::Key::Int(\"live:{name}\", 0))")
            }
            None => return self.state_submit(None),
        };
        self.emitted.insert("#live".into());
        // Node waits for libuv tasks before invoking environment cleanup hooks.
        let watch = match (state, output) {
            (true, _) => "hold.1",
            (false, true) => "hold.0",
            (false, false) => "hold",
        };
        let cancel = "Some(Box::new({ let flag = watch.flag.clone(); move || flag.cancel() }))";
        let submit = format!("pruv_async::live(env, {key}, {cancel}, |hold| {watch}.discard(), ");
        (submit, "")
    }
}

impl Emitter<'_> {
    pub(super) fn cooperative_wrapper(
        &mut self,
        selected: Option<&Lane>,
        (name, js, ts): (&str, &str, &str),
        call: &str,
        (hold, deliver): (&str, &str),
        (m, unwrap, scope): (&Mapping, &str, &str),
        (params, result, bindings, queue, submit): (&[String], &str, &str, &str, &str),
    ) -> String {
        let (attribute, ready) = if matches!(selected, Some(Lane::Loop)) {
            let attribute = self.reactor_attribute(name, js, ts);
            let cfg = output::LIVE_TARGET;
            let lifted = call
                .replacen("super::pruv_impl::", "super::pruv_impl::pruv_ready_", 1)
                .replacen('(', "(&cx, ", 1);
            let convert = &m.expr;
            let ready = format!(
                r#"        {cfg}
        if let Some(host) = reactor::live_host(env.raw()) {{
            return pruv_async::live_ready(env, host, signal, {hold}, move |cx, owner| async move {{
                let mut guard = owner.lock().unwrap();
                let {hold} = &mut *guard;
                let answer = {lifted}.await{unwrap};
                {scope}Ok({convert})
            }}, {deliver});
        }}
"#
            );
            (attribute, ready)
        } else {
            (format!("#[napi(js_name = {js:?}{ts})]"), String::new())
        };
        format!(
            r#"    {attribute}
    pub fn export_{name}({}) -> napi::Result<PromiseRaw<'static, {result}>> {{
{bindings}{queue}{ready}        {submit}signal, {hold}, move |{hold}| {{
            {scope}let answer = checked(|| {call})?{unwrap};
            Ok({})
        }}, {deliver})
    }}
"#,
            params.join(", "),
            m.expr
        )
    }
}
