//! Facts about the own process: its id, its parent's id, its user, its resident
//! memory, its command line, executable and environment, and leaving it. Each
//! function only asks the operating system and converts the answer; pkgs/sys
//! holds the decisions and contracts.

/// The id of this process.
pub fn self_pid() -> i64 {
    i64::from(std::process::id())
}

/// The id of the parent process, or -1 when the operating system does not give
/// it. On Unix this is the current parent, so it changes when the parent exits.
/// On Windows it is the id recorded when this process was created; the parent
/// may have exited since and the id may name another process.
#[cfg(unix)]
pub fn self_ppid() -> i64 {
    i64::from(std::os::unix::process::parent_id())
}

/// See the Unix version.
#[cfg(windows)]
pub fn self_ppid() -> i64 {
    use windows_sys::Wdk::System::Threading::{NtQueryInformationProcess, ProcessBasicInformation};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, PROCESS_BASIC_INFORMATION};
    let mut info = PROCESS_BASIC_INFORMATION::default();
    let size = std::mem::size_of::<PROCESS_BASIC_INFORMATION>() as u32;
    // SAFETY: `info` is writable for `size` bytes and the handle is the
    // pseudo handle of this process.
    let status = unsafe {
        NtQueryInformationProcess(
            GetCurrentProcess(),
            ProcessBasicInformation,
            std::ptr::addr_of_mut!(info).cast(),
            size,
            std::ptr::null_mut(),
        )
    };
    if status < 0 {
        return -1;
    }
    i64::try_from(info.InheritedFromUniqueProcessId).unwrap_or(-1)
}

/// The real user id, as Node's `process.getuid` gives it.
#[cfg(unix)]
pub fn self_uid() -> i64 {
    // SAFETY: getuid has no preconditions and cannot fail.
    i64::from(unsafe { libc::getuid() })
}

/// Windows has no numeric user ids: 0, as `pruv_fs::Info::uid` there.
#[cfg(windows)]
pub fn self_uid() -> i64 {
    0
}

/// The command line, the program name first. `ok` is false, and the list empty,
/// when an argument is not Unicode: none is altered or left out.
pub fn args(ok: &mut bool) -> Vec<String> {
    let list: Result<Vec<String>, _> = std::env::args_os()
        .map(std::ffi::OsString::into_string)
        .collect();
    *ok = list.is_ok();
    list.unwrap_or_default()
}

/// The path of the running executable as the operating system reports it.
/// `ok` is false, and the path empty, when it cannot be told or is not Unicode.
pub fn self_exe(ok: &mut bool) -> String {
    let path = std::env::current_exe()
        .ok()
        .and_then(|p| p.into_os_string().into_string().ok());
    *ok = path.is_some();
    path.unwrap_or_default()
}

/// One environment entry.
#[derive(Clone, Debug, PartialEq)]
pub struct EnvVar {
    pub name: String,
    pub value: String,
}

/// Every environment entry whose name and value are both Unicode, in the
/// system's order. `left_out` counts the entries where one of the two is not.
pub fn env_list(left_out: &mut i64) -> Vec<EnvVar> {
    *left_out = 0;
    let mut vars = Vec::new();
    for (name, value) in std::env::vars_os() {
        match (name.into_string(), value.into_string()) {
            (Ok(name), Ok(value)) => vars.push(EnvVar { name, value }),
            _ => *left_out += 1,
        }
    }
    vars
}

/// Resident memory of this process in bytes, or -1 where this call does not
/// give it (Linux: use `self_statm`).
#[cfg(target_os = "macos")]
pub fn self_rss() -> i64 {
    // SAFETY: an all-zero proc_taskinfo is a valid value (plain integers).
    let mut info: libc::proc_taskinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
    // SAFETY: `info` is writable for `size` bytes.
    let n = unsafe {
        libc::proc_pidinfo(
            libc::getpid(),
            libc::PROC_PIDTASKINFO,
            0,
            std::ptr::addr_of_mut!(info).cast(),
            size,
        )
    };
    if n != size {
        return -1;
    }
    i64::try_from(info.pti_resident_size).unwrap_or(i64::MAX)
}

/// See the macOS version. On Windows this is the working set size.
#[cfg(windows)]
pub fn self_rss() -> i64 {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut counters = PROCESS_MEMORY_COUNTERS::default();
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SAFETY: `counters` is writable for `size` bytes and the handle is the
    // pseudo handle of this process.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) };
    if ok == 0 {
        return -1;
    }
    i64::try_from(counters.WorkingSetSize).unwrap_or(i64::MAX)
}

/// See the macOS version.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn self_rss() -> i64 {
    -1
}

/// Read `/proc/self/statm` into `out` with one read and store the page size in
/// `page`. Returns the number of bytes read; 0 on failure and outside Linux.
#[cfg(target_os = "linux")]
pub fn self_statm(out: &mut [u8], page: &mut i64) -> i64 {
    use std::io::Read;
    // SAFETY: sysconf has no memory effects.
    *page = i64::from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) });
    std::fs::File::open("/proc/self/statm")
        .and_then(|mut f| f.read(out))
        .map_or(0, |n| n as i64)
}

/// See the Linux version.
#[cfg(not(target_os = "linux"))]
pub fn self_statm(_out: &mut [u8], page: &mut i64) -> i64 {
    *page = 0;
    0
}

/// The value of the environment variable `name` and whether it is set. Parts of
/// the value that are not Unicode become U+FFFD.
pub fn env_get(name: &str, found: &mut bool) -> String {
    let value = std::env::var_os(name);
    *found = value.is_some();
    value.map_or_else(String::new, |v| {
        v.into_string()
            .unwrap_or_else(|v| v.to_string_lossy().into_owned())
    })
}

/// The operating system this program was compiled for, as Rust names it
/// (`linux`, `macos`, `windows`, ...).
pub fn build_os() -> String {
    std::env::consts::OS.to_string()
}

/// The processor architecture this program was compiled for, as Rust names it
/// (`x86_64`, `aarch64`, ...).
pub fn build_arch() -> String {
    std::env::consts::ARCH.to_string()
}

/// End the process at once with `code`. No destructors run.
pub fn exit_now(code: i64) -> ! {
    std::process::exit(code as i32)
}
