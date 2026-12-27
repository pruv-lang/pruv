// The Unix leader remains waitable until the last signal to its process group by
// number. Linux reaps it earlier only to signal the group through its pidfd.
use self::tail::Tail;
#[cfg(unix)]
use self::polling::Fd;
#[cfg(unix)]
use ::std::os::fd::AsRawFd;
#[cfg(windows)]
use ::std::os::windows::io::{AsRawHandle, OwnedHandle, RawHandle};

pub struct LiveProcess {
    child: pruv_tree::Child,
    tree: Option<pruv_tree::Tree>,
    // No read is pending between calls.
    #[cfg(windows)]
    stdout: Option<OwnedHandle>,
    #[cfg(unix)]
    exit: ExitWatch,
    #[cfg(unix)]
    observed: bool,
    // The leader is reaped: its number no longer names the group.
    #[cfg(target_os = "linux")]
    released: bool,
    // A read has returned -3; the exit of the leader is not watched again.
    told: bool,
    // A write took less than it was given. A read that would otherwise wait
    // returns -4 once when stdin takes bytes again.
    short: bool,
    // Unix keeps stdin in `child`.
    #[cfg(windows)]
    input: Option<input::Input>,
    tail: Option<Tail>,
}

pub(super) fn spawn_live(
    program: &str,
    args: &[&[u8]],
    raw: bool,
    cwd: &str,
    names: &pruv_ProcessArgs,
    values: &pruv_ProcessArgs,
    inherit: bool,
    keep_stdin_open: bool,
    stderr_cap: i64,
    err: &mut i64,
) -> Option<LiveProcess> {
    *err = 2;
    let Ok((cmd, mut how)) = command(program, args, raw, cwd, names, values, inherit) else {
        *err = 1;
        return None;
    };
    if !(0..=STDERR_MAX).contains(&stderr_cap) {
        *err = 1;
        return None;
    }
    how.pipes = [keep_stdin_open, true, stderr_cap > 0];
    #[cfg(unix)]
    pruv_proc_sigpipe();
    #[cfg_attr(unix, allow(unused_mut))]
    let (mut child, tree) = pruv_tree::spawn(&cmd, &how).ok()?;
    let stderr = child.stderr.take();
    // Dropping the handle on a failure below ends the child.
    let mut live = LiveProcess {
        #[cfg(windows)]
        stdout: child.stdout.take().map(Into::into),
        #[cfg(windows)]
        input: None,
        child,
        tree: Some(tree),
        #[cfg(unix)]
        exit: ExitWatch::default(),
        #[cfg(unix)]
        observed: false,
        #[cfg(target_os = "linux")]
        released: false,
        told: false,
        short: false,
        tail: None,
    };
    #[cfg(unix)]
    if let Some(fd) = live.child.stdin.as_ref().map(AsRawFd::as_raw_fd) {
        // A write never waits. This end has its own file description.
        const NONBLOCK: i32 = if cfg!(target_os = "macos") { 4 } else { 0o4000 };
        let flags = unsafe { polling::fcntl(fd, 3) };
        if flags < 0 || unsafe { polling::fcntl(fd, 4, flags | NONBLOCK) } < 0 {
            return None;
        }
    }
    #[cfg(windows)]
    if let Some(pipe) = live.child.stdin.take() {
        live.input = Some(input::Input::new(pipe.into())?);
    }
    if let Some(pipe) = stderr {
        live.tail = Some(Tail::start(pipe, stderr_cap as usize)?);
    }
    *err = 0;
    Some(live)
}

// A thread of its own is the only reader of the stderr pipe, so a child never
// waits on stderr, whether or not the caller is reading.
mod tail {
    use super::*;

    // Bytes still taken after the group is dead, so that a writer outside it
    // cannot hold the end of the process.
    const LAST: usize = 1 << 20;

