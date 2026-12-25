// Generated process runtime with platform-specific blocking waits.
#[allow(dead_code, unused_imports)]
mod pruv_exec_capture {
    #[cfg(unix)]
    use super::pruv_proc_sigpipe;
    use super::pruv_clock::Instant;
    use super::{pruv_ProcessArgs, pruv_proc_command, pruv_proc_status, pruv_tree, PruvProcStart};
    use ::std::{
        io,
        result::Result::{self, Err, Ok},
        time::Duration,
    };

    //@capture

    // Grow geometrically, but never double a nearly full buffer past its limit.
    fn reserve_bounded(dst: &mut Vec<u8>, needed: usize, left: usize) {
        if dst.capacity() - dst.len() < needed {
            let growth = dst.len().max(needed).min(left);
            dst.reserve_exact(growth);
        }
    }

    struct Ring {
        start: usize,
        cap: usize,
        next: usize,
    }
    impl Ring {
        fn new(start: usize, cap: i64) -> Self {
            Self {
                start,
                cap: cap as usize,
                next: 0,
            }
        }
        fn append(&mut self, dst: &mut Vec<u8>, bytes: &[u8], tail: bool) {
            if self.cap == 0 {
                return;
            }
            let left = self.cap - (dst.len() - self.start);
            let n = bytes.len().min(left);
            reserve_bounded(dst, n, left);
            dst.extend_from_slice(&bytes[..n]);
            if !tail || n == bytes.len() {
                return;
            }
            let ring = &mut dst[self.start..];
            let rest = &bytes[n..];
            if rest.len() >= self.cap {
                ring.copy_from_slice(&rest[rest.len() - self.cap..]);
                self.next = 0;
            } else {
                let k = rest.len().min(self.cap - self.next);
                ring[self.next..self.next + k].copy_from_slice(&rest[..k]);
                ring[..rest.len() - k].copy_from_slice(&rest[k..]);
                self.next = (self.next + rest.len()) % self.cap;
            }
        }
        fn finish(&self, dst: &mut [u8]) {
            if self.next != 0 {
                dst[self.start..].rotate_left(self.next);
            }
        }
    }

