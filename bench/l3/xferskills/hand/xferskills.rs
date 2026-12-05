// LMAP-FF hand Rust: the decision half of src/backend/transfer/skills.ts at Lair efbc399e, written first, as a Rust
// programmer writes the job. root.pruv ports this file with the same structure (README.md).
// The host keeps the file system (lstat, occupied, folderHash, mtime), the sha256 digest, homes and joins, the engine
// list, plainFileName, the registry calls and NFC / NFKD (LG-19: it passes normalized text). Records are per-field
// columns; problems and states are codes. Strings are UTF-8 &str read as bytes.
#![allow(dead_code)]

// skills_problem codes (0 = valid). TS throws one error for all, so only zero vs non-zero is observable.
pub const FOLDER_DUP: i64 = 1;
pub const PATH_BAD: i64 = 2;
pub const PATH_DUP: i64 = 3;
pub const BLOB_BAD: i64 = 4;
pub const DIR_DATA: i64 = 5;
pub const PARENT_NOT_DIR: i64 = 6;
pub const EXCLUDED_BAD: i64 = 7;
pub const NO_SKILL_MD: i64 = 8;
pub const HASH_BAD: i64 = 9;
pub const BLOBS_UNUSED: i64 = 10;
pub const FOLDER_NAME: i64 = 11;
pub const SHAPE: i64 = 12;
pub const COLUMNS: i64 = 13;
// Plan states.
pub const NEW: i64 = 0;
pub const IDENTICAL: i64 = 1;
pub const SAME_NAME: i64 = 2;
pub const NO_ENGINE: i64 = 3;
pub const BAD_NAME: i64 = 4;
// Location codes (location_kinds).
pub const PROJECT_CLAUDE: i64 = 1;
pub const PROJECT_CODEX: i64 = 2;
pub const CLAUDE_HOME: i64 = 3;
pub const CODEX_HOME: i64 = 4;
pub const ACCOUNT_FIRST: i64 = 5;
// schema.ts bounds: SKILLS_MAX, SKILL_ENTRIES_MAX, skillPath length in UTF-16 units.
const SKILLS_MAX: usize = 64;
const ENTRIES_MAX: usize = 100_000;
const PATH_UNITS_MAX: i64 = 4096;
// JS adds byte counts as doubles; past 2^53 the port saturates (KD-3).
const SAFE: i64 = 9007199254740992;
// The longest text hash_text builds (1 GiB).
const MAX_TEXT: usize = 1073741824;

// ---------------------------------------------------------------- copied from bench/l3/xfernames/hand/xfernames.rs
// (unchanged, lines 8-31): backend/transfer/folder.ts `entryPathValid`.
// A package entry path: not empty, no NUL, no empty / "." / ".." piece between '/' (a leading '/' is an empty piece).
pub fn entry_path_valid(path: &str) -> bool {
    let b = path.as_bytes();
    let n = b.len();
    if n == 0 {
        return false;
    }
    let mut start = 0;
    let mut k = 0;
    while k <= n {
        if k == n || b[k] == b'/' {
            let len = k - start;
            if len == 0 || (len == 1 && b[start] == b'.') || (len == 2 && b[start] == b'.' && b[start + 1] == b'.') {
                return false;
            }
            start = k + 1;
        } else if b[k] == 0 {
            return false;
        }
        k += 1;
    }
    true
}

// ---------------------------------------------------------------- secretFile (40-47)
// ASCII lower case of one byte. The regexes have `i` without `u`: Canonicalize never maps a non-ASCII unit to ASCII,
// so an ASCII fold per byte is the whole rule for these all-ASCII patterns.
pub fn lower(b: u8) -> u8 {
    if b >= b'A' && b <= b'Z' { b + 32 } else { b }
}

// s[a..b] equals `word` (lower case ASCII) ignoring ASCII case.
pub fn eq_fold(s: &[u8], a: usize, b: usize, word: &[u8]) -> bool {
    if b - a != word.len() {
        return false;
    }
    let mut k = 0;
    while k < word.len() {
        if lower(s[a + k]) != word[k] {
            return false;
        }
        k += 1;
    }
    true
}