    #[cfg(windows)]
    struct Stop {
        event: OwnedHandle,
        on: ::std::sync::atomic::AtomicBool,
    }

    pub(super) struct Tail {
        #[cfg(unix)]
        stop: Option<::std::io::PipeWriter>,
        #[cfg(windows)]
        stop: ::std::sync::Arc<Stop>,
        thread: Option<::std::thread::JoinHandle<Vec<u8>>>,
    }

    impl Tail {
        #[cfg(unix)]
        pub(super) fn start(mut pipe: ::std::process::ChildStderr, cap: usize) -> Option<Self> {
            use ::std::io::Read;
            let (stopped, stop) = pruv_tree::between_pipes(::std::io::pipe).ok()?;
            let thread = ::std::thread::Builder::new()
                .stack_size(1 << 16)
                .spawn(move || {
                    let (mut kept, mut ring) = (Vec::new(), Ring::new(0, cap as i64));
                    // As large as a grown pipe, so a flood costs a poll and a
                    // read per pipe full rather than per 8 KiB.
                    let mut buf = vec![0u8; 1 << 16];
                    let fd = input(pipe.as_raw_fd());
                    let mut fds = [fd, input(stopped.as_raw_fd())];
                    let mut left = LAST;
                    while left > 0 {
                        let ready = if fds[1].revents == 0 {
                            polling::wait(&mut fds, None)
                        } else {
                            polling::peek(&mut [fd])
                        };
                        if ready != Ok(true) {
                            break;
                        }
                        // Stopped: take what the group wrote before it died.
                        if fds[1].revents != 0 && polling::peek(&mut [fd]) != Ok(true) {
                            break;
                        }
                        let room = left.min(buf.len());
                        match pipe.read(&mut buf[..room]) {
                            Ok(0) => break,
                            Ok(n) => {
                                ring.append(&mut kept, &buf[..n], true);
                                if fds[1].revents != 0 {
                                    left = left.saturating_sub(n);
                                }
                            }
                            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                            Err(_) => break,
                        }
                    }
                    ring.finish(&mut kept);
                    kept
                })
                .ok()?;
            Some(Self { stop: Some(stop), thread: Some(thread) })
        }

        #[cfg(windows)]
        pub(super) fn start(pipe: ::std::process::ChildStderr, cap: usize) -> Option<Self> {
            use ::std::sync::atomic::Ordering;
            let stop = ::std::sync::Arc::new(Stop {
                event: overlapped::pipe_event()?,
                on: false.into(),
            });
            let watched = stop.clone();
            let thread = ::std::thread::Builder::new()
                .stack_size(1 << 16)
                .spawn(move || {
                    let (mut kept, mut ring) = (Vec::new(), Ring::new(0, cap as i64));
                    let mut buf = [0u8; 8192];
                    let handles = [watched.event.as_raw_handle()];
                    let mut left = LAST;
                    while left > 0 {
                        let (code, n, stopped) = apc::read(pipe.as_raw_handle(), &mut buf, &handles);
                        ring.append(&mut kept, &buf[..n as usize], true);
                        if n == 0 && (stopped.is_some() || code != 0) {
                            break;
                        }
                        if watched.on.load(Ordering::Acquire) {
                            left = left.saturating_sub(n as usize);
                        }
                    }
                    ring.finish(&mut kept);
                    kept
                })
                .ok()?;
            Some(Self { stop, thread: Some(thread) })
        }

        // Call after the group is dead: the last bytes are in the pipe then.
        pub(super) fn finish(&mut self) -> Vec<u8> {
            // A byte, not only the close: a fork elsewhere may still hold the writer.
            #[cfg(unix)]
            if let Some(mut stop) = self.stop.take() {
                let _ = ::std::io::Write::write_all(&mut stop, &[0]);
            }
            #[cfg(windows)]
            {
                #[link(name = "kernel32")]
                unsafe extern "system" {
                    fn SetEvent(event: RawHandle) -> i32;
                }
                self.stop.on.store(true, ::std::sync::atomic::Ordering::Release);
                unsafe { SetEvent(self.stop.event.as_raw_handle()) };
            }
            self.thread.take().and_then(|thread| thread.join().ok()).unwrap_or_default()
        }
    }

