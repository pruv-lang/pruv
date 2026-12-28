// Emitted verbatim in both the Rust program and the LLVM host shim.
//
// Every child process starts in this file, so that it inherits its three
// standard streams and nothing else: a handle list on Windows, close-on-exec
// by default on macOS. A std `Command` only carries the program, the arguments,
// the environment changes and the folder here; its stream settings are not read.

#[allow(dead_code)]
struct PruvProcStart {
    pipes: [bool; 3], // stdin, stdout, stderr: a pipe, or else the null device
    clear_env: bool,  // the command's variables are the whole environment
    raw_args: bool,   // Windows: arguments join the command line as written
}

#[allow(dead_code)]
impl PruvProcStart {
    const NULL: Self = Self { pipes: [false; 3], clear_env: false, raw_args: false };
    const PIPED: Self = Self { pipes: [true; 3], clear_env: false, raw_args: false };
}

// `detached` starts a new session (a group and a Job on Windows) that its Tree can end.
fn pruv_proc_launch(cmd: &::std::process::Command, detached: bool)
    -> ::std::io::Result<(pruv_tree::Child, Option<pruv_tree::Tree>)>
{
    if detached {
        pruv_tree::spawn(cmd, &PruvProcStart::NULL).map(|(child, tree)| (child, Some(tree)))
    } else {
        pruv_tree::launch(cmd, &PruvProcStart::NULL).map(|child| (child, None))
    }
}

// The clock of deadlines, timers and Loop readings. Time the system spends
// asleep does not count. std's Instant is such a clock on macOS and Linux and
// is not on Windows, where it would expire every deadline on wake.
#[allow(dead_code)]
mod pruv_clock {
    #[cfg(not(windows))]
    pub(crate) use ::std::time::Instant;
    #[cfg(windows)]
    pub(crate) use self::awake::Instant;

    #[cfg(windows)]
    mod awake {
        use ::std::{ops::{Add, Sub}, time::Duration};

        #[link(name = "api-ms-win-core-realtime-l1-1-1", kind = "raw-dylib")]
        unsafe extern "system" {
            fn QueryUnbiasedInterruptTimePrecise(time: *mut u64);
        }

        // 100 ns units of unbiased interrupt time.
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub(crate) struct Instant(u64);

        impl Instant {
            pub(crate) fn now() -> Self {
                let mut time = 0;
                unsafe { QueryUnbiasedInterruptTimePrecise(&mut time) };
                Self(time)
            }
            pub(crate) fn checked_duration_since(self, earlier: Self) -> Option<Duration> {
                let ticks = self.0.checked_sub(earlier.0)?;
                Some(Duration::new(ticks / 10_000_000, (ticks % 10_000_000) as u32 * 100))
            }
            pub(crate) fn saturating_duration_since(self, earlier: Self) -> Duration {
                self.checked_duration_since(earlier).unwrap_or(Duration::ZERO)
            }
            pub(crate) fn elapsed(self) -> Duration {
                Self::now().saturating_duration_since(self)
            }
        }

        impl Add<Duration> for Instant {
            type Output = Self;
            fn add(self, more: Duration) -> Self {
                let ticks = more.as_nanos().div_ceil(100).min(u64::MAX as u128) as u64;
                Self(self.0.saturating_add(ticks))
            }
        }

        // As for std's Instant, a later `earlier` gives zero.
        impl Sub for Instant {
            type Output = Duration;
            fn sub(self, earlier: Self) -> Duration {
                self.saturating_duration_since(earlier)
            }
        }
    }
}

#[cfg(unix)]
#[allow(dead_code)]
mod pruv_tree {
    use super::PruvProcStart;
    use ::std::{collections::BTreeMap, ffi::{CString, OsString}, fs::File, io,
        os::{fd::{AsRawFd, OwnedFd}, raw::c_char, unix::{ffi::{OsStrExt, OsStringExt}, process::ExitStatusExt}},
        process::{ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus},
        path::Path, ptr::null, sync::Mutex};

    // posix_spawn's objects and a signal set are opaque: a word or two on macOS,
    // under 400 bytes on Linux.
    #[repr(C, align(16))]
    struct Opaque([u8; 512]);

