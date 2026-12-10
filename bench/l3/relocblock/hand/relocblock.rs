// LMAP-TU / LMAP-ZT hand Rust: the decision half of Lair dc75b4738 src/backend/project-relocate/scope.ts, back part
// (relocateBlocks, the PR folder list, unmanagedWorktrees parse / sort, gitTopLevel, the planIdOf JSON text) and
// project-relocate/job.ts (readShape, recoveryAction, renameRecoveryAction, the rollbackArchives step pick). The host keeps
// every deps closure and Set, runGit, createHash, the fs calls and JSON.parse, and passes materialised rows (README.md
// "Entries"). The map_path / within_path block is bench/l3/relocrows' (ZJ, `Vec<Span>`), copied as is; json_string is
// bench/l3/riskgate's JSON.stringify escape. Bytes are walked as u8 with usize positions, never widened to i64 (LMAPHE-S1).
#![allow(dead_code)]
use std::collections::HashSet;

// ------------------------------------------------------------------ shared separator rule (later file pieces reuse it)
/// Path separator of one OS: '/' everywhere, '\' too on Windows.
pub fn is_sep(windows: bool, b: u8) -> bool {
    b == b'/' || (windows && b == b'\\')
}

/// End of the segment that starts at `i`: the next separator or the end.
pub fn seg_end(p: &[u8], windows: bool, i: usize) -> usize {
    let mut j = i;
    while j < p.len() && !is_sep(windows, p[j]) {
        j += 1;
    }
    j
}

fn is_dotdot(p: &[u8], a: usize, b: usize) -> bool {
    b - a == 2 && p[a] == b'.' && p[a + 1] == b'.'
}

/// A kept path segment `[lo, hi)`.
#[derive(Clone, Copy)]
pub struct Span {
    pub lo: usize,
    pub hi: usize,
}

/// normalizeString: the kept segments of `p`. '.' and empty segments drop; '..' pops the last kept segment unless
/// there is none or it is '..' itself, and then stays only when `above_root`.
fn norm_spans(p: &[u8], above_root: bool) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut i = 0;
    while i <= p.len() {
        let e = seg_end(p, false, i);
        if is_dotdot(p, i, e) {
            let k = spans.len();
            if k > 0 && !is_dotdot(p, spans[k - 1].lo, spans[k - 1].hi) {
                spans.truncate(k - 1);
            } else if above_root {
                spans.push(Span { lo: i, hi: e });
            }
        } else if e > i && !(e - i == 1 && p[i] == b'.') {
            spans.push(Span { lo: i, hi: e });
        }
        i = e + 1;
    }
    spans
}

/// The spans joined by '/', appended to out.
fn push_spans(mut out: String, p: &str, spans: &[Span]) -> String {
    let mut k = 0;
    while k < spans.len() {
        if k > 0 {
            out.push('/');
        }
        out.push_str(&p[spans[k].lo..spans[k].hi]);
        k += 1;
    }
    out
}

/// posix.resolve of an absolute path: '/' and the normalized segments, no trailing '/'.
pub fn resolve_abs(p: &str) -> String {
    let spans = norm_spans(p.as_bytes(), false);
    let out = String::from("/");
    push_spans(out, p, &spans)
}

/// posix.normalize.
pub fn normalize(p: &str) -> String {
    let b = p.as_bytes();
    if b.is_empty() {
        return String::from(".");
    }
    let abs = b[0] == b'/';
    let trailing = b[b.len() - 1] == b'/';
    let spans = norm_spans(b, !abs);
    if spans.is_empty() {
        if abs {
            return String::from("/");
        }
        return String::from(if trailing { "./" } else { "." });
    }
    let out = if abs { String::from("/") } else { String::new() };
    let mut out = push_spans(out, p, &spans);
    if trailing {
        out.push('/');
    }
    out
}

/// posix.join(to, part) for a non-empty `part`.
pub fn join(to: &str, part: &str) -> String {
    if to.is_empty() {
        return normalize(part);
    }
    let mut joined = String::from(to);
    joined.push('/');
    joined.push_str(part);
    normalize(&joined)
}

