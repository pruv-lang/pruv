// Only lift a single direct capture or a chain of forwarding entries. Retain
// the generated guards, result checks and conversions at every boundary.
use super::*;
use crate::ast::{Expr, Stmt};
use crate::foreign_shim::{walk_stmts, Node};

pub(super) const TARGET: &str = r#"#[cfg(any(target_os="macos", all(target_os="linux",any(target_arch="x86_64",target_arch="aarch64"))))]"#;
// Where a live read can wait on the event loop (--napi-loop).
pub(super) const LIVE_TARGET: &str = r#"#[cfg(any(target_os="windows", target_os="macos", all(target_os="linux",any(target_arch="x86_64",target_arch="aarch64"))))]"#;

fn forwarding(program: &Program) -> HashSet<&str> {
    let mut ready = HashSet::new();
    loop {
        let before = ready.len();
        for f in &program.functions {
            if f.trusted()
                || !f.effects.iter().any(|e| e == "proc")
                || f.effects
                    .iter()
                    .any(|e| !matches!(e.as_str(), "proc" | "alloc"))
                || !f
                    .body
                    .iter()
                    .all(|s| matches!(s, Stmt::Let(_) | Stmt::Return(_) | Stmt::Match(_)))
            {
                continue;
            }
            let (mut calls, mut safe) = (0, true);
            walk_stmts(&f.body, &mut |node| {
                if let Node::Expr(Expr::Call(c)) = node {
                    let name = c.name.as_str();
                    if name == "proc_run" || ready.contains(name) {
                        calls += 1;
                    } else if !matches!(name, "proc_args_new" | "proc_args_push") {
                        safe = false;
                    }
                }
            });
            if safe && calls == 1 {
                ready.insert(f.name.as_str());
            }
        }
        if ready.len() == before {
            return ready;
        }
    }
}

// The Rust emitter puts a direct call on a single line. Never rewrite
// literals, nested expressions, or an entry with ambiguous suspension sites.
pub(super) fn lift(text: &str, name: &str, known: &HashSet<String>, live: bool) -> Option<String> {
    let (head, body) = text.split_once('\n')?;
    let wait = if live { "LiveWait" } else { "Wait" };
    let (vis, signature) = head.split_once("fn ")?;
    let (vis, safety) = vis
        .strip_suffix("unsafe ")
        .map_or((vis, ""), |v| (v, "unsafe "));
    let signature = signature.replacen(
        '(',
        &format!("(pruv_wait: &super::pruv_node::reactor::{wait}, "),
        1,
    );
    let mut out = format!("{vis}async {safety}fn pruv_ready_{signature}");
    if !head.contains(&format!("fn {name}")) || head.contains("pruv_wait") {
        return None;
    }
    if live && name == "pruv_g6_proc_live_read" {
        out.push_str("\n    if !pruv_wait.turn().await { return -2; }");
    }
    let mut found = false;
    for line in body.lines() {
        out.push('\n');
        let trimmed = line.trim_start();
        let expr = trimmed
            .strip_prefix("return ")
            .or_else(|| trimmed.strip_prefix("match "))
            .or_else(|| {
                trimmed
                    .strip_prefix("let ")
                    .and_then(|l| l.split_once(" = ").map(|x| x.1))
            })
            .or_else(|| {
                if live {
                    trimmed.split_once(" = ").map(|x| x.1)
                } else {
                    None
                }
            })
            .unwrap_or(trimmed);
        let Some((callee, args)) = expr.split_once('(') else {
            out.push_str(line);
            continue;
        };
        if !known.contains(callee) {
            out.push_str(line);
            continue;
        }
        if found {
            return None;
        }
        let (args, end) = args.rsplit_once(')')?;
        if !matches!(end, "" | ";" | " {") {
            return None;
        }
        let prefix = &line[..line.len() - expr.len()];
        let target = if live && callee == "p.read" {
            "p.ready".to_owned()
        } else {
            format!("pruv_ready_{callee}")
        };
        write!(out, "{prefix}{target}(pruv_wait, {args}).await{end}").unwrap();
        found = true;
    }
    found.then(|| out.replacen("pub async fn ", "pub(super) async fn ", 1))
}

