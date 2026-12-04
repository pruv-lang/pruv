// LMAP-AO hand Rust (written first): Lair 6b68cbdf src/backend/unified-diff.ts, the whole file: stripPrefix (private,
// ported as an entry for the judge), withPatchPaths, summarizeDiff. FileChangeSummary is copied from
// src/shared/turn-parts.ts:4 with `kind` as an i64 code. Text is UTF-8 (`&str`); `===` on strings is byte equality.
// `trim()` and `\S` use ASCII whitespace 9..13 and 32 (KD-1). README.md has the rows.
#![allow(dead_code)]

// `kind: 'added' | 'deleted' | 'renamed' | 'modified'`
fn kind_modified() -> i64 { 0 }
fn kind_added() -> i64 { 1 }
fn kind_deleted() -> i64 { 2 }
fn kind_renamed() -> i64 { 3 }

// A hunk count of 2^53 or more saturates here: a count only goes down by one per line, so any count above the line
// count of the diff acts the same (JS `Number` keeps such counts >= 2^53 too).
pub const COUNT_CAP: i64 = 9007199254740992;

// The longest String (2^40 bytes); a longer `/` + path is never built (the check is never true at run time).
pub const STRING_MAX: usize = 1099511627776;

pub struct FileChangeSummary {
    pub path: String,
    pub kind: i64,
    pub added: i64,
    pub removed: i64,
}

// `type Entry = Omit<FileChangeSummary, 'path'> & { path: string; oldPath?: string }`
struct Entry {
    path: String,
    kind: i64,
    added: i64,
    removed: i64,
    old_path: Option<String>,
}

pub struct Summary {
    pub changes: Vec<FileChangeSummary>,
    pub dropped: i64,
}

// ---------------------------------------------------------------- text helpers
// `\s` / `trim()` by ASCII (KD-1).
fn is_space(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

// `t[at..hi]` starts with `p`.
fn has_at(t: &str, at: usize, hi: usize, p: &str) -> bool {
    at + p.len() <= hi && &t.as_bytes()[at..at + p.len()] == p.as_bytes()
}

// The end of the line that starts at `a` (the next `\n`, or the end of the text).
fn line_end(s: &str, a: usize) -> usize {
    let b = s.as_bytes();
    let mut k = a;
    while k < b.len() && b[k] != b'\n' {
        k += 1;
    }
    k
}

fn trim_lo(s: &str, a: usize, b: usize) -> usize {
    let t = s.as_bytes();
    let mut lo = a;
    while lo < b && is_space(t[lo]) {
        lo += 1;
    }
    lo
}

fn trim_hi(s: &str, lo: usize, b: usize) -> usize {
    let t = s.as_bytes();
    let mut hi = b;
    while hi > lo && is_space(t[hi - 1]) {
        hi -= 1;
    }
    hi
}

// `.replace(/\t.*$/, '')` on `s[lo..hi]`: `.` stops at a line terminator (LF, CR, U+2028, U+2029) and `$` is the end
// of the text, so the cut is at the first tab after the last terminator; the end when there is none.
fn tab_cut(s: &str, lo: usize, hi: usize) -> usize {
    let t = s.as_bytes();
    let mut from = lo;
    let mut k = lo;
    while k < hi {
        if t[k] == 10 || t[k] == 13 {
            from = k + 1;
        } else if t[k] == 0xE2 && k + 2 < hi && t[k + 1] == 0x80 && (t[k + 2] == 0xA8 || t[k + 2] == 0xA9) {
            from = k + 3;
        }
        k += 1;
    }
    let mut cut = from;
    while cut < hi && t[cut] != 9 {
        cut += 1;
    }
    cut
}

// s[lo..hi]; the cuts are next to ASCII bytes or at the ends of a line, so the check is never false on a str.
fn copy_span(s: &str, lo: usize, hi: usize) -> String {
    if s.is_char_boundary(lo) && s.is_char_boundary(hi) {
        return s[lo..hi].to_string();
    }
    String::new()
}

// ---------------------------------------------------------------- stripPrefix
// `stripPrefix(s[a..b])`.
fn strip_prefix_at(s: &str, a: usize, b: usize) -> String {
    let lo = trim_lo(s, a, b);
    let hi = tab_cut(s, lo, trim_hi(s, lo, b));
    if hi - lo == 9 && has_at(s, lo, hi, "/dev/null") {
        return copy_span(s, lo, hi);
    }
    if has_at(s, lo, hi, "a/") || has_at(s, lo, hi, "b/") {
        return copy_span(s, lo + 2, hi);
    }
    copy_span(s, lo, hi)
}

pub fn strip_prefix(value: &str) -> String {
    strip_prefix_at(value, 0, value.len())
}

fn is_dev_null(p: &str) -> bool {
    p == "/dev/null"
}

// ---------------------------------------------------------------- withPatchPaths
// `.length` in UTF-16 units: one per char below U+10000 and two above (a lead byte >= 0xF0).
fn utf16_len(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut units: i64 = 0;
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if c >= 0xF0 {
            units += 2;
        } else if c < 0x80 || c >= 0xC0 {
            units += 1;
        }
        k += 1;
    }
    units
}

