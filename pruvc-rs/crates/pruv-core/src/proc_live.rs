// The Unix leader remains waitable until the last signal to its process group.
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
    // A read has returned -3; the exit of the leader is not watched again.
    told: bool,
}

pub(super) fn spawn_live(
    program: &str,
    args: &[&[u8]],
    raw: bool,
    cwd: &str,
    names: &pruv_ProcessArgs,
    values: &pruv_ProcessArgs,
    inherit: bool,
    err: &mut i64,
) -> Option<LiveProcess> {
    *err = 2;
    let Ok((cmd, mut how)) = command(program, args, raw, cwd, names, values, inherit) else {
        *err = 1;
        return None;
    };
    how.pipes = [false, true, false];
    #[cfg(unix)]
    pruv_proc_sigpipe();
    #[cfg_attr(unix, allow(unused_mut))]
    let (mut child, tree) = pruv_tree::spawn(&cmd, &how).ok()?;
    *err = 0;
    Some(LiveProcess {
        #[cfg(windows)]
        stdout: child.stdout.take().map(Into::into),
        child,
        tree: Some(tree),
        #[cfg(unix)]
        exit: ExitWatch::default(),
        #[cfg(unix)]
        observed: false,
        told: false,
    })
}

// A read completes through an APC, as std reads a child's pipe. Completion through
// an event costs a child that writes many small pieces about 40% more time.
#[cfg(windows)]
mod apc {
    use ::std::{io, os::windows::io::RawHandle};

    const WAIT_IO_COMPLETION: u32 = 0xc0;

    #[repr(C)]
    #[derive(Default)]
    struct Op {
        internal: usize,
        high: usize,
        offset: [u32; 2],
        event: usize,
        // Error code and byte count, set when the read is over.
        done: Option<(u32, u32)>,
    }

    type Completion = unsafe extern "system" fn(u32, u32, *mut Op);

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ReadFileEx(h: RawHandle, buf: *mut u8, n: u32, op: *mut Op, done: Completion) -> i32;
        fn WaitForMultipleObjectsEx(n: u32, h: *const RawHandle, all: i32, ms: u32, alert: i32) -> u32;
        fn SleepEx(ms: u32, alert: i32) -> u32;
        fn CancelIoEx(h: RawHandle, op: *mut Op) -> i32;
    }

    unsafe extern "system" fn completed(code: u32, n: u32, op: *mut Op) {
        unsafe { (*op).done = Some((code, n)) };
    }

    /// One read of `h`, cancelled when a handle of `stop` signals first. Returns the
    /// error code, the bytes read and the index of that handle.
    pub(super) fn read(h: RawHandle, buf: &mut [u8], stop: &[RawHandle]) -> (u32, u32, Option<usize>) {
        let mut op = Op::default();
        // The kernel writes through this pointer until `done` is set. Every path
        // below that started a read waits for that before `op` and `buf` are released.
        let at: *mut Op = &mut op;
        let len = buf.len().min(u32::MAX as usize) as u32;
        if unsafe { ReadFileEx(h, buf.as_mut_ptr(), len, at, completed) } == 0 {
            let code = io::Error::last_os_error().raw_os_error().unwrap_or(-1);
            return (code as u32, 0, None);
        }
        let mut stopped = None;
        // Bytes that are already there are delivered before any handle is looked at.
        unsafe { SleepEx(0, 1) };
        loop {
            if let Some((code, n)) = unsafe { (*at).done } {
                return (code, n, stopped);
            }
            if stopped.is_some() {
                unsafe { SleepEx(u32::MAX, 1) };
                continue;
            }
            let count = stop.len() as u32;
            let signalled = unsafe { WaitForMultipleObjectsEx(count, stop.as_ptr(), 0, u32::MAX, 1) };
            if signalled != WAIT_IO_COMPLETION {
                // A failed wait gives an index outside `stop`.
                stopped = Some(signalled as usize);
                unsafe { CancelIoEx(h, at) };
            }
        }
    }
}

