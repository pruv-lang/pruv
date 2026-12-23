// Emitted verbatim in both the Rust program and the LLVM host shim.
// The command already has CREATE_NO_WINDOW on Windows. Only detached
// launches request a new group and (on Windows) a suspended start and Job.
fn pruv_proc_launch(cmd: &mut ::std::process::Command, detached: bool)
    -> ::std::io::Result<(::std::process::Child, Option<pruv_tree::Tree>)>
{
    if detached {
        pruv_tree::spawn(cmd).map(|(child, tree)| (child, Some(tree)))
    } else {
        cmd.spawn().map(|child| (child, None))
    }
}

#[cfg(unix)]
#[allow(dead_code)]
mod pruv_tree {
    use ::std::{io, os::unix::process::CommandExt, process::{Child, Command}};

    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
        #[cfg(target_os = "linux")]
        fn __errno_location() -> *mut i32;
        #[cfg(target_os = "macos")]
        fn __error() -> *mut i32;
    }

    const ESRCH: i32 = 3;
    const EPERM: i32 = 1;
    const EINVAL: i32 = 22;

    pub(super) struct Tree(pub(super) i32);

    // A console is a Windows notion; no_console changes nothing here.
    pub(super) fn spawn_console(cmd: &mut Command, _no_console: bool) -> io::Result<(Child, Tree)> {
        spawn(cmd)
    }

    pub(super) fn spawn(cmd: &mut Command) -> io::Result<(Child, Tree)> {
        let child = cmd.process_group(0).spawn()?;
        let tree = Tree(child.id() as i32);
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
        #[cfg(target_os = "linux")]
        let code = unsafe { *__errno_location() };
        #[cfg(target_os = "macos")]
        let code = unsafe { *__error() };
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        let code = io::Error::last_os_error().raw_os_error().unwrap_or(EINVAL);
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
                            if gone(self.0 as i64) { Ok(()) } else { Err(e) }
                        }
                        _ => Err(e),
                    }
                }
                other => other.map_err(io::Error::from_raw_os_error),
            }
        }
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

    #[cfg(target_os = "linux")]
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

    #[cfg(target_os = "linux")]
    fn ticks(pid: i32, buf: &mut [u8]) -> Option<&str> {
        use ::std::io::{Cursor, Write};
        // Keep the path on the stack too. The LLVM shim needs a second allocation
        // to copy the returned string into the caller's allocator.
        let mut path = Cursor::new([0u8; 21]); // /proc/ + 10 digits + /stat
        write!(path, "/proc/{pid}/stat").ok()?;
        let name = ::std::str::from_utf8(&path.get_ref()[..path.position() as usize]).ok()?;
        let stat = read_proc(name, buf)?;
        // comm may contain spaces, ')' or non-UTF-8 bytes. Field 3 follows its final ')'.
        let end = stat.iter().rposition(|&b| b == b')')?;
        let ticks = ::std::str::from_utf8(&stat[end + 1..]).ok()?
            .split_ascii_whitespace().nth(19)?;
        ticks.bytes().all(|b| b.is_ascii_digit()).then_some(ticks)
    }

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
    use ::std::{collections::BTreeMap, io, mem::size_of, process::{Child, Command},
        ptr::{null, null_mut}, sync::Mutex};
    use ::std::os::windows::{io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle}, process::CommandExt};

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
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(attributes: *mut ::std::ffi::c_void, name: *const u16) -> RawHandle;
        fn SetInformationJobObject(job: RawHandle, class: i32, info: *const Limits, size: u32) -> i32;
        fn QueryInformationJobObject(job: RawHandle, class: i32, info: *mut Accounting, size: u32, written: *mut u32) -> i32;
        fn AssignProcessToJobObject(job: RawHandle, process: RawHandle) -> i32;
        fn TerminateJobObject(job: RawHandle, code: u32) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> RawHandle;
        fn GetProcessTimes(process: RawHandle, created: *mut FileTime, exited: *mut FileTime,
            kernel: *mut FileTime, user: *mut FileTime) -> i32;
        fn WaitForSingleObject(process: RawHandle, ms: u32) -> u32;
        fn TerminateProcess(process: RawHandle, code: u32) -> i32;
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtResumeProcess(process: RawHandle) -> i32;
    }

    const SYNCHRONIZE: u32 = 0x0010_0000;
    const PROCESS_TERMINATE: u32 = 1;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const WAIT_TIMEOUT: u32 = 258;
    const ERROR_ACCESS_DENIED: i32 = 5;
    const ERROR_INVALID_PARAMETER: i32 = 87;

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
            self.terminate()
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
    }

    pub(super) fn spawn(cmd: &mut Command) -> io::Result<(Child, Tree)> {
        spawn_console(cmd, false)
    }

    // CREATE_NO_WINDOW still starts a hidden conhost.exe for every console
    // program. DETACHED_PROCESS gives the child no console at all.
    pub(super) fn spawn_console(cmd: &mut Command, no_console: bool) -> io::Result<(Child, Tree)> {
        const CREATE_SUSPENDED: u32 = 4;
        const DETACHED_PROCESS: u32 = 8;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let console = if no_console { DETACHED_PROCESS } else { CREATE_NO_WINDOW };
        let job = job()?;
        let raw = job.as_raw_handle();
        // std drops the primary thread handle. Resume by process handle only
        // after assignment so even a child that forks immediately is covered.
        let mut child = cmd.creation_flags(CREATE_SUSPENDED | CREATE_NEW_PROCESS_GROUP | console).spawn()?;
        let h = child.as_raw_handle();
        let assigned = checked(unsafe { AssignProcessToJobObject(raw, h) });
        if let Err(e) = assigned.and_then(|_| {
            let status = unsafe { NtResumeProcess(h) };
            if status < 0 { Err(io::Error::other(format!("NtResumeProcess: {status:x}"))) } else { Ok(()) }
        }) {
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
            &mut info, size_of::<Accounting>() as u32, null_mut()) })?;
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
