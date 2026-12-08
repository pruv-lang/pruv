// LMAP-UU hand Rust: Lair f332d96f1 src/backend/worktrees.ts, the pure decisions of the include preview and the base diff:
// `includePreview` (1195-1257: candidate gate, ignored / nested / link / not-file / unreadable picks, the two sorts, byte total, over
// reasons with en-US digit groups, approved / changed), `baseChanges` (1456-1471: `-z` numstat / name-status parse, sort, cut),
// `baseFile` (1487-1503: path check, kind pick, which sides are read, the hidden reason pick) and `undoSource` (1636-1637: the outside list).
// Texts are UTF-8; both sorts use the UTF-16 unit order of JS `<` (`cmp16`: byte order, but an astral character sorts below U+E000..U+FFFF).
// Hand Rust walks bytes as u8 / usize, never widened to i64.

use std::collections::{HashMap, HashSet};

// one `ls-files` candidate with the facts the host read (git ignore check, hasLinkPiece, lstat)
pub struct Cand { pub path: String, pub ignored: bool, pub link: bool, pub file: bool, pub readable: bool, pub size: u64 }
pub struct File { pub path: String, pub size: u64 }
pub enum SkipWhy { Nested, Link, NotFile, Unreadable }
pub struct Skip { pub path: String, pub why: SkipWhy }
pub enum OverKind { Candidates, Files, Bytes }
// `over` / `over_count`: the over reason and its number (files: the count, bytes: the MB rounded up; LMAPPLAN105-G1 workaround)
pub struct Include { pub files: Vec<File>, pub skipped: Vec<Skip>, pub bytes: u64, pub over: Option<OverKind>, pub over_count: u64 }
pub struct Flags { pub approved: bool, pub changed: bool }
pub enum Kind { Added, Deleted, Modified }
pub struct Change { pub path: String, pub kind: Kind, pub added: Option<u64>, pub removed: Option<u64>, pub binary: bool }
pub struct BaseChanges { pub entries: Vec<Change>, pub dropped: usize }
// why a blob side cannot be shown (the host's `blobText` reasons)
pub enum Why { TooLarge, NotText }

// a text range of the input
struct Span { lo: usize, hi: usize }
// a numstat record: the path range and its counts
struct Stat { lo: usize, hi: usize, added: u64, removed: u64, binary: bool }

const MAX_BYTES: u64 = 9007199254740991;

fn own(t: &str) -> String { t.to_string() }

// guarded append, as in root.pruv
fn add(mut out: String, t: &str) -> String { out.push_str(t); out }

// JS `a < b` on strings (UTF-16 units): byte order, except an astral character (lead byte F0..F4) is below U+E000..U+FFFF (lead EE / EF)
fn cmp16(a: &str, b: &str) -> i64 {
    let x = a.as_bytes();
    let y = b.as_bytes();
    let n = if x.len() < y.len() { x.len() } else { y.len() };
    let mut i: usize = 0;
    while i < n {
        if x[i] != y[i] {
            let p = x[i];
            let q = y[i];
            if p >= 0xF0 && (q == 0xEE || q == 0xEF) { return -1; }
            if q >= 0xF0 && (p == 0xEE || p == 0xEF) { return 1; }
            if p < q { return -1; }
            return 1;
        }
        i += 1;
    }
    if x.len() < y.len() { return -1; }
    if x.len() > y.len() { return 1; }
    0
}

fn by_file(a: &File, b: &File) -> std::cmp::Ordering { cmp16(&a.path, &b.path).cmp(&0) }
fn by_skip(a: &Skip, b: &Skip) -> std::cmp::Ordering { cmp16(&a.path, &b.path).cmp(&0) }
fn by_change(a: &Change, b: &Change) -> std::cmp::Ordering { cmp16(&a.path, &b.path).cmp(&0) }

fn ends_slash(p: &str) -> bool { let b = p.as_bytes(); b.len() > 0 && b[b.len() - 1] == 47 }

