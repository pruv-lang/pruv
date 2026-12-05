// LMAP-FA hand Rust: the decision half of src/backend/project-folders.ts at Lair 67a8cfa4 (the Pruv twin is root.pruv).
// The host does realpathSync, validateOutsideProject (outside-project and secret checks), basename on win32 forms and
// the WireError texts; it passes per folder a real path and a kind code, and reads result codes and indices.
// Strings are UTF-8 &str read as bytes. `fold` is the TS `folded` platform rule (darwin / win32 true, else false).
use super::form;

// Result codes (the first element of every Vec<i64> result). WORDING_FIRST.. is FOLDER_WORDING in order: tooWide,
// systemFolder, dataFolder, denied, other, pseudo. RETHROW: the host's own error passes through unchanged.
pub const OK: i64 = 0;
pub const TOO_MANY: i64 = 1;
pub const SAME_AS_BASE: i64 = 2;
pub const OVERLAP: i64 = 3;
pub const NOT_FOUND: i64 = 4;
pub const WORDING_FIRST: i64 = 5;
pub const RETHROW: i64 = 11;
pub const MOVED: i64 = 12;
// Folder kinds from the host (what validateOutsideProject threw): 0 none, 1 missing (`problem === 'missing'`, key not
// in FOLDER_WORDING), 2..7 a FOLDER_WORDING key in table order, anything else another error.
pub const KIND_OK: i64 = 0;
pub const KIND_MISSING: i64 = 1;
// Paths longer than this are outside every scope (withinPath cap of the copied within_path).
const MAX_KEY: usize = 4000000;
// The longest missing-folder text missing_text builds; names past it are left out (1 GiB).
const MAX_TEXT: usize = 1073741824;

// ------------------------------------------------------------------ copied from bench/l3/outfolder/hand/outfolder.rs
// (unchanged; there copied from bench/l3/paths/hand/paths.rs lines 10-21 and 54-138): posix resolve of an absolute
// path, `within_path`, and the basename byte ranges `base_end` / `base_start`.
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

/// posix basename as a byte range: trailing '/' dropped, then the part after the last '/'. Returns the end; the
/// start is `base_start`.
fn base_end(p: &[u8]) -> usize {
    let mut e = p.len();
    while e > 1 && p[e - 1] == b'/' {
        e -= 1;
    }
    e
}

fn base_start(p: &[u8], e: usize) -> usize {
    let mut s = e;
    while s > 0 && p[s - 1] != b'/' {
        s -= 1;
    }
    s
}

/// withinPath(root, path, true) with posix keys: resolve both (copied resolve_abs) and form::within_key. Only absolute
/// paths: a relative one would resolve against the cwd, the port says outside (KD-2).
pub fn within_path(root: &str, path: &str) -> bool {
    if root.is_empty() || root.as_bytes()[0] != b'/' || path.is_empty() || path.as_bytes()[0] != b'/' {
        return false;
    }
    if root.len() > MAX_KEY || path.len() > MAX_KEY {
        return false;
    }
    let a = resolve_abs(root);
    let b = resolve_abs(path);
    form::within_key(&a, &b, true, form::PathPlatform::Other)
}

// ------------------------------------------------------------------ constants (fixed tables as fns)
/// PROJECT_FOLDER_LIMIT (shared/project.ts:8).
pub fn folder_limit() -> i64 {
    8
}

/// FOLDER_ENGINES (115) by code: 1 claude, 2 codex, 3 agy, 4 qwen, 5 opencode, 6 grok, 7 kiro; the host maps any other
/// engine string to 0.
pub fn folder_engine(code: i64) -> bool {
    code >= 1 && code <= 7
}

/// FOLDER_WORDING (25) + asFolderError (35) + isMissing (20) as codes: a kind -> the result code it throws in
/// validateProjectFolders (missing -> NOT_FOUND; a wording key -> its projectFolders key; other -> RETHROW).
pub fn folder_error_code(kind: i64) -> i64 {
    if kind == KIND_OK {
        return OK;
    }
    if kind == KIND_MISSING {
        return NOT_FOUND;
    }
    if kind >= 2 && kind <= 7 {
        return WORDING_FIRST + kind - 2;
    }
    RETHROW
}

