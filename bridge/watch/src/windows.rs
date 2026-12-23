use super::*;
use std::{
    cell::UnsafeCell,
    io,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    System::{
        Threading::{CreateEventW, INFINITE},
        IO::*,
    },
};

pub(super) struct Backend {
    port: OwnedHandle,
    state: Mutex<State>,
}
#[derive(Default)]
struct State {
    dirs: HashMap<u64, Dir>,
    ready: Vec<u64>,
}
struct Dir {
    handle: OwnedHandle,
    io: Arc<Io>,
    recursive: bool,
    pending: bool,
    size: u32,
}
// A successful request transfers a strong reference to its completion packet.
// The first field's address is the address of Io, including after cancellation.
#[repr(C)]
struct Io {
    ov: UnsafeCell<OVERLAPPED>,
    buf: UnsafeCell<[u32; 16384]>,
    event: OwnedHandle,
    id: u64,
}
// Only the OS touches the cells while pending. State serializes issuance,
// cancellation and all post-completion access to the buffer.
unsafe impl Send for Io {}
unsafe impl Sync for Io {}
impl Dir {
    fn issue(&mut self) -> io::Result<()> {
        let flags = FILE_NOTIFY_CHANGE_FILE_NAME
            | FILE_NOTIFY_CHANGE_DIR_NAME
            | FILE_NOTIFY_CHANGE_ATTRIBUTES
            | FILE_NOTIFY_CHANGE_SIZE
            | FILE_NOTIFY_CHANGE_LAST_WRITE;
        unsafe {
            let ov = self.io.ov.get();
            ov.write(OVERLAPPED {
                hEvent: self.io.event.as_raw_handle(),
                ..Default::default()
            });
            let packet = Arc::into_raw(self.io.clone());
            if ReadDirectoryChangesW(
                self.handle.as_raw_handle(),
                self.io.buf.get().cast(),
                self.size,
                self.recursive.into(),
                flags,
                null_mut(),
                ov,
                None,
            ) == 0
            {
                let e = io::Error::last_os_error();
                drop(Arc::from_raw(packet));
                return Err(e);
            }
        }
        self.pending = true;
        Ok(())
    }
    fn failure(&self) -> Event {
        let mut info = FILE_STANDARD_INFO::default();
        let ok = unsafe {
            GetFileInformationByHandleEx(
                self.handle.as_raw_handle(),
                FileStandardInfo,
                (&mut info as *mut FILE_STANDARD_INFO).cast(),
                std::mem::size_of_val(&info) as u32,
            )
        };
        Event::Stop(if policy::windows_deleted(ok != 0, info.DeletePending) {
            Reason::Deleted
        } else {
            Reason::Error
        })
    }
}
fn decode(mut bytes: &[u8], mut emit: impl FnMut(Event)) {
    loop {
        if !policy::windows_header(bytes.len() as i64) {
            emit(Event::Overflow);
            return;
        }
        let next = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
        let len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        if !policy::windows_payload(bytes.len() as i64, len as i64) {
            emit(Event::Overflow);
            return;
        }
        let wide: Vec<_> = bytes[12..12 + len]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        emit(match String::from_utf16(&wide) {
            Ok(path) => {
                let mut name = path.into_bytes();
                policy::windows_name(&mut name);
                Event::Name(name)
            }
            Err(_) => Event::Nameless,
        });
        match policy::windows_step(bytes.len() as i64, len as i64, next as i64) {
            0 => return,
            1 => bytes = &bytes[next..],
            _ => {
                emit(Event::Overflow);
                return;
            }
        }
    }
}
impl Backend {
    pub(super) fn new() -> Result<Self, OpenError> {
        unsafe {
            let port = CreateIoCompletionPort(INVALID_HANDLE_VALUE, null_mut(), 0, 1);
            if port.is_null() {
                return Err(io_error(io::Error::last_os_error()));
            }
            Ok(Self {
                port: OwnedHandle::from_raw_handle(port),
                state: Mutex::default(),
            })
        }
    }
    pub(super) fn register(&self, id: u64, path: &Path, recursive: bool) -> Result<(), OpenError> {
        let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            let h = CreateFileW(
                wide.as_ptr(),
                FILE_LIST_DIRECTORY,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                null_mut(),
            );
            if h == INVALID_HANDLE_VALUE {
                return Err(io_error(io::Error::last_os_error()));
            }
            let handle = OwnedHandle::from_raw_handle(h);
            if CreateIoCompletionPort(h, self.port.as_raw_handle(), id as usize, 0).is_null() {
                return Err(io_error(io::Error::last_os_error()));
            }
            let event = CreateEventW(null(), 1, 0, null());
            if event.is_null() {
                return Err(io_error(io::Error::last_os_error()));
            }
            let io = Arc::new(Io {
                ov: UnsafeCell::default(),
                buf: UnsafeCell::new([0; 16384]),
                event: OwnedHandle::from_raw_handle(event),
                id,
            });
            let mut dir = Dir {
                handle,
                io,
                recursive,
                pending: false,
                size: 65536,
            };
            #[cfg(feature = "fault")]
            if path.ends_with("pruv-fault-small") {
                dir.size = 16
            }
            let mut s = self.state.lock().unwrap();
            dir.issue().map_err(io_error)?;
            s.dirs.insert(id, dir);
            s.ready.push(id);
            Ok(())
        }
    }
    pub(super) fn release(&self, id: u64) -> Released {
        let dir = self.state.lock().unwrap().dirs.remove(&id);
        if let Some(d) = dir {
            if d.pending {
                unsafe {
                    let h = d.handle.as_raw_handle();
                    let ov = d.io.ov.get();
                    CancelIoEx(h, ov);
                    let mut n = 0;
                    let ok = GetOverlappedResultEx(h, ov, &mut n, policy::cancel_ms(), 0);
                    if policy::windows_timeout(ok == 0, GetLastError(), WAIT_TIMEOUT) {
                        return Released::Timeout;
                    }
                }
            }
        }
        Released::Yes
    }
    pub(super) fn wake(&self) {
        unsafe {
            PostQueuedCompletionStatus(self.port.as_raw_handle(), 0, 0, null());
        }
    }
    pub(super) fn step(&self, timeout: Option<Duration>, emit: &mut dyn FnMut(u64, Event)) {
        let mut packet = OVERLAPPED_ENTRY::default();
        let mut n = 0;
        let ms = timeout.map_or(INFINITE, |d| policy::wait_ms(d.as_secs(), d.subsec_nanos()));
        unsafe {
            let ok = GetQueuedCompletionStatusEx(
                self.port.as_raw_handle(),
                &mut packet,
                1,
                &mut n,
                ms,
                0,
            );
            let error = GetLastError();
            let mut s = self.state.lock().unwrap();
            for id in s.ready.drain(..) {
                emit(id, Event::Ready)
            }
            if ok == 0 {
                if !policy::windows_timeout(ok == 0, error, WAIT_TIMEOUT) {
                    for id in s.dirs.keys() {
                        emit(*id, Event::Stop(Reason::Error))
                    }
                }
                return;
            }
            if packet.lpOverlapped.is_null() {
                return;
            }
            let io = Arc::from_raw(packet.lpOverlapped.cast::<Io>());
            let id = io.id;
            let Some(d) = s.dirs.get_mut(&id) else { return };
            d.pending = false;
            let mut bytes = 0;
            if GetOverlappedResult(d.handle.as_raw_handle(), io.ov.get(), &mut bytes, 0) == 0 {
                if !policy::windows_retry(GetLastError(), ERROR_NOTIFY_ENUM_DIR) {
                    emit(id, d.failure());
                    return;
                }
                emit(id, Event::Overflow)
            } else if policy::windows_overflow(bytes, d.size) {
                emit(id, Event::Overflow)
            } else {
                decode(
                    std::slice::from_raw_parts(io.buf.get().cast::<u8>(), bytes as usize),
                    |e| emit(id, e),
                )
            }
            if d.issue().is_err() {
                emit(id, d.failure())
            }
        }
    }
}
