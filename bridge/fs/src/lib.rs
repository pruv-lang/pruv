//! Filesystem boundary for Pruv. See SPEC.md for the wire values.
use std::borrow::Cow;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

mod batch;
pub use batch::{lstat_many, readdir_many, readdir_many_checked, MAX_WORKERS};
mod bounded;
pub use bounded::{readdir_bounded, readdir_bounded_checked};
mod checkpoint;
pub use checkpoint::*;
#[cfg_attr(not(windows), allow(dead_code))]
#[path = "kind_generated.rs"]
mod kind;
#[cfg_attr(not(any(target_os = "linux", target_os = "android")), allow(dead_code))]
#[path = "fstype_generated.rs"]
mod fstype;
extern crate self as path_host;
#[path = "../../../pkgs/engineimport/native/fs/src/path.rs"]
mod path_rs;
pub use path_rs::*;
// The generated files reach the host through `path_host::path` only, so a crate that mounts this
// file as a module has to provide just that name at its root (examples/module_mount.rs).
mod path {
    pub(crate) use super::path_rs::*;
    pub(crate) use super::{access, lstat, readlink, refuse, Info};
}
#[path = "realpath_generated.rs"]
mod spelled;

pub const FILE: i64 = 1;
pub const DIRECTORY: i64 = 2;
pub const LINK: i64 = 3;
pub const OTHER: i64 = 4;
pub const NOT_FOUND: i64 = 1;
pub const READ_FAILED: i64 = 2;
pub const IS_LINK: i64 = 3;
pub const EXISTS: i64 = 4;
pub const CANCELLED: i64 = 5;
pub const NO_SPACE: i64 = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub kind: i64,
    pub size: i64,
    pub mtime_ms: f64,
    pub mode: i64,
    /// Owner's user id; always 0 on Windows, which has none (as in Node).
    pub uid: i64,
    pub mtime_ns: i64,
    pub ctime_ns: i64,
    pub atime_ns: i64,
    pub nlink: i64,
    pub dev_hi: i64,
    pub dev_lo: i64,
    pub ino_hi: i64,
    pub ino_lo: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub kind: i64,
}

pub fn same_file(a: &Info, b: &Info) -> bool {
    (a.dev_hi, a.dev_lo, a.ino_hi, a.ino_lo) == (b.dev_hi, b.dev_lo, b.ino_hi, b.ino_lo)
}

#[cfg(unix)]
fn kind(t: fs::FileType) -> i64 {
    if t.is_symlink() {
        LINK
    } else if t.is_dir() {
        DIRECTORY
    } else if t.is_file() {
        FILE
    } else {
        OTHER
    }
}

fn nanos(ns: i128) -> i64 {
    ns.clamp(i64::MIN.into(), i64::MAX.into()) as i64
}

fn millis_since_epoch(time: SystemTime) -> f64 {
    // libuv uses floor seconds and a nonnegative nanosecond fraction.
    // Negating a rounded positive sum can differ by one ULP before 1970.
    let (sec, nsec) = match time.duration_since(UNIX_EPOCH) {
        Ok(d) => (d.as_secs() as f64, d.subsec_nanos()),
        Err(e) => {
            let d = e.duration();
            let sec = -i128::from(d.as_secs());
            match d.subsec_nanos() {
                0 => (sec as f64, 0),
                ns => ((sec - 1) as f64, 1_000_000_000 - ns),
            }
        }
    };
    sec * 1e3 + f64::from(nsec) / 1e6
}

fn info(
    kind: i64,
    size: u64,
    time: SystemTime,
    dev: u64,
    ino: u64,
    mode: i64,
    uid: u32,
    times: [i64; 3],
    nlink: u64,
) -> io::Result<Info> {
    let [mtime_ns, ctime_ns, atime_ns] = times;
    let size = if kind == LINK { 0 } else { size };
    Ok(Info {
        kind,
        size: size.try_into().map_err(|_| io::ErrorKind::InvalidData)?,
        mtime_ms: millis_since_epoch(time),
        mode,
        uid: uid.into(),
        mtime_ns,
        ctime_ns,
        atime_ns,
        nlink: nlink.try_into().map_err(|_| io::ErrorKind::InvalidData)?,
        dev_hi: (dev >> 32) as i64,
        dev_lo: dev as u32 as i64,
        ino_hi: (ino >> 32) as i64,
        ino_lo: ino as u32 as i64,
    })
}

thread_local! {
    static OS_ERROR: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
}

/// OS error number (errno, or the Win32 code on Windows) behind the last
/// failure class this thread reported. 0 when that failure had no OS code,
/// such as a refused argument. Read it right after the failing call.
pub fn last_os_error() -> i64 {
    OS_ERROR.get()
}

/// Node's `path.win32.toNamespacedPath`, on every host: the form the calls of
/// this crate hand Windows. path.pruv decides it.
pub fn namespaced(path: &str) -> String {
    path::namespaced(path).into_owned()
}

/// The path to hand the OS: the namespaced form on Windows, the caller's text
/// on other hosts.
fn native(path: &str) -> Cow<'_, str> {
    if cfg!(windows) {
        path::namespaced(path)
    } else {
        Cow::Borrowed(path)
    }
}

pub(crate) fn refuse(err: &mut i64) {
    OS_ERROR.set(0);
    *err = READ_FAILED;
}

fn output<T>(result: io::Result<T>, err: &mut i64) -> Option<T> {
    *err = match &result {
        Ok(_) => 0,
        Err(e) => {
            OS_ERROR.set(e.raw_os_error().map_or(0, i64::from));
            match e.kind() {
                io::ErrorKind::NotFound => NOT_FOUND,
                io::ErrorKind::AlreadyExists => EXISTS,
                // ENOSPC; Windows ERROR_DISK_FULL and ERROR_HANDLE_DISK_FULL.
                io::ErrorKind::StorageFull => NO_SPACE,
                _ => READ_FAILED,
            }
        }
    };
    result.ok()
}

