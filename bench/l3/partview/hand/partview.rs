// LMAP-NT hand Rust: the pure parts of src/backend/participant-view.ts at Lair ec8f9b03 (the Pruv twin is root.pruv).
// The host builds the projected Turn / Session objects, keeps the roots as joined text + i64 ends ([project.path,
// project.realPath]) and the paths of one turn as joined text + i64 ends. Strings are UTF-8 &str read as bytes; byte
// positions are usize (LMAPHE-S1), the i64 ends are converted once per use. POSIX only (KD-1 in the README).
use super::form;

// Paths longer than this are outside every root (withinPath cap; resolve_abs is bounded by it in Pruv).
const MAX_KEY: usize = 4000000;

// ------------------------------------------------------------------ copied from bench/l3/paths/hand/paths.rs (unchanged)
// lines 10-21 and 54-117 (is_sep .. resolve_abs; normalize / join are not reached here): node:path posix resolve of an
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

/// normalizeString: the kept segments of `p` as [lo, hi) spans. '.' and empty segments drop; '..' pops the last kept
/// segment unless there is none or it is '..' itself, and then stays only when `above_root`.
fn norm_spans(p: &[u8], above_root: bool, lo: &mut Vec<usize>, hi: &mut Vec<usize>) {
    let mut i = 0;
    while i <= p.len() {
        let e = seg_end(p, false, i);
        if is_dotdot(p, i, e) {
            let k = lo.len();
            if k > 0 && !is_dotdot(p, lo[k - 1], hi[k - 1]) {
                lo.truncate(k - 1);
                hi.truncate(k - 1);
            } else if above_root {
                lo.push(i);
                hi.push(e);
            }
        } else if e > i && !(e - i == 1 && p[i] == b'.') {
            lo.push(i);
            hi.push(e);
        }
        i = e + 1;
    }
}

fn push_spans(mut out: String, p: &str, lo: &[usize], hi: &[usize]) -> String {
    let mut k = 0;
    while k < lo.len() {
        if k > 0 {
            out.push('/');
        }
        out.push_str(&p[lo[k]..hi[k]]);
        k += 1;
    }
    out
}

/// posix.resolve of an absolute path: '/' and the normalized segments, no trailing '/'.
pub fn resolve_abs(p: &str) -> String {
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    norm_spans(p.as_bytes(), false, &mut lo, &mut hi);
    let out = String::from("/");
    push_spans(out, p, &lo, &hi)
}

// ------------------------------------------------------------------ participantRelative (7)
/// The offset into the resolved key `path_key` where the path relative to the first root that strictly holds it
/// starts, or -1. Root k is roots[end(k-1)..root_ends[k]]; a malformed end skips that root (the host never passes one).
fn rel_start(path_key: &str, roots: &str, root_ends: &[i64]) -> i64 {
    let mut start: usize = 0;
    for &end in root_ends {
        if end >= 0 && start <= end as usize && end as usize <= roots.len() && roots.is_char_boundary(start) && roots.is_char_boundary(end as usize) {
            let e = end as usize;
            let root = &roots[start..e];
            if !root.is_empty() && root.as_bytes()[0] == b'/' && root.len() <= MAX_KEY {
                let key = resolve_abs(root);
                if form::within_key(&key, path_key, false, form::PathPlatform::Other) {
                    // within_key without allowSame: the keys differ and path_key is longer than key.
                    if key.as_bytes()[key.len() - 1] == b'/' {
                        if key.len() < path_key.len() {
                            return key.len() as i64;
                        }
                    } else if key.len() + 1 < path_key.len() {
                        return key.len() as i64 + 1;
                    }
                }
            }
            start = e;
        }
    }
    -1
}

/// participantRelative(roots, path): the root-relative path ('/'), "" when the path is not absolute or outside every
/// root. An inside path always has a non-empty relative text, so "" cannot be an answer.
pub fn rel_path(path: &str, roots: &str, root_ends: &[i64]) -> String {
    if path.is_empty() || path.as_bytes()[0] != b'/' {
        return String::new();
    }
    let key = resolve_abs(path);
    let at = rel_start(&key, roots, root_ends);
    if at < 0 {
        return String::new();
    }
    if key.is_char_boundary(at as usize) {
        return String::from(&key[at as usize..]);
    }
    String::new()
}

// ------------------------------------------------------------------ participantTurn (17)
/// One flag per path of a turn's resultFiles / changes list: 1 kept, 0 dropped.
pub fn keep_flags(paths: &str, path_ends: &[i64], roots: &str, root_ends: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::with_capacity(path_ends.len());
    let mut start: usize = 0;
    for &end in path_ends {
        let mut keep = 0;
        if end >= 0 && start <= end as usize && end as usize <= paths.len() && paths.is_char_boundary(start) && paths.is_char_boundary(end as usize) {
            let e = end as usize;
            let p = &paths[start..e];
            if !p.is_empty() && p.as_bytes()[0] == b'/' && p.len() <= MAX_KEY {
                let key = resolve_abs(p);
                if rel_start(&key, roots, root_ends) >= 0 {
                    keep = 1;
                }
            }
            start = e;
        }
        out.push(keep);
    }
    out
}

// ------------------------------------------------------------------ participantState (31)
/// `chosen && project`.
pub fn has_view(has_chosen: bool, has_project: bool) -> bool {
    has_chosen && has_project
}

/// cut = max(0, turns.length - turnLimit).
pub fn turn_cut(turn_count: i64, limit: i64) -> i64 {
    if turn_count - limit > 0 {
        return turn_count - limit;
    }
    0
}
