use super::*;

// R-7-9d: a native state class owns its Pruv value between calls. Each call
// leases the value: a take consumes it, a borrow returns it after the call. A
// call that fails or is cancelled after it received a mutable borrow leaves the
// state failed. A call that never started gives the value back. An asynchronous
// call drops its lease on the JS thread, after its Promise settles. V8 is told
// the estimated size of a large state while its class object holds a value, so
// that it collects such states soon enough.
const STATE: &str = r#"
    pub(super) mod pruv_state {
        use napi::bindgen_prelude::{ToNapiValue, TypeName};
        use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
        use std::sync::atomic::{AtomicI64, Ordering};
        use super::super::pruv_impl::pruv_heap::{self, Heap};

        pub enum Slot<S> { Ready(S), Busy, Failed, Consumed }

        pub struct Inner<S> {
            slot: Mutex<Slot<S>>,
            measure: fn(&S) -> usize,
            // The environment and JS thread of the class object, set by the first report.
            host: OnceLock<(usize, usize)>,
            // What V8 has been told; -1 once the class object is finalized.
            told: AtomicI64,
        }
        pub type Shared<S> = Arc<Inner<S>>;

        // Tells threads apart more cheaply than std::thread::current().
        fn thread() -> usize {
            thread_local!(static HERE: u8 = const { 0 });
            HERE.with(|here| here as *const u8 as usize)
        }

        // The class object's hold on a state. napi-rs drops it in the finalizer.
        pub struct Owner<S>(Shared<S>);

        impl<S> Drop for Owner<S> {
            fn drop(&mut self) {
                self.0.forget();
                self.0.told.store(-1, Ordering::Relaxed);
            }
        }

        // A state under 1 KiB is not worth a call: its class object weighs as much.
        fn counted<S>(value: &S, measure: fn(&S) -> usize) -> i64 {
            let bytes = std::mem::size_of::<Inner<S>>().saturating_add(measure(value));
            // V8 aborts on one change of 32 GiB or more. The cap also keeps -1
            // free to mean finalized.
            if bytes < 1024 { 0 } else { (bytes as u64).min(1 << 34) as i64 }
        }

        impl<S> Inner<S> {
            // Only the JS thread that made the class object may call into its environment.
            fn adjust(&self, env: usize, owner: usize, bytes: i64) {
                let told = self.told.load(Ordering::Relaxed);
                if told < 0 || told == bytes || thread() != owner {
                    return;
                }
                self.told.store(bytes, Ordering::Relaxed);
                let env = napi::Env::from_raw(env as napi::sys::napi_env);
                let _ = env.adjust_external_memory(bytes - told);
            }
            fn report(&self, env: napi::sys::napi_env, bytes: i64) {
                if self.told.load(Ordering::Relaxed) != bytes {
                    let &(env, owner) = self.host.get_or_init(|| (env as usize, thread()));
                    self.adjust(env, owner, bytes);
                }
            }
            // Takes back what was reported, where there is no environment at hand.
            fn forget(&self) {
                if let Some(&(env, owner)) = self.host.get() {
                    self.adjust(env, owner, 0);
                }
            }
        }

        // A state on its way to JS: its size is reported with the class object.
        pub struct Made<S, C> {
            class: C,
            state: Shared<S>,
            bytes: i64,
        }

        pub fn made<S: Heap, C>(value: S, class: impl FnOnce(Owner<S>) -> C) -> Made<S, C> {
            let bytes = counted(&value, pruv_heap::bytes::<S>);
            let state = Arc::new(Inner {
                slot: Mutex::new(Slot::Ready(value)),
                measure: pruv_heap::bytes::<S>,
                host: OnceLock::new(),
                told: AtomicI64::new(0),
            });
            Made { class: class(Owner(state.clone())), state, bytes }
        }

        impl<S, C: ToNapiValue> ToNapiValue for Made<S, C> {
            unsafe fn to_napi_value(env: napi::sys::napi_env, made: Self)
                -> napi::Result<napi::sys::napi_value>
            {
                let value = unsafe { C::to_napi_value(env, made.class)? };
                made.state.report(env, made.bytes);
                Ok(value)
            }
        }

        impl<S, C: TypeName> TypeName for Made<S, C> {
            fn type_name() -> &'static str {
                C::type_name()
            }
            fn value_type() -> napi::ValueType {
                C::value_type()
            }
        }

        #[derive(Clone, Copy, PartialEq)]
        pub enum Access { Take, Read, Write }

        fn lock<S>(slot: &Shared<S>) -> MutexGuard<'_, Slot<S>> {
            slot.slot.lock().unwrap_or_else(|e| e.into_inner())
        }

        pub struct Lease<S> {
            slot: Shared<S>,
            value: Option<S>,
            access: Access,
            lent: bool,
        }

        pub fn lease<S>(owner: &Owner<S>, access: Access) -> napi::Result<Lease<S>> {
            let slot = &owner.0;
            let mut guard = lock(slot);
            let held = if access == Access::Take { Slot::Consumed } else { Slot::Busy };
            match std::mem::replace(&mut *guard, held) {
                Slot::Ready(value) => Ok(Lease { slot: slot.clone(), value: Some(value), access, lent: false }),
                other => {
                    let reason = match &other {
                        Slot::Busy => "state busy",
                        Slot::Failed => "state failed",
                        _ => "state consumed",
                    };
                    *guard = other;
                    Err(napi::Error::new(napi::Status::InvalidArg, reason.to_owned()))
                }
            }
        }

        impl<S> Lease<S> {
            pub fn get(&mut self) -> &mut S {
                self.lent = true;
                self.value.as_mut().unwrap()
            }
            pub fn take(&mut self) -> S {
                self.lent = true;
                self.value.take().unwrap()
            }
            // With an environment, a writer's new size is reported.
            pub fn restore(&mut self, env: Option<&napi::Env>) {
                if let Some(value) = self.value.take() {
                    // Only a writer can have changed the size.
                    let written = env.filter(|_| self.lent && self.access == Access::Write);
                    self.lent = false;
                    let written = written.map(|env| (env, counted(&value, self.slot.measure)));
                    *lock(&self.slot) = Slot::Ready(value);
                    if let Some((env, bytes)) = written {
                        self.slot.report(env.raw(), bytes);
                    }
                }
            }
        }

        impl<S> Drop for Lease<S> {
            fn drop(&mut self) {
                // A lent value that was not restored is consumed or failed.
                let gone = self.lent && self.access != Access::Read;
                if let Some(value) = self.value.take() {
                    *lock(&self.slot) = if gone { Slot::Failed } else { Slot::Ready(value) };
                }
                if gone {
                    self.slot.forget();
                }
            }
        }

        // Convert under the lease, so re-entry sees Busy and a conversion
        // error drops a lent writer as Failed. Only pass the JS handle on.
        pub fn settle<J: ToNapiValue, S>(env: &napi::Env, value: J, lease: &mut Lease<S>)
            -> napi::Result<napi::bindgen_prelude::Unknown<'static>>
        {
            use napi::bindgen_prelude::{FromNapiValue, Unknown};
            let raw = unsafe { J::to_napi_value(env.raw(), value)? };
            let converted = unsafe { Unknown::from_napi_value(env.raw(), raw)? };
            lease.restore(Some(env));
            Ok(converted)
        }
    }