    impl Drop for Tail {
        fn drop(&mut self) {
            let _ = self.finish();
        }
    }
}

#[cfg(windows)]
mod input {
    use super::overlapped::{pipe_closed, pipe_event, Overlapped};
    use ::std::{
        cell::UnsafeCell,
        os::windows::io::{AsRawHandle, OwnedHandle, RawHandle},
        ptr::NonNull,
    };

    const BUFFER: usize = 65536;

    type Completion = unsafe extern "system" fn(u32, u32, *mut Op);

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn BindIoCompletionCallback(file: RawHandle, done: Completion, flags: u32) -> i32;
        fn SetEvent(event: RawHandle) -> i32;
        fn ResetEvent(event: RawHandle) -> i32;
        fn WaitForSingleObject(h: RawHandle, ms: u32) -> u32;
        fn GetOverlappedResult(h: RawHandle, op: *mut Overlapped, done: *mut u32, wait: i32) -> i32;
        fn WriteFile(h: RawHandle, buf: *const u8, n: u32, done: *mut u32, op: *mut Overlapped) -> i32;
        fn CancelIoEx(h: RawHandle, op: *mut Overlapped) -> i32;
    }

    // The kernel's operation, then the event its completion sets.
    #[repr(C)]
    struct Op {
        io: Overlapped,
        done: RawHandle,
    }

    unsafe extern "system" fn completed(_code: u32, _n: u32, op: *mut Op) {
        unsafe { SetEvent((*op).done) };
    }

    // Windows has no wait for room in a pipe, so the handle keeps a copy of
    // what it took and writes it with one overlapped operation at a time.
    //
    // The operation outlives the thread that started it only when the pipe is
    // bound to a completion port and the operation names no event. The pool's
    // port is used: its callback sets `done`. The pipe handle of a bound pipe
    // does not signal when the operation ends.
    pub(super) struct Input {
        pipe: OwnedHandle,
        done: OwnedHandle,
        // Both are the kernel's while `active`.
        op: NonNull<UnsafeCell<Op>>,
        buf: Vec<u8>,
        active: bool,
        pub(super) closing: bool,
    }

    // The operation is reached only through this value and its callback.
    unsafe impl Send for Input {}

    impl Input {
        pub(super) fn new(pipe: OwnedHandle) -> Option<Self> {
            let done = pipe_event()?;
            if unsafe { BindIoCompletionCallback(pipe.as_raw_handle(), completed, 0) } == 0 {
                return None;
            }
            let op = Box::new(UnsafeCell::new(Op {
                io: Overlapped::default(),
                done: done.as_raw_handle(),
            }));
            Some(Self {
                pipe,
                done,
                op: NonNull::from(Box::leak(op)),
                buf: vec![0; BUFFER],
                active: false,
                closing: false,
            })
        }

        // Signalled when the write in flight is over.
        pub(super) fn event(&self) -> RawHandle {
            self.done.as_raw_handle()
        }

        fn op(&self) -> *mut Overlapped {
            unsafe { self.op.as_ref() }.get().cast()
        }

        // True once the callback of the write in flight has run, waiting up to `ms`.
        fn over(&self, ms: u32) -> bool {
            unsafe { WaitForSingleObject(self.done.as_raw_handle(), ms) == 0 }
        }

        // -1 when the child closed stdin, else -2.
        fn failure() -> i64 {
            if pipe_closed(::std::io::Error::last_os_error().raw_os_error()) {
                -1
            } else {
                -2
            }
        }

        // True when no write is in flight.
        pub(super) fn idle(&mut self) -> Result<bool, i64> {
            if !self.active {
                return Ok(true);
            }
            if !self.over(0) {
                return Ok(false);
            }
            self.active = false;
            let mut n = 0;
            if unsafe { GetOverlappedResult(self.pipe.as_raw_handle(), self.op(), &mut n, 0) } == 0 {
                return Err(Self::failure());
            }
            Ok(true)
        }

        // Call when idle. Takes at most one buffer of `data`.
        pub(super) fn send(&mut self, data: &[u8]) -> Result<usize, i64> {
            let n = data.len().min(BUFFER);
            if n == 0 {
                return Ok(0);
            }
            self.buf[..n].copy_from_slice(&data[..n]);
            let op = self.op();
            let ok = unsafe {
                ResetEvent(self.done.as_raw_handle());
                op.write(Overlapped::default());
                WriteFile(self.pipe.as_raw_handle(), self.buf.as_ptr(), n as u32, ::std::ptr::null_mut(), op)
            };
            // ERROR_IO_PENDING
            if ok == 0 && ::std::io::Error::last_os_error().raw_os_error() != Some(997) {
                return Err(Self::failure());
            }
            self.active = true;
            Ok(n)
        }
    }

    impl Drop for Input {
        fn drop(&mut self) {
            if self.active {
                unsafe { CancelIoEx(self.pipe.as_raw_handle(), self.op()) };
                // The buffer and the operation are free once the callback has run.
                if !self.over(u32::MAX) {
                    ::std::mem::forget(::std::mem::take(&mut self.buf));
                    return;
                }
            }
            drop(unsafe { Box::from_raw(self.op.as_ptr()) });
        }
    }
}