// a byte total that stops at 2^53 - 1 (the exact range of a JS number)
fn sat_add(a: u64, b: u64) -> u64 { if b > MAX_BYTES - a { MAX_BYTES } else { a + b } }

// `Math.ceil(bytes / 1024 / 1024)`
fn ceil_mb(bytes: u64) -> u64 { (bytes / 1048576) + if bytes % 1048576 > 0 { 1 } else { 0 } }

// includePreview 1226-1236: why a candidate is left out (None: it is a file to copy)
fn skip_why(path: &str, link: bool, file: bool, readable: bool) -> Option<SkipWhy> {
    if ends_slash(path) { return Some(SkipWhy::Nested); }
    if !readable { return Some(SkipWhy::Unreadable); }
    if link { return Some(SkipWhy::Link); }
    if !file { return Some(SkipWhy::NotFile); }
    None
}

// includePreview 1201-1253: the picks on the facts of each candidate
pub fn include_plan(cands: &[Cand], has_pattern: bool, killed: bool, cand_limit: usize, file_limit: usize, byte_limit: u64) -> Include {
    let mut files: Vec<File> = Vec::new();
    let mut skipped: Vec<Skip> = Vec::new();
    let mut over: Option<OverKind> = None;
    let mut over_count: u64 = 0;
    if has_pattern {
        if killed || cands.len() > cand_limit {
            over = Some(OverKind::Candidates);
        } else {
            let mut i: usize = 0;
            while i < cands.len() {
                let c = &cands[i];
                if c.ignored {
                    match skip_why(&c.path, c.link, c.file, c.readable) {
                        Some(w) => skipped.push(Skip { path: own(&c.path), why: w }),
                        None => files.push(File { path: own(&c.path), size: c.size }),
                    }
                }
                i += 1;
            }
        }
    }
    files.sort_by(by_file);
    skipped.sort_by(by_skip);
    let mut bytes: u64 = 0;
    let mut k: usize = 0;
    while k < files.len() {
        bytes = sat_add(bytes, files[k].size);
        k += 1;
    }
    if over.is_none() && files.len() > file_limit {
        over = Some(OverKind::Files);
        over_count = files.len() as u64;
    }
    if over.is_none() && bytes > byte_limit {
        over = Some(OverKind::Bytes);
        over_count = ceil_mb(bytes);
    }
    Include { files, skipped, bytes, over, over_count }
}

// includePreview 1252-1253: `approved` / `changed` from the host's hash compare
pub fn include_flags(has_approval: bool, same_hash: bool) -> Flags {
    let approved = has_approval && same_hash;
    Flags { approved, changed: has_approval && !approved }
}

// one group of three digits of `n.toLocaleString('en-US')` (g < 1000): `,` and padded once a group came before
fn group_part(mut out: String, g: u64, started: bool) -> String {
    if started {
        out.push(',');
        out = add(out, &format!("{:03}", g));
    } else if g > 0 {
        out = add(out, &g.to_string());
    }
    out
}

// `n.toLocaleString('en-US')` of a count below 2^53
pub fn group_digits(n: u64) -> String {
    let g5 = n / 1000000000000000;
    let g4 = (n / 1000000000000) % 1000;
    let g3 = (n / 1000000000) % 1000;
    let g2 = (n / 1000000) % 1000;
    let g1 = (n / 1000) % 1000;
    let g0 = n % 1000;
    let mut out = String::new();
    out = group_part(out, g5, false);
    out = group_part(out, g4, g5 > 0);
    out = group_part(out, g3, g5 > 0 || g4 > 0);
    out = group_part(out, g2, g5 > 0 || g4 > 0 || g3 > 0);
    out = group_part(out, g1, g5 > 0 || g4 > 0 || g3 > 0 || g2 > 0);
    out = group_part(out, g0, g5 > 0 || g4 > 0 || g3 > 0 || g2 > 0 || g1 > 0);
    if out.len() == 0 { out.push('0'); }
    out
}

