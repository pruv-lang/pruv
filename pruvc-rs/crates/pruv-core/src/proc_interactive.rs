// Shared by the Rust backend and the LLVM host shim. Unlike the eager
// collectors, an interactive handle owns its read descriptors until consumed.
#[allow(dead_code)]
mod pruv_interactive {
    use super::{pruv_proc_status, pruv_tree};
    use std::{
        fs::File,
        io::{self, ErrorKind, Read, Write},
        process::{Child, Command, Stdio},
    };

    pub(super) struct Session {
        child: Leader,
        input: Option<platform::Input>,
        out: Option<File>,
        err: Option<File>,
        terminal: bool,
        status: Option<i64>,
        #[cfg(windows)]
        terminating: bool,
    }

    enum Leader {
        Child(Child, pruv_tree::Tree),
        #[cfg(windows)]
        Console(platform::Console),
    }
    impl Session {
        pub(super) fn spawn(cmd: &mut Command, size: Option<(u16, u16)>) -> io::Result<Self> {
            if let Some(size) = size {
                return platform::pty(cmd, size);
            }
            cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
            let (mut c, tree) = pruv_tree::spawn(cmd)?;
            let input = platform::file(c.stdin.take().unwrap());
            let out = platform::file(c.stdout.take().unwrap());
            let err = platform::file(c.stderr.take().unwrap());
            Self::new(Leader::Child(c, tree), input, out, Some(err))
        }

        fn new(child: Leader, input: File, out: File, err: Option<File>) -> io::Result<Self> {
            let mut s = Self {
                child,
                input: None,
                out: Some(out),
                terminal: err.is_none(),
                err,
                status: None,
                #[cfg(windows)]
                terminating: false,
            };
            for f in s.out.iter().chain(&s.err) {
                platform::prepare(f)?;
            }
            s.input = Some(platform::input(input)?);
            Ok(s)
        }

        pub(super) fn pid(&self) -> u32 {
            match &self.child {
                Leader::Child(c, _) => c.id(),
                #[cfg(windows)]
                Leader::Console(c) => c.pid,
            }
        }
        pub(super) fn poll(&mut self) -> io::Result<bool> {
            if self.status.is_none() {
                self.status = match &mut self.child {
                    Leader::Child(c, _) => c.try_wait()?.map(pruv_proc_status),
                    #[cfg(windows)]
                    Leader::Console(c) => c.poll()?,
                };
            }
            Ok(self.status.is_some())
        }
        pub(super) fn resize(&self, cols: u16, rows: u16) -> bool {
            self.terminal && self.status.is_none() && platform::resize(self, cols, rows)
        }
        pub(super) fn close_stdin(&mut self) {
            #[cfg(windows)]
            if let Some(platform::Input::Queued { tx, .. }) = &mut self.input {
                // Closing the sender lets the writer flush its bounded queue.
                // Keep the completion channel even after closeStdin returns.
                *tx = None;
                return;
            }
            self.input = None;
        }

        pub(super) fn write_status(&mut self) -> io::Result<()> {
            #[cfg(windows)]
            if let Some(input) = &mut self.input {
                return input.status(false);
            }
            Ok(())
        }

        pub(super) fn write(&mut self, data: &[u8], block: bool) -> io::Result<usize> {
            let input = self.input.as_mut().ok_or(ErrorKind::BrokenPipe)?;
            platform::write(input, data, block)
        }
        pub(super) fn read(&mut self, stream: i64, buf: &mut [u8], block: bool) -> io::Result<usize> {
            loop {
                #[cfg(windows)]
                if self.terminal {
                    self.poll()?;
                }
                let pipe = if stream == 1 { &mut self.out } else { &mut self.err };
                let Some(f) = pipe else { return Ok(0) };
                match platform::read(f, buf, self.terminal) {
                    Ok(0) => {
                        *pipe = None;
                        return Ok(0);
                    }
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    Err(e) if block && e.kind() == ErrorKind::WouldBlock => {
                        platform::ready(Some(f), None, -1)?;
                    }
                    r => return r,
                }
            }
        }