#[cfg(windows)]
impl LiveProcess {
    // Lets go of a closing stdin once its last write is over.
    fn settle_close(&mut self) {
        if let Some(input) = &mut self.input {
            if input.closing && !matches!(input.idle(), Ok(false)) {
                self.input = None;
            }
        }
    }

    // What a wait watches for stdin: the end of the write in flight.
    fn room(&self) -> Option<RawHandle> {
        let input = self.input.as_ref().filter(|input| self.short || input.closing)?;
        Some(input.event())
    }

    // The write in flight is over: -4 for a short write, nothing for a close.
    fn took(&mut self) -> Option<i64> {
        if self.input.as_ref().is_some_and(|input| input.closing) {
            self.input = None;
        }
        ::std::mem::take(&mut self.short).then_some(-4)
    }

    pub(super) fn read(&mut self, buf: &mut [u8], wake: RawHandle) -> i64 {
        loop {
            self.settle_close();
            let room = self.room();
            let Some(pipe) = &self.stdout else { break };
            if buf.is_empty() {
                break;
            }
            let child = (!self.told).then(|| self.child.as_raw_handle());
            let mut handles = [wake; 3];
            let mut count = 1;
            for handle in [child, room].into_iter().flatten() {
                handles[count] = handle;
                count += 1;
            }
            let (code, n, stopped) = apc::read(pipe.as_raw_handle(), buf, &handles[..count]);
            // Bytes that arrived before a cancellation are already out of the pipe.
            if n != 0 {
                return i64::from(n);
            }
            let woken = stopped == Some(0);
            let exited = child.is_some() && stopped == Some(1);
            let took = room.is_some() && stopped == Some(count - 1);
            match code {
                0 => {}
                // Every writer has closed the pipe.
                109 | 232 | 233 => self.stdout = None,
                _ if !woken && !exited && !took => return -2,
                _ => {}
            }
            if woken {
                return -1;
            }
            // The leader exited and something else still holds stdout open.
            if exited && self.stdout.is_some() {
                self.told = true;
                return -3;
            }
            if took && self.stdout.is_some() {
                if let Some(code) = self.took() {
                    return code;
                }
            }
        }
        loop {
            self.settle_close();
            let room = self.room();
            // With stdout still open (no room for its bytes) the exit of the
            // leader is reported once, as -3.
            let open = self.stdout.is_some();
            let child = (!(open && self.told)).then(|| self.child.as_raw_handle());
            let mut handles = [wake; 3];
            let mut count = 1;
            for handle in [child, room].into_iter().flatten() {
                handles[count] = handle;
                count += 1;
            }
            match wait_handles(&handles[..count], None, 5) {
                Ok(0) => return -1,
                Ok(1) if child.is_some() => {
                    self.told |= open;
                    return if open { -3 } else { 0 };
                }
                Ok(_) => {
                    if let Some(code) = self.took() {
                        return code;
                    }
                }
                Err(_) => return -2,
            }
        }
    }

