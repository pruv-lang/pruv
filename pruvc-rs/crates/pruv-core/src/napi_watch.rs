// R-7-11. Only queue native data across threads. All JS references stay on
// the owning thread, partitioned by environment (including worker threads).
mod watch_binding {
    use napi::{bindgen_prelude::*, check_status, sys::*, JsValue, ValueType};
    use napi_derive::napi;
    use pruv_watch::{self as w, Kind, Reason};
    use std::{cell::RefCell, collections::HashMap, ffi::c_void, ptr::null_mut, sync::Arc};

    type Key = (usize, u64);
    struct Entry {
        watch: w::Watch,
        weak: napi_ref,
        ready: Option<napi_deferred>,
    }
    struct Host {
        queue: Arc<Queue>,
        symbol: napi_ref,
        watches: HashMap<u64, Entry>,
    }
    thread_local! {
        static HOSTS: RefCell<HashMap<usize, Host>> = RefCell::default();
    }

    struct Queue(usize);
    struct Message(u64, Option<w::Batch>);
    impl Queue {
        fn send(&self, msg: Message) -> bool {
            let ptr = Box::into_raw(Box::new(msg));
            unsafe {
                if napi_call_threadsafe_function(
                    self.0 as _,
                    ptr.cast(),
                    ThreadsafeFunctionCallMode::nonblocking,
                ) == napi::sys::Status::napi_ok
                {
                    return true;
                }
                drop(Box::from_raw(ptr));
            }
            false // The backend implicitly acknowledges rejected deliveries.
        }
    }
    impl w::Sink for Queue {
        fn deliver(&self, id: u64, batch: w::Batch) -> bool {
            self.send(Message(id, Some(batch)))
        }
        fn ready(&self, id: u64) {
            self.send(Message(id, None));
        }
    }

    unsafe extern "C" fn cleanup(data: *mut c_void) {
        let host = HOSTS.with(|h| h.borrow_mut().remove(&(data as usize)));
        if let Some(host) = host {
            // Watch::drop waits for all producers before aborting the queue.
            drop(host.watches);
            unsafe {
                napi_release_threadsafe_function(
                    host.queue.0 as _,
                    ThreadsafeFunctionReleaseMode::abort,
                );
            }
        }
    }

    fn value(env: napi_env, r: napi_ref) -> Result<napi_value> {
        let mut v = null_mut();
        check_status!(unsafe { napi_get_reference_value(env, r, &mut v) })?;
        Ok(v)
    }

    fn host(env: napi_env) -> Result<(Arc<Queue>, napi_value)> {
        let key = env as usize;
        if let Some((queue, symbol)) =
            HOSTS.with(|h| h.borrow().get(&key).map(|h| (h.queue.clone(), h.symbol)))
        {
            return Ok((queue, value(env, symbol)?));
        }
        unsafe {
            let label = ToNapiValue::to_napi_value(env, "PruvWatch")?;
            let mut symbol = null_mut();
            let mut reference = null_mut();
            check_status!(napi_create_symbol(env, label, &mut symbol))?;
            check_status!(napi_create_reference(env, symbol, 1, &mut reference))?;
            let mut tsfn = null_mut();
            check_status!(napi_create_threadsafe_function(
                env,
                null_mut(),
                null_mut(),
                label,
                0,
                1,
                null_mut(),
                None,
                null_mut(),
                Some(dispatch),
                &mut tsfn
            ))?;
            if let Err(error) =
                check_status!(napi_unref_threadsafe_function(env, tsfn)).and_then(|_| {
                    check_status!(napi_add_env_cleanup_hook(env, Some(cleanup), env.cast()))
                })
            {
                napi_release_threadsafe_function(tsfn, ThreadsafeFunctionReleaseMode::abort);
                napi_delete_reference(env, reference);
                return Err(error);
            }
            let queue = Arc::new(Queue(tsfn as usize));
            HOSTS.with(|h| {
                h.borrow_mut().insert(
                    key,
                    Host {
                        queue: queue.clone(),
                        symbol: reference,
                        watches: HashMap::new(),
                    },
                )
            });
            Ok((queue, symbol))
        }
    }

    fn resolve(env: napi_env, ready: Option<napi_deferred>) -> Result<()> {
        if let Some(d) = ready {
            unsafe {
                let mut v = null_mut();
                check_status!(napi_get_undefined(env, &mut v))?;
                check_status!(napi_resolve_deferred(env, d, v))?;
            }
        }
        Ok(())
    }

