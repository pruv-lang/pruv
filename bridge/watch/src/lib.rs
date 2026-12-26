//! Process-wide recursive directory watches. Acknowledge each accepted batch with ack.
// Callers may build this crate as edition 2024, which rejects a bare `extern` block.
#![deny(missing_unsafe_on_extern)]

use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Arc, Condvar, Mutex, OnceLock},
    thread,
    time::{Duration, Instant},
};
extern crate self as watch_host;
#[rustfmt::skip]
#[allow(dead_code, unused_imports, unused_variables, unused_mut, unused_parens, non_snake_case, non_camel_case_types)]
#[path = "watch_generated.rs"]
mod policy;
mod batch;
#[cfg(test)]
#[path = "../tests/oracle/differential.rs"]
mod differential;
#[cfg(test)]
#[path = "../tests/oracle/batch.rs"]
mod oracle;
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(windows, path = "windows.rs")]
mod platform;

#[derive(Clone, Debug)]
pub struct Options {
    pub recursive: bool,
    pub window: Duration,
    /// Restart the window on every retained event instead of fixing it at the first.
    pub trailing: bool,
    pub count_only: bool,
    pub max_names: u32,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            recursive: false,
            window: Duration::ZERO,
            trailing: false,
            count_only: false,
            max_names: policy::default_cap(),
        }
    }
}
#[derive(Default, Clone, Debug)]
pub struct Rules {
    pub names: Option<HashSet<Box<[u8]>>>,
    pub ignore_suffixes: Vec<Box<[u8]>>,
    pub hide_components: HashSet<Box<[u8]>>,
    pub hide_dot: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenError {
    NotFound,
    NotDirectory,
    Access,
    Limit,
    Invalid,
    Io(i32),
}
fn io_error(e: std::io::Error) -> OpenError {
    use std::io::ErrorKind::*;
    match e.kind() {
        NotFound => OpenError::NotFound,
        NotADirectory => OpenError::NotDirectory,
        PermissionDenied => OpenError::Access,
        InvalidInput => OpenError::Invalid,
        _ => OpenError::Io(e.raw_os_error().unwrap_or(0)),
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Released {
    Yes,
    Timeout,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Nameless,
    OsOverflow,
    NameCap,
    Deleted,
    Limit,
    Error,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Names,
    Changed,
    Rescan,
    Stopped,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Batch {
    pub kind: Kind,
    pub names: Option<Vec<u8>>,
    pub count: u32,
    pub hidden: u32,
    pub overflow: bool,
    pub reason: Option<Reason>,
}
/// Called on pruv-watch. Return false to discard and implicitly acknowledge.
/// Never wait on the closing thread here. Sink destruction may occur on
/// the backend thread. Resolve pending readiness on stopped or explicit close.
pub trait Sink: Send + Sync {
    fn deliver(&self, id: u64, b: Batch) -> bool;
    fn ready(&self, id: u64);
}
enum Event {
    Name(Vec<u8>),
    Nameless,
    Overflow,
    Stop(Reason),
    Ready,
}
struct Slot {
    batch: batch::Batcher,
    sink: Arc<dyn Sink>,
    ready: bool,
    released: Option<Released>,
    closed: bool,
    calling: Option<thread::ThreadId>,
}
#[derive(Default)]
struct Table {
    next: u64,
    slots: HashMap<u64, Slot>,
}
struct Service {
    os: platform::Backend,
    table: Mutex<Table>,
    idle: Condvar,
}
static SERVICE: OnceLock<Arc<Service>> = OnceLock::new();
fn service() -> Result<&'static Service, OpenError> {
    static INIT: Mutex<()> = Mutex::new(());
    let _guard = INIT.lock().unwrap();
    if SERVICE.get().is_none() {
        let s = Arc::new(Service {
            os: platform::Backend::new()?,
            table: Mutex::default(),
            idle: Condvar::new(),
        });
        let worker = s.clone();
        thread::Builder::new()
            .name("pruv-watch".into())
            .spawn(move || worker.run())
            .map_err(io_error)?;
        SERVICE.set(s).ok().unwrap();
    }
    Ok(SERVICE.get().unwrap())
}
pub struct Watch {
    id: u64,
}
pub fn open(root: &Path, o: Options, r: Rules, sink: Arc<dyn Sink>) -> Result<Watch, OpenError> {
    if policy::open_status(root.metadata().map_err(io_error)?.is_dir()) == 1 {
        return Err(OpenError::NotDirectory);
    }
    let root = std::path::absolute(root).map_err(io_error)?;
    let s = service()?;
    let mut table = s.table.lock().unwrap();
    table.next = std::num::NonZeroU64::new(policy::next_id(table.next))
        .ok_or(OpenError::Limit)?
        .get();
    let id = table.next;
    s.os.register(id, &root, o.recursive)?;
    table.slots.insert(
        id,
        Slot {
            batch: batch::Batcher::new(o, r),
            sink,
            ready: false,
            released: None,
            closed: false,
            calling: None,
        },
    );
    drop(table);
    s.os.wake();
    Ok(Watch { id })
}
impl Watch {
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn close(&self) -> Released {
        let s = SERVICE.get().unwrap();
        let mut t = s.table.lock().unwrap();
        let Some(slot) = t.slots.get_mut(&self.id) else {
            return Released::Yes;
        };
        slot.closed = true;
        let result = *slot.released.get_or_insert_with(|| s.os.release(self.id));
        while t
            .slots
            .get(&self.id)
            .and_then(|x| x.calling)
            .is_some_and(|tid| policy::wait_call(tid == thread::current().id()))
        {
            t = s.idle.wait(t).unwrap();
        }
        let old = t.slots.remove(&self.id);
        drop(t);
        drop(old);
        s.os.wake();
        result
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.close();
    }
}
pub fn ack(id: u64) {
    if let Some(s) = SERVICE.get() {
        if let Some(slot) = s.table.lock().unwrap().slots.get_mut(&id) {
            slot.batch.inflight = policy::in_flight(slot.batch.inflight, true);
        }
        s.os.wake();
    }
}
impl Service {
    fn run(&self) {
        let mut events = Vec::new();
        loop {
            let mut t = self.table.lock().unwrap();
            let now = Instant::now();
            for (id, event) in events.drain(..) {
                let Some(slot) = t.slots.get_mut(&id) else {
                    continue;
                };
                match policy::route(
                    slot.released.is_some(),
                    matches!(event, Event::Ready),
                    matches!(event, Event::Stop(_)),
                ) {
                    0 => continue,
                    1 => slot.ready = true,
                    2 => {
                        let Event::Stop(reason) = event else {
                            unreachable!()
                        };
                        slot.released = Some(self.os.release(id));
                        slot.batch.stop(reason, now);
                    }
                    _ => slot.batch.ingest(event, now),
                }
            }
            let mut deadline = None;
            let mut due = Vec::new();
            for (&id, slot) in &t.slots {
                let at = slot.batch.deadline();
                match policy::due(
                    slot.closed,
                    slot.ready,
                    at.is_some(),
                    at.is_some_and(|d| d <= now),
                ) {
                    1 => due.push(id),
                    2 if policy::earlier(
                        deadline.is_some(),
                        deadline.is_some_and(|d| at.unwrap() < d),
                    ) =>
                    {
                        deadline = at
                    }
                    _ => (),
                }
            }
            drop(t);
            if policy::should_wait(due.len() as i64) {
                self.os.step(
                    deadline.map(|d| d.saturating_duration_since(Instant::now())),
                    &mut |id, e| events.push((id, e)),
                );
            } else {
                for id in due {
                    self.send(id);
                }
            }
        }
    }
    fn send(&self, id: u64) {
        let mut t = self.table.lock().unwrap();
        let Some(slot) = t.slots.get_mut(&id) else {
            return;
        };
        let b = match policy::dispatch(slot.closed, slot.ready) {
            0 => return,
            1 => {
                slot.ready = false;
                None
            }
            _ => Some(slot.batch.take()),
        };
        let terminal = b.as_ref().is_some_and(|b| policy::terminal(b.kind as i64));
        slot.calling = Some(thread::current().id());
        let sink = slot.sink.clone();
        drop(t);
        let accepted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match b {
            Some(b) => sink.deliver(id, b),
            None => {
                sink.ready(id);
                true
            }
        }));
        let mut t = self.table.lock().unwrap();
        if let Some(slot) = t.slots.get_mut(&id) {
            slot.calling = None;
            slot.batch.inflight =
                policy::after_send(slot.batch.inflight, matches!(accepted, Ok(true)));
        }
        self.idle.notify_all();
        drop(t);
        if policy::close_after(terminal, accepted.is_err()) {
            Watch { id }.close();
        }
    }
}
