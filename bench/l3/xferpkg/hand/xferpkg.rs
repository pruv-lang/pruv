// LMAP-FH hand Rust: Lair efbc399e src/backend/transfer/package.ts, the decision halves of MAGIC / MAX_BYTES /
// MAX_HEADER / KEEP_MS (l17-20), safeId (l21-24, the ID regex of schema.ts l12 as a constant byte check), openPackage's
// checks (l250-288) and sweepTransferPackages' age decision (l319-337). The host (harness.rs) keeps the fs calls, the
// manifest parse, sessionBlobName, the validators and the clock, and passes per-field columns.
// Problem codes: -1 transfer-invalid-size, -2 transfer-invalid-header, -3 transfer-invalid-blob,
// -4 transfer-duplicate-item, -5 transfer-invalid-file, -9 host columns inconsistent (unreachable from the oracle).
// Kind codes (picklist order): 0 notes, 1 boards, 2 sessions, 3 pane-sets, 4 folder, 5 skills, 6 mcp. Key indexes of
// `counts` in the TS `keys` order: 0 notes, 1 boards, 2 sessions, 3 paneSets, 4 folder, 5 skills, 6 mcp; a count is -1
// when the field is absent, else the array length (folder: 0 when present).
#![allow(dead_code)]
use std::collections::HashSet;

// ---------------------------------------------------------------- constants (l17-20)
pub fn magic() -> &'static str {
    return "LAIRPKG1";
}

pub fn max_bytes() -> i64 {
    return 2147483648;
}

pub fn max_header() -> i64 {
    return 67108864;
}

pub fn keep_ms() -> i64 {
    return 86400000;
}

// ---------------------------------------------------------------- safeId (l21-24)
/// one char of `[a-zA-Z0-9_-]`
fn id_byte(b: i64) -> bool {
    return (b >= 97 && b <= 122) || (b >= 65 && b <= 90) || (b >= 48 && b <= 57) || b == 95 || b == 45;
}

/// `ID.test(id)` with ID = /^[a-zA-Z0-9_-]{1,200}$/
pub fn safe_id(id: &str) -> bool {
    let t = id.as_bytes();
    let n = t.len() as i64;
    if n < 1 || n > 200 {
        return false;
    }
    let mut i: i64 = 0;
    while i < n {
        if !id_byte(t[i as usize] as i64) {
            return false;
        }
        i = i + 1;
    }
    return true;
}

// ---------------------------------------------------------------- openPackage: size and header (l253-257)
/// the header length, or -1 (size) / -2 (header); `prefix` holds the 12 bytes `readExact(fd, 12, 0)` returns
pub fn header_problem(size: i64, prefix: &[u8]) -> i64 {
    if size < 12 || size > max_bytes() {
        return -1;
    }
    let m = magic().as_bytes();
    let mut same = true;
    let mut k: i64 = 0;
    while k < 8 {
        if prefix[k as usize] != m[k as usize] {
            same = false;
        }
        k = k + 1;
    }
    let length: i64 = ((prefix[8] as i64) << 24) + ((prefix[9] as i64) << 16) + ((prefix[10] as i64) << 8) + (prefix[11] as i64);
    if !same || length > max_header() || length + 12 > size {
        return -2;
    }
    return length;
}

// ---------------------------------------------------------------- openPackage: kind (l261-272)
/// `held(key)`: folder / paneSets by presence, the rest by a non-zero length
fn held(key: i64, count: i64) -> bool {
    if key == 3 || key == 4 {
        return count >= 0;
    }
    return count > 0;
}

/// the `allowed` list each kind passes to `only`
fn allowed(kind: i64, key: i64) -> bool {
    return key == kind || (kind == 3 && key == 2);
}

/// `only(...allowed)`: every key outside the kind's list is not held
fn only(kind: i64, counts: &[i64]) -> bool {
    let mut key: i64 = 0;
    while key < 7 {
        if !allowed(kind, key) && held(key, counts[key as usize]) {
            return false;
        }
        key = key + 1;
    }
    return true;
}

/// `kindOk` (false = transfer-invalid-kind); `blobs` is `manifest.blobs.length`
pub fn kind_ok(kind: i64, counts: &[i64], blobs: i64) -> bool {
    if counts.len() != 7 || kind < 0 || kind > 6 {
        return false;
    }
    if kind == 4 {
        return counts[4] >= 0 && only(4, counts);
    }
    if counts[4] >= 0 {
        return false;
    }
    if kind == 0 {
        return counts[0] >= 0 && only(0, counts) && blobs == 0;
    }
    if kind == 1 {
        return counts[1] == 1 && only(1, counts);
    }
    if kind == 5 {
        return counts[5] > 0 && only(5, counts);
    }
    if kind == 6 {
        return counts[6] > 0 && only(6, counts) && blobs == 0;
    }
    if kind == 2 {
        return counts[2] >= 0 && only(2, counts);
    }
    return counts[2] >= 0 && counts[3] >= 0 && only(3, counts);
}

