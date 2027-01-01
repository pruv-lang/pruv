//! Batched lstat and readdir over a small pool of helper threads.
//!
//! One synchronous call fans its paths out to `workers` threads (the caller is
//! one of them) and returns the results in input order. The caller decides the
//! worker count and the batch size; this module only runs the OS calls.
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use super::{cancelled, enter_cancel, lstat, read_entries, refuse, Cancel, Entry, Info, CANCELLED};

/// Upper bound for `workers`, including the calling thread.
pub const MAX_WORKERS: i64 = 64;
// Helpers left idle this long exit; the next batch starts them again.
const IDLE: Duration = Duration::from_secs(30);
// lstat and readdir need little stack (Windows reparse reads use the heap).
const STACK: usize = 256 * 1024;

/// One batch shared with helpers. `work` is only dereferenced between a
/// successful `enter` and the matching `leave`, and the caller waits for every
/// such section to end before its borrow does.
struct Batch {
    work: *const (dyn Fn() + Sync),
    state: Mutex<(bool, usize)>,
    idle: Condvar,
}

// SAFETY: `work` points to a `Sync` closure and is only used under the
// enter/leave protocol above, which keeps it alive for every use.
unsafe impl Send for Batch {}
unsafe impl Sync for Batch {}

impl Batch {
    fn enter(&self) -> bool {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.0 {
            return false;
        }
        state.1 += 1;
        true
    }

    fn leave(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.1 -= 1;
        if state.1 == 0 {
            self.idle.notify_all();
        }
    }

    // Refuse new helpers, then wait for the ones inside to leave.
    fn close(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.0 = true;
        while state.1 > 0 {
            state = self.idle.wait(state).unwrap_or_else(|e| e.into_inner());
        }
    }
}

struct Pool {
    queue: Mutex<(VecDeque<Arc<Batch>>, usize)>,
    ready: Condvar,
}

fn pool() -> &'static Pool {
    static POOL: OnceLock<Pool> = OnceLock::new();
    POOL.get_or_init(|| Pool { queue: Mutex::new((VecDeque::new(), 0)), ready: Condvar::new() })
}

fn helper(pool: &'static Pool) {
    loop {
        let batch = {
            let mut queue = pool.queue.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(batch) = queue.0.pop_front() {
                    break batch;
                }
                let (next, wait) = pool.ready.wait_timeout(queue, IDLE).unwrap_or_else(|e| e.into_inner());
                queue = next;
                if wait.timed_out() && queue.0.is_empty() {
                    queue.1 -= 1;
                    return;
                }
            }
        };
        if batch.enter() {
            // SAFETY: entered, so the caller has not returned from `run`.
            let work = unsafe { &*batch.work };
            let _ = catch_unwind(AssertUnwindSafe(work));
            batch.leave();
        }
    }
}

// Offer `helpers` tickets for one batch, starting threads up to that count.
fn offer(batch: &Arc<Batch>, helpers: usize) {
    let pool = pool();
    let mut queue = pool.queue.lock().unwrap_or_else(|e| e.into_inner());
    while queue.1 < helpers {
        let started = std::thread::Builder::new()
            .name("pruv-fs-batch".into())
            .stack_size(STACK)
            .spawn(move || helper(pool));
        if started.is_err() {
            break;
        }
        queue.1 += 1;
    }
    for _ in 0..helpers {
        queue.0.push_back(batch.clone());
    }
    drop(queue);
    pool.ready.notify_all();
}

