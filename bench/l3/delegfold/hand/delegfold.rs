// Hand Rust for the pure parts of Lair `src/renderer/delegation-result.ts` (commit c324aeda). Same structure as root.pruv.
#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DelegMode {
    Research,
    Generate,
    Command,
    Write,
    Check,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActKind {
    Read,
    Search,
    List,
    Command,
    Web,
    Edit,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActState {
    Started,
    Done,
    Failed,
    Unknown,
}

// `at` is the host's `Date.parse(completedAt)`: Some(ms) when it parsed, None for a bad date (ranks 0).
pub struct DelegFacts {
    pub completed: bool,
    pub has_result: bool,
    pub completed_at_set: bool,
    pub mode: DelegMode,
    pub at: Option<i64>,
}

pub struct CacheRow {
    pub key: String,
    pub chars: u32,
}

#[derive(Default)]
pub struct Cache {
    pub rows: Vec<CacheRow>,
    pub chars: u64,
}

pub struct CacheGot {
    pub rows: Vec<CacheRow>,
    pub chars: u64,
    pub hit: bool,
}

pub struct CachePut {
    pub rows: Vec<CacheRow>,
    pub chars: u64,
    pub evicted: Vec<String>,
}

pub struct ActFacts {
    pub kind: ActKind,
    pub state: ActState,
    pub target: String,
    pub has_output: bool,
    pub has_exit: bool,
}

pub struct RunRow {
    pub at: u32,
    pub n: u32,
}

pub struct ActOut {
    pub rows: Vec<RunRow>,
    pub counts: Vec<u32>,
    pub failed: u32,
}

// Finished research / generate / check delegation with a result and a completion time.
pub fn has_result_area(f: &DelegFacts) -> bool {
    if !f.completed || !f.has_result || !f.completed_at_set {
        return false;
    }
    f.mode == DelegMode::Research || f.mode == DelegMode::Generate || f.mode == DelegMode::Check
}

fn find_key(rows: &[CacheRow], key: &str) -> Option<usize> {
    rows.iter().position(|r| r.key == key)
}

// A hit moves the row to the newest end (the host keeps the text under the key).
pub fn cache_get(c: Cache, key: &str) -> CacheGot {
    let mut rows = c.rows;
    let mut hit = false;
    if let Some(at) = find_key(&rows, key) {
        let row = rows.remove(at);
        rows.push(row);
        hit = true;
    }
    CacheGot { rows, chars: c.chars, hit }
}

// Replaces the key's row, appends it newest, then drops the oldest rows while more than one is left and
// (more than 50 rows or more than 2,000,000 chars). `evicted` lists the dropped keys, oldest first.
pub fn cache_put(c: Cache, key: &str, chars: u32) -> CachePut {
    let mut rows = c.rows;
    let mut total = c.chars;
    if let Some(at) = find_key(&rows, key) {
        total = total.saturating_sub(u64::from(rows[at].chars));
        rows.remove(at);
    }
    rows.push(CacheRow { key: key.to_owned(), chars });
    total += u64::from(chars);
    let n = rows.len();
    let mut cut = 0;
    while cut + 1 < n && (n - cut > 50 || total > 2_000_000) {
        total = total.saturating_sub(u64::from(rows[cut].chars));
        cut += 1;
    }
    let evicted: Vec<String> = rows.drain(..cut).map(|r| r.key).collect();
    CachePut { rows, chars: total, evicted }
}

// Indexes of the newest 3 result-area items by completion time (ties keep the earlier item), newest first.
pub fn auto_read(items: &[DelegFacts]) -> Vec<usize> {
    let mut ids: Vec<usize> = Vec::new();
    let mut ats: Vec<i64> = Vec::new();
    for (i, f) in items.iter().enumerate() {
        if has_result_area(f) {
            let rank = f.at.unwrap_or(0);
            let mut index = ids.len();
            while index > 0 && ats[index - 1] < rank {
                index -= 1;
            }
            if index < 3 {
                ids.insert(index, i);
                ats.insert(index, rank);
                ids.truncate(3);
                ats.truncate(3);
            }
        }
    }
    ids
}

// Folding needs more than 1200 UTF-16 units or more than 12 lines (`\n` only). UTF-16 units are counted from the UTF-8
// bytes: a lead byte is one unit (two for a 4-byte sequence), a continuation byte none.
pub fn is_long(text: &str) -> bool {
    let b = text.as_bytes();
    let mut units: usize = 0;
    let mut lines: usize = 1;
    for &c in b {
        if c == b'\n' {
            lines += 1;
            if lines > 12 {
                return true;
            }
        }
        if c < 128 || c >= 192 {
            units += 1;
            if c >= 240 {
                units += 1;
            }
            if units > 1200 {
                return true;
            }
        }
    }
    false
}

// JS whitespace (`\s`, `trim`) as UTF-8: one byte (tab..CR, space), U+00A0, or one of the 3-byte characters
// U+1680, U+2000-200A, U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF.
fn ws3(c0: u8, c1: u8, c2: u8) -> bool {
    match c0 {
        225 => c1 == 154 && c2 == 128,
        226 => {
            if c1 == 128 {
                c2 <= 138 || c2 == 168 || c2 == 169 || c2 == 175
            } else {
                c1 == 129 && c2 == 159
            }
        }
        227 => c1 == 128 && c2 == 128,
        _ => c0 == 239 && c1 == 187 && c2 == 191,
    }
}

// Byte length of the whitespace character that starts at `at`, 0 if none.
fn ws_fwd(s: &str, at: usize) -> usize {
    let b = s.as_bytes();
    let n = b.len();
    if at >= n {
        return 0;
    }
    let c = b[at];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if c == 194 && at + 1 < n && b[at + 1] == 160 {
        return 2;
    }
    if c >= 225 && at + 2 < n && ws3(c, b[at + 1], b[at + 2]) {
        return 3;
    }
    0
}

// Byte length of the whitespace character that ends at `end` (exclusive), 0 if none.
fn ws_back(s: &str, end: usize) -> usize {
    let b = s.as_bytes();
    let n = b.len();
    if end == 0 || end > n {
        return 0;
    }
    let c = b[end - 1];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if end >= 2 && b[end - 2] == 194 && c == 160 {
        return 2;
    }
    if end >= 3 && ws3(b[end - 3], b[end - 2], c) {
        return 3;
    }
    0
}

fn ends_with_at(s: &str, lo: usize, hi: usize, p: &str) -> bool {
    let b = s.as_bytes();
    let pattern = p.as_bytes();
    let m = pattern.len();
    if m > hi - lo {
        return false;
    }
    for k in 0..m {
        if b[hi - m + k] != pattern[k] {
            return false;
        }
    }
    true
}

// The token [lo, hi) is `zsh` / `bash` / `sh`, alone or after a path ending in '/'.
fn shell_token(s: &str, lo: usize, hi: usize) -> bool {
    let b = s.as_bytes();
    let mut m = 0;
    if ends_with_at(s, lo, hi, "zsh") {
        m = 3;
    } else if ends_with_at(s, lo, hi, "bash") {
        m = 4;
    } else if ends_with_at(s, lo, hi, "sh") {
        m = 2;
    }
    if m == 0 || hi - lo < m {
        return false;
    }
    hi - lo == m || b[hi - m - 1] == 47
}

// First index at or after `from` that does not start a whitespace character.
fn skip_ws(s: &str, from: usize) -> usize {
    let mut i = from;
    let mut w = ws_fwd(s, i);
    while w > 0 {
        i += w;
        w = ws_fwd(s, i);
    }
    i
}

// First index at or after `from` that starts a whitespace character, or the end.
fn skip_nonws(s: &str, from: usize) -> usize {
    let n = s.len();
    let mut i = from;
    while i < n && ws_fwd(s, i) == 0 {
        i += 1;
    }
    i
}

// `end` moved back over trailing whitespace characters, never below `lo`.
fn trim_end(s: &str, lo: usize, end: usize) -> usize {
    let mut hi = end;
    let mut w = ws_back(s, hi);
    while w > 0 && w <= hi - lo {
        hi -= w;
        w = ws_back(s, hi);
    }
    hi
}

// `-[a-z]*c` at `at` (a whole option token): the end of the token, or `at` if there is none.
fn c_option_end(s: &str, at: usize) -> usize {
    let b = s.as_bytes();
    let n = b.len();
    if at >= n || b[at] != 45 {
        return at;
    }
    let q = at + 1;
    let mut r = q;
    while r < n && b[r] >= 97 && b[r] <= 122 {
        r += 1;
    }
    if r > q && b[r - 1] == 99 {
        return r;
    }
    at
}

// What the activity row shows for a command: the inner command of `sh -c '...'` (zsh, bash or sh, optionally with a
// path, any `-[a-z]*c` option), without its single pair of quotes. Anything else is returned unchanged.
pub fn display_target(text: &str) -> String {
    let b = text.as_bytes();
    let n = b.len();
    let ts = skip_ws(text, 0);
    let te = trim_end(text, ts, n);
    if ts >= te {
        return text.to_owned();
    }
    let t1 = skip_nonws(text, ts);
    if t1 >= te || !shell_token(text, ts, t1) {
        return text.to_owned();
    }
    let p = skip_ws(text, t1);
    let o = c_option_end(text, p);
    if o == p || o >= te {
        return text.to_owned();
    }
    let p2 = skip_ws(text, o);
    if p2 == o || p2 >= te {
        return text.to_owned();
    }
    let quote = b[p2];
    if (quote != 34 && quote != 39) || te - p2 < 2 {
        return text.to_owned();
    }
    let last = b[te - 1];
    if last != quote {
        return text.to_owned();
    }
    let mut k = p2 + 1;
    while k < te - 1 {
        if b[k] == quote {
            return text.to_owned();
        }
        k += 1;
    }
    text[p2 + 1..te - 1].to_owned()
}

fn plain_state(s: ActState) -> bool {
    s == ActState::Started || s == ActState::Done
}

fn same_text(a: &str, b: &str) -> bool {
    a == b
}

// Same kind, state and target as the group's first entry.
fn joins(acts: &[ActFacts], first: usize, i: usize) -> bool {
    if acts[first].kind != acts[i].kind {
        return false;
    }
    if acts[first].state != acts[i].state {
        return false;
    }
    same_text(&acts[first].target, &acts[i].target)
}

fn plain(acts: &[ActFacts], i: usize) -> bool {
    !acts[i].has_output && !acts[i].has_exit
}

// The counting and grouping pass over an activity list: per-kind counts, the failed count and the run rows (index of
// the first entry of a run, entries in it). Consecutive plain entries with the same kind, state (started or done) and
// target form one run; entries with output or an exit code, failed and unknown entries stand alone.
pub fn group_activity(acts: &[ActFacts]) -> ActOut {
    let n = acts.len();
    let mut counts: Vec<u32> = vec![0; 7];
    let mut rows: Vec<RunRow> = Vec::new();
    let mut failed: u32 = 0;
    let mut first: usize = 0;
    let mut run: u32 = 0;
    for i in 0..n {
        counts[acts[i].kind as usize] += 1;
        if acts[i].state == ActState::Failed && failed < u32::MAX {
            failed += 1;
        }
        let merge = run > 0 && run < u32::MAX && plain(acts, i) && plain(acts, first) && plain_state(acts[i].state) && joins(acts, first, i);
        if run > 0 && merge {
            run += 1;
        } else {
            if run > 0 {
                rows.push(RunRow { at: first as u32, n: run });
            }
            first = i;
            run = 1;
        }
    }
    if run > 0 {
        rows.push(RunRow { at: first as u32, n: run });
    }
    ActOut { rows, counts, failed }
}
