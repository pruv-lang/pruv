// LMAP-VQ hand Rust: Lair src/backend/github.ts (edf5b7659) baseCandidates 978-984, positive 1232, draftIssue 1293-1301,
// draftExtIssue 1304-1311 and the `text` callee 420 (already a host read in LMAP-VN bench/l3/ghprrec: here the host
// passes `Option<String>` fields and `text` is `unwrap_or("")`). root.pruv has the same structure.
// Host work, not ported: branchOnRemote (git; asked only when `needs_remote_check` holds), the session store reads (one
// Option-field record per session, in `issueSessions` order) and `typeof` / `Number.isInteger` reads.

// ---- JS String.prototype.trim set on UTF-8 bytes (copied from bench/l3/actionpick <- schedpick, LMAP-TG; the `wide`
// flag is dropped: it is false everywhere in this piece).
fn space_width(text: &str, i: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let a: u8 = b[i];
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle: u8 = b[i + 1];
        let c: u8 = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    0
}

fn space_before(text: &str, lo: usize, hi: usize) -> usize {
    if space_width(text, hi - 1) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3) == 3 { return 3; }
    0
}

fn trim_start(text: &str, lo: usize, hi: usize) -> usize {
    let mut start: usize = lo;
    while start < hi {
        let width: usize = space_width(text, start);
        if width == 0 || width > hi - start { break; }
        start += width;
    }
    start
}

fn trim_end(text: &str, lo: usize, hi: usize) -> usize {
    let mut end: usize = hi;
    while end > lo {
        let width: usize = space_before(text, lo, end);
        if width == 0 { break; }
        end -= width;
    }
    end
}

fn trimmed(text: &str) -> &str {
    let n: usize = text.len();
    let lo: usize = trim_start(text, 0, n);
    let hi: usize = trim_end(text, lo, n);
    &text[lo..hi]
}

// ---- baseCandidates (978-984). `wanted` is `deps.worktreeBaseRef` untrimmed, "" when absent; `on_remote` is the host's
// branchOnRemote answer, asked only when needs_remote_check holds (else pass false).
pub struct Bases { pub base_branches: Vec<String>, pub default_base: String }

pub fn needs_remote_check(default_branch: &str, wanted_raw: &str) -> bool {
    let wanted: &str = trimmed(wanted_raw);
    !wanted.is_empty() && wanted != default_branch
}

pub fn base_candidates(default_branch: &str, wanted_raw: &str, on_remote: bool) -> Bases {
    let mut branches: Vec<String> = Vec::new();
    if !default_branch.is_empty() { branches.push(default_branch.to_string()); }
    if on_remote {
        let wanted: &str = trimmed(wanted_raw);
        if !wanted.is_empty() && wanted != default_branch {
            branches.push(wanted.to_string());
            return Bases { base_branches: branches, default_base: wanted.to_string() };
        }
    }
    Bases { base_branches: branches, default_base: default_branch.to_string() }
}

// ---- positive (1232): the host passes `Some(n)` only for an integer number (`Number.isInteger`, within 2^53).
fn positive(n: i64) -> bool { n > 0 && n <= 2_147_483_647 }

// ---- text (420), on a host-read field.
fn text(value: &Option<String>) -> String {
    match value { Some(t) => t.clone(), None => String::new() }
}

// `a.toLowerCase() === b.toLowerCase()` with an ASCII fold (KD-1: JS folds all of Unicode). fold / fold_eq are copied
// from bench/l3/ghprrec (LMAP-VN).
fn fold(b: u8) -> u8 { if b >= 65 && b <= 90 { b + 32 } else { b } }

fn fold_eq(a: &str, b: &str) -> bool {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    if x.len() != y.len() { return false; }
    let mut j: usize = 0;
    while j < x.len() {
        if fold(x[j]) != fold(y[j]) { return false; }
        j += 1;
    }
    true
}

// ---- draftIssue (1293-1301): the first link in session order with a positive number and string host / repo.
pub struct Link { pub host: Option<String>, pub repo: Option<String>, pub number: Option<i64>, pub title: Option<String>, pub url: Option<String> }
pub struct Draft { pub host: String, pub repo: String, pub number: i64, pub title: String, pub url: String, pub same_repo: bool }

pub fn draft_issue(links: &[Link], host: &str, base_repo: &str) -> Option<Draft> {
    for link in links {
        if let Some(number) = link.number {
            if positive(number) {
                if let Some(h) = &link.host {
                    if let Some(r) = &link.repo {
                        return Some(Draft { host: h.clone(), repo: r.clone(), number, title: text(&link.title), url: text(&link.url),
                            same_repo: fold_eq(h, host) && fold_eq(r, base_repo) });
                    }
                }
            }
        }
    }
    None
}

// ---- draftExtIssue (1304-1311): the first Linear / Jira link in session order with a non-empty string key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source { Linear, Jira }
pub struct ExtLink {
    pub source: Option<String>, pub key: Option<String>, pub title: Option<String>, pub url: Option<String>,
    pub origin: Option<String>, pub at: Option<String>,
}
pub struct ExtDraft { pub source: Source, pub key: String, pub title: String, pub url: String, pub origin: String, pub at: String }

fn source_of(source: &Option<String>) -> Option<Source> {
    match source.as_deref() { Some("linear") => Some(Source::Linear), Some("jira") => Some(Source::Jira), _ => None }
}

pub fn draft_ext_issue(links: &[ExtLink]) -> Option<ExtDraft> {
    for link in links {
        if let Some(source) = source_of(&link.source) {
            if let Some(k) = &link.key {
                if !k.is_empty() {
                    return Some(ExtDraft { source, key: k.clone(), title: text(&link.title), url: text(&link.url),
                        origin: text(&link.origin), at: text(&link.at) });
                }
            }
        }
    }
    None
}