    type Spawn = unsafe extern "C" fn(*mut i32, *const c_char, *const Opaque, *const Opaque,
        *const *const c_char, *const *const c_char) -> i32;

    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
        #[cfg(any(target_os = "linux", target_os = "android"))]
        fn __errno_location() -> *mut i32;
        #[cfg(target_os = "macos")]
        fn __error() -> *mut i32;
        fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
        fn access(path: *const c_char, mode: i32) -> i32;
        fn posix_spawn(pid: *mut i32, path: *const c_char, actions: *const Opaque, attr: *const Opaque,
            argv: *const *const c_char, envp: *const *const c_char) -> i32;
        fn posix_spawnp(pid: *mut i32, file: *const c_char, actions: *const Opaque, attr: *const Opaque,
            argv: *const *const c_char, envp: *const *const c_char) -> i32;
        fn posix_spawn_file_actions_init(actions: *mut Opaque) -> i32;
        fn posix_spawn_file_actions_destroy(actions: *mut Opaque) -> i32;
        fn posix_spawn_file_actions_adddup2(actions: *mut Opaque, fd: i32, new: i32) -> i32;
        fn posix_spawn_file_actions_addchdir_np(actions: *mut Opaque, path: *const c_char) -> i32;
        fn posix_spawnattr_init(attr: *mut Opaque) -> i32;
        fn posix_spawnattr_destroy(attr: *mut Opaque) -> i32;
        fn posix_spawnattr_setflags(attr: *mut Opaque, flags: i16) -> i32;
        fn posix_spawnattr_setsigdefault(attr: *mut Opaque, set: *const Opaque) -> i32;
        fn sigemptyset(set: *mut Opaque) -> i32;
        fn sigaddset(set: *mut Opaque, sig: i32) -> i32;
        #[cfg(target_os = "macos")]
        fn _NSGetEnviron() -> *mut *const *const c_char;
        #[cfg(any(target_os = "linux", target_os = "android"))]
        static environ: *const *const c_char;
    }

    const ESRCH: i32 = 3;
    const EPERM: i32 = 1;
    const EINVAL: i32 = 22;
    const ENOENT: i32 = 2;
    const EACCES: i32 = 13;
    const ENOEXEC: i32 = 8;
    const ENOTDIR: i32 = 20;

    const SETSIGDEF: i16 = 0x04;
    #[cfg(target_os = "macos")]
    const SETSID: i16 = 0x0400;
    #[cfg(target_os = "macos")]
    const CLOEXEC_DEFAULT: i16 = 0x4000;
    #[cfg(any(target_os = "linux", target_os = "android"))]
    const SETSID: i16 = 0x80;
    // Linux makes every pipe and file close-on-exec in the call that opens it.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    const CLOEXEC_DEFAULT: i16 = 0;

    pub(super) struct Tree(pub(super) i32);

    pub(super) struct Child {
        pid: i32,
        status: Option<ExitStatus>,
        pub(super) stdin: Option<ChildStdin>,
        pub(super) stdout: Option<ChildStdout>,
        pub(super) stderr: Option<ChildStderr>,
    }

    impl Child {
        // A child that std started: the terminal path needs code between fork and exec.
        pub(super) fn adopt(child: ::std::process::Child) -> Child {
            Child { pid: child.id() as i32, status: None, stdin: child.stdin, stdout: child.stdout,
                stderr: child.stderr }
        }

        pub(super) fn id(&self) -> u32 { self.pid as u32 }

        fn reap(&mut self, options: i32) -> io::Result<Option<ExitStatus>> {
            if self.status.is_none() {
                let mut status = 0;
                loop {
                    match unsafe { waitpid(self.pid, &mut status, options) } {
                        0 => return Ok(None),
                        -1 => {
                            let e = io::Error::last_os_error();
                            if e.kind() != io::ErrorKind::Interrupted { return Err(e); }
                        }
                        _ => break,
                    }
                }
                self.status = Some(ExitStatus::from_raw(status));
            }
            Ok(self.status)
        }

        pub(super) fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
            self.reap(1) // WNOHANG
        }

        pub(super) fn wait(&mut self) -> io::Result<ExitStatus> {
            drop(self.stdin.take());
            self.reap(0)?.ok_or_else(|| io::ErrorKind::Other.into())
        }

        // A reaped pid may already name another process.
        pub(super) fn kill(&mut self) -> io::Result<()> {
            if self.status.is_some() || unsafe { kill(self.pid, 9) } == 0 { return Ok(()); }
            Err(io::Error::last_os_error())
        }
    }

    // macOS sets close-on-exec on a new pipe in a second step. posix_spawn here
    // closes everything it was not given; the one launch that forks (the
    // terminal) holds this lock so that no pipe is half made while it does.
    static PIPES: Mutex<()> = Mutex::new(());

    pub(super) fn between_pipes<T>(fork: impl FnOnce() -> T) -> T {
        let _lock = PIPES.lock().unwrap_or_else(|e| e.into_inner());
        fork()
    }

    // The child's stream setup writes 0, 1 and 2, so its sources sit above them.
    fn above_stdio(fd: OwnedFd) -> io::Result<OwnedFd> {
        if fd.as_raw_fd() > 2 { Ok(fd) } else { fd.try_clone() }
    }

    // (the child's end, the parent's end)
    fn pipe(child_reads: bool) -> io::Result<(OwnedFd, OwnedFd)> {
        let (read, write) = between_pipes(::std::io::pipe)?;
        let (read, write) = (above_stdio(read.into())?, above_stdio(write.into())?);
        Ok(if child_reads { (read, write) } else { (write, read) })
    }

    fn check(code: i32) -> io::Result<()> {
        if code == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(code)) }
    }

    struct Actions(Opaque);
    impl Drop for Actions {
        fn drop(&mut self) { unsafe { posix_spawn_file_actions_destroy(&mut self.0); } }
    }
    struct Attributes(Opaque);
    impl Drop for Attributes {
        fn drop(&mut self) { unsafe { posix_spawnattr_destroy(&mut self.0); } }
    }

    // Room on the stack for an ordinary command line, as std keeps a short path.
    const SHORT_TEXT: usize = 4096;
    const SHORT_ARGS: usize = 64;

    fn room<'a, T: Copy>(short: &'a mut [T], long: &'a mut Vec<T>, len: usize, zero: T) -> &'a mut [T] {
        if len <= short.len() { return &mut short[..len]; }
        long.resize(len, zero);
        long
    }

    // The parent's environment as it stands, for a child whose command changes nothing.
    unsafe fn inherited() -> *const *const c_char {
        #[cfg(target_os = "macos")]
        unsafe { *_NSGetEnviron() }
        #[cfg(any(target_os = "linux", target_os = "android"))]
        unsafe { environ }
    }

    // posix_spawnp searches the parent's PATH; a command with its own PATH, or
    // without the parent's environment, searches the child's, as std does.
    fn child_path<'a>(cmd: &'a Command, how: &PruvProcStart) -> Option<&'a [u8]> {
        (how.clear_env || cmd.get_envs().any(|(name, _)| name == "PATH")).then(|| {
            cmd.get_envs().find(|(name, _)| *name == "PATH").and_then(|(_, value)| value)
                .map_or(&b"/bin:/usr/bin"[..], OsStrExt::as_bytes)
        })
    }

    // Whether no file answers to the program of a command that failed to start,
    // looked for where `start_child` looks. What cannot be looked into (a folder
    // without permission) counts as a place where the file may be.
    pub(super) fn no_program(cmd: &Command, how: &PruvProcStart) -> bool {
        let program = Path::new(cmd.get_program());
        let cwd = cmd.get_current_dir().unwrap_or(Path::new(""));
        let absent = |dir: &[u8]| {
            let at = cwd.join(::std::ffi::OsStr::from_bytes(dir)).join(program);
            matches!(::std::fs::metadata(at), Err(e) if matches!(e.raw_os_error(), Some(ENOENT | ENOTDIR)))
        };
        if program.as_os_str().as_bytes().contains(&b'/') { return absent(b""); }
        let parent;
        let path = match child_path(cmd, how) {
            Some(path) => path,
            None => {
                parent = ::std::env::var_os("PATH");
                parent.as_deref().map_or(&b"/bin:/usr/bin"[..], OsStrExt::as_bytes)
            }
        };
        path.split(|&b| b == b':').all(absent)
    }

    fn start_child(cmd: &Command, how: &PruvProcStart, session: bool) -> io::Result<Child> {
        let program = cmd.get_program();
        let words = || ::std::iter::once(program).chain(cmd.get_args());
        let cwd = cmd.get_current_dir().map(|path| path.as_os_str());
        // The program, the arguments and the folder, each NUL terminated, end to end.
        let (mut bytes, mut count) = (0, 0);
        for word in words() {
            bytes += word.len() + 1;
            count += 1;
        }
        let cwd_at = bytes;
        bytes += cwd.map_or(0, |cwd| cwd.len() + 1);
        let (mut short_text, mut long_text) = ([0u8; SHORT_TEXT], Vec::new());
        let text = room(&mut short_text, &mut long_text, bytes, 0);
        let mut at = 0;
        for word in words().chain(cwd) {
            let word = word.as_bytes();
            if word.contains(&0) { return Err(io::ErrorKind::InvalidInput.into()); }
            text[at..at + word.len()].copy_from_slice(word);
            at += word.len() + 1;
        }
        let (mut short_argv, mut long_argv) = ([null(); SHORT_ARGS], Vec::new());
        let argv = room(&mut short_argv, &mut long_argv, count + 1, null());
        let mut at = 0;
        for (slot, word) in argv.iter_mut().zip(words()) {
            *slot = text[at..].as_ptr().cast::<c_char>();
            at += word.len() + 1;
        }

        let changed = how.clear_env || cmd.get_envs().next().is_some();
        let (mut vars, mut pointers) = (Vec::new(), Vec::new());
        if changed {
            let mut env: BTreeMap<OsString, OsString> =
                if how.clear_env { BTreeMap::new() } else { ::std::env::vars_os().collect() };
            for (name, value) in cmd.get_envs() {
                match value {
                    Some(value) => { env.insert(name.to_owned(), value.to_owned()); }
                    None => { env.remove(name); }
                }
            }
            vars.reserve_exact(env.len());
            for (mut line, value) in env {
                line.reserve_exact(value.len() + 2);
                line.push("=");
                line.push(value);
                vars.push(CString::new(line.into_vec()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?);
            }
            pointers.reserve_exact(vars.len() + 1);
            pointers.extend(vars.iter().map(|v| v.as_ptr()).chain([null()]));
        }
        let envp = if changed { pointers.as_ptr() } else { unsafe { inherited() } };

        // The child's ends stay open until the spawn returns.
        let mut theirs: [Option<OwnedFd>; 3] = [None, None, None];
        let mut ours: [Option<OwnedFd>; 3] = [None, None, None];
        for i in 0..3 {
            if how.pipes[i] {
                let (child, parent) = pipe(i == 0)?;
                theirs[i] = Some(child);
                ours[i] = Some(parent);
            } else {
                let null = File::options().read(i == 0).write(i != 0).open("/dev/null")?;
                theirs[i] = Some(above_stdio(null.into())?);
            }
        }

        let mut actions = Opaque([0; 512]);
        check(unsafe { posix_spawn_file_actions_init(&mut actions) })?;
        let mut actions = Actions(actions);
        if cwd.is_some() {
            let cwd = text[cwd_at..].as_ptr().cast();
            check(unsafe { posix_spawn_file_actions_addchdir_np(&mut actions.0, cwd) })?;
        }
        for (i, fd) in theirs.iter().flatten().enumerate() {
            check(unsafe { posix_spawn_file_actions_adddup2(&mut actions.0, fd.as_raw_fd(), i as i32) })?;
        }
        let mut attributes = Opaque([0; 512]);
        check(unsafe { posix_spawnattr_init(&mut attributes) })?;
        let mut attributes = Attributes(attributes);
        // As std: the caller's blocked signals, and SIGPIPE (13) back to its default.
        let mut signals = Opaque([0; 512]);
        unsafe {
            sigemptyset(&mut signals);
            sigaddset(&mut signals, 13);
            check(posix_spawnattr_setsigdefault(&mut attributes.0, &signals))?;
            let session = if session { SETSID } else { 0 };
            check(posix_spawnattr_setflags(&mut attributes.0,
                SETSIGDEF | CLOEXEC_DEFAULT | session))?;
        }

        let mut pid = 0;
        let mut run = |spawn: Spawn, path: *const c_char, argv: *const *const c_char| unsafe {
            spawn(&mut pid, path, &actions.0, &attributes.0, argv, envp)
        };
        let name = program.as_bytes();
        let own_path = if name.contains(&b'/') { None } else { child_path(cmd, how) };
        // One buffer for every folder of that PATH.
        let (mut short_full, mut long_full) = ([0u8; SHORT_TEXT], Vec::new());
        // `script` is a file without a `#!` line that std would hand to the shell.
        let (mut code, mut script) = (ENOENT, null());
        if name.contains(&b'/') {
            code = run(posix_spawn, argv[0], argv.as_ptr());
            if cfg!(target_os = "macos") { script = argv[0]; }
        } else if let Some(path) = own_path {
            let full = room(&mut short_full, &mut long_full, path.len() + name.len() + 3, 0);
            let mut denied = false;
            for dir in path.split(|&b| b == b':') {
                let dir = if dir.is_empty() { &b"."[..] } else { dir };
                let end = dir.len() + 1 + name.len();
                full[..dir.len()].copy_from_slice(dir);
                full[dir.len()] = b'/';
                full[dir.len() + 1..end].copy_from_slice(name);
                full[end] = 0;
                let at = full.as_ptr().cast::<c_char>();
                // A folder without the program is not worth a process. A relative
                // one is looked up from the child's folder: only the spawn can tell.
                if (dir[0] == b'/' || cwd.is_none()) && unsafe { access(at, 0) } != 0 {
                    let missing = io::Error::last_os_error().raw_os_error().unwrap_or(0);
                    if matches!(missing, ENOENT | ENOTDIR) {
                        code = missing;
                        continue;
                    }
                }
                code = run(posix_spawn, at, argv.as_ptr());
                denied |= code == EACCES;
                if !matches!(code, ENOENT | ENOTDIR | EACCES) { break; }
            }
            if code == ENOEXEC { script = full.as_ptr().cast(); }
            if denied && matches!(code, ENOENT | ENOTDIR) { code = EACCES; }
        } else {
            code = run(posix_spawnp, argv[0], argv.as_ptr());
        }
        if code == ENOEXEC && !script.is_null() {
            let mut words = vec![b"/bin/sh\0".as_ptr().cast::<c_char>(), script];
            words.extend_from_slice(&argv[1..]);
            code = run(posix_spawn, words[0], words.as_ptr());
        }
        check(code)?;
        let [stdin, stdout, stderr] = ours;
        Ok(Child { pid, status: None, stdin: stdin.map(ChildStdin::from),
            stdout: stdout.map(ChildStdout::from), stderr: stderr.map(ChildStderr::from) })
    }

    // A child in the caller's session.
    pub(super) fn launch(cmd: &Command, how: &PruvProcStart) -> io::Result<Child> {
        start_child(cmd, how, false)
    }

    // A session of its own with null streams, and no Tree to end it.
    pub(super) fn unattached(cmd: &Command) -> io::Result<Child> {
        start_child(cmd, &PruvProcStart::NULL, true)
    }

    // A console is a Windows notion; no_console changes nothing here.
    pub(super) fn spawn_console(cmd: &Command, how: &PruvProcStart, _no_console: bool) -> io::Result<(Child, Tree)> {
        spawn(cmd, how)
    }

    // A new session is also a new process group led by the child, and it has no
    // controlling terminal: a child that asks for a password fails at once.
    pub(super) fn spawn(cmd: &Command, how: &PruvProcStart) -> io::Result<(Child, Tree)> {
        let child = start_child(cmd, how, true)?;
        let tree = Tree(child.pid);
        Ok((child, tree))
    }

    fn send(pid: i64, group: bool, sig: i32) -> Result<(), i32> {
        // Neither kill(0, ...) nor kill(-1, ...) denotes a particular child group.
        if !(1..=i32::MAX as i64).contains(&pid) || (group && pid == 1) {
            return Err(EINVAL);
        }
        let target = if group { -pid } else { pid };
        if unsafe { kill(target as i32, sig) } == 0 { return Ok(()); }
        // Read this thread's errno immediately. Raw probes only need the
        // number, so keep io::Error construction on the Tree::kill path.
        #[cfg(any(target_os = "linux", target_os = "android"))]
        let code = unsafe { *__errno_location() };
        #[cfg(target_os = "macos")]
        let code = unsafe { *__error() };
        Err(code)
    }

    impl Tree {
        pub(super) fn kill(&self, _child: &mut Child) -> io::Result<()> {
            match send(self.0 as i64, true, 9) {
                Err(ESRCH) => Ok(()),
                // Darwin can skip an exiting leader even before try_wait
                // reports it. Finish the direct kill before checking for
                // remaining members. Never retry a group kill after reap.
                #[cfg(target_os = "macos")]
                Err(EPERM) => {
                    let e = io::Error::from_raw_os_error(EPERM);
                    let reaped = if _child.kill().is_ok() {
                        _child.wait().is_ok()
                    } else {
                        matches!(_child.try_wait(), Ok(Some(_)))
                    };
                    if !reaped { return Err(e); }
                    match send(self.0 as i64, true, 0) {
                        Err(ESRCH) => Ok(()),
                        // A late writer can also be exiting. Its new parent
                        // needs a chance to reap it. Make one deferred probe
                        // only on this error path and still require ESRCH.
                        Err(EPERM) => {
                            ::std::thread::sleep(::std::time::Duration::from_millis(20));
                            // Nor can a parent outside the group be made to reap:
                            // no member left running is a KILL that worked.
                            if gone(self.0 as i64) || drained(self.0 as u32) { Ok(()) } else { Err(e) }
                        }
                        _ => Err(e),
                    }
                }
                other => other.map_err(io::Error::from_raw_os_error),
            }
        }
    }

    // Whether no member listed for a group still runs. The leader is reaped, so
    // an empty listing reads as None. proc_pidinfo, which start_id asks, answers
    // ESRCH for a process that has exited.
    #[cfg(target_os = "macos")]
    fn drained(group: u32) -> bool {
        members(group, group).unwrap_or_default().into_iter().all(|pid| {
            start_id(pid as i32).is_none() && io::Error::last_os_error().raw_os_error() == Some(ESRCH)
        })
    }

    pub(super) fn raw(pid: i64, group: bool, sig: i64) -> i64 {
        if !matches!(sig, 0 | 1 | 15 | 9) { return 3; }
        match send(pid, group, sig as i32) {
            Ok(()) => 0,
            Err(ESRCH) => 1,
            Err(EPERM) => 2,
            Err(_) => 3,
        }
    }

    pub(super) fn signal(pid: i64, group: bool, force: bool) -> Option<bool> {
        match raw(pid, group, if force { 9 } else { 15 }) {
            0 => Some(true),
            1 => Some(false),
            _ => None,
        }
    }

    pub(super) fn alive(pid: i64) -> bool { matches!(raw(pid, false, 0), 0 | 2) }

    pub(super) fn gone(pid: i64) -> bool { raw(pid, true, 0) == 1 }

    #[cfg(target_os = "linux")]
    pub(super) fn marker(pid: i64) -> Result<String, i64> {
        if !(1..=i32::MAX as i64).contains(&pid) { return Err(1); }
        ticks(pid as i32, &mut [0; 2049]).map(str::to_owned).ok_or(1)
    }

    #[cfg(not(target_os = "linux"))]
    pub(super) fn marker(pid: i64) -> Result<String, i64> { start(pid) }

    pub(super) fn start(pid: i64) -> Result<String, i64> {
        if !(1..=i32::MAX as i64).contains(&pid) { return Err(1); }
        start_id(pid as i32).ok_or(1)
    }

    #[cfg(any(target_os = "linux", target_os = "android"))]
    fn read_proc<'a>(path: &str, buf: &'a mut [u8]) -> Option<&'a [u8]> {
        use ::std::io::Read;
        let mut file = ::std::fs::File::open(path).ok()?;
        let mut n = 0;
        // Reserve one extra byte to detect truncation. A short read need not be EOF.
        while n < buf.len() {
            match file.read(&mut buf[n..]) {
                Ok(0) => return Some(&buf[..n]),
                Ok(count) => n += count,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return None,
            }
        }
        None
    }

    // The fields of /proc/<pid>/stat from field 3, the state.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    fn stat_fields(pid: i32, buf: &mut [u8]) -> Option<::std::str::SplitAsciiWhitespace<'_>> {
        use ::std::io::{Cursor, Write};
        // Keep the path on the stack too. The LLVM shim needs a second allocation
        // to copy the returned string into the caller's allocator.
        let mut path = Cursor::new([0u8; 21]); // /proc/ + 10 digits + /stat
        write!(path, "/proc/{pid}/stat").ok()?;
        let name = ::std::str::from_utf8(&path.get_ref()[..path.position() as usize]).ok()?;
        let stat = read_proc(name, buf)?;
        // comm may contain spaces, ')' or non-UTF-8 bytes. Field 3 follows its final ')'.
        let end = stat.iter().rposition(|&b| b == b')')?;
        Some(::std::str::from_utf8(&stat[end + 1..]).ok()?.split_ascii_whitespace())
    }

    #[cfg(target_os = "linux")]
    fn ticks(pid: i32, buf: &mut [u8]) -> Option<&str> {
        let ticks = stat_fields(pid, buf)?.nth(19)?;
        ticks.bytes().all(|b| b.is_ascii_digit()).then_some(ticks)
    }

    // The processes of a group other than its leader, or None when they cannot
    // be listed. Linux leaves zombies out; macOS lists them.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    pub(super) fn members(group: u32, present: u32) -> Option<Vec<u32>> {
        // One scan is not a snapshot: a member that exits during it can leave a
        // child the scan has passed. So an empty one is repeated if that could be.
        match scan(group, present)? {
            (found, true) if found.is_empty() => Some(scan(group, present)?.0),
            (found, _) => Some(found),
        }
    }

    // The running members, and whether a process exited around the scan.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    fn scan(group: u32, present: u32) -> Option<(Vec<u32>, bool)> {
        unsafe extern "C" { fn getpgid(pid: i32) -> i32; }
        let mut stat = [0; 2049];
        let mut found = Vec::new();
        let (mut shown, mut exited) = (false, false);
        for entry in ::std::fs::read_dir("/proc").ok()? {
            let name = entry.ok()?.file_name();
            let Some(pid) = name.to_str().and_then(|name| name.parse::<u32>().ok()) else { continue };
            // Another group costs one system call: only the stat of the leader
            // and of a member is read. A failed call leaves it to the read.
            let other = unsafe { getpgid(pid as i32) };
            if pid != group && pid != present && other >= 0 && other as u32 != group { continue; }
            let Some(mut fields) = stat_fields(pid as i32, &mut stat) else {
                match raw(pid as i64, false, 0) {
                    // It went away since the listing.
                    1 => exited = true,
                    // Ours and alive but unreadable: the listing failed. Another
                    // user's process may be hidden and is not a member.
                    0 => return None,
                    _ => {}
                }
                continue;
            };
            let state = fields.next();
            let pgrp = fields.nth(1).and_then(|pgrp| pgrp.parse::<u32>().ok());
            // Field 20: a main thread that exited before the others also reads Z.
            let threads = fields.nth(14).and_then(|n| n.parse::<u32>().ok());
            if pid == present {
                shown = true;
            }
            if pid != group && pgrp == Some(group) {
                if state != Some("Z") || threads > Some(1) { found.push(pid); } else { exited = true; }
            }
        }
        // `present` is there to be seen, or /proc shows too little.
        shown.then_some((found, exited))
    }

    #[cfg(target_os = "macos")]
    pub(super) fn members(group: u32, _: u32) -> Option<Vec<u32>> {
        unsafe extern "C" { fn proc_listpgrppids(group: i32, pids: *mut u32, bytes: i32) -> i32; }
        let mut pids = vec![0u32; 64];
        loop {
            // The count, or 0 on failure: the unreaped leader is always listed.
            let n = unsafe { proc_listpgrppids(group as i32, pids.as_mut_ptr(), (pids.len() * 4) as i32) };
            if n <= 0 { return None; }
            if (n as usize) < pids.len() {
                pids.truncate(n as usize);
                pids.retain(|&pid| pid != group);
                return Some(pids);
            }
            pids.resize(pids.len() * 2, 0);
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "macos")))]
    pub(super) fn members(_: u32, _: u32) -> Option<Vec<u32>> { None }

    #[cfg(target_os = "linux")]
    fn start_id(pid: i32) -> Option<String> {
        let mut stat = [0; 2049];
        let ticks = ticks(pid, &mut stat)?;
        let mut uuid = [0; 38];
        let boot = ::std::str::from_utf8(read_proc("/proc/sys/kernel/random/boot_id", &mut uuid)?).ok()?.trim();
        if boot.len() != 36 { return None; }
        let mut id = String::with_capacity(37 + ticks.len());
        id.push_str(boot);
        id.push(':');
        id.push_str(ticks);
        Some(id)
    }

    #[cfg(target_os = "macos")]
    fn start_id(pid: i32) -> Option<String> {
        // <sys/proc_info.h> proc_bsdinfo, through the final timeval.
        #[repr(C)]
        #[derive(Default)]
        struct BsdInfo {
            flags_to_reserved: [u32; 12],
            comm: [u8; 16],
            name: [u8; 32],
            nfiles_to_nice: [u32; 6],
            sec: u64,
            usec: u64,
        }
        unsafe extern "C" {
            fn proc_pidinfo(pid: i32, flavor: i32, arg: u64, info: *mut BsdInfo, size: i32) -> i32;
        }
        const PROC_PIDTBSDINFO: i32 = 3;
        let mut info = BsdInfo::default();
        let size = ::std::mem::size_of::<BsdInfo>() as i32;
        let n = unsafe { proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, &mut info, size) };
        if n != size || info.sec == 0 { return None; }
        Some(format!("{}.{:06}", info.sec, info.usec))
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    fn start_id(_: i32) -> Option<String> { None }
}

