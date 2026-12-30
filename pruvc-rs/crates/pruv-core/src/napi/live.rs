use super::*;
use crate::napi_exec::Lane;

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
        // Node waits for libuv tasks before it invokes environment cleanup hooks, so a
        // cancellable call that queues never runs there: nothing could stop it at teardown.
        let key = match selected {
            Some(lane) => lane.key(),
            // A private key per export retains the ordinary serial entry's FIFO.
            None => format!("Some(pruv_exec::Key::Int(\"serial:{name}\", 0))"),
        };
        self.emitted.insert("#live".into());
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