// ------------------------------------------------------------------ project-relocate/map.ts createPathMap (posix)
/// Where `path` moves when the project folder `from` moves to `to`; a path outside `from` stays as it is.
/// A `from` that is not absolute would resolve against process.cwd(); the port keeps the path (KD-1).
pub fn map_path(from: &str, to: &str, path: &str) -> String {
    let p = path.as_bytes();
    let f = from.as_bytes();
    if p.is_empty() || p[0] != b'/' || f.is_empty() || f[0] != b'/' {
        return String::from(path);
    }
    let rf = resolve_abs(from);
    let rp = resolve_abs(path);
    let (a, b) = (rf.as_bytes(), rp.as_bytes());
    if a == b {
        return String::from(to);
    }
    // withinKey: rp starts with rf + '/' (rf itself when it is the root).
    let start = if a.len() == 1 { 1 } else { a.len() + 1 };
    if b.len() < start || (a.len() > 1 && (&b[..a.len()] != a || b[a.len()] != b'/')) {
        return String::from(path);
    }
    // escapes(): a part starting "..\" counts as leaving the folder on posix too (accident kept, KD-2).
    if b.len() >= start + 3 && b[start] == b'.' && b[start + 1] == b'.' && b[start + 2] == b'\\' {
        return String::from(path);
    }
    join(to, &rp[start..])
}


// ------------------------------------------------------------------ path-compare.ts withinPath (posix, allowSame)
/// withinKey(rootKey, pathKey, true, posix) (bench/l3/pathcmp within_key, the posix arm).
fn within_key(r: &[u8], p: &[u8]) -> bool {
    if r == p {
        return true;
    }
    if !r.is_empty() && r[r.len() - 1] == b'/' {
        return p.starts_with(r);
    }
    p.len() > r.len() && p.starts_with(r) && p[r.len()] == b'/'
}

/// withinPath(from, key) on posix. A relative or empty side would resolve against process.cwd(); the port says
/// "not inside" (KD-1, the same rule as map_path's KD-1).
fn within_path(from: &str, key: &str) -> bool {
    let (f, k) = (from.as_bytes(), key.as_bytes());
    if f.is_empty() || f[0] != b'/' || k.is_empty() || k[0] != b'/' {
        return false;
    }
    within_key(resolve_abs(from).as_bytes(), resolve_abs(key).as_bytes())
}

// ------------------------------------------------------------------ scope.ts (back part)
const MAX_TEXT: usize = 1_000_000;

fn within(from: &str, key: &str) -> bool {
    from.len() <= MAX_TEXT && key.len() <= MAX_TEXT && within_path(from, key)
}

