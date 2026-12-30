//! Node worker mode selection. Group identity is distinct from an implicit entry key.
use crate::ast::{Function, Program, TypeDecl};
use crate::diagnostic::PruvError;
use std::collections::{HashMap, HashSet};

#[derive(Default, Clone, Debug)]
pub struct Modes {
    pub sync: Vec<String>,
    pub loops: Vec<String>,
    pub parallel: Vec<String>,
    pub keys: Vec<String>,
}

impl std::ops::Deref for Modes {
    type Target = [String];
    fn deref(&self) -> &[String] {
        &self.sync
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lane {
    Parallel,
    Loop,
    Key {
        index: usize,
        group: String,
        integer: bool,
    },
}

/// R-7-9: a call that can wait on another party, a child process or a network peer.
/// Such a worker entry may take a parallel lane and a native state.
pub(crate) fn waits(f: &Function) -> bool {
    f.effects.iter().any(|e| e == "proc" || e == "net")
}

pub fn select_lanes(
    program: &Program,
    entries: &[(usize, std::borrow::Cow<'_, str>)],
    modes: &Modes,
    asynchronous: &HashSet<String>,
    states: &HashMap<String, String>,
) -> Result<HashMap<String, Lane>, PruvError> {
    let mut selected = HashMap::new();
    let mut groups = HashMap::new();
    for (keyed, raw) in modes
        .parallel
        .iter()
        .chain(&modes.loops)
        .map(|s| (false, s))
        .chain(modes.keys.iter().map(|s| (true, s)))
    {
        let on_loop = !keyed && modes.loops.contains(raw);
        let flag = if on_loop {
            "--napi-loop"
        } else if keyed {
            "--napi-key"
        } else {
            "--napi-parallel"
        };
        let fail = |detail: &str| {
            PruvError::new(
                "codegen",
                0,
                0,
                "napi_glue",
                format!("{flag} {raw}: {detail}"),
                "select one worker mode for a public entry",
            )
        };
        let (name, key) = if keyed {
            raw.split_once('=')
                .ok_or_else(|| fail("expected NAME=PARAM[@GROUP]"))?
        } else {
            (raw.as_str(), "")
        };
        let (i, _) = entries
            .iter()
            .find(|(_, n)| n == name)
            .ok_or_else(|| fail("unknown entry"))?;
        let f = &program.functions[*i];
        if modes.sync.iter().any(|n| n == name) || asynchronous.contains(&f.name) {
            return Err(fail("conflicts with --napi-sync or --napi-async"));
        }
        if !f.effects.iter().any(|e| e != "alloc") || (!keyed && !waits(f)) || f.ret == "process" {
            return Err(fail(
                "requires a worker without a Process result, parallel requires proc or net",
            ));
        }
        let mut cancel_index = 0;
        for (index, p) in f.params.iter().enumerate() {
            if states.contains_key(&p.ty) {
                if keyed || index != 0 {
                    return Err(fail(
                        "native state requires --napi-parallel and the first parameter",
                    ));
                }
                cancel_index = 1;
            }
            let handle = program.types.iter().any(|t| {
                matches!(t, TypeDecl::Struct(s) if s.name == p.ty && s.is_handle()
                    && !(index == cancel_index && crate::napi::is_cancel(s) && !p.take))
            });
            if handle {
                return Err(fail("handle inputs cannot select a lane"));
            }
        }
        let lane = if keyed {
            let (param, group) = match key.split_once('@') {
                Some((_, g)) if g.is_empty() || g.contains(['@', '=']) => {
                    return Err(fail("invalid group"))
                }
                Some((p, g)) => (p, format!("group:{g}")),
                None => (key, format!("entry:{name}")),
            };
            let (index, p) = f
                .params
                .iter()
                .enumerate()
                .find(|(_, p)| p.name == param)
                .ok_or_else(|| fail("unknown key parameter"))?;
            if !matches!(p.ty.as_str(), "str" | "i64") {
                return Err(fail("key must be str or i64"));
            }
            let integer = p.ty == "i64";
            if groups
                .insert(group.clone(), integer)
                .is_some_and(|old| old != integer)
            {
                return Err(fail("group key types differ"));
            }
            Lane::Key {
                index,
                group,
                integer,
            }
        } else if on_loop {
            Lane::Loop
        } else {
            Lane::Parallel
        };
        if selected
            .insert(f.name.clone(), lane.clone())
            .is_some_and(|old| old != lane)
        {
            return Err(fail("conflicting lanes"));
        }
    }
    Ok(selected)
}

impl Lane {
    pub(crate) fn key(&self) -> String {
        match self {
            Self::Parallel | Self::Loop => "None".into(),
            Self::Key {
                index,
                group,
                integer: true,
            } => format!("Some(pruv_exec::Key::Int({group:?}, a{index}))"),
            Self::Key {
                index,
                group,
                integer: false,
            } => format!("Some(pruv_exec::Key::Text({group:?}, a{index}.clone()))"),
        }
    }
}

// Output retains the only JS reference. Its allocation remains borrowed
// until settlement, or until all workers drain during environment teardown.
pub const BORROW_OUTPUT: &str = r#"
        pub(super) struct WorkerOutput(std::mem::ManuallyDrop<Output>);
        impl Output {
            pub(super) fn worker(&self) -> WorkerOutput {
                WorkerOutput(std::mem::ManuallyDrop::new(Output {
                    env: std::ptr::null_mut(), reference: std::ptr::null_mut(),
                    data: self.data, len: self.len, name: self.name,
                }))
            }
        }
        impl WorkerOutput {
            pub(super) fn bytes(&mut self) -> &mut [u8] { self.0.bytes() }
        }
"#;

pub const DISCARD_WATCH: &str = r#"
        impl Watch {
            pub(super) fn discard(&mut self) {
                let reference = std::mem::replace(&mut self.signal.0, std::ptr::null_mut());
                if !reference.is_null() {
                    unsafe { sys::napi_delete_reference(self.env, reference); }
                }
            }
        }
"#;

const EXECUTOR_HEAD: &str = r##"
// Generated inside pruv_async. Re-export as pruv_exec from pruv_node.
pub(super) mod exec {
    use super::{abort_value, aborted, derive, listen, rejected, release, SignalRef};
    use napi::bindgen_prelude::{Object, PromiseRaw, ToNapiValue, Unknown};
    use napi::{check_status, sys, Env, Error, JsValue};
    use std::any::Any;
    use std::cell::{Cell, RefCell};
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::ffi::c_void;
    use std::ptr::null_mut;
    use std::rc::Rc;
    use std::sync::{Condvar, Mutex, OnceLock};
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    type Id = u64;
    type Payload = Box<dyn Any + Send>;
    type Work = Box<dyn FnOnce() -> napi::Result<Payload> + Send>;
    type Delivery = Box<dyn FnMut(&Env, Option<Payload>) -> napi::Result<sys::napi_value>>;

    #[derive(Clone, Eq, Hash, PartialEq)]
    pub enum Key {
        Int(&'static str, i64),
        Text(&'static str, String),
    }

    pub struct Teardown<H> {
        pub cancel: Option<Box<dyn Fn()>>,
        pub discard: fn(&mut H),
    }

    type PortId = usize;

    struct Job {
        port: PortId,
        id: Id,
        run: Work,
    }

    struct Completion(Id, napi::Result<Payload>);

    #[derive(Default)]
    struct Port {
        closing: bool,
        active: HashSet<Id>,
    }

    #[derive(Default)]
    struct PoolState {
        jobs: VecDeque<Job>,
        ports: HashMap<PortId, Port>,
        threads: Vec<JoinHandle<()>>,
        live: usize,
        busy: usize,
        stopping: bool,
    }

    #[derive(Default)]
    struct Pool {
        state: Mutex<PoolState>,
        ready: Condvar,
        changed: Condvar,
    }

    fn pool() -> &'static Pool {
        static POOL: OnceLock<Pool> = OnceLock::new();
        POOL.get_or_init(Pool::default)
    }

    impl Pool {
        fn attach(&self, port: PortId) {
            let state = self.state.lock().unwrap();
            let mut state = self.changed.wait_while(state, |s| s.stopping).unwrap();
            state.ports.insert(port, Port::default());
        }

        fn push(&'static self, job: Job) -> napi::Result<()> {
            let mut state = self.state.lock().unwrap();
            if state.threads.len() > state.live {
                let mut index = 0;
                while index < state.threads.len() {
                    if state.threads[index].is_finished() {
                        let _ = state.threads.swap_remove(index).join();
                    } else {
                        index += 1;
                    }
                }
            }
            if state.live < 64 && state.busy + state.jobs.len() >= state.live {
                match thread::Builder::new()
                    .name("pruv-exec".into())
                    .stack_size(8 * 1024 * 1024)
                    .spawn(move || self.worker())
                {
                    Ok(thread) => {
                        state.live += 1;
                        state.threads.push(thread);
                    }
                    Err(error) if state.live == 0 => {
                        return Err(Error::from_reason(format!("Pruv worker spawn: {error}")));
                    }
                    Err(_) => {}
                }
            }
            state.jobs.push_back(job);
            self.ready.notify_one();
            Ok(())
        }

        fn remove(&self, port: PortId, id: Id) -> bool {
            let mut state = self.state.lock().unwrap();
            let index = state
                .jobs
                .iter()
                .position(|job| job.port == port && job.id == id);
            let job = index.and_then(|index| state.jobs.remove(index));
            drop(state);
            job.is_some()
        }

        fn worker(&self) {
            loop {
                let job = {
                    let state = self.state.lock().unwrap();
                    let (mut state, _) = self
                        .ready
                        .wait_timeout_while(state, Duration::from_secs(30), |s| {
                            s.jobs.is_empty() && !s.stopping
                        })
                        .unwrap();
                    let Some(job) = state.jobs.pop_front() else {
                        state.live -= 1;
                        return;
                    };
                    state.busy += 1;
                    state
                        .ports
                        .get_mut(&job.port)
                        .unwrap()
                        .active
                        .insert(job.id);
                    job
                };
                let result = super::super::checked(job.run).and_then(|result| result);
                let mut state = self.state.lock().unwrap();
                let port = state.ports.get_mut(&job.port).unwrap();
                // The pool mutex serializes this send with the cleanup gate.
                if !port.closing {
                    unsafe {
                        post(
                            job.port as sys::napi_threadsafe_function,
                            Completion(job.id, result),
                        )
                    };
                } else {
                    drop(result);
                }
                port.active.remove(&job.id);
                state.busy -= 1;
                self.changed.notify_all();
            }
        }

        fn close_gate(&self, port: PortId) -> HashSet<Id> {
            let mut state = self.state.lock().unwrap();
            let entry = state.ports.get_mut(&port).unwrap();
            entry.closing = true;
            let active = entry.active.clone();
            state.jobs.retain(|job| job.port != port);
            active
        }

        fn drain_and_detach(&self, port: PortId) {
            let state = self.state.lock().unwrap();
            let mut state = self
                .changed
                .wait_while(state, |s| !s.ports[&port].active.is_empty())
                .unwrap();
            state.ports.remove(&port);
            if !state.ports.is_empty() {
                return;
            }

            // Node may unload an addon after its final environment is gone.
            state.stopping = true;
            let threads = std::mem::take(&mut state.threads);
            self.ready.notify_all();
            drop(state);
            for thread in threads {
                let _ = thread.join();
            }
            self.state.lock().unwrap().stopping = false;
            self.changed.notify_all();
        }
    }

    unsafe fn post(tsfn: sys::napi_threadsafe_function, completion: Completion) {
        unsafe {
            match sys::napi_acquire_threadsafe_function(tsfn) {
                sys::Status::napi_ok => {}
                sys::Status::napi_closing => return,
                _ => std::process::abort(),
            }
            let data = Box::into_raw(Box::new(completion));
            let status = sys::napi_call_threadsafe_function(
                tsfn,
                data.cast(),
                sys::ThreadsafeFunctionCallMode::nonblocking,
            );
            if status != sys::Status::napi_ok {
                drop(Box::from_raw(data));
            }
            // A closing return consumes this producer's acquisition.
            if status != sys::Status::napi_closing {
                sys::napi_release_threadsafe_function(
                    tsfn,
                    sys::ThreadsafeFunctionReleaseMode::release,
                );
            }
            if status != sys::Status::napi_ok && status != sys::Status::napi_closing {
                std::process::abort(); // Valid handle, unbounded queue, nonblocking call.
            }
        }
    }

    struct Signal(sys::napi_env, SignalRef);

    impl Signal {
        fn discard(&mut self) {
            let reference = std::mem::replace(&mut self.1 .0, null_mut());
            if !reference.is_null() {
                unsafe { sys::napi_delete_reference(self.0, reference) };
            }
        }
    }

    impl Drop for Signal {
        fn drop(&mut self) {
            release(self.0, &self.1);
        }
    }

    struct Context(sys::napi_env, sys::napi_async_context);

    impl Context {
        fn new(env: sys::napi_env) -> napi::Result<Self> {
            let name = name(env, c"pruv.exec.call")?;
            let mut context = null_mut();
            check_status!(unsafe { sys::napi_async_init(env, null_mut(), name, &mut context) })?;
            Ok(Self(env, context))
        }
    }

    impl Drop for Context {
        fn drop(&mut self) {
            unsafe { sys::napi_async_destroy(self.0, self.1) };
        }
    }

    struct Resolver(sys::napi_env, [sys::napi_ref; 2]);

    impl Drop for Resolver {
        fn drop(&mut self) {
            for reference in self.1.into_iter().filter(|r| !r.is_null()) {
                unsafe { sys::napi_delete_reference(self.0, reference) };
            }
        }
    }

    impl Resolver {
        fn settle(&self, reject: bool, value: sys::napi_value) -> napi::Result<()> {
            let env = self.0;
            let mut function = null_mut();
            let mut receiver = null_mut();
            unsafe {
                check_status!(sys::napi_get_reference_value(
                    env,
                    self.1[usize::from(reject)],
                    &mut function,
                ))?;
                check_status!(sys::napi_get_undefined(env, &mut receiver))?;
                check_status!(sys::napi_call_function(
                    env,
                    receiver,
                    function,
                    1,
                    &value,
                    null_mut()
                ))
            }
        }
    }

    // One executor function per environment: making a function for every promise
    // cost more than the promise. It fills SLOT only while a promise() call waits
    // there; each call puts back what an outer one had, so calls may nest.
    thread_local! {
        static EXECUTORS: RefCell<HashMap<sys::napi_env, sys::napi_ref>> = RefCell::default();
        static SLOT: RefCell<Option<Option<Resolver>>> = const { RefCell::new(None) };
    }

    unsafe extern "C" fn forget_executor(data: *mut c_void) {
        let env = data as sys::napi_env;
        if let Ok(Some(reference)) = EXECUTORS.try_with(|all| all.borrow_mut().remove(&env)) {
            sys::napi_delete_reference(env, reference);
        }
    }

    fn executor(env: &Env) -> napi::Result<sys::napi_value> {
        let raw = env.raw();
        let mut value = null_mut();
        if let Some(reference) = EXECUTORS.with(|all| all.borrow().get(&raw).copied()) {
            check_status!(unsafe { sys::napi_get_reference_value(raw, reference, &mut value) })?;
            return Ok(value);
        }
        let function =
            env.create_function_from_closure::<(), (), _>("pruvExecutor", |call| {
                SLOT.with(|s| match *s.borrow() {
                    Some(None) => Ok(()),
                    Some(Some(_)) => Err(Error::from_reason("Pruv executor already called")),
                    None => Err(Error::from_reason("Pruv executor expired")),
                })?;
                let raw = call.env.raw();
                let values = [
                    call.get::<Unknown<'_>>(0)?.raw(),
                    call.get::<Unknown<'_>>(1)?.raw(),
                ];
                let mut resolver = Resolver(raw, [null_mut(); 2]);
                for (value, reference) in values.into_iter().zip(&mut resolver.1) {
                    check_status!(unsafe { sys::napi_create_reference(raw, value, 1, reference) })?;
                }
                SLOT.with(|s| *s.borrow_mut() = Some(Some(resolver)));
                Ok(())
            })?;
        value = function.raw();
        let mut reference = null_mut();
        check_status!(unsafe { sys::napi_create_reference(raw, value, 1, &mut reference) })?;
        let hooked = unsafe { sys::napi_add_env_cleanup_hook(raw, Some(forget_executor), raw.cast()) };
        if hooked != sys::Status::napi_ok {
            unsafe { sys::napi_delete_reference(raw, reference) };
            check_status!(hooked)?;
        }
        EXECUTORS.with(|all| all.borrow_mut().insert(raw, reference));
        Ok(value)
    }

    fn promise<J>(env: &Env) -> napi::Result<(PromiseRaw<'static, J>, Resolver)> {
        // Explicitly owned references can be deleted during teardown without JS.
        let executor = executor(env)?;
        let raw = env.raw();
        let mut global = null_mut();
        let mut constructor = null_mut();
        let mut value = null_mut();
        let outer;
        let made = unsafe {
            check_status!(sys::napi_get_global(raw, &mut global))?;
            check_status!(sys::napi_get_named_property(
                raw,
                global,
                c"Promise".as_ptr(),
                &mut constructor
            ))?;
            outer = SLOT.with(|s| s.replace(Some(None)));
            sys::napi_new_instance(raw, constructor, 1, &executor, &mut value)
        };
        let resolver = SLOT.with(|s| s.replace(outer)).flatten();
        check_status!(made)?;
        let resolver = resolver
            .ok_or_else(|| Error::from_reason("Promise did not initialize its Pruv executor"))?;
        Ok((PromiseRaw::new(raw, value), resolver))
    }

    struct Call {
        // Field order closes the async context before releasing JS holds.
        context: Context,
        signal: Option<Signal>,
        delivery: Delivery,
        promise: Resolver,
        cancel: Option<Box<dyn Fn()>>,
        aborted: Rc<Cell<bool>>,
        key: Option<Key>,
        parked: Option<Work>,
    }

    struct State {
        env: sys::napi_env,
        tsfn: sys::napi_threadsafe_function,
        next_id: Cell<Id>,
        pending: Cell<usize>,
        calls: RefCell<HashMap<Id, Call>>,
        lanes: RefCell<HashMap<Key, VecDeque<Id>>>,
    }

    thread_local! {
        // None reserves the slot while TSFN creation can reenter via async_hooks.
        static ENVS: RefCell<HashMap<sys::napi_env, Option<Rc<State>>>> = RefCell::default();
    }

    fn name(env: sys::napi_env, name: &std::ffi::CStr) -> napi::Result<sys::napi_value> {
        let mut value = null_mut();
        check_status!(unsafe {
            sys::napi_create_string_utf8(env, name.as_ptr(), name.to_bytes().len() as _, &mut value)
        })?;
        Ok(value)
    }

    fn get_state(env: sys::napi_env) -> napi::Result<Rc<State>> {
        let existing = ENVS.with(|envs| {
            let mut envs = envs.borrow_mut();
            match envs.entry(env) {
                std::collections::hash_map::Entry::Occupied(entry) => Some(entry.get().clone()),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(None);
                    None
                }
            }
        });
        if let Some(state) = existing {
            return state
                .ok_or_else(|| Error::from_reason("Pruv executor initialization in progress"));
        }
        let result = State::new(env);
        ENVS.with(|envs| {
            let mut envs = envs.borrow_mut();
            match &result {
                Ok(state) => {
                    envs.insert(env, Some(state.clone()));
                }
                Err(_) => {
                    envs.remove(&env);
                }
            }
        });
        result
    }

    impl State {
        fn new(env: sys::napi_env) -> napi::Result<Rc<Self>> {
            let name = name(env, c"pruv.exec")?;
            let mut tsfn = null_mut();
            unsafe {
                check_status!(sys::napi_create_threadsafe_function(
                    env,
                    null_mut(),
                    null_mut(),
                    name,
                    0,
                    1,
                    null_mut(),
                    None,
                    null_mut(),
                    Some(call_js),
                    &mut tsfn,
                ))?;
                let state = Rc::new(Self {
                    env,
                    tsfn,
                    next_id: Cell::new(0),
                    pending: Cell::new(0),
                    calls: RefCell::default(),
                    lanes: RefCell::default(),
                });
                let data = Rc::into_raw(state.clone()).cast_mut();
                let registered = check_status!(sys::napi_unref_threadsafe_function(env, tsfn))
                    .and_then(|()| {
                        let mut hook = null_mut();
                        check_status!(sys::napi_add_async_cleanup_hook(
                            env,
                            Some(cleanup),
                            data.cast(),
                            &mut hook,
                        ))
                    });
                if let Err(error) = registered {
                    drop(Rc::from_raw(data));
                    sys::napi_release_threadsafe_function(
                        tsfn,
                        sys::ThreadsafeFunctionReleaseMode::release,
                    );
                    return Err(error);
                }
                pool().attach(tsfn as PortId);
                Ok(state)
            }
        }

        fn dispatch(&self, mut id: Id) {
            loop {
                let Some(run) = self
                    .calls
                    .borrow_mut()
                    .get_mut(&id)
                    .and_then(|c| c.parked.take())
                else {
                    return;
                };
                match pool().push(Job {
                    port: self.tsfn as PortId,
                    id,
                    run,
                }) {
                    Ok(()) => return,
                    Err(error) => match self.finish(id, Err(error)) {
                        Some(next) => id = next,
                        None => return,
                    },
                }
            }
        }

        fn abort(&self, id: Id) {
            let Some(parked) = self.calls.borrow().get(&id).map(|c| c.parked.is_some()) else {
                return;
            };
            if parked || pool().remove(self.tsfn as PortId, id) {
                // finish observes the abort bit before looking at this outcome.
                let error = Error::from_reason("Pruv call cancelled before execution");
                if let Some(next) = self.finish(id, Err(error)) {
                    self.dispatch(next);
                }
            }
        }

        fn finish(&self, id: Id, outcome: napi::Result<Payload>) -> Option<Id> {
            let mut call = self.calls.borrow_mut().remove(&id)?;
            let key = call.key.take();
"##;

// Both local operations and pool completions settle under the call's async context.
const SETTLE: &str = r##"            let env = Env::from_raw(self.env);
            let mut scope = null_mut();
            let mut resource = null_mut();
            let opened = check_status!(unsafe { sys::napi_create_object(self.env, &mut resource) })
                .and_then(|_| {
                    check_status!(unsafe {
                        sys::napi_open_callback_scope(
                            self.env,
                            resource,
                            call.context.1,
                            &mut scope,
                        )
                    })
                });

            let settled = if call.aborted.get() {
                abort_value(self.env).and_then(|reason| call.promise.settle(true, reason))
            } else {
                let value = opened.and(outcome).and_then(|payload| {
                    super::super::checked(|| (call.delivery)(&env, Some(payload)))
                        .and_then(|value| value)
                });
                match value {
                    Ok(value) => call.promise.settle(false, value),
                    Err(error) => rejection(self.env, error)
                        .and_then(|reason| call.promise.settle(true, reason)),
                }
            };
            if !scope.is_null() {
                unsafe { sys::napi_close_callback_scope(self.env, scope) };
            }
            drop(call);

"##;

const EXECUTOR_TAIL: &str = r##"            // Keep the head and pending count in place across all reentrant JS.
            let next = key.and_then(|key| {
                let mut lanes = self.lanes.borrow_mut();
                let lane = lanes.get_mut(&key).unwrap();
                let was_head = lane.front() == Some(&id);
                if was_head {
                    lane.pop_front();
                } else {
                    lane.retain(|queued| *queued != id);
                }
                let next = if was_head {
                    lane.front().copied()
                } else {
                    None
                };
                if lane.is_empty() {
                    lanes.remove(&key);
                }
                next
            });
            let pending = self.pending.get() - 1;
            self.pending.set(pending);
            if pending == 0 {
                unsafe { sys::napi_unref_threadsafe_function(self.env, self.tsfn) };
            }
            // A promise cannot be settled once teardown has begun, while libuv
            // still drains. Queued calls stay parked for cleanup to discard.
            if let Err(error) = settled {
                let _ = env.fatal_exception(error);
                return None;
            }
            next
        }
    }

    fn rejection(env: sys::napi_env, error: Error) -> napi::Result<sys::napi_value> {
        let mut pending = false;
        unsafe {
            check_status!(sys::napi_is_exception_pending(env, &mut pending))?;
            if pending {
                let mut reason = null_mut();
                check_status!(sys::napi_get_and_clear_last_exception(env, &mut reason))?;
                Ok(reason)
            } else {
                ToNapiValue::to_napi_value(env, error)
            }
        }
    }

    unsafe extern "C" fn call_js(
        env: sys::napi_env,
        _: sys::napi_value,
        _: *mut c_void,
        data: *mut c_void,
    ) {
        let Completion(id, outcome) = *unsafe { Box::from_raw(data.cast::<Completion>()) };
        if env.is_null() {
            return;
        }
        let state = ENVS.with(|envs| envs.borrow().get(&env).cloned().flatten());
        if let Some(state) = state {
            if let Some(next) = state.finish(id, outcome) {
                state.dispatch(next);
            }
        }
    }

    unsafe extern "C" fn cleanup(hook: sys::napi_async_cleanup_hook_handle, data: *mut c_void) {
        let state = unsafe { Rc::from_raw(data.cast::<State>()) };
        ENVS.with(|envs| envs.borrow_mut().remove(&state.env));
        let port = state.tsfn as PortId;
        let running = pool().close_gate(port);
        let mut calls = std::mem::take(&mut *state.calls.borrow_mut());
        for id in running {
            if let Some(cancel) = calls.get(&id).and_then(|call| call.cancel.as_ref()) {
                cancel();
            }
        }
        // Waiting here keeps the TSFN and all JS input backing stores alive
        // without relying on JS callbacks during Node's forced shutdown.
        pool().drain_and_detach(port);

        let env = Env::from_raw(state.env);
        for call in calls.values_mut() {
            if let Some(signal) = &mut call.signal {
                signal.discard();
            }
            let _ = (call.delivery)(&env, None);
        }
        drop(calls);
        unsafe {
            sys::napi_release_threadsafe_function(
                state.tsfn,
                sys::ThreadsafeFunctionReleaseMode::release,
            );
            sys::napi_remove_async_cleanup_hook(hook);
        }
    }

    pub fn submit<H, T, J, F>(
        env: Env,
        key: Option<Key>,
        signal: Option<Object<'_>>,
        hold: H,
        teardown: Teardown<H>,
        run: F,
        deliver: fn(&Env, T, &mut H) -> napi::Result<J>,
    ) -> napi::Result<PromiseRaw<'static, J>>
    where
        H: 'static,
        T: Send + 'static,
        J: ToNapiValue + 'static,
        F: FnOnce() -> napi::Result<T> + Send + 'static,
    {
        let raw = env.raw();
        let derived = signal.map(|signal| derive(raw, signal.raw())).transpose()?;
        if let Some(value) = derived {
            if aborted(raw, value)? {
                return rejected(raw);
            }
        }

        let state = get_state(raw)?;
        let id = state.next_id.get();
        state.next_id.set(
            id.checked_add(1)
                .ok_or_else(|| Error::from_reason("Pruv call ID exhausted"))?,
        );
        let context = Context::new(raw)?;
        let abort_bit = Rc::new(Cell::new(false));
        let signal = if let Some(value) = derived {
            let (listener, reference) = listen(raw, value)?;
            let guard = Signal(raw, reference);
            let weak = Rc::downgrade(&state);
            let bit = abort_bit.clone();
            listener.on_abort(move || {
                bit.set(true);
                if let Some(state) = weak.upgrade() {
                    state.abort(id);
                }
            });
            abort_bit.set(abort_bit.get() || aborted(raw, value)?);
            Some(guard)
        } else {
            None
        };

        let (promise, resolver) = promise(&env)?;
        let pending = state.pending.get();
        if pending == 0 {
            check_status!(unsafe { sys::napi_ref_threadsafe_function(raw, state.tsfn) })?;
        }
        state.pending.set(pending + 1);

        let Teardown { cancel, discard } = teardown;
        let mut hold = hold;
        let delivery: Delivery = Box::new(move |env, value| match value {
            Some(value) => {
                let value = *value.downcast::<T>().expect("Pruv executor result type");
                let value = deliver(env, value, &mut hold)?;
                unsafe { ToNapiValue::to_napi_value(env.raw(), value) }
            }
            None => {
                discard(&mut hold);
                Ok(null_mut())
            }
        });
        let head = match &key {
            Some(key) => {
                let mut lanes = state.lanes.borrow_mut();
                let lane = lanes.entry(key.clone()).or_default();
                lane.push_back(id);
                lane.len() == 1
            }
            None => true,
        };
        state.calls.borrow_mut().insert(
            id,
            Call {
                context,
                signal,
                delivery,
                promise: resolver,
                cancel,
                aborted: abort_bit.clone(),
                key,
                parked: Some(Box::new(move || {
                    run().map(|value| Box::new(value) as Payload)
                })),
            },
        );
        if abort_bit.get() {
            state.abort(id);
        } else if head {
            state.dispatch(id);
        }
        Ok(promise)
    }
"##;

pub(crate) fn emit(out: &mut String, live_loop: bool, cfg: &str) {
    out.push_str(EXECUTOR_HEAD);
    out.push_str(SETTLE);
    out.push_str(EXECUTOR_TAIL);
    if live_loop {
        out.push_str(cfg);
        out.push_str("\nmod local {\n");
        out.push_str(&include_str!("napi/local.rs").replace("            //@settle", SETTLE));
        out.push_str("}\n");
        out.push_str(cfg);
        out.push_str("\npub(in super::super) use local::live_ready;\n");
    }
    out.push_str("}\n");
}
