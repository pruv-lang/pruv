// LMAP-UZ hand Rust: Lair src/backend/git-changes.ts (eaaf5fab3) pull blockers, incoming count, ancestor verdict, ff-merge failure
// text, pulled head, push target gates, index write gates, hash check, stage / unstage / revert path picks and the stageAll stale pick.
// Idiomatic shape: enums, Option, usize, &[T] views. The host runs every git command and passes its code / output.
// `trim` is the JS white-space table copied from gitfail. KD-N: the incoming count takes ASCII digits only (up to 15).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullFail { Detached, NoUpstream, Conflict, Dirty, TargetChanged, Diverged, OverwriteUntracked, Other }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe { Ancestor, Diverged, Problem }
#[derive(Clone, Debug)]
pub struct Entry { pub stage: u64, pub mode: String, pub sha: String }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexGate { Missing, Kind, Filter, Conflict, Write }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hashed { Problem, Same, Update }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageGate { Conflict, Stale, Go }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Revert { Conflict, TrackedInside, Gone, Trash, Checkout }

// ---------------------------------------------------------------- copied from bench/l3/gitfail (UH), unchanged
// `lit` (lower-case ASCII) occurs in t, ASCII case-insensitive (JS `/i` without `u` folds no non-ASCII letter to ASCII)
fn has_ci(t: &[u8], lit: &[u8]) -> bool {
    t.windows(lit.len()).any(|w| w.eq_ignore_ascii_case(lit))
}

// ---------------------------------------------------------------- JS trim: copied from bench/l3/ccsettings (unchanged)
// JS trim byte table from acctname (LMAPRB-P2).
fn space_at(t: &[u8], k: usize, hi: usize) -> usize {
    let c = t[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 0xC2 && k + 1 < hi && t[k + 1] == 0xA0 {
        return 2;
    }
    if k + 2 < hi {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 0xE1 && d == 0x9A && e == 0x80)
            || (c == 0xE2 && d == 0x80 && ((e >= 0x80 && e <= 0x8A) || e == 0xA8 || e == 0xA9 || e == 0xAF))
            || (c == 0xE2 && d == 0x81 && e == 0x9F)
            || (c == 0xE3 && d == 0x80 && e == 0x80)
            || (c == 0xEF && d == 0xBB && e == 0xBF)
        {
            return 3;
        }
    }
    0
}

/// Byte length of a JS white space / line terminator char ending at `hi` within t[lo..hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if hi - lo >= 2 && t[hi - 2] == 0xC2 && c == 0xA0 {
        return 2;
    }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 0xE1 && d == 0x9A && c == 0x80)
            || (a == 0xE2 && d == 0x80 && ((c >= 0x80 && c <= 0x8A) || c == 0xA8 || c == 0xA9 || c == 0xAF))
            || (a == 0xE2 && d == 0x81 && c == 0x9F)
            || (a == 0xE3 && d == 0x80 && c == 0x80)
            || (a == 0xEF && d == 0xBB && c == 0xBF)
        {
            return 3;
        }
    }
    0
}

// String.prototype.trim()
fn trimmed(text: &str) -> &str {
    let bytes = text.as_bytes();
    let mut lo = 0;
    let mut hi = bytes.len();
    while lo < hi {
        let width = space_at(bytes, lo, hi);
        if width == 0 { break; }
        lo += width;
    }
    while lo < hi {
        let width = space_before(bytes, lo, hi);
        if width == 0 { break; }
        hi -= width;
    }
    &text[lo..hi]
}

// ---------------------------------------------------------------- pull (git-changes.ts:860-900)
// status line kind: `u ` conflict, `1 ` / `2 ` dirty
fn line_mark(line: &str) -> u8 {
    let b = line.as_bytes();
    if b.len() < 2 || b[1] != b' ' {
        return 0;
    }
    b[0]
}

// detached, no upstream, conflict (MERGE_HEAD or a `u ` line), dirty (a `1 ` / `2 ` line), then target changed
pub fn pull_blocker(attached: bool, lines: &[String], merging: bool, head_out: &str, upstream: &str, expect_head: &str, expect_upstream: &str) -> Option<PullFail> {
    if !attached {
        return Some(PullFail::Detached);
    }
    if upstream.is_empty() {
        return Some(PullFail::NoUpstream);
    }
    if merging {
        return Some(PullFail::Conflict);
    }
    let mut dirty = false;
    for line in lines {
        let mark = line_mark(line);
        if mark == b'u' {
            return Some(PullFail::Conflict);
        }
        if mark == b'1' || mark == b'2' {
            dirty = true;
        }
    }
    if dirty {
        return Some(PullFail::Dirty);
    }
    if trimmed(head_out) != expect_head || upstream != expect_upstream {
        return Some(PullFail::TargetChanged);
    }
    None
}

// `rev-list --count`: exit 0 and an integer after the trim (empty is 0, as `Number('')`); None is the gitProblem throw (KD-N)
pub fn incoming_count(code: i64, out: &str) -> Option<u64> {
    if code != 0 {
        return None;
    }
    let mut n: u64 = 0;
    for &b in trimmed(out).as_bytes() {
        if !b.is_ascii_digit() || n > 99_999_999_999_999 {
            return None;
        }
        n = n * 10 + (b - b'0') as u64;
    }
    Some(n)
}