fn copy_text(s: &str) -> String {
    String::from(s)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Code {
    NoWorkspace, RestartPending, Running, Terminal, Delegation, Apply, Restore, WorktreeBusy, SchedulePrecheck, PrCreate,
    ForeignOwner, CoeditUnsaved, OldAliveWorktrees, SourceRead, GithubRead,
}
/// sessionBusyReason's answer (the host evaluates it per session).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Busy { Terminal, Delegation, Apply, Restore }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage { Creating, Preparing, Merging, Ready, Removed }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WtKind { Worktree, Copy }

/// The scope plus the flags the host evaluated (workspacePath / restartRequired / sourceReading / coeditBusyWithin(from) /
/// adminHeld and precheckRunning for from and to).
pub struct ScopeIn {
    pub from: String, pub to: String, pub old_exists: bool, pub rename: bool, pub no_workspace: bool, pub restart_pending: bool,
    pub source_read: bool, pub coedit: bool, pub held_from: bool, pub held_to: bool, pub precheck_from: bool, pub precheck_to: bool,
}
pub struct SessB { pub id: String, pub project_path: String, pub running: bool, pub busy: Option<Busy>, pub foreign: bool }
/// A worktree record; `inside` marks the ones in scope.worktrees, `held` is adminHeld(dir).
pub struct WtB { pub dir: String, pub source_root: String, pub stage: Stage, pub kind: WtKind, pub held: bool, pub inside: bool }
/// One entry of a worktree record's sessionIds.
pub struct WtSess { pub owner: usize, pub session: String }
/// creatingPrWithin / githubReadingWithin of the folder at the same position of the PR folder list.
pub struct PrFlag { pub creating: bool, pub github: bool }
pub struct Block { pub code: Code, pub sessions: Vec<String>, pub path: Option<String> }

fn live(record: &WtB) -> bool {
    record.stage != Stage::Removed
}

fn has_text(v: &[String], s: &str) -> bool {
    v.iter().any(|item| item == s)
}

fn push_new(mut out: Vec<String>, folder: &str) -> Vec<String> {
    if !has_text(&out, folder) {
        out.push(copy_text(folder));
    }
    out
}

/// The PR-creation check folders: from, to, gitRoots, live worktree dirs, gitTops, deduped by samePath in that order.
fn pr_folder_list(from: &str, to: &str, git_roots: &[String], worktrees: &[WtB], git_tops: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    out = push_new(out, from);
    out = push_new(out, to);
    for root in git_roots {
        out = push_new(out, root);
    }
    for record in worktrees {
        if record.inside && live(record) {
            out = push_new(out, &record.dir);
        }
    }
    for top in git_tops {
        out = push_new(out, top);
    }
    out
}

pub fn pr_folders(from: &str, to: &str, git_roots: &[String], worktrees: &[WtB], git_tops: &[String]) -> Vec<String> {
    pr_folder_list(from, to, git_roots, worktrees, git_tops)
}

/// One `add(code, sessionIds, path)` fact: a session id and / or a path of one code.
struct Ev { code: Code, id: String, has_id: bool, path: String, has_path: bool }

fn add(mut evs: Vec<Ev>, code: Code, id: &str, has_id: bool, path: &str, has_path: bool) -> Vec<Ev> {
    if evs.len() < 1_099_511_627_775 {
        evs.push(Ev { code, id: id.to_string(), has_id, path: path.to_string(), has_path });
    }
    evs
}

/// A session id with its row index: a comparator cannot capture the session list (GAPFIX5-C1), so the ids travel with
/// the index (hand and Pruv alike).
struct IdKey { id: String, index: usize }

fn by_id(a: &IdKey, b: &IdKey) -> std::cmp::Ordering {
    a.id.as_bytes().cmp(b.id.as_bytes()).then(a.index.cmp(&b.index))
}

/// The ids of one code, sorted by byte order (JS `sort()` code units) with duplicates dropped.
fn sorted_ids(evs: &[Ev], code: Code) -> Vec<String> {
    let mut keys: Vec<IdKey> = Vec::new();
    for (i, ev) in evs.iter().enumerate() {
        if ev.code == code && ev.has_id {
            keys.push(IdKey { id: ev.id.clone(), index: i });
        }
    }
    keys.sort_by(by_id);
    let mut out: Vec<String> = Vec::new();
    for key in &keys {
        if out.last().map_or(true, |prev| *prev != key.id) {
            out.push(key.id.clone());
        }
    }
    out
}

fn within_any(tops: &[String], key: &str) -> bool {
    tops.iter().any(|top| within(top, key))
}

fn top_holds(tops: &[String], key: &str) -> bool {
    tops.iter().any(|top| top == key || within(top, key))
}

fn order_has(order: &[Code], code: Code) -> bool {
    order.contains(&code)
}

/// relocateBlocks: the blocks by code in first-add order, session ids merged and sorted, the first path kept.
/// Check order of Lair: no-workspace, restart-pending, per sorted candidate session (running, busy reason, foreign owner),
/// worktree-busy by stage / hold per live inside worktree, from / to hold, precheck, PR create, coedit, github read,
/// source read, old-alive-worktrees (not for a rename).
pub fn relocate_blocks(
    scope: &ScopeIn, scope_sessions: &[String], sessions: &[SessB], worktrees: &[WtB], wt_sessions: &[WtSess],
    git_roots: &[String], git_tops: &[String], pr: &[PrFlag],
) -> Vec<Block> {
    let prs = pr_folder_list(&scope.from, &scope.to, git_roots, worktrees, git_tops);
    let mut evs: Vec<Ev> = Vec::new();
    if scope.no_workspace {
        evs = add(evs, Code::NoWorkspace, "", false, "", false);
    }
    if scope.restart_pending {
        evs = add(evs, Code::RestartPending, "", false, "", false);
    }
    let mut candidates: HashSet<String> = HashSet::new();
    for id in scope_sessions {
        candidates.insert(id.clone());
    }
    for entry in wt_sessions {
        if entry.owner < worktrees.len() {
            let record = &worktrees[entry.owner];
            if live(record) && top_holds(git_tops, &record.source_root) {
                candidates.insert(entry.session.clone());
            }
        }
    }
    let mut keys: Vec<IdKey> = Vec::new();
    for (i, session) in sessions.iter().enumerate() {
        if candidates.contains(&session.id) || within_any(git_tops, &session.project_path) {
            keys.push(IdKey { id: session.id.clone(), index: i });
        }
    }
    keys.sort_by(by_id);
    for key in &keys {
        let session = &sessions[key.index];
        if session.running {
            evs = add(evs, Code::Running, &session.id, true, "", false);
        }
        match session.busy {
            Some(Busy::Terminal) => evs = add(evs, Code::Terminal, &session.id, true, "", false),
            Some(Busy::Delegation) => evs = add(evs, Code::Delegation, &session.id, true, "", false),
            Some(Busy::Apply) => evs = add(evs, Code::Apply, &session.id, true, "", false),
            Some(Busy::Restore) => evs = add(evs, Code::Restore, &session.id, true, "", false),
            None => {}
        }
        if session.foreign {
            evs = add(evs, Code::ForeignOwner, &session.id, true, "", false);
        }
    }
    let mut alive_worktree = false;
    for (k, record) in worktrees.iter().enumerate() {
        if !record.inside || !live(record) {
            continue;
        }
        if record.kind == WtKind::Worktree {
            alive_worktree = true;
        }
        if record.stage == Stage::Creating || record.stage == Stage::Preparing || record.stage == Stage::Merging || record.held {
            let mut any = false;
            for entry in wt_sessions {
                if entry.owner == k {
                    evs = add(evs, Code::WorktreeBusy, &entry.session, true, &record.dir, true);
                    any = true;
                }
            }
            if !any {
                evs = add(evs, Code::WorktreeBusy, "", false, &record.dir, true);
            }
        }
    }
    if scope.held_from {
        evs = add(evs, Code::WorktreeBusy, "", false, &scope.from, true);
    }
    if scope.held_to {
        evs = add(evs, Code::WorktreeBusy, "", false, &scope.to, true);
    }
    if scope.precheck_from {
        evs = add(evs, Code::SchedulePrecheck, "", false, &scope.from, true);
    }
    if scope.precheck_to {
        evs = add(evs, Code::SchedulePrecheck, "", false, &scope.to, true);
    }
    for (i, folder) in prs.iter().enumerate() {
        if i < pr.len() && pr[i].creating {
            evs = add(evs, Code::PrCreate, "", false, folder, true);
        }
    }
    if scope.coedit {
        evs = add(evs, Code::CoeditUnsaved, "", false, &scope.from, true);
    }
    for (i, folder) in prs.iter().enumerate() {
        if i < pr.len() && pr[i].github {
            evs = add(evs, Code::GithubRead, "", false, folder, true);
        }
    }
    if scope.source_read {
        evs = add(evs, Code::SourceRead, "", false, "", false);
    }
    if !scope.rename && scope.old_exists && alive_worktree {
        evs = add(evs, Code::OldAliveWorktrees, "", false, &scope.from, true);
    }
    let mut order: Vec<Code> = Vec::new();
    for ev in &evs {
        if !order_has(&order, ev.code) {
            order.push(ev.code);
        }
    }
    let mut out: Vec<Block> = Vec::new();
    for code in order {
        let mut path: Option<String> = None;
        for ev in &evs {
            if ev.code == code && ev.has_path && path.is_none() {
                path = Some(ev.path.clone());
            }
        }
        out.push(Block { code, sessions: sorted_ids(&evs, code), path });
    }
    out
}

pub struct GitOut { pub ok: bool, pub out: String }
pub struct Found { pub root: usize, pub path: String }
pub struct Unman { pub found: Vec<Found>, pub unknown: Vec<usize> }

fn by_path(a: &Found, b: &Found) -> std::cmp::Ordering {
    a.path.as_bytes().cmp(b.path.as_bytes())
}

fn has_path(found: &[Found], path: &str) -> bool {
    found.iter().any(|item| item.path == path)
}

/// A found path not equal to its root, not a known dir and not found earlier.
fn is_fresh(path: &str, root: &str, known: &[String], found: &[Found]) -> bool {
    path != root && !has_text(known, path) && !has_path(found, path)
}

/// "worktree " at byte `at` of `text` (the porcelain line prefix).
fn at_worktree(text: &str, at: usize) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 9 && at <= bytes.len() - 9 && &bytes[at..at + 9] == b"worktree "
}

