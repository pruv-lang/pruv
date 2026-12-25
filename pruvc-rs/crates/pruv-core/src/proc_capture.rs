// Generated process runtime with platform-specific blocking waits.
#[allow(dead_code, unused_imports)]
mod pruv_exec_capture {
    #[cfg(unix)]
    use super::pruv_proc_sigpipe;
    use super::{pruv_ProcessArgs, pruv_proc_command, pruv_proc_status, pruv_tree};
    use ::std::{
        io,
        process::Stdio,
        result::Result::{self, Err, Ok},
        time::{Duration, Instant},
    };

    //@capture
    fn command(
        program: &str,
        args: &[&[u8]],
        _raw_args: bool,
        cwd: &str,
        names: &pruv_ProcessArgs,
        values: &pruv_ProcessArgs,
        inherit_env: bool,
    ) -> Result<::std::process::Command, i64> {
        let mut cmd = pruv_proc_command(
            program,
            ::std::iter::empty(),
            cwd,
            &names.args,
            &values.args,
        )?;
        if !inherit_env {
            cmd.env_clear()
                .envs(names.args.iter().zip(values.args.iter()));
        }
        for &arg in args {
            if arg.contains(&0) {
                return Err(1);
            }
            #[cfg(unix)]
            cmd.arg(<::std::ffi::OsStr as ::std::os::unix::ffi::OsStrExt>::from_bytes(arg));
            #[cfg(windows)]
            {
                use ::std::os::windows::process::CommandExt;
                let text = ::std::str::from_utf8(arg).map_err(|_| 1i64)?;
                if _raw_args {
                    cmd.raw_arg(text);
                } else {
                    cmd.arg(text);
                }
            }
        }
        Ok(cmd)
    }

    #[cfg(unix)]
    mod polling {
        use super::*;
        #[repr(C)]
        #[derive(Clone, Copy)]
        pub(super) struct Fd {
            pub(super) fd: i32,
            pub(super) events: i16,
            pub(super) revents: i16,
        }
        #[cfg(target_os = "macos")]
        type Count = u32;
        #[cfg(not(target_os = "macos"))]
        type Count = ::std::os::raw::c_ulong;
        unsafe extern "C" {
            fn poll(fds: *mut Fd, n: Count, ms: i32) -> i32;
            pub(super) fn fcntl(fd: i32, op: i32, ...) -> i32;
        }
        pub(super) fn ready(fd: &mut Fd) -> Result<bool, i64> {
            loop {
                let n = unsafe { poll(fd, 1, 0) };
                if n == 0 {
                    return Ok(false);
                }
                if n > 0 && fd.revents & 1 != 0 {
                    return Ok(true);
                }
                if n > 0 || io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                    return Err(5);
                }
            }
        }
        pub(super) fn wait(
            fds: &mut [Fd],
            deadline: impl Into<Option<Instant>>,
        ) -> Result<bool, i64> {
            let deadline = deadline.into();
            loop {
                let ms = if let Some(deadline) = deadline {
                    let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                        return Ok(false);
                    };
                    left.as_nanos().div_ceil(1_000_000).min(i32::MAX as u128) as i32
                } else {
                    -1
                };
                let n = unsafe { poll(fds.as_mut_ptr(), fds.len() as Count, ms) };
                if n > 0 {
                    return Ok(true);
                }
                if n < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                    return Err(3);
                }
            }
        }
    }

    #[cfg(windows)]
    mod overlapped {
        use ::std::{
            cell::UnsafeCell,
            io,
            os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
            ptr::{null, null_mut},
        };
        //@pipe
    }

    fn kill_group(
        child: &mut ::std::process::Child,
        tree: &pruv_tree::Tree,
        observed: bool,
    ) -> bool {
        // Keep the leader's PID reserved until the last group signal.
        let killed = tree.kill(child).is_ok();
        if !observed {
            // The leader may have moved to another group.
            let _ = child.kill();
        }
        killed
    }

    #[cfg(unix)]
    #[derive(Default)]
    struct ExitWatch {
        fd: Option<::std::os::fd::OwnedFd>,
        #[cfg(not(target_os = "macos"))]
        waiter: Option<::std::thread::JoinHandle<()>>,
    }

    #[cfg(unix)]
    impl ExitWatch {
        // Observe without reaping, keeping the group id reserved until cleanup.
        fn start(&mut self, pid: u32) -> Result<bool, i64> {
            if self.fd.is_some() {
                return Ok(false);
            }
            #[cfg(target_os = "macos")]
            {
                use ::std::os::fd::AsRawFd;
                let queue = exit_queue()?;
                let event = exit_event(pid);
                if unsafe {
                    kevent64(
                        queue.as_raw_fd(),
                        &event,
                        1,
                        ::std::ptr::null_mut(),
                        0,
                        0,
                        ::std::ptr::null(),
                    )
                } < 0
                {
                    if already_exited(&io::Error::last_os_error()) {
                        return Ok(true);
                    }
                    return Err(5);
                }
                self.fd = Some(queue);
            }
            #[cfg(not(target_os = "macos"))]
            {
                self.fd = pidfd(pid);
                if self.fd.is_none() {
                    let (rx, tx) = ::std::os::unix::net::UnixStream::pair().map_err(|_| 5i64)?;
                    self.waiter = Some(
                        ::std::thread::Builder::new()
                            .spawn(move || notify_exit(pid, tx))
                            .map_err(|_| 5i64)?,
                    );
                    self.fd = Some(rx.into());
                }
            }
            Ok(false)
        }

        fn join(&mut self) {
            #[cfg(not(target_os = "macos"))]
            if let Some(waiter) = self.waiter.take() {
                let _ = waiter.join();
            }
        }
    }

    //@exec
    //@live
}