// `merge-base --is-ancestor`: 1 diverged, 0 ancestor, else a problem
pub fn ancestor_verdict(code: i64) -> Probe {
    if code == 1 {
        return Probe::Diverged;
    }
    if code != 0 {
        return Probe::Problem;
    }
    Probe::Ancestor
}

// ff-only merge stderr, regexes in Lair order
pub fn merge_failure(stderr: &str) -> PullFail {
    let t = stderr.as_bytes();
    if has_ci(t, b"untracked working tree files would be overwritten") {
        return PullFail::OverwriteUntracked;
    }
    if has_ci(t, b"local changes to the following files would be overwritten") {
        return PullFail::Dirty;
    }
    if has_ci(t, b"not possible to fast-forward") || has_ci(t, b"diverging") {
        return PullFail::Diverged;
    }
    if has_ci(t, b"unmerged") || has_ci(t, b"conflict") {
        return PullFail::Conflict;
    }
    PullFail::Other
}

// `after || upstream.oid` on the trimmed `rev-parse HEAD` output
pub fn pulled_head<'a>(after_out: &'a str, oid: &'a str) -> &'a str {
    let after = trimmed(after_out);
    if after.is_empty() {
        return oid;
    }
    after
}

// ---------------------------------------------------------------- pushTarget gates (git-changes.ts:901-912)
pub fn push_target_gate(attached: bool, remote: &str, names: &[String], named_code: i64, named_out: &str, branch: &str, head_out: &str, oid: &str,
                        urls: &[String], shown: &[String]) -> Option<PullFail> {
    if !attached {
        return Some(PullFail::Detached);
    }
    if remote.starts_with('-') || !names.iter().any(|name| name == remote) {
        return Some(PullFail::TargetChanged);
    }
    if named_code != 0 || trimmed(named_out) != branch {
        return Some(PullFail::Other);
    }
    if trimmed(head_out) != oid {
        return Some(PullFail::TargetChanged);
    }
    if urls != shown {
        return Some(PullFail::TargetChanged);
    }
    None
}

// ---------------------------------------------------------------- writeIndex gates (git-changes.ts:1090-1106)
pub fn write_index_gate(entries: &[Entry], blocked: bool, version: &str) -> IndexGate {
    if entries.len() != 1 || entries[0].stage != 0 {
        return IndexGate::Missing;
    }
    let stage0 = &entries[0];
    if stage0.mode != "100644" && stage0.mode != "100755" {
        return IndexGate::Kind;
    }
    if blocked {
        return IndexGate::Filter;
    }
    if stage0.sha != version {
        return IndexGate::Conflict;
    }
    IndexGate::Write
}

// `hash-object` result: exit 0 and /^[0-9a-f]{40,64}$/ after the trim, then same sha -> no update
pub fn hash_gate(code: i64, out: &str, old_sha: &str) -> Hashed {
    let sha = trimmed(out);
    let b = sha.as_bytes();
    if code != 0 || b.len() < 40 || b.len() > 64 || !b.iter().all(|&c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) {
        return Hashed::Problem;
    }
    if sha == old_sha {
        return Hashed::Same;
    }
    Hashed::Update
}

// ---------------------------------------------------------------- stageFile / unstageFile (git-changes.ts:1206-1232)
// conflict from the stage list, then the version the diff showed against the host's current file version
pub fn stage_gate(entries: &[Entry], version: &Option<String>, current: &str) -> StageGate {
    if entries.iter().any(|e| e.stage != 0) {
        return StageGate::Conflict;
    }
    if let Some(v) = version {
        if current != v {
            return StageGate::Stale;
        }
    }
    StageGate::Go
}

// `add -A -- path [old]`: the rename old path joins only when it is indexed and absent on disk
pub fn stage_paths(path: &str, old: &Option<String>, old_indexed: bool, old_on_disk: bool) -> Vec<String> {
    let mut paths = Vec::with_capacity(2);
    paths.push(path.to_string());
    if let Some(o) = old {
        if !o.is_empty() && old_indexed && !old_on_disk {
            paths.push(o.clone());
        }
    }
    paths
}

// `reset -q HEAD -- path [old]` with a HEAD, else `rm --cached -q -r -- path`
pub fn unstage_paths(path: &str, old: &Option<String>, has_head: bool) -> Vec<String> {
    let mut paths = Vec::with_capacity(2);
    paths.push(path.to_string());
    if has_head {
        if let Some(o) = old {
            if !o.is_empty() {
                paths.push(o.clone());
            }
        }
    }
    paths
}

// ---------------------------------------------------------------- revertFile (git-changes.ts:1235-1249)
pub fn revert_gate(entries: &[Entry], tracked_inside: bool, on_disk: bool) -> Revert {
    if entries.iter().any(|e| e.stage != 0) {
        return Revert::Conflict;
    }
    if entries.is_empty() {
        if tracked_inside {
            return Revert::TrackedInside;
        }
        if !on_disk {
            return Revert::Gone;
        }
        return Revert::Trash;
    }
    Revert::Checkout
}

// ---------------------------------------------------------------- stageAll stale pick (git-changes.ts:1136-1140)
// the first versions entry (Object.entries order) whose current host version differs
pub fn first_stale(versions: &[String], current: &[String]) -> Option<usize> {
    versions.iter().zip(current).position(|(v, c)| v != c)
}
