// LMAP-EO / LMAP-ZJ hand Rust: the decision half of Lair dc75b4738 src/backend/store-relocate.ts (mapText .. mapSessionHead,
// needles, narrow, insideKey, the moveKeys rule and the pure checks inside relocateRows). The host keeps SQLite, JSON
// parse / stringify, the writers and the object copies, and passes field values (None when absent) and item records
// (README.md "Entries"). map_path is bench/l3/paths' hand map_path with its helpers, re-shaped here to `Vec<Span>`.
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

// ------------------------------------------------------------------ store-relocate.ts
/// One list item as the host sees it: an object with a string path and a mode other than 'copy' / mode 'copy' / not an
/// object or no string path.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ItemMode {
    Other,
    Copy,
    NotPath,
}

pub struct Item {
    pub path: String,
    pub mode: ItemMode,
}

/// map_path's text bound (bench/l3/paths).
const MAX_TEXT: usize = 1_000_000;

/// mapText: the new text when the map changes it.
pub fn map_text(from: &str, to: &str, value: &str) -> Option<String> {
    let (v, f) = (value.as_bytes(), from.as_bytes());
    if v.is_empty() || v[0] != b'/' || f.is_empty() || f[0] != b'/' {
        return None;
    }
    let next = map_path(from, to, value);
    if next == value {
        return None;
    }
    Some(next)
}

/// mapText's boolean: the map changes the text.
fn text_changes(from: &str, to: &str, value: &str) -> bool {
    map_text(from, to, value).is_some()
}

/// mapText on a field that may be absent. A text over 1 MB is left as it is.
fn field_changes(from: &str, to: &str, value: &Option<String>) -> bool {
    match value {
        Some(s) => s.len() <= MAX_TEXT && text_changes(from, to, s),
        None => false,
    }
}

fn item_moves(mode: ItemMode, keep_copies: bool) -> bool {
    match mode {
        ItemMode::Other => true,
        ItemMode::Copy => !keep_copies,
        ItemMode::NotPath => false,
    }
}

/// One text after the map: mapped when it moves, else copied. A path over 1 MB is kept as it is.
fn item_after(from: &str, to: &str, p: &str, moves: bool) -> String {
    if moves && p.len() <= MAX_TEXT {
        return map_path(from, to, p);
    }
    String::from(p)
}

/// One item moves and the map changes it.
fn item_changed(from: &str, to: &str, p: &str, moves: bool) -> bool {
    if !moves || p.len() > MAX_TEXT {
        return false;
    }
    text_changes(from, to, p)
}

/// The list after the map: mapped paths for the items that move, the rest as they were. keep_copies: attachments /
/// documents / the head lists (mode 'copy' stays); resultFiles / attempts map copies too.
pub fn map_items(from: &str, to: &str, items: &[Item], keep_copies: bool) -> Vec<String> {
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        out.push(item_after(from, to, &it.path, item_moves(it.mode, keep_copies)));
    }
    out
}

/// mapPathItems (keep_copies) / the resultFiles and attempts loops: some item's path changed.
pub fn items_changed(from: &str, to: &str, items: &[Item], keep_copies: bool) -> bool {
    let mut changed = false;
    for it in items {
        if item_changed(from, to, &it.path, item_moves(it.mode, keep_copies)) {
            changed = true;
        }
    }
    changed
}

/// The fields mapTurnPaths changed.
#[derive(Clone, Copy)]
pub struct TurnChanges {
    pub key: bool,
    pub dir: bool,
    pub attachments: bool,
    pub result_files: bool,
    pub documents: bool,
}

/// mapTurnPaths: checkpoint.key, checkpoint.dir, attachments, resultFiles, restartAsk.documents.
pub fn map_turn(from: &str, to: &str, key: &Option<String>, dir: &Option<String>, att: &[Item], files: &[Item],
                docs: &[Item]) -> TurnChanges {
    TurnChanges {
        key: field_changes(from, to, key),
        dir: field_changes(from, to, dir),
        attachments: items_changed(from, to, att, true),
        result_files: items_changed(from, to, files, false),
        documents: items_changed(from, to, docs, true),
    }
}

