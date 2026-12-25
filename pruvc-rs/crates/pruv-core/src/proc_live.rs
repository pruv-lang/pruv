// The Unix leader remains waitable until the last signal to its process group.
#[cfg(unix)]
use self::polling::Fd;
#[cfg(unix)]
use ::std::os::fd::AsRawFd;
#[cfg(windows)]
use ::std::os::windows::io::{AsHandle, AsRawHandle, OwnedHandle, RawHandle};

pub struct LiveProcess {
    child: ::std::process::Child,
    tree: Option<pruv_tree::Tree>,
    // The pipe and the event of its reads. No read is pending between calls.
    #[cfg(windows)]
    stdout: Option<(OwnedHandle, OwnedHandle)>,
    #[cfg(unix)]
    exit: ExitWatch,
    #[cfg(unix)]
    observed: bool,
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
    let Ok(mut cmd) = command(program, args, raw, cwd, names, values, inherit) else {
        *err = 1;
        return None;
    };
    cmd.stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped());
    #[cfg(unix)]
    pruv_proc_sigpipe();
    #[cfg(windows)]
    let event = overlapped::pipe_event()?;
    #[cfg_attr(unix, allow(unused_mut))]
    let (mut child, tree) = pruv_tree::spawn(&mut cmd).ok()?;
    *err = 0;
    Some(LiveProcess {
        #[cfg(windows)]
        stdout: child.stdout.take().map(|pipe| (pipe.into(), event)),
        child,
        tree: Some(tree),
        #[cfg(unix)]
        exit: ExitWatch::default(),
        #[cfg(unix)]
        observed: false,
    })
}

#[cfg(windows)]
impl LiveProcess {
    pub(super) fn read(&mut self, buf: &mut [u8], wake: RawHandle) -> i64 {
        use overlapped::{Overlapped, Pipe};
        while let Some((handle, event)) = &self.stdout {
            let op = ::std::cell::UnsafeCell::new(Overlapped::default());
            // Dropping the guard cancels a pending read before op and buf are released.
            let mut pipe = Pipe {
                handle: handle.as_handle(),
                event: event.as_handle(),
                op: &op,
                active: false,
                write: false,
            };
            let mut woken = false;
            let size = buf.len().min(u32::MAX as usize);
            let done = match unsafe { pipe.post(buf.as_mut_ptr(), size) } {
                Err(_) => return -2,
                Ok(false) => Ok(None),
                Ok(true) => match pipe.complete() {
                    Err(_) if pipe.active => {
                        match wait_handles(&[wake, event.as_raw_handle()], None, 3) {
                            Ok(1) => pipe.complete(),
                            Ok(_) => {
                                woken = true;
                                pipe.cancel()
                            }
                            Err(_) => pipe.cancel(),
                        }
                    }
                    done => done,
                },
            };
            drop(pipe);
            match done {
                // Bytes that arrived before the cancellation are already out of the pipe.
                Ok(Some(n)) if n != 0 => return n as i64,
                Ok(None) => self.stdout = None,
                Err(_) if !woken => return -2,
                _ => {}
            }
            if woken {
                return -1;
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
        }
        if self.observed {
            return Ok(None);
        }
        Ok(Some(input(self.exit.fd.as_ref().ok_or(5i64)?.as_raw_fd())))
    }

    // The fallback thread may not have run yet when the leader is already
    // a zombie. Check synchronously before TERM, still leaving it waitable.
    #[cfg(target_os = "linux")]
    fn fallback_exited(&self) -> Result<bool, i64> {
        unsafe extern "C" {
            fn waitid(kind: i32, id: u32, info: *mut u64, flags: i32) -> i32;
        }
        // Linux siginfo_t starts with si_signo. WNOHANG leaves it zero
        // when no exit is available. Match notify_exit's aligned storage.
        let mut info = [0u64; 32];
        loop {
            if unsafe { waitid(1, self.child.id(), info.as_mut_ptr(), 4 | 1 | 0x01000000) } == 0 {
                return Ok(info[0] != 0);
            }
            if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                return Err(5);
            }
        }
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
        while let Some(pipe) = &mut self.child.stdout {
            let mut fds = [input(pipe.as_raw_fd()), input(wake)];
            if polling::wait(&mut fds, None).is_err() {
                return -2;
            }
            if fds[1].revents != 0 {
                return -1;
            }
            match pipe.read(buf) {
                Ok(0) => self.child.stdout = None,
                Ok(n) => return n as i64,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return -2,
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