#[cfg(unix)]
fn metadata(m: fs::Metadata) -> io::Result<Info> {
    use std::os::unix::fs::MetadataExt;
    let stamp = |sec: i64, ns: i64| nanos(i128::from(sec) * 1_000_000_000 + i128::from(ns));
    info(
        kind(m.file_type()),
        m.len(),
        m.modified()?,
        m.dev(),
        m.ino(),
        m.mode().into(),
        m.uid(),
        [
            stamp(m.mtime(), m.mtime_nsec()),
            stamp(m.ctime(), m.ctime_nsec()),
            stamp(m.atime(), m.atime_nsec()),
        ],
        m.nlink(),
    )
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawHandle, FromRawHandle},
    };
    use std::sync::{mpsc, OnceLock};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::*;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleExW(
            flags: u32,
            address: *const u16,
            module: *mut *mut std::ffi::c_void,
        ) -> i32;
        fn GetCurrentThreadId() -> u32;
        fn OpenThread(access: u32, inherit: i32, id: u32) -> std::os::windows::io::RawHandle;
        fn CancelSynchronousIo(thread: std::os::windows::io::RawHandle) -> i32;
        fn LoadLibraryExW(
            name: *const u16,
            file: *mut std::ffi::c_void,
            flags: u32,
        ) -> *mut std::ffi::c_void;
        fn GetProcAddress(module: *mut std::ffi::c_void, name: *const u8) -> *const ();
    }

    // FILE_STAT_BASIC_INFORMATION (not in windows-sys 0.61).
    #[repr(C)]
    #[allow(dead_code)]
    struct StatBasic {
        file_id: i64,
        creation: i64,
        access: i64,
        write: i64,
        change: i64,
        allocation: i64,
        end_of_file: i64,
        attributes: u32,
        reparse_tag: u32,
        links: u32,
        device_type: u32,
        device_characteristics: u32,
        reserved: u32,
        volume: i64,
        file_id_128: [u8; 16],
    }

    type ByName = unsafe extern "system" fn(*const u16, i32, *mut std::ffi::c_void, u32) -> i32;

    // GetFileInformationByName exists from Windows 11 24H2; libuv loads it
    // the same way and falls back to a handle query without it.
    fn by_name_api() -> Option<ByName> {
        static API: OnceLock<Option<usize>> = OnceLock::new();
        const SEARCH_SYSTEM32: u32 = 0x800;
        let found = *API.get_or_init(|| {
            let dll: Vec<u16> = "api-ms-win-core-file-l2-1-4.dll\0".encode_utf16().collect();
            // SAFETY: both names are NUL-terminated; the module stays loaded
            // for the process lifetime, so the address remains valid.
            unsafe {
                let module = LoadLibraryExW(dll.as_ptr(), std::ptr::null_mut(), SEARCH_SYSTEM32);
                if module.is_null() {
                    return None;
                }
                let call = GetProcAddress(module, b"GetFileInformationByName\0".as_ptr());
                (!call.is_null()).then_some(call as usize)
            }
        });
        // SAFETY: the address was resolved from the documented export above.
        found.map(|call| unsafe { std::mem::transmute::<usize, ByName>(call) })
    }

    // Handle-free lstat. None: the query is unavailable or failed for a
    // reason a handle query may not share, or the entry is a reparse point.
    pub fn by_name(path: &str) -> Option<io::Result<Info>> {
        const STAT_BASIC_BY_NAME: i32 = 3;
        const FILE_NOT_FOUND: i32 = 2;
        const PATH_NOT_FOUND: i32 = 3;
        let call = by_name_api()?;
        let name = match wide(path) {
            Ok(name) => name,
            Err(e) => return Some(Err(e)),
        };
        let mut data = std::mem::MaybeUninit::<StatBasic>::uninit();
        // SAFETY: name is NUL-terminated and the buffer matches the class.
        if unsafe {
            call(
                name.as_ptr(),
                STAT_BASIC_BY_NAME,
                data.as_mut_ptr().cast(),
                std::mem::size_of::<StatBasic>() as u32,
            )
        } == 0
        {
            let error = io::Error::last_os_error();
            return match error.raw_os_error() {
                Some(FILE_NOT_FOUND | PATH_NOT_FOUND) => Some(Err(error)),
                _ => None,
            };
        }
        // SAFETY: on success the API fills the whole structure.
        let data = unsafe { data.assume_init() };
        if data.attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 || data.write < 0 {
            return None;
        }
        let ticks = data.write as u64;
        let epoch = UNIX_EPOCH - Duration::from_secs(11_644_473_600);
        let modified = epoch.checked_add(Duration::new(
            ticks / 10_000_000,
            (ticks % 10_000_000) as u32 * 100,
        ))?;
        let ns = |ticks: i64| nanos((i128::from(ticks) - 116_444_736_000_000_000) * 100);
        let directory = data.attributes & FILE_ATTRIBUTE_DIRECTORY != 0;
        Some(info(
            super::kind::entry_kind(data.attributes.into(), 0, &[]),
            // Match the handle query: directories report length 0 there.
            if directory { 0 } else { data.end_of_file as u64 },
            modified,
            // dwVolumeSerialNumber is the low 32 bits of the same serial.
            u64::from(data.volume as u32),
            data.file_id as u64,
            if data.attributes & FILE_ATTRIBUTE_READONLY != 0 {
                0o444
            } else {
                0o666
            },
            0,
            [ns(data.write), ns(data.change), ns(data.access)],
            data.links.into(),
        ))
    }

    // Idle -> registered for one synchronous call -> retired. A shared
    // cancellation flag may belong to several workers at the same time.
    pub(super) struct Active<'a> {
        state: &'a StopState,
        id: u32,
    }

    // Process lifetime. Initialize before taking the registry lock so a
    // signalling thread never waits for thread startup, even on first use.
    static WAKE: OnceLock<Option<mpsc::Sender<Arc<StopState>>>> = OnceLock::new();
    #[cfg(test)]
    static STARTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    /// Keep the image that holds `code` mapped for the life of the process.
    pub(super) fn pin(code: *const ()) -> bool {
        const FROM_ADDRESS: u32 = 4;
        const PIN: u32 = 1;
        let mut module = std::ptr::null_mut();
        // SAFETY: FROM_ADDRESS treats this code address as an address, not
        // a string. The output slot is writable. A pin is process-lifetime.
        unsafe { GetModuleHandleExW(FROM_ADDRESS | PIN, code as *const u16, &mut module) != 0 }
    }

    fn start_helper() -> Option<mpsc::Sender<Arc<StopState>>> {
        // A Node worker can unload its addon while the dispatcher is idle.
        // Keep the containing image mapped for the lifetime of its thread.
        if !pin(dispatch as *const ()) {
            return None;
        }
        let (send, receive) = mpsc::channel();
        std::thread::Builder::new()
            .spawn(move || dispatch(receive))
            .ok()?;
        #[cfg(test)]
        STARTS.fetch_add(1, Ordering::Relaxed);
        Some(send)
    }

    fn dispatch(receive: mpsc::Receiver<Arc<StopState>>) {
        // A worker may be descheduled indefinitely between its last stop
        // check and the OS call. Never sleep through another flag's wake.
        let mut retries: Vec<(Instant, u64, Arc<StopState>)> = Vec::new();
        loop {
            let message = match retries.iter().map(|r| r.0).min() {
                None => receive
                    .recv()
                    .map_err(|_| mpsc::RecvTimeoutError::Disconnected),
                Some(deadline) => {
                    receive.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                }
            };
            match message {
                Ok(state) => retries.push((Instant::now(), 0, state)),
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            // Service due retries even under a continuous stream of signals.
            let now = Instant::now();
            retries.retain_mut(|(due, delay, state)| {
                if *due > now {
                    return true;
                }
                let Some(next) = state.retry_delay(*delay) else {
                    return false;
                };
                *delay = next;
                *due = Instant::now() + Duration::from_millis(next);
                true
            });
        }
    }

    impl StopState {
        fn workers(&self) -> std::sync::MutexGuard<'_, std::collections::HashSet<u32>> {
            self.active.lock().unwrap_or_else(|e| e.into_inner())
        }

        pub(super) fn register(&self) -> Option<Active<'_>> {
            WAKE.get_or_init(start_helper);
            let mut workers = self.workers();
            if self.set.load(Ordering::Relaxed) {
                return None;
            }
            // SAFETY: no inputs. The worker cannot exit before retiring.
            let id = unsafe { GetCurrentThreadId() };
            workers.insert(id);
            Some(Active { state: self, id })
        }

        pub(super) fn request_wake(self: &Arc<Self>) {
            // A later registration takes this same lock and sees the stop.
            if self.workers().is_empty() {
                return;
            }
            if let Some(Some(sender)) = WAKE.get() {
                if sender.send(Arc::clone(self)).is_ok() {
                    return;
                }
            }
            // Thread creation failed or the receiver is gone.
            let mut delay = 0;
            while let Some(next) = self.retry_delay(delay) {
                std::thread::sleep(Duration::from_millis(next));
                delay = next;
            }
        }

        fn retry_delay(&self, previous: u64) -> Option<u64> {
            use std::os::windows::io::{FromRawHandle, OwnedHandle};
            const THREAD_TERMINATE: u32 = 1;
            const ERROR_NOT_FOUND: i32 = 1168;
            let mut retry = false;
            // SAFETY: no inputs. A synchronous fallback must never wait
            // for the caller to leave its own registration.
            let caller = unsafe { GetCurrentThreadId() };
            // Hold the registration lock through the last OS call. Never
            // save an ID to use after the worker can start another request.
            let workers = self.workers();
            for &id in workers.iter() {
                if id == caller {
                    continue;
                }
                // SAFETY: OpenThread returns null or an owned, non-inherited
                // handle. The registration keeps the thread ID live. A
                // denied open falls back to the flag checks. The signalling thread never closes a file.
                unsafe {
                    let raw = OpenThread(THREAD_TERMINATE, 0, id);
                    if !raw.is_null() {
                        let thread = OwnedHandle::from_raw_handle(raw);
                        if CancelSynchronousIo(thread.as_raw_handle()) == 0
                            && io::Error::last_os_error().raw_os_error() == Some(ERROR_NOT_FOUND)
                        {
                            retry = true;
                        }
                    }
                }
            }
            retry.then(|| (previous * 2).clamp(1, 32))
        }
    }

    impl Drop for Active<'_> {
        fn drop(&mut self) {
            self.state.workers().remove(&self.id);
        }
    }

    #[test]
    fn cancel_reuses_process_helper() {
        for _ in 0..64 {
            let flag = new_cancel(-1);
            let _scope = enter_cancel(&flag);
            let _active = flag.state.register().unwrap();
            flag.cancel();
            flag.cancel();
        }
        assert_eq!(STARTS.load(Ordering::Relaxed), 1);
    }

    #[cfg(test)]
    thread_local! {
        pub(super) static STOP_ON_RETURN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        pub(super) static LAST_OPEN: std::cell::Cell<std::os::windows::io::RawHandle> =
            const { std::cell::Cell::new(std::ptr::null_mut()) };
    }

    #[cfg(test)]
    pub(super) fn wait_pending(id: u32) {
        use std::os::windows::io::{FromRawHandle, OwnedHandle, RawHandle};
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetThreadIOPendingFlag(thread: RawHandle, pending: *mut i32) -> i32;
        }
        const THREAD_QUERY_INFORMATION: u32 = 64;
        let start = std::time::Instant::now();
        // SAFETY: the test keeps this worker registered and its pipe open.
        // The query borrows the owned handle and a writable BOOL.
        unsafe {
            let raw = OpenThread(THREAD_QUERY_INFORMATION, 0, id);
            assert!(!raw.is_null());
            let thread = OwnedHandle::from_raw_handle(raw);
            let mut pending = 0;
            while pending == 0 {
                assert_ne!(
                    GetThreadIOPendingFlag(thread.as_raw_handle(), &mut pending),
                    0
                );
                assert!(start.elapsed().as_secs() < 5);
                std::thread::yield_now();
            }
        }
    }

    pub(super) fn checked<T>(err: &mut i64, call: impl FnOnce() -> io::Result<T>) -> Option<T> {
        match POLL.with_borrow(|slot| attempt(slot.as_deref(), call)) {
            Some(result) => output(result, err),
            None => {
                *err = CANCELLED;
                None
            }
        }
    }

    /// Opens the entry itself: a reparse point is not followed.
    pub fn open(path: &str, access: u32) -> io::Result<File> {
        open_flags(path, access, FILE_FLAG_OPEN_REPARSE_POINT)
    }

    /// Follows links and lets the file system filters serve every other reparse
    /// point, as libuv's open does. Directories open too.
    pub fn open_following(path: &str, access: u32) -> io::Result<File> {
        open_flags(path, access, 0)
    }

    fn open_flags(path: &str, access: u32, flags: u32) -> io::Result<File> {
        let file = OpenOptions::new()
            .access_mode(access)
            .custom_flags(flags | FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)?;
        #[cfg(test)]
        LAST_OPEN.set(file.as_raw_handle());
        Ok(file)
    }

    /// Where `open_read` takes the content from, given the handle on the entry.
    pub enum Content {
        Link,
        Entry(File),
        /// A file under another reparse point (dedup, cloud files) keeps its data
        /// behind a file system filter, which the entry handle bypasses, so the
        /// file is opened again through the filters.
        Filtered(File),
    }

    pub fn content(entry: File) -> io::Result<Content> {
        let tag = tag_info(&entry)?;
        Ok(match handle_kind(&entry, tag.FileAttributes, tag.ReparseTag) {
            super::LINK => Content::Link,
            super::FILE if tag.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 => {
                Content::Filtered(entry)
            }
            _ => Content::Entry(entry),
        })
    }

    // ReOpenFile starts from the open file, not from its path, so a rename or a
    // link put at the path meanwhile is never followed. The identity check
    // refuses a reparse point changed on the file itself into a link to another.
    pub(super) fn reopen_through(entry: &File, access: u32) -> io::Result<File> {
        // SAFETY: the source handle is live; a valid result is a new owned handle.
        let handle = unsafe {
            ReOpenFile(
                entry.as_raw_handle(),
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                FILE_FLAG_BACKUP_SEMANTICS,
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the handle was just returned and nothing else owns it.
        let file = unsafe { File::from_raw_handle(handle) };
        if !super::same_file(&metadata(entry)?, &metadata(&file)?) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(file)
    }

    // Reparse buffer of an open reparse point (empty when the volume refuses it).
    // kind.pruv decides which tags and targets count as links.
    fn handle_kind(file: &File, flags: u32, tag: u32) -> i64 {
        use windows_sys::Win32::System::{Ioctl::FSCTL_GET_REPARSE_POINT, IO::DeviceIoControl};
        let mut data = [0u8; 16 * 1024];
        let mut size = 0u32;
        // SAFETY: synchronous request on a live handle into a buffer of MAXIMUM_REPARSE_DATA_BUFFER_SIZE.
        if flags & FILE_ATTRIBUTE_REPARSE_POINT == 0
            || unsafe {
                DeviceIoControl(
                    file.as_raw_handle(),
                    FSCTL_GET_REPARSE_POINT,
                    std::ptr::null(),
                    0,
                    data.as_mut_ptr().cast(),
                    data.len() as u32,
                    &mut size,
                    std::ptr::null_mut(),
                )
            } == 0
        {
            size = 0;
        }
        super::kind::entry_kind(flags.into(), tag.into(), &data[..size as usize])
    }

    fn tag_info(file: &File) -> io::Result<FILE_ATTRIBUTE_TAG_INFO> {
        let mut tag = FILE_ATTRIBUTE_TAG_INFO::default();
        // SAFETY: the output buffer matches FileAttributeTagInfo and the handle is live.
        if unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileAttributeTagInfo,
                (&mut tag as *mut FILE_ATTRIBUTE_TAG_INFO).cast(),
                std::mem::size_of_val(&tag) as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(tag)
    }

    /// Kind of an open handle (opened with FILE_FLAG_OPEN_REPARSE_POINT).
    pub fn file_kind(file: &File) -> io::Result<i64> {
        let tag = tag_info(file)?;
        Ok(handle_kind(file, tag.FileAttributes, tag.ReparseTag))
    }

    /// Kind from attributes already read (directory listing, symlink_metadata).
    /// Only reparse points open the entry to read their tag.
    pub fn entry_kind(m: &fs::Metadata, path: impl AsRef<std::path::Path>) -> io::Result<i64> {
        let flags = m.file_attributes();
        if flags & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
            return Ok(super::kind::entry_kind(flags.into(), 0, &[]));
        }
        let file = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)?;
        file_kind(&file)
    }

    /// Kind of a listed entry. A reparse point that cannot be opened passes
    /// tag -1 instead of failing the whole listing; kind.pruv decides its kind.
    pub fn listed_kind(m: &fs::Metadata, path: impl AsRef<std::path::Path>) -> i64 {
        let flags = m.file_attributes();
        entry_kind(m, path).unwrap_or_else(|_| super::kind::entry_kind(flags.into(), -1, &[]))
    }

    pub fn metadata(file: &File) -> io::Result<Info> {
        let mut data = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
        // SAFETY: file owns a live handle throughout the call. On success the
        // API initializes every field of the caller-provided output structure.
        let data = unsafe {
            if GetFileInformationByHandle(file.as_raw_handle(), data.as_mut_ptr()) == 0 {
                return Err(io::Error::last_os_error());
            }
            data.assume_init()
        };
        // Keep identity, attributes, length and modification time from the
        // same handle query, including on a path being replaced concurrently.
        let wide = |high: u32, low: u32| (u64::from(high) << 32) | u64::from(low);
        let index = wide(data.nFileIndexHigh, data.nFileIndexLow);
        // FILETIME is measured in 100 ns ticks since 1601, including pre-1970 dates.
        let mut basic = FILE_BASIC_INFO::default();
        // SAFETY: the output buffer matches FileBasicInfo and the handle is live.
        if unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileBasicInfo,
                (&mut basic as *mut FILE_BASIC_INFO).cast(),
                std::mem::size_of_val(&basic) as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        let ns = |ticks: i128| nanos((ticks - 116_444_736_000_000_000) * 100);
        let access = data.ftLastAccessTime;
        let stamp = data.ftLastWriteTime;
        let ticks = wide(stamp.dwHighDateTime, stamp.dwLowDateTime);
        let epoch = UNIX_EPOCH - std::time::Duration::from_secs(11_644_473_600);
        let modified = epoch
            .checked_add(std::time::Duration::new(
                ticks / 10_000_000,
                (ticks % 10_000_000) as u32 * 100,
            ))
            .ok_or(io::ErrorKind::InvalidData)?;
        info(
            if data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                file_kind(file)?
            } else {
                super::kind::entry_kind(data.dwFileAttributes.into(), 0, &[])
            },
            wide(data.nFileSizeHigh, data.nFileSizeLow),
            modified,
            data.dwVolumeSerialNumber.into(),
            index,
            if data.dwFileAttributes & FILE_ATTRIBUTE_READONLY != 0 {
                0o444
            } else {
                0o666
            },
            0,
            [
                ns(ticks.into()),
                ns(basic.ChangeTime.into()),
                ns(wide(access.dwHighDateTime, access.dwLowDateTime).into()),
            ],
            data.nNumberOfLinks.into(),
        )
    }
}