    pub(super) fn write(&mut self, data: &[u8]) -> i64 {
        let Some(input) = self.input.as_mut().filter(|input| !input.closing) else {
            return -1;
        };
        let taken = match input.idle() {
            Ok(true) => input.send(data),
            Ok(false) => Ok(0),
            Err(code) => Err(code),
        };
        match taken {
            Ok(n) => {
                if !data.is_empty() {
                    self.short = n < data.len();
                }
                n as i64
            }
            Err(code) => {
                self.short = false;
                self.input = None;
                code
            }
        }
    }

    pub(super) fn close_stdin(&mut self) {
        self.short = false;
        if let Some(input) = &mut self.input {
            input.closing = true;
        }
        self.settle_close();
    }
}

#[cfg(unix)]
fn input(fd: i32) -> Fd {
    Fd {
        fd,
        events: 1,
        revents: 0,
    }
}

// A watch on the exit of a process that is not a child, None when it has exited.
#[cfg(target_os = "macos")]
fn watch_member(pid: u32) -> Result<Option<::std::os::fd::OwnedFd>, ()> {
    let mut watch = ExitWatch::default();
    match watch.start(pid) {
        Ok(true) => Ok(None),
        Ok(false) => watch.fd.take().map(Some).ok_or(()),
        Err(_) => Err(()),
    }
}

// Without pidfd there is no watch, so the whole grace is waited out.
#[cfg(all(unix, not(target_os = "macos")))]
fn watch_member(pid: u32) -> Result<Option<::std::os::fd::OwnedFd>, ()> {
    match pidfd(pid) {
        Some(watch) => Ok(Some(watch)),
        None if !pruv_tree::alive(pid as i64) => Ok(None),
        None => Err(()),
    }
}

// Signals the process group the pidfd's process leads or led
// (PIDFD_SIGNAL_PROCESS_GROUP): 0, or the errno.
#[cfg(target_os = "linux")]
fn signal_group(pidfd: i32, sig: i32) -> i32 {
    use ::std::os::raw::c_long;
    unsafe extern "C" {
        fn syscall(number: c_long, ...) -> c_long;
    }
    let none = ::std::ptr::null::<u8>();
    if unsafe { syscall(424, pidfd, sig, none, 4u32) } == 0 {
        return 0;
    }
    io::Error::last_os_error().raw_os_error().unwrap_or(-1)
}

#[cfg(unix)]
impl LiveProcess {
    // What a wait watches for stdin after a short write: room (POLLOUT).
    fn room(&self) -> Fd {
        let stdin = self.child.stdin.as_ref().filter(|_| self.short);
        Fd {
            fd: stdin.map_or(-1, AsRawFd::as_raw_fd),
            events: 4,
            revents: 0,
        }
    }

    pub(super) fn write(&mut self, data: &[u8]) -> i64 {
        use ::std::io::Write;
        let Some(pipe) = &mut self.child.stdin else {
            return -1;
        };
        loop {
            match pipe.write(data) {
                Ok(n) => {
                    if !data.is_empty() {
                        self.short = n < data.len();
                    }
                    return n as i64;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    self.short = true;
                    return 0;
                }
                Err(e) => {
                    self.short = false;
                    self.child.stdin = None;
                    return if e.kind() == io::ErrorKind::BrokenPipe { -1 } else { -2 };
                }
            }
        }
    }