"#;

impl Emitter<'_> {
    // R-7-9d: the class owns a Pruv value between calls. A lease moves it out for one call.
    pub(super) fn state(&mut self, ty: &str) -> Option<(String, Access)> {
        let (access, inner) = match ty.strip_prefix("&mut ") {
            Some(inner) => (Access::Write, inner),
            None => match ty.strip_prefix('&') {
                Some(inner) => (Access::Read, inner),
                None => (Access::Take, ty),
            },
        };
        let js = self.states.get(inner)?.clone();
        let class = format!("PruvState_{inner}");
        if self.emitted.insert(class.clone()) {
            if self.emitted.insert("#state".into()) {
                self.records.push_str(STATE);
                if !self.seal.tag.is_empty() {
                    self.records.push_str(invariant::NAPI8);
                }
            }
            writeln!(
                self.records,
                r#"
    #[napi(js_name = {js:?}{tag})]
    pub struct {class} {{
        slot: pruv_state::Owner<super::pruv_impl::{inner}>,
    }}"#,
                tag = self.seal.tag
            )
            .unwrap();
        }
        Some((class, access))
    }

    // A returned state reports its size once its class object exists, which may
    // be after the pool thread that computed it.
    pub(super) fn state_result(&mut self, ty: &str) -> Option<Mapping> {
        let (class, _) = self
            .state(ty)
            .filter(|(_, access)| *access == Access::Take)?;
        Some(Mapping {
            js: format!("pruv_state::Made<super::pruv_impl::{ty}, {class}>"),
            expr: format!("pruv_state::made(answer, |slot| {class} {{ slot }})"),
            class: Some(self.states[ty].clone()),
        })
    }

    // A state parameter: its class, the lease access and the argument expression.
    pub(super) fn state_param(&mut self, ty: &str) -> Option<(String, Access, &'static str)> {
        let (class, access) = self.state(ty)?;
        Some(match access {
            Access::Take if self.taking => (class, access, "a0.take()"),
            Access::Take => {
                // Extended records, including resources, are passed by reference unless taken.
                debug_assert!(!self.program.contains_resource(ty));
                (class, Access::Read, "a0.get().clone()")
            }
            _ => (class, access, "a0.get()"),
        })
    }
}
