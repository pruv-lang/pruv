use pruv_watch::*;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
const WAIT: Duration = Duration::from_secs(15);
struct Temp(PathBuf);
impl Temp {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("pruv-watch-{}-{tag}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn root(&self, name: &str) -> PathBuf {
        let p = self.0.join(name);
        fs::create_dir(&p).unwrap();
        p
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
type Message = (u64, thread::ThreadId, Option<Batch>);
struct Listener(Sender<Message>);
impl Sink for Listener {
    fn ready(&self, id: u64) {
        let _ = self.0.send((id, thread::current().id(), None));
    }
    fn deliver(&self, id: u64, b: Batch) -> bool {
        self.0.send((id, thread::current().id(), Some(b))).is_ok()
    }
}
fn start(path: &Path) -> (Watch, Receiver<Message>) {
    let (tx, rx) = mpsc::channel();
    let w = open(
        path,
        Options {
            recursive: true,
            ..Default::default()
        },
        Rules::default(),
        Arc::new(Listener(tx)),
    )
    .unwrap();
    (w, rx)
}
fn until(rx: &Receiver<Message>, mut predicate: impl FnMut(&Batch) -> bool) -> Batch {
    let end = Instant::now() + WAIT;
    loop {
        let (id, _, batch) = rx
            .recv_timeout(end.saturating_duration_since(Instant::now()))
            .unwrap();
        if let Some(b) = batch {
            eprintln!("watch {id} received {b:?}");
            if predicate(&b) {
                return b;
            }
            ack(id)
        }
    }
}
fn contains(b: &Batch, file: &[u8]) -> bool {
    b.names
        .as_ref()
        .is_some_and(|bytes| bytes.split(|c| *c == 0).any(|p| p == file))
}
#[test]
fn close_and_move() {
    let t = Temp::new("move");
    let parent = t.root("parent");
    let root = parent.join("root");
    fs::create_dir(&root).unwrap();
    let (w, rx) = start(&root);
    assert!(rx.recv_timeout(WAIT).unwrap().2.is_none());
    fs::write(root.join("a"), b"x").unwrap();
    until(&rx, |b| contains(b, b"a"));
    fs::write(root.join("b"), b"y").unwrap();
    assert_eq!(w.close(), Released::Yes);
    fs::rename(&root, parent.join("new")).unwrap();
    fs::rename(parent, t.0.join("moved")).unwrap();
    ack(w.id());
    assert_eq!(w.close(), Released::Yes);
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err())
}
#[test]
fn deleted() {
    let t = Temp::new("delete");
    let root = t.root("root");
    let (w, rx) = start(&root);
    assert!(rx.recv_timeout(WAIT).unwrap().2.is_none());
    fs::remove_dir(&root).unwrap();
    let b = until(&rx, |b| b.kind == Kind::Stopped);
    assert_eq!(b.reason, Some(Reason::Deleted));
    ack(w.id());
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
    assert!(!root.exists())
}
#[test]
fn shared() {
    let t = Temp::new("shared");
    let root = t.root("root");
    let (first, rx) = start(&root);
    let tid = rx.recv_timeout(WAIT).unwrap().1;
    let mut all = Vec::new();
    for _ in 1..200 {
        let (w, r) = start(&root);
        assert_eq!(r.recv_timeout(WAIT).unwrap().1, tid);
        all.push((w, r));
    }
    #[cfg(target_os = "linux")]
    assert_eq!(
        fs::read_dir("/proc/self/fd")
            .unwrap()
            .flatten()
            .filter_map(|e| fs::read_link(e.path()).ok())
            .filter(|p| p == Path::new("anon_inode:inotify"))
            .count(),
        1
    );
    first.close();
    let (_last, r) = all.pop().unwrap();
    drop(all);
    fs::write(root.join("HEAD"), b"x").unwrap();
    until(&r, |b| contains(b, b"HEAD"));
}
#[test]
fn recursive() {
    let t = Temp::new("tree");
    let root = t.root("root");
    fs::create_dir(root.join("old")).unwrap();
    let (w, rx) = start(&root);
    assert!(rx.recv_timeout(WAIT).unwrap().2.is_none());
    fs::write(root.join("old/a"), b"x").unwrap();
    until(&rx, |b| contains(b, b"old/a"));
    ack(w.id());
    fs::create_dir(root.join("new")).unwrap();
    fs::write(root.join("new/b"), b"x").unwrap();
    until(&rx, |b| contains(b, b"new/b"));
}
#[cfg(all(feature = "fault", target_os = "linux"))]
#[test]
fn faults() {
    let t = Temp::new("fault");
    for (path, kind, reason) in [
        ("pruv-fault-enospc", Kind::Stopped, Reason::Limit),
        ("pruv-fault-overflow", Kind::Rescan, Reason::OsOverflow),
    ] {
        let (_w, r) = start(&t.root(path));
        assert_eq!(until(&r, |b| b.kind == kind).reason, Some(reason))
    }
}
#[cfg(all(feature = "fault", windows))]
#[test]
fn small_buffer() {
    let t = Temp::new("fault");
    let root = t.root("pruv-fault-small");
    let (_w, r) = start(&root);
    fs::write(root.join("long-name-overflows-buffer"), b"x").unwrap();
    assert_eq!(
        until(&r, |b| b.kind == Kind::Rescan).reason,
        Some(Reason::OsOverflow)
    )
}

#[test]
fn stopped_waits_for_ack() {
    let t = Temp::new("inflight");
    let root = t.root("root");
    let (watch, rx) = start(&root);
    assert!(rx.recv_timeout(WAIT).unwrap().2.is_none());
    let file = root.join("HEAD");
    fs::write(&file, b"x").unwrap();
    until(&rx, |b| contains(b, b"HEAD"));
    fs::remove_file(file).unwrap();
    fs::remove_dir(&root).unwrap();
    assert!(matches!(
        rx.recv_timeout(Duration::from_millis(100)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    ack(watch.id());
    let stopped = until(&rx, |b| b.kind == Kind::Stopped);
    assert_eq!(stopped.reason, Some(Reason::Deleted));
    assert!(rx.recv_timeout(WAIT).is_err());
}

#[test]
fn exact_nonrecursive() {
    let t = Temp::new("flat");
    let root = t.root("root");
    fs::create_dir(root.join("refs")).unwrap();
    let (tx, rx) = mpsc::channel();
    let _watch = open(
        &root,
        Options {
            count_only: true,
            ..Default::default()
        },
        Rules {
            names: Some([Box::from(&b"HEAD"[..])].into()),
            ..Default::default()
        },
        Arc::new(Listener(tx)),
    )
    .unwrap();
    assert!(rx.recv_timeout(WAIT).unwrap().2.is_none());
    for name in ["HEAD.lock", "refs/HEAD", "HEADX"] {
        fs::write(root.join(name), b"x").unwrap();
    }
    assert!(matches!(
        rx.recv_timeout(Duration::from_millis(150)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    fs::write(root.join("HEAD"), b"x").unwrap();
    let b = until(&rx, |b| b.kind == Kind::Changed);
    assert!(b.count > 0 && b.names.is_none());
}

#[cfg(target_os = "linux")]
#[test]
fn linked_root_and_nested_rename() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let t = Temp::new("linked");
    let root = t.root("root");
    let alias = t.0.join("alias");
    symlink(&root, &alias).unwrap();
    let sub = root.join("sub");
    fs::create_dir(&sub).unwrap();
    let (w, rx) = start(&alias);
    assert!(rx.recv_timeout(WAIT).unwrap().2.is_none());
    let (nested, other) = start(&sub);
    assert!(other.recv_timeout(WAIT).unwrap().2.is_none());
    nested.close();
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o700)).unwrap();
    let batch = rx.recv_timeout(WAIT).unwrap().2.unwrap();
    assert!(contains(&batch, b"sub"));
    ack(w.id());
    let replacement = t.root("replacement");
    fs::write(replacement.join("x"), b"1").unwrap();
    fs::rename(replacement, &sub).unwrap();
    until(&rx, |b| contains(b, b"sub/x"));
    ack(w.id());
    fs::write(sub.join("after"), b"2").unwrap();
    until(&rx, |b| contains(b, b"sub/after"));
}

#[cfg(target_os = "linux")]
#[test]
fn bulk_close_preserves_other_events() {
    let t = Temp::new("bulk");
    let tree = t.root("tree");
    let other = t.root("other");
    for i in 0..300 {
        fs::create_dir(tree.join(i.to_string())).unwrap();
    }
    let (large, ready) = start(&tree);
    assert!(ready.recv_timeout(WAIT).unwrap().2.is_none());
    let (_small, events) = start(&other);
    assert!(events.recv_timeout(WAIT).unwrap().2.is_none());
    fs::write(other.join("before"), b"x").unwrap();
    assert_eq!(large.close(), Released::Yes);
    fs::write(other.join("after"), b"y").unwrap();
    let mut before = false;
    until(&events, |batch| {
        assert_eq!(batch.kind, Kind::Names);
        before |= contains(batch, b"before");
        contains(batch, b"after")
    });
    assert!(before);
}
