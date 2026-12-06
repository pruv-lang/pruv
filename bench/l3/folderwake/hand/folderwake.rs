// Lair b7af0679, src/backend/folder-wait.ts:97-218 (pure parts only). Hand Rust shaped as the Pruv port.
// Sort shape copied from bench/l3/clipgroup (stable insertion sort over an index vector).

fn push_sorted(mut all: Vec<i64>, key: &[i64], index: usize) -> Vec<i64> {
    let mut at = all.len();
    all.push(index as i64);
    while at > 0 {
        let previous = all[at - 1];
        if key[previous as usize] <= key[index] {
            return all;
        }
        all[at] = previous;
        all[at - 1] = index as i64;
        at -= 1;
    }
    all
}

/// Order of the waiters in `wakeFolderWaiters`: indexes sorted ascending by `created` (Date.parse ms), ties keep input order.
pub fn wake_order(created: &[i64]) -> Vec<i64> {
    let n = created.len();
    assert!(n <= 20_000);
    let mut order = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        order = push_sorted(order, created, i);
        i += 1;
    }
    order
}

/// Pre-start decision of one waiter. 0 go on, 1 stop the whole wake (closing / maintenance), 2 pass this waiter over;
/// +16 when the session is added to `wakeSkipped` (preparing, not stopped). Flags are 0 / 1.
pub fn skip_code(closing: i64, maintenance: i64, preparing: i64, active: i64, restarting: i64, ending: i64,
                 hold_found: i64, update_running: i64, gone: i64) -> i64 {
    if closing != 0 || maintenance != 0 {
        return 1;
    }
    let marked = if preparing != 0 { 16 } else { 0 };
    if active != 0 || preparing != 0 || restarting != 0 || ending != 0 {
        return 2 + marked;
    }
    if hold_found != 0 && update_running != 0 {
        return 2;
    }
    if gone != 0 {
        return 2;
    }
    0
}

/// After the target check facts: 5 wait for the check, 6 drop the waiting item (schedule limit), 0 start.
/// `limit_stop` is only asked by the host when `check_pending` is 0 (the call has a side effect).
pub fn target_code(check_pending: i64, limit_stop: i64) -> i64 {
    if check_pending != 0 {
        return 5;
    }
    if limit_stop != 0 {
        return 6;
    }
    0
}

/// Engine-update hold prefix parse: `[found, start, end]` (byte offsets of the engine part, `slice(prefix.len)`).
/// Found only when the id starts with the prefix and the engine part is not empty (`''` is falsy in the TS).
pub fn hold_prefix(wait_id: &str, has_wait: i64, prefix: &str) -> Vec<i64> {
    let id = wait_id.as_bytes();
    let pre = prefix.as_bytes();
    let n = id.len();
    let m = pre.len();
    let mut out = Vec::with_capacity(3);
    let mut same = has_wait != 0 && m < n;
    let mut i = 0;
    while same && i < m {
        if id[i] != pre[i] {
            same = false;
        }
        i += 1;
    }
    if same {
        out.push(1);
        out.push(m as i64);
        out.push(n as i64);
    } else {
        out.push(0);
        out.push(0);
        out.push(0);
    }
    out
}

fn has_waiting(ids: &[i64], waiting: &[i64], item: i64) -> bool {
    let mut i = 0;
    while i < ids.len() {
        if ids[i] == item && waiting[i] != 0 {
            return true;
        }
        i += 1;
    }
    false
}

/// `dropWaiting` queue edit: `[changed, kept indexes...]`. No waiting item with that id: unchanged queue (changed 0, all indexes).
pub fn queue_after_drop(ids: &[i64], waiting: &[i64], item: i64) -> Vec<i64> {
    let n = ids.len();
    assert!(n <= 20_000 && waiting.len() == n);
    let changed = has_waiting(ids, waiting, item);
    let mut out = Vec::with_capacity(n + 1);
    out.push(if changed { 1 } else { 0 });
    let mut i = 0;
    while i < n {
        if !changed || ids[i] != item {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

/// `holdWaiting` queue edit: `[changed, held flag per item...]`; every item with that id becomes held (state, reason, waitingFor).
pub fn queue_after_hold(ids: &[i64], waiting: &[i64], item: i64) -> Vec<i64> {
    let n = ids.len();
    assert!(n <= 20_000 && waiting.len() == n);
    let changed = has_waiting(ids, waiting, item);
    let mut out = Vec::with_capacity(n + 1);
    out.push(if changed { 1 } else { 0 });
    let mut i = 0;
    while i < n {
        out.push(if changed && ids[i] == item { 1 } else { 0 });
        i += 1;
    }
    out
}
