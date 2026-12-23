//! One folder listing that stops at an entry cap or a deadline.
//!
//! Opening and reading run on a helper thread so a folder whose open or read
//! stalls (a slow network share) still returns at the deadline with what was
//! read. The caller picks the cap and the time; this module only runs the OS
//! calls and reports why it stopped.
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use super::{cancelled, enter_cancel, listed_entry, output, refuse, Cancel, Entry, CANCELLED};

// Opening and listing one folder needs little stack.
const STACK: usize = 256 * 1024;

enum End {
    Done,
    Cap,
    Time,
    Failed(io::Error),
}

struct Shared {
    state: Mutex<(Vec<Entry>, Option<End>)>,
    done: Condvar,
    // Set by the caller when it stops waiting; a late helper drops its folder.
    gone: AtomicBool,
}

/// List `path` until `max` entries are read, `time_ms` passes or the folder ends.
/// `limited` becomes 0 when the folder ended, 1 at the entry cap and 2 at the
/// deadline, keeping the entries read so far. A stalled open or read returns at
/// the deadline; its helper thread closes the folder when the call comes back.
/// err: the codes of `readdir` (no entries on failure), 2 for a negative cap or
/// time, 5 when cancelled (empty result).
pub fn readdir_bounded(path: &str, max: i64, time_ms: i64, flag: &Cancel, limited: &mut i64, err: &mut i64) -> Vec<Entry> {
    readdir_bounded_checked(path, max, time_ms, flag, limited, err, |_| {})
}

/// `readdir_bounded` with the generated representation guard on every entry.
pub fn readdir_bounded_checked(
    path: &str,
    max: i64,
    time_ms: i64,
    flag: &Cancel,
    limited: &mut i64,
    err: &mut i64,
    check: impl Fn(&Entry),
) -> Vec<Entry> {
    *limited = 0;
    if max < 0 || time_ms < 0 {
        refuse(err);
        return Vec::new();
    }
    if cancelled(flag) {
        *err = CANCELLED;
        return Vec::new();
    }
    let deadline = Instant::now() + Duration::from_millis(time_ms as u64);
    let shared = Arc::new(Shared {
        state: Mutex::new((Vec::new(), None)),
        done: Condvar::new(),
        gone: AtomicBool::new(false),
    });
    let helper = shared.clone();
    let stop = Cancel { state: flag.state.clone(), remaining: None };
    let dir = path.to_owned();
    let cap = max as usize;
    let spawned = std::thread::Builder::new()
        .name("pruv-readdir".into())
        .stack_size(STACK)
        .spawn(move || {
            let _scope = enter_cancel(&stop);
            let end = list(&dir, cap, deadline, &stop, &helper);
            let mut state = helper.state.lock().unwrap_or_else(|e| e.into_inner());
            state.1 = Some(end);
            helper.done.notify_one();
        });
    if let Err(e) = spawned {
        output::<()>(Err(e), err);
        return Vec::new();
    }
    let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
    while state.1.is_none() {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        state = shared.done.wait_timeout(state, deadline - now).unwrap_or_else(|e| e.into_inner()).0;
    }
    shared.gone.store(true, Ordering::Release);
    let end = state.1.take();
    let entries = std::mem::take(&mut state.0);
    drop(state);
    if cancelled(flag) {
        *err = CANCELLED;
        return Vec::new();
    }
    *limited = match end {
        Some(End::Done) => 0,
        Some(End::Cap) => 1,
        // No end yet means the helper is still inside a stalled call.
        Some(End::Time) | None => 2,
        Some(End::Failed(e)) => {
            output::<()>(Err(e), err);
            return Vec::new();
        }
    };
    *err = 0;
    for entry in &entries {
        check(entry);
    }
    entries
}

fn list(path: &str, cap: usize, deadline: Instant, stop: &Cancel, shared: &Shared) -> End {
    let mut dir = match std::fs::read_dir(path) {
        Ok(dir) => dir,
        Err(e) => return End::Failed(e),
    };
    let mut count = 0;
    loop {
        if shared.gone.load(Ordering::Acquire) {
            return End::Time;
        }
        if cancelled(stop) {
            return End::Failed(io::ErrorKind::Interrupted.into());
        }
        if count >= cap {
            return End::Cap;
        }
        if Instant::now() >= deadline {
            return End::Time;
        }
        let entry = match dir.next() {
            None => return End::Done,
            Some(item) => match item.and_then(listed_entry) {
                Ok(entry) => entry,
                Err(e) => return End::Failed(e),
            },
        };
        shared.state.lock().unwrap_or_else(|e| e.into_inner()).0.push(entry);
        count += 1;
    }
}
