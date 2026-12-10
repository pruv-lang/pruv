// LMAP-ACI hand Rust (written first): Lair dc75b4738 src/backend/unified-diff.ts, the whole file: stripPrefix
// (private, ported as an entry for the judge), withPatchPaths, summarizeDiff. `FileChange` is Lair's
// FileChangeSummary (src/shared/turn-parts.ts). Text is UTF-8 (`&str`); `===` on strings is byte equality.
// `trim()` and `\S` use ASCII whitespace 9..13 and 32 (KD-1). README.md has the rows.
#![allow(dead_code)]
use std::collections::{HashMap, HashSet};

// A hunk count of 2^53 or more saturates here: a count only goes down by one per line, so any count above the line
// count of the diff acts the same (JS `Number` keeps such counts >= 2^53 too).
pub const COUNT_CAP: usize = 9007199254740992;

// The longest String (2^40 bytes); a longer `/` + path is never built (the check is never true at run time).
pub const STRING_MAX: usize = 1099511627776;

// `kind: 'added' | 'deleted' | 'renamed' | 'modified'`
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Modified, Added, Deleted, Renamed }

pub struct FileChange {
    pub path: String,
    pub kind: Kind,
    pub added: usize,
    pub removed: usize,
}

pub struct Summary {
    pub changes: Vec<FileChange>,
    pub dropped: usize,
}

// `type Entry = Omit<FileChangeSummary, 'path'> & { path: string; oldPath?: string }`
struct Entry {
    path: String,
    kind: Kind,
    added: usize,
    removed: usize,
    old_path: Option<String>,
}

