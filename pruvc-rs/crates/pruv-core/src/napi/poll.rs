    type Interests = [(i32, i16); 4];

    // Before libuv 1.48 a 0 ms timer started from a timer callback runs in the
    // same pass, so chained reads would starve the loop. Use the pool there.
    pub(super) fn live_host(env: napi_env) -> Option<Host> {
        static YIELDS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let yields = *YIELDS.get_or_init(|| {
            fn version() -> Option<u32> {
                let version: unsafe extern "C" fn() -> u32 = resolve!(c"uv_version");
                Some(unsafe { version() })
            }
            version() >= Some(0x013000)
        });
        host(env).filter(|_| yields)
    }
    #[derive(Default)]
    pub(crate) struct LiveWait {
        next: Cell<Option<Interests>>,
        failed: Cell<bool>,
        reads: Cell<u8>,
    }

    impl LiveWait {
        pub(crate) async fn turn(&self) -> bool {
            if self.reads.get() == 32 && !self.pause().await {
                return false;
            }
            self.reads.set(self.reads.get() + 1);
            true
        }

        pub(crate) async fn pause(&self) -> bool {
            self.wait_live([(-1, 0); 4]).await
        }

        pub(crate) async fn wait_live(&self, fds: Interests) -> bool {
            let mut first = true;
            std::future::poll_fn(|_| {
                if first {
                    first = false;
                    self.next.set(Some(fds));
                    Poll::Pending
                } else {
                    Poll::Ready(!self.failed.get())
                }
            }).await
        }
    }

    type LiveResult = napi::Result<Box<dyn std::any::Any + Send>>;
    type LiveOp = Pin<Box<dyn Future<Output = LiveResult>>>;
    type Finish = Box<dyn FnOnce(Option<LiveResult>)>;

    #[repr(C)]
    struct LiveHandle {
        storage: Storage,
        owner: *mut LiveTask,
    }
    struct LiveTask {
        host: Host,
        cx: Rc<LiveWait>,
        op: Option<LiveOp>,
        finish: Option<Finish>,
        timer: *mut LiveHandle,
        polls: [*mut LiveHandle; 4],
        wake: Option<std::os::fd::OwnedFd>,
        pending: usize,
        scope_failures: u8,
        hook: napi_async_cleanup_hook_handle,
    }

    // The timer pins the allocation throughout execution. After settlement
    // the final close callback releases the hook, even during worker exit.
    unsafe extern "C" fn live_closed(raw: H) {
        let handle = Box::from_raw(raw.cast::<LiveHandle>());
        let task = handle.owner;
        (*task).pending -= 1;
        if (*task).pending == 0 {
            let hook = (*task).hook;
            drop(Box::from_raw(task));
            if !hook.is_null() { napi_remove_async_cleanup_hook(hook); }
        }
    }

    unsafe extern "C" fn live_cleanup(_: napi_async_cleanup_hook_handle, data: H) {
        let task = data.cast::<LiveTask>();
        if let Some(finish) = (*task).close() {
            finish(None);
        }
    }

    // POLLERR can be delivered as UV_EBADF. The zero-time poll in ready()
    // decides what happened, including a closed stdin after a short write.
    unsafe extern "C" fn live_wake(raw: H, _: i32, _: i32) {
        live_tick(raw);
    }

    unsafe extern "C" fn live_tick(raw: H) {
        let task = (*raw.cast::<LiveHandle>()).owner;
        let h = (*task).host;
        let Some(outcome) = (*task).drive() else { return; };
        let mut handles = null_mut();
        if let Err(error) = napi::check_status!(napi_open_handle_scope(h.env, &mut handles)) {
            if (*task).scope_failures < 2 && (h.arm)((*task).timer.cast(), live_tick, 1, 0) == 0 {
                (*task).scope_failures += 1;
                (*task).op = Some(Box::pin(std::future::ready(Err(error))));
                return;
            }
            Env::from_raw(h.env).fatal_error("pruv", "cannot enter JS scope for rejection");
            return;
        }
        // The callback may run .then and initiate cleanup. Release the
        // future, including its lease guard, before entering any JS.
        if let Some(finish) = (*task).close() {
            finish(Some(outcome));
        }
        napi_close_handle_scope(h.env, handles);
    }

    impl LiveTask {
        fn handle(owner: *mut Self) -> *mut LiveHandle {
            Box::into_raw(Box::new(LiveHandle {
                storage: [MaybeUninit::uninit(); 32],
                owner,
            }))
        }

        unsafe fn stop(&mut self) {
            for raw in std::mem::replace(&mut self.polls, [null_mut(); 4]) {
                if !raw.is_null() {
                    (self.host.stop)(raw.cast());
                    (self.host.close)(raw.cast(), live_closed);
                }
            }
        }

        unsafe fn close(&mut self) -> Option<Finish> {
            let finish = self.finish.take()?;
            self.stop();
            (self.host.close)(self.timer.cast(), live_closed);
            self.op.take();
            self.wake.take();
            Some(finish)
        }

        unsafe fn arm_live(&mut self, fds: Interests) -> bool {
            use std::os::fd::{AsRawFd, BorrowedFd};
            let h = self.host;
            if fds.iter().all(|(fd, _)| *fd < 0) {
                (h.update)(h.event);
                return (h.arm)(self.timer.cast(), live_tick, 1, 0) == 0;
            }
            for (i, (mut fd, events)) in fds.into_iter().enumerate() {
                if fd < 0 { continue; }
                if i == 1 {
                    // The Watch owns the original. libuv requires one fd per
                    // active poll, including calls that share one Cancel.
                    if self.wake.is_none() {
                        let Ok(copy) = BorrowedFd::borrow_raw(fd).try_clone_to_owned() else {
                            return false;
                        };
                        self.wake = Some(copy);
                    }
                    fd = self.wake.as_ref().unwrap().as_raw_fd();
                }
                let raw = Self::handle((*self.timer).owner);
                if (h.init)(h.event, raw.cast(), fd) != 0 {
                    drop(Box::from_raw(raw));
                    return false;
                }
                self.polls[i] = raw;
                self.pending += 1;
                // poll(2) POLLOUT = 4, libuv UV_WRITABLE = 2.
                let mask = if events & 4 != 0 { 2 } else { 1 };
                if (h.start)(raw.cast(), mask, live_wake) != 0 { return false; }
            }
            true
        }

        unsafe fn drive(&mut self) -> Option<LiveResult> {
            self.cx.reads.set(0);
            self.cx.failed.set(false);
            loop {
                // Close even on setup failure. act can release the descriptor
                // and the next read can immediately reuse its number.
                self.stop();
                let op = self.op.as_mut()?;
                match checked(|| op.as_mut().poll(&mut Context::from_waker(Waker::noop()))) {
                    Ok(Poll::Pending) => {
                        let Some(fds) = self.cx.next.take() else {
                            return Some(Err(napi::Error::from_reason("missing live wait")));
                        };
                        if self.arm_live(fds) { return None; }
                        self.cx.failed.set(true);
                    }
                    Ok(Poll::Ready(result)) => return Some(result),
                    Err(error) => return Some(Err(error)),
                }
            }
        }
    }

    pub(super) fn start_live(
        host: Host, cx: Rc<LiveWait>, op: impl Future<Output = LiveResult> + 'static,
        finish: impl FnOnce(Option<LiveResult>) + 'static,
    ) -> napi::Result<()> {
        unsafe {
            let task = Box::into_raw(Box::new(LiveTask {
                host, cx, op: Some(Box::pin(op)), finish: Some(Box::new(finish)),
                timer: null_mut(), polls: [null_mut(); 4], wake: None,
                pending: 0, scope_failures: 0, hook: null_mut(),
            }));
            let timer = LiveTask::handle(task);
            if (host.timer)(host.event, timer.cast()) != 0 {
                drop(Box::from_raw(timer));
                drop(Box::from_raw(task));
                return Err(napi::Error::from_reason("timer initialization failed"));
            }
            (*task).timer = timer;
            (*task).pending = 1;
            if napi_add_async_cleanup_hook(host.env, Some(live_cleanup), task.cast(),
                &raw mut (*task).hook) != Status::napi_ok
                || (host.arm)(timer.cast(), live_tick, 0, 0) != 0
            {
                drop((*task).close());
                return Err(napi::Error::from_reason("live loop registration failed"));
            }
            Ok(())
        }
    }
