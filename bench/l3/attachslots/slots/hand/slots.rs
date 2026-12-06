// run(): 0 take a slot now (used += 1), 1 wait in the queue, 2 refuse (closed or aborted: AbortError).
pub fn slot_enter(used: i64, closed: bool, aborted: bool, limit: i64) -> i64 {
    if closed || aborted {
        return 2;
    }
    if used >= limit {
        return 1;
    }
    0
}

// finally { if (counted) next() }: 0 nothing (a promoted task holds no slot), 1 hand the slot to the first waiter, 2 free it (used -= 1).
pub fn slot_finish(counted: bool, waiters: i64) -> i64 {
    if !counted {
        return 0;
    }
    if waiters > 0 {
        return 1;
    }
    2
}

// promote(key): how many waiters with that key start without a slot (the host maps string keys to ids).
pub fn slot_promote(keys: &[i64], key: i64) -> i64 {
    let n = keys.len();
    let mut hits: i64 = 0;
    let mut i: usize = 0;
    while i < n {
        if keys[i] == key {
            hits += 1;
        }
        i += 1;
    }
    hits
}

// clear(): closed = true and every waiter is stopped (AbortError); returns how many to stop.
pub fn slot_clear(waiters: i64) -> i64 {
    waiters
}