/// One root's porcelain text: `worktree ` lines (the first skipped) not equal to the root, known or found earlier.
fn scan_root(text: &str, root: &str, r: usize, known: &[String], found0: Vec<Found>) -> Vec<Found> {
    let mut found = found0;
    let n = byte_len(text);
    let mut first = true;
    let mut start = 0;
    while start <= n {
        let mut end = start;
        while end < n && byte(text, end) != b'\n' {
            end += 1;
        }
        let mut line_end = end;
        if end < n && line_end > start && byte(text, line_end - 1) == b'\r' {
            line_end -= 1;
        }
        if line_end - start >= 9 && at_worktree(text, start) {
            if let Some(path) = text.get(start + 9..line_end) {
                if first {
                    first = false;
                } else if is_fresh(path, root, known, &found) {
                    found.push(Found { root: r, path: copy_text(path) });
                }
            }
        }
        start = end + 1;
    }
    found
}

/// unmanagedWorktrees after the host ran `git worktree list --porcelain` per root: `worktree ` lines, the first skipped,
/// then those equal to the root, known dirs or an earlier find skipped; found sorted by path (byte order; the Lair
/// `localeCompare` is ICU, README KD-2), unknown roots (a failed run) sorted by text.
pub fn unmanaged(roots: &[String], outs: &[GitOut], known: &[String]) -> Unman {
    let mut found: Vec<Found> = Vec::new();
    let mut unknown: Vec<IdKey> = Vec::new();
    for (r, root) in roots.iter().enumerate() {
        if r >= outs.len() || !outs[r].ok {
            unknown.push(IdKey { id: root.clone(), index: r });
        } else {
            found = scan_root(&outs[r].out, root, r, known, found);
        }
    }
    found.sort_by(by_path);
    unknown.sort_by(by_id);
    Unman { found, unknown: unknown.iter().map(|key| key.index).collect() }
}

