// LMAP-TT / LMAP-ZQ hand Rust: the decision half of Lair dc75b4738 src/backend/project-relocate/scope.ts, front part
// (validateRelocateTarget verdict order, countWithin, worktreeInside, relocateScope, the pick part of
// checkRelocateInside). The host keeps every filesystem call (projectFolder / resolve / canonicalPath / statSync), the
// WireError texts, the `deps` closures and validateProjectFolders, and passes materialised lists (README.md "Entries").
// The block from the separator rule to within_path is bench/l3/relocrows' Rust-shape map_path, copied as is. Bytes are
// walked as u8 with usize positions, never widened to i64 (LMAPHE-S1).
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

// ------------------------------------------------------------------ scope.ts (front part)
/// map_path / within_path text bound (bench/l3/relocrows README G1); a longer path counts as outside / unchanged.
const MAX_TEXT: usize = 1_000_000;

fn within(from: &str, key: &str) -> bool {
    key.len() <= MAX_TEXT && within_path(from, key)
}

/// The reason a new folder path is refused, in Lair's check order (validateRelocateTarget).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TargetBad { Linked, Same, OtherProject, Nested }

pub struct Proj { pub id: String, pub path: String }

/// validateRelocateTarget after the host's `projectFolder` / `resolve` / `canonicalPath`: samePath is byte equality
/// (posix; the host passes NFC texts on darwin), so the verdict order is Linked, Same, OtherProject, Nested.
pub fn target_verdict(project_id: &str, from: &str, given: &str, real: &str, canonical: &str, projects: &[Proj]) -> Option<TargetBad> {
    if real != given {
        return Some(TargetBad::Linked);
    }
    if from == canonical {
        return Some(TargetBad::Same);
    }
    for project in projects {
        if project.id != project_id && project.path == canonical {
            return Some(TargetBad::OtherProject);
        }
    }
    if within(from, canonical) || within(canonical, from) {
        return Some(TargetBad::Nested);
    }
    None
}

/// countWithin over one list ('' = absent).
pub fn count_within(from: &str, paths: &[String]) -> usize {
    let mut count = 0;
    for path in paths {
        if !path.is_empty() && within(from, path) {
            count += 1;
        }
    }
    count
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WtKind { Worktree, Copy }

pub struct Sess { pub id: String, pub project_id: String, pub project_path: String, pub worktree: Option<usize> }
pub struct WriteRoot { pub owner: usize, pub root: String }
pub struct Wt {
    pub id: String, pub source_root: String, pub dir: String, pub prep_root: Option<String>, pub managed_dir: Option<String>,
    pub removed: bool, pub kind: WtKind,
}
pub struct ScopeOut { pub session_ids: Vec<usize>, pub rewritten: usize, pub delegations: usize, pub inside: Vec<usize>, pub git_roots: Vec<usize> }

fn opt_within(from: &str, root: &Option<String>) -> bool {
    match root {
        Some(r) => within(from, r),
        None => false,
    }
}

/// A worktree record with sourceRoot / prepRoot / dir / managedDir inside `from`.
fn worktree_inside(from: &str, record: &Wt) -> bool {
    within(from, &record.source_root) || within(from, &record.dir)
        || opt_within(from, &record.prep_root) || opt_within(from, &record.managed_dir)
}

/// A session id with its row index: the comparator of a sort cannot capture the session list (GAPFIX5-C1), so the
/// ids travel with the index (hand and Pruv alike).
struct IdKey { id: String, index: usize }

fn by_id(a: &IdKey, b: &IdKey) -> std::cmp::Ordering {
    a.id.as_bytes().cmp(b.id.as_bytes())
}

fn copy_text(s: &str) -> String {
    s.to_string()
}

/// relocateScope without the eleven other counts: affected sessions (indices sorted by id), rewritten, write
/// delegations inside `from`, the worktrees inside `from` and the Git roots (first-seen sourceRoot of live
/// kind-worktree records inside `from`).
pub fn relocate_scope(project_id: &str, from: &str, to: &str, sessions: &[Sess], roots: &[WriteRoot], worktrees: &[Wt]) -> ScopeOut {
    let mut inside = Vec::new();
    for (k, record) in worktrees.iter().enumerate() {
        if worktree_inside(from, record) {
            inside.push(k);
        }
    }
    let mut keys: Vec<IdKey> = Vec::new();
    let mut rewritten = 0;
    for (i, session) in sessions.iter().enumerate() {
        let source_inside = match session.worktree {
            Some(w) => within(from, &worktrees[w].source_root),
            None => false,
        };
        let moved = within(from, &session.project_path);
        let affected = session.project_id == project_id || moved || within(to, &session.project_path) || source_inside;
        if affected {
            keys.push(IdKey { id: copy_text(&session.id), index: i });
            if moved {
                rewritten += 1;
            }
        }
    }
    keys.sort_by(by_id);
    let mut session_ids = Vec::with_capacity(keys.len());
    for key in &keys {
        session_ids.push(key.index);
    }
    let mut delegations = 0;
    for item in roots {
        if within(from, &item.root) {
            delegations += 1;
        }
    }
    let mut git_roots: Vec<usize> = Vec::new();
    for &k in &inside {
        let record = &worktrees[k];
        if !record.removed && record.kind == WtKind::Worktree && within(from, &record.source_root) {
            let mut seen = false;
            for &g in &git_roots {
                if worktrees[g].source_root == record.source_root {
                    seen = true;
                }
            }
            if !seen {
                git_roots.push(k);
            }
        }
    }
    ScopeOut { session_ids, rewritten, delegations, inside, git_roots }
}

/// checkRelocateInside, pick part: the texts inside `from` mapped to the new path, first-seen unique ('' = absent).
/// The host runs `canonicalPath` on each and throws on the first mismatch.
pub fn inside_paths(from: &str, to: &str, paths: &[String]) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for path in paths {
        if path.is_empty() || !within(from, path) {
            continue;
        }
        let mapped = map_path(from, to, path);
        if seen.contains(&mapped) {
            continue;
        }
        seen.insert(copy_text(&mapped));
        out.push(mapped);
    }
    out
}

/// The stored extra folders mapped with the same map, for the host's validateProjectFolders.
pub fn mapped_folders(from: &str, to: &str, stored: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(stored.len());
    for path in stored {
        out.push(if path.len() <= MAX_TEXT { map_path(from, to, path) } else { copy_text(path) });
    }
    out
}