// `word` occurs in s[a..b] ignoring ASCII case.
pub fn has_fold(s: &[u8], a: usize, b: usize, word: &[u8]) -> bool {
    let mut i = a;
    while i + word.len() <= b {
        if eq_fold(s, i, i + word.len(), word) {
            return true;
        }
        i += 1;
    }
    false
}

// A line terminator (LF, CR, U+2028, U+2029) in s[a..b]: `.` does not match one, so no `.*` pattern spans it.
pub fn has_line_end(s: &[u8], a: usize, b: usize) -> bool {
    let mut i = a;
    while i < b {
        if s[i] == 10 || s[i] == 13 {
            return true;
        }
        if s[i] == 0xE2 && i + 2 < b && s[i + 1] == 0x80 && (s[i + 2] == 0xA8 || s[i + 2] == 0xA9) {
            return true;
        }
        i += 1;
    }
    false
}

// SECRET_FILE on the name s[a..b]: the whole name, so a line end anywhere fails every `.*` branch, and the fixed
// branches hold none.
pub fn secret_name(s: &[u8], a: usize, b: usize) -> bool {
    if has_line_end(s, a, b) {
        return false;
    }
    let n = b - a;
    if eq_fold(s, a, b, b".credentials.json") || eq_fold(s, a, b, b"auth.json") || eq_fold(s, a, b, b".netrc")
        || eq_fold(s, a, b, b"_netrc") || eq_fold(s, a, b, b".npmrc") || eq_fold(s, a, b, b".env") {
        return true;
    }
    if n >= 5 && eq_fold(s, a, a + 5, b".env.") {
        return true;
    }
    if n >= 4 && (eq_fold(s, b - 4, b, b".pem") || eq_fold(s, b - 4, b, b".key")) {
        return true;
    }
    if (n >= 6 && (eq_fold(s, a, a + 6, b"id_rsa") || eq_fold(s, a, a + 6, b"id_dsa")))
        || (n >= 8 && eq_fold(s, a, a + 8, b"id_ecdsa")) || (n >= 10 && eq_fold(s, a, a + 10, b"id_ed25519")) {
        return true;
    }
    has_fold(s, a, b, b"token")
}

// ENGINE_HOME_DIR on one directory piece.
pub fn engine_home(s: &[u8], a: usize, b: usize) -> bool {
    eq_fold(s, a, b, b".codex") || eq_fold(s, a, b, b".claude")
}

pub fn secret_file(rel: &str) -> bool {
    let s = rel.as_bytes();
    let n = s.len();
    let mut last = 0;
    let mut k = 0;
    while k < n {
        if s[k] == b'/' {
            last = k + 1;
        }
        k += 1;
    }
    if secret_name(s, last, n) {
        return true;
    }
    if !(has_fold(s, last, n, b"auth") || has_fold(s, last, n, b"credential")) {
        return false;
    }
    let mut start = 0;
    k = 0;
    while k < last {
        if s[k] == b'/' {
            if engine_home(s, start, k) {
                return true;
            }
            start = k + 1;
        }
        k += 1;
    }
    false
}

// ---------------------------------------------------------------- skillContentHash order (54)
// JS `a < b` on strings (UTF-16 units) over UTF-8 bytes: byte order, except a character >= U+10000 (lead F0..F4, a
// surrogate D800..) sorts before U+E000..U+FFFF (lead EE / EF).
pub fn utf16_less(a: &str, b: &str) -> bool {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let mut i = 0;
    while i < x.len() && i < y.len() && x[i] == y[i] {
        i += 1;
    }
    if i == x.len() || i == y.len() {
        return x.len() < y.len() && i == x.len();
    }
    let mut s = i;
    while s > 0 && x[s] & 0xC0 == 0x80 {
        s -= 1;
    }
    let (p, q) = (x[s], y[s]);
    if p >= 0xF0 && q >= 0xEE && q < 0xF0 {
        return true;
    }
    if q >= 0xF0 && p >= 0xEE && p < 0xF0 {
        return false;
    }
    x[i] < y[i]
}