pub fn lstat(path: &str, err: &mut i64) -> Option<Info> {
    let path = &*native(entry_path(path));
    #[cfg(unix)]
    return output(fs::symlink_metadata(path).and_then(metadata), err);
    #[cfg(windows)]
    {
        if let Some(result) = win::checked(err, || Ok(win::by_name(path)))? {
            return output(result, err);
        }
        let file = win::checked(err, || win::open(path, 0))?;
        stat(&file, err)
    }
}

pub fn access(path: &str, mode: i64, err: &mut i64) -> bool {
    if !(0..=7).contains(&mode) {
        refuse(err);
        return false;
    }
    #[cfg(unix)]
    let result = rustix::fs::access(path, rustix::fs::Access::from_bits_retain(mode as _))
        .map_err(io::Error::from);
    #[cfg(windows)]
    let result = fs::metadata(&*native(path)).and_then(|m| {
        if mode & 2 != 0 && !m.is_dir() && m.permissions().readonly() {
            Err(io::ErrorKind::PermissionDenied.into())
        } else {
            Ok(())
        }
    });
    output(result, err).is_some()
}

pub fn stat(file: &File, err: &mut i64) -> Option<Info> {
    #[cfg(unix)]
    return output(file.metadata().and_then(metadata), err);
    #[cfg(windows)]
    win::checked(err, || win::metadata(file))
}

pub fn open_read(path: &str, err: &mut i64) -> Option<File> {
    open_entry(path, false, err)
}

/// Opens the existing file at `path` for reading and writing, keeping its
/// content; a final link is refused with `IS_LINK`, as by `open_read`, and so
/// is a folder (class 2). Nothing is created.
pub fn open_update(path: &str, err: &mut i64) -> Option<WriteFile> {
    open_entry(path, true, err).map(|file| WriteFile(file, false))
}

/// The entry at `path` itself, for reading and, with `update`, also writing.
fn open_entry(path: &str, update: bool, err: &mut i64) -> Option<File> {
    let path = &*native(entry_path(path));
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // Raw ABI values in order: O_NOFOLLOW, O_NONBLOCK, ELOOP.
        // O_NONBLOCK avoids waiting for a writer on a substituted FIFO.
        const OPEN_ABI: (i32, i32, i32) = if cfg!(all(
            target_os = "macos",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )) {
            (0x100, 0x4, 62)
        } else if cfg!(all(
            target_os = "linux",
            any(target_arch = "arm", target_arch = "aarch64")
        )) {
            (0x8000, 0x800, 40)
        } else if cfg!(all(
            target_os = "linux",
            any(
                target_arch = "x86",
                target_arch = "x86_64",
                target_arch = "riscv64"
            )
        )) {
            (0x20000, 0x800, 40)
        } else {
            panic!("pruv_fs needs verified open flags for this Unix ABI")
        };
        let (no_follow, non_block, eloop) = OPEN_ABI;
        let result = OpenOptions::new()
            .read(true)
            .write(update)
            .custom_flags(no_follow | non_block)
            .open(path);
        if let Err(e) = &result {
            // An intermediate loop also reports ELOOP. Only classify a
            // confirmed final link as refused. Never reopen the path.
            if e.raw_os_error() == Some(eloop)
                && fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink())
            {
                OS_ERROR.set(i64::from(eloop));
                *err = IS_LINK;
                return None;
            }
        }
        output(result, err)
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::{FILE_GENERIC_READ, FILE_GENERIC_WRITE};
        let access = FILE_GENERIC_READ | if update { FILE_GENERIC_WRITE } else { 0 };
        let entry = win::checked(err, || win::open(path, access))?;
        let file = match win::checked(err, || win::content(entry))? {
            win::Content::Link => {
                OS_ERROR.set(0);
                *err = IS_LINK;
                None
            }
            win::Content::Entry(file) => Some(file),
            // Its own call, so a cancel also stops a filter that is slow to answer.
            win::Content::Filtered(entry) => {
                win::checked(err, || win::reopen_through(&entry, access))
            }
        }?;
        // Windows opens folders with write access too; Unix refuses them.
        if update && output(file.metadata(), err)?.is_dir() {
            refuse(err);
            return None;
        }
        Some(file)
    }
}