fn is_blank(b: u8) -> bool {
    b == b' ' || b == b'\t' || b == b'\n' || b == 11 || b == 12 || b == b'\r'
}

/// gitTopLevel after the run: the trimmed output (ASCII whitespace; README KD-3), empty or a failed run is None.
pub fn top_level(ok: bool, out: &str) -> Option<String> {
    if !ok {
        return None;
    }
    let bytes = out.as_bytes();
    let mut lo = 0;
    let mut hi = bytes.len();
    while lo < hi && is_blank(bytes[lo]) {
        lo += 1;
    }
    while hi > lo && is_blank(bytes[hi - 1]) {
        hi -= 1;
    }
    if lo == hi {
        return None;
    }
    out.get(lo..hi).map(|top| top.to_string())
}

// ------------------------------------------------------------------ planIdOf JSON text
fn push_json(out: String, text: &str, bad: &mut bool) -> String {
    if text.len() > 1_048_576 || out.len() > 1_000_000_000 {
        *bad = true;
        return out;
    }
    json_string(out, text, 0, text.len())
}

/// The sorted keys of a text list (JS `sort()`: byte order here, README KD-2); emitted straight from the keys.
fn text_keys(texts: &[String]) -> Vec<IdKey> {
    let mut keys: Vec<IdKey> = Vec::new();
    for (i, text) in texts.iter().enumerate() {
        keys.push(IdKey { id: text.clone(), index: i });
    }
    keys.sort_by(by_id);
    keys
}

#[derive(Clone, Copy)]
pub struct Counts {
    pub sessions: usize, pub session_folders: usize, pub worktrees: usize, pub schedules: usize, pub sources: usize,
    pub browser_keys: usize, pub checkpoints: usize, pub delegations: usize, pub github_prs: usize, pub rule_targets: usize,
    pub extra_folders: usize,
}
pub struct PlanFound { pub root: String, pub path: String }