// Array.prototype.sort is stable: a bottom-up merge sort of the indices lo..hi of `keys`, the left run first on ties.
pub fn sort_order(keys: &Vec<String>, lo: usize, hi: usize) -> Vec<i64> {
    let n = hi - lo;
    let mut src: Vec<i64> = (lo..hi).map(|k| k as i64).collect();
    let mut width = 1;
    while width < n {
        let mut dst: Vec<i64> = Vec::with_capacity(n);
        let mut a = 0;
        while a < n {
            let mid = if a + width < n { a + width } else { n };
            let end = if mid + width < n { mid + width } else { n };
            let (mut i, mut j) = (a, mid);
            while i < mid || j < end {
                if j >= end || (i < mid && !utf16_less(&keys[src[j] as usize], &keys[src[i] as usize])) {
                    dst.push(src[i]);
                    i += 1;
                } else {
                    dst.push(src[j]);
                    j += 1;
                }
            }
            a = end;
        }
        src = dst;
        width *= 2;
    }
    src
}

pub fn hash_order(paths: &Vec<String>) -> Vec<i64> {
    sort_order(paths, 0, paths.len())
}

// `s + t` (a Vec<String> element is passed in as a borrowed `str`).
fn append(mut s: String, t: &str) -> String {
    s.push_str(t);
    s
}

// The text skillContentHash hashes: `${type}\0${path}\0${bytes}\0${sha}\n` per entry in path order. kind 1 is
// 'file', else 'dir'; `shas` is the host's `shaOf(blob)` per entry ('' without a blob). An entry that would take the
// text past MAX_TEXT (1 GiB) is left out (KD-3; the schema caps paths at 4096 units and entries at 100,000).
pub fn hash_text(kinds: &Vec<i64>, paths: &Vec<String>, bytes: &Vec<i64>, shas: &Vec<String>) -> String {
    let order = hash_order(paths);
    let mut out = String::new();
    for &k in &order {
        let k = k as usize;
        if out.len() + paths[k].len() + shas[k].len() + 32 > MAX_TEXT {
            continue;
        }
        out.push_str(if kinds[k] == 1 { "file" } else { "dir" });
        out.push('\0');
        out = append(out, &paths[k]);
        out.push('\0');
        out.push_str(&bytes[k].to_string());
        out.push('\0');
        out = append(out, &shas[k]);
        out.push('\n');
    }
    out
}

// The index in `keys` of the last key equal to `key` in the stable order `order`, or -1.
pub fn find_last(keys: &Vec<String>, order: &Vec<i64>, key: &str) -> i64 {
    let (mut lo, mut hi) = (0, order.len());
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if utf16_less(key, &keys[order[mid] as usize]) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    if lo > 0 && keys[order[lo - 1] as usize] == key { order[lo - 1] } else { -1 }
}

// `new Map(blobs.map(b => [b.name, b])).get(name)` per name (the last blob of a name wins); -1 for none or ''.
pub fn blob_index(names: &Vec<String>, blob_names: &Vec<String>) -> Vec<i64> {
    let order = sort_order(blob_names, 0, blob_names.len());
    names.iter().map(|n| if n.is_empty() { -1 } else { find_last(blob_names, &order, n) }).collect()
}

// ---------------------------------------------------------------- validateSkills (225) + schema bounds
// [A-Za-z0-9]
pub fn alnum(c: u8) -> bool {
    (c >= b'0' && c <= b'9') || (c >= b'A' && c <= b'Z') || (c >= b'a' && c <= b'z')
}

// SKILL_FOLDER_NAME (lair-custom-skills.ts:19): `^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$`.
pub fn skill_folder_name(name: &str) -> bool {
    let s = name.as_bytes();
    if s.is_empty() || s.len() > 128 || !alnum(s[0]) {
        return false;
    }
    let mut k = 1;
    while k < s.len() {
        let c = s[k];
        if !(alnum(c) || c == b'.' || c == b'_' || c == b'-') {
            return false;
        }
        k += 1;
    }
    true
}

// A JS string length (UTF-16 units) from UTF-8: one per lead byte, two for a 4-byte character.
pub fn utf16_len(s: &str) -> i64 {
    let mut n = 0;
    for &c in s.as_bytes() {
        if c & 0xC0 != 0x80 {
            n += 1;
        }
        if c >= 0xF0 {
            n += 1;
        }
    }
    n
}

// toLowerCase over ASCII A-Z only (KD-1 for other letters).
pub fn fold_ascii(s: &str) -> String {
    if s.len() > MAX_TEXT {
        return s.to_string();
    }
    String::from_utf8(s.bytes().map(lower).collect()).unwrap()
}

