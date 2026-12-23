//! Local append-only proof logs. Only writers lock, using a separate file so
//! Windows readers can still consume complete records during an append.
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex,
};

pub(crate) type Key = [u8; 32];
#[derive(Debug, Copy, Clone)]
pub enum Kind {
    Function,
    Query,
}
use Kind::*;
impl Kind {
    fn name(self) -> &'static str {
        match self {
            Function => "fn",
            Query => "q",
        }
    }
    fn header(self) -> &'static [u8; 16] {
        match self {
            Function => b"pruv-store 1 F\n\0",
            Query => b"pruv-store 1 Q\n\0",
        }
    }
    fn tag(self) -> u8 {
        self.header()[13]
    }
}
fn encode(out: &mut Vec<u8>, kind: Kind, key: Key, payload: &[u8]) {
    let start = out.len();
    out.extend([0xa5, kind.tag()]);
    out.extend((payload.len() as u16).to_le_bytes());
    out.extend(key);
    out.extend(payload);
    let check = Sha256::digest(&out[start..]);
    out.extend(&check[..8]);
}
#[derive(Default, Debug)]
struct Generation {
    number: u64,
    end: u64,
    keys: Arc<HashSet<Key>>,
    // Appends while a run pins the generation must not clone its entire index.
    tail: HashSet<Key>,
}
impl Generation {
    fn contains(&self, key: &Key) -> bool {
        self.keys.contains(key) || self.tail.contains(key)
    }
    fn writable(&mut self) -> &mut HashSet<Key> {
        Arc::get_mut(&mut self.keys).unwrap_or(&mut self.tail)
    }
    fn freeze(&mut self) -> Arc<HashSet<Key>> {
        if !self.tail.is_empty() {
            // Normally the preceding run has released its snapshot by now.
            Arc::make_mut(&mut self.keys).extend(std::mem::take(&mut self.tail));
        }
        self.keys.clone()
    }

    fn read(&mut self, file: &mut File, kind: Kind) -> io::Result<()> {
        file.seek(SeekFrom::Start(self.end))?;
        let mut data = Vec::new();
        file.read_to_end(&mut data)?;
        let mut bytes = data.as_slice();
        if self.end == 0 {
            let Some(rest) = bytes.strip_prefix(kind.header()) else {
                return Ok(());
            };
            bytes = rest;
            self.end = 16;
        }
        while bytes.len() >= 44 && bytes[..2] == [0xa5, kind.tag()] {
            let n = u16::from_le_bytes([bytes[2], bytes[3]]) as usize;
            if bytes.len() < 44 + n
                || (matches!(kind, Query) && n != 0)
                || Sha256::digest(&bytes[..36 + n])[..8] != bytes[36 + n..44 + n]
            {
                break;
            }
            self.writable().insert(bytes[4..36].try_into().unwrap());
            bytes = &bytes[44 + n..];
            self.end += 44 + n as u64;
        }
        Ok(())
    }
}

#[derive(Debug)]
struct Log {
    kind: Kind,
    limit: u64,
    loaded: bool,
    current: Generation,
    old: Generation,
    pending: HashMap<Key, (Vec<u8>, bool)>,
}
impl Log {
    fn enqueue(&mut self, key: Key, payload: &[u8], promotion: bool) {
        if payload.len() > u16::MAX as usize {
            return;
        }
        self.pending
            .entry(key)
            .and_modify(|v| v.1 |= promotion)
            .or_insert_with(|| (payload.to_vec(), promotion));
    }