    pub(super) fn close_stdin(&mut self) {
        self.short = false;
        self.child.stdin = None;
    }

    fn watch(&mut self) -> Result<Option<Fd>, i64> {
        if !self.observed {
            self.observed = self.exit.start(self.child.id())?;
            // macOS refuses to watch a leader as soon as it starts to exit, while
            // its stdout may still be open. Wait for the exit to finish (WEXITED
            // and WNOWAIT), so that -3 is not reported for the leader itself.
            #[cfg(target_os = "macos")]
            if self.observed {
                self.waitable(4 | 0x20)?;
            }
        }
        if self.observed {
            return Ok(None);
        }
        Ok(Some(input(self.exit.fd.as_ref().ok_or(5i64)?.as_raw_fd())))
    }

    // Looks at the leader's exit without reaping it: true when waitid has one.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn waitable(&self, flags: i32) -> Result<bool, i64> {
        unsafe extern "C" {
            fn waitid(kind: i32, id: u32, info: *mut u64, flags: i32) -> i32;
        }
        // siginfo_t starts with si_signo. WNOHANG leaves it zero when no exit
        // is available. Match notify_exit's aligned storage.
        let mut info = [0u64; 32];
        loop {
            if unsafe { waitid(1, self.child.id(), info.as_mut_ptr(), flags) } == 0 {
                return Ok(info[0] != 0);
            }
            if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                return Err(5);
            }
        }
    }

    // Confirms what the fallback thread reported, still leaving the leader waitable.
    #[cfg(target_os = "linux")]
    fn fallback_exited(&self) -> Result<bool, i64> {
        self.waitable(4 | 1 | 0x01000000)
    }

    fn observe_exit(&mut self, fd: Fd) -> Result<(), i64> {
        if fd.revents & 1 == 0 {
            return Err(5);
        }
        #[cfg(target_os = "linux")]
        if self.exit.waiter.is_some() && !self.fallback_exited()? {
            return Err(5);
        }
        self.observed = true;
        Ok(())
    }

    // One round of a read: what it waits for (stdout, the wake pipe, the exit
    // of the leader, room in stdin), and whether the round only looks, to report
    // a seen exit when nothing is ready. Err is the result of the read.
    fn prepare(&mut self, empty: bool, wake: i32) -> Result<([Fd; 4], bool), i64> {
        let Some(fd) = self.child.stdout.as_ref().map(AsRawFd::as_raw_fd) else {
            // EOF closes only the stream. Cancellation leaves the watcher installed.
            return match self.watch() {
                Ok(Some(exit)) => Ok(([input(-1), input(wake), exit, self.room()], false)),
                Ok(None) => Err(0),
                Err(_) => Err(-2),
            };
        };
        // With no room for its bytes stdout is not looked at.
        let fd = if empty { -1 } else { fd };
        // The exit of the leader is watched until it has been reported once.
        let exit = if self.told {
            None
        } else {
            match self.watch() {
                Ok(exit) => exit,
                // No watch (out of descriptors): what is ready is still read.
                Err(_) if polling::peek(&mut [input(fd), input(wake), self.room()]) == Ok(true) => None,
                Err(_) => return Err(-2),
            }
        };
        // A seen exit is reported when nothing is ready to read.
        let report = !self.told && self.observed;
        Ok((
            [input(fd), input(wake), exit.unwrap_or(input(-1)), self.room()],
            report,
        ))
    }

    // Acts on what a round found ready. None: the read takes another round.
    fn act(&mut self, buf: &mut [u8], fds: &[Fd; 4], ready: Result<bool, i64>) -> Option<i64> {
        use ::std::io::Read;
        match ready {
            Ok(true) => {}
            Ok(false) => {
                self.told = true;
                return Some(-3);
            }
            Err(_) => return Some(-2),
        }
        if fds[1].revents != 0 {
            return Some(-1);
        }
        if fds[0].revents == 0 {
            if fds[2].revents == 0 {
                self.short = false;
                return Some(-4);
            }
            // The exit is ready. The next round looks at stdout again,
            // so what the leader wrote or closed before exiting comes first.
            return self.observe_exit(fds[2]).is_err().then_some(-2);
        }
        let pipe = self.child.stdout.as_mut();
        match pipe.map(|pipe| pipe.read(buf)) {
            Some(Ok(0)) => self.child.stdout = None,
            Some(Ok(n)) => return Some(n as i64),
            // A non-blocking stdout may have nothing after all: wait again.
            Some(Err(e))
                if matches!(
                    e.kind(),
                    io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                ) => {}
            _ => return Some(-2),
        }
        None
    }

    pub(super) fn read(&mut self, buf: &mut [u8], wake: i32) -> i64 {
        loop {
            let (mut fds, report) = match self.prepare(buf.is_empty(), wake) {
                Ok(round) => round,
                Err(code) => return code,
            };
            let ready = if report {
                polling::peek(&mut fds)
            } else {
                polling::wait(&mut fds, None)
            };
            if let Some(code) = self.act(buf, &fds, ready) {
                return code;
            }
        }
    }

    // Whether the group has no process left, asked without listing /proc. The
    // leader's pidfd holds the group's identity, so once the leader is reaped a
    // signal through it reaches this group or nothing, never a later group with
    // the same number. Without that signal (before Linux 6.9, or no pidfd) the
    // leader stays unreaped and only the listing tells.
    #[cfg(target_os = "linux")]
    fn group_empty(&mut self) -> bool {
        if !self.observed || self.exit.waiter.is_some() {
            return false;
        }
        let Some(fd) = self.exit.fd.as_ref().map(AsRawFd::as_raw_fd) else {
            return false;
        };
        if !self.released {
            // Reap only once the kernel is known to have the signal.
            if !matches!(signal_group(fd, 0), 0 | 3)
                || !matches!(self.child.try_wait(), Ok(Some(_)))
            {
                return false;
            }
            self.released = true;
        }
        signal_group(fd, 0) == 3 // ESRCH
    }

    // A watch on a member of the group that still runs, once the leader has
    // exited. None: no member is left. Err: one may be left unwatched.
    fn straggler(&self, deadline: Instant) -> Result<Option<::std::os::fd::OwnedFd>, ()> {
        let mut seen = Vec::new();
        // The listing has to show the unreaped leader, or else this process.
        #[cfg(target_os = "linux")]
        let present = if self.released { ::std::process::id() } else { self.child.id() };
        #[cfg(not(target_os = "linux"))]
        let present = self.child.id();
        loop {
            let mut new = false;
            for pid in pruv_tree::members(self.child.id(), present).ok_or(())? {
                if let Some(watch) = watch_member(pid)? {
                    return Ok(Some(watch));
                }
                if !seen.contains(&pid) {
                    seen.push(pid);
                    new = true;
                }
            }
            // A member that exited during the listing may have left a child that
            // the listing missed: list again until nothing is new.
            if !new {
                return Ok(None);
            }
            if Instant::now() >= deadline {
                return Err(());
            }
        }
    }

    fn terminate(&mut self, ms: i64) -> Result<(), i64> {
        // No grace: KILL at once, with no TERM that the KILL would race.
        if ms == 0 {
            return Ok(());
        }
        // Ok(None): a read has already seen the leader exit. A leader that cannot
        // be watched still gets TERM and the whole grace before the error.
        let exit = self.watch();
        let deadline = Instant::now() + Duration::from_millis(ms as u64);
        // Descendants get TERM even when the leader is gone; the unreaped leader
        // keeps the group id reserved. The leader can move out of the group. A
        // rejected TERM still gets a drain.
        let _ = pruv_tree::signal(self.child.id() as i64, true, false);
        // End of file only after TERM is pending. What the pipe holds is read
        // first.
        self.close_stdin();
        // The exit watched is the leader's, then that of one running member at a
        // time, until none is left.
        let mut member = None;
        let mut unwatched = exit.is_err();
        let mut fds = [
            exit.as_ref().ok().copied().flatten().unwrap_or(input(-1)),
            input(self.child.stdout.as_ref().map_or(-1, AsRawFd::as_raw_fd)),
        ];
        while Instant::now() < deadline {
            if fds[0].fd < 0 && !unwatched {
                #[cfg(target_os = "linux")]
                if self.group_empty() {
                    break;
                }
                match self.straggler(deadline) {
                    Ok(None) => break,
                    Ok(Some(watch)) => fds[0] = input(member.insert(watch).as_raw_fd()),
                    Err(()) => unwatched = true,
                }
            }
            if !polling::wait(&mut fds, deadline).map_err(|_| 5i64)? {
                break;
            }
            if fds[0].revents != 0 {
                if !self.observed {
                    self.observe_exit(fds[0])?;
                }
                fds[0].fd = -1;
            }
            // Members keep writing while they clean up.
            if fds[1].revents != 0 {
                let mut discard = |_: usize, _: &[u8]| Ok(());
                if capture_chunk::<16384>(fds[1].fd, 0, &mut discard).unwrap_or(0) == 0 {
                    fds[1].fd = -1;
                }
            }
        }
        exit.map(drop)
    }

}