// `s.startsWith(p)`.
pub fn has_prefix(s: &str, p: &str) -> bool {
    s.as_bytes().starts_with(p.as_bytes())
}

// Some '/'-prefix of `path` (each `parts.slice(0, k).join('/')`) is an entry of the skill that is not a dir.
pub fn parent_bad(path: &str, paths: &Vec<String>, order: &Vec<i64>, kinds: &Vec<i64>) -> bool {
    let p = path.as_bytes();
    for k in 0..p.len() {
        if p[k] == b'/' {
            let j = find_last(paths, order, &path[..k]);
            if j >= 0 && kinds[j as usize] != 0 {
                return true;
            }
        }
    }
    false
}

// One skill's entries a..b and excluded paths xa..xb (validateSkills loop body). `used` marks blob indices taken.
pub fn skill_problem(index: usize, a: usize, b: usize, xa: usize, xb: usize, paths: &Vec<String>, nfc: &Vec<String>,
                     kinds: &Vec<i64>, bytes: &Vec<i64>, blobs: &Vec<String>, excluded: &Vec<String>,
                     blob_names: &Vec<String>, blob_order: &Vec<i64>, blob_bytes: &Vec<i64>, used: &mut Vec<bool>) -> i64 {
    let prefix = format!("s{index}f");
    for e in a..b {
        let u = utf16_len(&paths[e]);
        if u < 1 || u > PATH_UNITS_MAX {
            return SHAPE;
        }
        if !entry_path_valid(&paths[e]) {
            return PATH_BAD;
        }
        if kinds[e] == 1 {
            let k = if blobs[e].is_empty() { -1 } else { find_last(blob_names, blob_order, &blobs[e]) };
            if k < 0 {
                return BLOB_BAD;
            }
            let k = k as usize;
            if blob_bytes[k] != bytes[e] || used[k] || !has_prefix(&blob_names[k], &prefix) {
                return BLOB_BAD;
            }
            used[k] = true;
        } else if !blobs[e].is_empty() || bytes[e] != 0 {
            return DIR_DATA;
        }
    }
    // NFC + fold dedup: a stable sort of the folded keys, then neighbours.
    let folded: Vec<String> = (a..b).map(|e| fold_ascii(&nfc[e])).collect();
    let forder = sort_order(&folded, 0, folded.len());
    for q in 1..forder.len() {
        if folded[forder[q - 1] as usize] == folded[forder[q] as usize] {
            return PATH_DUP;
        }
    }
    // Parent pieces: every prefix before a '/' that is an entry must be a dir.
    let order = sort_order(paths, a, b);
    for e in a..b {
        if parent_bad(&paths[e], paths, &order, kinds) {
            return PARENT_NOT_DIR;
        }
    }
    for x in xa..xb {
        let u = utf16_len(&excluded[x]);
        if u < 1 || u > PATH_UNITS_MAX {
            return SHAPE;
        }
        if !entry_path_valid(&excluded[x]) {
            return EXCLUDED_BAD;
        }
    }
    let j = find_last(paths, &order, "SKILL.md");
    if j < 0 || kinds[j as usize] != 1 {
        return NO_SKILL_MD;
    }
    0
}

