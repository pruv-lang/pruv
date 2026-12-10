// LMAP-NT, re-pinned and re-shaped by LMAP-AAQ (hand Rust written first): the pure parts of
// src/backend/participant-view.ts at Lair dc75b4738 (the Pruv twin is root.pruv). The host builds the projected Turn /
// Session objects and passes the roots ([project.path, project.realPath]) and the paths of one turn. Strings are UTF-8
// &str read as bytes; byte positions are usize (LMAPHE-S1). POSIX only (KD-1 in the README).
use super::form;

// Paths longer than this are outside every root (withinPath cap; resolve_abs is bounded by it in Pruv).
const MAX_KEY: usize = 4000000;

// ------------------------------------------------------------------ copied unchanged from bench/l3/paths (LMAP-ZR)
// is_sep .. resolve_abs of paths/hand/paths.rs (normalize / join are not reached here): node:path posix resolve of an
// absolute path.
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

// ------------------------------------------------------------------ participantRelative
/// The offset into the resolved key `path_key` where the path relative to the first root that strictly holds it starts.
fn rel_start(path_key: &str, roots: &[String]) -> Option<usize> {
    let mut k: usize = 0;
    while k < roots.len() {
        let root = roots[k].as_str();
        if !root.is_empty() && root.as_bytes()[0] == b'/' && root.len() <= MAX_KEY {
            let key = resolve_abs(root);
            if form::within_key(&key, path_key, false, form::PathPlatform::Other) {
                // within_key without allowSame: the keys differ and path_key is longer than key.
                let n = key.len();
                if n > 0 && key.as_bytes()[n - 1] == b'/' {
                    if n < path_key.len() {
                        return Some(n);
                    }
                } else if n + 1 < path_key.len() {
                    return Some(n + 1);
                }
            }
        }
        k += 1;
    }
    None
}

/// participantRelative(roots, path): the root-relative path ('/'), None when the path is not absolute or outside every
/// root.
pub fn rel_path(path: &str, roots: &[String]) -> Option<String> {
    if path.is_empty() || path.as_bytes()[0] != b'/' {
        return None;
    }
    let key = resolve_abs(path);
    match rel_start(&key, roots) {
        Some(at) => {
            if key.is_char_boundary(at) {
                return Some(String::from(&key[at..]));
            }
            None
        }
        None => None,
    }
}

// ------------------------------------------------------------------ participantTurn
/// One flag per path of a turn's resultFiles / changes list: true kept, false dropped.
pub fn keep_flags(paths: &[String], roots: &[String]) -> Vec<bool> {
    let mut out: Vec<bool> = Vec::with_capacity(paths.len());
    let mut i: usize = 0;
    while i < paths.len() {
        let p = paths[i].as_str();
        let mut keep = false;
        if !p.is_empty() && p.as_bytes()[0] == b'/' && p.len() <= MAX_KEY {
            let key = resolve_abs(p);
            keep = rel_start(&key, roots).is_some();
        }
        out.push(keep);
        i += 1;
    }
    out
}

// ------------------------------------------------------------------ participantState
/// `chosen && project`.
pub fn has_view(has_chosen: bool, has_project: bool) -> bool {
    has_chosen && has_project
}

/// cut = max(0, turns.length - turnLimit).
pub fn turn_cut(turn_count: usize, limit: i64) -> usize {
    let cut = turn_count as i64 - limit;
    if cut > 0 {
        return cut as usize;
    }
    0
}
