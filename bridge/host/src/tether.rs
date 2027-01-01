//! Tie another process to this one: it is killed when the tie is dropped or
//! when this process ends, however it ends. Windows uses a kill-on-close Job
//! object. Unix has no such thing for a process that already runs: the drop
//! kills the process itself, and for the end of this process a `/bin/sh`
//! watcher waits on a pipe whose only write end is here. The watcher stands in
//! for the Job object, so it is part of this glue. Before either one kills, it
//! checks that the id still names the process that started when it did at the
//! tie. That check and the kill are two steps, not one. A drop that cannot read
//! the start has the watcher do the kill.

/// A tie to one process. Dropping it kills that process; [`untether`] does not.
pub struct Tether(Option<imp::Tie>);

/// Tie the process `pid` to this one. `None` with the operating system's error
/// in `err` when that is not possible; `err` is 0 on success. Call it while
/// `pid` is known to name the intended process, for a child before it is waited
/// for. On Linux and macOS a child
/// that has ended and was not waited for can still be tied; Windows refuses a
/// process that has ended. On Linux and macOS a process that this one may not
/// signal is refused, and the call can take up to ten seconds.
pub fn tether(pid: i64, err: &mut i64) -> Option<Tether> {
    *err = 0;
    match imp::tie(pid) {
        Ok(tie) => Some(Tether(Some(tie))),
        Err(e) => {
            *err = i64::from(e.raw_os_error().unwrap_or(-1));
            None
        }
    }
}

/// Remove the tie and leave the process running. On Windows, when the job
/// cannot be told to let go, it is kept and the process still ends with this
/// one.
pub fn untether(mut tether: Tether) {
    if let Some(tie) = tether.0.take() {
        imp::release(tie);
    }
}

impl Drop for Tether {
    fn drop(&mut self) {
        if let Some(tie) = self.0.take() {
            imp::cut(tie);
        }
    }
}

#[cfg(unix)]
mod imp {
    use std::ffi::CString;
    use std::io::{self, Read, Write};
    use std::os::fd::{AsRawFd, OwnedFd};
    use std::ptr;
    use std::time::{Duration, Instant};

    /// When a process started: seconds and microseconds on macOS, clock ticks
    /// since boot and 0 elsewhere. With the id it names one process.
    pub(super) type Start = (u64, u64);

    pub struct Tie {
        target: libc::pid_t,
        pub(super) since: Start,
        /// The watcher process, a child of this one.
        pub(super) watcher: libc::pid_t,
        /// A line on it, or its end, tells the watcher to kill.
        pub(super) input: OwnedFd,
    }

