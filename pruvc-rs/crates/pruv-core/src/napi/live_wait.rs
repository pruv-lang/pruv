    // The oldest libuv the loop executors run on (1.48).
    pub(super) const UV_FLOOR: u32 = 0x013000;

    // What a parked read and its loop executor share. `Interests` is what the
    // read waits for, `PAUSE` a wait for one later turn of the loop.
    #[derive(Default)]
    pub(crate) struct LiveWait {
        next: Cell<Option<Interests>>,
        failed: Cell<bool>,
        reads: Cell<u8>,
        // The turn taken inside the call that started the read.
        inline: Cell<bool>,
    }

    impl LiveWait {
        #[cfg(unix)]
        pub(crate) fn inline(&self) -> bool {
            self.inline.get()
        }

        pub(crate) async fn turn(&self) -> bool {
            if self.reads.get() == 32 && !self.pause().await {
                return false;
            }
            self.reads.set(self.reads.get() + 1);
            true
        }

        pub(crate) async fn pause(&self) -> bool {
            self.wait_live(PAUSE).await
        }

        pub(crate) async fn wait_live(&self, on: Interests) -> bool {
            let mut first = true;
            let mut on = Some(on);
            std::future::poll_fn(|_| {
                if first {
                    first = false;
                    self.next.set(on.take());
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

    // One read between two turns of the loop. The executor of each platform
    // (poll.rs, poll_windows.rs) parks it (`park`, `later`) and calls `run`.
    struct LiveRead {
        host: Host,
        cx: Rc<LiveWait>,
        op: Option<LiveOp>,
        finish: Finish,
    }

    // One turn of the read: it parks again or its answer is delivered.
    unsafe fn run(task: Box<LiveRead>) {
        unsafe {
            let env = task.host.env;
            let Some((task, outcome)) = drive(task) else { return; };
            let mut scope = null_mut();
            if napi_open_handle_scope(env, &mut scope) != Status::napi_ok {
                Env::from_raw(env).fatal_error("pruv", "cannot enter JS scope for a live read");
                return;
            }
            // The callback may run .then and initiate cleanup. Release the
            // future, including its lease guard, before entering any JS.
            let LiveRead { op, finish, .. } = *task;
            drop(op);
            finish(Some(outcome));
            napi_close_handle_scope(env, scope);
        }
    }

    unsafe fn drive(mut task: Box<LiveRead>) -> Option<(Box<LiveRead>, LiveResult)> {
        task.cx.reads.set(0);
        task.cx.failed.set(false);
        loop {
            let op = task.op.as_mut()?;
            match checked(|| op.as_mut().poll(&mut Context::from_waker(Waker::noop()))) {
                Ok(Poll::Pending) => {
                    let Some(on) = task.cx.next.take() else {
                        return Some((task, Err(napi::Error::from_reason("missing live wait"))));
                    };
                    let cx = task.cx.clone();
                    match unsafe { park(task, on) } {
                        Ok(()) => return None,
                        Err(back) => {
                            task = back;
                            cx.failed.set(true);
                        }
                    }
                }
                Ok(Poll::Ready(result)) => return Some((task, result)),
                Err(error) => return Some((task, Err(error))),
            }
        }
    }

    // `eager`: nothing can call the read off before its first turn, so it runs
    // inside this call and is parked at once.
    pub(super) fn start_live(
        host: Host, cx: Rc<LiveWait>, eager: bool,
        op: impl Future<Output = LiveResult> + 'static,
        finish: impl FnOnce(Option<LiveResult>) + 'static,
    ) -> napi::Result<()> {
        let mut task = Box::new(LiveRead { host, cx, op: Some(Box::pin(op)), finish: Box::new(finish) });
        unsafe {
            if eager {
                let cx = task.cx.clone();
                cx.inline.set(true);
                let first = drive(task);
                cx.inline.set(false);
                let Some((mut back, outcome)) = first else {
                    return Ok(());
                };
                // A read that ends at once is still delivered from the loop.
                back.op = Some(Box::pin(std::future::ready(outcome)));
                task = back;
            }
            later(task).map_err(|_| napi::Error::from_reason("live loop registration failed"))
        }
    }