/// The fields mapDelegationPaths changed.
#[derive(Clone, Copy)]
pub struct DelegationChanges {
    pub root: bool,
    pub dirs: bool,
}

/// mapDelegationPaths: write.root, write.attempts[].place.dir.
pub fn map_delegation(from: &str, to: &str, root: &Option<String>, dirs: &[Item]) -> DelegationChanges {
    DelegationChanges { root: field_changes(from, to, root), dirs: items_changed(from, to, dirs, false) }
}

/// mapSessionHead's texts: projectPath, then chatFolder.root and chatFolder.path when present (`root` None: no
/// chatFolder, and `path` is not read).
pub fn map_session_head(from: &str, to: &str, project_path: &str, root: &Option<String>,
                        path: &Option<String>) -> Vec<String> {
    let mut out = Vec::with_capacity(3);
    out.push(item_after(from, to, project_path, true));
    if let Some(r) = root {
        out.push(item_after(from, to, r, true));
        if let Some(p) = path {
            out.push(item_after(from, to, p, true));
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

fn hex_digit(d: u8) -> u8 {
    if d < 10 {
        return b'0' + d;
    }
    b'a' - 10 + d
}

/// JSON.stringify(s).slice(1, -1): `"` `\` and the controls below 0x20 are escaped, the rest is copied.
fn json_escaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut a = 0;
    for i in 0..b.len() {
        let c = b[i];
        if c == b'"' || c == b'\\' || c < 0x20 {
            out.push_str(&s[a..i]);
            out.push('\\');
            if c == b'"' || c == b'\\' {
                out.push(c as char);
            } else if c == 8 {
                out.push('b');
            } else if c == 9 {
                out.push('t');
            } else if c == 10 {
                out.push('n');
            } else if c == 12 {
                out.push('f');
            } else if c == 13 {
                out.push('r');
            } else {
                out.push_str("u00");
                out.push(hex_digit(c / 16) as char);
                out.push(hex_digit(c % 16) as char);
            }
            a = i + 1;
        }
    }
    out.push_str(&s[a..]);
    out
}

/// The separator spelling of a needle: as it is, '\' -> '/', '/' -> '\'.
#[derive(Clone, Copy)]
pub enum SepForm {
    Keep,
    Slash,
    Backslash,
}

fn sep_form(base: &str, sep: SepForm) -> String {
    match sep {
        SepForm::Keep => String::from(base),
        SepForm::Slash => swap_sep(base, b'\\', b'/'),
        SepForm::Backslash => swap_sep(base, b'/', b'\\'),
    }
}

fn has_form(forms: &[String], form: &str) -> bool {
    for f in forms {
        if f == form {
            return true;
        }
    }
    false
}

/// forms with `form` appended unless it is there.
fn add_form(mut forms: Vec<String>, form: String) -> Vec<String> {
    if !has_form(&forms, &form) {
        forms.push(form);
    }
    forms
}

/// from, nfc and nfd in one separator spelling.
fn add_forms(forms: Vec<String>, from: &str, nfc: &str, nfd: &str, sep: SepForm) -> Vec<String> {
    let forms = add_form(forms, sep_form(from, sep));
    let forms = add_form(forms, sep_form(nfc, sep));
    add_form(forms, sep_form(nfd, sep))
}

/// One kept form, escaped (a form over 1 MB is passed through; from / nfc / nfd are each at most 1 MB).
fn escaped_form(f: &str) -> String {
    if f.len() <= MAX_TEXT {
        return json_escaped(f);
    }
    String::from(f)
}

/// needles: the escaped forms of from, nfc, nfd, then the same three with '\' -> '/', then with '/' -> '\', first
/// occurrence kept. nfc / nfd are from.normalize('NFC' / 'NFD') from the host (LG-19); the separator swaps commute
/// with them.
pub fn needles(from: &str, nfc: &str, nfd: &str) -> Vec<String> {
    let forms = add_forms(Vec::with_capacity(9), from, nfc, nfd, SepForm::Keep);
    let forms = add_forms(forms, from, nfc, nfd, SepForm::Slash);
    let forms = add_forms(forms, from, nfc, nfd, SepForm::Backslash);
    let mut out = Vec::with_capacity(forms.len());
    for f in &forms {
        out.push(escaped_form(f));
    }
    out
}

const NARROW_TERM: &str = "instr(lower(record), lower(?)) > 0";

/// narrow's sql for n params.
pub fn narrow_sql(n: usize) -> String {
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

/// relocateRows' first check: input.project.id === input.projectId.
pub fn project_matches(project_id: &str, input_project_id: &str) -> bool {
    project_id == input_project_id
}

/// A project source's `mode`: 'reference' / 'copy' / any other mode, no mode or not an object.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SourceMode {
    Reference,
    Copy,
    Other,
}

/// The project_sources rule: the new path of a reference source when the map changes it. `path` None: not a string.
pub fn source_path(from: &str, to: &str, mode: SourceMode, path: &Option<String>) -> Option<String> {
    if mode != SourceMode::Reference {
        return None;
    }
    match path {
        Some(s) => {
            if s.len() > MAX_TEXT {
                return None;
            }
            map_text(from, to, s)
        }
        None => None,
    }
}

/// The key-moving tables.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Table {
    WorktreeSettings,
    Checkpoints,
    CheckpointGaps,
}

/// One moving key: the new key's row is already there when the loop asks / a record of that key does not parse to an
/// object.
#[derive(Clone, Copy)]
pub struct KeyFacts {
    pub next_exists: bool,
    pub record_bad: bool,
}

/// Why a table's loop throws.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TableStop {
    SettingsConflict,
    ArchiveConflict,
    Unreadable,
}

