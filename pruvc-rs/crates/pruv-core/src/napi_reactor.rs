pub(super) mod reactor {
    use super::super::pruv_impl::pruv_proc_output;
    use super::*;
    use napi::{sys::*, Task};
    use std::{
        cell::Cell,
        ffi::c_void,
        future::Future,
        mem::MaybeUninit,
        pin::Pin,
        ptr::null_mut,
        rc::Rc,
        task::{Context, Poll, Waker},
        time::Instant,
    };
    type H = *mut c_void;
    type Callback = unsafe extern "C" fn(H);
    #[derive(Clone, Copy)]
    pub(super) struct Host {
        env: napi_env,
        event: *mut uv_loop_s,
        init: unsafe extern "C" fn(*mut uv_loop_s, H, i32) -> i32,
        start: unsafe extern "C" fn(H, i32, unsafe extern "C" fn(H, i32, i32)) -> i32,
        stop: unsafe extern "C" fn(H) -> i32,
        timer: unsafe extern "C" fn(*mut uv_loop_s, H) -> i32,
        disarm: unsafe extern "C" fn(H) -> i32,
        update: unsafe extern "C" fn(*mut uv_loop_s),
        arm: unsafe extern "C" fn(H, Callback, u64, u64) -> i32,
        close: unsafe extern "C" fn(H, Callback),
    }
    thread_local! { static HOST: Cell<Option<Host>> = const { Cell::new(None) }; }
    pub(super) fn host(env: napi_env) -> Option<Host> {
        HOST.get().filter(|h| h.env == env)
    }
    unsafe extern "C" fn clear(data: H) {
        if host(data.cast()).is_some() {
            HOST.set(None);
        }
    }
    use output_alarm::{resolve, Storage};
    fn load(env: napi_env) -> Option<Host> {
        let uv = output_alarm::load(true)?;
        let mut event = null_mut();
        if unsafe { napi_get_uv_event_loop(env, &mut event) } != Status::napi_ok || event.is_null()
        {
            return None;
        }
        Some(Host {
            env,
            event,
            init: resolve!(c"uv_poll_init"),
            start: resolve!(c"uv_poll_start"),
            stop: resolve!(c"uv_poll_stop"),
            timer: uv.init,
            disarm: resolve!(c"uv_timer_stop"),
            update: uv.update_time,
            arm: uv.start,
            close: uv.close,
        })
    }

    pub(super) fn open(env: napi_env) {
        let Some(h) = load(env) else {
            return;
        };
        unsafe {
            #[cfg(target_os = "linux")]
            {
                unsafe extern "C" {
                    fn syscall(n: i64, ...) -> i64;
                }
                use std::os::fd::{FromRawFd, OwnedFd};
                let fd = syscall(434, std::process::id(), 0u32) as i32;
                if fd < 0 {
                    return;
                }
                drop(OwnedFd::from_raw_fd(fd));
            }
            if napi_add_env_cleanup_hook(env, Some(clear), env.cast()) == Status::napi_ok {
                HOST.set(Some(h));
            }
        }
    }

    #[derive(Default)]
    pub(crate) struct Wait {
        next: Cell<Option<([i32; 3], Option<Instant>)>>,
        failed: Cell<bool>,
        // Active owns Wait through all uv_close callbacks, even on cancellation.
        owned: [Cell<Option<std::os::fd::OwnedFd>>; 3],
    }
    impl Wait {
        pub(crate) fn retain(&self, slot: usize, fd: impl Into<std::os::fd::OwnedFd>) -> i32 {
            use std::os::fd::AsRawFd;
            let fd = fd.into();
            let raw = fd.as_raw_fd();
            self.owned[slot].set(Some(fd));
            raw
        }
        pub(crate) async fn wait(
            &self,
            fds: [i32; 3],
            deadline: Option<Instant>,
        ) -> Result<(), i64> {
            let mut first = true;
            std::future::poll_fn(|_| {
                if self.failed.get() {
                    return Poll::Ready(Err(5));
                }
                if first {
                    first = false;
                    self.next.set(Some((fds, deadline)));
                    Poll::Pending
                } else {
                    Poll::Ready(Ok(()))
                }
            })
            .await
        }
        pub(super) fn recycler(&self, v: &String) -> Option<fn(Vec<u8>)> {
            pruv_proc_output::Scope::current(v)
        }
    }

    type Answer = Option<PruvExternalString>;
    type Op = Pin<Box<dyn Future<Output = napi::Result<Answer>>>>;
    #[repr(C)]
    struct Handle {
        storage: Storage,
        owner: *mut Active,
        fd: i32,
        active: bool,
    }
    struct Active {
        host: Host,
        cx: Rc<Wait>,
        op: Option<Op>,
        lane: Option<Lane>,
        result: napi_deferred,
        handles: [*mut Handle; 4],
        pending: usize,
        scope_failures: u8,
        hook: napi_async_cleanup_hook_handle,
        context: napi_async_context,
        deadline: Option<Instant>,
    }
    unsafe extern "C" fn closed(raw: H) {
        let h = Box::from_raw(raw.cast::<Handle>());
        let a = &mut *h.owner;
        a.pending -= 1;
        if a.pending == 0 {
            if !a.hook.is_null() {
                napi_remove_async_cleanup_hook(a.hook);
            }
            drop(Box::from_raw(h.owner));
        }
    }
    unsafe extern "C" fn cleanup(_: napi_async_cleanup_hook_handle, data: H) {
        let a = &mut *data.cast::<Active>();
        if a.op.is_none() {
            return;
        }
        // Before the first tick only the timer exists. Drop the unpolled
        // future without starting a child during environment shutdown.
        if a.deadline.is_none() && a.pending == 1 {
            a.op.take();
            (a.host.close)(a.handles[3].cast(), closed);
        } else {
            a.drive(true, true);
        }
    }
    unsafe extern "C" fn wake(raw: H, status: i32, _: i32) {
        let a = &mut *(*raw.cast::<Handle>()).owner;
        a.drive(status < 0, false);
    }
    unsafe extern "C" fn timer(raw: H) {
        (*(*raw.cast::<Handle>()).owner).deadline = None;
        wake(raw, 0, 0)
    }
    impl Active {
        unsafe fn arm(&mut self, fds: [i32; 3], deadline: Option<Instant>) -> bool {
            let h = self.host;
            for (i, fd) in fds.into_iter().enumerate() {
                if fd < 0 {
                    continue;
                }
                if self.handles[i].is_null() {
                    let raw = Box::into_raw(Box::new(Handle {
                        storage: [MaybeUninit::uninit(); 32],
                        owner: self,
                        fd,
                        active: false,
                    }));
                    if (h.init)(h.event, raw.cast(), fd) != 0 {
                        drop(Box::from_raw(raw));
                        return false;
                    }
                    self.handles[i] = raw;
                    self.pending += 1;
                }
                let raw = self.handles[i];
                if (*raw).fd != fd || (h.start)(raw.cast(), 1, wake) != 0 {
                    return false;
                }
                (*raw).active = true;
            }
            // After a group kill only the original exit notification matters.
            let Some(deadline) = deadline else {
                return self.deadline.take().is_none() || (h.disarm)(self.handles[3].cast()) == 0;
            };
            if self.deadline == Some(deadline) && Instant::now() < deadline {
                return true;
            }
            self.deadline = Some(deadline);
            (h.update)(h.event);
            let delay = deadline
                .saturating_duration_since(Instant::now())
                .as_nanos()
                .div_ceil(1_000_000);
            (h.arm)(self.handles[3].cast(), timer, delay as u64, 0) == 0
        }
        unsafe fn drive(&mut self, mut failed: bool, teardown: bool) {
            if self.op.is_none() {
                return;
            }
            let h = self.host;
            let outcome = loop {
                for &raw in &self.handles[..3] {
                    if !raw.is_null() && (*raw).active {
                        (h.stop)(raw.cast());
                        (*raw).active = false;
                    }
                }
                self.cx.failed.set(failed);
                let progress = checked(|| {
                    let _scope = pruv_proc_output::enter();
                    self.op
                        .as_mut()
                        .unwrap()
                        .as_mut()
                        .poll(&mut Context::from_waker(Waker::noop()))
                });
                match progress {
                    Ok(Poll::Pending) => {
                        if let Some((fds, deadline)) = self.cx.next.take() {
                            if self.arm(fds, deadline) {
                                return;
                            }
                        }
                        failed = true;
                    }
                    Ok(Poll::Ready(answer)) => break answer,
                    Err(e) => break Err(e),
                }
            };
            // Rejection and lane advancement also need a valid V8 scope.
            // Retries discard the outcome and carry only the error. A third scope failure is fatal by design.
            let mut handles = null_mut();
            if !teardown {
                if let Err(error) = napi::check_status!(napi_open_handle_scope(h.env, &mut handles)) {
                    if self.scope_failures < 2 && (h.arm)(self.handles[3].cast(), timer, 0, 0) == 0 {
                        self.scope_failures += 1;
                        self.op = Some(Box::pin(std::future::ready(Err(error))));
                        return;
                    }
                    Env::from_raw(h.env).fatal_error("pruv", "cannot enter JS scope for rejection");
                    return;
                }
            }
            self.op.take();
            for &raw in &self.handles {
                if !raw.is_null() {
                    (h.close)(raw.cast(), closed);
                }
            }
            if teardown {
                return;
            }
            let result = self.result;
            let lane = self.lane;
            let context = self.context;
            let mut job = OutputJob {
                job: Job {
                    run: Some(|| -> napi::Result<Answer> { unreachable!() }),
                    queue: lane,
                },
                result,
            };
            let finish = move || -> napi::Result<()> {
                let mut scope = null_mut();
                let mut resource = null_mut();
                let opened = napi::check_status!(napi_create_object(h.env, &mut resource))
                    .and_then(|_| {
                        napi::check_status!(napi_open_callback_scope(
                            h.env, resource, context, &mut scope
                        ))
                    });
                let completed = match opened {
                    Ok(()) => match outcome {
                        Ok(v) => job.resolve(Env::from_raw(h.env), v),
                        Err(e) => job.reject(Env::from_raw(h.env), e),
                    },
                    Err(e) => Err(e),
                };
                let settled = completed.map(|_| ()).or_else(|e| {
                    let mut pending = false;
                    napi::check_status!(napi_is_exception_pending(h.env, &mut pending))?;
                    if pending {
                        let mut reason = null_mut();
                        napi::check_status!(napi_get_and_clear_last_exception(h.env, &mut reason))?;
                        napi::check_status!(napi_reject_deferred(h.env, result, reason))
                    } else {
                        job.reject(Env::from_raw(h.env), e).map(|_| ())
                    }
                });
                let advanced = job.finally(Env::from_raw(h.env));
                if !scope.is_null() {
                    napi_close_callback_scope(h.env, scope);
                }
                settled.and(advanced)
            };
            if let Err(error) = finish() {
                Env::from_raw(h.env).fatal_exception(error);
            }
            napi_close_handle_scope(h.env, handles);
            napi_async_destroy(h.env, context);
        }
    }

    pub(super) fn start<F: Future<Output = napi::Result<Answer>> + 'static>(
        env: &Env,
        host: Host,
        lane: Option<Lane>,
        make: impl FnOnce(Rc<Wait>) -> F,
    ) -> napi::Result<PromiseRaw<'static, Answer>> {
        unsafe {
            let e = env.raw();
            let mut name = null_mut();
            napi::check_status!(napi_create_string_utf8(
                e,
                c"pruv.command".as_ptr(),
                12,
                &mut name
            ))?;
            let mut context = null_mut();
            napi::check_status!(napi_async_init(e, null_mut(), name, &mut context))?;
            let cx = Rc::new(Wait::default());
            let a = Box::into_raw(Box::new(Active {
                host,
                op: Some(Box::pin(make(cx.clone()))),
                cx,
                lane,
                result: null_mut(),
                handles: [null_mut(); 4],
                pending: 0,
                scope_failures: 0,
                hook: null_mut(),
                context,
                deadline: None,
            }));
            let raw = Box::into_raw(Box::new(Handle {
                storage: [MaybeUninit::uninit(); 32],
                owner: a,
                fd: -1,
                active: false,
            }));
            if (host.timer)(host.event, raw.cast()) != 0 {
                drop(Box::from_raw(raw));
                drop(Box::from_raw(a));
                napi_async_destroy(e, context);
                return Err(napi::Error::from_reason("timer initialization failed"));
            }
            (*a).handles[3] = raw;
            (*a).pending = 1;
            let mut promise = null_mut();
            if napi_add_async_cleanup_hook(e, Some(cleanup), a.cast(), &raw mut (*a).hook)
                != Status::napi_ok
                || (host.arm)(raw.cast(), timer, 0, 0) != 0
                || napi_create_promise(e, &raw mut (*a).result, &mut promise) != Status::napi_ok
            {
                (*a).op.take();
                (host.close)(raw.cast(), closed);
                napi_async_destroy(e, context);
                return Err(napi::Error::from_reason("command registration failed"));
            }
            Ok(PromiseRaw::new(e, promise))
        }
    }
}
