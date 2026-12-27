    use super::super::pruv_impl::pruv_loop_rules as rules;
    use std::{
        os::fd::{AsRawFd, BorrowedFd, OwnedFd},
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc, Mutex, OnceLock,
        },
    };

    // stdout, the wake pipe, the exit of the leader, room in stdin.
    const WAKE: usize = 1;
    const ROOM: usize = 3;

    // What a parked read waits for: a later turn of the loop, or one of the
    // descriptors of its process (-1 for one this round does not watch).
    pub(crate) enum Interests {
        Later,
        Read { link: Arc<Link>, fds: [(i32, i16); 4] },
    }
    const PAUSE: Interests = Interests::Later;

    #[derive(Clone, Copy)]
    struct Uv {
        async_init: unsafe extern "C" fn(*mut uv_loop_s, H, Callback) -> i32,
        send: unsafe extern "C" fn(H) -> i32,
        refer: unsafe extern "C" fn(H),
        unref: unsafe extern "C" fn(H),
    }

    fn uv() -> Option<Uv> {
        static FOUND: OnceLock<Option<Uv>> = OnceLock::new();
        fn load() -> Option<Uv> {
            let size: unsafe extern "C" fn(i32) -> usize = resolve!(c"uv_handle_size");
            // UV_ASYNC
            if unsafe { size(1) } > std::mem::size_of::<Storage>() {
                return None;
            }
            Some(Uv {
                async_init: resolve!(c"uv_async_init"),
                send: resolve!(c"uv_async_send"),
                refer: resolve!(c"uv_ref"),
                unref: resolve!(c"uv_unref"),
            })
        }
        *FOUND.get_or_init(load)
    }

    // Before libuv 1.48 a 0 ms timer started from a timer callback runs in the
    // same pass, so chained reads would starve the loop. Use the pool there.
    pub(super) fn live_host(env: napi_env) -> Option<Host> {
        static YIELDS: OnceLock<bool> = OnceLock::new();
        let yields = *YIELDS.get_or_init(|| {
            fn version() -> Option<u32> {
                let version: unsafe extern "C" fn() -> u32 = resolve!(c"uv_version");
                Some(unsafe { version() })
            }
            version() >= Some(UV_FLOOR)
        });
        host(env).filter(|_| yields && uv().is_some())
    }

    // What a live process keeps of its hold. The hold is on the loop thread of
    // its environment; the process may be dropped on any thread.
    pub(crate) struct Link {
        env: usize,
        hold: *mut Hold,
        wake: Mutex<Option<usize>>,
        send: unsafe extern "C" fn(H) -> i32,
        gone: AtomicBool,
    }
    unsafe impl Send for Link {}
    unsafe impl Sync for Link {}

    pub(crate) struct Owner(pub(crate) Arc<Link>);

    impl Drop for Owner {
        fn drop(&mut self) {
            self.0.gone.store(true, Ordering::Release);
            let wake = self.0.wake.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(handle) = *wake {
                unsafe { (self.0.send)(handle as H) };
            }
        }
    }

    // Every libuv handle of a hold: the storage libuv uses, then the hold.
    #[repr(C)]
    struct LiveHandle {
        storage: Storage,
        owner: *mut Hold,
    }

    impl LiveHandle {
        fn new(owner: *mut Hold) -> *mut Self {
            Box::into_raw(Box::new(LiveHandle { storage: [MaybeUninit::zeroed(); 32], owner }))
        }

        unsafe fn owner(raw: H) -> *mut Hold {
            unsafe { (*raw.cast::<LiveHandle>()).owner }
        }
    }

    // What the loop keeps for one live process (or, for one later turn, for one
    // read). Poll handles stay armed between reads: a read that finds them
    // armed changes nothing in the loop's poller (only the cancel descriptor is
    // looked up again). proc_read.pruv decides what happens to them.
    struct Hold {
        host: Host,
        uv: Uv,
        state: rules::Hold,
        hook: napi_async_cleanup_hook_handle,
        // uv_async of a process, or the timer of a one-turn hold.
        wake: *mut LiveHandle,
        polls: [*mut LiveHandle; 4],
        slots: [rules::Slot; 4],
        // Duplicates the handles watch: libuv allows one handle per descriptor,
        // and the originals are closed by their owners at any time. Room is
        // watched on stdin itself, since a duplicate would hold the pipe open.
        fds: [Option<OwnedFd>; 3],
        // Which object the wake handle watches.
        cancel: (u64, u64),
        link: Option<Arc<Link>>,
        task: Option<Box<LiveRead>>,
    }

    fn identity(fd: i32) -> Option<(u64, u64)> {
        use std::os::{fd::FromRawFd, unix::fs::MetadataExt};
        let file = std::mem::ManuallyDrop::new(unsafe { std::fs::File::from_raw_fd(fd) });
        file.metadata().ok().map(|m| (m.dev(), m.ino()))
    }

    impl Hold {
        fn new(host: Host, uv: Uv) -> *mut Self {
            Box::into_raw(Box::new(Hold {
                host,
                uv,
                state: rules::Hold { reading: false, waits: false, busy: false, closing: false, handles: 1, left: 0 },
                hook: null_mut(),
                wake: null_mut(),
                polls: [null_mut(); 4],
                slots: [rules::Slot { held: false, armed: false }; 4],
                fds: [None, None, None],
                cancel: (0, 0),
                link: None,
                task: None,
            }))
        }

        unsafe fn hooked(hold: *mut Self) -> bool {
            unsafe {
                napi_add_async_cleanup_hook((*hold).host.env, Some(live_cleanup), hold.cast(), &raw mut (*hold).hook)
                    == Status::napi_ok
            }
        }

        // Closes the handle of one descriptor, then lets go of its duplicate.
        unsafe fn unlend(hold: *mut Self, i: usize) {
            unsafe {
                if rules::live_unlend(&mut (*hold).slots[i]) {
                    let raw = std::mem::replace(&mut (*hold).polls[i], null_mut());
                    ((*hold).host.close)(raw.cast(), unused);
                }
                if i != ROOM {
                    (*hold).fds[i] = None;
                }
            }
        }

        // Makes the handle of one descriptor match what this round waits for.
        unsafe fn watch(hold: *mut Self, i: usize, fd: i32, events: i16) -> bool {
            unsafe {
                let host = (*hold).host;
                // stdout and the exit are the same object for the life of the
                // process. The cancel of a call may be another one each time.
                let object = if i == WAKE && fd >= 0 {
                    let Some(object) = identity(fd) else { return false };
                    Some(object)
                } else {
                    None
                };
                let same = object.is_none_or(|object| object == (*hold).cancel);
                let step = rules::live_arm(&mut (*hold).slots[i], fd >= 0, same);
                if step == 0 {
                    return true;
                }
                if step == 4 {
                    (host.stop)((*hold).polls[i].cast());
                    return true;
                }
                if step == 2 {
                    (host.close)((*hold).polls[i].cast(), unused);
                    (*hold).polls[i] = null_mut();
                    (*hold).fds[i] = None;
                }
                if step != 1 {
                    let watched = if i == ROOM {
                        fd
                    } else {
                        let Ok(copy) = BorrowedFd::borrow_raw(fd).try_clone_to_owned() else {
                            rules::live_unlend(&mut (*hold).slots[i]);
                            return false;
                        };
                        (*hold).fds[i].insert(copy).as_raw_fd()
                    };
                    let raw = LiveHandle::new(hold);
                    if (host.init)(host.event, raw.cast(), watched) != 0 {
                        drop(Box::from_raw(raw));
                        if i != ROOM {
                            (*hold).fds[i] = None;
                        }
                        rules::live_unlend(&mut (*hold).slots[i]);
                        return false;
                    }
                    // An idle handle does not keep the loop alive.
                    ((*hold).uv.unref)(raw.cast());
                    (*hold).polls[i] = raw;
                    if let Some(object) = object {
                        (*hold).cancel = object;
                    }
                }
                // poll(2) POLLOUT = 4, libuv UV_WRITABLE = 2.
                let mask = if events & 4 != 0 { 2 } else { 1 };
                if (host.start)((*hold).polls[i].cast(), mask, fired) != 0 {
                    Hold::unlend(hold, i);
                    return false;
                }
                true
            }
        }

        // The parked read, to be taken up or dropped.
        unsafe fn take(hold: *mut Self) -> Option<Box<LiveRead>> {
            unsafe {
                rules::live_leave(&mut (*hold).state);
                // stdin is the process's, and the read may close it.
                Hold::unlend(hold, ROOM);
                if (*hold).link.is_some() {
                    ((*hold).uv.unref)((*hold).wake.cast());
                }
                (*hold).task.take()
            }
        }

        unsafe fn close(hold: *mut Self) {
            unsafe {
                let close = (*hold).host.close;
                loop {
                    let [out, wake, exit, room] = (*hold).slots.map(|slot| slot.held);
                    if !(*hold).state.closing {
                        rules::live_count(&mut (*hold).state, out, wake, exit, room);
                    }
                    match rules::live_close_step(&mut (*hold).state) {
                        // No stream is read through libuv here.
                        1 => {}
                        // No callback comes after this. stdin may be closed
                        // with the dropped read, so its handle goes first.
                        2 => {
                            Hold::unlend(hold, ROOM);
                            for i in 0..ROOM {
                                if rules::live_arm(&mut (*hold).slots[i], false, true) == 4 {
                                    ((*hold).host.stop)((*hold).polls[i].cast());
                                }
                            }
                        }
                        3 => {
                            if let Some(mut read) = (*hold).task.take() {
                                read.op = None;
                                (read.finish)(None);
                            }
                        }
                        4 => {
                            if let Some(link) = &(*hold).link {
                                *link.wake.lock().unwrap_or_else(|e| e.into_inner()) = None;
                            }
                            for raw in (*hold).polls {
                                if !raw.is_null() {
                                    close(raw.cast(), live_closed);
                                }
                            }
                            close((*hold).wake.cast(), live_closed);
                        }
                        _ => return,
                    }
                }
            }
        }
    }

    unsafe extern "C" fn live_closed(raw: H) {
        unsafe {
            let handle = Box::from_raw(raw.cast::<LiveHandle>());
            let hold = handle.owner;
            if rules::live_closed(&mut (*hold).state) {
                let hook = (*hold).hook;
                drop(Box::from_raw(hold));
                if !hook.is_null() {
                    napi_remove_async_cleanup_hook(hook);
                }
            }
        }
    }

    // A handle closed before its hold: nothing else waits for it.
    unsafe extern "C" fn unused(raw: H) {
        unsafe { drop(Box::from_raw(raw.cast::<LiveHandle>())) };
    }

    unsafe extern "C" fn live_cleanup(_: napi_async_cleanup_hook_handle, data: H) {
        unsafe { Hold::close(data.cast()) };
    }

    // The hold of a process, for its Unix loop reads.
    pub(crate) fn adopt() -> Option<Owner> {
        let host = HOST.get()?;
        let uv = uv()?;
        unsafe {
            let hold = Hold::new(host, uv);
            let wake = LiveHandle::new(hold);
            if (uv.async_init)(host.event, wake.cast(), woken) != 0 {
                drop(Box::from_raw(wake));
                drop(Box::from_raw(hold));
                return None;
            }
            (uv.unref)(wake.cast());
            (*hold).wake = wake;
            let link = Arc::new(Link {
                env: host.env as usize,
                hold,
                wake: Mutex::new(Some(wake as usize)),
                send: uv.send,
                gone: AtomicBool::new(false),
            });
            (*hold).link = Some(link.clone());
            if !Hold::hooked(hold) {
                Hold::close(hold);
                return None;
            }
            Some(Owner(link))
        }
    }

    // The process was dropped.
    unsafe extern "C" fn woken(raw: H) {
        unsafe {
            let hold = LiveHandle::owner(raw);
            // libuv clears its pending flag with a plain store: it is ordered
            // before the read of `gone`, so that a send merged into this wake is
            // not lost.
            std::sync::atomic::fence(Ordering::SeqCst);
            if (*hold).link.as_ref().is_some_and(|link| link.gone.load(Ordering::Acquire)) {
                Hold::close(hold);
            }
        }
    }

    // A watched descriptor is ready, or libuv gave up on it (POLLERR arrives as
    // UV_EBADF after stopping the handle). The read's own poll decides what
    // happened, including a closed stdin after a short write.
    unsafe extern "C" fn fired(raw: H, status: i32, _: i32) {
        unsafe {
            let hold = LiveHandle::owner(raw);
            let Some(i) = (0..4).find(|&i| (*hold).polls[i].cast() == raw) else {
                return;
            };
            let parked = rules::live_resume((*hold).state);
            if rules::live_fired(&mut (*hold).slots[i], parked, status < 0) {
                ((*hold).host.stop)(raw);
            }
            if !parked {
                return;
            }
            // Nothing of the hold is touched after this: the read may enter JS.
            if let Some(read) = Hold::take(hold) {
                run(read);
            }
        }
    }

    // One later turn of the loop, after `ms`: a one-turn hold with a timer.
    unsafe fn after(read: Box<LiveRead>, ms: u64) -> Result<(), Box<LiveRead>> {
        unsafe {
            let host = read.host;
            let Some(uv) = uv() else { return Err(read) };
            let hold = Hold::new(host, uv);
            let timer = LiveHandle::new(hold);
            if (host.timer)(host.event, timer.cast()) != 0 {
                drop(Box::from_raw(timer));
                drop(Box::from_raw(hold));
                return Err(read);
            }
            (*hold).wake = timer;
            if !Hold::hooked(hold) || rules::live_park(&mut (*hold).state, false) < 0 {
                Hold::close(hold);
                return Err(read);
            }
            (*hold).task = Some(read);
            if ms > 0 {
                (host.update)(host.event);
            }
            if (host.arm)(timer.cast(), due, ms, 0) != 0 {
                let read = Hold::take(hold);
                Hold::close(hold);
                return read.map_or(Ok(()), Err);
            }
            Ok(())
        }
    }

    unsafe fn later(read: Box<LiveRead>) -> Result<(), Box<LiveRead>> {
        unsafe { after(read, 0) }
    }

    unsafe extern "C" fn due(raw: H) {
        unsafe {
            let hold = LiveHandle::owner(raw);
            if !rules::live_resume((*hold).state) {
                return;
            }
            let read = Hold::take(hold);
            Hold::close(hold);
            if let Some(read) = read {
                run(read);
            }
        }
    }

    unsafe fn park(read: Box<LiveRead>, on: Interests) -> Result<(), Box<LiveRead>> {
        let Interests::Read { link, fds } = on else {
            return unsafe { after(read, 1) };
        };
        unsafe {
            let open = link.wake.lock().unwrap_or_else(|e| e.into_inner()).is_some();
            if !open || link.env != read.host.env as usize {
                return Err(read);
            }
            let hold = link.hold;
            if rules::live_park(&mut (*hold).state, false) < 0 {
                return Err(read);
            }
            (*hold).task = Some(read);
            ((*hold).uv.refer)((*hold).wake.cast());
            for (i, (fd, events)) in fds.into_iter().enumerate() {
                if !Hold::watch(hold, i, fd, events) {
                    return Hold::take(hold).map_or(Ok(()), Err);
                }
            }
            Ok(())
        }
    }
