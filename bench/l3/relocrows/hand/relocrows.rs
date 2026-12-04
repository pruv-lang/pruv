// LMAP-EO hand Rust: the decision half of Lair 590e20c4 src/backend/store-relocate.ts (mapText .. mapSessionHead,
// needles, narrow, insideKey, the moveKeys rule and the pure checks inside relocateRows). The host keeps SQLite, JSON
// parse / stringify, the writers and the object copies, and passes field values, has-flags and item mode codes
// (README.md "Entries"). map_path is bench/l3/paths' hand map_path, copied unchanged with the helpers it calls.
#![allow(dead_code)]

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

/// posix.normalize.
pub fn normalize(p: &str) -> String {
    let b = p.as_bytes();
    if b.is_empty() {
        return String::from(".");
    }
    let abs = b[0] == b'/';
    let trailing = b[b.len() - 1] == b'/';
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    norm_spans(b, !abs, &mut lo, &mut hi);
    if lo.is_empty() {
        if abs {
            return String::from("/");
        }
        return String::from(if trailing { "./" } else { "." });
    }
    let out = if abs { String::from("/") } else { String::new() };
    let mut out = push_spans(out, p, &lo, &hi);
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

// ------------------------------------------------------------------ store-relocate.ts
/// Item mode codes from the host: the item is an object with a string path and a mode other than 'copy' / mode 'copy'
/// / not an object or no string path.
pub const MODE_OTHER: i64 = 0;
pub const MODE_COPY: i64 = 1;
pub const MODE_SKIP: i64 = 2;

/// mapText: the new text when the map changes it.
pub fn map_text(from: &str, to: &str, value: &str) -> Option<String> {
    let (v, f) = (value.as_bytes(), from.as_bytes());
    if v.is_empty() || v[0] != b'/' || f.is_empty() || f[0] != b'/' {
        return None;
    }
    let next = map_path(from, to, value);
    if next == value { None } else { Some(next) }
}

/// map_path's text bound (bench/l3/paths).
const MAX_TEXT: usize = 1_000_000;

fn item_moves(mode: i64, keep_copies: bool) -> bool {
    mode == MODE_OTHER || (mode == MODE_COPY && !keep_copies)
}

/// The list after the map: mapped paths for the items that move, the rest as they were. keep_copies: attachments /
/// documents / the head lists (mode 'copy' stays); resultFiles / attempts map copies too. A path over 1 MB is kept
/// (map_path's bound; README GAPS G1).
pub fn map_items(from: &str, to: &str, paths: &[String], modes: &[i64], keep_copies: bool) -> Vec<String> {
    let mut out = Vec::with_capacity(paths.len());
    for (p, &m) in paths.iter().zip(modes) {
        out.push(if item_moves(m, keep_copies) && p.len() <= MAX_TEXT { map_path(from, to, p) } else { p.clone() });
    }
    out
}

/// mapPathItems (keep_copies) / the resultFiles and attempts loops: some item's path changed.
pub fn items_changed(from: &str, to: &str, paths: &[String], modes: &[i64], keep_copies: bool) -> bool {
    let mut changed = false;
    for (p, &m) in paths.iter().zip(modes) {
        if item_moves(m, keep_copies) && p.len() <= MAX_TEXT && map_text(from, to, p).is_some() {
            changed = true;
        }
    }
    changed
}

/// mapTurnPaths as a mask of the changed fields: 1 checkpoint.key, 2 checkpoint.dir, 4 attachments, 8 resultFiles,
/// 16 restartAsk.documents.
pub fn map_turn(from: &str, to: &str, key_is_str: bool, key: &str, dir_is_str: bool, dir: &str, att: &[String],
                att_modes: &[i64], files: &[String], file_modes: &[i64], docs: &[String], doc_modes: &[i64]) -> i64 {
    let mut mask = 0;
    if key_is_str && map_text(from, to, key).is_some() {
        mask |= 1;
    }
    if dir_is_str && map_text(from, to, dir).is_some() {
        mask |= 2;
    }
    if items_changed(from, to, att, att_modes, true) {
        mask |= 4;
    }
    if items_changed(from, to, files, file_modes, false) {
        mask |= 8;
    }
    if items_changed(from, to, docs, doc_modes, true) {
        mask |= 16;
    }
    mask
}

/// mapDelegationPaths as a mask: 1 write.root, 2 write.attempts[].place.dir.
pub fn map_delegation(from: &str, to: &str, root_is_str: bool, root: &str, dirs: &[String], dir_modes: &[i64]) -> i64 {
    let mut mask = 0;
    if root_is_str && map_text(from, to, root).is_some() {
        mask |= 1;
    }
    if items_changed(from, to, dirs, dir_modes, false) {
        mask |= 2;
    }
    mask
}

/// mapSessionHead's texts: projectPath, then chatFolder.root and chatFolder.path when present.
pub fn map_session_head(from: &str, to: &str, project_path: &str, has_folder: bool, root: &str, has_path: bool,
                        path: &str) -> Vec<String> {
    let mut out = Vec::with_capacity(3);
    out.push(map_path(from, to, project_path));
    if has_folder {
        out.push(map_path(from, to, root));
        if has_path {
            out.push(map_path(from, to, path));
        }
    }
    out
}

/// s with every `from` byte replaced by `to` (both ASCII).
fn swap_sep(s: &str, from: u8, to: u8) -> String {
    let mut out = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut a = 0;
    for i in 0..b.len() {
        if b[i] == from {
            out.push_str(&s[a..i]);
            out.push(to as char);
            a = i + 1;
        }
    }
    out.push_str(&s[a..]);
    out
}

fn hex_digit(d: u8) -> char {
    (if d < 10 { b'0' + d } else { b'a' + d - 10 }) as char
}

/// JSON.stringify(s).slice(1, -1).
fn json_escaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut a = 0;
    for i in 0..b.len() {
        let c = b[i];
        if c == b'"' || c == b'\\' || c < 0x20 {
            out.push_str(&s[a..i]);
            out.push('\\');
            match c {
                b'"' | b'\\' => out.push(c as char),
                8 => out.push('b'),
                9 => out.push('t'),
                10 => out.push('n'),
                12 => out.push('f'),
                13 => out.push('r'),
                _ => {
                    out.push_str("u00");
                    out.push(hex_digit(c / 16));
                    out.push(hex_digit(c % 16));
                }
            }
            a = i + 1;
        }
    }
    out.push_str(&s[a..]);
    out
}