/// Read open that follows links, as Node's `fs.openSync(path, 'r')` does.
pub fn open_read_follow(path: &str, err: &mut i64) -> Option<File> {
    let path = &*native(path);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // As in open_read, never wait for the writer of a FIFO.
        let non_block = rustix::fs::OFlags::NONBLOCK.bits() as i32;
        let result = OpenOptions::new()
            .read(true)
            .custom_flags(non_block)
            .open(path);
        output(result, err)
    }
    #[cfg(windows)]
    {
        let access = windows_sys::Win32::Storage::FileSystem::FILE_GENERIC_READ;
        win::checked(err, || win::open_following(path, access))
    }
}

pub fn close(file: File) {
    drop(file);
}

pub fn pread(file: &mut File, offset: i64, len: i64, err: &mut i64) -> Option<Vec<u8>> {
    if offset < 0 || !(0..=1 << 40).contains(&len) {
        refuse(err);
        return None;
    }
    positioned(file, err, |file, err| read_bytes(file, offset, len, err))
}

/// Limit each scoped read so the owner regains control between chunks.
/// Only a successful zero on a nonempty buffer means EOF. On cancellation
/// discard the buffer and close the private file.
#[inline]
pub fn read_next(file: &mut File, buf: &mut [u8], err: &mut i64) -> i64 {
    read_chunk(file, buf, err)
}

#[inline]
fn read_chunk(file: &mut impl io::Read, buf: &mut [u8], err: &mut i64) -> i64 {
    // Select the slice and the polling policy once. Only the OS operation
    // and its cancellation checks need to repeat after an interruption.
    POLL.with_borrow(|slot| match slot.as_deref() {
        None => read_retry(err, || Some(file.read(buf))),
        Some(state) => {
            let count = buf.len().min(192 * 1024);
            let chunk = &mut buf[..count];
            read_retry(err, || attempt(Some(state), || file.read(chunk)))
        }
    })
}

#[inline]
fn read_retry(err: &mut i64, mut read: impl FnMut() -> Option<io::Result<usize>>) -> i64 {
    loop {
        match read() {
            Some(Ok(n)) => {
                *err = 0;
                return n as i64;
            }
            Some(Err(e)) if e.kind() == io::ErrorKind::Interrupted => continue,
            Some(error) => return output(error, err).unwrap_or(0) as i64,
            None => {
                *err = CANCELLED;
                return 0;
            }
        }
    }
}

// Only wrap the individual operation. Retire before releasing a returned
// File, invoking user code, retrying or returning the worker to its pool.
#[inline]
fn attempt<T>(state: Option<&StopState>, call: impl FnOnce() -> T) -> Option<T> {
    let Some(state) = state else {
        return Some(call());
    };
    #[cfg(windows)]
    let active = state.register()?;
    if state.set.load(Ordering::Relaxed) {
        return None;
    }
    let value = call();
    #[cfg(all(test, windows))]
    win::STOP_ON_RETURN.with(|step| {
        if let Some(remaining) = step.get().checked_sub(1) {
            step.set(remaining);
            if remaining == 0 {
                state.set.store(true, Ordering::Relaxed);
            }
        }
    });
    let stopped = state.set.load(Ordering::Relaxed);
    #[cfg(windows)]
    drop(active);
    (!stopped).then_some(value)
}

/// Read one prefix without changing the caller's cursor or allocating.
/// A short read (including EOF) succeeds. Check err before using the buffer.
#[inline]
pub fn pread_into(file: &mut File, offset: i64, buf: &mut [u8], count: i64, err: &mut i64) -> i64 {
    if offset < 0 || !(0..=1 << 40).contains(&count) || count as u64 > buf.len() as u64 {
        refuse(err);
        return 0;
    }
    *err = 0;
    if count == 0 {
        return 0;
    }
    positioned(file, err, |file, err| {
        read_at(file, &mut buf[..count as usize], offset as u64, err)
    })
    .unwrap_or(0) as i64
}

#[inline]
fn positioned<T>(
    file: &mut File,
    err: &mut i64,
    read: impl FnOnce(&File, &mut i64) -> Option<T>,
) -> Option<T> {
    #[cfg(windows)]
    {
        // Windows positioned reads and writes move the handle's cursor. Pruv
        // lends the handle exclusively, including the restore on failure.
        use std::io::{Seek, SeekFrom};
        let saved = output(file.stream_position(), err)?;
        let result = read(file, err);
        if file.seek(SeekFrom::Start(saved)).is_err() {
            // Keep the class of a transfer that already failed, such as a full disk.
            if *err == 0 {
                refuse(err);
            }
            return None;
        }
        result
    }
    #[cfg(unix)]
    read(file, err)
}

#[inline]
fn read_at(file: &File, buf: &mut [u8], position: u64, err: &mut i64) -> Option<usize> {
    loop {
        #[cfg(unix)]
        let read = std::os::unix::fs::FileExt::read_at(file, buf, position);
        #[cfg(windows)]
        let read = std::os::windows::fs::FileExt::seek_read(file, buf, position);
        match read {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            other => return output(other, err),
        }
    }
}

/// Reads at most `count` bytes into the spare capacity. On Unix the bytes are
/// not zeroed first (a large zeroed allocation costs a page clear on macOS).
fn read_at_spare(file: &File, bytes: &mut Vec<u8>, count: usize, position: u64, err: &mut i64) -> Option<usize> {
    let start = bytes.len();
    #[cfg(unix)]
    {
        let result = rustix::io::retry_on_intr(|| rustix::io::pread(file, rustix::buffer::spare_capacity(bytes), position));
        let n = output(result.map_err(io::Error::from), err)?;
        bytes.truncate(start + n.min(count));
        Some(n.min(count))
    }
    #[cfg(windows)]
    {
        bytes.resize(start + count, 0);
        let n = read_at(file, &mut bytes[start..], position, err);
        bytes.truncate(start + n.unwrap_or(0));
        n
    }
}

fn read_bytes(file: &File, offset: i64, len: i64, err: &mut i64) -> Option<Vec<u8>> {
    *err = 0;
    let mut bytes = Vec::new();
    // A large requested length need not imply a large file. Grow on demand
    // and stop at the first short read, including EOF.
    while bytes.len() < len as usize {
        let start = bytes.len();
        let count = (len as usize - start).min(8 * 1024 * 1024);
        if bytes.try_reserve_exact(count).is_err() {
            refuse(err);
            return None;
        }
        let position = offset as u64 + start as u64;
        let n = read_at_spare(file, &mut bytes, count, position, err)?;
        if n < count {
            bytes.truncate(start + n);
            break;
        }
    }
    Some(bytes)
}

fn utf8(name: std::ffi::OsString) -> io::Result<String> {
    name.into_string()
        .map_err(|_| io::ErrorKind::InvalidData.into())
}

pub fn realpath(path: &str, err: &mut i64) -> String {
    canonical_text(fs::canonicalize(&*native(path)), err)
}

/// The path with every symbolic link replaced by its target and every other
/// component spelled as given, as Node's `fs.realpathSync` returns it (not
/// `.native`). `realpath` gives the spelling the file system records instead.
/// The walk is in ../realpath.pruv.
pub fn realpath_spelled(path: &str, err: &mut i64) -> String {
    let (out, code) = spelled::spelled(path);
    *err = code;
    out
}

/// The path the OS records now for the open file, in the form of `realpath`.
/// The caller decides what that path must be.
pub fn opened_path(file: &File, err: &mut i64) -> String {
    canonical_text(handle_path(file), err)
}

fn canonical_text(found: io::Result<PathBuf>, err: &mut i64) -> String {
    let result = found.and_then(|p| utf8(p.into_os_string()));
    let resolved = output(result, err).unwrap_or_default();
    path::canonical(cfg!(windows), resolved)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn handle_path(file: &File) -> io::Result<PathBuf> {
    use std::os::fd::AsRawFd;
    fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))
}

#[cfg(target_vendor = "apple")]
fn handle_path(file: &File) -> io::Result<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let path = rustix::fs::getpath(file)?;
    Ok(std::ffi::OsString::from_vec(path.into_bytes()).into())
}

#[cfg(windows)]
fn handle_path(file: &File) -> io::Result<PathBuf> {
    use std::os::windows::{ffi::OsStringExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;
    let mut buf = vec![0u16; 512];
    loop {
        // SAFETY: the handle is open and the buffer holds `buf.len()` units.
        // Flags 0 are FILE_NAME_NORMALIZED | VOLUME_NAME_DOS.
        let n = unsafe {
            GetFinalPathNameByHandleW(file.as_raw_handle(), buf.as_mut_ptr(), buf.len() as u32, 0)
        } as usize;
        if n == 0 {
            return Err(io::Error::last_os_error());
        }
        if n < buf.len() {
            return Ok(std::ffi::OsString::from_wide(&buf[..n]).into());
        }
        buf.resize(n + 1, 0);
    }
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    target_vendor = "apple",
    windows
)))]
fn handle_path(_: &File) -> io::Result<PathBuf> {
    Err(io::ErrorKind::Unsupported.into())
}

pub fn readdir(path: &str, err: &mut i64) -> Vec<Entry> {
    read_entries(path, || false, err, |_| {})
}

pub fn readdir_cancel(path: &str, flag: &Cancel, err: &mut i64) -> Vec<Entry> {
    readdir_cancel_checked(path, flag, err, |_| {})
}