fn push_array(mut out: String, keys: &[IdKey], bad: &mut bool) -> String {
    out.push('[');
    for (i, key) in keys.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out = push_json(out, &key.id, bad);
    }
    out.push(']');
    out
}

fn push_count(mut out: String, key: &str, value: usize, last: bool) -> String {
    out.push('"');
    out.push_str(key);
    out.push_str("\":");
    out.push_str(&value.to_string());
    if !last {
        out.push(',');
    }
    out
}

/// planIdOf's JSON.stringify text (the host hashes it): [from, to, sorted ids, counts, sorted `root|path`, sorted unknown
/// roots, rename names when present]. A text over 1 MiB or a result over 1e9 bytes returns "" (README KD-4: unported).
fn join_pair(root: &str, path: &str) -> String {
    let mut text = String::with_capacity(root.len() + path.len() + 1);
    text.push_str(root);
    text.push('|');
    text.push_str(path);
    text
}

pub fn plan_text(
    from: &str, to: &str, session_ids: &[String], counts: Counts, found: &[PlanFound], unknown: &[String],
    has_rename: bool, from_name: &str, to_name: &str,
) -> String {
    let mut bad = false;
    let mut out = String::new();
    out.push('[');
    out = push_json(out, from, &mut bad);
    out.push(',');
    out = push_json(out, to, &mut bad);
    out.push(',');
    out = push_array(out, &text_keys(session_ids), &mut bad);
    out.push_str(",{");
    out = push_count(out, "sessions", counts.sessions, false);
    out = push_count(out, "sessionFolders", counts.session_folders, false);
    out = push_count(out, "worktrees", counts.worktrees, false);
    out = push_count(out, "schedules", counts.schedules, false);
    out = push_count(out, "sources", counts.sources, false);
    out = push_count(out, "browserKeys", counts.browser_keys, false);
    out = push_count(out, "checkpoints", counts.checkpoints, false);
    out = push_count(out, "delegations", counts.delegations, false);
    out = push_count(out, "githubPrs", counts.github_prs, false);
    out = push_count(out, "ruleTargets", counts.rule_targets, false);
    out = push_count(out, "extraFolders", counts.extra_folders, true);
    out.push_str("},");
    let mut joined: Vec<IdKey> = Vec::new();
    for (i, item) in found.iter().enumerate() {
        joined.push(IdKey { id: join_pair(&item.root, &item.path), index: i });
    }
    joined.sort_by(by_id);
    out = push_array(out, &joined, &mut bad);
    out.push(',');
    out = push_array(out, &text_keys(unknown), &mut bad);
    if has_rename {
        out.push(',');
        out = push_json(out, from_name, &mut bad);
        out.push(',');
        out = push_json(out, to_name, &mut bad);
    }
    out.push(']');
    if bad {
        return String::new();
    }
    out
}

