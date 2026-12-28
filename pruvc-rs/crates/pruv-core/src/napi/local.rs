    use super::*;
    use super::super::Watch;
    use super::super::super::{pruv_state::Lease, reactor};
    use std::{future::Future, sync::Arc};

    // A worker environment can be unloaded with unresolved promises. Its
    // resolver references, unlike a deferred, can be freed without running JS.
    enum LocalPromise {
        Main(sys::napi_env, sys::napi_deferred),
        Worker(Resolver),
    }
    impl LocalPromise {
        fn new<J>(env: &Env) -> napi::Result<(PromiseRaw<'static, J>, Self)> {
            let raw = env.raw();
            if napi::bindgen_prelude::async_task_promise_settle_mode(raw) != "deferred" {
                return promise(env).map(|(p, r)| (p, Self::Worker(r)));
            }
            let (mut result, mut value) = (null_mut(), null_mut());
            check_status!(unsafe { sys::napi_create_promise(raw, &mut result, &mut value) })?;
            Ok((PromiseRaw::new(raw, value), Self::Main(raw, result)))
        }

        fn settle(&self, reject: bool, value: sys::napi_value) -> napi::Result<()> {
            match self {
                Self::Worker(r) => r.settle(reject, value),
                Self::Main(env, d) => check_status!(unsafe {
                    if reject { sys::napi_reject_deferred(*env, *d, value) }
                    else { sys::napi_resolve_deferred(*env, *d, value) }
                }),
            }
        }
    }

    struct LocalCall {
        context: Context,
        signal: Option<Signal>,
        aborted: Rc<Cell<bool>>,
        promise: LocalPromise,
        delivery: Delivery,
    }

    type Hold<S> = (Lease<S>, Watch);
    pub(in super::super::super) fn live_ready<S, T, J, F>(
        env: Env, host: reactor::Host, signal: Option<Object<'_>>, hold: Hold<S>,
        make: impl FnOnce(Rc<reactor::LiveWait>, Arc<Mutex<Hold<S>>>) -> F,
        deliver: fn(&Env, T, &mut Hold<S>) -> napi::Result<J>,
    ) -> napi::Result<PromiseRaw<'static, J>>
    where
        S: Send + 'static, T: Send + 'static, J: ToNapiValue + 'static,
        F: Future<Output = napi::Result<T>> + 'static,
    {
        let raw = env.raw();
        let cx = Rc::new(reactor::LiveWait::default());
        let abort_bit = Rc::new(Cell::new(false));
        let signal = if let Some(signal) = signal {
            let value = derive(raw, signal.raw())?;
            if aborted(raw, value)? { return rejected(raw); }
            let (listener, reference) = listen(raw, value)?;
            let guard = Signal(raw, reference);
            let bit = abort_bit.clone();
            // As in the pool, delivery abort skips a read that has not started
            // and only rejects one that has.
            listener.on_abort(move || bit.set(true));
            if abort_bit.get() || aborted(raw, value)? { return rejected(raw); }
            Some(guard)
        } else { None };
        let context = Context::new(raw)?;
        let owner = Arc::new(Mutex::new(hold));
        let op = make(cx.clone(), owner.clone());
        let delivery: Delivery = Box::new(move |env, payload| {
            let mut hold = owner.lock().unwrap_or_else(|e| e.into_inner());
            let Some(payload) = payload else {
                // Even a never-polled writer must fail its lease and reap the child.
                hold.0.get();
                hold.1.discard();
                return Ok(null_mut());
            };
            let value = *payload.downcast::<T>().expect("Pruv loop result type");
            let value = deliver(env, value, &mut hold)?;
            unsafe { ToNapiValue::to_napi_value(env.raw(), value) }
        });
        let (promise, resolver) = LocalPromise::new(&env)?;
        let deferred = match &resolver {
            LocalPromise::Main(_, d) => *d,
            LocalPromise::Worker(_) => null_mut(),
        };
        let call = LocalCall { context, signal, aborted: abort_bit.clone(), promise: resolver, delivery };
        // macOS and Windows: a 0 ms timer turn costs a reply round trip there, on
        // Linux it does not. A signal may abort before the first turn and leave
        // the lease as is.
        let eager = cfg!(any(target_os = "macos", windows)) && call.signal.is_none();
        let registered = reactor::start_live(host, cx, eager, async move {
            // Cancellation before the first tick leaves the lease untouched.
            if abort_bit.get() { return Err(super::super::cancelled()); }
            op.await.map(|v| Box::new(v) as Payload)
        },
            move |outcome| Local { env: raw }.finish(call, outcome));
        if let Err(error) = registered {
            // As in submit_output, nobody received this promise. Release
            // the native deferred while the JS environment is still live.
            if !deferred.is_null() {
                let mut nil = null_mut();
                unsafe {
                    if sys::napi_get_undefined(raw, &mut nil) == sys::Status::napi_ok {
                        sys::napi_resolve_deferred(raw, deferred, nil);
                    }
                }
            }
            return Err(error);
        }
        Ok(promise)
    }

    struct Local { env: sys::napi_env }
    impl Local {
        fn finish(&self, mut call: LocalCall, outcome: Option<napi::Result<Payload>>) {
            let Some(outcome) = outcome else {
                if let Some(signal) = &mut call.signal { signal.discard(); }
                let _ = (call.delivery)(&Env::from_raw(self.env), None);
                return;
            };
            // Release a rejected call before closing its callback scope,
            // which can run the caller's catch handler inline.
            if call.aborted.get() || outcome.is_err() {
                drop(std::mem::replace(&mut call.delivery, Box::new(|_, _| Ok(null_mut()))));
            }
            //@settle
            if let Err(error) = settled { let _ = env.fatal_exception(error); }
        }
    }