// `/^@@ -\d+(?:,(\d+))? \+\d+(?:,(\d+))? @@/`: the two line counts.
struct Hunk {
    old: usize,
    new: usize,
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
    let t = s.as_bytes();
    let mut k = a;
    while k < t.len() && t[k] != b'\n' {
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
        } else if t[k] == 226 && k + 2 < hi && t[k + 1] == 128 && (t[k + 2] == 168 || t[k + 2] == 169) {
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
fn utf16_len(s: &str) -> usize {
    let t = s.as_bytes();
    let mut units = 0;
    let mut k = 0;
    while k < t.len() {
        let c = t[k];
        if c >= 240 {
            units += 2;
        } else if c < 128 || c >= 192 {
            units += 1;
        }
        k += 1;
    }
    units
}

// `path.replace(/\\/g, '/')`, after `pre` (one allocation).
fn slashed(pre: &str, path: &str) -> String {
    if path.len() > STRING_MAX - pre.len() {
        return String::new();
    }
    let mut out = String::with_capacity(pre.len() + path.len());
    out.push_str(pre);
    let t = path.as_bytes();
    let mut a = 0;
    let mut k = 0;
    while k < t.len() {
        if t[k] == b'\\' {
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
    let n = s.len();
    let m = suffix.len();
    n >= m && has_at(s, n - m, n, suffix)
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
    if suffix_len == 0 || u.len() < suffix_len {
        return false;
    }
    let cut = u.len() - suffix_len;
    if u.as_bytes()[cut] != b'/' && u.as_bytes()[cut] != b'\\' {
        return false;
    }
    contains(roots, &u[..cut])
}

// Indices into `lens`, longest first; stable (bottom-up merge sort: a comparator cannot capture `lens` in Pruv).
fn stable_order(order_in: Vec<usize>, lens: &[usize]) -> Vec<usize> {
    let n = order_in.len();
    let mut src = order_in;
    let mut width = 1;
    while width < n {
        let mut dst: Vec<usize> = Vec::with_capacity(n);
        let mut lo = 0;
        while lo < n {
            let mut mid = n;
            if width < n - lo {
                mid = lo + width;
            }
            let mut hi = n;
            if width < n - mid {
                hi = mid + width;
            }
            let mut i = lo;
            let mut j = mid;
            while i < mid || j < hi {
                if j >= hi || (i < mid && !(lens[src[i]] < lens[src[j]])) {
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

// `[...new Set(patched)]` as positions in `patched`, in first occurrence order.
fn first_positions(patched: &[String]) -> Vec<usize> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut unique: Vec<usize> = Vec::new();
    let mut k = 0;
    while k < patched.len() {
        let t: &str = &patched[k];
        if seen.insert(t) {
            unique.push(k);
        }
        k += 1;
    }
    unique
}

// For each change, the position in `patched` of the path that replaces its path.
fn choose(changes: &[FileChange], patched: &[String], roots: &[String]) -> Vec<Option<usize>> {
    let n = changes.len();
    let mut chosen: Vec<Option<usize>> = Vec::with_capacity(n);
    let mut k = 0;
    while k < n {
        chosen.push(None);
        k += 1;
    }
    if patched.is_empty() {
        return chosen;
    }
    let unique = first_positions(patched);
    let nu = unique.len();
    let mut flat: Vec<String> = Vec::with_capacity(nu);
    let mut used: Vec<bool> = Vec::with_capacity(nu);
    k = 0;
    while k < nu {
        flat.push(slashed("", &patched[unique[k]]));
        used.push(false);
        k += 1;
    }
    let mut lens: Vec<usize> = Vec::with_capacity(n);
    let mut all: Vec<usize> = Vec::with_capacity(n);
    k = 0;
    while k < n {
        lens.push(utf16_len(&changes[k].path));
        all.push(k);
        k += 1;
    }
    let order = stable_order(all, &lens);
    let mut o = 0;
    while o < order.len() {
        let index = order[o];
        let suffix = slashed("/", &changes[index].path);
        let mut matches: Vec<usize> = Vec::new();
        let mut at = 0;
        while at < nu {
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
                    let u = matches[m];
                    if under_root(roots, &patched[unique[u]], suffix.len()) {
                        found = u;
                        break;
                    }
                    m += 1;
                }
            }
            used[found] = true;
            chosen[index] = Some(unique[found]);
        }
        o += 1;
    }
    chosen
}

// `isRepoRoot` is the list of paths it says true for. The result is the changes with the new paths, in order.
pub fn with_patch_paths(changes: &[FileChange], patched: &[String], roots: &[String]) -> Vec<FileChange> {
    let n = changes.len();
    let chosen = choose(changes, patched, roots);
    let mut result: Vec<FileChange> = Vec::with_capacity(n);
    let mut k = 0;
    while k < n {
        let c = &changes[k];
        let path = match chosen[k] {
            Some(p) => copy_text(&patched[p]),
            None => copy_text(&c.path),
        };
        result.push(FileChange { path, kind: c.kind, added: c.added, removed: c.removed });
        k += 1;
    }
    result
}

// ---------------------------------------------------------------- summarizeDiff
// `/^diff --git (\S+) (\S+)$/` on s[a..b]: the start of the second group when the line matches.
fn git_second(s: &str, a: usize, b: usize) -> Option<usize> {
    let t = s.as_bytes();
    let from = a + 11;
    let mut p = from;
    while p < b && !is_space(t[p]) {
        p += 1;
    }
    if p == from || p + 1 >= b || t[p] != b' ' {
        return None;
    }
    let mut q = p + 1;
    while q < b && !is_space(t[q]) {
        q += 1;
    }
    if q < b {
        return None;
    }
    Some(p + 1)
}

// The end of a run of ASCII digits from `k`.
fn digits_end(s: &str, k: usize, b: usize) -> usize {
    let t = s.as_bytes();
    let mut e = k;
    while e < b && t[e] >= 48 && t[e] <= 57 {
        e += 1;
    }
    e
}

// `Number(digits)`, saturated at COUNT_CAP.
fn count(s: &str, k: usize, e: usize) -> usize {
    let t = s.as_bytes();
    let mut v: usize = 0;
    let mut i = k;
    while i < e {
        v = v * 10 + (t[i] - 48) as usize;
        if v > COUNT_CAP {
            v = COUNT_CAP;
        }
        i += 1;
    }
    v
}

// The regex is deterministic: digits, `,` and ` ` differ.
fn hunk_at(s: &str, a: usize, b: usize) -> Option<Hunk> {
    let t = s.as_bytes();
    if !has_at(s, a, b, "@@ -") {
        return None;
    }
    let mut k = a + 4;
    let mut e = digits_end(s, k, b);
    if e == k {
        return None;
    }
    let mut old: usize = 1;
    if e < b && t[e] == b',' {
        k = e + 1;
        e = digits_end(s, k, b);
        if e == k {
            return None;
        }
        old = count(s, k, e);
    }
    if !has_at(s, e, b, " +") {
        return None;
    }
    k = e + 2;
    e = digits_end(s, k, b);
    if e == k {
        return None;
    }
    let mut new: usize = 1;
    if e < b && t[e] == b',' {
        k = e + 1;
        e = digits_end(s, k, b);
        if e == k {
            return None;
        }
        new = count(s, k, e);
    }
    if !has_at(s, e, b, " @@") {
        return None;
    }
    Some(Hunk { old, new })
}

// `[to, from].some(path => path !== '/dev/null' && (path === waiting.path || path === waiting.oldPath))` for one path
fn names(p: &str, w: &Entry) -> bool {
    if is_dev_null(p) {
        return false;
    }
    if p == w.path {
        return true;
    }
    match &w.old_path {
        Some(o) => o == p,
        None => false,
    }
}

fn new_entry(path: String) -> Entry {
    Entry { path, kind: Kind::Modified, added: 0, removed: 0, old_path: None }
}

fn is_open(current: Option<usize>) -> bool {
    match current {
        Some(_) => true,
        None => false,
    }
}

// The line walk: one Entry per file section, in order.
fn parse(diff: &str) -> Vec<Entry> {
    let n = diff.len();
    let t = diff.as_bytes();
    let mut entries: Vec<Entry> = Vec::new();
    let mut current: Option<usize> = None;
    let mut awaiting: Option<usize> = None;
    // The TS lets one count go below zero; only `> 0` is ever asked, so both stop at zero here.
    let mut old_left: usize = 0;
    let mut new_left: usize = 0;
    let mut a = 0;
    loop {
        let b = line_end(diff, a);
        // the start of the next line (n + 1 past the last one)
        let mut next = b + 1;
        if old_left > 0 || new_left > 0 {
            if a < b && t[a] == b'+' {
                if let Some(c) = current {
                    if let Some(e) = entries.get_mut(c) {
                        e.added += 1;
                    }
                }
                if new_left > 0 {
                    new_left -= 1;
                }
            } else if a < b && t[a] == b'-' {
                if let Some(c) = current {
                    if let Some(e) = entries.get_mut(c) {
                        e.removed += 1;
                    }
                }
                if old_left > 0 {
                    old_left -= 1;
                }
            } else if a < b && t[a] == b'\\' {
            } else {
                if old_left > 0 {
                    old_left -= 1;
                }
                if new_left > 0 {
                    new_left -= 1;
                }
            }
        } else if has_at(diff, a, b, "diff --git ") {
            let mut path = String::new();
            if let Some(p) = git_second(diff, a, b) {
                path = strip_prefix_at(diff, p, b);
            }
            entries.push(new_entry(path));
            current = Some(entries.len() - 1);
            awaiting = current;
        } else if has_at(diff, a, b, "new file mode") && is_open(current) {
            if let Some(c) = current {
                if let Some(e) = entries.get_mut(c) {
                    e.kind = Kind::Added;
                }
            }
        } else if has_at(diff, a, b, "deleted file mode") && is_open(current) {
            if let Some(c) = current {
                if let Some(e) = entries.get_mut(c) {
                    e.kind = Kind::Deleted;
                }
            }
        } else if has_at(diff, a, b, "rename from ") && is_open(current) {
            let lo = trim_lo(diff, a + 12, b);
            let hi = trim_hi(diff, lo, b);
            if let Some(c) = current {
                if let Some(e) = entries.get_mut(c) {
                    e.kind = Kind::Renamed;
                    e.old_path = Some(copy_span(diff, lo, hi));
                }
            }
        } else if has_at(diff, a, b, "rename to ") && is_open(current) {
            let lo = trim_lo(diff, a + 10, b);
            let hi = trim_hi(diff, lo, b);
            if let Some(c) = current {
                if let Some(e) = entries.get_mut(c) {
                    e.path = copy_span(diff, lo, hi);
                }
            }
        } else if has_at(diff, a, b, "--- ") && b < n && has_at(diff, b + 1, line_end(diff, b + 1), "+++ ") {
            let nb = line_end(diff, b + 1);
            let from = strip_prefix_at(diff, a + 4, b);
            let to = strip_prefix_at(diff, b + 5, nb);
            let mut paired: Option<usize> = None;
            if let Some(w) = awaiting {
                if names(&to, &entries[w]) || names(&from, &entries[w]) {
                    paired = Some(w);
                }
            }
            let entry;
            match paired {
                Some(w) => {
                    entry = w;
                }
                None => {
                    entries.push(new_entry(String::new()));
                    entry = entries.len() - 1;
                    current = Some(entry);
                }
            }
            awaiting = None;
            let from_null = is_dev_null(&from);
            let to_null = is_dev_null(&to);
            if let Some(e) = entries.get_mut(entry) {
                if from_null {
                    e.kind = Kind::Added;
                }
                if to_null {
                    e.kind = Kind::Deleted;
                }
                if !to_null {
                    e.path = to;
                } else {
                    e.path = from;
                }
            }
            next = nb + 1;
        } else if let Some(h) = hunk_at(diff, a, b) {
            if !is_open(current) {
                entries.push(new_entry(String::new()));
                current = Some(entries.len() - 1);
            }
            awaiting = None;
            old_left = h.old;
            new_left = h.new;
        }
        if next > n {
            break;
        }
        a = next;
    }
    entries
}

// `new Map<string, Entry>()` in insertion order: a map from the path to its slot in the result.
fn merge(entries: &[Entry]) -> Vec<FileChange> {
    let mut slots: HashMap<&str, usize> = HashMap::new();
    let mut merged: Vec<FileChange> = Vec::new();
    let mut k = 0;
    while k < entries.len() {
        let e = &entries[k];
        if !e.path.is_empty() && !is_dev_null(&e.path) {
            match slots.get(e.path.as_str()).copied() {
                Some(j) => {
                    if let Some(slot) = merged.get_mut(j) {
                        slot.added += e.added;
                        slot.removed += e.removed;
                        if e.kind != Kind::Modified {
                            slot.kind = e.kind;
                        }
                    }
                }
                None => {
                    slots.insert(&e.path, merged.len());
                    merged.push(FileChange { path: copy_text(&e.path), kind: e.kind, added: e.added, removed: e.removed });
                }
            }
        }
        k += 1;
    }
    merged
}

pub fn summarize_diff(diff: &str, limit: i64) -> Summary {
    let entries = parse(diff);
    let mut merged = merge(&entries);
    // `all.slice(0, limit)`: a negative limit counts from the end; `dropped` is `max(0, all.length - limit)`
    let total = merged.len();
    let mut keep = total;
    let mut dropped: usize = 0;
    if limit >= 0 {
        let most = limit as usize;
        if most < total {
            keep = most;
            dropped = total - most;
        }
    } else {
        let back = (-limit) as usize;
        keep = 0;
        if back < total {
            keep = total - back;
        }
        dropped = total + (-limit) as usize;
    }
    merged.truncate(keep);
    Summary { changes: merged, dropped }
}