    fn new(kind: Kind, limit: u64) -> Self {
        Self {
            kind,
            limit,
            loaded: false,
            current: Generation::default(),
            old: Generation::default(),
            pending: HashMap::new(),
        }
    }
    fn path(&self, dir: &Path, n: u64) -> PathBuf {
        dir.join(format!("{}.{n}.log", self.kind.name()))
    }
    fn generations(&self, dir: &Path) -> io::Result<Vec<u64>> {
        let mut gens = Vec::new();
        for entry in fs::read_dir(dir)? {
            let name = entry?.file_name();
            if let Some(n) = name
                .to_string_lossy()
                .strip_prefix(self.kind.name())
                .and_then(|s| s.strip_prefix('.'))
                .and_then(|s| s.strip_suffix(".log"))
                .and_then(|s| s.parse::<u64>().ok())
            {
                gens.push(n)
            }
        }
        gens.sort_unstable();
        Ok(gens)
    }
    fn reload(&mut self, dir: &Path, gens: &[u64]) -> io::Result<()> {
        let mut iter = gens.iter().rev();
        let n = iter.next().copied().unwrap_or(0);
        if self.loaded && self.current.number == n {
            return Ok(());
        }
        self.loaded = false;
        self.current = Generation {
            number: n,
            ..Default::default()
        };
        self.old = Generation::default();
        if let Some(&prev) = iter.next() {
            self.old.number = prev;
            self.old
                .read(&mut File::open(self.path(dir, prev))?, self.kind)?;
        }
        if !gens.is_empty() {
            self.current
                .read(&mut File::open(self.path(dir, n))?, self.kind)?;
        }
        self.loaded = true;
        Ok(())
    }
    fn load(&mut self, dir: &Path) {
        if !self.loaded {
            if let Ok(gens) = self.generations(dir) {
                let _ = self.reload(dir, &gens);
            }
            self.loaded = true;
        }
    }
    fn flush(&mut self, dir: &Path, counter: &AtomicU64) -> io::Result<()> {
        let gens = self.generations(dir)?;
        self.reload(dir, &gens)?;
        let n = self.current.number;
        let path = self.path(dir, n);
        let mut file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        if file.metadata()?.len() < self.current.end {
            self.current = Generation {
                number: n,
                ..Default::default()
            };
        }
        self.current.read(&mut file, self.kind)?;
        let end = self.current.end;
        if file.stream_position()? != end {
            file.set_len(end)?;
            file.seek(SeekFrom::Start(end))?;
        }
        let mut buf = Vec::new();
        if end == 0 {
            buf.extend(self.kind.header());
        }
        let mut count = 0;
        self.pending.retain(|key, (payload, promotion)| {
            if self.current.contains(key) || (!*promotion && self.old.contains(key)) {
                return false;
            }
            encode(&mut buf, self.kind, *key, payload);
            count += u64::from(!*promotion);
            true
        });
        file.write_all(&buf)?;
        self.current.end += buf.len() as u64;
        self.current
            .writable()
            .extend(self.pending.drain().map(|(k, _)| k));
        counter.fetch_add(count, Ordering::Relaxed);
        if self.current.end > self.limit {
            let Some(next) = n.checked_add(1) else {
                return Ok(());
            };
            File::create_new(self.path(dir, next))?.write_all(self.kind.header())?;
            self.old = std::mem::replace(
                &mut self.current,
                Generation {
                    number: next,
                    end: 16,
                    ..Default::default()
                },
            );
            for prev in gens.into_iter().filter(|&g| g < n) {
                let _ = fs::remove_file(self.path(dir, prev));
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    logs: Mutex<[Log; 2]>,
    counts: [AtomicU64; 2],
}
#[derive(Debug, Clone)]
pub(crate) struct Snapshot {
    current: Arc<HashSet<Key>>,
    old: Arc<HashSet<Key>>,
}

// Only an old-generation hit requires promotion. Pending local records win.
fn lookup(current: bool, old: impl FnOnce() -> bool, promote: impl FnOnce()) -> bool {
    if current {
        return true;
    }
    if !old() {
        return false;
    }
    promote();
    true
}

impl Snapshot {
    pub(crate) fn lookup(
        &self,
        key: Key,
        own: &HashSet<Key>,
        promotions: &mut HashSet<Key>,
    ) -> bool {
        lookup(
            own.contains(&key) || self.current.contains(&key),
            || self.old.contains(&key),
            || {
                promotions.insert(key);
            },
        )
    }
}

impl Store {
    #[cfg(test)]
    pub(crate) fn keys(&self, kind: Kind) -> std::collections::BTreeSet<Key> {
        let snap = self.snapshot(kind);
        snap.current.union(&snap.old).copied().collect()
    }

    pub(crate) fn snapshot(&self, kind: Kind) -> Snapshot {
        let mut logs = self.logs.lock().unwrap();
        let log = &mut logs[kind as usize];
        log.load(&self.dir);
        Snapshot {
            current: log.current.freeze(),
            old: log.old.freeze(),
        }
    }

    pub(crate) fn apply(&self, kind: Kind, stores: HashSet<Key>, promotions: HashSet<Key>) {
        let mut logs = self.logs.lock().unwrap();
        let log = &mut logs[kind as usize];
        for key in stores {
            log.enqueue(key, &[], false);
        }
        for key in promotions {
            log.enqueue(key, &[], true);
        }
    }

    pub fn new(dir: &Path) -> Self {
        let dir = dir.join("pruv-store-1");
        let mut functions = Log::new(Function, 8 << 20);
        functions.load(&dir);
        Self {
            dir,
            logs: Mutex::new([functions, Log::new(Query, 64 << 20)]),
            counts: Default::default(),
        }
    }
    pub fn lookup(&self, kind: Kind, key: &Key, payload: &[u8]) -> bool {
        let mut logs = self.logs.lock().unwrap();
        let log = &mut logs[kind as usize];
        log.load(&self.dir);
        let mut promote = false;
        let hit = lookup(
            log.current.contains(key) || log.pending.contains_key(key),
            || log.old.contains(key),
            || promote = true,
        );
        if promote {
            log.enqueue(*key, payload, true);
        }
        hit
    }
    pub fn store(&self, kind: Kind, key: Key, payload: &[u8]) {
        self.logs.lock().unwrap()[kind as usize].enqueue(key, payload, false);
    }
    pub fn stores(&self, kind: Kind) -> u64 {
        self.counts[kind as usize].load(Ordering::Relaxed)
    }
    pub fn flush(&self) {
        let mut logs = self.logs.lock().unwrap();
        if logs.iter().all(|l| l.pending.is_empty()) {
            return;
        }
        let lock = fs::create_dir_all(&self.dir).and_then(|_| {
            File::options()
                .create(true)
                .read(true)
                .write(true)
                .truncate(false)
                .open(self.dir.join("lock"))
        });
        let locked = lock.and_then(|f| {
            f.lock()?;
            Ok(f)
        });
        for log in logs.iter_mut().filter(|l| !l.pending.is_empty()) {
            if locked.is_ok()
                && log
                    .flush(&self.dir, &self.counts[log.kind as usize])
                    .is_err()
            {
                log.loaded = false;
            }
            log.pending.clear();
        }
    }
}
impl Drop for Store {
    fn drop(&mut self) {
        self.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn with_dir(tag: &str, test: impl FnOnce(&Path)) {
        let dir = std::env::temp_dir().join(format!("pruv-store-{}-{tag}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        test(&dir);
        fs::remove_dir_all(dir).unwrap();
    }
    fn add(s: &Store, k: u8) {
        s.store(Query, [k; 32], &[]);
        s.flush();
    }
    fn has(s: &Store, k: u8) -> bool {
        s.lookup(Query, &[k; 32], &[])
    }
    #[test]
    fn repair() {
        with_dir("repair", |d| {
            let s = Store::new(d);
            add(&s, 1);
            add(&s, 2);
            add(&s, 3);
            let p = s.dir.join("q.0.log");
            let bytes = fs::read(&p).unwrap();
            for i in 0..bytes.len() {
                fs::write(&p, &bytes[..i]).unwrap();
                let r = Store::new(d);
                for k in 1..=3 {
                    assert_eq!(has(&r, k), i >= 16 + 44 * k as usize);
                }
                add(&r, 4);
                assert!(has(&Store::new(d), 4));
            }
            let mut bad = bytes;
            bad[70] ^= 1;
            fs::write(p, bad).unwrap();
            let r = Store::new(d);
            assert!(has(&r, 1) && !has(&r, 2) && !has(&r, 3));
            add(&r, 4);
            assert!(has(&Store::new(d), 4));
        })
    }
    #[test]
    fn concurrent() {
        fn threadsafe<T: Send + Sync>() {}
        threadsafe::<Store>();
        with_dir("threads", |d| {
            std::thread::scope(|scope| {
                for start in [0, 10] {
                    scope.spawn(move || {
                        let s = Store::new(d);
                        for k in start..start + 20 {
                            add(&s, k)
                        }
                    });
                }
            });
            let s = Store::new(d);
            assert!((0..30).all(|k| has(&s, k)));
            assert_eq!(
                fs::metadata(s.dir.join("q.0.log")).unwrap().len(),
                16 + 44 * 30
            );
        });
    }
    #[test]
    fn snapshot_survives_appends_and_rotation() {
        use crate::proof_cache::{ProofCache, QueryRun};
        with_dir("query-rotation", |d| {
            let cache = Arc::new(ProofCache::new(d.into(), "test"));
            let store = &cache.store;
            store.logs.lock().unwrap()[1].limit = 61;
            let run = QueryRun::new(&cache);
            let mut view = run.view();
            view.store("old");
            view.commit();
            store.flush();
            assert_eq!(store.logs.lock().unwrap()[1].current.tail.len(), 1);
            assert!(!run.view().lookup("old"));
            let mut next = run.view();
            next.store("second");
            next.commit();
            store.flush();
            assert!(!run.view().lookup("second"));
            let mut promote = QueryRun::new(&cache).view();
            assert!(promote.lookup("old"));
            promote.store("third");
            promote.commit();
            store.flush();
            assert_eq!(cache.stores(), 3);
            let fresh = Arc::new(ProofCache::new(d.into(), "test"));
            let mut view = QueryRun::new(&fresh).view();
            assert!(view.lookup("old") && view.lookup("third") && !view.lookup("second"));
        });
    }

    #[test]
    fn rotation() {
        with_dir("rotation", |d| {
            let s = Store::new(d);
            s.logs.lock().unwrap()[1].limit = 61;
            add(&s, 1);
            add(&s, 2);
            assert!(has(&s, 1));
            add(&s, 3);
            let r = Store::new(d);
            assert!(has(&r, 1) && !has(&r, 2) && has(&r, 3));
            assert_eq!(s.stores(Query), 3);
            assert!(!s.dir.join("q.0.log").exists());
            r.store(Function, [9; 32], b"test");
            drop(r);
            assert!(Store::new(d).lookup(Function, &[9; 32], b"test"));
        })
    }
    #[cfg(unix)]
    #[test]
    fn readonly() {
        use std::os::unix::fs::PermissionsExt;
        with_dir("ro", |d| {
            let s = Store::new(d);
            add(&s, 1);
            let lock = s.dir.join("lock");
            fs::set_permissions(&lock, fs::Permissions::from_mode(0o444)).unwrap();
            if File::options().append(true).open(&lock).is_err() {
                let r = Store::new(d);
                assert!(has(&r, 1));
                add(&r, 2);
                assert_eq!(r.stores(Query), 0);
            }
        });
    }
}