// How long End waits for the processes of a terminated Job.
#[cfg(windows)]
const EMPTY_MS: u32 = 5000;

impl LiveProcess {
    fn reap(&mut self) -> Result<i64, i64> {
        let tree = self.tree.take().ok_or(5i64)?;
        #[cfg(unix)]
        let observed = self.observed;
        #[cfg(windows)]
        let observed = false;
        #[cfg(target_os = "linux")]
        let killed = if self.released {
            // kill(-pgid) could reach a later group by now; the pidfd cannot.
            // EPERM, members that take no signal, is success: the unreaped
            // leader took kill(-pgid) for them.
            let fd = self.exit.fd.as_ref().map(AsRawFd::as_raw_fd);
            fd.is_some_and(|fd| matches!(signal_group(fd, 9), 0 | 1 | 3))
        } else {
            kill_group(&mut self.child, &tree, observed)
        };
        #[cfg(not(target_os = "linux"))]
        let killed = kill_group(&mut self.child, &tree, observed);
        // Closing the Job kills what a failed termination left.
        #[cfg(windows)]
        drop(tree);
        let status = self.child.wait();
        #[cfg(unix)]
        self.exit.join();
        if !killed {
            return Err(6);
        }
        status.map(pruv_proc_status).map_err(|_| 5)
    }

    // Windows has no TERM, so the grace period does not apply. The Job's
    // processes end at once, and are waited for before stdin is closed.
    pub(super) fn end(mut self, _ms: i64, err: &mut Vec<u8>) -> Result<i64, i64> {
        #[cfg(unix)]
        let outcome = self.terminate(_ms);
        #[cfg(windows)]
        let outcome = match &self.tree {
            Some(tree) => tree.end(EMPTY_MS).map_err(|_| 6),
            None => Ok(()),
        };
        let code = self.reap();
        // The group is dead or past help: what it wrote to stderr is in.
        if let Some(mut tail) = self.tail.take() {
            let mut kept = tail.finish();
            if err.is_empty() && err.capacity() == 0 {
                *err = kept;
            } else {
                err.append(&mut kept);
            }
        }
        let code = code?;
        outcome.map(|()| code)
    }
}

impl Drop for LiveProcess {
    fn drop(&mut self) {
        if self.tree.is_some() {
            let _ = self.reap();
        }
    }
}
