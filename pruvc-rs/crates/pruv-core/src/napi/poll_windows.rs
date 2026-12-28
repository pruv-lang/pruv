    // The event loop executor of live reads on Windows: libuv watches the stdout
    // pipe it adopted, thread pool waits wake it for the other handles of a
    // read. What is armed, run, closed and freed is decided by proc_read.pruv.
    use super::super::pruv_impl::pruv_loop_rules as rules;
    use napi::{sys::*, Env};
    use std::{
        cell::Cell,
        ffi::c_void,
        future::Future,
        mem::MaybeUninit,
        os::windows::io::{AsRawHandle, BorrowedHandle, IntoRawHandle, OwnedHandle, RawHandle},
        pin::Pin,
        ptr::null_mut,
        rc::Rc,
        sync::{
            atomic::{AtomicBool, AtomicI64, Ordering},
            Arc, Mutex, OnceLock,
        },
        task::{Context, Poll, Waker},
    };
    use output_alarm::resolve;

    type H = *mut c_void;
    type Callback = unsafe extern "C" fn(H);

    // uv_buf_t on Windows: the length comes first.
    #[repr(C)]
    struct Buf {
        len: u32,
        base: *mut u8,
    }
    type AllocCb = unsafe extern "C" fn(H, usize, *mut Buf);
    type ReadCb = unsafe extern "C" fn(H, isize, *const Buf);
    type Signalled = unsafe extern "system" fn(H, u8);

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn RegisterWaitForSingleObject(wait: *mut H, object: RawHandle, done: Signalled,
            context: H, ms: u32, flags: u32) -> i32;
        fn UnregisterWaitEx(wait: H, done: H) -> i32;
        fn WaitForMultipleObjects(n: u32, h: *const RawHandle, all: i32, ms: u32) -> u32;
        fn GetModuleHandleW(name: *const u16) -> H;
        fn GetProcAddress(module: H, name: *const std::ffi::c_char) -> H;
    }

    type SameObjects = unsafe extern "system" fn(RawHandle, RawHandle) -> i32;

    // Whether two handles name one object. A handle number is reused once it is
    // closed, so the number cannot tell.
    fn same_objects() -> Option<SameObjects> {
        static FOUND: OnceLock<Option<SameObjects>> = OnceLock::new();
        *FOUND.get_or_init(|| unsafe {
            let name: Vec<u16> = "kernelbase.dll\0".encode_utf16().collect();
            let found = GetProcAddress(GetModuleHandleW(name.as_ptr()), c"CompareObjectHandles".as_ptr());
            (!found.is_null()).then(|| std::mem::transmute::<H, SameObjects>(found))
        })
    }

    #[derive(Clone, Copy)]
    struct Uv {
        pipe_init: unsafe extern "C" fn(*mut uv_loop_s, H, i32) -> i32,
        pipe_open: unsafe extern "C" fn(H, i32) -> i32,
        open_osfhandle: unsafe extern "C" fn(RawHandle) -> i32,
        fs_close: unsafe extern "C" fn(*mut uv_loop_s, H, i32, H) -> i32,
        fs_cleanup: unsafe extern "C" fn(H),
        read_start: unsafe extern "C" fn(H, AllocCb, ReadCb) -> i32,
        read_stop: unsafe extern "C" fn(H) -> i32,
        async_init: unsafe extern "C" fn(*mut uv_loop_s, H, Callback) -> i32,
        send: unsafe extern "C" fn(H) -> i32,
        refer: unsafe extern "C" fn(H),
        unref: unsafe extern "C" fn(H),
        timer_init: unsafe extern "C" fn(*mut uv_loop_s, H) -> i32,
        timer_start: unsafe extern "C" fn(H, Callback, u64, u64) -> i32,
        close: unsafe extern "C" fn(H, Callback),
        translate: unsafe extern "C" fn(i32) -> i32,
    }

    // libuv handles and requests live in opaque aligned slots of this size.
    type Storage = [MaybeUninit<u128>; 64];

    fn load_uv() -> Option<Uv> {
        let version: unsafe extern "C" fn() -> u32 = resolve!(c"uv_version");
        if unsafe { version() } < UV_FLOOR {
            return None;
        }
        let handle: unsafe extern "C" fn(i32) -> usize = resolve!(c"uv_handle_size");
        let request: unsafe extern "C" fn(i32) -> usize = resolve!(c"uv_req_size");
        // UV_ASYNC, UV_NAMED_PIPE, UV_TIMER and UV_FS.
        let fits = |size: usize| size <= std::mem::size_of::<Storage>();
        if !unsafe { [1, 7, 13].into_iter().all(|kind| fits(handle(kind))) && fits(request(6)) } {
            return None;
        }
        Some(Uv {
            pipe_init: resolve!(c"uv_pipe_init"),
            pipe_open: resolve!(c"uv_pipe_open"),
            open_osfhandle: resolve!(c"uv_open_osfhandle"),
            fs_close: resolve!(c"uv_fs_close"),
            fs_cleanup: resolve!(c"uv_fs_req_cleanup"),
            read_start: resolve!(c"uv_read_start"),
            read_stop: resolve!(c"uv_read_stop"),
            async_init: resolve!(c"uv_async_init"),
            send: resolve!(c"uv_async_send"),
            refer: resolve!(c"uv_ref"),
            unref: resolve!(c"uv_unref"),
            timer_init: resolve!(c"uv_timer_init"),
            timer_start: resolve!(c"uv_timer_start"),
            close: resolve!(c"uv_close"),
            translate: resolve!(c"uv_translate_sys_error"),
        })
    }

    #[derive(Clone, Copy)]
    pub(super) struct Host {
        env: napi_env,
        event: *mut uv_loop_s,
        uv: Uv,
        same: SameObjects,
    }
    thread_local! { static HOST: Cell<Option<Host>> = const { Cell::new(None) }; }

    unsafe extern "C" fn clear(data: H) {
        if HOST.get().is_some_and(|h| h.env == data.cast()) {
            HOST.set(None);
        }
    }

    pub(super) fn open(env: napi_env) {
        let (Some(uv), Some(same)) = (load_uv(), same_objects()) else {
            return;
        };
        let mut event = null_mut();
        if unsafe { napi_get_uv_event_loop(env, &mut event) } != Status::napi_ok || event.is_null() {
            return;
        }
        if unsafe { napi_add_env_cleanup_hook(env, Some(clear), env.cast()) } == Status::napi_ok {
            HOST.set(Some(Host { env, event, uv, same }));
        }
    }

    pub(super) fn live_host(env: napi_env) -> Option<Host> {
        HOST.get().filter(|h| h.env == env)
    }

    // What a read shares with the threads that wake it, and with the loop.
    pub(crate) struct Link {
        env: usize,
        // The hold on the loop thread, live while `wake` is.
        hold: *mut Hold,
        // The async handle, while it may still be sent to.
        wake: Mutex<Option<usize>>,
        send: unsafe extern "C" fn(H) -> i32,
        gone: AtomicBool,
        bytes: AtomicI64,
        code: AtomicI64,
    }
    // `hold` is only followed on the loop thread.
    unsafe impl Send for Link {}
    unsafe impl Sync for Link {}

    impl Link {
        fn send(&self) {
            let wake = self.wake.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(handle) = *wake {
                unsafe { (self.send)(handle as H) };
            }
        }

        // What libuv read for the wake that is running: bytes and error code.
        pub(crate) fn took(&self) -> (i64, i64) {
            (self.bytes.swap(0, Ordering::Relaxed), self.code.swap(0, Ordering::Relaxed))
        }
    }

    // Kept by the LiveProcess. It may be dropped on any thread.
    pub(crate) struct Owner(pub(crate) Arc<Link>);

    impl Drop for Owner {
        fn drop(&mut self) {
            self.0.gone.store(true, Ordering::Release);
            self.0.send();
        }
    }

    // A thread pool wait that wakes the loop once. Dropping it waits for a
    // callback that is running, so none sends afterwards.
    struct Wait {
        token: H,
        object: OwnedHandle,
    }

    unsafe extern "system" fn signalled(link: H, _: u8) {
        unsafe { (*link.cast::<Link>()).send() };
    }

    impl Wait {
        fn new(object: RawHandle, link: &Arc<Link>) -> Option<Self> {
            let object = unsafe { BorrowedHandle::borrow_raw(object) }.try_clone_to_owned().ok()?;
            let mut token = null_mut();
            // WT_EXECUTEINWAITTHREAD and WT_EXECUTEONLYONCE: it only sends.
            let ok = unsafe {
                RegisterWaitForSingleObject(&mut token, object.as_raw_handle(), signalled,
                    Arc::as_ptr(link).cast_mut().cast(), u32::MAX, 4 | 8)
            };
            (ok != 0).then_some(Self { token, object })
        }
    }

    impl Drop for Wait {
        fn drop(&mut self) {
            // INVALID_HANDLE_VALUE: block until the callback has returned.
            unsafe { UnregisterWaitEx(self.token, usize::MAX as H) };
        }
    }

    // What a parked read waits for.
    pub(crate) enum Interests {
        Later,
        Read {
            link: Arc<Link>,
            // The caller's buffer, when stdout is read.
            into: Option<(*mut u8, usize)>,
            // [cancel, child if watched, room if watched], the first `count`.
            handles: [RawHandle; 3],
            count: usize,
            room: Option<RawHandle>,
        },
    }
    const PAUSE: Interests = Interests::Later;

    struct Task {
        host: Host,
        cx: Rc<LiveWait>,
        op: Option<LiveOp>,
        finish: Finish,
    }

    #[repr(C)]
    struct Slot {
        // libuv's handle. Its first field is the `data` pointer it leaves to us.
        storage: Storage,
    }

    impl Slot {
        fn new(owner: *mut Hold) -> *mut Self {
            let slot = Box::into_raw(Box::new(Slot { storage: [MaybeUninit::zeroed(); 64] }));
            unsafe { Self::own(slot, owner) };
            slot
        }

        // Also after an init call, which clears `data`.
        unsafe fn own(slot: *mut Self, owner: *mut Hold) {
            unsafe { slot.cast::<*mut Hold>().write(owner) };
        }

        unsafe fn owner(handle: H) -> *mut Hold {
            unsafe { *handle.cast::<*mut Hold>() }
        }
    }

    // What the loop holds: an adopted stdout pipe with the async handle and the
    // waits that wake a read, or the timer of a read that starts or pauses.
    struct Hold {
        host: Host,
        state: rules::Hold,
        hook: napi_async_cleanup_hook_handle,
        // The async handle or the timer.
        wake: *mut Slot,
        // Null without a pipe.
        pipe: *mut Slot,
        link: Option<Arc<Link>>,
        // The wait on the cancel handle of the last read, kept while it is the
        // same object, the one on the exit of the leader and, after a short
        // write, the one on room in stdin.
        cancel: Option<Wait>,
        child: Option<Wait>,
        room: Option<Wait>,
        into: Option<(*mut u8, usize)>,
        task: Option<Box<Task>>,
    }

    impl Hold {
        fn new(host: Host, handles: i64) -> *mut Self {
            Box::into_raw(Box::new(Hold {
                host,
                state: rules::Hold { reading: false, waits: false, busy: false, closing: false, handles, left: 0 },
                hook: null_mut(),
                wake: null_mut(),
                pipe: null_mut(),
                link: None,
                cancel: None,
                child: None,
                room: None,
                into: None,
                task: None,
            }))
        }

        unsafe fn hooked(hold: *mut Self) -> bool {
            unsafe {
                napi_add_async_cleanup_hook((*hold).host.env, Some(cleanup), hold.cast(), &raw mut (*hold).hook)
                    == Status::napi_ok
            }
        }

        // Teardown, also with a read parked: it is told it will get no answer.
        unsafe fn close(hold: *mut Self) {
            unsafe {
                let uv = (*hold).host.uv;
                loop {
                    match rules::live_close_step(&mut (*hold).state) {
                        1 => { (uv.read_stop)((*hold).pipe.cast()); }
                        2 => {
                            (*hold).cancel = None;
                            (*hold).child = None;
                            (*hold).room = None;
                        }
                        3 => {
                            (*hold).into = None;
                            if let Some(mut task) = (*hold).task.take() {
                                task.op = None;
                                // Releases the lease, which may drop the process.
                                (task.finish)(None);
                            }
                        }
                        4 => {
                            if let Some(link) = &(*hold).link {
                                *link.wake.lock().unwrap_or_else(|e| e.into_inner()) = None;
                            }
                            let (pipe, wake) = ((*hold).pipe, (*hold).wake);
                            if !pipe.is_null() {
                                (uv.close)(pipe.cast(), closed);
                            }
                            (uv.close)(wake.cast(), closed);
                        }
                        _ => return,
                    }
                }
            }
        }

        // The parked read, taken up again: libuv no longer has its buffer.
        unsafe fn take(hold: *mut Self) -> Option<Box<Task>> {
            unsafe {
                let uv = (*hold).host.uv;
                if rules::live_leave(&mut (*hold).state) {
                    (uv.read_stop)((*hold).pipe.cast());
                }
                (*hold).into = None;
                if (*hold).link.is_some() {
                    (uv.unref)((*hold).wake.cast());
                }
                (*hold).task.take()
            }
        }
    }

    unsafe extern "C" fn closed(raw: H) {
        unsafe {
            let hold = Slot::owner(raw);
            drop(Box::from_raw(raw.cast::<Slot>()));
            if rules::live_closed(&mut (*hold).state) {
                let hook = (*hold).hook;
                drop(Box::from_raw(hold));
                if !hook.is_null() {
                    napi_remove_async_cleanup_hook(hook);
                }
            }
        }
    }

    unsafe extern "C" fn cleanup(_: napi_async_cleanup_hook_handle, data: H) {
        unsafe { Hold::close(data.cast()) };
    }

    // A read that starts or pauses: `task` runs from a timer of its own.
    unsafe fn later(task: Box<Task>) -> Result<(), Box<Task>> {
        unsafe {
            let host = task.host;
            let hold = Hold::new(host, 1);
            let timer = Slot::new(hold);
            if (host.uv.timer_init)(host.event, timer.cast()) != 0 {
                drop(Box::from_raw(timer));
                drop(Box::from_raw(hold));
                return Err(task);
            }
            Slot::own(timer, hold);
            (*hold).wake = timer;
            if !Hold::hooked(hold) || rules::live_park(&mut (*hold).state, false) < 0 {
                Hold::close(hold);
                return Err(task);
            }
            (*hold).task = Some(task);
            if (host.uv.timer_start)(timer.cast(), due, 0, 0) != 0 {
                let task = Hold::take(hold);
                Hold::close(hold);
                return task.map_or(Ok(()), Err);
            }
            Ok(())
        }
    }

    unsafe extern "C" fn due(raw: H) {
        unsafe {
            let hold = Slot::owner(raw);
            if !rules::live_resume((*hold).state) {
                return;
            }
            let task = Hold::take(hold);
            Hold::close(hold);
            if let Some(task) = task {
                run(task);
            }
        }
    }

    // Takes over the child's stdout (a duplicate: the caller keeps its handle)
    // and watches the exit of the leader. After this the pipe belongs to the
    // loop's completion port.
    pub(crate) fn adopt(stdout: Option<RawHandle>, child: RawHandle) -> Option<Owner> {
        let host = HOST.get()?;
        let uv = host.uv;
        unsafe {
            let hold = Hold::new(host, 1);
            let wake = Slot::new(hold);
            if (uv.async_init)(host.event, wake.cast(), woken) != 0 {
                drop(Box::from_raw(wake));
                drop(Box::from_raw(hold));
                return None;
            }
            Slot::own(wake, hold);
            (uv.unref)(wake.cast());
            (*hold).wake = wake;
            let link = Arc::new(Link {
                env: host.env as usize,
                hold,
                wake: Mutex::new(Some(wake as usize)),
                send: uv.send,
                gone: AtomicBool::new(false),
                bytes: AtomicI64::new(0),
                code: AtomicI64::new(0),
            });
            (*hold).link = Some(link.clone());
            let ready = Hold::hooked(hold) && {
                // A registration on the leader, which signals once and for good.
                rules::live_watch(&mut (*hold).state);
                (*hold).child = Wait::new(child, &link);
                (*hold).child.is_some()
            };
            // Last, so that a failure leaves the pipe as it was.
            if !ready || !stdout.is_none_or(|pipe| open_pipe(hold, pipe)) {
                Hold::close(hold);
                return None;
            }
            Some(Owner(link))
        }
    }

    unsafe fn open_pipe(hold: *mut Hold, stdout: RawHandle) -> bool {
        unsafe {
            let host = (*hold).host;
            let uv = host.uv;
            let Ok(copy) = BorrowedHandle::borrow_raw(stdout).try_clone_to_owned() else {
                return false;
            };
            let pipe = Slot::new(hold);
            if (uv.pipe_init)(host.event, pipe.cast(), 0) != 0 {
                drop(Box::from_raw(pipe));
                return false;
            }
            Slot::own(pipe, hold);
            let raw = copy.into_raw_handle();
            let fd = (uv.open_osfhandle)(raw);
            let opened = fd >= 0 && (uv.pipe_open)(pipe.cast(), fd) == 0;
            // libuv keeps the descriptor it opened. For one of the standard
            // three it takes a duplicate and uv_fs_close leaves the descriptor
            // open; Node holds those three from its start.
            if fd >= 0 && !opened {
                let mut request: Storage = [MaybeUninit::zeroed(); 64];
                (uv.fs_close)(null_mut(), request.as_mut_ptr().cast(), fd, null_mut());
                (uv.fs_cleanup)(request.as_mut_ptr().cast());
            }
            if fd < 0 {
                drop(<OwnedHandle as std::os::windows::io::FromRawHandle>::from_raw_handle(raw));
            }
            if !opened {
                // Alone it frees its slot and nothing else: the hold closes
                // without it.
                (uv.close)(pipe.cast(), unused);
                return false;
            }
            (*hold).pipe = pipe;
            rules::live_piped(&mut (*hold).state);
            true
        }
    }

    unsafe extern "C" fn unused(raw: H) {
        unsafe { drop(Box::from_raw(raw.cast::<Slot>())) };
    }

    // Parks `task` on the hold its interests name. Err gives it back.
    unsafe fn park(task: Box<Task>, on: Interests) -> Result<(), Box<Task>> {
        let Interests::Read { link, into, handles, count, room } = on else {
            return unsafe { later(task) };
        };
        unsafe {
            let open = link.wake.lock().unwrap_or_else(|e| e.into_inner()).is_some();
            if !open || link.env != task.host.env as usize {
                return Err(task);
            }
            let hold = link.hold;
            let host = (*hold).host;
            let stream = into.is_some() && !(*hold).pipe.is_null();
            let next = rules::live_park(&mut (*hold).state, stream);
            if next < 0 {
                return Err(task);
            }
            (*hold).into = into;
            let cancel = handles[0];
            let kept = (*hold).cancel.as_ref().is_some_and(|w| (host.same)(w.object.as_raw_handle(), cancel) != 0);
            if !kept {
                (*hold).cancel = None;
                (*hold).cancel = Wait::new(cancel, &link);
            }
            (*hold).room = None;
            if let Some(room) = room {
                (*hold).room = Wait::new(room, &link);
            }
            let mut ok = (*hold).cancel.is_some() && (room.is_none() || (*hold).room.is_some());
            (host.uv.refer)((*hold).wake.cast());
            (*hold).task = Some(task);
            if ok && next == 1 {
                ok = (host.uv.read_start)((*hold).pipe.cast(), space, arrived) == 0;
            }
            if !ok {
                return Hold::take(hold).map_or(Ok(()), Err);
            }
            // A wait fires once: what is signalled already would not wake again.
            if WaitForMultipleObjects(count as u32, handles.as_ptr(), 0, 0) != 0x102 {
                link.send();
            }
            Ok(())
        }
    }

    unsafe extern "C" fn space(pipe: H, _: usize, out: *mut Buf) {
        unsafe {
            let hold = Slot::owner(pipe);
            let (base, len) = (*hold).into.unwrap_or((null_mut(), 0));
            out.write(Buf { len: len.min(i32::MAX as usize) as u32, base });
        }
    }

    unsafe extern "C" fn arrived(pipe: H, n: isize, _: *const Buf) {
        // Nothing this time: libuv reads again.
        if n == 0 {
            return;
        }
        unsafe {
            let hold = Slot::owner(pipe);
            if let Some(link) = &(*hold).link {
                // libuv renames the Windows errors of a closed pipe. They go back
                // to their numbers, for the rule of the pool read to judge; any
                // other failure is reported as one that is not an end.
                let uv = (*hold).host.uv;
                let (bytes, code) = if n > 0 {
                    (n as i64, 0)
                } else {
                    let closed = [109, 232, 233].into_iter().find(|&c| (uv.translate)(c) as isize == n);
                    (0, closed.map_or(1, i64::from))
                };
                link.bytes.store(bytes, Ordering::Relaxed);
                link.code.store(code, Ordering::Relaxed);
            }
            resume(hold);
        }
    }

    unsafe extern "C" fn woken(handle: H) {
        unsafe {
            let hold = Slot::owner(handle);
            // libuv clears its pending flag with a plain store: it is ordered
            // before the read of `gone`, so that a send merged into this wake is
            // not lost.
            std::sync::atomic::fence(Ordering::SeqCst);
            if (*hold).link.as_ref().is_some_and(|link| link.gone.load(Ordering::Acquire)) {
                Hold::close(hold);
                return;
            }
            resume(hold);
        }
    }

    unsafe fn resume(hold: *mut Hold) {
        unsafe {
            if !rules::live_resume((*hold).state) {
                return;
            }
            // Nothing of the hold is touched after this: the read may enter JS.
            if let Some(task) = Hold::take(hold) {
                run(task);
            }
        }
    }

    // One turn of the read: it parks again or its answer is delivered.
    unsafe fn run(task: Box<Task>) {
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
            let Task { op, finish, .. } = *task;
            drop(op);
            finish(Some(outcome));
            napi_close_handle_scope(env, scope);
        }
    }

    unsafe fn drive(mut task: Box<Task>) -> Option<(Box<Task>, LiveResult)> {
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
        let mut task = Box::new(Task { host, cx, op: Some(Box::pin(op)), finish: Box::new(finish) });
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