        // One chunk per ready stream per round prevents starvation. A wait
        // discards chunks and stops at leader exit, even with inherited pipes.
        pub(super) fn drain(&mut self, discard: bool) -> io::Result<(Vec<u8>, Vec<u8>)> {
            let mut result = (Vec::new(), Vec::new());
            let mut buf = [0u8; 16384];
            while self.out.is_some() || self.err.is_some() {
                if discard && self.poll()? {
                    break;
                }
                let mut progress = false;
                for (stream, dst) in [(1, &mut result.0), (2, &mut result.1)] {
                    match self.read(stream, &mut buf, false) {
                        Ok(0) => {}
                        Ok(n) => {
                            if !discard {
                                dst.extend_from_slice(&buf[..n]);
                            }
                            progress = true;
                        }
                        Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                        Err(e) => return Err(e),
                    }
                }
                if !progress && (self.out.is_some() || self.err.is_some()) {
                    platform::ready(self.out.as_ref(), self.err.as_ref(), if discard { 20 } else { -1 })?;
                }
            }
            Ok(result)
        }

        pub(super) fn finish(&mut self, kill: bool) -> Result<i64, i64> {
            self.close_stdin();
            if !kill {
                self.drain(true).map_err(|_| 3i64)?;
            }
            #[cfg(windows)]
            if kill {
                self.terminating = true;
                let failed = match &mut self.child {
                    Leader::Child(c, tree) => tree.kill(c).is_err(),
                    Leader::Console(c) => c.kill().is_err(),
                };
                if failed {
                    // Do not wait on a live writer or repeat the request in Drop.
                    self.out = None;
                    self.err = None;
                    platform::terminate_leader(&self.child);
                    return Err(6);
                }
            }
            match &mut self.child {
                Leader::Child(c, _tree) => {
                    #[cfg(unix)]
                    let failed = if kill && self.status.is_none() {
                        let failed = _tree.kill(c).is_err();
                        let _ = c.kill();
                        failed
                    } else { false };
                    self.status = Some(pruv_proc_status(c.wait().map_err(|_| 5i64)?));
                    #[cfg(unix)]
                    if failed { return Err(6); }
                }
                #[cfg(windows)]
                Leader::Console(c) => {
                    self.status = Some(c.wait().map_err(|_| 5i64)?);
                }
            }
            #[cfg(windows)]
            if !kill {
                if let Some(input) = &mut self.input {
                    input.status(true).map_err(|_| 4i64)?;
                }
            }
            Ok(self.status.unwrap())
        }
    }
    impl Drop for Session {
        fn drop(&mut self) {
            self.out = None;
            self.err = None;
            #[cfg(windows)]
            if self.terminating { return; }
            if self.status.is_none() {
                let _ = self.finish(true);
            }
        }
    }

    #[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
    compile_error!("interactive Unix processes require Linux or macOS");

    #[cfg(all(target_os = "linux", not(any(target_arch = "x86_64", target_arch = "aarch64"))))]
    compile_error!("interactive Linux processes require x86_64 or aarch64 ioctl constants");

    #[cfg(any(target_os = "macos", all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64"))))]
    mod platform {
        use super::*;
        use std::os::{
            fd::{AsRawFd, OwnedFd},
            unix::{ffi::OsStrExt, fs::OpenOptionsExt, process::CommandExt},
        };
        #[repr(C)]
        struct Size {
            rows: u16,
            cols: u16,
            x: u16,
            y: u16,
        }
        #[repr(C)]
        struct Poll {
            fd: i32,
            events: i16,
            revents: i16,
        }
        #[cfg(target_os = "macos")]
        type Count = u32;
        #[cfg(target_os = "linux")]
        type Count = std::os::raw::c_ulong;
        #[cfg(target_os = "macos")]
        const FLAGS: (i32, usize, usize) = (4, 0x20007461, 0x80087467);
        #[cfg(target_os = "linux")]
        const FLAGS: (i32, usize, usize) = (0x800, 0x540e, 0x5414);
        #[cfg(target_os = "macos")]
        const O_NOCTTY: i32 = 0x20000;
        #[cfg(target_os = "linux")]
        const O_NOCTTY: i32 = 0x100;