// ---------------------------------------------------------------- openPackage: blobs (l273-281)
fn own(s: &str) -> String {
    s.to_owned()
}

/// 0, -3 (a blob), -1 (the total size) or -9; `session_ok[i]` is the host's `sessionBlobName(blobs[i].name)`;
/// `size` / `header` passed header_problem
pub fn blobs_problem(names: &[String], offsets: &[i64], bytes: &[i64], session_ok: &[bool], kind: i64, size: i64,
                     header: i64) -> i64 {
    let n = names.len();
    if offsets.len() != n || bytes.len() != n || session_ok.len() != n {
        return -9;
    }
    let sess = kind == 2 || kind == 3;
    let mut seen: HashSet<String> = HashSet::new();
    let mut end: i64 = 0;
    let mut i: usize = 0;
    while i < n {
        if bytes[i] < 0 {
            return -9;
        }
        if !seen.insert(own(&names[i])) || offsets[i] != end || bytes[i] > size - 12 - header - end || sess != session_ok[i] {
            return -3;
        }
        end = end + bytes[i];
        i = i + 1;
    }
    if 12 + header + end != size {
        return -1;
    }
    return 0;
}

// ---------------------------------------------------------------- openPackage: items (l282-287)
/// `sourceId.toLowerCase()` over ASCII ids (the parse checked them against ID first; items_problem re-checks it)
fn fold_own(s: &str) -> String {
    if s.len() > 200 {
        return String::new();
    }
    let t = s.as_bytes();
    let mut o = String::with_capacity(t.len());
    let mut i: usize = 0;
    while i < t.len() {
        let b = t[i];
        if b >= 65 && b <= 90 {
            o.push((b + 32) as char);
        } else {
            o.push(b as char);
        }
        i = i + 1;
    }
    return o;
}

/// the count of decimal digits of `String(v)` for v >= 0
fn digits(v: i64) -> i64 {
    let mut d: i64 = 1;
    let mut x = v;
    while x >= 10 && d < 19 {
        x = x / 10;
        d = d + 1;
    }
    return d;
}

/// `name.startsWith(`${id}/${version}-`)` (implies the `${id}/` check) as byte compares, no joined text
fn file_named(name: &str, id: &str, version: i64) -> bool {
    let (t, s) = (name.as_bytes(), id.as_bytes());
    let (n, m) = (t.len() as i64, s.len() as i64);
    let d = digits(version);
    if n < m + d + 2 {
        return false;
    }
    let mut k: i64 = 0;
    while k < m {
        if t[k as usize] != s[k as usize] {
            return false;
        }
        k = k + 1;
    }
    if t[m as usize] != 47 || t[(m + d + 1) as usize] != 45 {
        return false;
    }
    let mut v = version;
    let mut j: i64 = 0;
    while j < d {
        if t[(m + d - j) as usize] as i64 != 48 + v % 10 {
            return false;
        }
        v = v / 10;
        j = j + 1;
    }
    return true;
}

/// 0, -4, -5 or -9 over the items `[...notes, ...boards[0].cards]`: per item its id, version (notes 0) and files
/// count (notes 0); `file_names` holds every item's files in order
pub fn items_problem(source_ids: &[String], versions: &[i64], file_counts: &[i64], file_names: &[String]) -> i64 {
    let n = source_ids.len();
    if versions.len() != n || file_counts.len() != n {
        return -9;
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut at: usize = 0;
    let mut i: usize = 0;
    while i < n {
        if versions[i] < 0 || file_counts[i] < 0 || file_counts[i] as usize > file_names.len() - at {
            return -9;
        }
        if !safe_id(&source_ids[i]) {
            return -9;
        }
        if !seen.insert(fold_own(&source_ids[i])) {
            return -4;
        }
        let stop = at + file_counts[i] as usize;
        while at < stop {
            if !file_named(&file_names[at], &source_ids[i], versions[i]) {
                return -5;
            }
            at = at + 1;
        }
        i = i + 1;
    }
    if at != file_names.len() {
        return -9;
    }
    return 0;
}

// ---------------------------------------------------------------- sweepTransferPackages (l319-337)
/// whether t equals lit, byte for byte
fn same(t: &str, lit: &str) -> bool {
    return t.as_bytes() == lit.as_bytes();
}

/// per entry 1 when `Date.now() - mtimeMs > KEEP_MS`; `mtimes` are floor(mtimeMs)
pub fn sweep_old(now: i64, mtimes: &[i64]) -> Vec<i64> {
    let cut = now - keep_ms();
    let mut out: Vec<i64> = Vec::with_capacity(mtimes.len());
    let mut i: usize = 0;
    while i < mtimes.len() {
        if mtimes[i] < cut {
            out.push(1);
        } else {
            out.push(0);
        }
        i = i + 1;
    }
    return out;
}

/// `stat.isDirectory() && name === 'stage' && side === 'in'` (side 0 in, 1 out)
pub fn stage_dir(side: i64, is_dir: bool, name: &str) -> bool {
    return is_dir && same(name, "stage") && side == 0;
}
