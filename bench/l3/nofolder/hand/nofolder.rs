// LMAP-BU hand Rust: Lair e148099a src/backend/no-folder.ts, the pure pieces (FOLDER_NAME, the shape verdict of
// noFolderName, chatKey, rootCandidate, the name part of isNoFolderPath, the pure branch of noFolderCanonical, the
// per-value compares of rebaseNoFolder, the removeNoFolder key match, withoutFolderPlace) and the two names of
// src/shared/no-folder-names.ts, written first. Text is UTF-8 and is scanned as bytes; the separators and both names are
// ASCII. Constants are fns (LMAPAL-G2); the hot paths compare the name bytes directly (LMAPBJ-A1). rootCandidate's
// record is one entry per field (LMAPAH-G1) over a private index record. The fns are in the same order as root.pruv.
#![allow(dead_code)]

// NO_FOLDER_CHATS_DIR (no-folder-names.ts l5)
pub fn no_folder_chats_dir() -> &'static str {
    return "no-folder-chats";
}

// NO_FOLDER_LEGACY_DIR (no-folder-names.ts l8)
pub fn no_folder_legacy_dir() -> &'static str {
    return "no-folder-cwd";
}

// FOLDER_NAME (l14) over b[lo, hi): /^[A-Za-z0-9_-]{1,128}$/
fn folder_span(b: &[u8], lo: usize, hi: usize) -> bool {
    if hi - lo < 1 || hi - lo > 128 {
        return false;
    }
    let mut i = lo;
    while i < hi {
        let c = b[i];
        if !((c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95 || c == 45) {
            return false;
        }
        i += 1;
    }
    true
}

// FOLDER_NAME.test(text) (l14)
pub fn folder_name(text: &str) -> bool {
    folder_span(text.as_bytes(), 0, text.len())
}

// b[lo..hi].toLowerCase() === w for a lower-case ASCII w: an ASCII fold of each byte (README KD-2: no non-ASCII char
// lowers to a text that can equal an ASCII name without a `k`)
fn fold_eq(b: &[u8], lo: usize, hi: usize, w: &[u8]) -> bool {
    if hi - lo != w.len() {
        return false;
    }
    let mut k = 0;
    while k < w.len() {
        let c = b[lo + k];
        let lower = if c >= 65 && c <= 90 { c + 32 } else { c };
        if lower != w[k] {
            return false;
        }
        k += 1;
    }
    true
}

// noFolderName (l32): the session id is the folder name as is (else the host takes sha256 hex [0, 32))
pub fn name_as_is(session_id: &str) -> bool {
    let b = session_id.as_bytes();
    folder_name(session_id) && !fold_eq(b, 0, b.len(), b"no-folder-chats") && !fold_eq(b, 0, b.len(), b"no-folder-cwd")
}

// chatKey (l38): `${root}\0${name}`
pub fn chat_key(root: &str, name: &str) -> String {
    let mut out = String::with_capacity(root.len() + 1 + name.len());
    out.push_str(root);
    out.push('\0');
    out.push_str(name);
    out
}

// [\\/]
fn is_sep(c: u8) -> bool {
    c == 47 || c == 92
}

// rootCandidate's result as spans of `path`: kind 0 undefined / 1 chats / 2 legacy, dir = path[0, dir_end), name =
// path[name_lo, name_hi) (empty when there is no name)
struct Candidate {
    kind: i64,
    dir_end: usize,
    name_lo: usize,
    name_hi: usize,
}

// rootCandidate (l88)
fn root_candidate(path: &str) -> Candidate {
    let b = path.as_bytes();
    // trimmed = path.replace(/[\\/]+$/, '')
    let mut end = b.len();
    while end > 0 && is_sep(b[end - 1]) {
        end -= 1;
    }
    // last = parts.at(-1): the text after the last separator of trimmed
    let mut last_lo = end;
    while last_lo > 0 && !is_sep(b[last_lo - 1]) {
        last_lo -= 1;
    }
    if fold_eq(b, last_lo, end, b"no-folder-chats") {
        return Candidate { kind: 1, dir_end: end, name_lo: 0, name_hi: 0 };
    }
    if fold_eq(b, last_lo, end, b"no-folder-cwd") {
        return Candidate { kind: 2, dir_end: end, name_lo: 0, name_hi: 0 };
    }
    // parts.length < 2: trimmed holds no separator
    if last_lo == 0 {
        return Candidate { kind: 0, dir_end: 0, name_lo: 0, name_hi: 0 };
    }
    // the separator run before last, then parts.at(-2)
    let mut run = last_lo;
    while run > 0 && is_sep(b[run - 1]) {
        run -= 1;
    }
    let mut prev_lo = run;
    while prev_lo > 0 && !is_sep(b[prev_lo - 1]) {
        prev_lo -= 1;
    }
    if !fold_eq(b, prev_lo, run, b"no-folder-chats") || !folder_span(b, last_lo, end) {
        return Candidate { kind: 0, dir_end: 0, name_lo: 0, name_hi: 0 };
    }
    Candidate { kind: 1, dir_end: run, name_lo: last_lo, name_hi: end }
}

// rootCandidate(path)?.kind: 0 undefined, 1 chats, 2 legacy
pub fn root_kind(path: &str) -> i64 {
    root_candidate(path).kind
}

// rootCandidate(path)?.dir ('' when undefined)
pub fn root_dir(path: &str) -> String {
    let c = root_candidate(path);
    path[..c.dir_end].to_string()
}

// rootCandidate(path)?.name !== undefined
pub fn root_has_name(path: &str) -> bool {
    let c = root_candidate(path);
    c.name_hi > c.name_lo
}

// rootCandidate(path)?.name ('' when undefined)
pub fn root_name(path: &str) -> String {
    let c = root_candidate(path);
    path[c.name_lo..c.name_hi].to_string()
}

// isNoFolderPath (l107): the name `own` joins to the data folder for a candidate of this kind (join / inside /
// resolved stay on the host)
pub fn own_name(kind: i64) -> &'static str {
    if kind == 2 {
        return "no-folder-cwd";
    }
    return "no-folder-chats";
}

