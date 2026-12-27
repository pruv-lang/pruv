// G7 synchronous LLVM callback bridge, included only in par bindings.
pub fn build_shim() -> String {
    let hook = std::env::var("PRUV_G7_TEST_HOOK").unwrap_or_default();
    let instrument = matches!(hook.as_str(), "spawn" | "panic" | "overlap");
    let gate = if instrument {
        r#"let gate = &(::std::sync::Mutex::new((false, 0usize, 0usize)), ::std::sync::Condvar::new());"#
    } else {
        ""
    };
    let wait = if instrument {
        r#"let mut g = gate.0.lock().unwrap();
                    g.1 += 1; gate.1.notify_all();
                    while !g.0 || g.1 < g.2 { g = gate.1.wait(g).unwrap(); }
                    ::std::mem::drop(g);"#
    } else {
        ""
    };
    let release = if instrument {
        r#"{ let mut g = gate.0.lock().unwrap();
                g.0 = true; g.2 = handles.len(); gate.1.notify_all(); }"#
    } else {
        ""
    };
    let spawn = if hook == "spawn" {
        r#"if i == 1 { spawn_failed = true; break; }"#
    } else {
        ""
    };
    let panic = if hook == "panic" {
        r#"if i == 0 { ::std::panic!("pruv test worker panic"); }"#
    } else {
        ""
    };
    let joined = if instrument {
        r#"::std::eprintln!("pruv test joined");"#
    } else {
        ""
    };
    r#"
mod pruv_g7_shim {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Job {
        callback: unsafe extern "C" fn(*mut ::std::ffi::c_void),
        ctx: *mut ::std::ffi::c_void,
    }
    struct SendJob(Job);
    // Only descriptors cross threads: compiler disjointness excludes mutable aliases;
    // shared inputs are immutable. Synchronous joins keep every stack context alive.
    unsafe impl ::std::marker::Send for SendJob {}
    unsafe extern "C" { fn pruv_thread_release_v1(); }
    impl SendJob {
        unsafe fn run(self) { unsafe { (self.0.callback)(self.0.ctx) } }
    }
    #[unsafe(no_mangle)]
    unsafe extern "C" fn pruv_g7_v1_run(jobs: *const Job, count: i64) {
        let result = ::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| {
            GATE
            ::std::thread::scope(|scope| {
                let mut handles = ::std::vec::Vec::with_capacity(count as usize);
                let mut spawn_failed = false;
                for i in 0..count as usize {
                    SPAWN
                    let job = SendJob(unsafe { *jobs.add(i) });
                    match ::std::thread::Builder::new().spawn_scoped(scope, move || {
                        WAIT
                        PANIC
                        unsafe { job.run() };
                        unsafe { pruv_thread_release_v1() };
                    }) {
                        ::std::result::Result::Ok(h) => handles.push(h),
                        ::std::result::Result::Err(_) => { spawn_failed = true; break; }
                    }
                }
                RELEASE
                let mut panicked = false;
                for h in handles {
                    if h.join().is_err() { panicked = true; }
                    JOINED
                }
                if spawn_failed {
                    ::std::eprintln!("pruv: parallel spawn failed");
                    ::std::process::exit(101);
                }
                if panicked { ::std::process::exit(101); }
            });
        }));
        if result.is_err() { ::std::process::exit(101); }
    }
}
"#
    .replace("GATE", gate)
    .replace("WAIT", wait)
    .replace("RELEASE", release)
    .replace("SPAWN", spawn)
    .replace("PANIC", panic)
    .replace("JOINED", joined)
}

pub(crate) fn length_checks<T>(
    weights: Option<T>,
    dst: Option<T>,
) -> impl Iterator<Item = (&'static str, T)> {
    [("parallel weights", weights), ("parallel destination", dst)]
        .into_iter()
        .filter_map(|(message, len)| len.map(|n| (message, n)))
}