// `path.replace(/\\/g, '/')`, after `pre` (one allocation).
fn slashed(pre: &str, path: &str) -> String {
    if pre.len() + path.len() > STRING_MAX {
        return String::new();
    }
    let mut out = String::with_capacity(pre.len() + path.len());
    out.push_str(pre);
    let b = path.as_bytes();
    let mut a = 0;
    let mut k = 0;
    while k < b.len() {
        if b[k] == b'\\' {
            out.push_str(&path[a..k]);
            out.push_str("/");
            a = k + 1;
        }
        k += 1;
    }
    out.push_str(&path[a..]);
    out
}

fn ends_with(s: &str, suffix: &str) -> bool {
    s.len() >= suffix.len() && has_at(s, s.len() - suffix.len(), s.len(), suffix)
}

fn contains(list: &[String], s: &str) -> bool {
    let mut k = 0;
    while k < list.len() {
        if list[k] == s {
            return true;
        }
        k += 1;
    }
    false
}

fn copy_text(s: &str) -> String {
    s.to_string()
}

// `isRepoRoot(match.slice(0, -suffix.length))`; the cut is at the `/` or `\\` that starts the matched suffix.
fn under_root(roots: &[String], u: &str, suffix_len: usize) -> bool {
    if u.len() < suffix_len || suffix_len == 0 {
        return false;
    }
    let cut = u.len() - suffix_len;
    if u.as_bytes()[cut] != b'/' && u.as_bytes()[cut] != b'\\' {
        return false;
    }
    contains(roots, &u[..cut])
}

// `changes` comes as its paths (the only field read or replaced; the other fields are copied through by the caller),
// `isRepoRoot` as the list of paths it says true for. The result is the new paths, in the same order.
pub fn with_patch_paths(paths: &[String], patched: &[String], roots: &[String]) -> Vec<String> {
    let mut result: Vec<String> = Vec::with_capacity(paths.len());
    if patched.is_empty() {
        let mut k = 0;
        while k < paths.len() {
            result.push(copy_text(&paths[k]));
            k += 1;
        }
        return result;
    }
    // `[...new Set(patched)]`: first occurrence order
    let mut unique: Vec<String> = Vec::new();
    let mut k = 0;
    while k < patched.len() {
        if !contains(&unique, &patched[k]) {
            unique.push(copy_text(&patched[k]));
        }
        k += 1;
    }
    let mut flat: Vec<String> = Vec::with_capacity(unique.len());
    let mut used: Vec<bool> = Vec::with_capacity(unique.len());
    k = 0;
    while k < unique.len() {
        flat.push(slashed("", &unique[k]));
        used.push(false);
        k += 1;
    }
    // `order`: indices by path length, longest first; stable (insertion sort, O(n^2) like the matching below)
    let mut lens: Vec<i64> = Vec::with_capacity(paths.len());
    let mut order: Vec<usize> = Vec::with_capacity(paths.len());
    k = 0;
    while k < paths.len() {
        lens.push(utf16_len(&paths[k]));
        order.push(k);
        let mut at = order.len() - 1;
        while at > 0 && lens[order[at - 1]] < lens[k] {
            order[at] = order[at - 1];
            at -= 1;
        }
        order[at] = k;
        k += 1;
    }
    // chosen[i]: the index in `unique` that replaces paths[i], or -1
    let mut chosen: Vec<i64> = vec![-1; paths.len()];
    let mut o = 0;
    while o < order.len() {
        let index = order[o];
        let suffix = slashed("/", &paths[index]);
        let mut matches: Vec<usize> = Vec::new();
        let mut at = 0;
        while at < flat.len() {
            if !used[at] && ends_with(&flat[at], &suffix) {
                matches.push(at);
            }
            at += 1;
        }
        if !matches.is_empty() {
            let mut found = matches[0];
            if matches.len() > 1 {
                let mut m = 0;
                while m < matches.len() {
                    if under_root(roots, &unique[matches[m]], suffix.len()) {
                        found = matches[m];
                        break;
                    }
                    m += 1;
                }
            }
            used[found] = true;
            chosen[index] = found as i64;
        }
        o += 1;
    }
    k = 0;
    while k < paths.len() {
        if chosen[k] >= 0 {
            result.push(copy_text(&unique[chosen[k] as usize]));
        } else {
            result.push(copy_text(&paths[k]));
        }
        k += 1;
    }
    result
}