// validateSkills over columns: skill k owns the next run of entries (and excluded paths) whose skill index is k.
// `hash_ok[k]` is the host's contentHash answer. 0 or a problem code.
pub fn skills_problem(folders: &Vec<String>, entry_skill: &Vec<i64>, entry_paths: &Vec<String>, entry_nfc: &Vec<String>,
                      entry_kinds: &Vec<i64>, entry_bytes: &Vec<i64>, entry_blobs: &Vec<String>, excluded_skill: &Vec<i64>,
                      excluded_paths: &Vec<String>, blob_names: &Vec<String>, blob_bytes: &Vec<i64>, hash_ok: &Vec<i64>) -> i64 {
    let blob_order = sort_order(blob_names, 0, blob_names.len());
    let mut used = vec![false; blob_names.len()];
    let mut keys: Vec<String> = Vec::with_capacity(folders.len());
    let (mut e, mut x) = (0, 0);
    let mut most = 0;
    for s in 0..folders.len() {
        if !skill_folder_name(&folders[s]) {
            return FOLDER_NAME;
        }
        let key = fold_ascii(&folders[s]);
        if keys.iter().any(|k| *k == key) {
            return FOLDER_DUP;
        }
        keys.push(key);
        let a = e;
        while e < entry_skill.len() && entry_skill[e] == s as i64 {
            e += 1;
        }
        let xa = x;
        while x < excluded_skill.len() && excluded_skill[x] == s as i64 {
            x += 1;
        }
        if e - a > most {
            most = e - a;
        }
        if x - xa > most {
            most = x - xa;
        }
        let p = skill_problem(s, a, e, xa, x, entry_paths, entry_nfc, entry_kinds, entry_bytes, entry_blobs,
                              excluded_paths, blob_names, &blob_order, blob_bytes, &mut used);
        if p != 0 {
            return p;
        }
        if hash_ok[s] == 0 {
            return HASH_BAD;
        }
    }
    if e != entry_skill.len() || x != excluded_skill.len() {
        return COLUMNS;
    }
    if folders.len() > SKILLS_MAX || most > ENTRIES_MAX {
        return SHAPE;
    }
    if used.iter().filter(|&&u| u).count() != blob_names.len() {
        return BLOBS_UNUSED;
    }
    0
}

// ---------------------------------------------------------------- planSkills (302): project, locations, registry
// `deps.projects().find(item => item.name === skill.projectName)` for a truthy name: the first index, else -1.
pub fn project_of(name: &str, names: &Vec<String>) -> i64 {
    if name.is_empty() {
        return -1;
    }
    match names.iter().position(|n| n == name) { Some(k) => k as i64, None => -1 }
}

// locations (272) as codes per engine (1 claude, else codex): a project place per engine, else the Claude home and
// each account home for claude and the codex home otherwise. The host joins the paths.
pub fn location_kinds(engines: &Vec<i64>, project: bool, n_accounts: i64) -> Vec<i64> {
    let mut out = Vec::new();
    for &engine in engines {
        if project {
            out.push(if engine == 1 { PROJECT_CLAUDE } else { PROJECT_CODEX });
        } else if engine == 1 {
            out.push(CLAUDE_HOME);
            for k in 0..n_accounts {
                out.push(ACCOUNT_FIRST + k);
            }
        } else {
            out.push(CODEX_HOME);
        }
    }
    out
}

// registeredName (279): the list calls as (scope, includeGlobal) pairs, scope -1 global or a project index. None
// without a list function; the project's own scope with globals; else globals and then each project alone.
pub fn name_queries(has_list: bool, project: i64, n_projects: i64) -> Vec<i64> {
    let mut out = Vec::new();
    if !has_list {
        return out;
    }
    if project >= 0 {
        out.push(project);
        out.push(1);
        return out;
    }
    out.push(-1);
    out.push(1);
    for k in 0..n_projects {
        out.push(k);
        out.push(0);
    }
    out
}

// The host's answer per query (a throw is false): any true.
pub fn registered(answers: &Vec<i64>) -> bool {
    answers.iter().any(|&a| a != 0)
}

pub fn skill_title(name: &str, folder: &str) -> String {
    if name == folder { folder.to_string() } else { format!("{name} ({folder})") }
}

// The byte sum per skill (`reduce`), saturating at 2^53 (KD-3).
pub fn skill_bytes(n_skills: i64, entry_skill: &Vec<i64>, entry_bytes: &Vec<i64>) -> Vec<i64> {
    let mut out = vec![0i64; n_skills.max(0) as usize];
    for e in 0..entry_skill.len() {
        let s = entry_skill[e];
        if s >= 0 && s < n_skills {
            let v = out[s as usize] + entry_bytes[e].clamp(-SAFE, SAFE);
            out[s as usize] = v.clamp(-SAFE, SAFE);
        }
    }
    out
}