pub(super) fn specialize(rs: &mut String, program: &Program) {
    let candidates = forwarding(program);
    if candidates.is_empty() {
        return;
    }
    let functions = super::function_offsets(rs);
    let mut pending = Vec::new();
    for (key, start) in functions {
        let name = key.trim_end_matches("<'a>");
        if name != "pruv_g6_proc_run" && !candidates.contains(name.trim_end_matches("__pruv_body"))
        {
            continue;
        }
        let text = &rs[start..];
        if let Some(end) = text.find("\n}") {
            pending.push((start, name, &text[..end + 2]));
        }
    }
    pending.sort_by_key(|p| p.0);
    let mut known = HashSet::from(["pruv_proc_run".to_owned()]);
    let mut code = String::new();
    loop {
        let before = known.len();
        pending.retain(|(_, name, text)| {
            if let Some(lifted) = lift(text, name, &known, false) {
                writeln!(
                    code,
                    "{TARGET}\n#[allow(unused_variables,dead_code,non_snake_case)]\n{lifted}"
                )
                .unwrap();
                known.insert((*name).to_owned());
                false
            } else {
                true
            }
        });
        if before == known.len() {
            break;
        }
    }
    if code.is_empty() {
        return;
    }
    if let Some(at) = rs.rfind("\n}\n#[allow(unused_imports)]\npub use self::pruv_impl::*;") {
        rs.insert_str(
            at,
            &format!(
                "\n{TARGET}\n{}\n{code}",
                crate::foreign_codegen::loop_capture()
            ),
        );
    }
}

impl Emitter<'_> {
    pub(super) fn reactor_attribute(&mut self, name: &str, js: &str, ts: &str) -> String {
        let mut attribute = format!("#[napi(js_name = {js:?}{ts})]");
        // napi-rs 3.17 stores only one module_exports hook per addon.
        // Decorate this module's first function registration instead.
        if self.emitted.insert("#reactor".into()) {
            let target = if self.emitted.contains("#live_loop") {
                LIVE_TARGET
            } else {
                TARGET
            };
            let target = target.trim_start_matches("#[cfg(").trim_end_matches(")]");
            attribute = format!(
                r#"#[cfg(all(not(test), {target}))]
    #[napi_derive::module_init]
    fn init_command_loop() {{
        unsafe fn register(env: napi::sys::napi_env) -> napi::Result<napi::sys::napi_value> {{
            reactor::open(env);
            unsafe {{ _napi_rs_internal_register_export_{name}(env) }}
        }}
        napi::bindgen_prelude::register_module_export(None, concat!({js:?}, "\0"), register);
    }}
    #[cfg_attr({target}, napi(no_export, js_name = {js:?}{ts}))]
    #[cfg_attr(not({target}), napi(js_name = {js:?}{ts}))]"#
            );
        }
        attribute
    }

    pub(super) fn output_submission(
        &mut self,
        eligible: bool,
        proc_output: bool,
        m: &Mapping,
        (name, js, ts): (&str, &str, &str),
        args: &[String],
        unwrap: &str,
    ) -> (String, &'static str, String) {
        let mut attribute = format!("#[napi(js_name = {js:?}{ts})]");
        // A cooperative signal, lease or explicit async export must retain its
        // original cancellation/ownership protocol. Those returned above.
        let ready = if self.loop_output && eligible && m.js == "Option<PruvExternalString>" {
            self.emitted.insert("#output_reactor".into());
            attribute = self.reactor_attribute(name, js, ts);
            let cfg = TARGET;
            let inputs = args.join(", ");
            let convert = m.expr.replace("output.recycler(", "cx.recycler(");
            format!(
                r#"        {cfg}
        if let Some(host) = reactor::host(env.raw()).filter(|_| deferred_output(env.raw())) {{
            return schedule(env, queue, move |env| reactor::start(env, host, queue, move |cx| async move {{
                let answer = super::pruv_impl::pruv_ready_{name}(&cx, {inputs}).await{unwrap};
                Ok({convert})
            }}));
        }}
"#
            )
        } else {
            String::new()
        };
        let submit = if proc_output {
            self.emitted.insert("#submit_output".into());
            "submit_output"
        } else {
            self.emitted.insert("#submit".into());
            "submit"
        };
        (ready, submit, attribute)
    }
}