// ---------------------------------------------------------------- summarizeDiff
// `/^diff --git (\S+) (\S+)$/` on s[a..b]: the start of the second group, or 0 when the line does not match.
fn git_second(s: &str, a: usize, b: usize) -> usize {
    let t = s.as_bytes();
    let from = a + 11;
    let mut p = from;
    while p < b && !is_space(t[p]) {
        p += 1;
    }
    if p == from || p + 1 >= b || t[p] != b' ' {
        return 0;
    }
    let mut q = p + 1;
    while q < b && !is_space(t[q]) {
        q += 1;
    }
    if q < b {
        return 0;
    }
    p + 1
}

// The end of a run of ASCII digits from `k`.
fn digits_end(s: &str, k: usize, b: usize) -> usize {
    let t = s.as_bytes();
    let mut e = k;
    while e < b && t[e] >= b'0' && t[e] <= b'9' {
        e += 1;
    }
    e
}

// `Number(digits)`, saturated at COUNT_CAP.
fn count(s: &str, k: usize, e: usize) -> i64 {
    let t = s.as_bytes();
    let mut v: i64 = 0;
    let mut i = k;
    while i < e {
        v = v * 10 + (t[i] - b'0') as i64;
        if v > COUNT_CAP {
            v = COUNT_CAP;
        }
        i += 1;
    }
    v
}

// `/^@@ -\d+(?:,(\d+))? \+\d+(?:,(\d+))? @@/` on s[a..b] (the regex is deterministic: digits, `,` and ` ` differ).
struct Hunk {
    ok: bool,
    old: i64,
    new: i64,
}

fn hunk_at(s: &str, a: usize, b: usize) -> Hunk {
    let t = s.as_bytes();
    let none = Hunk { ok: false, old: 0, new: 0 };
    if !has_at(s, a, b, "@@ -") {
        return none;
    }
    let mut k = a + 4;
    let mut e = digits_end(s, k, b);
    if e == k {
        return none;
    }
    let mut old: i64 = 1;
    if e < b && t[e] == b',' {
        k = e + 1;
        e = digits_end(s, k, b);
        if e == k {
            return none;
        }
        old = count(s, k, e);
    }
    if !has_at(s, e, b, " +") {
        return none;
    }
    k = e + 2;
    e = digits_end(s, k, b);
    if e == k {
        return none;
    }
    let mut new: i64 = 1;
    if e < b && t[e] == b',' {
        k = e + 1;
        e = digits_end(s, k, b);
        if e == k {
            return none;
        }
        new = count(s, k, e);
    }
    if !has_at(s, e, b, " @@") {
        return none;
    }
    Hunk { ok: true, old, new }
}

// `[to, from].some(path => path !== '/dev/null' && (path === waiting.path || path === waiting.oldPath))` for one path
fn names(p: &str, w: &Entry) -> bool {
    !is_dev_null(p) && (p == w.path || matches!(&w.old_path, Some(o) if o == p))
}

fn new_entry(path: String) -> Entry {
    Entry { path, kind: kind_modified(), added: 0, removed: 0, old_path: None }
}