    // The watcher's script: $0 is the target and $1 the first part of its start.
    // `now` prints what the system says now; `want` is the same text for $1.
    #[cfg(target_os = "macos")]
    macro_rules! identity {
        () => {
            r#"set -f
words() { set -- $1; echo "$*"; }
want=$(words "$(/bin/date -r "$1" +%c)")
now() { words "$(/bin/ps -o lstart= -p "$0")"; }
"#
        };
    }
    #[cfg(not(target_os = "macos"))]
    macro_rules! identity {
        () => {
            r#"set -f
want=$1
now() { s=$(/bin/cat "/proc/$0/stat") || return; set -- ${s##*)}; echo "${20}"; }
"#
        };
    }
    // It answers "ok" once it has seen the same process itself. Then a line, or
    // the end of its input, which means that the process holding the tie has
    // ended, has it look again and kill.
    pub(super) const BODY: &str = r#"[ -n "$want" ] && [ "$(now)" = "$want" ] || exit 1
echo ok
IFS= read -r line
[ "$(now)" = "$want" ] && kill -9 "$0"
"#;

    // `struct kinfo_proc` is 648 bytes and begins with the start time, a
    // `timeval`. sysctl, unlike proc_pidinfo, also answers for a child that runs
    // as another user, such as a setuid program, and for an ended one.
    #[cfg(target_os = "macos")]
    fn start(pid: libc::pid_t) -> io::Result<Start> {
        let mut info = [0_u64; 81];
        let mut size = std::mem::size_of_val(&info);
        let mut name = [libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_PID, pid];
        // SAFETY: `name` has four numbers and `info` is writable for `size` bytes.
        let done = unsafe {
            libc::sysctl(
                name.as_mut_ptr(),
                4,
                info.as_mut_ptr().cast(),
                &mut size,
                ptr::null_mut(),
                0,
            )
        };
        if done != 0 {
            return Err(io::Error::last_os_error());
        }
        if size == 0 {
            return Err(io::Error::from_raw_os_error(libc::ESRCH));
        }
        Ok((info[0], info[1] & 0xffff_ffff))
    }

    #[cfg(not(target_os = "macos"))]
    fn start(pid: libc::pid_t) -> io::Result<Start> {
        let stat = std::fs::read(format!("/proc/{pid}/stat"))?;
        // The name may hold anything: field 3 follows its last ')', so the start,
        // field 22, is the 20th one there.
        stat.rsplit(|&b| b == b')')
            .next()
            .and_then(|rest| std::str::from_utf8(rest).ok())
            .and_then(|rest| rest.split_ascii_whitespace().nth(19)?.parse().ok())
            .map(|ticks| (ticks, 0))
            .ok_or_else(|| io::Error::from_raw_os_error(libc::ESRCH))
    }

    fn check(code: libc::c_int) -> io::Result<()> {
        if code == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(code))
        }
    }

    // A descriptor the child's stream setup does not write over.
    fn above_stdio(fd: OwnedFd) -> io::Result<OwnedFd> {
        if fd.as_raw_fd() > 2 {
            Ok(fd)
        } else {
            fd.try_clone()
        }
    }

    // Starts the script in its own process group, so that a signal sent to this
    // process's group does not end it. On macOS it gets no other descriptor of
    // this process: one holding a pipe of another child would keep that pipe
    // open. Linux opens pipes close-on-exec.
    fn spawn(args: [&str; 2], input: &OwnedFd, output: &OwnedFd) -> io::Result<libc::pid_t> {
        let script = [identity!(), BODY].concat();
        let text = ["sh", "-c", &script, args[0], args[1]].map(|a| CString::new(a).unwrap());
        let mut argv = [ptr::null_mut(); 6];
        for (at, a) in argv.iter_mut().zip(&text) {
            *at = a.as_ptr().cast_mut();
        }
        let envp = [
            c"LC_ALL=C".as_ptr().cast_mut(),
            c"TZ=UTC0".as_ptr().cast_mut(),
            ptr::null_mut(),
        ];
        #[cfg(target_os = "macos")]
        let alone = libc::POSIX_SPAWN_CLOEXEC_DEFAULT;
        #[cfg(not(target_os = "macos"))]
        let alone = 0;
        let flags = libc::POSIX_SPAWN_SETPGROUP as libc::c_int
            | libc::POSIX_SPAWN_SETSIGDEF as libc::c_int
            | alone as libc::c_int;
        let mut pid = 0;
        // SAFETY: the actions and attributes are initialised before use and
        // destroyed once; every pointer outlives the calls.
        unsafe {
            let mut actions: libc::posix_spawn_file_actions_t = std::mem::zeroed();
            let mut attributes: libc::posix_spawnattr_t = std::mem::zeroed();
            check(libc::posix_spawn_file_actions_init(&mut actions))?;
            let mut run = || {
                check(libc::posix_spawnattr_init(&mut attributes))?;
                let mut defaults: libc::sigset_t = std::mem::zeroed();
                libc::sigemptyset(&mut defaults);
                libc::sigaddset(&mut defaults, libc::SIGCHLD);
                libc::sigaddset(&mut defaults, libc::SIGPIPE);
                let done = check(libc::posix_spawn_file_actions_adddup2(
                    &mut actions,
                    input.as_raw_fd(),
                    0,
                ))
                .and_then(|()| {
                    check(libc::posix_spawn_file_actions_adddup2(
                        &mut actions,
                        output.as_raw_fd(),
                        1,
                    ))
                })
                .and_then(|()| {
                    check(libc::posix_spawn_file_actions_addopen(
                        &mut actions,
                        2,
                        c"/dev/null".as_ptr(),
                        libc::O_WRONLY,
                        0,
                    ))
                })
                .and_then(|()| {
                    check(libc::posix_spawnattr_setsigdefault(
                        &mut attributes,
                        &defaults,
                    ))
                })
                .and_then(|()| check(libc::posix_spawnattr_setpgroup(&mut attributes, 0)))
                .and_then(|()| {
                    check(libc::posix_spawnattr_setflags(
                        &mut attributes,
                        flags as libc::c_short,
                    ))
                })
                .and_then(|()| {
                    check(libc::posix_spawn(
                        &mut pid,
                        c"/bin/sh".as_ptr(),
                        &actions,
                        &attributes,
                        argv.as_ptr(),
                        envp.as_ptr(),
                    ))
                });
                libc::posix_spawnattr_destroy(&mut attributes);
                done
            };
            let done = run();
            libc::posix_spawn_file_actions_destroy(&mut actions);
            done?;
        }
        Ok(pid)
    }