// The Rust emitter and the LLVM callback bridge use the same admission and join order.
pub(crate) const FOR_RUNTIME: &str = r#"
mod pruv_g7_for {
    use ::std::sync::{Mutex, Condvar, atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::{Acquire, Release, Relaxed, SeqCst}}};

    struct Admission {
        budget: i64,
        available: AtomicI64,
        active: AtomicUsize,
        waiting: AtomicUsize,
        lock: Mutex<()>,
        ready: Condvar,
    }
    const EXCLUSIVE: usize = usize::MAX;
    impl Admission {
        fn wait_until(&self, reserve: impl Fn() -> bool) {
            if reserve() { return; }
            let mut guard = self.lock.lock().unwrap();
            self.waiting.fetch_add(1, SeqCst);
            while !reserve() { guard = self.ready.wait(guard).unwrap(); }
            self.waiting.fetch_sub(1, SeqCst);
        }
        fn enter(&self, w: i64) {
            if w > self.budget {
                self.wait_until(|| self.active.compare_exchange(0, EXCLUSIVE, SeqCst, SeqCst).is_ok());
                return;
            }
            // Pending normal reservations also exclude an overweight runner.
            // They hold no capacity and can drain as running items finish.
            self.wait_until(|| self.active.fetch_update(SeqCst, SeqCst,
                |n| (n != EXCLUSIVE).then(|| n + 1)).is_ok());
            if w > 0 {
                self.wait_until(|| self.available.fetch_update(SeqCst, SeqCst,
                    |left| (left >= w).then(|| left - w)).is_ok());
            }
        }
        fn leave(&self, w: i64) {
            if w > self.budget {
                self.active.store(0, SeqCst);
            } else {
                if w > 0 { self.available.fetch_add(w, SeqCst); }
                self.active.fetch_sub(1, SeqCst);
            }
            // Pair the waiter's recheck with the release. Different weights
            // can fit, so waking only one arbitrary waiter can stall progress.
            if self.waiting.load(SeqCst) != 0 {
                let _guard = self.lock.lock().unwrap();
                self.ready.notify_all();
            }
        }
    }

    struct Queue<'a, T> {
        next: AtomicUsize,
        stopped: AtomicBool,
        n: usize,
        chunk: usize,
        weights: Option<&'a [i64]>,
        admission: Admission,
        output: Option<*mut T>,
    }
    // SAFETY: run borrows the output exclusively through the scoped join.
    // Only the owner of a unique claim touches its cells (it drops the old value
    // and writes the new one), so T only has to be Send.
    unsafe impl<T: Send> Sync for Queue<'_, T> {}

    impl<T> Queue<'_, T> {
        fn claim(&self) -> Option<usize> {
            if self.stopped.load(Acquire) { return None; }
            let start = self.next.fetch_add(self.chunk, Relaxed);
            (start < self.n).then_some(start)
        }
    }
    pub struct Claim<'a, T>(&'a Queue<'a,T>, usize);
    impl<T> Claim<'_, T> {
        pub fn items<E>(self, mut item: impl FnMut(i64) -> Result<T, E>) -> Option<(usize,E)> {
            let Self(q, mut start) = self;
            loop {
                // Complete lower claims even when a higher claim failed.
                for i in start..(start + q.chunk).min(q.n) {
                    let weight = q.weights.map(|ws| ws[i].max(0));
                    if let Some(w) = weight { q.admission.enter(w); }
                    let result = item(i as i64);
                    if result.is_err() { q.stopped.store(true, Release); }
                    let failed = match result {
                        Ok(value) => {
                            if let Some(ptr) = q.output {
                                // SAFETY: Claim is private to run, single-use, and disjoint.
                                // The output length was checked before spawning, and the
                                // slot holds a live value: assigning drops it here, once.
                                unsafe { *ptr.add(i) = value; }
                            }
                            None
                        }
                        Err(e) => Some(e),
                    };
                    // The old slot value is gone before its budget is handed on.
                    if let Some(w) = weight { q.admission.leave(w); }
                    if let Some(e) = failed { return Some((i,e)); }
                }
                start = q.claim()?;
            }
        }
    }

    pub fn run<T: Send, E: Send>(n: i64, workers: i64, weights: Option<&[i64]>, budget: i64,
        output: Option<&mut [T]>, worker: impl Fn(Claim<'_,T>) -> Option<(usize,E)> + Sync) -> Result<(), E> {
        assert!(n >= 0 && (1..=256).contains(&workers) && budget >= 1);
        let n = usize::try_from(n).unwrap();
        if let Some(ws) = weights { assert!(n <= ws.len()); }
        let output = output.map(|dst| { assert!(n <= dst.len()); dst.as_mut_ptr() });
        if n == 0 { return Ok(()); }
        let workers = n.min(workers as usize);
        let chunk = if weights.is_some() { 1 } else { (n / (workers * 8)).clamp(1, 256) };
        let q = Queue { next: AtomicUsize::new(0), stopped: AtomicBool::new(false), n, chunk, weights,
            admission: Admission { budget, available: AtomicI64::new(budget), active: AtomicUsize::new(0),
                waiting: AtomicUsize::new(0), lock: Mutex::new(()), ready: Condvar::new() }, output };
        let first = ::std::thread::scope(|scope| {
            let mut handles = Vec::with_capacity(workers);
            for _ in 0..workers {
                match ::std::thread::Builder::new().spawn_scoped(scope, || {
                    let start = q.claim()?;
                    ::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| worker(Claim(&q,start))))
                        .unwrap_or_else(|_| ::std::process::exit(101))
                }) {
                    Ok(h) => handles.push(h),
                    Err(_) => ::std::process::exit(101),
                }
            }
            handles.into_iter().filter_map(|h| h.join().unwrap_or_else(|_| ::std::process::exit(101)))
                .min_by_key(|(i,_)| *i)
        });
        match first { Some((_, e)) => Err(e), None => Ok(()) }
    }
}
"#;

