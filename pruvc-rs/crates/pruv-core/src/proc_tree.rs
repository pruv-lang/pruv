// Emitted verbatim in both the Rust program and the LLVM host shim.
#[cfg(unix)]
#[allow(dead_code)]
mod pruv_tree {
    use ::std::{io, os::unix::process::CommandExt, process::{Child, Command}};

    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }

    const ESRCH: i32 = 3;
    const EPERM: i32 = 1;

    pub(super) struct Tree(i32);

    pub(super) fn spawn(cmd: &mut Command) -> io::Result<(Child, Tree)> {
        let child = cmd.process_group(0).spawn()?;
        let tree = Tree(child.id() as i32);
        Ok((child, tree))
    }

    fn send(pid: i64, group: bool, sig: i32) -> io::Result<()> {
        // Neither kill(0, ...) nor kill(-1, ...) denotes a particular child group.
        if !(1..=i32::MAX as i64).contains(&pid) || (group && pid == 1) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let target = if group { -pid } else { pid };
        if unsafe { kill(target as i32, sig) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }

    impl Tree {
        pub(super) fn kill(&self, _child: &mut Child) -> io::Result<()> {
            match send(self.0 as i64, true, 9) {
                Err(e) if e.raw_os_error() == Some(ESRCH) => Ok(()),
                // Darwin can skip an exiting leader even before try_wait
                // reports it. Finish the direct kill before checking for
                // remaining members. Never retry a group kill after reap.
                #[cfg(target_os = "macos")]
                Err(e) if e.raw_os_error() == Some(EPERM) => {
                    let reaped = if _child.kill().is_ok() {
                        _child.wait().is_ok()
                    } else {
                        matches!(_child.try_wait(), Ok(Some(_)))
                    };
                    if !reaped { return Err(e); }
                    match send(self.0 as i64, true, 0) {
                        Err(probe) if probe.raw_os_error() == Some(ESRCH) => Ok(()),
                        // A late writer can also be exiting. Its new parent
                        // needs a chance to reap it. Make one deferred probe
                        // only on this error path and still require ESRCH.
                        Err(probe) if probe.raw_os_error() == Some(EPERM) => {
                            ::std::thread::sleep(::std::time::Duration::from_millis(20));
                            if gone(self.0 as i64) { Ok(()) } else { Err(e) }
                        }
                        _ => Err(e),
                    }
                }
                other => other,
            }
        }
    }

    pub(super) fn signal(pid: i64, group: bool, force: bool) -> Option<bool> {
        match send(pid, group, if force { 9 } else { 15 }) {
            Ok(()) => Some(true),
            Err(e) if e.raw_os_error() == Some(ESRCH) => Some(false),
            Err(_) => None,
        }
    }

    pub(super) fn alive(pid: i64) -> bool {
        match send(pid, false, 0) {
            Ok(()) => true,
            Err(e) => e.raw_os_error() == Some(EPERM),
        }
    }

    pub(super) fn gone(pid: i64) -> bool {
        matches!(send(pid, true, 0), Err(e) if e.raw_os_error() == Some(ESRCH))
    }

    pub(super) fn start(pid: i64) -> Result<String, i64> {
        if !(1..=i32::MAX as i64).contains(&pid) { return Err(1); }
        start_id(pid as i32).ok_or(1)
    }

    #[cfg(target_os = "linux")]
    fn start_id(pid: i32) -> Option<String> {
        // comm may contain spaces, ')' or non-UTF-8 bytes. Field 3 follows its final ')'.
        let stat = ::std::fs::read(format!("/proc/{pid}/stat")).ok()?;
        let end = stat.iter().rposition(|&b| b == b')')?;
        let ticks = ::std::str::from_utf8(&stat[end + 1..]).ok()?
            .split_ascii_whitespace().nth(19)?.parse::<u64>().ok()?;
        let boot = ::std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
        let boot = boot.trim();
        if boot.len() != 36 { return None; }
        Some(format!("{boot}:{ticks}"))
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
        ptr::{null, null_mut}, sync::{Arc, Mutex, Weak}};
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

    // A weak lookup gives pid-based group operations access to the very same
    // job. Only a live Tree owns one, and closing the last handle kills the job.
    static JOBS: Mutex<BTreeMap<u32, Weak<OwnedHandle>>> = Mutex::new(BTreeMap::new());

    pub(super) struct Tree {
        pid: u32,
        job: Arc<OwnedHandle>,
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let mut jobs = JOBS.lock().unwrap_or_else(|e| e.into_inner());
            if jobs.get(&self.pid).is_some_and(|w| w.as_ptr() == Arc::as_ptr(&self.job)) {
                jobs.remove(&self.pid);
            }
        }
    }

    fn lookup(pid: i64) -> Option<Arc<OwnedHandle>> {
        let id = u32::try_from(pid).ok()?;
        JOBS.lock().unwrap_or_else(|e| e.into_inner()).get(&id)?.upgrade()
    }

    fn checked(ok: i32) -> io::Result<()> {
        if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }

    impl Tree {
        pub(super) fn kill(&self, _child: &mut Child) -> io::Result<()> {
            checked(unsafe { TerminateJobObject(self.job.as_raw_handle(), 1) })
        }
    }

    pub(super) fn spawn(cmd: &mut Command) -> io::Result<(Child, Tree)> {
        const CREATE_SUSPENDED: u32 = 4;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const KILL_ON_JOB_CLOSE: u32 = 0x2000;
        const EXTENDED_LIMIT_INFORMATION: i32 = 9;
        let raw = unsafe { CreateJobObjectW(null_mut(), null()) };
        if raw.is_null() { return Err(io::Error::last_os_error()); }
        let job = Arc::new(unsafe { OwnedHandle::from_raw_handle(raw) });
        let limits = Limits { flags: KILL_ON_JOB_CLOSE, ..Default::default() };
        checked(unsafe { SetInformationJobObject(raw, EXTENDED_LIMIT_INFORMATION, &limits, size_of::<Limits>() as u32) })?;
        // std drops the primary thread handle. Resume by process handle only
        // after assignment so even a child that forks immediately is covered.
        let mut child = cmd.creation_flags(CREATE_SUSPENDED | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW).spawn()?;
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
        JOBS.lock().unwrap_or_else(|e| e.into_inner()).insert(pid, Arc::downgrade(&job));
        Ok((child, Tree { pid, job }))
    }

    fn empty(job: &OwnedHandle) -> Option<bool> {
        const BASIC_ACCOUNTING_INFORMATION: i32 = 1;
        let mut info = Accounting::default();
        checked(unsafe { QueryInformationJobObject(job.as_raw_handle(), BASIC_ACCOUNTING_INFORMATION,
            &mut info, size_of::<Accounting>() as u32, null_mut()) }).ok()?;
        Some(info.active == 0)
    }

    pub(super) fn gone(pid: i64) -> bool {
        lookup(pid).and_then(|job| empty(&job)) == Some(true)
    }

    fn open(pid: i64, rights: u32) -> io::Result<OwnedHandle> {
        if !(1..=u32::MAX as i64).contains(&pid) { return Err(io::ErrorKind::InvalidInput.into()); }
        let raw = unsafe { OpenProcess(SYNCHRONIZE | rights, 0, pid as u32) };
        if raw.is_null() { return Err(io::Error::last_os_error()); }
        Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
    }

    pub(super) fn alive(pid: i64) -> bool {
        match open(pid, 0) {
            Ok(h) => unsafe { WaitForSingleObject(h.as_raw_handle(), 0) == WAIT_TIMEOUT },
            Err(e) => e.raw_os_error() == Some(ERROR_ACCESS_DENIED),
        }
    }

    pub(super) fn signal(pid: i64, group: bool, _force: bool) -> Option<bool> {
        // Neither TERM nor KILL is cooperative on Windows.
        if group {
            let job = lookup(pid)?;
            if empty(&job)? { return Some(false); }
            return checked(unsafe { TerminateJobObject(job.as_raw_handle(), 1) }).ok().map(|_| true);
        }
        let handle = match open(pid, PROCESS_TERMINATE) {
            Ok(h) => h,
            Err(e) if e.raw_os_error() == Some(ERROR_INVALID_PARAMETER) => return Some(false),
            Err(_) => return None,
        };
        let h = handle.as_raw_handle();
        match unsafe { WaitForSingleObject(h, 0) } {
            0 => Some(false),
            WAIT_TIMEOUT if unsafe { TerminateProcess(h, 1) } != 0 => Some(true),
            _ if unsafe { WaitForSingleObject(h, 0) } == 0 => Some(false),
            _ => None,
        }
    }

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