    // How long a watcher is waited for.
    const WAIT: Duration = Duration::from_secs(10);

    // Waits at most ten seconds, signals or not, for the watcher's "ok".
    fn confirmed(mut answer: std::io::PipeReader) -> io::Result<()> {
        let mut ready = libc::pollfd {
            fd: answer.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let until = Instant::now() + WAIT;
        loop {
            let left = until.saturating_duration_since(Instant::now()).as_millis();
            // SAFETY: one `pollfd` is passed.
            match unsafe { libc::poll(&mut ready, 1, left as libc::c_int) } {
                0 => return Err(io::Error::from_raw_os_error(libc::ETIMEDOUT)),
                n if n > 0 => break,
                _ => {
                    let e = io::Error::last_os_error();
                    if e.kind() != io::ErrorKind::Interrupted {
                        return Err(e);
                    }
                }
            }
        }
        let mut ok = [0; 3];
        // The watcher ends without a word when it cannot identify the target.
        answer
            .read_exact(&mut ok)
            .map_err(|_| io::Error::from_raw_os_error(libc::ENOTSUP))
    }

    /// The tie to `target` as the process that started at `since`.
    pub(super) fn watch(target: libc::pid_t, since: Start) -> io::Result<Tie> {
        let (input, held) = std::io::pipe()?;
        let (answer, output) = std::io::pipe()?;
        let input = above_stdio(input.into())?;
        let held = above_stdio(held.into())?;
        let output = above_stdio(output.into())?;
        let watcher = spawn([&target.to_string(), &since.0.to_string()], &input, &output)?;
        drop((input, output));
        if let Err(e) = confirmed(answer) {
            dismiss(watcher);
            return Err(e);
        }
        Ok(Tie {
            target,
            since,
            watcher,
            input: held,
        })
    }

    pub fn tie(pid: i64) -> io::Result<Tie> {
        let target = libc::pid_t::try_from(pid)
            .ok()
            .filter(|p| *p > 1)
            .ok_or_else(|| io::Error::from_raw_os_error(libc::EINVAL))?;
        // SAFETY: signal 0 sends nothing; it asks whether the target may be
        // signalled from here.
        if unsafe { libc::kill(target, 0) } != 0 {
            return Err(io::Error::last_os_error());
        }
        watch(target, start(target)?)
    }

    // WNOWAIT leaves the child to be waited for.
    pub fn ended(pid: i64) -> bool {
        let Some(id) = libc::pid_t::try_from(pid).ok().filter(|p| *p > 1) else {
            return false;
        };
        // SAFETY: `info` is writable, and stays zeroed while the child runs.
        unsafe {
            let mut info: libc::siginfo_t = std::mem::zeroed();
            libc::waitid(
                libc::P_PID,
                id as libc::id_t,
                &mut info,
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            ) == 0
                && info.si_signo != 0
        }
    }

    // Ends and reaps the watcher. SIGKILL cannot be held off, so this does not
    // wait for anything that may not happen.
    fn dismiss(watcher: libc::pid_t) {
        let mut status = 0;
        // SAFETY: `status` is writable. 0 says that the watcher still runs and is
        // still a child of this process, so the id is its own.
        unsafe {
            if libc::waitpid(watcher, &mut status, libc::WNOHANG) != 0 {
                return;
            }
            libc::kill(watcher, libc::SIGKILL);
            while libc::waitpid(watcher, &mut status, 0) < 0
                && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted
            {}
        }
    }

    // The watcher goes before its input closes, which it would take for the end
    // of this process.
    pub fn release(tie: Tie) {
        dismiss(tie.watcher);
    }

    pub fn cut(tie: Tie) {
        let now = start(tie.target);
        cut_as(tie, now);
    }

    // Kills the target if `now` says that it is still the tied process. When that
    // cannot be read, the watcher, which asks in its own way, is told to do it.
    pub(super) fn cut_as(tie: Tie, now: io::Result<Start>) {
        match now {
            // SAFETY: sends a signal; the id still names the tied process.
            Ok(now) if now == tie.since => unsafe {
                libc::kill(tie.target, libc::SIGKILL);
            },
            Ok(_) => {}
            Err(_) if gone(tie.target) => {}
            Err(_) => return hand_over(tie),
        }
        dismiss(tie.watcher);
    }

    // Whether the system says that no process has this id.
    fn gone(pid: libc::pid_t) -> bool {
        // SAFETY: signal 0 sends nothing.
        let none = unsafe { libc::kill(pid, 0) } != 0;
        none && io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
    }

    // Has the watcher do the kill and waits for it at most ten seconds. One that
    // is slower is left to finish, and stays unreaped.
    fn hand_over(tie: Tie) {
        let mut status = 0;
        let mut running = || {
            // SAFETY: `status` is writable. 0 says that the watcher still runs.
            unsafe { libc::waitpid(tie.watcher, &mut status, libc::WNOHANG) == 0 }
        };
        if !running() {
            return;
        }
        // A line ends the watcher's wait, whoever else may hold the pipe.
        let _ = std::fs::File::from(tie.input).write_all(b"\n");
        let until = Instant::now() + WAIT;
        while running() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// Whether the child `pid` of this process has ended and was not waited for.
/// Asks without waiting and leaves the child to be waited for. False for a
/// child that runs, and when the system cannot be asked. Linux and macOS
/// answer only for a child of this process; Windows for any process it may
/// wait on.
pub fn child_ended(pid: i64) -> bool {
    imp::ended(pid)
}

#[cfg(windows)]
mod imp {
    use std::io;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_SET_QUOTA, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    };

    /// The job holding the process. The system closes it when this process ends.
    pub struct Tie(isize);

    fn set_flags(job: HANDLE, flags: u32) -> bool {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = flags;
        let size = std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
        // SAFETY: `limits` is readable for `size` bytes and `job` is a job.
        unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                std::ptr::addr_of!(limits).cast(),
                size,
            ) != 0
        }
    }