        unsafe extern "C" {
            fn grantpt(fd: i32) -> i32;
            fn unlockpt(fd: i32) -> i32;
            fn ptsname_r(fd: i32, name: *mut std::ffi::c_char, len: usize) -> i32;
            fn setsid() -> i32;
            fn ioctl(fd: i32, op: usize, ...) -> i32;
            fn fcntl(fd: i32, op: i32, ...) -> i32;
            fn poll(fds: *mut Poll, n: Count, timeout: i32) -> i32;
        }
        pub(super) type Input = File;
        pub(super) fn file(f: impl Into<OwnedFd>) -> File {
            File::from(f.into())
        }
        fn check(rc: i32) -> io::Result<i32> {
            if rc < 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(rc)
            }
        }
        pub(super) fn prepare(f: &File) -> io::Result<()> {
            let fd = f.as_raw_fd();
            unsafe {
                check(fcntl(fd, 4, check(fcntl(fd, 3))? | FLAGS.0))?;
            }
            Ok(())
        }
        pub(super) fn input(f: File) -> io::Result<Input> {
            prepare(&f)?;
            Ok(f)
        }
        fn wait(fds: &mut [Poll], timeout: i32) -> io::Result<()> {
            loop {
                match check(unsafe { poll(fds.as_mut_ptr(), fds.len() as Count, timeout) }) {
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    r => return r.map(|_| ()),
                }
            }
        }
        pub(super) fn ready(a: Option<&File>, b: Option<&File>, timeout: i32) -> io::Result<()> {
            let fd = |f: Option<&File>| Poll {
                fd: f.map_or(-1, AsRawFd::as_raw_fd),
                events: 1,
                revents: 0,
            };
            wait(&mut [fd(a), fd(b)], timeout)
        }
        pub(super) fn read(f: &mut File, bytes: &mut [u8], tty: bool) -> io::Result<usize> {
            match f.read(bytes) {
                Err(e) if tty && e.raw_os_error() == Some(5) => Ok(0), // Linux PTY hangup
                r => r,
            }
        }
        pub(super) fn write(f: &mut File, bytes: &[u8], block: bool) -> io::Result<usize> {
            loop {
                match f.write(bytes) {
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    Err(e) if block && e.kind() == ErrorKind::WouldBlock => wait(
                        &mut [Poll {
                            fd: f.as_raw_fd(),
                            events: 4,
                            revents: 0,
                        }],
                        -1,
                    )?,
                    r => return r,
                }
            }
        }
        pub(super) fn resize(s: &Session, cols: u16, rows: u16) -> bool {
            let size = Size { rows, cols, x: 0, y: 0 };
            s.out
                .as_ref()
                .is_some_and(|f| unsafe { ioctl(f.as_raw_fd(), FLAGS.2, &size) == 0 })
        }
        pub(super) fn pty(cmd: &mut Command, (cols, rows): (u16, u16)) -> io::Result<Session> {
            let size = Size { rows, cols, x: 0, y: 0 };
            // OpenOptions sets O_CLOEXEC at open time on both platforms. No
            // unrelated concurrent spawn can inherit the slave and delay EOF.
            let mut options = File::options();
            options.read(true).write(true).custom_flags(O_NOCTTY);
            let master = options.open("/dev/ptmx")?;
            let fd = master.as_raw_fd();
            let mut name = [0u8; 128];
            unsafe {
                check(grantpt(fd))?;
                check(unlockpt(fd))?;
                let rc = check(ptsname_r(fd, name.as_mut_ptr().cast(), name.len()))?;
                if rc != 0 { return Err(io::Error::from_raw_os_error(rc)); }
            }
            let path = std::ffi::CStr::from_bytes_until_nul(&name).map_err(|_| ErrorKind::InvalidData)?;
            let slave = options.open(std::ffi::OsStr::from_bytes(path.to_bytes()))?;
            check(unsafe { ioctl(slave.as_raw_fd(), FLAGS.2, &size) })?;
            let input = master.try_clone()?;
            cmd.stdin(slave.try_clone()?).stdout(slave.try_clone()?).stderr(slave);
            // Command installs the slave on fd 0 before this post-fork hook.
            unsafe {
                cmd.pre_exec(|| {
                    check(setsid())?;
                    check(ioctl(0, FLAGS.1, 0i32))?;
                    Ok(())
                });
            }
            let child = cmd.spawn()?;
            let group = pruv_tree::Tree(child.id() as i32);
            Session::new(Leader::Child(child, group), input, master, None)
        }
    }

    #[cfg(windows)]
    mod platform {
        use super::*;
        use std::{
            ffi::{c_void, OsStr, OsString},
            mem::size_of,
            os::windows::{
                ffi::{OsStrExt, OsStringExt},
                io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
            },
            ptr::{null, null_mut},
            sync::mpsc::{sync_channel, SyncSender, TrySendError},
        };

        #[repr(C)]
        struct Startup {
            cb: u32,
            reserved: *mut u16,
            desktop: *mut u16,
            title: *mut u16,
            geometry: [u32; 7],
            flags: u32,
            show: u16,
            extra: u16,
            bytes: *mut u8,
            stdio: [RawHandle; 3],
            attributes: *mut c_void,
        }
        #[repr(C)]
        struct Info {
            process: RawHandle,
            thread: RawHandle,
            pid: u32,
            tid: u32,
        }
        #[repr(C)]
        struct Coord {
            x: i16,
            y: i16,
        }

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetSystemDirectoryW(path: *mut u16, size: u32) -> u32;
            fn GetWindowsDirectoryW(path: *mut u16, size: u32) -> u32;
            fn CreatePipe(read: *mut RawHandle, write: *mut RawHandle, attrs: *mut c_void, size: u32) -> i32;
            fn PeekNamedPipe(
                h: RawHandle,
                buf: *mut u8,
                n: u32,
                read: *mut u32,
                avail: *mut u32,
                left: *mut u32,
            ) -> i32;
            fn CreatePseudoConsole(
                size: Coord,
                input: RawHandle,
                output: RawHandle,
                flags: u32,
                handle: *mut RawHandle,
            ) -> i32;
            fn ResizePseudoConsole(h: RawHandle, size: Coord) -> i32;
            fn ClosePseudoConsole(h: RawHandle);
            fn InitializeProcThreadAttributeList(
                list: *mut c_void,
                count: u32,
                flags: u32,
                bytes: *mut usize,
            ) -> i32;
            fn UpdateProcThreadAttribute(
                list: *mut c_void,
                flags: u32,
                key: usize,
                value: *mut c_void,
                bytes: usize,
                prev: *mut c_void,
                size: *mut usize,
            ) -> i32;
            fn DeleteProcThreadAttributeList(list: *mut c_void);
            fn CreateProcessW(
                app: *const u16,
                line: *mut u16,
                pa: *mut c_void,
                ta: *mut c_void,
                inherit: i32,
                flags: u32,
                env: *const u16,
                cwd: *const u16,
                startup: *mut Startup,
                info: *mut Info,
            ) -> i32;
            fn AssignProcessToJobObject(job: RawHandle, process: RawHandle) -> i32;
            fn ResumeThread(thread: RawHandle) -> u32;
            fn WaitForSingleObject(h: RawHandle, ms: u32) -> u32;
            fn GetExitCodeProcess(h: RawHandle, code: *mut u32) -> i32;
            fn TerminateProcess(h: RawHandle, code: u32) -> i32;
        }
        fn check(ok: i32) -> io::Result<()> {
            if ok == 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        }
        pub(super) fn file(f: impl Into<OwnedHandle>) -> File {
            File::from(f.into())
        }
        fn pipe() -> io::Result<(File, File)> {
            let (mut r, mut w) = (null_mut(), null_mut());
            unsafe {
                check(CreatePipe(&mut r, &mut w, null_mut(), 0))?;
                Ok((File::from_raw_handle(r), File::from_raw_handle(w)))
            }
        }
        pub(super) fn prepare(_: &File) -> io::Result<()> {
            Ok(())
        }
        pub(super) fn read(f: &mut File, buf: &mut [u8], _: bool) -> io::Result<usize> {
            let mut avail = 0;
            if let Err(e) = check(unsafe {
                PeekNamedPipe(f.as_raw_handle(), null_mut(), 0, null_mut(), &mut avail, null_mut())
            }) {
                return if matches!(e.raw_os_error(), Some(109 | 233)) {
                    Ok(0)
                } else {
                    Err(e)
                };
            }
            if avail == 0 {
                return Err(ErrorKind::WouldBlock.into());
            }
            let n = buf.len().min(avail as usize);
            f.read(&mut buf[..n])
        }
        pub(super) fn ready(_: Option<&File>, _: Option<&File>, _: i32) -> io::Result<()> {
            // Synchronous anonymous pipes cannot participate in a wait set.
            std::thread::sleep(std::time::Duration::from_millis(2));
            Ok(())
        }

        // Only the JS nonblocking path needs a writer. At most one 16 KiB
        // chunk is in flight and one queued. Never retain a JS buffer.
        pub(super) enum Input {
            Direct(File),
            Closed,
            Queued {
                tx: Option<SyncSender<Vec<u8>>>,
                done: std::sync::mpsc::Receiver<io::Result<()>>,
                error: Option<ErrorKind>,
            },
        }
        impl Input {
            pub(super) fn status(&mut self, wait: bool) -> io::Result<()> {
                let Self::Queued { done, error, .. } = self else { return Ok(()) };
                if let Some(kind) = *error { return Err(kind.into()); }
                // Only a consuming wait may block, after leader exit. An
                // inherited stdin must not hold up the caller indefinitely.
                let result = if wait {
                    done.recv_timeout(std::time::Duration::from_secs(1))
                        .unwrap_or_else(|_| Err(ErrorKind::BrokenPipe.into()))
                } else {
                    match done.try_recv() {
                        Ok(result) => result,
                        Err(std::sync::mpsc::TryRecvError::Empty) => return Ok(()),
                        Err(_) => Err(ErrorKind::BrokenPipe.into()),
                    }
                };
                match result {
                    Ok(()) => { *self = Self::Closed; Ok(()) }
                    Err(e) => { *error = Some(e.kind()); Err(e) }
                }
            }
        }
        pub(super) fn input(f: File) -> io::Result<Input> {
            Ok(Input::Direct(f))
        }
        pub(super) fn write(input: &mut Input, bytes: &[u8], block: bool) -> io::Result<usize> {
            if let Input::Direct(f) = input {
                if block {
                    return f.write(bytes);
                }
                let mut pipe = f.try_clone()?;
                let (tx, rx) = sync_channel::<Vec<u8>>(1);
                let (complete, done) = sync_channel(1);
                std::thread::Builder::new().spawn(move || {
                    let result = rx.into_iter().try_for_each(|b| pipe.write_all(&b));
                    let _ = complete.send(result);
                })?;
                *input = Input::Queued { tx: Some(tx), done, error: None };
            }
            input.status(false)?;
            let Input::Queued { tx: Some(tx), .. } = input else { return Err(ErrorKind::BrokenPipe.into()) };
            let n = bytes.len().min(16384);
            match tx.try_send(bytes[..n].to_vec()) {
                Ok(()) => Ok(n),
                Err(TrySendError::Full(_)) => Err(ErrorKind::WouldBlock.into()),
                Err(TrySendError::Disconnected(_)) => Err(ErrorKind::BrokenPipe.into()),
            }
        }

        struct Pseudo {
            handle: usize,
            // Losing the last writer tells conhost to close the session.
            // Keep it alive even after close_stdin and the queued writer finish.
            _input: File,
        }
        impl Drop for Pseudo {
            fn drop(&mut self) {
                unsafe {
                    ClosePseudoConsole(self.handle as RawHandle);
                }
            }
        }
        pub(super) struct Console {
            pub(super) pid: u32,
            process: OwnedHandle,
            job: pruv_tree::Tree,
            pseudo: Option<Pseudo>,
        }
        pub(super) fn terminate_leader(leader: &Leader) {
            let h = match leader {
                Leader::Child(child, _) => child.as_raw_handle(),
                Leader::Console(c) => c.process.as_raw_handle(),
            };
            unsafe {
                TerminateProcess(h, 1);
                WaitForSingleObject(h, 1000);
            }
        }
        impl Console {
            pub(super) fn kill(&self) -> io::Result<()> {
                self.job.terminate()
            }
            pub(super) fn poll(&mut self) -> io::Result<Option<i64>> {
                match unsafe { WaitForSingleObject(self.process.as_raw_handle(), 0) } {
                    0 => {
                        // On older Windows, closing a console can wait for
                        // the final output to be drained by the reader.
                        if self.pseudo.is_some() {
                            // Reserve the closer before transferring ownership.
                            // A failed spawn must not run ClosePseudoConsole here.
                            let (tx, rx) = sync_channel::<Pseudo>(1);
                            std::thread::Builder::new().spawn(move || drop(rx.recv()))?;
                            if let Err(e) = tx.send(self.pseudo.take().unwrap()) {
                                self.pseudo = Some(e.0);
                                return Err(ErrorKind::BrokenPipe.into());
                            }
                        }
                        self.wait().map(Some)
                    }
                    258 => Ok(None),
                    _ => Err(io::Error::last_os_error()),
                }
            }
            pub(super) fn wait(&self) -> io::Result<i64> {
                let h = self.process.as_raw_handle();
                if unsafe { WaitForSingleObject(h, u32::MAX) } != 0 {
                    return Err(io::Error::last_os_error());
                }
                let mut code = 0;
                check(unsafe { GetExitCodeProcess(h, &mut code) })?;
                Ok(code as i64)
            }
        }
        pub(super) fn resize(s: &Session, cols: u16, rows: u16) -> bool {
            let Leader::Console(c) = &s.child else { return false };
            c.pseudo.as_ref().is_some_and(|h| unsafe {
                ResizePseudoConsole(
                    h.handle as RawHandle,
                    Coord {
                        x: cols as i16,
                        y: rows as i16,
                    },
                ) >= 0
            })
        }
        fn wide(s: &OsStr) -> Vec<u16> {
            s.encode_wide().chain([0]).collect()
        }
        fn quote(line: &mut Vec<u16>, arg: &OsStr) {
            line.push(34);
            let mut slashes = 0;
            for ch in arg.encode_wide() {
                if ch == 92 {
                    slashes += 1;
                    continue;
                }
                line.extend(std::iter::repeat_n(
                    92,
                    if ch == 34 { slashes * 2 + 1 } else { slashes },
                ));
                slashes = 0;
                line.push(ch);
            }
            line.extend(std::iter::repeat_n(92, slashes * 2));
            line.push(34);
        }
        fn application(cmd: &Command) -> io::Result<Vec<u16>> {
            use std::{env, path::{Path, PathBuf}};

            fn directory(get: unsafe extern "system" fn(*mut u16, u32) -> u32) -> Option<PathBuf> {
                let mut buf = vec![0u16; 260];
                loop {
                    let n = unsafe { get(buf.as_mut_ptr(), buf.len() as u32) } as usize;
                    if n == 0 { return None; }
                    if n < buf.len() { return Some(OsString::from_wide(&buf[..n]).into()); }
                    buf.resize(n + 1, 0);
                }
            }

            let program = cmd.get_program();
            let path = Path::new(program);
            let file = path.file_name().ok_or(ErrorKind::InvalidInput)?;
            if program.as_encoded_bytes().ends_with(b"/") || program.as_encoded_bytes().ends_with(b"\\") {
                return Err(ErrorKind::InvalidInput.into());
            }
            let mut name = program.to_owned();
            let add_exe = !file.as_encoded_bytes().contains(&b'.');
            if add_exe { name.push(".exe"); }
            // Explicit paths bypass search. Preserve existing suffixes and allow an
            // extensionless file if the inferred .exe does not exist.
            if file != program {
                if add_exe && !Path::new(&name).is_file() { return Ok(wide(program)); }
                return Ok(wide(&name));
            }

            // Match std's Windows search_paths order: child PATH, application
            // directory, system directory, Windows directory, then parent PATH.
            // Never give CreateProcessW a null application name: that adds an
            // implicit current-directory search and limits the module token length.
            let candidate = |dir: PathBuf| {
                let path = dir.join(&name);
                path.is_file().then(|| wide(path.as_os_str()))
            };
            let search = |paths: &OsStr| env::split_paths(paths)
                .filter(|dir| !dir.as_os_str().is_empty()).find_map(candidate);
            cmd.get_envs().find(|(k, _)| k.eq_ignore_ascii_case("PATH"))
                .and_then(|(_, v)| v).and_then(search)
                .or_else(|| env::current_exe().ok()?.parent().and_then(|dir| candidate(dir.to_owned())))
                .or_else(|| directory(GetSystemDirectoryW).and_then(candidate))
                .or_else(|| directory(GetWindowsDirectoryW).and_then(candidate))
                .or_else(|| env::var_os("PATH").as_deref().and_then(search))
                .ok_or_else(|| ErrorKind::NotFound.into())
        }
        pub(super) fn pty(cmd: &mut Command, (cols, rows): (u16, u16)) -> io::Result<Session> {
            let app = application(cmd)?;
            let cwd = cmd.get_current_dir().map(|p| wide(p.as_os_str()));
            let mut line = Vec::new();
            quote(&mut line, cmd.get_program());
            for arg in cmd.get_args() {
                line.push(32);
                quote(&mut line, arg);
            }
            line.push(0);
            let mut env = Vec::new();
            for (name, v) in cmd.get_envs() {
                if let Some(value) = v {
                    env.extend(name.encode_wide());
                    env.push(61);
                    env.extend(value.encode_wide());
                    env.push(0);
                }
            }
            if env.is_empty() {
                env.push(0);
            }
            env.push(0);

            let (reader, input) = pipe()?;
            let keep_input = input.try_clone()?;
            let (output, writer) = pipe()?;
            let mut handle = null_mut();
            let hr = unsafe {
                CreatePseudoConsole(
                    Coord {
                        x: cols as i16,
                        y: rows as i16,
                    },
                    reader.as_raw_handle(),
                    writer.as_raw_handle(),
                    0,
                    &mut handle,
                )
            };
            if hr < 0 {
                return Err(io::Error::from_raw_os_error(hr));
            }
            let pseudo = Pseudo { handle: handle as usize, _input: keep_input };
            drop((reader, writer));
            let job = pruv_tree::job()?;
            let mut size = 0;
            unsafe {
                InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size);
            }
            if size == 0 {
                return Err(io::Error::last_os_error());
            }
            let mut attrs = vec![0usize; size.div_ceil(size_of::<usize>())];
            let list = attrs.as_mut_ptr().cast();
            let mut si: Startup = unsafe { std::mem::zeroed() };
            si.cb = size_of::<Startup>() as u32;
            si.flags = 0x100; // STARTF_USESTDHANDLES with all three handles null.
            si.attributes = list;
            let mut info: Info = unsafe { std::mem::zeroed() };
            unsafe {
                check(InitializeProcThreadAttributeList(list, 1, 0, &mut size))?;
                let result = check(UpdateProcThreadAttribute(
                    list,
                    0,
                    0x20016,
                    handle,
                    size_of::<RawHandle>(),
                    null_mut(),
                    null_mut(),
                ))
                .and_then(|_| {
                    // Extended startup info, Unicode environment and suspended launch.
                    check(CreateProcessW(
                        app.as_ptr(),
                        line.as_mut_ptr(),
                        null_mut(),
                        null_mut(),
                        0,
                        0x80404,
                        env.as_ptr(),
                        cwd.as_ref().map_or(null(), |v| v.as_ptr()),
                        &mut si,
                        &mut info,
                    ))
                });
                DeleteProcThreadAttributeList(list);
                result?;
            }
            let process = unsafe { OwnedHandle::from_raw_handle(info.process) };
            let thread = unsafe { OwnedHandle::from_raw_handle(info.thread) };
            if let Err(e) = check(unsafe { AssignProcessToJobObject(job.as_raw_handle(), info.process) })
                .and_then(|_| check((unsafe { ResumeThread(thread.as_raw_handle()) } != u32::MAX) as i32))
            {
                unsafe {
                    TerminateProcess(info.process, 1);
                    WaitForSingleObject(info.process, 1000);
                }
                return Err(e);
            }
            let child = Console {
                pid: info.pid,
                process,
                job: pruv_tree::register(info.pid, job),
                pseudo: Some(pseudo),
            };
            Session::new(Leader::Console(child), input, output, None)
        }
    }
}