    fn command(
        program: &str,
        args: &[&[u8]],
        raw_args: bool,
        cwd: &str,
        names: &pruv_ProcessArgs,
        values: &pruv_ProcessArgs,
        inherit_env: bool,
    ) -> Result<(::std::process::Command, PruvProcStart), i64> {
        let mut cmd = pruv_proc_command(
            program,
            ::std::iter::empty(),
            cwd,
            &names.args,
            &values.args,
        )?;
        for &arg in args {
            if arg.contains(&0) {
                return Err(1);
            }
            #[cfg(unix)]
            cmd.arg(<::std::ffi::OsStr as ::std::os::unix::ffi::OsStrExt>::from_bytes(arg));
            #[cfg(windows)]
            cmd.arg(::std::str::from_utf8(arg).map_err(|_| 1i64)?);
        }
        // The caller names the streams it wants as pipes.
        let how = PruvProcStart { clear_env: !inherit_env, raw_args, ..PruvProcStart::NULL };
        Ok((cmd, how))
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
        // What is ready now, without waiting.
        pub(super) fn peek(fds: &mut [Fd]) -> Result<bool, i64> {
            loop {
                let n = unsafe { poll(fds.as_mut_ptr(), fds.len() as Count, 0) };
                if n >= 0 {
                    return Ok(n > 0);
                }
                if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                    return Err(3);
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

    // A read completes through an APC, as std reads a child's pipe. Completion through
    // an event costs a child that writes many small pieces about 40% more time. The
    // live read and the bounded capture both read this way.
    #[cfg(windows)]
    mod apc {
        use super::overlapped::pipe_closed;
        use ::std::{
            cell::UnsafeCell,
            io,
            os::windows::io::{AsRawHandle, OwnedHandle, RawHandle},
            ptr::null_mut,
        };

        const WAIT_IO_COMPLETION: u32 = 0xc0;
        const WAIT_TIMEOUT: u32 = 0x102;
        // A read this short means the writer is sending small pieces.
        const SHORT_READ: usize = 4096;

        #[repr(C)]
        #[derive(Default)]
        pub(super) struct Op {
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
            fn ReadFileEx(h: RawHandle, buf: *mut u8, n: u32, op: *mut Op, done: Completion)
            -> i32;
            fn WaitForMultipleObjectsEx(
                n: u32,
                h: *const RawHandle,
                all: i32,
                ms: u32,
                alert: i32,
            ) -> u32;
            fn SleepEx(ms: u32, alert: i32) -> u32;
            fn CancelIoEx(h: RawHandle, op: *mut Op) -> i32;
            fn PeekNamedPipe(
                h: RawHandle,
                buf: *mut u8,
                n: u32,
                read: *mut u32,
                avail: *mut u32,
                left: *mut u32,
            ) -> i32;
        }

        unsafe extern "system" fn completed(code: u32, n: u32, op: *mut Op) {
            unsafe { (*op).done = Some((code, n)) };
        }

        // Starts a read whose completion runs in an alertable wait of this thread.
        // The kernel writes through `op` and `buf` until `done` is set.
        unsafe fn start(h: RawHandle, buf: *mut u8, len: usize, op: *mut Op) -> Result<(), u32> {
            let len = len.min(u32::MAX as usize) as u32;
            unsafe { op.write(Op::default()) };
            if unsafe { ReadFileEx(h, buf, len, op, completed) } == 0 {
                let code = io::Error::last_os_error().raw_os_error().unwrap_or(-1);
                return Err(code as u32);
            }
            Ok(())
        }

        /// Sleeps until one of `handles` signals, a completion has run or `ms` pass.
        /// Returns the index of the handle, `None` without one.
        pub(super) fn wait(handles: &[RawHandle], ms: u32) -> Result<Option<usize>, i64> {
            let n = handles.len() as u32;
            match unsafe { WaitForMultipleObjectsEx(n, handles.as_ptr(), 0, ms, 1) } {
                index if index < n => Ok(Some(index as usize)),
                WAIT_IO_COMPLETION | WAIT_TIMEOUT => Ok(None),
                _ => Err(5),
            }
        }

        /// Runs the completions that are queued, without waiting.
        pub(super) fn deliver() {
            unsafe { SleepEx(0, 1) };
        }

        // One end of a capture pipe with at most one read in flight.
        pub(super) struct Pipe<'a> {
            handle: OwnedHandle,
            op: &'a UnsafeCell<Op>,
            pub(super) active: bool,
            last: usize,
        }

        impl<'a> Pipe<'a> {
            pub(super) fn new(handle: OwnedHandle, op: &'a UnsafeCell<Op>) -> Self {
                Self {
                    handle,
                    op,
                    active: false,
                    last: 0,
                }
            }

            /// False when every writer has closed the pipe. `buf` stays untouched
            /// and unmoved until `take` returns or the pipe is dropped.
            pub(super) unsafe fn post(&mut self, buf: *mut u8, len: usize) -> Result<bool, i64> {
                debug_assert!(!self.active && len != 0);
                let h = self.handle.as_raw_handle();
                // Each completed read costs both sides a wake. After a short one,
                // one look at the pipe lets the writer's next pieces join this read.
                if self.last < SHORT_READ {
                    unsafe {
                        PeekNamedPipe(h, null_mut(), 0, null_mut(), null_mut(), null_mut())
                    };
                }
                match unsafe { start(h, buf, len, self.op.get()) } {
                    Ok(()) => {
                        self.active = true;
                        Ok(true)
                    }
                    Err(code) if pipe_closed(Some(code as i32)) => Ok(false),
                    Err(_) => Err(3),
                }
            }

            pub(super) fn done(&self) -> bool {
                self.active && unsafe { (*self.op.get()).done.is_some() }
            }

            /// The bytes of the read `done` reports, `None` at the end of the pipe.
            pub(super) fn take(&mut self) -> Result<Option<usize>, i64> {
                let Some((code, n)) = (unsafe { (*self.op.get()).done }) else {
                    return Err(3);
                };
                self.active = false;
                self.last = n as usize;
                match code {
                    0 => Ok(Some(n as usize)),
                    code if pipe_closed(Some(code as i32)) => Ok(None),
                    _ => Err(3),
                }
            }
        }

        impl Drop for Pipe<'_> {
            fn drop(&mut self) {
                if self.active {
                    unsafe {
                        CancelIoEx(self.handle.as_raw_handle(), self.op.get());
                        while (*self.op.get()).done.is_none() {
                            SleepEx(u32::MAX, 1);
                        }
                    }
                }
            }
        }

        /// One read of `h`, cancelled when a handle of `stop` signals first. Returns the
        /// error code, the bytes read and the index of that handle.
        pub(super) fn read(
            h: RawHandle,
            buf: &mut [u8],
            stop: &[RawHandle],
        ) -> (u32, u32, Option<usize>) {
            let mut op = Op::default();
            // Every path below that started a read waits for `done` before `op` and
            // `buf` are released.
            let at: *mut Op = &mut op;
            if let Err(code) = unsafe { start(h, buf.as_mut_ptr(), buf.len(), at) } {
                return (code, 0, None);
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
                // One line: tests/napi/lanes.py finds this wait by its text.
                #[rustfmt::skip]
                let signalled = unsafe { WaitForMultipleObjectsEx(count, stop.as_ptr(), 0, u32::MAX, 1) };
                if signalled != WAIT_IO_COMPLETION {
                    // A failed wait gives an index outside `stop`.
                    stopped = Some(signalled as usize);
                    unsafe { CancelIoEx(h, at) };
                }
            }
        }
    }

    fn kill_group(
        child: &mut pruv_tree::Child,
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
