use super::*;
use std::{
    collections::VecDeque,
    ffi::{c_char, c_void, CStr, OsStr},
    os::unix::ffi::OsStrExt,
    path::PathBuf,
    ptr::null,
};
type Ptr = *const c_void;
#[repr(C)]
struct Context {
    version: isize,
    info: Ptr,
    retain: extern "C" fn(Ptr) -> Ptr,
    release: extern "C" fn(Ptr),
    description: Ptr,
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithFileSystemRepresentation(a: Ptr, s: *const c_char) -> Ptr;
    fn CFArrayCreate(a: Ptr, values: *const Ptr, n: isize, callbacks: Ptr) -> Ptr;
    fn CFRelease(value: Ptr);
    static kCFTypeArrayCallBacks: u8;
}
#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn FSEventsGetCurrentEventId() -> u64;
    fn FSEventStreamCreate(
        a: Ptr,
        callback: extern "C" fn(Ptr, Ptr, usize, *const *const c_char, *const u32, *const u64),
        ctx: *mut Context,
        paths: Ptr,
        since: u64,
        latency: f64,
        flags: u32,
    ) -> Ptr;
    fn FSEventStreamSetDispatchQueue(stream: Ptr, q: Ptr);
    fn FSEventStreamStart(stream: Ptr) -> u8;
    fn FSEventStreamStop(stream: Ptr);
    fn FSEventStreamInvalidate(stream: Ptr);
    fn FSEventStreamRelease(stream: Ptr);
    fn dispatch_queue_create(label: *const c_char, attr: Ptr) -> Ptr;
    fn dispatch_sync_f(queue: Ptr, context: Ptr, f: extern "C" fn(Ptr));
    fn dispatch_release(queue: Ptr);
}
#[derive(Default)]
struct Inbox {
    units: VecDeque<(u64, Vec<Event>)>,
    woken: bool,
}
#[derive(Default)]
struct Channel {
    inbox: Mutex<Inbox>,
    signal: Condvar,
}
impl Channel {
    fn push(&self, id: u64, unit: Vec<Event>) {
        let mut inbox = self.inbox.lock().unwrap();
        inbox.units.push_back((id, unit));
        self.signal.notify_one();
    }
}
struct Source {
    root: PathBuf,
    id: u64,
    channel: Arc<Channel>,
}
extern "C" fn retain(info: Ptr) -> Ptr {
    unsafe { Arc::increment_strong_count(info.cast::<Source>()) }
    info
}
extern "C" fn release(info: Ptr) {
    unsafe { Arc::decrement_strong_count(info.cast::<Source>()) }
}
extern "C" fn callback(
    _: Ptr,
    info: Ptr,
    n: usize,
    paths: *const *const c_char,
    flags: *const u32,
    _: *const u64,
) {
    let source = unsafe { &*info.cast::<Source>() };
    let mut events = Vec::new();
    for i in 0..n {
        let flag = unsafe { *flags.add(i) };
        match policy::mac_record(flag) {
            0 => continue,
            1 => {
                events.push(Event::Stop(Reason::Deleted));
                break;
            }
            2 => {
                events.push(Event::Overflow);
                continue;
            }
            _ => (),
        }
        let raw = unsafe { *paths.add(i) };
        if raw.is_null() {
            events.push(Event::Nameless);
            continue;
        }
        let path = Path::new(OsStr::from_bytes(unsafe { CStr::from_ptr(raw) }.to_bytes()));
        // Unmount identifies the mount point, which can be below the root.
        if policy::mac_unmount(flag) {
            match policy::mac_mount(
                source.root.starts_with(path),
                path.starts_with(&source.root),
                flag,
            ) {
                1 => {
                    events.push(Event::Stop(Reason::Deleted));
                    break;
                }
                2 => events.push(Event::Overflow),
                _ => (),
            }
            continue;
        }
        let rel = path.strip_prefix(&source.root).ok();
        match policy::mac_path(
            rel.is_some(),
            rel.is_some_and(|p| p.as_os_str().is_empty()),
            flag,
        ) {
            1 => events.push(Event::Name(rel.unwrap().as_os_str().as_bytes().to_vec())),
            2 if policy::mac_stop(source.root.exists()) => {
                events.push(Event::Stop(Reason::Deleted));
                break;
            }
            _ => (),
        }
    }
    if policy::mac_push(events.len() as i64) {
        source.channel.push(source.id, events)
    }
}
extern "C" fn stop(stream: Ptr) {
    unsafe {
        FSEventStreamStop(stream);
        FSEventStreamInvalidate(stream);
        FSEventStreamRelease(stream)
    }
}
pub(super) struct Backend {
    queue: Ptr,
    streams: Mutex<HashMap<u64, Ptr>>,
    channel: Arc<Channel>,
}
// The serial queue is process-wide. Stream ownership moves from the locked
// map to the synchronous teardown block. Callbacks only access the channel.
unsafe impl Send for Backend {}
unsafe impl Sync for Backend {}
impl Drop for Backend {
    fn drop(&mut self) {
        unsafe { dispatch_release(self.queue) }
    }
}
impl Backend {
    pub(super) fn new() -> Result<Self, OpenError> {
        let queue = unsafe { dispatch_queue_create(c"pruv.watch".as_ptr(), null()) };
        if queue.is_null() {
            return Err(OpenError::Limit);
        }
        Ok(Self {
            queue,
            streams: Mutex::default(),
            channel: Arc::default(),
        })
    }
    pub(super) fn register(&self, id: u64, path: &Path, _recursive: bool) -> Result<(), OpenError> {
        let since = unsafe { FSEventsGetCurrentEventId() };
        let root = path.canonicalize().map_err(io_error)?;
        let name =
            std::ffi::CString::new(root.as_os_str().as_bytes()).map_err(|_| OpenError::Invalid)?;
        let source = Arc::new(Source {
            root,
            id,
            channel: self.channel.clone(),
        });
        let mut ctx = Context {
            version: 0,
            info: Arc::as_ptr(&source).cast(),
            retain,
            release,
            description: null(),
        };
        unsafe {
            let string = CFStringCreateWithFileSystemRepresentation(null(), name.as_ptr());
            if string.is_null() {
                return Err(OpenError::Invalid);
            }
            let paths = CFArrayCreate(
                null(),
                &string,
                1,
                (&raw const kCFTypeArrayCallBacks).cast(),
            );
            CFRelease(string);
            if paths.is_null() {
                return Err(OpenError::Limit);
            }
            // NoDefer | WatchRoot | FileEvents
            let stream = FSEventStreamCreate(null(), callback, &mut ctx, paths, since, 0.01, 0x16);
            CFRelease(paths);
            if stream.is_null() {
                return Err(OpenError::Io(0));
            }
            FSEventStreamSetDispatchQueue(stream, self.queue);
            if FSEventStreamStart(stream) == 0 {
                FSEventStreamInvalidate(stream);
                FSEventStreamRelease(stream);
                return Err(OpenError::Io(0));
            }
            self.streams.lock().unwrap().insert(id, stream);
        }
        self.channel.push(id, vec![Event::Ready]);
        Ok(())
    }
    pub(super) fn release(&self, id: u64) -> Released {
        if let Some(stream) = self.streams.lock().unwrap().remove(&id) {
            unsafe { dispatch_sync_f(self.queue, stream, stop) }
        }
        self.channel
            .inbox
            .lock()
            .unwrap()
            .units
            .retain(|(i, _)| policy::mac_keep(*i, id));
        Released::Yes
    }
    pub(super) fn wake(&self) {
        self.channel.inbox.lock().unwrap().woken = true;
        self.channel.signal.notify_one()
    }
    pub(super) fn step(&self, timeout: Option<Duration>, emit: &mut dyn FnMut(u64, Event)) {
        let mut inbox = self.channel.inbox.lock().unwrap();
        if policy::mac_wait(inbox.woken, inbox.units.is_empty()) {
            inbox = match timeout {
                Some(t) => self.channel.signal.wait_timeout(inbox, t).unwrap().0,
                None => self.channel.signal.wait(inbox).unwrap(),
            }
        }
        inbox.woken = false;
        let unit = inbox.units.pop_front();
        drop(inbox);
        if let Some((id, events)) = unit {
            for e in events {
                emit(id, e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unmount_and_root_metadata() {
        let source = Source {
            root: PathBuf::from("/volume/work"),
            id: 1,
            channel: Arc::default(),
        };
        let paths = [
            c"/volume/work".as_ptr(),
            c"/volume/work/nested".as_ptr(),
            c"/volume/work/HEAD".as_ptr(),
            c"/volume".as_ptr(),
        ];
        let flags = [0x400, 0x80, 0x100, 0x80];
        callback(
            null(),
            (&raw const source).cast(),
            paths.len(),
            paths.as_ptr(),
            flags.as_ptr(),
            null(),
        );
        let (_, events) = source
            .channel
            .inbox
            .lock()
            .unwrap()
            .units
            .pop_front()
            .unwrap();
        assert!(
            matches!(events.as_slice(), [Event::Overflow, Event::Name(name), Event::Stop(Reason::Deleted)] if name == b"HEAD")
        );
    }
}
