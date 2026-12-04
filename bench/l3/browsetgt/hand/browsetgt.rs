// LMAP-DM hand Rust: Lair src/backend/browser-target.ts (2b94c19e) sentRemotely, browserCallExtras and the pure half of
// browserTargetOf; written first. The host flattens `SentFrom` to via codes (0 absent, 1 local, 2 remote, 3 ai; the
// root is 1 local or 2 remote), maps the op (1 list, 2 board-shot, 0 any other), answers `isNeutralFolder` and
// `withinPath` as flags, and builds the result objects. Lengths are JS `.length` (UTF-16 units) counted from UTF-8 bytes.
#![allow(dead_code)]

/// sentRemotely: the root of an AI chain (or the request itself) came from a remote device, or is a remote "run now".
pub fn sent_remotely(via: i64, root_via: i64, root_remote_run: i64) -> bool {
    let root = if via == 3 { root_via } else { via };
    root == 2 || (root == 1 && root_remote_run != 0)
}

/// Bits of the extra BrowserCall fields.
pub fn bit_remote() -> i64 { 1 }
pub fn bit_sent_from() -> i64 { 2 }
pub fn bit_port() -> i64 { 4 }

/// browserCallExtras: which of remote / sentFrom / port the host puts on the call.
pub fn call_extras(op: i64, candidates_true: i64, port_present: i64, via: i64, root_via: i64, root_remote_run: i64) -> i64 {
    let mut bits = 0;
    if sent_remotely(via, root_via, root_remote_run) {
        bits += bit_remote();
    }
    if op == 2 && via != 0 {
        bits += bit_sent_from();
    }
    if op == 1 && candidates_true != 0 && port_present != 0 {
        bits += bit_port();
    }
    bits
}

/// UTF-16 units of the UTF-8 char part starting with byte c.
fn width(c: i64) -> i64 {
    if c >= 128 && c < 192 {
        return 0;
    }
    if c >= 240 {
        return 2;
    }
    1
}

/// `s.length` (UTF-16 units).
fn units(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut n: i64 = 0;
    let mut k: i64 = 0;
    while k < b.len() as i64 {
        n += width(b[k as usize] as i64);
        k += 1;
    }
    n
}

/// The views loop of browserTargetOf: the index of the longest dir (units) among the views that are not removed, not
/// out of root, not a copy and within the folder; the first wins on a tie; -1 for none.
pub fn pick_worktree(removed: &[i64], out_of_root: &[i64], is_copy: &[i64], within_folder: &[i64], dirs: &Vec<String>) -> i64 {
    let mut best: i64 = -1;
    let mut best_units: i64 = 0;
    let mut i: i64 = 0;
    while i < removed.len() as i64 {
        let k = i as usize;
        if removed[k] == 0 && out_of_root[k] == 0 && is_copy[k] == 0 && within_folder[k] != 0 {
            let u = units(&dirs[k]);
            if best < 0 || u > best_units {
                best = i;
                best_units = u;
            }
        }
        i += 1;
    }
    best
}

/// deepest(): the index of the first longest project path (units) the host marked within; -1 for none.
pub fn deepest_project(within: &[i64], paths: &Vec<String>) -> i64 {
    let mut best: i64 = -1;
    let mut best_units: i64 = 0;
    let mut i: i64 = 0;
    while i < within.len() as i64 {
        let k = i as usize;
        if within[k] != 0 {
            let u = units(&paths[k]);
            if best < 0 || u > best_units {
                best = i;
                best_units = u;
            }
        }
        i += 1;
    }
    best
}