/// needles: the escaped forms of from, nfc, nfd, then the same three with '\' -> '/', then with '/' -> '\', first
/// occurrence kept. nfc / nfd are from.normalize('NFC' / 'NFD') from the host (LG-19); the separator swaps commute
/// with them.
pub fn needles(from: &str, nfc: &str, nfd: &str) -> Vec<String> {
    let mut forms: Vec<String> = Vec::with_capacity(9);
    for k in 0..3 {
        for base in [from, nfc, nfd] {
            let form = match k {
                0 => String::from(base),
                1 => swap_sep(base, b'\\', b'/'),
                _ => swap_sep(base, b'/', b'\\'),
            };
            if !forms.contains(&form) {
                forms.push(form);
            }
        }
    }
    forms.iter().map(|f| json_escaped(f)).collect()
}

const NARROW_TERM: &str = "instr(lower(record), lower(?)) > 0";

/// narrow's sql for n params.
pub fn narrow_sql(n: i64) -> String {
    let n = n.max(0) as usize;
    let mut out = String::with_capacity(n * (NARROW_TERM.len() + 4));
    for k in 0..n {
        if k > 0 {
            out.push_str(" OR ");
        }
        out.push_str(NARROW_TERM);
    }
    out
}

/// insideKey for a string key.
pub fn inside_key(from: &str, key: &str) -> bool {
    !key.is_empty() && within_path(from, key)
}

/// The moveKeys rule (and the first half of the worktree_settings / checkpoints / checkpoint_gaps loops): the new key
/// when the key is inside `from` and the map changes it.
pub fn move_key(from: &str, to: &str, key: &str) -> Option<String> {
    if !inside_key(from, key) {
        return None;
    }
    map_text(from, to, key)
}

/// relocateRows' first check: 1 when input.project.id !== input.projectId.
pub fn project_check(project_id: &str, input_project_id: &str) -> i64 {
    if project_id != input_project_id { 1 } else { 0 }
}

/// Source mode codes: 'reference' / 'copy' / any other mode, no mode or not an object.
pub const SOURCE_REFERENCE: i64 = 0;

/// The project_sources rule: the new path of a reference source when the map changes it.
pub fn source_path(from: &str, to: &str, mode: i64, path_is_str: bool, path: &str) -> Option<String> {
    if mode != SOURCE_REFERENCE || !path_is_str {
        return None;
    }
    map_text(from, to, path)
}

/// Verdicts of the key-moving tables: go / settingsConflict / archiveConflict / unreadable record.
pub const GO: i64 = 0;
pub const SETTINGS_CONFLICT: i64 = 1;
pub const ARCHIVE_CONFLICT: i64 = 2;
pub const UNREADABLE: i64 = 3;

/// The throw (if any) of one key-moving table over its moving keys in SELECT order (move_key gave Some): next_exists[k]
/// = the new key's row already there when the loop asks, record_bad[k] = a record of that key does not parse to an
/// object. table 0 worktree_settings (conflict then record, row by row), 1 checkpoints (every conflict first, then the
/// records), 2 checkpoint_gaps (conflict only).
pub fn table_verdict(table: i64, next_exists: &[i64], record_bad: &[i64]) -> i64 {
    if table == 1 {
        if next_exists.iter().any(|&e| e != 0) {
            return ARCHIVE_CONFLICT;
        }
        if record_bad.iter().any(|&r| r != 0) {
            return UNREADABLE;
        }
        return GO;
    }
    for k in 0..next_exists.len() {
        if next_exists[k] != 0 {
            return if table == 0 { SETTINGS_CONFLICT } else { ARCHIVE_CONFLICT };
        }
        if table == 0 && k < record_bad.len() && record_bad[k] != 0 {
            return UNREADABLE;
        }
    }
    GO
}

/// ruleTargets: 0 untouched, 1 set, 2 delete, 3 the JSON.parse error escapes, 4 unreadable app_settings row.
/// record_state 0 object, 1 parsed to a non-object, 2 JSON.parse threw.
pub fn rule_targets_code(has_input: bool, has_row: bool, record_state: i64, n_keys: i64) -> i64 {
    if !has_input || !has_row {
        return 0;
    }
    if record_state == 2 {
        return 3;
    }
    if record_state != 0 {
        return 4;
    }
    if n_keys > 0 { 1 } else { 2 }
}