// includePreview 1214 / 1243 / 1247: the over text of a reason (count: the file count, or the MB for bytes)
pub fn over_text(kind: &OverKind, count: u64, file_limit: usize) -> String {
    let mut out = String::new();
    match kind {
        OverKind::Candidates => {
            out = add(out, ".worktreeinclude 에 맞는 파일이 너무 많아(");
            out = add(out, &group_digits(file_limit as u64));
            out = add(out, "개 한도). 패턴을 좁혀 줘.");
        }
        OverKind::Files => {
            out = add(out, "복사할 파일이 ");
            out = add(out, &group_digits(count));
            out = add(out, "개라 한도(");
            out = add(out, &group_digits(file_limit as u64));
            out = add(out, "개)를 넘었어. 패턴을 좁혀 줘.");
        }
        OverKind::Bytes => {
            out = add(out, "복사할 파일이 합계 ");
            out = add(out, &group_digits(count));
            out = add(out, "MB 라 한도(200MB)를 넘었어. 패턴을 좁혀 줘.");
        }
    }
    out
}

// `out.split('\0')`: every piece, empty ones too
fn split_nul(out: &str) -> Vec<Span> {
    let b = out.as_bytes();
    let mut spans: Vec<Span> = Vec::new();
    let mut s: usize = 0;
    let mut i: usize = 0;
    while i <= b.len() {
        if i == b.len() || b[i] == 0 {
            spans.push(Span { lo: s, hi: i });
            s = i + 1;
        }
        i += 1;
    }
    spans
}

// a run of 1..15 ASCII digits at `lo..hi` (more digits stop growing the value; README domain)
fn digits_value(b: &[u8], lo: usize, hi: usize) -> u64 {
    let mut n: u64 = 0;
    let mut i = lo;
    while i < hi {
        if n < 1000000000000000 { n = n * 10 + (b[i] - 48) as u64; }
        i += 1;
    }
    n
}

// `/^(\d+|-)\t(\d+|-)\t(.+)$/s` on one record: the two fields and the path range
fn stat_of(b: &[u8], lo: usize, hi: usize) -> Option<Stat> {
    let mut i = lo;
    let mut binary = false;
    let mut added: u64 = 0;
    let mut removed: u64 = 0;
    if i < hi && b[i] == 45 {
        binary = true;
        i += 1;
    } else {
        let s = i;
        while i < hi && b[i] >= 48 && b[i] <= 57 { i += 1; }
        if i == s { return None; }
        added = digits_value(b, s, i);
    }
    if i >= hi || b[i] != 9 { return None; }
    i += 1;
    if i < hi && b[i] == 45 {
        i += 1;
    } else {
        let s = i;
        while i < hi && b[i] >= 48 && b[i] <= 57 { i += 1; }
        if i == s { return None; }
        removed = digits_value(b, s, i);
    }
    if i >= hi || b[i] != 9 { return None; }
    i += 1;
    if i >= hi { return None; }
    Some(Stat { lo: i, hi, added, removed, binary })
}

// NAME_STATUS_KIND of the first character of a status field
fn kind_of(first: u8) -> Option<Kind> {
    if first == 65 { return Some(Kind::Added); }
    if first == 68 { return Some(Kind::Deleted); }
    if first == 77 || first == 84 { return Some(Kind::Modified); }
    None
}

// the text of a range as an owned String
fn piece(s: &str, a: usize, b: usize) -> String { s[a..b].to_string() }

