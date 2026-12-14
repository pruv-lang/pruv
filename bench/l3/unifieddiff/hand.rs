// Lair 83dad069e. Hunk and path primitives adapted from unidiff and narration.
use std::collections::{HashMap, HashSet};

// A hunk count of 2^53 or more saturates here: a count only goes down by one per line, so any count above the line
// count of the diff acts the same (JS `Number` keeps such counts >= 2^53 too).
pub const COUNT_CAP: usize = 9007199254740992;

// `kind: 'added' | 'deleted' | 'renamed' | 'modified'`
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Modified,
    Added,
    Deleted,
    Renamed,
}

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

// `/^@@ -\d+(?:,(\d+))? \+\d+(?:,(\d+))? @@/`: the two line counts.
struct Hunk {
    old: usize,
    new: usize,
}

fn space_at(t: &str, k: usize) -> usize {
    let n = t.len();
    let c = t.as_bytes()[k];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if c == 194 && k + 1 < n && t.as_bytes()[k + 1] == 160 {
        return 2;
    }
    if k + 2 < n {
        let (d, e) = (t.as_bytes()[k + 1], t.as_bytes()[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226
                && d == 128
                && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

fn space_before(t: &str, lo: usize, hi: usize) -> usize {
    let c = t.as_bytes()[hi - 1];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if hi - lo >= 2 && t.as_bytes()[hi - 2] == 194 && c == 160 {
        return 2;
    }
    if hi - lo >= 3 {
        let (a, d) = (t.as_bytes()[hi - 3], t.as_bytes()[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226
                && d == 128
                && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        {
            return 3;
        }
    }
    0
}

fn trim_start(t: &str, mut a: usize, b: usize) -> usize {
    while a < b {
        let n = space_at(t, a);
        if n == 0 || a + n > b {
            break;
        }
        a += n;
    }
    a
}

fn trim_end(t: &str, a: usize, mut b: usize) -> usize {
    while b > a {
        let n = space_before(t, a, b);
        if n == 0 {
            break;
        }
        b -= n;
    }
    b
}

fn part(s: &str, lo: usize, hi: usize) -> &str {
    &s[lo..hi]
}

// `t[at..hi]` starts with `p`.
fn has_at(t: &str, at: usize, hi: usize, p: &str) -> bool {
    at + p.len() <= hi && &t.as_bytes()[at..at + p.len()] == p.as_bytes()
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
        } else if t[k] == 226
            && k + 2 < hi
            && t[k + 1] == 128
            && (t[k + 2] == 168 || t[k + 2] == 169)
        {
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

// `/^diff --git (\S+) (\S+)$/` on s[a..b]: the start of the second group when the line matches.
fn git_second(s: &str, a: usize, b: usize) -> Option<usize> {
    let t = s.as_bytes();
    let from = a + 11;
    let mut p = from;
    while p < b && space_at(s, p) == 0 {
        p += 1;
    }
    if p == from || p + 1 >= b || t[p] != b' ' {
        return None;
    }
    let mut q = p + 1;
    while q < b && space_at(s, q) == 0 {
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

#[derive(Clone, Copy)]
struct Span {
    lo: usize,
    hi: usize,
}

struct Section {
    path: Span,
    kind: Kind,
    added: usize,
    removed: usize,
    next: usize,
}

fn text(s: &str, p: Span) -> &str {
    part(s, p.lo, p.hi)
}

fn trimmed(s: &str, a: usize, b: usize) -> Span {
    let lo = trim_start(s, a, b);
    Span {
        lo,
        hi: trim_end(s, lo, b),
    }
}

fn strip_prefix(s: &str, a: usize, b: usize) -> Span {
    let p = trimmed(s, a, b);
    let hi = tab_cut(s, p.lo, p.hi);
    let lo = if has_at(s, p.lo, hi, "a/") || has_at(s, p.lo, hi, "b/") {
        p.lo + 2
    } else {
        p.lo
    };
    Span { lo, hi }
}

fn names(s: &str, p: Span, path: Span, old: Option<Span>) -> bool {
    let value = text(s, p);
    value != "/dev/null" && (value == text(s, path) || old.is_some_and(|o| value == text(s, o)))
}

fn line_end(s: &str, a: usize) -> usize {
    s[a..].find('\n').map_or(s.len(), |off| a + off)
}

// Leave the next unpaired header for the caller. No line or path copies.
fn section(s: &str, start: usize) -> Section {
    let n = s.len();
    let mut a = start;
    let mut active = false;
    let mut waiting = false;
    let mut path = Span { lo: 0, hi: 0 };
    let mut old = None;
    let mut kind = Kind::Modified;
    let (mut added, mut removed) = (0, 0);
    let (mut left, mut right) = (0usize, 0usize);
    while a < n {
        let mut b = line_end(s, a);
        if left > 0 || right > 0 {
            match s.as_bytes()[a] {
                b'+' => {
                    added += 1;
                    right = right.saturating_sub(1);
                }
                b'-' => {
                    removed += 1;
                    left = left.saturating_sub(1);
                }
                b'\\' => {}
                _ => {
                    left = left.saturating_sub(1);
                    right = right.saturating_sub(1);
                }
            }
        } else if has_at(s, a, b, "diff --git ") {
            if active {
                break;
            }
            active = true;
            waiting = true;
            if let Some(p) = git_second(s, a, b) {
                path = strip_prefix(s, p, b);
            }
        } else if active && has_at(s, a, b, "new file mode") {
            kind = Kind::Added;
        } else if active && has_at(s, a, b, "deleted file mode") {
            kind = Kind::Deleted;
        } else if active && has_at(s, a, b, "rename from ") {
            kind = Kind::Renamed;
            old = Some(trimmed(s, a + 12, b));
        } else if active && has_at(s, a, b, "rename to ") {
            path = trimmed(s, a + 10, b);
        } else if has_at(s, a, b, "--- ") && b < n && has_at(s, b + 1, n, "+++ ") {
            if active && !waiting {
                break;
            }
            let from = strip_prefix(s, a + 4, b);
            let end = line_end(s, b + 5);
            let to = strip_prefix(s, b + 5, end);
            if waiting && !names(s, to, path, old) && !names(s, from, path, old) {
                break;
            }
            active = true;
            waiting = false;
            if text(s, from) == "/dev/null" {
                kind = Kind::Added;
            }
            if text(s, to) == "/dev/null" {
                kind = Kind::Deleted;
                path = from;
            } else {
                path = to;
            }
            b = end;
        } else if let Some(h) = hunk_at(s, a, b) {
            active = true;
            waiting = false;
            left = h.old;
            right = h.new;
        }
        a = b + 1;
    }
    Section {
        path,
        kind,
        added,
        removed,
        next: a,
    }
}

pub fn summarize_diff(diff: &str, limit: i64) -> Summary {
    let mut slots: HashMap<&str, usize> = HashMap::new();
    let mut changes: Vec<FileChange> = Vec::new();
    let mut a = 0;
    while a < diff.len() {
        let e = section(diff, a);
        let p = text(diff, e.path);
        if !p.is_empty() && p != "/dev/null" {
            match slots.get(p).copied() {
                Some(j) => {
                    if let Some(c) = changes.get_mut(j) {
                        c.added += e.added;
                        c.removed += e.removed;
                        if e.kind != Kind::Modified {
                            c.kind = e.kind;
                        }
                    }
                }
                None => {
                    slots.insert(p, changes.len());
                    if limit < 0 || changes.len() < (limit as usize) {
                        changes.push(FileChange {
                            path: p.to_owned(),
                            kind: e.kind,
                            added: e.added,
                            removed: e.removed,
                        });
                    }
                }
            }
        }
        a = e.next;
    }
    let total = slots.len();
    if limit < 0 {
        changes.truncate(total.saturating_sub((-limit) as usize));
    }
    Summary {
        changes,
        dropped: (total as i64 - limit).max(0) as usize,
    }
}

#[derive(Clone, Copy)]
struct Rank {
    index: usize,
    key: i64,
}
fn descending(rank: Rank) -> i64 {
    rank.key
}

fn slash(c: u8) -> u8 {
    if c == 92 {
        47
    } else {
        c
    }
}

// Compare the normalized suffix but preserve the original spelling of the root.
fn suffix_match(full: &str, path: &str) -> bool {
    if full.len() <= path.len() {
        return false;
    }
    let offset = full.len() - path.len();
    if slash(full.as_bytes()[offset - 1]) != 47 {
        return false;
    }
    let mut i = 0;
    while i < path.len() {
        if slash(full.as_bytes()[offset + i]) != slash(path.as_bytes()[i]) {
            return false;
        }
        i += 1;
    }
    true
}

fn choose(
    path: &str,
    patched: &[String],
    roots: &[String],
    unique: &[usize],
    used: &[bool],
) -> Option<usize> {
    let mut first = None;
    for &j in unique {
        let full = &patched[j];
        if !used[j] && suffix_match(full, path) {
            if first.is_none() {
                first = Some(j);
            }
            if contains(roots, &full[..full.len() - path.len() - 1]) {
                return Some(j);
            }
        }
    }
    first
}

pub fn with_patch_paths(
    mut changes: Vec<FileChange>,
    patched: &[String],
    roots: &[String],
) -> Vec<FileChange> {
    if patched.is_empty() || changes.is_empty() {
        return changes;
    }
    let unique = first_positions(patched);
    let mut used = Vec::with_capacity(patched.len());
    for _ in patched {
        used.push(false);
    }
    let mut order = Vec::with_capacity(changes.len());
    for (index, c) in changes.iter().enumerate() {
        order.push(Rank {
            index,
            key: -(utf16_len(&c.path) as i64),
        });
    }
    order.sort_by_key(|r| descending(*r));
    for &r in &order {
        if let Some(c) = changes.get_mut(r.index) {
            if let Some(j) = choose(&c.path, patched, roots, &unique, &used) {
                used[j] = true;
                c.path = patched[j].clone();
            }
        }
    }
    changes
}