// One alarm per generated cache. Only its claiming environment touches
// the libuv handle. The cleanup hook stays registered through uv_close.
pub(super) const OUTPUT_ALARM: &str = r#"
    mod output_alarm {
        use super::super::pruv_impl::pruv_proc_output::Alarm;
"#;
pub(super) const UV: &str = r#"        use napi::sys;
        use std::{ffi::{c_void, c_char, c_int}, mem::MaybeUninit, ptr, sync::OnceLock, time::Duration};

        type Handle = *mut c_void;
        type Callback = unsafe extern "C" fn(Handle);
        #[derive(Clone, Copy)]
        pub(super) struct Uv {
            pub(super) init: unsafe extern "C" fn(*mut sys::uv_loop_s, Handle) -> c_int,
            pub(super) update_time: unsafe extern "C" fn(*mut sys::uv_loop_s),
            pub(super) start: unsafe extern "C" fn(Handle, Callback, u64, u64) -> c_int,
            unref: unsafe extern "C" fn(Handle),
            pub(super) close: unsafe extern "C" fn(Handle, Callback),
        }

        // Use the host's libuv only. Missing symbols disable caching without
        // making the addon depend on a separate libuv or Windows import lib.
        pub(super) unsafe fn symbol(name: *const c_char) -> Handle {
            #[cfg(windows)]
            unsafe {
                #[link(name = "kernel32")]
                unsafe extern "system" {
                    fn GetModuleHandleW(name: *const u16) -> Handle;
                    fn GetProcAddress(module: Handle, name: *const c_char) -> Handle;
                }
                GetProcAddress(GetModuleHandleW(ptr::null()), name)
            }
            #[cfg(unix)]
            unsafe {
                unsafe extern "C" { fn dlsym(lib: Handle, name: *const c_char) -> Handle; }
                let default = if cfg!(target_vendor = "apple") { (-2isize) as Handle } else { ptr::null_mut() };
                dlsym(default, name)
            }
            #[cfg(not(any(unix, windows)))]
            { ptr::null_mut() }
        }

        macro_rules! resolve {
            ($name:literal) => {{
                let p = unsafe { output_alarm::symbol($name.as_ptr()) };
                if p.is_null() { return None; }
                unsafe { std::mem::transmute::<*mut std::ffi::c_void, _>(p) }
            }};
        }
        pub(super) use resolve;
        use super::output_alarm;

        pub(super) fn load(poll: bool) -> Option<Uv> {
            let size: unsafe extern "C" fn(c_int) -> usize = resolve!(c"uv_handle_size");
            const UV_POLL: c_int = 8;
            const UV_TIMER: c_int = 13;
            let fits = |kind| unsafe { size(kind) <= std::mem::size_of::<Storage>() };
            if !fits(UV_TIMER) || (poll && !fits(UV_POLL)) { return None; }
            Some(Uv { init: resolve!(c"uv_timer_init"), update_time: resolve!(c"uv_update_time"),
                start: resolve!(c"uv_timer_start"),
                unref: resolve!(c"uv_unref"), close: resolve!(c"uv_close") })
        }

        // Opaque aligned storage goes first so all callbacks recover the same
        // allocation without reading libuv's private layout.
        pub(super) type Storage = [MaybeUninit<u128>; 32];
"#;
pub(super) const ALARM_TIMER: &str = r#"        #[repr(C)]
        struct Timer {
            handle: Storage,
            uv: &'static Uv,
            hook: sys::napi_async_cleanup_hook_handle,
            alarm: Option<Alarm>,
        }

        unsafe extern "C" fn closed(handle: Handle) {
            unsafe {
                let timer = Box::from_raw(handle.cast::<Timer>());
                let hook = timer.hook;
                drop(timer);
                sys::napi_remove_async_cleanup_hook(hook);
            }
        }

        unsafe fn close(handle: Handle) {
            unsafe {
                let timer = handle.cast::<Timer>();
                // Teardown can start between an empty tick and its close callback.
                if (*timer).alarm.take().is_some() {
                    ((*timer).uv.close)(handle, closed);
                }
            }
        }

        unsafe extern "C" fn cleanup(_: sys::napi_async_cleanup_hook_handle, handle: Handle) {
            unsafe { close(handle); }
        }

        unsafe fn arm(handle: Handle, delay: Duration) {
            let ms = delay.as_nanos().div_ceil(1_000_000).max(1) as u64;
            unsafe {
                if ((*handle.cast::<Timer>()).uv.start)(handle, tick, ms, 0) != 0 {
                    close(handle);
                }
            }
        }

        unsafe extern "C" fn tick(handle: Handle) {
            unsafe {
                match (*handle.cast::<Timer>()).alarm.as_ref().and_then(Alarm::remaining) {
                    Some(delay) => arm(handle, delay),
                    None => close(handle),
                }
            }
        }

        pub(super) fn schedule(env: sys::napi_env) {
            let Some(alarm) = Alarm::claim() else { return; };
            static UV: OnceLock<Option<Uv>> = OnceLock::new();
            let Some(uv) = UV.get_or_init(|| load(false)) else { return; };
            let mut event_loop = ptr::null_mut();
            unsafe {
                if sys::napi_get_uv_event_loop(env, &mut event_loop) != sys::Status::napi_ok || event_loop.is_null() { return; }
                let delay = alarm.remaining().unwrap_or(Alarm::delay());
                let timer = Box::into_raw(Box::new(Timer {
                    handle: [MaybeUninit::uninit(); 32], uv, hook: ptr::null_mut(), alarm: Some(alarm),
                }));
                let handle = timer.cast();
                if sys::napi_add_async_cleanup_hook(env, Some(cleanup), handle, &raw mut (*timer).hook) != sys::Status::napi_ok {
                    drop(Box::from_raw(timer));
                    return;
                }
                if (uv.init)(event_loop, handle) != 0 {
                    closed(handle);
                    return;
                }
                (uv.unref)(handle);
                // A synchronous command may have blocked the loop for longer
                // than the TTL. Start the first wait from delivery time.
                (uv.update_time)(event_loop);
                arm(handle, delay);
            }
        }
    }