    fn close((key, id): Key, explicit: bool) -> Result<()> {
        let removed = HOSTS.with(|h| {
            let mut hosts = h.borrow_mut();
            let host = hosts.get_mut(&key)?;
            Some((host.watches.remove(&id)?, host.symbol))
        });
        if let Some((entry, symbol)) = removed {
            let env = key as napi_env;
            // Drop closes synchronously. A Windows cancel timeout still releases the handle.
            drop(entry.watch);
            let object = explicit.then(|| value(env, entry.weak));
            unsafe {
                napi_delete_reference(env, entry.weak);
            }
            resolve(env, entry.ready)?;
            if let Some(object) = object {
                let mut deleted = false;
                unsafe {
                    napi_delete_property(env, object?, value(env, symbol)?, &mut deleted);
                }
            }
        }
        Ok(())
    }

    #[napi]
    pub struct PruvWatch {
        key: Key,
    }
    impl Drop for PruvWatch {
        fn drop(&mut self) {
            let _ = close(self.key, false);
        }
    }
    #[napi]
    impl PruvWatch {
        #[napi]
        pub fn close(&self) -> Result<()> {
            close(self.key, true)
        }
    }

    unsafe extern "C" fn dispatch(env: napi_env, _: napi_value, _: *mut c_void, data: *mut c_void) {
        let Message(id, batch) = *unsafe { Box::from_raw(data.cast::<Message>()) };
        let ack = batch.is_some();
        if !env.is_null() && deliver(env, id, batch).is_err() {
            unsafe {
                let mut pending = false;
                let mut err = null_mut();
                if napi_is_exception_pending(env, &mut pending) == napi::sys::Status::napi_ok
                    && pending
                    && napi_get_and_clear_last_exception(env, &mut err)
                        == napi::sys::Status::napi_ok
                    && !err.is_null()
                {
                    napi_fatal_exception(env, err);
                }
            }
        }
        if ack {
            w::ack(id);
        }
    }

    fn deliver(env: napi_env, id: u64, batch: Option<w::Batch>) -> Result<()> {
        let key = env as usize;
        let slot = HOSTS.with(|h| {
            let mut hosts = h.borrow_mut();
            let host = hosts.get_mut(&key)?;
            let entry = host.watches.get_mut(&id)?;
            let ready = if batch.as_ref().is_none_or(|b| b.kind == Kind::Stopped) {
                entry.ready.take()
            } else {
                None
            };
            Some((entry.weak, host.symbol, ready))
        });
        let Some((weak, symbol, ready)) = slot else {
            return Ok(());
        };
        // Promise hooks may close the watch and invalidate its weak reference.
        let Some(batch) = batch else {
            return resolve(env, ready);
        };
        let object = value(env, weak)?;
        resolve(env, ready)?;
        if object.is_null() {
            return close((key, id), false);
        }
        let kind = match batch.kind {
            Kind::Names => "names",
            Kind::Changed => "changed",
            Kind::Rescan => "rescan",
            Kind::Stopped => "stopped",
        };
        let reason = batch.reason.map(|r| match r {
            Reason::Nameless => "nameless",
            Reason::OsOverflow => "os_overflow",
            Reason::NameCap => "name_cap",
            Reason::Deleted => "deleted",
            Reason::Limit => "limit",
            Reason::Error => "error",
        });
        unsafe {
            let mut arg = null_mut();
            check_status!(napi_create_object(env, &mut arg))?;
            let fields = [
                prop(c"kind".as_ptr(), ToNapiValue::to_napi_value(env, kind)?),
                prop(
                    c"names".as_ptr(),
                    ToNapiValue::to_napi_value(env, batch.names.map(Buffer::from))?,
                ),
                prop(
                    c"count".as_ptr(),
                    ToNapiValue::to_napi_value(env, batch.count)?,
                ),
                prop(
                    c"hidden".as_ptr(),
                    ToNapiValue::to_napi_value(env, batch.hidden)?,
                ),
                prop(
                    c"overflow".as_ptr(),
                    ToNapiValue::to_napi_value(env, batch.overflow)?,
                ),
                prop(c"reason".as_ptr(), ToNapiValue::to_napi_value(env, reason)?),
            ];
            check_status!(napi_define_properties(
                env,
                arg,
                fields.len(),
                fields.as_ptr()
            ))?;
            let mut callback = null_mut();
            check_status!(napi_get_property(
                env,
                object,
                value(env, symbol)?,
                &mut callback
            ))?;
            if HOSTS.with(|h| {
                h.borrow()
                    .get(&key)
                    .is_some_and(|h| h.watches.contains_key(&id))
            }) {
                check_status!(napi_call_function(
                    env,
                    object,
                    callback,
                    1,
                    &arg,
                    null_mut()
                ))?;
            }
        }
        Ok(())
    }

    fn prop(utf8name: *const std::ffi::c_char, value: napi_value) -> napi_property_descriptor {
        napi_property_descriptor {
            utf8name,
            name: null_mut(),
            method: None,
            getter: None,
            setter: None,
            value,
            attributes: napi::sys::PropertyAttributes::enumerable,
            data: null_mut(),
        }
    }