    pub fn tie(pid: i64) -> io::Result<Tie> {
        // 87 is ERROR_INVALID_PARAMETER
        let target = u32::try_from(pid)
            .ok()
            .filter(|p| *p > 1)
            .ok_or_else(|| io::Error::from_raw_os_error(87))?;
        // SAFETY: no pointers; the job is unnamed and its handle is not inherited.
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return Err(io::Error::last_os_error());
        }
        let close = |handle: HANDLE| {
            // SAFETY: the handle was opened here and is closed once.
            unsafe { CloseHandle(handle) };
        };
        if !set_flags(job, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE) {
            let e = io::Error::last_os_error();
            close(job);
            return Err(e);
        }
        // SAFETY: no pointers.
        let process = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, target) };
        if process.is_null() {
            let e = io::Error::last_os_error();
            close(job);
            return Err(e);
        }
        // SAFETY: both handles are open.
        let assigned = unsafe { AssignProcessToJobObject(job, process) } != 0;
        let e = io::Error::last_os_error();
        close(process);
        if !assigned {
            close(job);
            return Err(e);
        }
        Ok(Tie(job as isize))
    }

    pub fn ended(pid: i64) -> bool {
        let Some(id) = u32::try_from(pid).ok().filter(|p| *p > 1) else {
            return false;
        };
        // SAFETY: no pointers; the handle is closed once, below.
        unsafe {
            let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, id);
            if process.is_null() {
                return false;
            }
            let ended = WaitForSingleObject(process, 0) == WAIT_OBJECT_0;
            CloseHandle(process);
            ended
        }
    }

    pub fn release(Tie(job): Tie) {
        let job = job as HANDLE;
        // If the flag cannot be cleared, keeping the handle keeps the process
        // alive until this process ends.
        if set_flags(job, 0) {
            // SAFETY: the handle is owned by the tie and closed once.
            unsafe { CloseHandle(job) };
        }
    }

    pub fn cut(Tie(job): Tie) {
        let job = job as HANDLE;
        // SAFETY: the handle is owned by the tie and closed once.
        unsafe {
            TerminateJobObject(job, 1);
            CloseHandle(job);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{child_ended, tether, untether};
    use std::process::{Child, Command, Stdio};
    use std::sync::{Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    // One test at a time: a test that makes an inheritable descriptor must not
    // have it picked up by another test's child.
    fn alone() -> MutexGuard<'static, ()> {
        static ONE: Mutex<()> = Mutex::new(());
        ONE.lock().unwrap_or_else(|e| e.into_inner())
    }

    // It runs until its input ends.
    fn sleeper() -> Child {
        #[cfg(unix)]
        let mut command = Command::new("/bin/cat");
        #[cfg(windows)]
        let mut command = Command::new("sort");
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    }

    // True when nothing killed it: it ends well once its input does.
    fn survived(mut child: Child) -> bool {
        drop(child.stdin.take());
        child.wait().unwrap().success()
    }

    // True when it ends although its input stays open.
    fn killed(mut child: Child) -> bool {
        let input = child.stdin.take();
        let status = child.wait().unwrap();
        drop(input);
        !status.success()
    }

    // Whether `done` turns true within ten seconds.
    fn soon(mut done: impl FnMut() -> bool) -> bool {
        let until = Instant::now() + Duration::from_secs(10);
        while !done() {
            if Instant::now() >= until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        true
    }

    // Whether the child ends. One that was left alive is killed here, so that
    // it cannot hang the test.
    #[cfg(unix)]
    fn ends(mut child: Child) -> bool {
        let ended = soon(|| child.try_wait().unwrap().is_some());
        if !ended {
            child.kill().unwrap();
            child.wait().unwrap();
        }
        ended
    }

    // A child that runs /usr/bin/top, a program that is setuid root, once it
    // has been told to.
    #[cfg(target_os = "macos")]
    fn setuid_child(tie: impl FnOnce(i64) -> super::imp::Tie) -> (Child, super::imp::Tie) {
        use std::io::Write;
        let mut child = Command::new("/bin/sh")
            .args(["-c", "read line; exec /usr/bin/top -l 0 -s 10 >/dev/null"])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let pid = child.id().to_string();
        let tie = tie(i64::from(child.id()));
        child.stdin.as_mut().unwrap().write_all(b"go\n").unwrap();
        assert!(soon(|| {
            let ps = Command::new("/bin/ps")
                .args(["-o", "user=,comm=", "-p", &pid])
                .output()
                .unwrap();
            let line = String::from_utf8_lossy(&ps.stdout);
            line.starts_with("root") && line.trim_end().ends_with("top")
        }));
        (child, tie)
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_child_that_became_setuid_is_still_killed() {
        let _one = alone();
        let (child, tie) = setuid_child(|pid| super::imp::tie(pid).unwrap());
        super::imp::cut(tie);
        assert!(ends(child), "the drop");

        let (child, tie) = setuid_child(|pid| super::imp::tie(pid).unwrap());
        super::imp::cut_as(tie, Err(std::io::Error::from_raw_os_error(libc::EPERM)));
        assert!(ends(child), "the watcher");
    }

    #[cfg(unix)]
    #[test]
    fn the_watcher_kills_when_the_drop_cannot_read_the_start() {
        let _one = alone();
        let child = sleeper();
        let tie = super::imp::tie(i64::from(child.id())).unwrap();
        super::imp::cut_as(tie, Err(std::io::Error::from_raw_os_error(libc::EMFILE)));
        assert!(ends(child));
    }

    // The watcher looks again before it kills: here what `now` prints changes
    // between its "ok" and the end of its input.
    #[cfg(unix)]
    #[test]
    fn the_watcher_looks_again_before_it_kills() {
        use std::io::Read;
        let _one = alone();
        let state = std::env::temp_dir().join(format!("pruv-tether-{}", std::process::id()));
        let script = [
            "state=$1\nwant=A\nnow() { /bin/cat \"$state\"; }\n",
            super::imp::BODY,
        ]
        .concat();
        for (later, killed_then) in [("A", true), ("B", false)] {
            std::fs::write(&state, "A").unwrap();
            let child = sleeper();
            let mut watcher = Command::new("/bin/sh")
                .args(["-c", &script, &child.id().to_string()])
                .arg(&state)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut ok = [0; 3];
            watcher
                .stdout
                .as_mut()
                .unwrap()
                .read_exact(&mut ok)
                .unwrap();
            std::fs::write(&state, later).unwrap();
            drop(watcher.stdin.take());
            watcher.wait().unwrap();
            if killed_then {
                assert!(ends(child), "the same process");
            } else {
                assert!(survived(child), "another process");
            }
        }
        std::fs::remove_file(state).unwrap();
    }

    #[test]
    fn an_ended_child_is_seen_and_left_to_be_waited_for() {
        let _one = alone();
        let mut child = sleeper();
        let pid = i64::from(child.id());
        assert!(!child_ended(pid));
        drop(child.stdin.take());
        assert!(soon(|| child_ended(pid)));
        assert!(child.wait().unwrap().success());
        #[cfg(unix)]
        assert!(!child_ended(pid));
        for other in [-1, 0, 1, i64::MAX] {
            assert!(!child_ended(other), "{other}");
        }
    }

    #[test]
    fn a_dropped_tie_kills_and_a_released_one_does_not() {
        let _one = alone();
        let mut err = 0;
        let kept = sleeper();
        untether(tether(i64::from(kept.id()), &mut err).unwrap());
        assert_eq!(err, 0);
        assert!(survived(kept));

        let cut = sleeper();
        drop(tether(i64::from(cut.id()), &mut err).unwrap());
        assert!(killed(cut));
    }

    #[test]
    fn ids_that_are_not_one_process_are_refused() {
        for pid in [-1, 0, 1, i64::MAX] {
            let mut err = 0;
            assert!(tether(pid, &mut err).is_none(), "{pid}");
            assert_ne!(err, 0);
        }
    }

    #[test]
    fn a_process_that_is_gone_cannot_be_tied() {
        let _one = alone();
        let mut child = sleeper();
        let pid = i64::from(child.id());
        drop(child.stdin.take());
        child.wait().unwrap();
        drop(child);
        let mut err = 0;
        if let Some(tie) = tether(pid, &mut err) {
            // never drop it: the id would be another process's
            untether(tie);
            panic!("tied a process that is gone");
        }
        assert_ne!(err, 0);
    }

    #[cfg(unix)]
    #[test]
    fn an_ended_child_that_was_not_waited_for_can_be_tied() {
        let _one = alone();
        let mut child = sleeper();
        {
            drop(child.stdin.take());
            // SAFETY: waits for the end of the own child without reaping it.
            let done = unsafe {
                let mut info: libc::siginfo_t = std::mem::zeroed();
                libc::waitid(
                    libc::P_PID,
                    child.id(),
                    &mut info,
                    libc::WEXITED | libc::WNOWAIT,
                )
            };
            assert_eq!(done, 0);
        }
        let mut err = 0;
        let tie = tether(i64::from(child.id()), &mut err);
        assert!(tie.is_some(), "{err}");
        child.wait().unwrap();
        // the child has been waited for: the drop has nothing to kill
        drop(tie);
    }

    #[cfg(windows)]
    #[test]
    fn an_ended_child_is_refused() {
        let _one = alone();
        let mut child = sleeper();
        drop(child.stdin.take());
        // `child` still holds the handle, so the id still names the ended process
        child.wait().unwrap();
        let mut err = 0;
        assert!(tether(i64::from(child.id()), &mut err).is_none());
        assert_ne!(err, 0);
    }

    // A later process with the id of the tied one, as seen by the tie.
    #[cfg(unix)]
    #[test]
    fn a_process_that_started_at_another_time_is_not_killed() {
        let _one = alone();
        let mut err = 0;
        let child = sleeper();
        let mut tie = tether(i64::from(child.id()), &mut err).unwrap();
        tie.0.as_mut().unwrap().since.0 += 1;
        drop(tie);
        assert!(survived(child), "the drop");

        // the watcher reads the start itself and refuses another one
        let child = sleeper();
        let pid = libc::pid_t::try_from(child.id()).unwrap();
        let mut tie = super::imp::tie(i64::from(pid)).unwrap();
        let wrong = (tie.since.0 + 1, tie.since.1);
        tie.since = wrong;
        super::imp::release(tie);
        assert!(super::imp::watch(pid, wrong).is_err());
        assert!(survived(child), "the watcher");
    }

    #[cfg(unix)]
    #[test]
    fn the_drop_kills_when_the_watcher_is_already_gone() {
        let _one = alone();
        let mut err = 0;
        let child = sleeper();
        let tie = tether(i64::from(child.id()), &mut err).unwrap();
        let watcher = tie.0.as_ref().unwrap().watcher;
        // SAFETY: the watcher is a child of this process that is not reaped yet.
        assert_eq!(unsafe { libc::kill(watcher, libc::SIGKILL) }, 0);
        drop(tie);
        assert!(killed(child));
    }

    // Std and the runtime set close-on-exec on a macOS pipe after making it, so
    // a pipe of another child can be inheritable while the watcher starts.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_watcher_takes_no_other_descriptor() {
        let _one = alone();
        let mut err = 0;
        let child = sleeper();
        let mut ends = [0; 2];
        // SAFETY: room for two descriptors.
        assert_eq!(unsafe { libc::pipe(ends.as_mut_ptr()) }, 0);
        let tie = tether(i64::from(child.id()), &mut err).unwrap();
        let mut read = libc::pollfd {
            fd: ends[0],
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: the descriptors were made above and are closed once each.
        let ended = unsafe {
            libc::close(ends[1]);
            let n = libc::poll(&mut read, 1, 5_000);
            libc::close(ends[0]);
            n
        };
        untether(tie);
        assert!(survived(child));
        assert_eq!(ended, 1, "another process holds the write end");
    }
}