/// Run the generated representation guard before collecting each entry.
pub fn readdir_cancel_checked(
    path: &str,
    flag: &Cancel,
    err: &mut i64,
    check: impl Fn(&Entry),
) -> Vec<Entry> {
    read_entries(path, || cancelled(flag), err, check)
}

fn read_entries(
    path: &str,
    stopped: impl Fn() -> bool,
    err: &mut i64,
    check: impl Fn(&Entry),
) -> Vec<Entry> {
    let result = fs::read_dir(&*native(path)).and_then(|dir| {
        dir.map(|item| {
            if stopped() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let entry = listed_entry(item?)?;
            check(&entry);
            Ok(entry)
        })
        .collect()
    });
    output(result, err).unwrap_or_default()
}

fn listed_entry(e: fs::DirEntry) -> io::Result<Entry> {
    #[cfg(unix)]
    let kind = kind(e.file_type()?);
    #[cfg(windows)]
    let kind = win::listed_kind(&e.metadata()?, e.path());
    // Node replaces invalid sequences with U+FFFD, so callers that
    // match exact names skip such entries instead of failing the scan.
    Ok(Entry {
        name: e.file_name().to_string_lossy().into_owned(),
        kind,
    })
}

pub fn mkdir(path: &str, recursive: bool, err: &mut i64) {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    output(builder.recursive(recursive).create(&*native(path)), err);
}

/// Node's mkdir(path, { mode }): the mode goes through the process umask like
/// mkdir(2). Windows has no POSIX mode, so it is checked but not applied.
pub fn mkdir_mode(path: &str, recursive: bool, mode: i64, err: &mut i64) {
    if !(0..=0o7777).contains(&mode) {
        output::<()>(Err(io::ErrorKind::InvalidInput.into()), err);
        return;
    }
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, mode as u32);
    output(builder.recursive(recursive).create(&*native(path)), err);
}

/// A second name for an existing file (link(2), CreateHardLinkW).
pub fn hardlink(target: &str, path: &str, err: &mut i64) {
    let (target, path) = (native(entry_path(target)), native(entry_path(path)));
    output(fs::hard_link(&*target, &*path), err);
}

/// A file open for writing. The flag marks a handle of `create_append_mode`.
pub struct WriteFile(File, bool);

pub fn create_new(path: &str, err: &mut i64) -> Option<WriteFile> {
    create_new_mode(path, 0o600, err)
}

/// create_new with requested Unix permission bits (0 through 07777), subject to umask.
pub fn create_new_mode(path: &str, mode: i64, err: &mut i64) -> Option<WriteFile> {
    let mut options = write_options(mode, err)?;
    let path = &*native(path);
    let result = options.create_new(true).open(path);
    // Windows denies access, not "exists", when the name is a directory or a directory link.
    #[cfg(windows)]
    let result = result.map_err(|e| {
        if e.kind() == io::ErrorKind::PermissionDenied && fs::symlink_metadata(path).is_ok() {
            io::ErrorKind::AlreadyExists.into()
        } else {
            e
        }
    });
    output(result, err).map(|file| WriteFile(file, false))
}

/// Creates `path` or truncates the existing file, as Node's `writeFile` opens
/// it. An existing file keeps its mode and identity; a final link is followed.
pub fn create_truncate_mode(path: &str, mode: i64, err: &mut i64) -> Option<WriteFile> {
    let mut options = write_options(mode, err)?;
    let result = options.create(true).truncate(true).open(&*native(path));
    output(result, err).map(|file| WriteFile(file, false))
}

/// Creates `path` or opens the existing file so that every write goes to its
/// current end, as Node's `appendFile` opens it. An existing file keeps its
/// content, mode and identity; a final link is followed.
pub fn create_append_mode(path: &str, mode: i64, err: &mut i64) -> Option<WriteFile> {
    let mut options = write_options(mode, err)?;
    let result = options.create(true).append(true).open(&*native(path));
    output(result, err).map(|file| WriteFile(file, true))
}

/// Write access, with `mode` for a file the open creates (Unix).
fn write_options(mode: i64, err: &mut i64) -> Option<OpenOptions> {
    if !(0..=0o7777).contains(&mode) {
        output::<()>(Err(io::ErrorKind::InvalidInput.into()), err);
        return None;
    }
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, mode as u32);
    options.write(true);
    Some(options)
}

pub fn write_all(file: &mut WriteFile, bytes: &[u8], err: &mut i64) {
    use io::Write;
    output(file.0.write_all(bytes), err);
}

/// Writes the whole slice at `offset` and leaves the position `write_all`
/// continues from unchanged. Writing past the end grows the file and the gap
/// reads as zeros. An empty slice writes nothing. An append handle is refused:
/// its writes cannot be placed.
pub fn write_at(file: &mut WriteFile, offset: i64, bytes: &[u8], err: &mut i64) {
    if offset < 0 || file.1 {
        refuse(err);
        return;
    }
    positioned(&mut file.0, err, |file, err| {
        #[cfg(unix)]
        let result = std::os::unix::fs::FileExt::write_all_at(file, bytes, offset as u64);
        // seek_write can write a part only, so seek once and let write_all loop.
        #[cfg(windows)]
        let result = {
            use io::{Seek, SeekFrom, Write};
            let mut file = file;
            file.seek(SeekFrom::Start(offset as u64))
                .and_then(|_| file.write_all(bytes))
        };
        output(result, err)
    });
}

/// `stat` of a file open for writing.
pub fn stat_write(file: &WriteFile, err: &mut i64) -> Option<Info> {
    stat(&file.0, err)
}

/// `pread_into` on a file open for reading and writing (`open_update`). The
/// handles of the `create_*` functions cannot read: class 2.
#[inline]
pub fn pread_into_write(
    file: &mut WriteFile,
    offset: i64,
    buf: &mut [u8],
    count: i64,
    err: &mut i64,
) -> i64 {
    pread_into(&mut file.0, offset, buf, count, err)
}

/// Cuts or grows the file to `len` bytes, new bytes reading as zeros, and
/// leaves the position `write_all` continues from unchanged. An append handle
/// is refused, as by `write_at`.
pub fn set_len(file: &mut WriteFile, len: i64, err: &mut i64) {
    if len < 0 || file.1 {
        refuse(err);
        return;
    }
    output(file.0.set_len(len as u64), err);
}

pub fn close_write(file: WriteFile, err: &mut i64) {
    #[cfg(unix)]
    let result = {
        use std::os::fd::IntoRawFd;
        // SAFETY: We own the descriptor and close it exactly once, even on EINTR.
        unsafe { rustix::io::try_close(file.0.into_raw_fd()) }.map_err(io::Error::from)
    };
    #[cfg(windows)]
    let result = {
        use std::os::windows::io::IntoRawHandle;
        use windows_sys::Win32::Foundation::CloseHandle;
        // SAFETY: The file transfers sole ownership of its handle to this call.
        if unsafe { CloseHandle(file.0.into_raw_handle()) } == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    };
    #[cfg(not(any(unix, windows)))]
    let result = {
        drop(file);
        Ok(())
    };
    output(result, err);
}

/// Cancellation shared with the host. Any thread may call `cancel`. A positive
/// count from `new_cancel` lets that many checks pass before the flag sets
/// itself, so fixtures can stop at a fixed point. Only the worker counts checks.
pub struct Cancel {
    state: Arc<StopState>,
    remaining: Option<AtomicI64>,
}

struct StopState {
    set: AtomicBool,
    #[cfg(any(unix, windows))]
    wake: std::sync::OnceLock<Wake>,
    #[cfg(windows)]
    active: std::sync::Mutex<std::collections::HashSet<u32>>,
}

#[cfg(any(unix, windows))]
struct Wake {
    signalled: std::sync::Once,
    #[cfg(unix)]
    pipe: (io::PipeReader, io::PipeWriter),
    #[cfg(windows)]
    event: std::os::windows::io::OwnedHandle,
}

#[cfg(any(unix, windows))]
impl Wake {
    fn new() -> io::Result<Self> {
        #[cfg(unix)]
        {
            use rustix::fs::{fcntl_getfl, fcntl_setfl, OFlags};
            use std::os::fd::AsFd;
            // std creates both ends close-on-exec.
            let pipe = io::pipe()?;
            for fd in [pipe.0.as_fd(), pipe.1.as_fd()] {
                fcntl_setfl(fd, fcntl_getfl(fd)? | OFlags::NONBLOCK)?;
            }
            Ok(Self {
                signalled: std::sync::Once::new(),
                pipe,
            })
        }
        #[cfg(windows)]
        {
            use std::os::windows::io::FromRawHandle;
            use windows_sys::Win32::System::Threading::CreateEventW;
            // SAFETY: unnamed, non-inheritable manual-reset event, initially clear.
            let raw = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
            if raw.is_null() {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: the newly created handle has no other owner.
            let event = unsafe { std::os::windows::io::OwnedHandle::from_raw_handle(raw) };
            Ok(Self {
                signalled: std::sync::Once::new(),
                event,
            })
        }
    }

    fn signal(&self) {
        self.signalled.call_once(|| {
            #[cfg(unix)]
            {
                // Both ends are live and the empty pipe has room for one byte.
                rustix::io::retry_on_intr(|| rustix::io::write(&self.pipe.1, &[1]))
                    .expect("signal cancellation pipe");
            }
            #[cfg(windows)]
            {
                use std::os::windows::io::AsRawHandle;
                use windows_sys::Win32::System::Threading::SetEvent;
                // SAFETY: the owned event stays live throughout this call.
                assert_ne!(unsafe { SetEvent(self.event.as_raw_handle()) }, 0);
            }
        });
    }
}

impl Cancel {
    pub fn cancel(&self) {
        if !self.state.set.swap(true, Ordering::AcqRel) {
            #[cfg(any(unix, windows))]
            if let Some(wake) = self.state.wake.get() {
                wake.signal();
            }
            #[cfg(windows)]
            self.state.request_wake();
        }
    }