// Run `each(i)` for every i below n on up to `workers` threads, then return
// the slots in order. None when cancelled or when an item did not finish.
fn run<R: Send + Sync>(n: usize, workers: usize, flag: &Cancel, each: impl Fn(usize) -> R + Sync) -> Option<Vec<R>> {
    let slots: Vec<OnceLock<R>> = (0..n).map(|_| OnceLock::new()).collect();
    let next = AtomicUsize::new(0);
    let work = || {
        let _scope = enter_cancel(flag);
        loop {
            if cancelled(flag) {
                return;
            }
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= n {
                return;
            }
            let _ = slots[i].set(each(i));
        }
    };
    let helpers = workers.min(n).saturating_sub(1);
    if helpers == 0 {
        work();
    } else {
        let shared: &(dyn Fn() + Sync) = &work;
        // SAFETY: lifetime erased only for helpers; `close` below waits until
        // no helper is inside `work` and refuses later tickets.
        let shared: *const (dyn Fn() + Sync + 'static) = unsafe { std::mem::transmute(shared) };
        let batch = Arc::new(Batch { work: shared, state: Mutex::new((false, 0)), idle: Condvar::new() });
        offer(&batch, helpers);
        let _ = catch_unwind(AssertUnwindSafe(&work));
        batch.close();
    }
    slots.into_iter().map(OnceLock::into_inner).collect()
}

// Split a NUL-terminated path list. None for invalid UTF-8.
fn split(paths: &[u8]) -> Option<Vec<&str>> {
    let body = match paths.split_last() {
        None => return Some(Vec::new()),
        Some((&0, body)) => body,
        Some(_) => return None,
    };
    body.split(|&b| b == 0).map(|p| std::str::from_utf8(p).ok()).collect()
}

fn setup<'a>(paths: &'a [u8], workers: i64, err: &mut i64) -> Option<Vec<&'a str>> {
    *err = 0;
    if !(1..=MAX_WORKERS).contains(&workers) {
        refuse(err);
        return None;
    }
    let list = split(paths);
    if list.is_none() {
        refuse(err);
    }
    list
}

fn missing() -> Info {
    Info {
        kind: 0, size: 0, mtime_ms: 0.0, mode: 0, uid: 0, mtime_ns: 0, ctime_ns: 0, atime_ns: 0, nlink: 0,
        dev_hi: 0, dev_lo: 0, ino_hi: 0, ino_lo: 0,
    }
}

/// lstat every NUL-terminated path in `paths` on up to `workers` threads.
/// One Info per path in order; a failed path has kind 0 and zero fields.
/// err: 0, 2 for invalid input or an unfinished item, 5 when cancelled (empty result).
pub fn lstat_many(paths: &[u8], workers: i64, flag: &Cancel, err: &mut i64) -> Vec<Info> {
    let Some(list) = setup(paths, workers, err) else { return Vec::new() };
    let found = run(list.len(), workers as usize, flag, |i| {
        let mut e = 0;
        lstat(list[i], &mut e).unwrap_or_else(missing)
    });
    finish(found, flag, err).unwrap_or_default()
}

/// readdir every NUL-terminated folder in `paths` on up to `workers` threads.
/// Entries of all folders are concatenated in input order. `ends` is replaced
/// with two values per folder: the end index of its entries and its readdir
/// error (0, or the codes of `readdir`, with no entries on failure).
pub fn readdir_many(paths: &[u8], workers: i64, flag: &Cancel, ends: &mut Vec<i64>, err: &mut i64) -> Vec<Entry> {
    readdir_many_checked(paths, workers, flag, ends, err, |_| {})
}

/// `readdir_many` with the generated representation guard on every entry.
pub fn readdir_many_checked(
    paths: &[u8],
    workers: i64,
    flag: &Cancel,
    ends: &mut Vec<i64>,
    err: &mut i64,
    check: impl Fn(&Entry),
) -> Vec<Entry> {
    ends.clear();
    let Some(list) = setup(paths, workers, err) else { return Vec::new() };
    let found = run(list.len(), workers as usize, flag, |i| {
        let mut e = 0;
        let items = read_entries(list[i], || cancelled(flag), &mut e, |_| {});
        (items, e)
    });
    let Some(found) = finish(found, flag, err) else { return Vec::new() };
    let mut out = Vec::with_capacity(found.iter().map(|f| f.0.len()).sum());
    for (items, e) in found {
        for item in items {
            check(&item);
            out.push(item);
        }
        ends.push(out.len() as i64);
        ends.push(e);
    }
    out
}

// Cancellation wins over a partial result; an unfinished item is a failure.
fn finish<T>(found: Option<Vec<T>>, flag: &Cancel, err: &mut i64) -> Option<Vec<T>> {
    if cancelled(flag) {
        *err = CANCELLED;
        return None;
    }
    if found.is_none() {
        refuse(err);
    }
    found
}
