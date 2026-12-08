// LMAP-UE hand Rust: decisions of Lair 5144fa1c7 src/backend/worktrees.ts (git porcelain parses, the problem list of the merge
// preview, the remote-merge evidence, the clean preview counts). Bytes are walked as u8 / usize (LMAPHE-S1). Same functions in
// the same order as root.pruv.
use std::collections::HashSet;

fn is_ws(b: u8) -> bool {
    b == 32 || (9..=13).contains(&b)
}

fn units_at(b: u8) -> usize {
    match b {
        128..=191 => 0,
        240..=255 => 2,
        _ => 1,
    }
}

/// `text.length` cut: the longest prefix (char boundary) of at most `max` UTF-16 units
fn cut_units(s: &str, max: usize) -> &str {
    let mut units = 0;
    let mut end = 0;
    for (i, c) in s.char_indices() {
        let u = c.len_utf16();
        if units + u > max {
            break;
        }
        units += u;
        end = i + c.len_utf8();
    }
    &s[..end]
}

fn trim_ascii_ws(s: &str) -> &str {
    let b = s.as_bytes();
    let mut lo = 0;
    while lo < b.len() && is_ws(b[lo]) {
        lo += 1;
    }
    let mut hi = b.len();
    while hi > lo && is_ws(b[hi - 1]) {
        hi -= 1;
    }
    &s[lo..hi]
}

// ---------------------------------------------------------------- gitReason
pub fn git_reason(timed_out: bool, err: &str, out: &str) -> String {
    if timed_out {
        return "시간이 너무 오래 걸려 멈췄어.".to_string();
    }
    let text = trim_ascii_ws(if err.is_empty() { out } else { err });
    let b = text.as_bytes();
    let mut start = 0;
    let mut newlines = 0;
    let mut i = b.len();
    while i > 0 {
        i -= 1;
        if b[i] == 10 {
            newlines += 1;
            if newlines == 3 {
                start = i + 1;
                break;
            }
        }
    }
    let mut collapsed = String::with_capacity(b.len() - start);
    let mut k = start;
    while k < b.len() {
        if is_ws(b[k]) {
            while k < b.len() && is_ws(b[k]) {
                k += 1;
            }
            collapsed.push(' ');
        } else {
            let mut j = k;
            while j < b.len() && !is_ws(b[j]) {
                j += 1;
            }
            collapsed.push_str(&text[k..j]);
            k = j;
        }
    }
    let cut = cut_units(&collapsed, 300);
    if cut.is_empty() {
        return "Git 이 이유를 알리지 않았어.".to_string();
    }
    cut.to_string()
}

// ---------------------------------------------------------------- status parses
pub struct StatusEntry {
    pub code: String,
    pub path: String,
}

/// `out.split('\0').filter(Boolean)`
pub fn split_z(out: &str) -> Vec<String> {
    out.split('\0').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect()
}

/// `git status --porcelain=v1 -z` boxes: items of at least 4 bytes, code = first 2, path from 3
pub fn status_entries(out: &str) -> Vec<StatusEntry> {
    let mut entries = Vec::new();
    for item in out.split('\0') {
        let b = item.as_bytes();
        if b.len() >= 4 && b[0] < 128 && b[1] < 128 && b[2] < 128 {
            entries.push(StatusEntry { code: item[..2].to_string(), path: item[3..].to_string() });
        }
    }
    entries
}

fn is_unmerged(code: &str) -> bool {
    let b = code.as_bytes();
    b.contains(&b'U') || (b.len() == 2 && ((b[0] == b'A' && b[1] == b'A') || (b[0] == b'D' && b[1] == b'D')))
}

pub fn unresolved(merging: bool, entries: &[StatusEntry]) -> bool {
    merging || entries.iter().any(|e| is_unmerged(&e.code))
}

/// `split(/\r?\n/).filter(Boolean).slice(0, 30)`
pub fn status_summary(out: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut pieces = out.split('\n').peekable();
    while let Some(p) = pieces.next() {
        let line = if pieces.peek().is_some() { p.strip_suffix('\r').unwrap_or(p) } else { p };
        if !line.is_empty() {
            lines.push(line.to_string());
            if lines.len() == 30 {
                break;
            }
        }
    }
    lines
}