    #[cfg(any(unix, windows))]
    fn wake(&self) -> io::Result<&Wake> {
        let slot = &self.state.wake;
        if slot.get().is_none() {
            // A concurrent winner owns the shared handles. Drop any losing pair.
            let _ = slot.set(Wake::new()?);
        }
        let wake = slot.get().unwrap();
        // Publish the slot via the same atomic RMW that cancel uses. Either
        // cancel acquires the publication or we observe cancellation here.
        if self.state.set.fetch_or(false, Ordering::AcqRel) {
            wake.signal();
        }
        Ok(wake)
    }
}

/// Borrow until flag drops. Poll for readability only. Never read or close it.
#[cfg(unix)]
pub fn cancel_wake_fd(flag: &Cancel) -> io::Result<std::os::fd::RawFd> {
    use std::os::fd::AsRawFd;
    Ok(flag.wake()?.pipe.0.as_raw_fd())
}

/// Borrow until flag drops. Wait only. Never reset or close the event.
#[cfg(windows)]
pub fn cancel_wake_handle(flag: &Cancel) -> io::Result<std::os::windows::io::RawHandle> {
    use std::os::windows::io::AsRawHandle;
    Ok(flag.wake()?.event.as_raw_handle())
}

/// Which flag a handle refers to: equal for all handles of one flag, and not
/// reused while any of them lives.
pub fn cancel_id(flag: &Cancel) -> i64 {
    Arc::as_ptr(&flag.state) as usize as i64
}

/// A second handle to the same flag that a runtime object can keep. It never
/// counts checks, so only the original handle moves a fixture count.
pub fn share_cancel(flag: &Cancel) -> Cancel {
    Cancel {
        state: flag.state.clone(),
        remaining: None,
    }
}

/// Start a TCP connection without waiting for it. The stream is non-blocking
/// and the attempt may still be running: wait until it is writable, then read
/// `take_error` (on Windows, the connect event's error).
#[cfg(unix)]
pub fn connect_start(addr: &std::net::SocketAddr) -> io::Result<std::net::TcpStream> {
    use rustix::net::{AddressFamily, SocketType};
    let family = if addr.is_ipv4() {
        AddressFamily::INET
    } else {
        AddressFamily::INET6
    };
    #[cfg(not(target_vendor = "apple"))]
    let socket = rustix::net::socket_with(
        family,
        SocketType::STREAM,
        rustix::net::SocketFlags::CLOEXEC,
        None,
    )?;
    #[cfg(target_vendor = "apple")]
    let socket = {
        let socket = rustix::net::socket(family, SocketType::STREAM, None)?;
        rustix::io::fcntl_setfd(&socket, rustix::io::FdFlags::CLOEXEC)?;
        rustix::net::sockopt::set_socket_nosigpipe(&socket, true)?;
        socket
    };
    let stream = std::net::TcpStream::from(socket);
    stream.set_nonblocking(true)?;
    match rustix::net::connect(&stream, addr) {
        Ok(()) | Err(rustix::io::Errno::INPROGRESS) | Err(rustix::io::Errno::INTR) => Ok(stream),
        Err(error) => Err(error.into()),
    }
}

/// Windows reports a finished connect only to an event selected before the
/// call, so `event` and its `interest` mask are taken here.
#[cfg(windows)]
pub fn connect_start(
    addr: &std::net::SocketAddr,
    event: std::os::windows::io::RawHandle,
    interest: i32,
) -> io::Result<std::net::TcpStream> {
    use std::os::windows::io::{AsRawSocket, FromRawSocket};
    use windows_sys::Win32::Networking::WinSock as ws;
    static STARTUP: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    // SAFETY: WSADATA is plain output storage; the process keeps this reference.
    let started = *STARTUP.get_or_init(|| unsafe {
        let mut data: ws::WSADATA = std::mem::zeroed();
        ws::WSAStartup(0x202, &mut data)
    });
    if started != 0 {
        return Err(io::Error::from_raw_os_error(started));
    }
    let family = if addr.is_ipv4() {
        ws::AF_INET
    } else {
        ws::AF_INET6
    };
    // SAFETY: no protocol info is passed; the handle is checked before use.
    let raw = unsafe {
        ws::WSASocketW(
            i32::from(family),
            ws::SOCK_STREAM,
            ws::IPPROTO_TCP,
            std::ptr::null(),
            0,
            ws::WSA_FLAG_OVERLAPPED | ws::WSA_FLAG_NO_HANDLE_INHERIT,
        )
    };
    if raw == ws::INVALID_SOCKET {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the new socket has no other owner.
    let stream = unsafe { std::net::TcpStream::from_raw_socket(raw as _) };
    let socket = stream.as_raw_socket() as ws::SOCKET;
    // SAFETY: both handles are live; selecting also makes the socket non-blocking.
    if unsafe { ws::WSAEventSelect(socket, event as _, interest) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: each address is a complete local value of the passed length.
    let status = unsafe {
        match addr {
            std::net::SocketAddr::V4(addr) => {
                let mut raw: ws::SOCKADDR_IN = std::mem::zeroed();
                raw.sin_family = ws::AF_INET;
                raw.sin_port = addr.port().to_be();
                raw.sin_addr.S_un.S_addr = u32::from_ne_bytes(addr.ip().octets());
                ws::connect(
                    socket,
                    (&raw as *const ws::SOCKADDR_IN).cast(),
                    std::mem::size_of_val(&raw) as i32,
                )
            }
            std::net::SocketAddr::V6(addr) => {
                let mut raw: ws::SOCKADDR_IN6 = std::mem::zeroed();
                raw.sin6_family = ws::AF_INET6;
                raw.sin6_port = addr.port().to_be();
                raw.sin6_flowinfo = addr.flowinfo();
                raw.sin6_addr.u.Byte = addr.ip().octets();
                raw.Anonymous.sin6_scope_id = addr.scope_id();
                ws::connect(
                    socket,
                    (&raw as *const ws::SOCKADDR_IN6).cast(),
                    std::mem::size_of_val(&raw) as i32,
                )
            }
        }
    };
    // SAFETY: reads this thread's last socket error.
    if status != 0 && unsafe { ws::WSAGetLastError() } != ws::WSAEWOULDBLOCK {
        return Err(io::Error::last_os_error());
    }
    Ok(stream)
}

/// Keep the image that holds `code` mapped for the life of the process. A
/// Node worker can unload its addon while a thread of it still runs there.
#[cfg(windows)]
pub fn pin_code(code: *const ()) -> bool {
    win::pin(code)
}

/// Negative never trips by itself, zero starts cancelled.
pub fn new_cancel(after: i64) -> Cancel {
    Cancel {
        state: Arc::new(StopState {
            set: AtomicBool::new(after == 0),
            #[cfg(any(unix, windows))]
            wake: std::sync::OnceLock::new(),
            #[cfg(windows)]
            active: std::sync::Mutex::default(),
        }),
        remaining: (after > 0).then(|| AtomicI64::new(after)),
    }
}

#[inline]
pub fn cancelled(flag: &Cancel) -> bool {
    if flag.state.set.load(Ordering::Relaxed) {
        return true;
    }
    // Normal workers only load the shared stop bit. Counts are for fixtures.
    let Some(remaining) = &flag.remaining else {
        return false;
    };
    if remaining
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |left| {
            (left > 0).then(|| left - 1)
        })
        .is_ok()
    {
        false
    } else {
        flag.cancel();
        true
    }
}

// Synchronous parsers may only accept a plain polling function. Keep the
// active flag local to this worker and restore the outer call even on unwind.
thread_local! {
    static POLL: std::cell::RefCell<Option<Arc<StopState>>> = const { std::cell::RefCell::new(None) };
}

#[must_use]
pub struct CancelScope {
    previous: Option<Arc<StopState>>,
    thread_bound: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl Drop for CancelScope {
    fn drop(&mut self) {
        POLL.replace(self.previous.take());
    }
}

/// Enter and leave scopes in stack order on the calling thread.
pub fn enter_cancel(flag: &Cancel) -> CancelScope {
    CancelScope {
        previous: POLL.replace(Some(flag.state.clone())),
        thread_bound: std::marker::PhantomData,
    }
}

pub fn leave_cancel(scope: CancelScope) {
    drop(scope);
}

/// Observe the external flag without consuming a deterministic check.
pub fn interrupted() -> bool {
    POLL.with_borrow(|slot| {
        slot.as_ref()
            .is_some_and(|state| state.set.load(Ordering::Relaxed))
    })
}

pub fn copy_stream(input: &mut File, dest: &mut WriteFile, cancel: &Cancel, err: &mut i64) {
    copy_with_cancel(input, dest, || cancelled(cancel), err);
}

pub fn copy_with_cancel(
    input: &mut File,
    dest: &mut WriteFile,
    mut cancelled: impl FnMut() -> bool,
    err: &mut i64,
) {
    use io::Read;
    let mut buf = [0; 64 * 1024];
    loop {
        if cancelled() {
            *err = CANCELLED;
            return;
        }
        let n = match input.read(&mut buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => match output(result, err) {
                None | Some(0) => return,
                Some(n) => n,
            },
        };
        write_all(dest, &buf[..n], err);
        if *err != 0 {
            return;
        }
    }
}

#[cfg(windows)]
fn wide(path: &str) -> io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    if path.contains('\0') {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(std::ffi::OsStr::new(path)
        .encode_wide()
        .chain([0])
        .collect())
}

#[cfg(windows)]
fn move_file(from: &str, to: &str, flags: u32) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let from = wide(from)?;
    let to = wide(to)?;
    // SAFETY: both buffers are NUL-terminated and live through the call.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), flags) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn rename_exclusive(from: &str, to: &str, err: &mut i64) {
    #[cfg(unix)]
    {
        use rustix::fs::{renameat_with, RenameFlags, CWD};
        output(
            renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE).map_err(Into::into),
            err,
        );
    }
    #[cfg(windows)]
    output(move_file(&native(from), &native(to), 0), err);
}

/// Plain rename; the source may be a folder. Unix is rename(2), which replaces
/// an empty folder, or a file when the source is one. Windows replaces nothing:
/// its replacing move would let a folder overwrite a file.
pub fn rename(from: &str, to: &str, err: &mut i64) {
    #[cfg(unix)]
    output(fs::rename(from, to), err);
    #[cfg(windows)]
    output(move_file(&native(from), &native(to), 0), err);
}

/// Atomically replaces `to` with `from` on the same file system, or creates `to`.
/// An existing directory target is refused (2) instead of being replaced.
pub fn rename_replace(from: &str, to: &str, err: &mut i64) {
    replace_entry(from, to, true, err);
}

/// `rename_replace` that does not ask Windows to flush the move before returning
/// (no MOVEFILE_WRITE_THROUGH). Unix has no such flag: both are rename(2).
pub fn rename_replace_nosync(from: &str, to: &str, err: &mut i64) {
    replace_entry(from, to, false, err);
}

fn replace_entry(from: &str, to: &str, write_through: bool, err: &mut i64) {
    // Only file and link sources: a directory source could replace an empty
    // directory on Unix. A file source over a directory is refused by the OS.
    let (from, to) = (&*native(from), &*native(to));
    let result = match fs::symlink_metadata(from) {
        Ok(m) if m.is_dir() => Err(io::Error::other("source is a directory")),
        _ => replace(from, to, write_through),
    };
    output(result, err);
}

#[cfg(unix)]
fn replace(from: &str, to: &str, _write_through: bool) -> io::Result<()> {
    fs::rename(from, to)
}

#[cfg(windows)]
fn replace(from: &str, to: &str, write_through: bool) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };
    let flush = if write_through {
        MOVEFILE_WRITE_THROUGH
    } else {
        0
    };
    move_file(from, to, MOVEFILE_REPLACE_EXISTING | flush)
}