#[allow(dead_code)]
fn pruv_proc_spawn_direct_env(
    program: &str,
    args: &pruv_ProcessArgs,
    cwd: &str,
    names: &pruv_ProcessArgs,
    values: &pruv_ProcessArgs,
) -> pruv_Process {
    pruv_proc_spawn_null(program, args, cwd, false, &names.args, &values.args)
}

#[allow(dead_code)]
fn pruv_proc_launch_unattached(program: &str, args: &pruv_ProcessArgs, cwd: &str) -> bool {
    use ::std::process::Stdio;
    let Ok(mut cmd) = pruv_proc_command(
        program,
        args.args.iter(),
        cwd,
        &pruv_ArgStorage::EMPTY,
        &pruv_ArgStorage::EMPTY,
    ) else {
        return false;
    };
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use ::std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0200).spawn().is_ok()
    }
    #[cfg(unix)]
    {
        use ::std::os::unix::process::CommandExt;
        unsafe extern "C" {
            fn setsid() -> i32;
        }
        unsafe {
            cmd.pre_exec(|| {
                if setsid() < 0 {
                    Err(::std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
        // Reserve the reaper first. A failed reservation must not leave a
        // successful launch that a caller might then retry.
        let (tx, rx) = ::std::sync::mpsc::sync_channel::<::std::process::Child>(1);
        if ::std::thread::Builder::new()
            .spawn(move || {
                if let Ok(mut c) = rx.recv() {
                    let _ = c.wait();
                }
            })
            .is_err()
        {
            return false;
        }
        let Ok(child) = cmd.spawn() else { return false };
        let _ = tx.send(child);
        true
    }
}

#[allow(dead_code)]
fn pruv_proc_spawn_stream(
    program: &str,
    args: &pruv_ProcessArgs,
    cwd: &str,
    names: &pruv_ProcessArgs,
    values: &pruv_ProcessArgs,
) -> pruv_Process {
    pruv_proc_session(program, args, cwd, names, values, None)
}

#[allow(dead_code)]
fn pruv_proc_spawn_pty(
    program: &str,
    args: &pruv_ProcessArgs,
    cwd: &str,
    names: &pruv_ProcessArgs,
    values: &pruv_ProcessArgs,
    cols: i64,
    rows: i64,
) -> pruv_Process {
    if !(1..=32767).contains(&cols) || !(1..=32767).contains(&rows) {
        return pruv_proc_failed(1);
    }
    pruv_proc_session(program, args, cwd, names, values, Some((cols as u16, rows as u16)))
}

fn pruv_proc_session(
    program: &str,
    args: &pruv_ProcessArgs,
    cwd: &str,
    names: &pruv_ProcessArgs,
    values: &pruv_ProcessArgs,
    size: Option<(u16, u16)>,
) -> pruv_Process {
    pruv_proc_sigpipe();
    let mut cmd = match pruv_proc_command(program, args.args.iter(), cwd, &names.args, &values.args) {
        Ok(cmd) => cmd,
        Err(e) => return pruv_proc_failed(e),
    };
    if size.is_some() {
        cmd.env_clear().envs(names.args.iter().zip(values.args.iter()));
    }
    let Ok(session) = pruv_interactive::Session::spawn(&mut cmd, size) else {
        return pruv_proc_failed(2);
    };
    let mut p = pruv_proc_failed(0);
    p.session = Some(Box::new(session));
    p.stdin_open = true;
    p
}

#[allow(dead_code)]
fn pruv_proc_resize(p: &pruv_Process, cols: i64, rows: i64) -> bool {
    p.error == 0
        && (1..=32767).contains(&cols)
        && (1..=32767).contains(&rows)
        && p.session.as_ref().is_some_and(|s| s.resize(cols as u16, rows as u16))
}