/// checkpoints: every key's conflict first, then the records.
fn archive_verdict(keys: &[KeyFacts]) -> Option<TableStop> {
    for f in keys {
        if f.next_exists {
            return Some(TableStop::ArchiveConflict);
        }
    }
    for f in keys {
        if f.record_bad {
            return Some(TableStop::Unreadable);
        }
    }
    None
}

/// worktree_settings: conflict then record, row by row.
fn settings_verdict(keys: &[KeyFacts]) -> Option<TableStop> {
    for f in keys {
        if f.next_exists {
            return Some(TableStop::SettingsConflict);
        }
        if f.record_bad {
            return Some(TableStop::Unreadable);
        }
    }
    None
}

/// checkpoint_gaps: conflict only.
fn gaps_verdict(keys: &[KeyFacts]) -> Option<TableStop> {
    for f in keys {
        if f.next_exists {
            return Some(TableStop::ArchiveConflict);
        }
    }
    None
}

/// The throw (if any) of one key-moving table over its moving keys in SELECT order (move_key gave Some).
pub fn table_verdict(table: Table, keys: &[KeyFacts]) -> Option<TableStop> {
    match table {
        Table::WorktreeSettings => settings_verdict(keys),
        Table::Checkpoints => archive_verdict(keys),
        Table::CheckpointGaps => gaps_verdict(keys),
    }
}

/// The app_settings row's JSON.parse: an object / another value / it threw.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RecordState {
    Object,
    NotObject,
    ParseThrew,
}

/// What ruleTargets does to the app_settings row.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RuleTarget {
    Untouched,
    Set,
    Delete,
    Rethrow,
    Unreadable,
}

/// ruleTargets.
pub fn rule_target(has_input: bool, has_row: bool, record: RecordState, n_keys: usize) -> RuleTarget {
    if !has_input || !has_row {
        return RuleTarget::Untouched;
    }
    match record {
        RecordState::ParseThrew => return RuleTarget::Rethrow,
        RecordState::NotObject => return RuleTarget::Unreadable,
        RecordState::Object => {}
    }
    if n_keys > 0 {
        return RuleTarget::Set;
    }
    RuleTarget::Delete
}