// noFolderCanonical (l113), the pure branch given the cached chat path flag: 0 the root, 1 the cached path,
// 2 join(root, name) (host), 3 resolved(join(dataDirectory, legacy)) (host)
pub fn canonical_choice(path: &str, cached_has: bool) -> i64 {
    let c = root_candidate(path);
    if c.kind == 2 {
        return 3;
    }
    if c.name_hi == c.name_lo {
        return 0;
    }
    if cached_has {
        return 1;
    }
    2
}

// rebaseNoFolder (l125): 0 not a folderless chat (nothing changes), 1 projectPath is current already (only delegation
// folders equal to a non-empty legacy change), 2 rebase (projectPath becomes current, values equal to the old path move)
pub fn rebase_mode(no_folder: bool, project_path: &str, current: &str) -> i64 {
    if !no_folder {
        return 0;
    }
    if project_path == current {
        return 1;
    }
    2
}

// rebaseNoFolder (l129, l135, l136, l139), one value: relocation from / to (legacy_has false) and delegation folders.
// `old` is the projectPath before the call (in mode 1 it equals current). In mode 1 the TS asks `if (legacy)`, so an
// empty legacy matches nothing there; in mode 2 `=== legacy` with legacy '' matches an empty folder.
pub fn rebase_value(value: &str, old: &str, current: &str, legacy_has: bool, legacy: &str) -> String {
    if value == old {
        return current.to_string();
    }
    if legacy_has && value == legacy && (old != current || legacy.len() > 0) {
        return current.to_string();
    }
    value.to_string()
}

// removeNoFolder (l178): key.endsWith(`\0${name}`)
pub fn key_has_name(key: &str, name: &str) -> bool {
    let k = key.as_bytes();
    let n = name.as_bytes();
    if k.len() < n.len() + 1 {
        return false;
    }
    let at = k.len() - n.len();
    k[at - 1] == 0 && k[at..] == *n
}

// withoutFolderPlace (l183): the request keeps `isolation` / `place` unless the chat is folderless
pub fn keeps_folder_place(no_folder: bool) -> bool {
    !no_folder
}