"#;

pub(super) const SUBMIT_OUTPUT: &str = r#"
    fn deferred_output(env: napi::sys::napi_env) -> bool {
        napi::bindgen_prelude::async_task_promise_settle_mode(env) == "deferred"
    }

    // The default task promise doubles as the async resource. Node keeps it through the await
    // continuation, even after JS has let go of the string. Deferred mode uses it only as a
    // completion signal. A null result keeps the task's own promise in workers and embedders.
    struct OutputJob<F> { job: Job<F>, result: napi::sys::napi_deferred }
    // As with the queue, compute never touches the JS-thread-only deferred.
    unsafe impl<F: Send> Send for OutputJob<F> {}

    impl<T: Send + ToNapiValue + TypeName + 'static, F: FnOnce() -> napi::Result<T> + Send + 'static> napi::Task for OutputJob<F> {
        type Output = T;
        type JsValue = napi::bindgen_prelude::Either<T, ()>;
        fn compute(&mut self) -> napi::Result<T> { self.job.compute() }
        fn resolve(&mut self, env: Env, value: T) -> napi::Result<Self::JsValue> {
            if self.result.is_null() { return Ok(Self::JsValue::A(value)); }
            // Close the temporary string handle before Node runs microtasks.
            env.run_in_scope(|| {
                let converted = unsafe { ToNapiValue::to_napi_value(env.raw(), value) };
                // A JS exception takes precedence over the conversion status.
                let mut pending = false;
                napi::check_status!(unsafe { napi::sys::napi_is_exception_pending(env.raw(), &mut pending) })?;
                if pending {
                    let mut reason = std::ptr::null_mut();
                    napi::check_status!(unsafe { napi::sys::napi_get_and_clear_last_exception(env.raw(), &mut reason) })?;
                    napi::check_status!(unsafe { napi::sys::napi_reject_deferred(env.raw(), self.result, reason) })?;
                    return Ok(Self::JsValue::B(()));
                }
                match converted {
                    Ok(v) => napi::check_status!(unsafe { napi::sys::napi_resolve_deferred(env.raw(), self.result, v) }).map(Self::JsValue::B),
                    Err(e) => self.reject(Env::from_raw(env.raw()), e),
                }
            })
        }
        fn reject(&mut self, env: Env, error: napi::Error) -> napi::Result<Self::JsValue> {
            if self.result.is_null() { return Err(error); }
            let reason = unsafe { ToNapiValue::to_napi_value(env.raw(), error) }?;
            napi::check_status!(unsafe { napi::sys::napi_reject_deferred(env.raw(), self.result, reason) }).map(Self::JsValue::B)
        }
        fn finally(self, env: Env) -> napi::Result<()> { self.job.finally(env) }
    }

    fn submit_output<T: Send + ToNapiValue + TypeName + 'static>(env: Env, queue: Option<Lane>,
        run: impl FnOnce() -> napi::Result<T> + Send + 'static) -> napi::Result<PromiseRaw<'static, T>> {
        let job = Job { run: Some(run), queue };
        schedule(env, queue, move |env| {
            let (mut result, mut promise) = (std::ptr::null_mut(), std::ptr::null_mut());
            if deferred_output(env.raw()) {
                napi::check_status!(unsafe { napi::sys::napi_create_promise(env.raw(), &mut result, &mut promise) })?;
            }
            // Share napi-rs's execute and complete callbacks across both modes.
            match env.spawn(OutputJob { job, result }) {
                Ok(work) if result.is_null() => Ok(PromiseRaw::new(env.raw(), work.promise_object().raw())),
                Ok(_) => Ok(PromiseRaw::new(env.raw(), promise)),
                Err(error) if result.is_null() => Err(error),
                Err(error) => {
                    // No caller received this promise. Release its deferred.
                    let mut nil = std::ptr::null_mut();
                    if unsafe { napi::sys::napi_get_undefined(env.raw(), &mut nil) } == napi::sys::Status::napi_ok {
                        unsafe { napi::sys::napi_resolve_deferred(env.raw(), result, nil) };
                    }
                    Err(error)
                }
            }
        })
    }

"#;
