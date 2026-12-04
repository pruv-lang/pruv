// LMAP-DO hand Rust: Lair 2b94c19e src/backend/session-folder-order.ts, `sortedFolders` and the check and plan half of
// `reorderSessionFolders`. Folders are per-field lists in Map iteration order: has_order[i] (1 = `order` present),
// order[i], created_at[i], ids[i]. Results are folder indices; the host keeps the records, the WireError texts and the
// save / set / changed side effects.
use std::collections::HashMap;

// x.cmp(y) on the bytes as -1 / 0 / 1 (no str ordering in Pruv, LMAPDR-G1: the same byte loop on both sides)
fn cmp_text(x: &[u8], y: &[u8]) -> i64 {
    let mut q = 0;
    while q < x.len() && q < y.len() && x[q] == y[q] {
        q += 1;
    }
    if q == x.len() {
        return if q == y.len() { 0 } else { -1 };
    }
    if q == y.len() || x[q] > y[q] { 1 } else { -1 }
}

// the sortedFolders comparator is > 0: folders with an order first, by order, then createdAt, then id
fn sorts_after(has_order: &[i64], order: &[i64], created_at: &[String], ids: &[String], a: i64, b: i64) -> bool {
    let (a, b) = (a as usize, b as usize);
    if has_order[a] != has_order[b] {
        return has_order[a] != 1;
    }
    let oa = if has_order[a] == 1 { order[a] } else { 0 };
    let ob = if has_order[b] == 1 { order[b] } else { 0 };
    if oa != ob {
        return oa > ob;
    }
    let c = cmp_text(created_at[a].as_bytes(), created_at[b].as_bytes());
    if c != 0 {
        return c > 0;
    }
    cmp_text(ids[a].as_bytes(), ids[b].as_bytes()) > 0
}

// Array.prototype.sort is stable: a bottom-up merge sort of folder indices, the left run first on ties
fn stable_order(order_in: Vec<i64>, has_order: &[i64], order: &[i64], created_at: &[String], ids: &[String]) -> Vec<i64> {
    let n = order_in.len();
    let mut src = order_in;
    let mut width = 1;
    while width < n {
        let mut dst: Vec<i64> = Vec::new();
        dst.reserve(n);
        let mut lo = 0;
        while lo < n {
            let mid = if lo + width < n { lo + width } else { n };
            let hi = if mid + width < n { mid + width } else { n };
            let mut i = lo;
            let mut j = mid;
            while i < mid || j < hi {
                if j >= hi || (i < mid && !sorts_after(has_order, order, created_at, ids, src[i], src[j])) {
                    dst.push(src[i]);
                    i += 1;
                } else {
                    dst.push(src[j]);
                    j += 1;
                }
            }
            lo = hi;
        }
        src = dst;
        width *= 2;
    }
    src
}

// sortedFolders: folder indices in sorted order
pub fn sorted_folders(has_order: &[i64], order: &[i64], created_at: &[String], ids: &[String]) -> Vec<i64> {
    let n = ids.len();
    let mut all: Vec<i64> = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        all.push(i as i64);
        i += 1;
    }
    stable_order(all, has_order, order, created_at, ids)
}

pub struct Check {
    pub code: i64,
    pub at: i64,
    pub picked: Vec<i64>,
}

// the reorderSessionFolders check loop: 0 ok, 1 not found, 2 duplicate at position `at`; marks the picked folders in seen
fn check(ids: &[String], folder_ids: &[String], seen: &mut [bool]) -> Check {
    let n = ids.len();
    let mut index: HashMap<&str, i64> = HashMap::new();
    let mut i = 0;
    while i < n {
        index.insert(ids[i].as_str(), i as i64);
        i += 1;
    }
    let mut picked: Vec<i64> = Vec::with_capacity(n);
    let mut p = 0;
    while p < folder_ids.len() {
        match index.get(folder_ids[p].as_str()) {
            None => return Check { code: 1, at: p as i64, picked: Vec::new() },
            Some(&f) => {
                if seen[f as usize] {
                    return Check { code: 2, at: p as i64, picked: Vec::new() };
                }
                seen[f as usize] = true;
                picked.push(f);
            }
        }
        p += 1;
    }
    Check { code: 0, at: -1, picked }
}

// the new order: the picked folders, then the rest in sorted order; `picked` holds it when code is 0
fn plan(has_order: &[i64], order: &[i64], created_at: &[String], ids: &[String], folder_ids: &[String]) -> Check {
    let n = ids.len();
    let mut seen = vec![false; n];
    let c = check(ids, folder_ids, &mut seen);
    if c.code != 0 {
        return c;
    }
    let mut next = c.picked;
    let sorted = sorted_folders(has_order, order, created_at, ids);
    let mut q = 0;
    while q < sorted.len() {
        let f = sorted[q];
        if !seen[f as usize] {
            next.push(f);
        }
        q += 1;
    }
    Check { code: 0, at: -1, picked: next }
}

pub fn reorder_check(ids: &[String], folder_ids: &[String]) -> i64 {
    let mut seen = vec![false; ids.len()];
    check(ids, folder_ids, &mut seen).code
}

pub fn reorder_bad_index(ids: &[String], folder_ids: &[String]) -> i64 {
    let mut seen = vec![false; ids.len()];
    check(ids, folder_ids, &mut seen).at
}

// folder indices in the new order (position = the new `order`); empty when the check fails
pub fn reorder_plan(has_order: &[i64], order: &[i64], created_at: &[String], ids: &[String], folder_ids: &[String]) -> Vec<i64> {
    plan(has_order, order, created_at, ids, folder_ids).picked
}

// the folders the save loop writes, in save order: stored order absent or different from the new position
pub fn reorder_changed(has_order: &[i64], order: &[i64], created_at: &[String], ids: &[String], folder_ids: &[String]) -> Vec<i64> {
    let next = plan(has_order, order, created_at, ids, folder_ids).picked;
    let mut out: Vec<i64> = Vec::new();
    let mut p = 0;
    while p < next.len() {
        let f = next[p] as usize;
        if !(has_order[f] == 1 && order[f] == p as i64) {
            out.push(next[p]);
        }
        p += 1;
    }
    out
}
