// LMAP-NS hand Rust: pure parts of src/backend/sync-owner.ts at Lair ec8f9b03 (the home project pick of
// `transferSyncOwner` and the per-session stamp decision of `stampSyncOwners`). Walks indexes as usize; the i64 entry
// values are the boundary only (LMAPHE-S1).

// `filter(within).sort((a, b) => b.path.length - a.path.length)[0]` (23): the longest containing project, the first of
// equal lengths (the sort is stable). -1 none. `path_lens` are UTF-16 lengths the host counted (KD-2).
pub fn home_pick(path_lens: &[i64], within_flags: &[i64]) -> i64 {
    let n = path_lens.len();
    let mut best: i64 = -1;
    let mut best_len: i64 = 0;
    let mut i = 0usize;
    while i < n {
        if within_flags[i] != 0 && (best < 0 || path_lens[i] > best_len) {
            best = i as i64;
            best_len = path_lens[i];
        }
        i += 1;
    }
    best
}

// stampSyncOwners per session (50-53): 0 skip, 1 stamp.
pub fn stamp_verdict(temporary: bool, terminal: bool, has_sync: bool, owner_is_device: bool, owner_is_previous: bool, name_same: bool) -> i64 {
    if temporary || terminal { return 0; }
    if has_sync && !owner_is_device && !owner_is_previous { return 0; }
    if has_sync && owner_is_device && name_same { return 0; }
    1
}

// The verdicts of every session of one `stampSyncOwners` call (49-58), flags as 0 / non-zero.
pub fn stamp_batch(temporary: &[i64], terminal: &[i64], has_sync: &[i64], owner_is_device: &[i64], owner_is_previous: &[i64], name_same: &[i64]) -> Vec<i64> {
    let n = temporary.len();
    let mut out: Vec<i64> = Vec::with_capacity(n);
    let mut k = 0usize;
    while k < n {
        out.push(stamp_verdict(temporary[k] != 0, terminal[k] != 0, has_sync[k] != 0, owner_is_device[k] != 0, owner_is_previous[k] != 0, name_same[k] != 0));
        k += 1;
    }
    out
}