pub fn summarize_diff(diff: &str, limit: i64) -> Summary {
    let n = diff.len();
    let mut entries: Vec<Entry> = Vec::new();
    // indices into entries, -1 for null
    let mut current: i64 = -1;
    let mut awaiting: i64 = -1;
    let mut old_left: i64 = 0;
    let mut new_left: i64 = 0;
    let t = diff.as_bytes();
    let mut a = 0;
    loop {
        let b = line_end(diff, a);
        // the start of the next line (n + 1 past the last one)
        let mut next = b + 1;
        if old_left > 0 || new_left > 0 {
            if a < b && t[a] == b'+' {
                if let Some(e) = entries.get_mut(current as usize) {
                    e.added += 1;
                }
                new_left -= 1;
            } else if a < b && t[a] == b'-' {
                if let Some(e) = entries.get_mut(current as usize) {
                    e.removed += 1;
                }
                old_left -= 1;
            } else if a < b && t[a] == b'\\' {
            } else {
                old_left -= 1;
                new_left -= 1;
            }
        } else if has_at(diff, a, b, "diff --git ") {
            let p = git_second(diff, a, b);
            let path = if p > 0 { strip_prefix_at(diff, p, b) } else { String::new() };
            entries.push(new_entry(path));
            current = entries.len() as i64 - 1;
            awaiting = current;
        } else if has_at(diff, a, b, "new file mode") && current >= 0 {
            if let Some(e) = entries.get_mut(current as usize) {
                e.kind = kind_added();
            }
        } else if has_at(diff, a, b, "deleted file mode") && current >= 0 {
            if let Some(e) = entries.get_mut(current as usize) {
                e.kind = kind_deleted();
            }
        } else if has_at(diff, a, b, "rename from ") && current >= 0 {
            let lo = trim_lo(diff, a + 12, b);
            let hi = trim_hi(diff, lo, b);
            if let Some(e) = entries.get_mut(current as usize) {
                e.kind = kind_renamed();
                e.old_path = Some(copy_span(diff, lo, hi));
            }
        } else if has_at(diff, a, b, "rename to ") && current >= 0 {
            let lo = trim_lo(diff, a + 10, b);
            let hi = trim_hi(diff, lo, b);
            if let Some(e) = entries.get_mut(current as usize) {
                e.path = copy_span(diff, lo, hi);
            }
        } else if has_at(diff, a, b, "--- ") && b < n && has_at(diff, b + 1, line_end(diff, b + 1), "+++ ") {
            let nb = line_end(diff, b + 1);
            let from = strip_prefix_at(diff, a + 4, b);
            let to = strip_prefix_at(diff, b + 5, nb);
            let same = awaiting >= 0 && (names(&to, &entries[awaiting as usize]) || names(&from, &entries[awaiting as usize]));
            let mut entry = awaiting;
            if !same {
                entries.push(new_entry(String::new()));
                current = entries.len() as i64 - 1;
                entry = current;
            }
            awaiting = -1;
            if let Some(e) = entries.get_mut(entry as usize) {
                if is_dev_null(&from) {
                    e.kind = kind_added();
                }
                if is_dev_null(&to) {
                    e.kind = kind_deleted();
                }
                e.path = if !is_dev_null(&to) { to } else { from };
            }
            next = nb + 1;
        } else {
            let h = hunk_at(diff, a, b);
            if h.ok {
                if current < 0 {
                    entries.push(new_entry(String::new()));
                    current = entries.len() as i64 - 1;
                }
                awaiting = -1;
                old_left = h.old;
                new_left = h.new;
            }
        }
        if next > n {
            break;
        }
        a = next;
    }
    // `new Map<string, Entry>()` in insertion order: a Vec and a linear find
    let mut merged: Vec<FileChangeSummary> = Vec::new();
    let mut k = 0;
    while k < entries.len() {
        let entry = &entries[k];
        if !entry.path.is_empty() && !is_dev_null(&entry.path) {
            let mut at = 0;
            while at < merged.len() && merged[at].path != entry.path {
                at += 1;
            }
            if at < merged.len() {
                let existing = &mut merged[at];
                existing.added += entry.added;
                existing.removed += entry.removed;
                if entry.kind != kind_modified() {
                    existing.kind = entry.kind;
                }
            } else {
                merged.push(FileChangeSummary { path: copy_text(&entry.path), kind: entry.kind, added: entry.added,
                                                removed: entry.removed });
            }
        }
        k += 1;
    }
    // `all.slice(0, limit)`: a negative limit counts from the end
    let total = merged.len() as i64;
    let mut end = limit;
    if end < 0 {
        end = total + limit;
        if end < 0 {
            end = 0;
        }
    }
    if end < total {
        merged.truncate(end as usize);
    }
    let mut dropped = total - limit;
    if dropped < 0 {
        dropped = 0;
    }
    Summary { changes: merged, dropped }
}

// `{ changes, dropped }` per field (LMAPAH-G1 shape: a struct result with String fields has no C ABI on rs/llvm).
pub fn summarize_diff_paths(diff: &str, limit: i64) -> Vec<String> {
    let s = summarize_diff(diff, limit);
    let mut out: Vec<String> = Vec::with_capacity(s.changes.len());
    let mut k = 0;
    while k < s.changes.len() {
        out.push(copy_text(&s.changes[k].path));
        k += 1;
    }
    out
}

pub fn summarize_diff_kinds(diff: &str, limit: i64) -> Vec<i64> {
    let s = summarize_diff(diff, limit);
    let mut out: Vec<i64> = Vec::with_capacity(s.changes.len());
    let mut k = 0;
    while k < s.changes.len() {
        out.push(s.changes[k].kind);
        k += 1;
    }
    out
}

pub fn summarize_diff_added(diff: &str, limit: i64) -> Vec<i64> {
    let s = summarize_diff(diff, limit);
    let mut out: Vec<i64> = Vec::with_capacity(s.changes.len());
    let mut k = 0;
    while k < s.changes.len() {
        out.push(s.changes[k].added);
        k += 1;
    }
    out
}

pub fn summarize_diff_removed(diff: &str, limit: i64) -> Vec<i64> {
    let s = summarize_diff(diff, limit);
    let mut out: Vec<i64> = Vec::with_capacity(s.changes.len());
    let mut k = 0;
    while k < s.changes.len() {
        out.push(s.changes[k].removed);
        k += 1;
    }
    out
}

pub fn summarize_diff_dropped(diff: &str, limit: i64) -> i64 {
    summarize_diff(diff, limit).dropped
}