/// `sync_all`, which asks Apple systems for F_FULLFSYNC. macOS volumes such as SMB do not support it.
fn flush(file: &File) -> io::Result<()> {
    let synced = file.sync_all();
    #[cfg(target_os = "macos")]
    if matches!(&synced, Err(error) if unsupported(error)) {
        return flush_weaker(file);
    }
    synced
}

#[cfg(target_os = "macos")]
fn unsupported(error: &io::Error) -> bool {
    use rustix::io::Errno;
    [Errno::NOTSUP, Errno::OPNOTSUPP, Errno::NOTTY, Errno::INVAL]
        .iter()
        .any(|code| error.raw_os_error() == Some(code.raw_os_error()))
}

/// F_BARRIERFSYNC, else fsync, in libuv's order. A failure that is not "unsupported" stands.
#[cfg(target_os = "macos")]
fn flush_weaker(file: &File) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    unsafe extern "C" {
        fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    }
    const F_BARRIERFSYNC: i32 = 85;
    // SAFETY: the command takes no argument and `file` keeps the descriptor open.
    if unsafe { fcntl(file.as_raw_fd(), F_BARRIERFSYNC) } == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    if !unsupported(&error) {
        return Err(error);
    }
    rustix::fs::fsync(file).map_err(io::Error::from)
}

/// Flushes the file's data and metadata to storage.
pub fn sync_file(file: &mut WriteFile, err: &mut i64) {
    output(flush(&file.0), err);
}

/// Flushes a directory entry change (such as a rename) to storage on Unix.
/// On Windows this only checks that the path exists; directory entry
/// durability is not guaranteed there (see SPEC).
pub fn sync_dir(path: &str, err: &mut i64) {
    #[cfg(unix)]
    output(File::open(path).and_then(|d| flush(&d)), err);
    #[cfg(windows)]
    output(fs::metadata(&*native(path)).map(|_| ()), err);
}

pub fn remove_tree(path: &str, force: bool, err: &mut i64) {
    let path = &*native(entry_path(path));
    let result = fs::symlink_metadata(path).and_then(|m| {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;
            if win::entry_kind(&m, path)? == LINK && m.file_attributes() & FILE_ATTRIBUTE_DIRECTORY != 0 {
                return fs::remove_dir(path);
            }
        }
        if m.is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        }
    });
    output(result, err);
    if force && *err == NOT_FOUND {
        *err = 0;
    }
}