// ---------------------------------------------------------------- copySkillFolderName (289)
// The safe computer name from the host's NFKD text: runs of other bytes become one '-', [-._] trimmed at both ends,
// 32 bytes (ASCII by now, so 32 UTF-16 units), the end trimmed again, else 'computer'.
pub fn safe_computer(computer: &str) -> String {
    let mut r: Vec<u8> = Vec::with_capacity(computer.len());
    let mut run = false;
    for &c in computer.as_bytes() {
        if alnum(c) || c == b'.' || c == b'_' || c == b'-' {
            r.push(c);
            run = false;
        } else if !run {
            r.push(b'-');
            run = true;
        }
    }
    let trim = |c: u8| c == b'-' || c == b'.' || c == b'_';
    let mut a = 0;
    while a < r.len() && trim(r[a]) {
        a += 1;
    }
    let mut b = r.len();
    while b > a && trim(r[b - 1]) {
        b -= 1;
    }
    if b - a > 32 {
        b = a + 32;
    }
    while b > a && trim(r[b - 1]) {
        b -= 1;
    }
    if b == a {
        return "computer".to_string();
    }
    String::from_utf8(r[a..b].to_vec()).unwrap()
}

// The host's `taken` answer: an exact name in `taken`, or a folded name in `reserved` (folded already).
pub fn is_taken(name: &str, taken: &Vec<String>, reserved: &Vec<String>) -> bool {
    if taken.iter().any(|t| t == name) {
        return true;
    }
    let key = fold_ascii(name);
    reserved.iter().any(|r| *r == key)
}

pub fn copy_folder_name(folder: &str, computer: &str, taken: &Vec<String>, reserved: &Vec<String>) -> String {
    let suffix = format!("-from-{}", safe_computer(computer));
    let f = folder.as_bytes();
    let mut end = f.len().min(128 - suffix.len() - 4);
    while end > 0 && !folder.is_char_boundary(end) {
        end -= 1;
    }
    while end > 0 && (f[end - 1] == b'.' || f[end - 1] == b' ') {
        end -= 1;
    }
    let base = &folder[..end];
    let mut name = format!("{base}{suffix}");
    let mut n = 2;
    while is_taken(&name, taken, reserved) && n < 100 {
        name = format!("{base}{suffix}-{n}");
        n += 1;
    }
    name
}

// ---------------------------------------------------------------- planSkills states and names
// Per skill: blocked no-engine, blocked bad-name (win32 and a non-plain folder name or entry, the host's
// plainFileName per name), new (nothing existing or recorded), identical (existing, all hashes equal), else
// same-name.
pub fn plan_states(n_engines: i64, win32: bool, folder_plain: &Vec<i64>, entry_skill: &Vec<i64>, entry_plain: &Vec<i64>,
                   n_existing: &Vec<i64>, recorded: &Vec<i64>, all_equal: &Vec<i64>) -> Vec<i64> {
    let n = folder_plain.len();
    let mut bad = vec![false; n];
    for e in 0..entry_skill.len() {
        let s = entry_skill[e];
        if s >= 0 && (s as usize) < n && entry_plain[e] == 0 {
            bad[s as usize] = true;
        }
    }
    let mut out = Vec::with_capacity(n);
    for s in 0..n {
        out.push(if n_engines == 0 {
            NO_ENGINE
        } else if win32 && (folder_plain[s] == 0 || bad[s]) {
            BAD_NAME
        } else if n_existing[s] == 0 && recorded[s] == 0 {
            NEW
        } else if n_existing[s] > 0 && all_equal[s] != 0 {
            IDENTICAL
        } else {
            SAME_NAME
        });
    }
    out
}

// An owned copy of `t` (a Vec<String> element is passed in as a borrowed `str`).
fn owned(t: &str) -> String {
    t.to_string()
}

// The folder name each skill goes to: its own, or for same-name a copy name. `reserved` starts as every folder name
// in the batch (folded) and takes each copy; `taken_names[q]` is a host-taken name for skill `taken_skill[q]`.
pub fn plan_names(folders: &Vec<String>, states: &Vec<i64>, computer: &str, taken_skill: &Vec<i64>,
                  taken_names: &Vec<String>) -> Vec<String> {
    let mut reserved: Vec<String> = folders.iter().map(|f| fold_ascii(f)).collect();
    let mut out = Vec::with_capacity(folders.len());
    for s in 0..folders.len() {
        if states[s] == SAME_NAME {
            let taken: Vec<String> = (0..taken_names.len()).filter(|&q| taken_skill[q] == s as i64)
                .map(|q| owned(&taken_names[q])).collect();
            let copy = copy_folder_name(&folders[s], computer, &taken, &reserved);
            reserved.push(fold_ascii(&copy));
            out.push(copy);
        } else {
            out.push(owned(&folders[s]));
        }
    }
    out
}
