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
            self.input = None;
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
            let mut failed = false;
            match &mut self.child {
                Leader::Child(c, tree) => {
                    if kill && (self.status.is_none() || cfg!(windows)) {
                        failed = tree.kill(c).is_err();
                        if self.status.is_none() {
                            let _ = c.kill();
                        }
                    }
                    self.status = Some(pruv_proc_status(c.wait().map_err(|_| 5i64)?));
                }
                #[cfg(windows)]
                Leader::Console(c) => {
                    if kill {
                        failed = c.kill().is_err();
                    }
                    self.status = Some(c.wait().map_err(|_| 5i64)?);
                }
            }
            if failed {
                Err(6)
            } else {
                Ok(self.status.unwrap())
            }
        }
    }
    impl Drop for Session {
        fn drop(&mut self) {
            self.out = None;
            self.err = None;
            if self.status.is_none() {
                let _ = self.finish(true);
            }
        }
    }

    #[cfg(unix)]
    mod platform {
        use super::*;
        use std::os::{
            fd::{AsRawFd, FromRawFd, OwnedFd},
            unix::process::CommandExt,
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
        #[cfg(not(target_os = "macos"))]
        type Count = usize;
        #[cfg(target_os = "macos")]
        const FLAGS: (i32, usize, usize) = (4, 0x20007461, 0x80087467);
        #[cfg(not(target_os = "macos"))]
        const FLAGS: (i32, usize, usize) = (0x800, 0x540e, 0x5414);

        #[cfg_attr(target_os = "linux", link(name = "util"))]
        unsafe extern "C" {
            fn openpty(
                master: *mut i32,
                slave: *mut i32,
                name: *mut u8,
                term: *const u8,
                size: *const Size,
            ) -> i32;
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
            let (mut m, mut s) = (-1, -1);
            unsafe {
                check(openpty(&mut m, &mut s, std::ptr::null_mut(), std::ptr::null(), &size))?;
            }
            let master = unsafe { File::from_raw_fd(m) };
            let slave = unsafe { File::from_raw_fd(s) };
            unsafe {
                check(fcntl(m, 2, 1))?;
                check(fcntl(s, 2, 1))?;
            }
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
            ffi::{c_void, OsStr},
            mem::size_of,
            os::windows::{
                ffi::OsStrExt,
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
            Queued(SyncSender<Vec<u8>>),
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
                std::thread::Builder::new().spawn(move || {
                    while let Ok(b) = rx.recv() {
                        if pipe.write_all(&b).is_err() {
                            break;
                        }
                    }
                })?;
                *input = Input::Queued(tx);
            }
            let Input::Queued(tx) = input else { unreachable!() };
            let n = bytes.len().min(16384);
            match tx.try_send(bytes[..n].to_vec()) {
                Ok(()) => Ok(n),
                Err(TrySendError::Full(_)) => Err(ErrorKind::WouldBlock.into()),
                Err(TrySendError::Disconnected(_)) => Err(ErrorKind::BrokenPipe.into()),
            }
        }

        struct Pseudo(usize);
        impl Drop for Pseudo {
            fn drop(&mut self) {
                unsafe {
                    ClosePseudoConsole(self.0 as RawHandle);
                }
            }
        }
        pub(super) struct Console {
            pub(super) pid: u32,
            process: OwnedHandle,
            job: pruv_tree::Tree,
            pseudo: Option<Pseudo>,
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
                        if let Some(pty) = self.pseudo.take() {
                            std::thread::Builder::new().spawn(move || drop(pty))?;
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
                    h.0 as RawHandle,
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
        pub(super) fn pty(cmd: &mut Command, (cols, rows): (u16, u16)) -> io::Result<Session> {
            let app = wide(cmd.get_program());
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
            let pseudo = Pseudo(handle as usize);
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
                    WaitForSingleObject(info.process, u32::MAX);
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