    fn object(v: Unknown<'_>) -> Result<Object<'_>> {
        if v.get_type()? != ValueType::Object || v.is_array()? {
            return Err(Error::from_reason("expected options object"));
        }
        unsafe { v.cast() }
    }
    fn field<'a, T: FromNapiValue + TypeName>(obj: &Object<'a>, name: &str) -> Result<Option<T>> {
        let v: Unknown = obj.get_named_property(name)?;
        let ty = v.get_type()?;
        if ty == ValueType::Undefined {
            return Ok(None);
        }
        if T::value_type() != ValueType::Unknown && T::value_type() != ty {
            return Err(Error::from_reason("invalid watch option"));
        }
        unsafe { v.cast().map(Some) }
    }
    fn strings(obj: &Object<'_>, name: &str) -> Result<Option<Vec<Box<[u8]>>>> {
        let Some(v) = field::<Unknown>(obj, name)? else {
            return Ok(None);
        };
        if !v.is_array()? {
            return Err(Error::from_reason("expected string array"));
        }
        let a: Object = unsafe { v.cast()? };
        (0..a.get_array_length()?)
            .map(|i| {
                let text: String = a.get_element(i)?;
                Ok(text.into_bytes().into_boxed_slice())
            })
            .collect::<Result<_>>()
            .map(Some)
    }
    fn options(
        path: Unknown,
        opts: Unknown,
        cb: Unknown,
    ) -> Result<(String, w::Options, w::Rules)> {
        if path.get_type()? != ValueType::String {
            return Err(Error::from_reason("expected watch path"));
        }
        let path: String = unsafe { path.cast()? };
        if path.is_empty() || path.contains('\0') || cb.get_type()? != ValueType::Function {
            return Err(Error::from_reason("invalid watch path or callback"));
        }
        let obj = object(opts)?;
        let mut o = w::Options::default();
        o.recursive = field(&obj, "recursive")?.unwrap_or(false);
        o.count_only = field(&obj, "countOnly")?.unwrap_or(false);
        o.trailing = field(&obj, "trailing")?.unwrap_or(false);
        if let Some(ms) = field(&obj, "windowMs")? {
            o.window =
                std::time::Duration::from_millis(super::integer(ms, 0., u32::MAX as f64)? as u64);
        }
        if let Some(n) = field(&obj, "maxNames")? {
            o.max_names = super::integer(n, 0., u32::MAX as f64)? as u32;
        }
        let mut r = w::Rules::default();
        r.names = strings(&obj, "names")?.map(|names| names.into_iter().collect());
        r.ignore_suffixes = strings(&obj, "ignoreSuffixes")?.unwrap_or_default();
        if let Some(hide) = field(&obj, "hide")? {
            let hide = object(hide)?;
            r.hide_dot = field(&hide, "dot")?.unwrap_or(false);
            r.hide_components = strings(&hide, "components")?
                .unwrap_or_default()
                .into_iter()
                .collect();
        }
        Ok((path, o, r))
    }

    #[napi(js_name = "watchOpen", ts_return_type = "PruvWatch")]
    pub fn watch_open(
        env: Env,
        path: Unknown,
        opts: Unknown,
        callback: Unknown,
    ) -> Result<Unknown<'static>> {
        let raw = env.raw();
        let fail = |code| {
            let _ = env.throw_error("cannot open directory watch", Some(code));
            Error::new(napi::Status::PendingException, code)
        };
        let (path, o, r) = options(path, opts, callback).map_err(|_| fail("invalid"))?;
        let (queue, symbol) = host(raw)?;
        use w::OpenError::*;
        let watch = w::open(path.as_ref(), o, r, queue).map_err(|e| {
            fail(match e {
                NotFound => "not_found",
                NotDirectory => "not_directory",
                Access => "access",
                Limit => "limit",
                Invalid => "invalid",
                Io(_) => "io",
            })
        })?;
        let key = (raw as usize, watch.id());
        unsafe {
            let obj = ToNapiValue::to_napi_value(raw, PruvWatch { key })?;
            let mut deferred = null_mut();
            let mut promise = null_mut();
            check_status!(napi_create_promise(raw, &mut deferred, &mut promise))?;
            let properties = [
                prop(c"ready".as_ptr(), promise),
                napi_property_descriptor {
                    name: symbol,
                    attributes: napi::sys::PropertyAttributes::configurable,
                    ..prop(null_mut(), callback.raw())
                },
            ];
            check_status!(napi_define_properties(
                raw,
                obj,
                properties.len(),
                properties.as_ptr()
            ))?;
            let mut weak = null_mut();
            check_status!(napi_create_reference(raw, obj, 0, &mut weak))?;
            HOSTS.with(|h| {
                h.borrow_mut().get_mut(&key.0).unwrap().watches.insert(
                    key.1,
                    Entry {
                        watch,
                        weak,
                        ready: Some(deferred),
                    },
                )
            });
            Unknown::from_napi_value(raw, obj)
        }
    }
}