/// canonicalFolder's consent rule (47): 2 'inherited', 1 'human' (broad), 0 none.
pub fn consent_option(inherited: bool, broad: bool) -> i64 {
    if inherited {
        return 2;
    }
    if broad {
        return 1;
    }
    0
}

// ------------------------------------------------------------------ folded / inside (16, 17)
/// `folded(path)`: ASCII A-Z lowered when `fold` (TS toLowerCase is Unicode: KD-1), else a copy.
/// A key longer than MAX_KEY is outside every scope anyway; it is kept as an unfolded copy (KD-5).
pub fn fold_key(p: &str, fold: bool) -> String {
    if p.len() > MAX_KEY {
        return String::from(p);
    }
    let mut out = String::with_capacity(p.len());
    for c in p.chars() {
        let v = c as u32;
        if fold && v >= 65 && v <= 90 {
            out.push(char::from_u32(v + 32).unwrap());
        } else {
            out.push(c);
        }
    }
    out
}

/// `inside(a) || inside(b)` over two folded keys: within either way, same allowed.
fn overlaps(a: &str, b: &str) -> bool {
    within_path(a, b) || within_path(b, a)
}

// ------------------------------------------------------------------ settle (52)
/// settle over `paths[pick[..]]`: dedup by folded key (first kept), the limit, overlap with the base, then pairwise
/// overlap. `[OK, kept indices into paths..]`, `[TOO_MANY]`, `[SAME_AS_BASE, i]` or `[OVERLAP, i, j]`.
fn settle(base_real: &str, paths: &Vec<String>, pick: &Vec<i64>, fold: bool) -> Vec<i64> {
    let mut keys: Vec<String> = Vec::with_capacity(pick.len());
    let mut kept: Vec<i64> = Vec::with_capacity(pick.len() + 1);
    kept.push(OK);
    let mut q = 0;
    while q < pick.len() {
        let k = pick[q];
        let key = fold_key(&paths[k as usize], fold);
        let mut m = 0;
        while m < keys.len() && keys[m] != key {
            m += 1;
        }
        if m == keys.len() {
            keys.push(key);
            kept.push(k);
        }
        q += 1;
    }
    if keys.len() as i64 > folder_limit() {
        return vec![TOO_MANY];
    }
    let base_key = fold_key(base_real, fold);
    let mut u = 0;
    while u < keys.len() {
        if overlaps(&base_key, &keys[u]) {
            return vec![SAME_AS_BASE, kept[u + 1]];
        }
        u += 1;
    }
    let mut a = 0;
    while a < keys.len() {
        let mut b = a + 1;
        while b < keys.len() {
            if overlaps(&keys[a], &keys[b]) {
                return vec![OVERLAP, kept[a + 1], kept[b + 1]];
            }
            b += 1;
        }
        a += 1;
    }
    kept
}

/// settle(base, canonicals) for validateProjectFolders: indices into `canonicals`.
pub fn settle_folders(base_real: &str, canonicals: &Vec<String>, fold: bool) -> Vec<i64> {
    let mut pick: Vec<i64> = Vec::with_capacity(canonicals.len());
    let mut k = 0;
    while k < canonicals.len() {
        pick.push(k as i64);
        k += 1;
    }
    settle(base_real, canonicals, &pick, fold)
}

// ------------------------------------------------------------------ validateProjectFolders (74)
/// `stored.includes(path)`.
pub fn is_stored(path: &str, stored: &Vec<String>) -> bool {
    let mut m = 0;
    while m < stored.len() {
        if stored[m] == path {
            return true;
        }
        m += 1;
    }
    false
}