pub fn temp_suffix(err: &mut i64) -> String {
    let mut bytes = [0; 6];
    if getrandom::fill(&mut bytes).is_err() {
        refuse(err);
        return String::new();
    }
    *err = 0;
    let [a, b, c, d, e, f] = bytes;
    format!("{a:02x}{b:02x}{c:02x}{d:02x}{e:02x}{f:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn full_disk_has_its_own_class() {
        // (OS code, class): quota stays an ordinary failure.
        #[cfg(target_os = "linux")]
        let cases = [(28, NO_SPACE), (122, READ_FAILED)];
        #[cfg(target_os = "macos")]
        let cases = [(28, NO_SPACE), (69, READ_FAILED)];
        #[cfg(windows)]
        let cases = [(112, NO_SPACE), (39, NO_SPACE), (1295, READ_FAILED)];
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        for (code, class) in cases {
            let mut err = 0;
            output::<()>(Err(io::Error::from_raw_os_error(code)), &mut err);
            assert_eq!((err, last_os_error()), (class, i64::from(code)));
        }
    }

    // Linux's /dev/full refuses every write with ENOSPC.
    #[cfg(target_os = "linux")]
    #[test]
    fn writes_report_a_full_disk() {
        let open = || WriteFile(OpenOptions::new().write(true).open("/dev/full").unwrap(), false);
        let mut file = open();
        let mut err = 0;
        write_all(&mut file, b"x", &mut err);
        assert_eq!((err, last_os_error()), (NO_SPACE, 28));
        err = 0;
        write_at(&mut file, 0, b"x", &mut err);
        assert_eq!((err, last_os_error()), (NO_SPACE, 28));
        // A failed overwrite of an existing file reports the code too.
        let mut file = create_truncate_mode("/dev/full", 0o600, &mut err).unwrap();
        write_all(&mut file, b"x", &mut err);
        assert_eq!((err, last_os_error()), (NO_SPACE, 28));
        err = 0;
        let mut input = File::open("Cargo.toml").unwrap();
        copy_stream(&mut input, &mut open(), &new_cancel(-1), &mut err);
        assert_eq!((err, last_os_error()), (NO_SPACE, 28));
    }

    #[test]
    fn signed_nanos() {
        assert_eq!(nanos(-1), -1);
        assert_eq!(nanos(i128::MAX), i64::MAX);
        assert_eq!(nanos(i128::MIN), i64::MIN);
    }

    #[test]
    fn before_epoch() {
        let millis = |d| millis_since_epoch(UNIX_EPOCH - d);
        assert_eq!(millis(Duration::from_secs(5)), -5000.0);
        // Windows SystemTime stores 100 ns ticks.
        #[cfg(unix)]
        assert_eq!(millis(Duration::new(4, 666_666_667)), -4666.666667);
        assert_eq!(
            millis(Duration::new(4, 666_666_700)),
            -5000.0 + 333_333_300.0 / 1e6
        );
    }

    #[test]
    fn retry_then_short_read() {
        struct Reader(bool);
        impl io::Read for Reader {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if !self.0 {
                    self.0 = true;
                    return Err(io::ErrorKind::Interrupted.into());
                }
                let n = buf.len().min(65536);
                buf[..n].fill(7);
                Ok(n)
            }
        }
        let mut err = -1;
        let mut buf = vec![0; 256 * 1024];
        let mut reader = Reader(false);
        assert_eq!(read_chunk(&mut reader, &mut buf, &mut err), 65536);
        assert_eq!(err, 0);
        assert_eq!((buf[65535], buf[65536]), (7, 0));
        assert_eq!(read_chunk(&mut reader, &mut buf, &mut err), 65536);
        // A small record needs room for a one-byte growth probe.
        let data = vec![42; 256 * 1024];
        for size in [65536, 65537, buf.len()] {
            let n = read_chunk(&mut data.as_slice(), &mut buf[..size], &mut err);
            assert_eq!((n, err), (size as i64, 0));
            let _scope = enter_cancel(&new_cancel(-1));
            let n = read_chunk(&mut data.as_slice(), &mut buf[..size], &mut err);
            assert_eq!((n, err), (size.min(192 * 1024) as i64, 0));
            assert_eq!(buf[n as usize - 1], 42);
        }
    }

    #[test]
    fn retry_keeps_scope_and_resets_error() {
        struct Reader(usize, usize);
        impl io::Read for Reader {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                assert_eq!(buf.len(), self.0);
                self.1 += 1;
                match self.1 {
                    1 => Err(io::ErrorKind::Interrupted.into()),
                    2 => Err(io::ErrorKind::NotFound.into()),
                    3 => Ok(0),
                    _ => panic!("unexpected retry"),
                }
            }
        }
        let mut buf = vec![0; 256 * 1024];
        for scoped in [false, true] {
            let flag = new_cancel(1);
            let _scope = scoped.then(|| enter_cancel(&flag));
            let mut reader = Reader(if scoped { 192 * 1024 } else { buf.len() }, 0);
            let mut err = -1;
            assert_eq!(read_chunk(&mut reader, &mut buf, &mut err), 0);
            assert_eq!((reader.1, err), (2, NOT_FOUND));
            assert_eq!(read_chunk(&mut reader, &mut buf, &mut err), 0);
            assert_eq!((reader.1, err), (3, 0));
            assert!(!cancelled(&flag));
            assert!(cancelled(&flag));
        }
    }

    #[test]
    fn cancel_during_read() {
        struct Reader<'a>(&'a Cancel, bool);
        impl io::Read for Reader<'_> {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                assert!(!interrupted(), "retried after cancellation");
                self.0.cancel();
                if self.1 {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                buf[0] = 1;
                Ok(1)
            }
        }
        for eintr in [false, true] {
            let flag = new_cancel(-1);
            let _scope = enter_cancel(&flag);
            let mut err = 0;
            let n = read_chunk(&mut Reader(&flag, eintr), &mut [0], &mut err);
            assert!(interrupted());
            assert_eq!((n, err), (0, CANCELLED));
        }
    }

    #[test]
    fn retire_before_discard() {
        let flag = new_cancel(-1);
        let _scope = enter_cancel(&flag);
        struct ResultGuard<'a>(&'a StopState, &'a std::cell::Cell<bool>);
        impl Drop for ResultGuard<'_> {
            fn drop(&mut self) {
                assert!(self.0.set.load(Ordering::Relaxed));
                #[cfg(windows)]
                assert!(self.0.active.lock().unwrap().is_empty());
                self.1.set(true);
            }
        }
        let dropped = std::cell::Cell::new(false);
        let result = attempt(Some(&flag.state), || {
            flag.cancel();
            ResultGuard(&flag.state, &dropped)
        });
        assert!(result.is_none() && dropped.get());
        assert!(attempt(Some(&flag.state), || panic!("started after stop")).is_none());
        let next = new_cancel(-1);
        let nested = enter_cancel(&next);
        assert!(!interrupted());
        assert_eq!(attempt(Some(&next.state), || 7), Some(7));
        leave_cancel(nested);
        assert!(interrupted());
    }

    #[cfg(windows)]
    #[test]
    fn cancel_open_and_query() {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::GetFileInformationByHandle;
        let mut err = -1;
        let path = std::env::temp_dir().join(format!("pruv-stop-{}", temp_suffix(&mut err)));
        fs::write(&path, b"data").unwrap();
        let name = path.to_str().unwrap();
        let expected = lstat(name, &mut err).unwrap();
        // Stop after a real open or the subsequent handle query, before
        // publishing the result, regardless of filesystem or scheduler speed.
        for step in [1, 2] {
            for data in [true, false] {
                // Where Windows can query by name, lstat is that one call and
                // opens no handle: there is no second step and nothing to leak.
                let by_name = !data && win::by_name(name).is_some();
                if by_name && step == 2 {
                    continue;
                }
                let flag = new_cancel(-1);
                let _scope = enter_cancel(&flag);
                win::STOP_ON_RETURN.set(step);
                win::LAST_OPEN.set(std::ptr::null_mut());
                err = -1;
                if data {
                    assert!(open_read(name, &mut err).is_none());
                } else {
                    assert!(lstat(name, &mut err).is_none());
                }
                assert_eq!(err, CANCELLED);
                assert!(flag.state.active.lock().unwrap().is_empty());
                if by_name {
                    assert!(win::LAST_OPEN.get().is_null());
                    continue;
                }
                // An attributes-only handle need not prevent exclusive
                // reopen. If the OS recycled its slot, exclude this file.
                let raw = win::LAST_OPEN.get();
                assert!(!raw.is_null());
                let mut info = std::mem::MaybeUninit::uninit();
                // SAFETY: the OS validates the handle value. Never assume
                // ownership of it. Only read the output on success.
                unsafe {
                    if GetFileInformationByHandle(raw, info.as_mut_ptr()) != 0 {
                        let m = info.assume_init();
                        assert_ne!(
                            (
                                m.dwVolumeSerialNumber as i64,
                                m.nFileIndexHigh as i64,
                                m.nFileIndexLow as i64
                            ),
                            (expected.dev_lo, expected.ino_hi, expected.ino_lo)
                        );
                    }
                }
                drop(
                    OpenOptions::new()
                        .read(true)
                        .share_mode(0)
                        .open(name)
                        .unwrap(),
                );
            }
        }
        fs::remove_file(path).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn cancel_pending_pipe_read() {
        use std::io::Read;
        use std::os::windows::io::{FromRawHandle, RawHandle};
        use std::sync::mpsc;
        use std::time::Duration;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn CreatePipe(
                read: *mut RawHandle,
                write: *mut RawHandle,
                attrs: *const std::ffi::c_void,
                size: u32,
            ) -> i32;
        }

        // An anonymous synchronous pipe with a live, idle writer cannot
        // reach EOF. Closing the writer on timeout also unblocks a failed test.
        let old = new_cancel(-1);
        let shared = new_cancel(-1);
        let independent = new_cancel(-1);
        let (ready, started) = mpsc::channel();
        let (finished, done) = mpsc::channel();
        let limit = Duration::from_secs(5);
        std::thread::scope(|threads| {
            let mut writers = Vec::new();
            for flag in [&shared, &shared, &independent] {
                let (mut r, mut w) = (std::ptr::null_mut(), std::ptr::null_mut());
                // SAFETY: both outputs are writable. On success each handle
                // is transferred to one owner, with no inherited copies.
                let mut reader = unsafe {
                    assert_ne!(CreatePipe(&mut r, &mut w, std::ptr::null(), 0), 0);
                    writers.push(File::from_raw_handle(w));
                    File::from_raw_handle(r)
                };
                let (ready, finished) = (ready.clone(), finished.clone());
                let old = &old;
                let group = std::ptr::eq(flag, &shared);
                threads.spawn(move || {
                    let before = attempt(Some(&old.state), || 42);
                    let _scope = enter_cancel(flag);
                    let mut err = -1;
                    let mut os_error = None;
                    let result = win::checked(&mut err, || {
                        ready.send(()).unwrap();
                        let result = reader.read(&mut [0]);
                        os_error = result.as_ref().err().and_then(io::Error::raw_os_error);
                        result
                    });
                    close(reader);
                    finished
                        .send((group, before, result, err, os_error))
                        .unwrap();
                });
            }
            for _ in 0..3 {
                started.recv_timeout(limit).unwrap();
            }
            assert!(old.state.active.lock().unwrap().is_empty());
            assert_eq!(shared.state.active.lock().unwrap().len(), 2);
            for flag in [&shared, &independent] {
                for &id in flag.state.active.lock().unwrap().iter() {
                    win::wait_pending(id);
                }
            }
            old.cancel();
            assert!(matches!(done.try_recv(), Err(mpsc::TryRecvError::Empty)));
            // Hold a registration before its OS call. Retrying this flag
            // must not prevent the same helper from interrupting the pipes.
            let gap = new_cancel(-1);
            let _active = gap.state.register().unwrap();
            gap.cancel();
            shared.cancel();
            for _ in 0..2 {
                assert_eq!(
                    done.recv_timeout(limit).unwrap(),
                    (true, Some(42), None, CANCELLED, Some(995))
                );
            }
            assert!(shared.state.active.lock().unwrap().is_empty());
            assert_eq!(independent.state.active.lock().unwrap().len(), 1);
            independent.cancel();
            assert_eq!(
                done.recv_timeout(limit).unwrap(),
                (false, Some(42), None, CANCELLED, Some(995))
            );
            drop(writers);
        });
        assert!(independent.state.active.lock().unwrap().is_empty());
    }

    #[test]
    fn concurrent_cancel_counts() {
        let flag = new_cancel(4096);
        let passed: usize = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        let mut count = 0usize;
                        while !cancelled(&flag) {
                            count += 1;
                        }
                        count
                    })
                })
                .collect();
            workers.into_iter().map(|h| h.join().unwrap()).sum()
        });
        assert_eq!(passed, 4096);
        assert!(cancelled(&flag));
    }

    #[test]
    fn cancel_counts() {
        let checks = |flag: &Cancel| (0..4).map(|_| cancelled(flag)).collect::<Vec<_>>();
        assert_eq!(checks(&new_cancel(2)), [false, false, true, true]);
        assert_eq!(checks(&new_cancel(0)), [true; 4]);
        let flag = new_cancel(-1);
        assert_eq!(checks(&flag), [false; 4]);
        flag.cancel();
        assert!(cancelled(&flag));
    }

    // The second open of a reparse file, on a file no filter changes.
    #[cfg(windows)]
    #[test]
    fn reopen_reads_the_same_file() {
        let path = std::env::temp_dir().join(format!("pruv_fs_reopen_{}", std::process::id()));
        fs::write(&path, b"data").unwrap();
        let access = windows_sys::Win32::Storage::FileSystem::FILE_GENERIC_READ;
        let entry = win::open(path.to_str().unwrap(), access).unwrap();
        let mut read = String::new();
        let mut reopened = win::reopen_through(&entry, access).unwrap();
        io::Read::read_to_string(&mut reopened, &mut read).unwrap();
        assert_eq!(read, "data");
        drop(entry);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn entry_roots() {
        assert_eq!(entry_path("/"), "/");
        assert_eq!(entry_path("///"), "///");
        assert_eq!(entry_path("dir/link///"), "dir/link");
        #[cfg(unix)]
        assert_eq!(entry_path("link\\/"), "link\\");
        #[cfg(windows)]
        for root in [
            r"C:\",
            r"\\server\share\",
            r"\\?\C:\",
            r"\\?\UNC\server\share\",
        ] {
            assert_eq!(entry_path(root), root);
        }
    }
}