#[cfg(windows)]
#[allow(dead_code)]
mod pruv_tree {
    use super::PruvProcStart;
    use ::std::{collections::BTreeMap, ffi::{c_void, OsStr, OsString}, io, mem::size_of,
        path::{Path, PathBuf},
        process::{ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus},
        ptr::{null, null_mut}, sync::{atomic::{AtomicU64, Ordering}, Mutex}, time::Duration};
    use ::std::os::windows::{ffi::{OsStrExt, OsStringExt},
        io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle}, process::ExitStatusExt};

    // JOBOBJECT_EXTENDED_LIMIT_INFORMATION, including the embedded basic limits and IO_COUNTERS.
    #[repr(C)]
    #[derive(Default)]
    struct Limits {
        time_limits: [i64; 2],
        flags: u32,
        working_sets: [usize; 2],
        active_limit: u32,
        affinity: usize,
        priority: u32,
        scheduling: u32,
        io_counters: [u64; 6],
        memory_limits_and_peaks: [usize; 4],
    }

    #[repr(C)]
    #[derive(Default)]
    struct Accounting {
        times: [i64; 4],
        page_faults: u32,
        total: u32,
        active: u32,
        terminated: u32,
    }

    type FileTime = [u32; 2];
    // STARTUPINFOEXW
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

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemDirectoryW(path: *mut u16, size: u32) -> u32;
        fn GetWindowsDirectoryW(path: *mut u16, size: u32) -> u32;
        fn GetFullPathNameW(path: *const u16, size: u32, full: *mut u16, file: *mut *mut u16) -> u32;
        fn CreateNamedPipeW(name: *const u16, open: u32, mode: u32, instances: u32, out_size: u32,
            in_size: u32, timeout: u32, attributes: *mut c_void) -> RawHandle;
        fn CreateFileW(name: *const u16, access: u32, share: u32, attributes: *mut c_void,
            disposition: u32, flags: u32, template: RawHandle) -> RawHandle;
        fn SetHandleInformation(handle: RawHandle, mask: u32, flags: u32) -> i32;
        fn InitializeProcThreadAttributeList(list: *mut c_void, count: u32, flags: u32, bytes: *mut usize) -> i32;
        fn UpdateProcThreadAttribute(list: *mut c_void, flags: u32, key: usize, value: *mut c_void,
            bytes: usize, previous: *mut c_void, size: *mut usize) -> i32;
        fn DeleteProcThreadAttributeList(list: *mut c_void);
        fn CreateProcessW(app: *const u16, line: *mut u16, process: *mut c_void, thread: *mut c_void,
            inherit: i32, flags: u32, env: *const u16, cwd: *const u16, startup: *mut Startup,
            info: *mut Info) -> i32;
        fn ResumeThread(thread: RawHandle) -> u32;
        fn GetExitCodeProcess(process: RawHandle, code: *mut u32) -> i32;
        fn CreateJobObjectW(attributes: *mut ::std::ffi::c_void, name: *const u16) -> RawHandle;
        fn SetInformationJobObject(job: RawHandle, class: i32, info: *const Limits, size: u32) -> i32;
        fn QueryInformationJobObject(job: RawHandle, class: i32, info: *mut c_void, size: u32, written: *mut u32) -> i32;
        fn IsProcessInJob(process: RawHandle, job: RawHandle, result: *mut i32) -> i32;
        fn AssignProcessToJobObject(job: RawHandle, process: RawHandle) -> i32;
        fn TerminateJobObject(job: RawHandle, code: u32) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> RawHandle;
        fn GetProcessTimes(process: RawHandle, created: *mut FileTime, exited: *mut FileTime,
            kernel: *mut FileTime, user: *mut FileTime) -> i32;
        fn WaitForSingleObject(process: RawHandle, ms: u32) -> u32;
        fn TerminateProcess(process: RawHandle, code: u32) -> i32;
    }

    const SYNCHRONIZE: u32 = 0x0010_0000;
    const PROCESS_TERMINATE: u32 = 1;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const WAIT_TIMEOUT: u32 = 258;
    const ERROR_ACCESS_DENIED: i32 = 5;
    const ERROR_INVALID_PARAMETER: i32 = 87;
    // GetExitCodeProcess of a process that has not set its status.
    const STILL_ACTIVE: u32 = 259;
    // How long a Job end waits for a leader that is ending by itself.
    const ENDING_MS: u32 = 5000;

    // Tree owns the handle. Group queries borrow its value only while holding
    // JOBS: Drop takes the same lock before the OwnedHandle can close. Keep
    // common small sets inline and retain ordered lookup for larger sets.
    struct Jobs {
        slots: [(u32, usize); 4],
        extra: BTreeMap<u32, usize>,
    }
    static JOBS: Mutex<Jobs> = Mutex::new(Jobs {
        slots: [(0, 0); 4],
        extra: BTreeMap::new(),
    });

    impl Jobs {
        fn insert(&mut self, pid: u32, job: usize) {
            if let Some(slot) = self.slots.iter_mut().find(|s| s.0 == pid) {
                slot.1 = job;
            } else if let Some(old) = self.extra.get_mut(&pid) {
                *old = job;
            } else if let Some(slot) = self.slots.iter_mut().find(|s| s.0 == 0) {
                *slot = (pid, job);
            } else {
                self.extra.insert(pid, job);
            }
        }

        fn get(&self, pid: u32) -> Option<&usize> {
            self.slots.iter().find(|s| s.0 == pid).map(|s| &s.1).or_else(|| self.extra.get(&pid))
        }
    }

    pub(super) struct Tree {
        pid: u32,
        job: OwnedHandle,
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let mut jobs = JOBS.lock().unwrap_or_else(|e| e.into_inner());
            let key = (self.pid, self.job.as_raw_handle() as usize);
            // A reused PID may already refer to another live handle.
            if let Some(slot) = jobs.slots.iter_mut().find(|s| **s == key) {
                *slot = (0, 0);
            } else if jobs.extra.get(&self.pid) == Some(&key.1) {
                jobs.extra.remove(&self.pid);
            }
        }
    }

    fn checked(ok: i32) -> io::Result<()> {
        if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }

    impl Tree {
        pub(super) fn kill(&self, _child: &mut Child) -> io::Result<()> {
            self.terminate_settled()
        }
    }

    pub(super) fn job() -> io::Result<OwnedHandle> {
        const KILL_ON_JOB_CLOSE: u32 = 0x2000;
        const EXTENDED_LIMIT_INFORMATION: i32 = 9;
        let raw = unsafe { CreateJobObjectW(null_mut(), null()) };
        if raw.is_null() { return Err(io::Error::last_os_error()); }
        let job = unsafe { OwnedHandle::from_raw_handle(raw) };
        let limits = Limits { flags: KILL_ON_JOB_CLOSE, ..Default::default() };
        checked(unsafe { SetInformationJobObject(raw, EXTENDED_LIMIT_INFORMATION, &limits, size_of::<Limits>() as u32) })?;
        Ok(job)
    }

    pub(super) fn register(pid: u32, job: OwnedHandle) -> Tree {
        JOBS.lock().unwrap_or_else(|e| e.into_inner()).insert(pid, job.as_raw_handle() as usize);
        Tree { pid, job }
    }

    impl Tree {
        pub(super) fn terminate(&self) -> io::Result<()> {
            checked(unsafe { TerminateJobObject(self.job.as_raw_handle(), 1) })
        }

        // For a caller that reports the leader's status. A process has that
        // status a while before it has ended, and ending its Job in between
        // replaces it with the Job's, so such a leader is waited for first.
        pub(super) fn terminate_settled(&self) -> io::Result<()> {
            settle(self.pid);
            self.terminate()
        }

        // Ends the Job and waits, at most `ms`, until no process of it is left.
        // The Job stops counting a process before that process has closed its
        // handles (its current folder among them), so each member is held from
        // before the end and waited for.
        pub(super) fn end(&self, ms: u32) -> io::Result<()> {
            let job = self.job.as_raw_handle();
            let mut held = Vec::new();
            hold(job, &mut held)?;
            self.terminate_settled()?;
            let until = super::pruv_clock::Instant::now() + Duration::from_millis(ms.into());
            let mut waited = 0;
            while waited < held.len() {
                for (_, process) in &held[waited..] {
                    let left = until.saturating_duration_since(super::pruv_clock::Instant::now());
                    match unsafe { WaitForSingleObject(process.as_raw_handle(), left.as_millis() as u32) } {
                        0 => {}
                        WAIT_TIMEOUT => return Err(io::ErrorKind::TimedOut.into()),
                        _ => return Err(io::Error::last_os_error()),
                    }
                }
                waited = held.len();
                // A member may have started between the listing and the end.
                hold(job, &mut held)?;
                if held.len() > waited { self.terminate()?; }
            }
            // A member that could not be opened is still counted.
            if empty(job)? { Ok(()) } else { Err(io::ErrorKind::TimedOut.into()) }
        }
    }

    // Adds a handle for every process of the Job that `held` does not have.
    fn hold(job: RawHandle, held: &mut Vec<(u32, OwnedHandle)>) -> io::Result<()> {
        const BASIC_PROCESS_ID_LIST: i32 = 3;
        const ERROR_MORE_DATA: i32 = 234;
        // Two u32 counts (one usize on 64 bits), then the ids.
        let mut list = vec![0usize; 33];
        loop {
            let ok = unsafe { QueryInformationJobObject(job, BASIC_PROCESS_ID_LIST,
                list.as_mut_ptr().cast(), size_of_val(&list[..]) as u32, null_mut()) };
            if ok != 0 { break; }
            let e = io::Error::last_os_error();
            if e.raw_os_error() != Some(ERROR_MORE_DATA) { return Err(e); }
            list.resize(list.len() * 2, 0);
        }
        let [_, count] = unsafe { list.as_ptr().cast::<[u32; 2]>().read() };
        let ids = 8 / size_of::<usize>();
        for &id in list[ids..].iter().take(count as usize) {
            let pid = id as u32;
            if held.iter().any(|h| h.0 == pid) { continue; }
            // Gone since the listing: nothing to wait for.
            let Ok(process) = open(pid.into(), PROCESS_QUERY_LIMITED_INFORMATION) else { continue };
            // The id may have been given to another process since.
            let mut member = 0;
            checked(unsafe { IsProcessInJob(process.as_raw_handle(), job, &mut member) })?;
            if member != 0 { held.push((pid, process)); }
        }
        Ok(())
    }

    pub(super) struct Child {
        pid: u32,
        process: OwnedHandle,
        pub(super) stdin: Option<ChildStdin>,
        pub(super) stdout: Option<ChildStdout>,
        pub(super) stderr: Option<ChildStderr>,
    }

    impl AsRawHandle for Child {
        fn as_raw_handle(&self) -> RawHandle { self.process.as_raw_handle() }
    }

    impl Child {
        pub(super) fn id(&self) -> u32 { self.pid }

        fn exit_status(&self, ms: u32) -> io::Result<Option<ExitStatus>> {
            match unsafe { WaitForSingleObject(self.process.as_raw_handle(), ms) } {
                0 => {
                    let mut code = 0;
                    checked(unsafe { GetExitCodeProcess(self.process.as_raw_handle(), &mut code) })?;
                    Ok(Some(ExitStatus::from_raw(code)))
                }
                WAIT_TIMEOUT => Ok(None),
                _ => Err(io::Error::last_os_error()),
            }
        }

        pub(super) fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
            self.exit_status(0)
        }

        pub(super) fn wait(&mut self) -> io::Result<ExitStatus> {
            drop(self.stdin.take());
            self.exit_status(u32::MAX)?.ok_or_else(|| io::ErrorKind::Other.into())
        }

        pub(super) fn kill(&mut self) -> io::Result<()> {
            if unsafe { TerminateProcess(self.process.as_raw_handle(), 1) } != 0 { return Ok(()); }
            let e = io::Error::last_os_error();
            // As std: a process that is ending refuses another end, at times
            // before its handle is signalled.
            if e.raw_os_error() == Some(ERROR_ACCESS_DENIED) && self.exit_status(0).is_ok() {
                return Ok(());
            }
            Err(e)
        }
    }

    // NUL terminated, in one allocation: UTF-16 never has more units than the
    // text has bytes.
    pub(super) fn wide(text: &OsStr) -> Vec<u16> {
        let mut out = Vec::with_capacity(text.len() + 1);
        out.extend(text.encode_wide());
        out.push(0);
        out
    }

    // std's quoting rule. `quoted` wraps the argument in quotes.
    fn quote(line: &mut Vec<u16>, arg: &OsStr, quoted: bool) {
        if quoted { line.push(34); }
        let mut slashes = 0;
        for ch in arg.encode_wide() {
            if ch == 92 {
                slashes += 1;
            } else {
                if ch == 34 { line.extend(::std::iter::repeat_n(92, slashes + 1)); }
                slashes = 0;
            }
            line.push(ch);
        }
        if quoted {
            line.extend(::std::iter::repeat_n(92, slashes));
            line.push(34);
        }
    }

    // The program is always quoted. An argument is quoted when `always`, or when
    // it is empty or holds a space or tab; a `raw` argument joins as written.
    pub(super) fn command_line(cmd: &Command, always: bool, raw: bool) -> io::Result<Vec<u16>> {
        // Room for quotes and a space around each; only escapes can outgrow it.
        let size = cmd.get_args().fold(cmd.get_program().len() + 3, |n, arg| n + arg.len() + 3);
        let mut line = Vec::with_capacity(size);
        quote(&mut line, cmd.get_program(), true);
        for arg in cmd.get_args() {
            line.push(32);
            if raw {
                line.extend(arg.encode_wide());
            } else {
                let spaced = arg.is_empty() || arg.as_encoded_bytes().iter().any(|&b| b == b' ' || b == b'\t');
                quote(&mut line, arg, always || spaced);
            }
        }
        if line.contains(&0) { return Err(io::ErrorKind::InvalidInput.into()); }
        line.push(0);
        Ok(line)
    }

    // None keeps the parent's environment. Names match without case.
    pub(super) fn environment(cmd: &Command, clear: bool) -> io::Result<Option<Vec<u16>>> {
        if !clear && cmd.get_envs().next().is_none() { return Ok(None); }
        fn key(name: &OsStr) -> Vec<u16> {
            name.encode_wide().map(|c| if (97..=122).contains(&c) { c - 32 } else { c }).collect()
        }
        let mut env: BTreeMap<Vec<u16>, (OsString, OsString)> = BTreeMap::new();
        if !clear {
            env.extend(::std::env::vars_os().map(|(name, value)| (key(&name), (name, value))));
        }
        for (name, value) in cmd.get_envs() {
            match value {
                Some(value) => { env.insert(key(name), (name.to_owned(), value.to_owned())); }
                None => { env.remove(&key(name)); }
            }
        }
        let mut block = Vec::new();
        for (name, value) in env.values() {
            let start = block.len();
            block.extend(name.encode_wide());
            block.push(61);
            block.extend(value.encode_wide());
            if block[start..].contains(&0) { return Err(io::ErrorKind::InvalidInput.into()); }
            block.push(0);
        }
        if block.is_empty() { block.push(0); }
        block.push(0);
        Ok(Some(block))
    }

    pub(super) fn folder(cmd: &Command) -> io::Result<Option<Vec<u16>>> {
        let Some(path) = cmd.get_current_dir() else { return Ok(None) };
        let path = wide(path.as_os_str());
        if path[..path.len() - 1].contains(&0) { return Err(io::ErrorKind::InvalidInput.into()); }
        Ok(Some(plain(path)))
    }

    // As std: a current folder has no `\\?\` form, so the prefix of a NUL
    // terminated path is dropped where the rest names the same place.
    fn plain(mut path: Vec<u16>) -> Vec<u16> {
        if path.starts_with(&[92, 92, 63, 92]) {
            // `\\?\UNC\server` is `\\server`: its `C` becomes the first backslash.
            let unc = path[4..].starts_with(&[85, 78, 67, 92]);
            let start = if unc { 6 } else { 4 };
            if unc { path[start] = 92; }
            if unchanged(&path[start..]) {
                path.drain(..start);
            } else if unc {
                path[start] = 67;
            }
        }
        path
    }

    // Whether Windows reads the NUL terminated path back as it is written.
    fn unchanged(path: &[u16]) -> bool {
        let mut full = vec![0u16; path.len()];
        let n = unsafe { GetFullPathNameW(path.as_ptr(), full.len() as u32, full.as_mut_ptr(), null_mut()) };
        n != 0 && n as usize + 1 == path.len() && full == path
    }

    // As std, a name short enough for the classic limit loses its `\\?\` prefix.
    fn named(path: &OsStr) -> Vec<u16> {
        let path = wide(path);
        if path.len() <= 260 { plain(path) } else { path }
    }

    pub(super) fn application(cmd: &Command, keep_suffix: bool) -> io::Result<Vec<u16>> {
        search_program(cmd, keep_suffix, Path::is_file)
    }

    // `found` says whether a candidate of the search is the one to take.
    fn search_program(cmd: &Command, keep_suffix: bool, found: fn(&Path) -> bool) -> io::Result<Vec<u16>> {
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
        let file = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
        if program.as_encoded_bytes().ends_with(b"/") || program.as_encoded_bytes().ends_with(b"\\") {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // An explicit path bypasses search. As std, one that does not end in .exe
        // is tried with it first, then as written; a terminal (`keep_suffix`)
        // tries it only for a name with no suffix.
        if file != program {
            let bytes = program.as_encoded_bytes();
            let complete = if keep_suffix {
                file.as_encoded_bytes().contains(&b'.')
            } else {
                bytes.len() >= 4 && bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".exe")
            };
            if complete { return Ok(named(program)); }
            let mut name = program.to_owned();
            name.push(".exe");
            return Ok(named(if found(Path::new(&name)) { &name } else { program }));
        }
        let mut name = program.to_owned();
        if !file.as_encoded_bytes().contains(&b'.') { name.push(".exe"); }

        // Match std's Windows search_paths order: child PATH, application
        // directory, system directory, Windows directory, then parent PATH.
        // Never give CreateProcessW a null application name: that adds an
        // implicit current-directory search and limits the module token length.
        let candidate = |dir: PathBuf| {
            let path = dir.join(&name);
            found(&path).then(|| named(path.as_os_str()))
        };
        let search = |paths: &OsStr| ::std::env::split_paths(paths)
            .filter(|dir| !dir.as_os_str().is_empty()).find_map(candidate);
        cmd.get_envs().find(|(k, _)| k.eq_ignore_ascii_case("PATH"))
            .and_then(|(_, v)| v).and_then(search)
            .or_else(|| ::std::env::current_exe().ok()?.parent().and_then(|dir| candidate(dir.to_owned())))
            .or_else(|| directory(GetSystemDirectoryW).and_then(candidate))
            .or_else(|| directory(GetWindowsDirectoryW).and_then(candidate))
            .or_else(|| ::std::env::var_os("PATH").as_deref().and_then(search))
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    // Whether no file answers to the program of a command that failed to start,
    // looked for where `start_child` looks. What cannot be looked into (access
    // denied, an app execution alias) counts as a file that may be there.
    pub(super) fn no_program(cmd: &Command, _how: &PruvProcStart) -> bool {
        fn there(path: &Path) -> bool {
            const FILE_NOT_FOUND: i32 = 2;
            const PATH_NOT_FOUND: i32 = 3;
            !matches!(::std::fs::metadata(path),
                Err(e) if matches!(e.raw_os_error(), Some(FILE_NOT_FOUND | PATH_NOT_FOUND)))
        }
        match search_program(cmd, false, there) {
            Err(e) => e.kind() == io::ErrorKind::NotFound,
            Ok(app) => !there(Path::new(&OsString::from_wide(&app[..app.len() - 1]))),
        }
    }

    pub(super) struct Process<'a> {
        pub(super) app: &'a [u16],
        pub(super) line: Vec<u16>,
        pub(super) env: Option<Vec<u16>>,
        pub(super) cwd: Option<Vec<u16>>,
        pub(super) flags: u32,
        pub(super) inherit: bool,
        pub(super) stdio: [RawHandle; 3],
        // one process attribute: its key, value and size in bytes
        pub(super) attribute: (usize, *mut c_void, usize),
    }

    // CreateProcessW with one attribute; gives the process, its first thread and its id.
    // The attribute's value must stay valid for the call.
    pub(super) fn create(mut new: Process<'_>) -> io::Result<(OwnedHandle, OwnedHandle, u32)> {
        const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x0008_0000;
        const CREATE_UNICODE_ENVIRONMENT: u32 = 0x400;
        const STARTF_USESTDHANDLES: u32 = 0x100;
        let mut size = 0;
        unsafe { InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size) };
        if size == 0 { return Err(io::Error::last_os_error()); }
        // One attribute fits on the stack; a larger list goes to the heap.
        let mut small = [0usize; 16];
        let mut large = Vec::new();
        let list = if size <= size_of_val(&small) {
            small.as_mut_ptr()
        } else {
            large.resize(size.div_ceil(size_of::<usize>()), 0usize);
            large.as_mut_ptr()
        }.cast();
        let mut startup: Startup = unsafe { ::std::mem::zeroed() };
        startup.cb = size_of::<Startup>() as u32;
        startup.flags = STARTF_USESTDHANDLES;
        startup.stdio = new.stdio;
        startup.attributes = list;
        let mut info: Info = unsafe { ::std::mem::zeroed() };
        let (key, value, bytes) = new.attribute;
        checked(unsafe { InitializeProcThreadAttributeList(list, 1, 0, &mut size) })?;
        let result = checked(unsafe {
            UpdateProcThreadAttribute(list, 0, key, value, bytes, null_mut(), null_mut())
        })
        .and_then(|_| checked(unsafe {
            CreateProcessW(new.app.as_ptr(), new.line.as_mut_ptr(), null_mut(), null_mut(),
                new.inherit as i32, new.flags | EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
                new.env.as_ref().map_or(null(), |v| v.as_ptr()), new.cwd.as_ref().map_or(null(), |v| v.as_ptr()),
                &mut startup, &mut info)
        }));
        unsafe { DeleteProcThreadAttributeList(list) };
        result?;
        let process = unsafe { OwnedHandle::from_raw_handle(info.process) };
        let thread = unsafe { OwnedHandle::from_raw_handle(info.thread) };
        Ok((process, thread, info.pid))
    }

    fn opened(handle: RawHandle) -> io::Result<OwnedHandle> {
        if handle as isize == -1 { return Err(io::Error::last_os_error()); }
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }

    // (the child's end, the parent's end). The parent's end is overlapped, which
    // an anonymous pipe cannot be, so this is a named pipe nobody else can join.
    fn pipe(child_reads: bool) -> io::Result<(OwnedHandle, OwnedHandle)> {
        const PIPE_ACCESS_INBOUND: u32 = 1;
        const PIPE_ACCESS_OUTBOUND: u32 = 2;
        const FIRST_PIPE_INSTANCE: u32 = 0x0008_0000;
        const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
        const REJECT_REMOTE_CLIENTS: u32 = 8;
        const OPEN_EXISTING: u32 = 3;
        // GENERIC_READ | FILE_WRITE_ATTRIBUTES, GENERIC_WRITE | FILE_READ_ATTRIBUTES
        const READ: u32 = 0x8000_0100;
        const WRITE: u32 = 0x4000_0080;
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let time = ::std::time::SystemTime::now().duration_since(::std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        let name = wide(OsStr::new(&format!("\\\\.\\pipe\\pruv-{}-{}-{time:x}",
            ::std::process::id(), SERIAL.fetch_add(1, Ordering::Relaxed))));
        let access = if child_reads { PIPE_ACCESS_OUTBOUND } else { PIPE_ACCESS_INBOUND };
        let parent = opened(unsafe {
            CreateNamedPipeW(name.as_ptr(), access | FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
                REJECT_REMOTE_CLIENTS, 1, 65536, 65536, 0, null_mut())
        })?;
        let child = opened(unsafe {
            CreateFileW(name.as_ptr(), if child_reads { READ } else { WRITE }, 0, null_mut(),
                OPEN_EXISTING, 0, null_mut())
        })?;
        Ok((child, parent))
    }

    // The null device, opened by a constant name so that nothing is allocated.
    fn null_device(read: bool) -> io::Result<OwnedHandle> {
        const NAME: [u16; 4] = [78, 85, 76, 0];
        const SHARE_READ_WRITE: u32 = 3;
        const OPEN_EXISTING: u32 = 3;
        const GENERIC_READ: u32 = 0x8000_0000;
        const GENERIC_WRITE: u32 = 0x4000_0000;
        opened(unsafe {
            CreateFileW(NAME.as_ptr(), if read { GENERIC_READ } else { GENERIC_WRITE }, SHARE_READ_WRITE,
                null_mut(), OPEN_EXISTING, 0, null_mut())
        })
    }

    // The child inherits the three listed handles and no other one.
    fn start_child(cmd: &Command, how: &PruvProcStart, flags: u32) -> io::Result<(Child, OwnedHandle)> {
        const HANDLE_FLAG_INHERIT: u32 = 1;
        const HANDLE_LIST: usize = 0x0002_0002;
        let app = application(cmd, false)?;
        let mut theirs: [Option<OwnedHandle>; 3] = [None, None, None];
        let mut ours: [Option<OwnedHandle>; 3] = [None, None, None];
        let mut handles = [null_mut(); 3];
        for i in 0..3 {
            let end: OwnedHandle = if how.pipes[i] {
                let (child, parent) = pipe(i == 0)?;
                ours[i] = Some(parent);
                child
            } else {
                null_device(i == 0)?
            };
            handles[i] = end.as_raw_handle();
            theirs[i] = Some(end);
        }
        for &h in &handles {
            checked(unsafe { SetHandleInformation(h, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) })?;
        }
        let (process, thread, pid) = create(Process {
            app: &app,
            line: command_line(cmd, false, how.raw_args)?,
            env: environment(cmd, how.clear_env)?,
            cwd: folder(cmd)?,
            flags,
            inherit: true,
            stdio: handles,
            attribute: (HANDLE_LIST, handles.as_mut_ptr().cast(), size_of::<[RawHandle; 3]>()),
        })?;
        drop(theirs);
        let [stdin, stdout, stderr] = ours;
        let child = Child { pid, process, stdin: stdin.map(ChildStdin::from),
            stdout: stdout.map(ChildStdout::from), stderr: stderr.map(ChildStderr::from) };
        Ok((child, thread))
    }

    const CREATE_SUSPENDED: u32 = 4;
    const DETACHED_PROCESS: u32 = 8;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    // A child outside any group or Job of ours.
    pub(super) fn launch(cmd: &Command, how: &PruvProcStart) -> io::Result<Child> {
        start_child(cmd, how, CREATE_NO_WINDOW).map(|(child, _)| child)
    }

    // A group of its own with null streams, and no Tree to end it.
    pub(super) fn unattached(cmd: &Command) -> io::Result<Child> {
        start_child(cmd, &PruvProcStart::NULL, CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP).map(|(child, _)| child)
    }

    pub(super) fn spawn(cmd: &Command, how: &PruvProcStart) -> io::Result<(Child, Tree)> {
        spawn_console(cmd, how, false)
    }

    // CREATE_NO_WINDOW still starts a hidden conhost.exe for every console
    // program. DETACHED_PROCESS gives the child no console at all.
    pub(super) fn spawn_console(cmd: &Command, how: &PruvProcStart, no_console: bool) -> io::Result<(Child, Tree)> {
        let console = if no_console { DETACHED_PROCESS } else { CREATE_NO_WINDOW };
        let job = job()?;
        let raw = job.as_raw_handle();
        // Resume only after assignment, so even a child that forks at once is covered.
        let (mut child, thread) = start_child(cmd, how, CREATE_SUSPENDED | CREATE_NEW_PROCESS_GROUP | console)?;
        let assigned = checked(unsafe { AssignProcessToJobObject(raw, child.as_raw_handle()) })
            .and_then(|_| checked((unsafe { ResumeThread(thread.as_raw_handle()) } != u32::MAX) as i32));
        if let Err(e) = assigned {
            let _ = child.kill();
            drop(job);
            let _ = child.wait();
            return Err(e);
        }
        let pid = child.id();
        Ok((child, register(pid, job)))
    }

    fn empty(job: RawHandle) -> io::Result<bool> {
        const BASIC_ACCOUNTING_INFORMATION: i32 = 1;
        let mut info = Accounting::default();
        checked(unsafe { QueryInformationJobObject(job, BASIC_ACCOUNTING_INFORMATION,
            (&raw mut info).cast(), size_of::<Accounting>() as u32, null_mut()) })?;
        Ok(info.active == 0)
    }

    pub(super) fn gone(pid: i64) -> bool {
        raw(pid, true, 0) == 1
    }

    fn open(pid: i64, rights: u32) -> io::Result<OwnedHandle> {
        if !(1..=u32::MAX as i64).contains(&pid) { return Err(io::ErrorKind::InvalidInput.into()); }
        let raw = unsafe { OpenProcess(SYNCHRONIZE | rights, 0, pid as u32) };
        if raw.is_null() { return Err(io::Error::last_os_error()); }
        Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
    }

    // Waits, at most ENDING_MS, for a leader that has set its status and has not
    // ended. A running one is left to the Job.
    fn settle(leader: u32) {
        let Ok(process) = open(leader.into(), PROCESS_QUERY_LIMITED_INFORMATION) else { return };
        let mut code = 0;
        if unsafe { GetExitCodeProcess(process.as_raw_handle(), &mut code) } != 0 && code != STILL_ACTIVE {
            unsafe { WaitForSingleObject(process.as_raw_handle(), ENDING_MS) };
        }
    }

    pub(super) fn raw(pid: i64, group: bool, sig: i64) -> i64 {
        if !matches!(sig, 0 | 1 | 15 | 9) || !(1..=u32::MAX as i64).contains(&pid) { return 3; }
        let failure = |e: io::Error| if e.raw_os_error() == Some(ERROR_ACCESS_DENIED) { 2 } else { 3 };
        // An unregistered Job gives no evidence of absence. All nonzero selectors
        // terminate forcibly on Windows.
        if group {
            let jobs = JOBS.lock().unwrap_or_else(|e| e.into_inner());
            let Some(&value) = jobs.get(pid as u32) else { return 3 };
            let job = value as RawHandle;
            return match empty(job) {
                Err(e) => failure(e),
                Ok(true) => 1,
                Ok(false) if sig == 0 => 0,
                Ok(false) => checked(unsafe { TerminateJobObject(job, 1) })
                    .map_or_else(failure, |_| 0),
            };
        }
        let handle = match open(pid, if sig == 0 { 0 } else { PROCESS_TERMINATE }) {
            Ok(h) => h,
            Err(e) if e.raw_os_error() == Some(ERROR_INVALID_PARAMETER) => return 1,
            Err(e) => return failure(e),
        };
        let h = handle.as_raw_handle();
        match unsafe { WaitForSingleObject(h, 0) } {
            0 => 1,
            WAIT_TIMEOUT if sig == 0 || unsafe { TerminateProcess(h, 1) } != 0 => 0,
            WAIT_TIMEOUT => {
                let e = io::Error::last_os_error();
                if unsafe { WaitForSingleObject(h, 0) } == 0 { 1 } else { failure(e) }
            }
            _ => failure(io::Error::last_os_error()),
        }
    }

    pub(super) fn alive(pid: i64) -> bool { matches!(raw(pid, false, 0), 0 | 2) }

    pub(super) fn signal(pid: i64, group: bool, force: bool) -> Option<bool> {
        match raw(pid, group, if force { 9 } else { 15 }) {
            0 => Some(true),
            1 => Some(false),
            _ => None,
        }
    }

    pub(super) fn marker(pid: i64) -> Result<String, i64> { start(pid) }

    pub(super) fn start(pid: i64) -> Result<String, i64> {
        let handle = open(pid, PROCESS_QUERY_LIMITED_INFORMATION).map_err(|_| 1i64)?;
        let h = handle.as_raw_handle();
        let [mut created, mut exited, mut kernel, mut user] = [[0u32; 2]; 4];
        if unsafe { WaitForSingleObject(h, 0) } != WAIT_TIMEOUT ||
            unsafe { GetProcessTimes(h, &mut created, &mut exited, &mut kernel, &mut user) } == 0 {
            return Err(1);
        }
        // Convert FILETIME (1601 epoch) to UTC DateTime ticks for the host.
        let ticks = (created[1] as u64) << 32 | created[0] as u64;
        Ok((ticks + 504_911_232_000_000_000).to_string())
    }
}