// ------------------------------------------------------------------ job.ts
/// One parsed JSON field (the host builds it from `JSON.parse`): `Num(n)` is a finite integral number, `NumOther` a finite
/// non-integral one; a non-finite number is `Other`.
pub enum JVal { Absent, Null, Text(String), Num(i64), NumOther, BoolT, BoolF, Obj, Arr, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JobStage { Started, Renamed, Archive, Linking, Links, Db }
pub struct ArchIn { pub obj: bool, pub from: JVal, pub to: JVal, pub done: JVal }
pub struct JobIn {
    pub obj: bool, pub version: JVal, pub project_id: JVal, pub from: JVal, pub to: JVal, pub plan_id: JVal, pub stage: JVal,
    pub at: JVal, pub archives_arr: bool, pub rename: JVal,
}

/// `text(value)`: a non-empty string.
fn text_ok(value: &JVal) -> bool {
    match value {
        JVal::Text(s) => !s.is_empty(),
        _ => false,
    }
}

fn stage_of(value: &JVal) -> Option<JobStage> {
    match value {
        JVal::Text(s) => match s.as_str() {
            "started" => Some(JobStage::Started),
            "renamed" => Some(JobStage::Renamed),
            "archive" => Some(JobStage::Archive),
            "linking" => Some(JobStage::Linking),
            "links" => Some(JobStage::Links),
            "db" => Some(JobStage::Db),
            _ => None,
        },
        _ => None,
    }
}

fn finite(value: &JVal) -> bool {
    matches!(value, JVal::Num(_) | JVal::NumOther)
}

fn is_version_one(value: &JVal) -> bool {
    matches!(value, JVal::Num(1))
}

fn is_bool(value: &JVal) -> bool {
    matches!(value, JVal::BoolT | JVal::BoolF)
}

fn arch_ok(item: &ArchIn) -> bool {
    item.obj && text_ok(&item.from) && text_ok(&item.to) && is_bool(&item.done)
}

/// readShape's verdict: the job's stage when the record has the shape, None when it is broken. `rename` is only copied.
pub fn read_shape(job: &JobIn, archives: &[ArchIn]) -> Option<JobStage> {
    if !job.obj || !is_version_one(&job.version) {
        return None;
    }
    if !text_ok(&job.project_id) || !text_ok(&job.from) || !text_ok(&job.to) || !text_ok(&job.plan_id) {
        return None;
    }
    let stage = stage_of(&job.stage)?;
    if !finite(&job.at) || !job.archives_arr {
        return None;
    }
    for item in archives {
        if !arch_ok(item) {
            return None;
        }
    }
    Some(stage)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Recover { Finished, Rollback, RollbackRename, Locate, Keep }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArchStep { Skip, Occupied, Rename }

/// recoveryAction: the DB project path equal to the job's new path means the transaction finished.
pub fn recovery_action(db_path: Option<&str>, to: &str) -> Recover {
    match db_path {
        Some(path) if path == to => Recover::Finished,
        _ => Recover::Rollback,
    }
}

/// renameRecoveryAction (the table of debate 2).
pub fn rename_recovery(stage: JobStage, db_path: Option<&str>, to: &str, from_exists: bool, to_exists: bool) -> Recover {
    if let Some(path) = db_path {
        if path == to {
            return Recover::Finished;
        }
    }
    if stage == JobStage::Linking || stage == JobStage::Links || stage == JobStage::Db {
        return Recover::Locate;
    }
    if to_exists && !from_exists {
        return Recover::RollbackRename;
    }
    if from_exists && !to_exists {
        return Recover::Rollback;
    }
    Recover::Keep
}

/// One archive move of rollbackArchives (the host walks the moves in reverse): new place missing skips, old place taken
/// is a failure, else the move is renamed back.
pub fn archive_step(to_exists: bool, from_exists: bool) -> ArchStep {
    if !to_exists {
        return ArchStep::Skip;
    }
    if from_exists {
        return ArchStep::Occupied;
    }
    ArchStep::Rename
}

// ------------------------------------------------------------------ copied from bench/l3/riskgate (JSON.stringify of one text)
fn byte_len(s: &str) -> usize {
    s.len()
}

fn byte(s: &str, i: usize) -> u8 {
    s.as_bytes()[i]
}

fn hex_digit(v: u8) -> u8 {
    if v < 10 {
        48 + v
    } else {
        87 + v
    }
}

fn json_string(out: String, s: &str, lo: usize, hi: usize) -> String {
    let mut o = out;
    o.push('"');
    let mut run: usize = lo;
    let mut i: usize = lo;
    while i < hi {
        let c = byte(s, i);
        if c >= 32 && c != 34 && c != 92 {
            i += 1;
        } else {
            if s.is_char_boundary(run) && s.is_char_boundary(i) {
                o.push_str(&s[run..i]);
            }
            match c {
                34 => o.push_str("\\\""),
                92 => o.push_str("\\\\"),
                8 => o.push_str("\\b"),
                12 => o.push_str("\\f"),
                10 => o.push_str("\\n"),
                13 => o.push_str("\\r"),
                9 => o.push_str("\\t"),
                _ => {
                    o.push_str("\\u00");
                    o.push(hex_digit(c / 16) as char);
                    o.push(hex_digit(c % 16) as char);
                }
            }
            i += 1;
            run = i;
        }
    }
    if s.is_char_boundary(run) && s.is_char_boundary(hi) {
        o.push_str(&s[run..hi]);
    }
    o.push('"');
    o
}