/// plannedPaths: the diff names, then (include_dirty) the dirty paths with one trailing `/` stripped, first-seen, no duplicates
pub fn planned_paths(names: &str, dirty_out: &str, include_dirty: bool) -> Vec<String> {
    let listed = split_z(names);
    let mut dirty: Vec<String> = Vec::new();
    if include_dirty {
        for e in status_entries(dirty_out) {
            dirty.push(e.path.strip_suffix('/').unwrap_or(&e.path).to_string());
        }
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out = Vec::new();
    for p in listed.iter().chain(dirty.iter()) {
        if seen.insert(p.as_str()) {
            out.push(p.clone());
        }
    }
    out
}

/// overwriteRisks: the union of the `-z` outputs, UTF-16 code unit order (byte order here, README KD-2)
pub fn overwrite_risks(outs: &[String]) -> Vec<String> {
    let mut all: Vec<&str> = Vec::new();
    for out in outs {
        all.extend(out.split('\0').filter(|s| !s.is_empty()));
    }
    all.sort();
    all.dedup();
    all.into_iter().map(|s| s.to_string()).collect()
}

// ---------------------------------------------------------------- aheadBehind
pub struct AB {
    pub ok: bool,
    pub ahead: u64,
    pub behind: u64,
}

fn digits(tok: &str) -> Option<u64> {
    let b = tok.as_bytes();
    if b.is_empty() || b.len() > 15 || !b.iter().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(b.iter().fold(0, |a, c| a * 10 + (c - b'0') as u64))
}

/// `rev-list --left-right --count base...HEAD` -> `behind ahead`
pub fn ahead_behind(code: i64, out: &str) -> AB {
    let none = AB { ok: false, ahead: 0, behind: 0 };
    if code != 0 {
        return none;
    }
    let mut toks = trim_ascii_ws(out).split(|c: char| c.is_ascii() && is_ws(c as u8)).filter(|t| !t.is_empty());
    match (toks.next().and_then(digits), toks.next().and_then(digits)) {
        (Some(behind), Some(ahead)) => AB { ok: true, ahead, behind },
        _ => none,
    }
}

// ---------------------------------------------------------------- remoteLost / autoDeletable
pub struct Remote {
    pub has: bool,
    pub is_head: bool,
    pub anc: bool,
    pub count_ok: bool,
    pub count: u64,
    pub rev_anc: bool,
}
pub struct Best {
    pub found: bool,
    pub count: u64,
    pub at: usize,
}

/// the evidence with the smallest count, the reverse walk keeps the first found on a tie
pub fn remote_lost(merges: &[Remote]) -> Best {
    let mut best = Best { found: false, count: 0, at: 0 };
    for (at, m) in merges.iter().enumerate().rev() {
        if !m.has {
            continue;
        }
        let count = if m.is_head {
            Some(0)
        } else if m.anc {
            if m.count_ok { Some(m.count) } else { None }
        } else if m.rev_anc {
            Some(0)
        } else {
            None
        };
        if let Some(count) = count {
            if !best.found || count < best.count {
                best = Best { found: true, count, at };
            }
        }
    }
    best
}

pub struct RemoteHit {
    pub has: bool,
    pub anc: bool,
}

pub fn auto_deletable(has_oid: bool, is_base: bool, merged_eq: bool, hits: &[RemoteHit]) -> bool {
    if !has_oid || is_base {
        return false;
    }
    merged_eq || hits.iter().any(|h| h.has && h.anc)
}

// ---------------------------------------------------------------- cleanPreview counts
#[derive(Clone, Copy)]
pub enum LoseKind {
    Unmerged,
    Nested,
    Ignored,
    Untracked,
    Tracked,
}
pub struct CleanEntry {
    pub code: String,
    pub path: String,
    pub nested_git: bool,
    pub same: bool,
}
pub struct LoseRow {
    pub kind: LoseKind,
    pub path: String,
}
pub struct CleanOut {
    pub unmerged: u64,
    pub tracked: usize,
    pub untracked: usize,
    pub ignored: usize,
    pub nested: usize,
    pub lose: usize,
    pub names: Vec<LoseRow>,
}

/// the counting loop of cleanPreview: `links` are the 160000 paths whose `.git` exists, an entry class `!!` / `??` / else, the
/// nested paths sorted, the list order unmerged / nested / names cut at `cap`
pub fn clean_counts(entries: &[CleanEntry], links: &[String], unmerged: u64, cap: usize) -> CleanOut {
    let mut nested: Vec<&str> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for l in links {
        if seen.insert(l.as_str()) {
            nested.push(l.as_str());
        }
    }
    let (mut tracked, mut untracked, mut ignored) = (0, 0, 0);
    let mut rows: Vec<LoseRow> = Vec::new();
    for e in entries {
        let path = e.path.strip_suffix('/').unwrap_or(&e.path);
        let slash = e.path.ends_with('/');
        if slash && e.code != "  " && e.nested_git {
            if seen.insert(path) {
                nested.push(path);
            }
            continue;
        }
        if seen.contains(path) {
            continue;
        }
        let kind = if e.code == "!!" {
            if !slash && e.same {
                continue;
            }
            ignored += 1;
            LoseKind::Ignored
        } else if e.code == "??" {
            untracked += 1;
            LoseKind::Untracked
        } else {
            tracked += 1;
            LoseKind::Tracked
        };
        if rows.len() < cap {
            rows.push(LoseRow { kind, path: e.path.clone() });
        }
    }
    nested.sort();
    let lose = usize::from(unmerged > 0) + nested.len() + tracked + untracked + ignored;
    let mut names: Vec<LoseRow> = Vec::new();
    if unmerged > 0 && names.len() < cap {
        names.push(LoseRow { kind: LoseKind::Unmerged, path: unmerged.to_string() });
    }
    for p in &nested {
        if names.len() < cap {
            names.push(LoseRow { kind: LoseKind::Nested, path: p.to_string() });
        }
    }
    for r in rows {
        if names.len() < cap {
            names.push(r);
        }
    }
    CleanOut { unmerged, tracked, untracked, ignored, nested: nested.len(), lose, names }
}

// ---------------------------------------------------------------- mergePreview
#[derive(Clone, Copy)]
pub enum Gate {
    Pass,
    NoBase,
    BaseGone,
    DirMissing,
    HeadUnreadable,
}

pub fn preview_gate(base: &str, base_exists: bool, dir_exists: bool, head_ok: bool) -> Gate {
    if base.is_empty() {
        Gate::NoBase
    } else if !base_exists {
        Gate::BaseGone
    } else if !dir_exists {
        Gate::DirMissing
    } else if !head_ok {
        Gate::HeadUnreadable
    } else {
        Gate::Pass
    }
}

#[derive(Clone, Copy)]
pub enum Problem {
    Branch,
    Detached,
    Merging,
    Dirty,
    Overwrite,
    OverwriteMore,
    Unresolved,
    Nothing,
}
pub struct ProblemRow {
    pub problem: Problem,
    pub files: String,
    pub more: usize,
}
pub struct MergeOut {
    pub problems: Vec<ProblemRow>,
    pub message: String,
}

fn row(problem: Problem) -> ProblemRow {
    ProblemRow { problem, files: String::new(), more: 0 }
}

/// the problem list order of mergePreview (nothing, unresolved, then sourceCheck: branch / detached, merging else dirty,
/// overwrite) and the message pick
#[allow(clippy::too_many_arguments)]
pub fn merge_problems(base: &str, has_src: bool, src: &str, merging: bool, dirty: bool, risks: &[String], conflicted: bool, lines: usize, landed: bool, ahead: u64, subject_ok: bool, subject: &str, branch: &str) -> MergeOut {
    let mut problems = Vec::new();
    if !has_src {
        problems.push(row(Problem::Detached));
    } else if src != base {
        problems.push(row(Problem::Branch));
    }
    if merging {
        problems.push(row(Problem::Merging));
    } else if dirty {
        problems.push(row(Problem::Dirty));
    }
    if !risks.is_empty() {
        let files = risks.iter().take(5).map(|s| s.as_str()).collect::<Vec<_>>().join(", ");
        let more = risks.len().saturating_sub(5);
        problems.push(ProblemRow { problem: if more > 0 { Problem::OverwriteMore } else { Problem::Overwrite }, files, more });
    }
    if conflicted {
        problems.insert(0, row(Problem::Unresolved));
    }
    if lines == 0 && landed {
        problems.insert(0, row(Problem::Nothing));
    }
    let trimmed = trim_ascii_ws(subject);
    let message = if ahead == 1 && subject_ok && !trimmed.is_empty() { cut_units(trimmed, 200).to_string() } else { format!("{branch} 합치기") };
    MergeOut { problems, message }
}