/// The checks before settle: the count, then per folder (stored ones skip the host check, their kind is ignored) the
/// first thrown error. `[OK]`, `[TOO_MANY]` or `[code, index]`. The host then builds the canonical column (the stored
/// path or its real path) and calls `settle_folders`.
pub fn validate_folders(folders: &Vec<String>, stored: &Vec<String>, kinds: &Vec<i64>) -> Vec<i64> {
    if folders.len() as i64 > folder_limit() {
        return vec![TOO_MANY];
    }
    let mut k = 0;
    while k < folders.len() {
        if !is_stored(&folders[k], stored) {
            let code = folder_error_code(kinds[k]);
            if code != OK {
                return vec![code, k as i64];
            }
        }
        k += 1;
    }
    vec![OK]
}

// ------------------------------------------------------------------ checkRunFolders (91)
/// checkRunFolders over the stored paths, the host's real path and kind per folder: missing ones are collected, a
/// wording / other error or a moved folder (`real != stored`, no fold) stops in order, then settle over the rest.
/// `[OK, u, u kept indices.., missing indices..]` or an error `[code, i(, j)]` (indices into `stored`).
pub fn run_folder_check(base_real: &str, stored: &Vec<String>, real: &Vec<String>, kinds: &Vec<i64>, fold: bool) -> Vec<i64> {
    let mut pick: Vec<i64> = Vec::with_capacity(stored.len());
    let mut missing: Vec<i64> = Vec::with_capacity(stored.len());
    let mut k = 0;
    while k < stored.len() {
        let kind = kinds[k];
        if kind == KIND_MISSING {
            missing.push(k as i64);
        } else {
            let code = folder_error_code(kind);
            if code != OK {
                return vec![code, k as i64];
            }
            if real[k] != stored[k] {
                return vec![MOVED, k as i64];
            }
            pick.push(k as i64);
        }
        k += 1;
    }
    let settled = settle(base_real, stored, &pick, fold);
    if settled[0] != OK {
        return settled;
    }
    let mut out: Vec<i64> = Vec::with_capacity(settled.len() + 1 + missing.len());
    out.push(OK);
    out.push(settled.len() as i64 - 1);
    let mut q = 1;
    while q < settled.len() {
        out.push(settled[q]);
        q += 1;
    }
    q = 0;
    while q < missing.len() {
        out.push(missing[q]);
        q += 1;
    }
    out
}

// ------------------------------------------------------------------ pinRunFolders (122), projectFoldersMissingError (131)
/// The engine takes extra folders and the project has some (124).
pub fn pin_applies(engine: i64, n_folders: i64) -> bool {
    folder_engine(engine) && n_folders > 0
}

/// After checkRunFolders: 1 block (missing and not omitMissing), 2 the kept folders, 0 undefined.
pub fn pin_outcome(n_missing: i64, omit_missing: bool, n_kept: i64) -> i64 {
    if n_missing > 0 && !omit_missing {
        return 1;
    }
    if n_kept > 0 {
        return 2;
    }
    0
}

/// `basename(path) || path` for one path (posix basename); pin_names maps it over the paths.
pub fn pin_name(p: &str) -> String {
    let e = base_end(p.as_bytes());
    let s = base_start(p.as_bytes(), e);
    if e > s {
        return String::from(&p[s..e]);
    }
    String::from(p)
}

pub fn pin_names(paths: &Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(paths.len());
    let mut k = 0;
    while k < paths.len() {
        out.push(pin_name(&paths[k]));
        k += 1;
    }
    out
}

/// One `names.join(', ')` step: the separator before every name but the first.
/// A name that would take the text past MAX_TEXT is left out.
pub fn push_name(mut out: String, sep: bool, name: &str) -> String {
    if out.len() + name.len() + 2 <= MAX_TEXT {
        if sep {
            out.push_str(", ");
        }
        out.push_str(name);
    }
    out
}

/// `names.join(', ')`.
pub fn missing_text(names: &Vec<String>) -> String {
    let mut n = 0;
    let mut k = 0;
    while k < names.len() {
        if n + names[k].len() + 2 <= MAX_TEXT {
            n += names[k].len() + 2;
        }
        k += 1;
    }
    let mut out = String::with_capacity(n);
    k = 0;
    while k < names.len() {
        out = push_name(out, k > 0, &names[k]);
        k += 1;
    }
    out
}