#[cfg(windows)]
impl LiveProcess {
    pub(super) fn read(&mut self, buf: &mut [u8], wake: RawHandle) -> i64 {
        while let Some(pipe) = &self.stdout {
            let handles = [wake, self.child.as_raw_handle()];
            let watched = &handles[..2 - usize::from(self.told)];
            let (code, n, stopped) = apc::read(pipe.as_raw_handle(), buf, watched);
            // Bytes that arrived before a cancellation are already out of the pipe.
            if n != 0 {
                return i64::from(n);
            }
            let (woken, exited) = (stopped == Some(0), stopped == Some(1));
            match code {
                0 => {}
                // Every writer has closed the pipe.
                109 | 232 | 233 => self.stdout = None,
                _ if !woken && !exited => return -2,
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
        }
        match wait_handles(&[wake, self.child.as_raw_handle()], None, 5) {
            Ok(0) => -1,
            Ok(_) => 0,
            Err(_) => -2,
        }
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

#[cfg(unix)]
impl LiveProcess {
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

    // The fallback thread may not have run yet when the leader is already
    // a zombie. Check synchronously before TERM, still leaving it waitable.
    #[cfg(target_os = "linux")]
    fn fallback_exited(&self) -> Result<bool, i64> {
        self.waitable(4 | 1 | 0x01000000)
    }

    fn exit_ready(&self, exit: &mut Fd) -> Result<bool, i64> {
        #[cfg(target_os = "linux")]
        if self.exit.waiter.is_some() {
            return self.fallback_exited();
        }
        polling::ready(exit)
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

    pub(super) fn read(&mut self, buf: &mut [u8], wake: i32) -> i64 {
        use ::std::io::Read;
        while let Some(fd) = self.child.stdout.as_ref().map(AsRawFd::as_raw_fd) {
            // The exit of the leader is watched until it has been reported once.
            let exit = if self.told {
                None
            } else {
                match self.watch() {
                    Ok(exit) => exit,
                    // No watch (out of descriptors): what is ready is still read.
                    Err(_) if polling::peek(&mut [input(fd), input(wake)]) == Ok(true) => None,
                    Err(_) => return -2,
                }
            };
            // A seen exit is reported when nothing is ready to read.
            let report = !self.told && self.observed;
            let mut fds = [input(fd), input(wake), exit.unwrap_or(input(-1))];
            let ready = if report {
                polling::peek(&mut fds)
            } else {
                polling::wait(&mut fds, None)
            };
            match ready {
                Ok(true) => {}
                Ok(false) => {
                    self.told = true;
                    return -3;
                }
                Err(_) => return -2,
            }
            if fds[1].revents != 0 {
                return -1;
            }
            if fds[0].revents == 0 {
                // Only the exit is ready. The next round looks at stdout again,
                // so what the leader wrote or closed before exiting comes first.
                if self.observe_exit(fds[2]).is_err() {
                    return -2;
                }
                continue;
            }
            let pipe = self.child.stdout.as_mut();
            match pipe.map(|pipe| pipe.read(buf)) {
                Some(Ok(0)) => self.child.stdout = None,
                Some(Ok(n)) => return n as i64,
                Some(Err(e)) if e.kind() == io::ErrorKind::Interrupted => continue,
                _ => return -2,
            }
        }
        // EOF closes only the stream. Cancellation leaves the watcher installed.
        let exit = match self.watch() {
            Ok(Some(fd)) => fd,
            Ok(None) => return 0,
            Err(_) => return -2,
        };
        let mut fds = [exit, input(wake)];
        if polling::wait(&mut fds, None).is_err() {
            return -2;
        }
        if fds[1].revents != 0 {
            return -1;
        }
        self.observe_exit(fds[0]).map_or(-2, |()| 0)
    }

    fn terminate(&mut self, ms: i64) -> Result<(), i64> {
        let Some(mut exit) = self.watch()? else {
            return Ok(());
        };
        if self.exit_ready(&mut exit)? {
            self.observed = true;
            return Ok(());
        }
        let deadline = Instant::now() + Duration::from_millis(ms as u64);
        // The leader can move out of the group. A rejected TERM still gets a drain.
        let _ = pruv_tree::signal(self.child.id() as i64, true, false);
        let mut fds = [
            exit,
            input(self.child.stdout.as_ref().map_or(-1, AsRawFd::as_raw_fd)),
        ];
        while polling::wait(&mut fds, deadline).map_err(|_| 5i64)? {
            if fds[0].revents != 0 {
                return self.observe_exit(fds[0]);
            }
            if fds[1].revents != 0 {
                let mut discard = |_: usize, _: &[u8]| Ok(());
                if capture_chunk::<16384>(fds[1].fd, 0, &mut discard).unwrap_or(0) == 0 {
                    fds[1].fd = -1;
                }
            }
        }
        Ok(())
    }

}

impl LiveProcess {
    fn reap(&mut self) -> Result<i64, i64> {
        let tree = self.tree.take().ok_or(5i64)?;
        #[cfg(unix)]
        let observed = self.observed;
        #[cfg(windows)]
        let observed = false;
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

    // Windows has no TERM, so the grace period does not apply.
    pub(super) fn end(mut self, _ms: i64) -> Result<i64, i64> {
        #[cfg(unix)]
        let outcome = self.terminate(_ms);
        #[cfg(windows)]
        let outcome = Ok(());
        let code = self.reap()?;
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