// Callback state is allocated, initialized and destroyed on the executing worker.
// The parent owns ctx through the join. Item writes use disjoint binder indices.
pub(crate) const FOR_SHIM: &str = r#"
mod pruv_g7_for_bridge {
    use super::pruv_g7_for;
    type Step = unsafe extern "C" fn(*mut u8, *mut u8);
    #[repr(C)]
    struct Callbacks {
        init: Step,
        item: unsafe extern "C" fn(*mut u8, *mut u8, i64) -> u8,
        take_err: unsafe extern "C" fn(*mut u8, *mut u8, u8),
        fini: Step,
    }
    struct Context(*mut u8);
    // Read-only captures must be Sync. The compiler checks their Rust types.
    // Only take_err writes the shared error, while holding the first-error lock.
    unsafe impl Sync for Context {}
    impl Context {
        fn ptr(&self) -> *mut u8 { self.0 }
    }
    unsafe extern "C" { fn pruv_thread_release_v1(); }

    #[unsafe(no_mangle)]
    unsafe extern "C" fn pruv_g7_v2_for(cbs: *const Callbacks, ctx: *mut u8, n: i64, w: i64,
        slot_words: usize, ws: *const i64, budget: i64) -> u8 {
        let cbs = unsafe { &*cbs };
        let ctx = Context(ctx);
        let first = ::std::sync::Mutex::new(None);
        let result = ::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| {
            let weights = if ws.is_null() || n == 0 { None } else {
                Some(unsafe { ::std::slice::from_raw_parts(ws, n as usize) })
            };
            pruv_g7_for::run(n, w, weights, budget, None, |queue| {
                let mut storage = vec![0u128; slot_words.div_ceil(2).max(1)];
                let local = storage.as_mut_ptr().cast::<u8>();
                unsafe { (cbs.init)(ctx.ptr(), local); }
                let batch = queue.items(|i| {
                    if unsafe { (cbs.item)(ctx.ptr(), local, i) } != 0 { return Ok(()); }
                    let mut best = first.lock().unwrap();
                    // 0 discards this error, 1 takes the first, 2 replaces a later failure.
                    let action = match *best { None => 1, Some(j) if i < j => 2, _ => 0 };
                    unsafe { (cbs.take_err)(ctx.ptr(), local, action); }
                    if action != 0 { *best = Some(i); }
                    Err(())
                });
                unsafe { (cbs.fini)(ctx.ptr(), local); }
                unsafe { pruv_thread_release_v1(); }
                batch
            })
        }));
        result.unwrap_or_else(|_| ::std::process::exit(101)).is_ok() as u8
    }
}
"#;