// baseChanges 1456-1471: the entries of the two `-z` outputs (a path counted twice keeps the last record)
pub fn base_changes(names: &str, stats: &str, limit: usize) -> BaseChanges {
    let sb = stats.as_bytes();
    let rows = split_nul(stats);
    let mut counts: Vec<Stat> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut r: usize = 0;
    while r < rows.len() {
        if let Some(st) = stat_of(sb, rows[r].lo, rows[r].hi) {
            at.insert(piece(stats, st.lo, st.hi), counts.len());
            counts.push(st);
        }
        r += 1;
    }
    let nb = names.as_bytes();
    let parts = split_nul(names);
    let mut entries: Vec<Change> = Vec::new();
    let mut i: usize = 0;
    while i + 1 < parts.len() {
        let first = if parts[i].hi > parts[i].lo { nb[parts[i].lo] } else { 0 };
        if let Some(kind) = kind_of(first) {
            let mut change = Change { path: piece(names, parts[i + 1].lo, parts[i + 1].hi), kind, added: None, removed: None, binary: false };
            if let Some(&k) = at.get(&change.path) {
                if counts[k].binary { change.binary = true; } else { change.added = Some(counts[k].added); change.removed = Some(counts[k].removed); }
            }
            entries.push(change);
        }
        i += 2;
    }
    entries.sort_by(by_change);
    let total = entries.len();
    entries.truncate(limit);
    BaseChanges { entries, dropped: if total > limit { total - limit } else { 0 } }
}

// baseFile 1487-1489: the path check (UTF-16 length at most 4096, no NUL / backslash, no empty / `.` / `..` part, first part not `.git` in any case)
pub fn base_path_ok(path: &str) -> bool {
    let b = path.as_bytes();
    let n = b.len();
    if n == 0 { return false; }
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        if b[i] & 0xC0 != 0x80 { units += 1; }
        if b[i] >= 0xF0 { units += 1; }
        if b[i] == 0 || b[i] == 92 { return false; }
        i += 1;
    }
    if units > 4096 { return false; }
    let mut s: usize = 0;
    let mut j: usize = 0;
    while j <= n {
        if j == n || b[j] == 47 {
            let w = j - s;
            if w == 0 { return false; }
            if w == 1 && b[s] == 46 { return false; }
            if w == 2 && b[s] == 46 && b[s + 1] == 46 { return false; }
            if s == 0 && w == 4 && b[0] == 46 && (b[1] | 32) == 103 && (b[2] | 32) == 105 && (b[3] | 32) == 116 { return false; }
            s = j + 1;
        }
        j += 1;
    }
    true
}

// baseFile 1493: the kind of the first status record (`ok`: the diff exited 0)
pub fn base_kind(ok: bool, out: &str) -> Option<Kind> {
    if !ok { return None; }
    let b = out.as_bytes();
    if b.len() == 0 { return None; }
    kind_of(b[0])
}

// baseFile 1497: an added file has no "before" side to read
pub fn blob_before(kind: &Kind) -> bool { !matches!(kind, Kind::Added) }

// baseFile 1498: a deleted file has no "after" side to read
pub fn blob_after(kind: &Kind) -> bool { !matches!(kind, Kind::Deleted) }

// baseFile 1500-1503: the reason shown for a side that cannot be shown: the "before" one first
pub fn pick_hidden(before: Option<Why>, after: Option<Why>) -> Option<Why> {
    match before {
        Some(w) => Some(w),
        None => after,
    }
}

// undoSource 1636: the changed paths outside the planned list, the first five joined by ", " (None: none outside)
pub fn undo_outside(changed: &[String], planned: &[String]) -> Option<String> {
    let mut set: HashSet<&str> = HashSet::new();
    let mut k: usize = 0;
    while k < planned.len() {
        set.insert(&planned[k]);
        k += 1;
    }
    let mut out = String::new();
    let mut shown: usize = 0;
    let mut i: usize = 0;
    while i < changed.len() {
        if !set.contains(changed[i].as_str()) {
            if shown < 5 {
                if shown > 0 { out = add(out, ", "); }
                out = add(out, &changed[i]);
            }
            shown += 1;
        }
        i += 1;
    }
    if shown == 0 { return None; }
    Some(out)
}

// undoSource 1637: the refusal text around the list
pub fn undo_why(files: &str) -> String {
    let mut out = String::new();
    out = add(out, "반영 예정 밖의 파일이 바뀌어 있어(");
    out = add(out, files);
    out = add(out, ") 강제로 되돌리지 않았어.");
    out
}
