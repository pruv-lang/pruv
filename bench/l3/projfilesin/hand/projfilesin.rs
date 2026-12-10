// Hand Rust for the field-shape verdicts of Lair's project file readers at dc75b4738.
// Same types, functions and function order as root.pruv. All validators borrow their input.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind { ListDir, Locate, ReadText, WriteText, Search, QuickOpen, Create, Rename, Trash, Replace, Exists, Scripts }
/// An optional text slot (`include`, `exclude`, `restoreOp`).
#[derive(Clone, Debug)]
pub enum GlobField { Absent, Wrong, Text(String) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplaceMode { Preview, Apply }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlobKeep { pub include: bool, pub exclude: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchKeep { pub include: bool, pub exclude: bool, pub budget: bool }
#[derive(Clone, Debug)]
pub struct ReplaceMatch { pub line: i64, pub start: i64, pub end: i64, pub text: String }
#[derive(Clone, Debug)]
pub struct ReplaceTarget { pub path: String, pub version: String, pub matches: Vec<ReplaceMatch> }
/// `count` is the array length with its holes.
#[derive(Clone, Debug)]
pub struct ExistsInput { pub count: usize, pub paths: Vec<String> }

pub fn digit(c: u8) -> bool { c >= 48 && c <= 57 }

pub fn lower_hex(c: u8) -> bool { digit(c) || (c >= 97 && c <= 102) }

pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    lower_hex(c) || (c >= 65 && c <= 70)
}

pub fn id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    let b = s.as_bytes();
    let mut i: usize = 0;
    while i < 36 {
        let c = b[i];
        if !id_byte(i, c) { return false; }
        i += 1;
    }
    true
}

pub fn sha256_ok(s: &str) -> bool {
    if s.len() != 64 { return false; }
    let b = s.as_bytes();
    let mut i: usize = 0;
    while i < 64 {
        let c = b[i];
        if !lower_hex(c) { return false; }
        i += 1;
    }
    true
}

fn width(c: u8) -> usize {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    1
}

pub fn utf16_fits(s: &str, max: usize) -> bool {
    let n = s.len();
    if n <= max { return true; }
    let b = s.as_bytes();
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c = b[i];
        let w = width(c);
        if w > max - units { return false; }
        units += w;
        i += 1;
    }
    true
}

pub fn text_ok(s: &str, max: usize, allow_empty: bool) -> bool {
    let n = s.len();
    if !allow_empty && n == 0 { return false; }
    let b = s.as_bytes();
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c = b[i];
        let w = width(c);
        if c == 0 || w > max - units { return false; }
        units += w;
        i += 1;
    }
    true
}

/// Byte width of a trim character at a UTF-8 character boundary.
fn space_width(s: &str, i: usize) -> usize {
    let t = s.as_bytes();
    let n = s.len();
    let a = t[i];
    if (a >= 9 && a <= 13) || a == 32 { return 1; }
    if n - i < 2 { return 0; }
    let b = t[i + 1];
    if a == 194 && b == 160 { return 2; }
    if n - i < 3 { return 0; }
    let c = t[i + 2];
    if (a == 225 && b == 154 && c == 128)
        || (a == 226 && b == 128 && ((c >= 128 && c <= 138) || c == 168 || c == 169 || c == 175))
        || (a == 226 && b == 129 && c == 159)
        || (a == 227 && b == 128 && c == 128)
        || (a == 239 && b == 187 && c == 191) { return 3; }
    0
}

fn has_ink(s: &str) -> bool {
    let n = s.len();
    let mut i: usize = 0;
    while i < n {
        let w = space_width(s, i);
        if w == 0 { return true; }
        i += w;
    }
    false
}

/// `None` rejects; `Some(keep)` says whether the glob stays in the result.
pub fn glob_keep(glob: &GlobField) -> Option<bool> {
    match glob {
        GlobField::Absent => { return Some(false); }
        GlobField::Wrong => { return None; }
        GlobField::Text(value) => {
            if !text_ok(value, 2000, true) { return None; }
            return Some(has_ink(value));
        }
    }
}

pub fn budget_ok(v: i64) -> bool { v >= 1000 && v <= 8000 }

fn budget_kept(budget: Option<i64>) -> bool {
    match budget {
        None => { return false; }
        Some(v) => { return budget_ok(v); }
    }
}

fn field_ok(field: &Option<String>, max: usize, allow_empty: bool) -> bool {
    match field {
        None => { return false; }
        Some(value) => { return text_ok(value, max, allow_empty); }
    }
}

fn path_ok(field: &Option<String>) -> bool { field_ok(field, 4096, false) }

fn body_ok(field: &Option<String>) -> bool {
    match field {
        None => { return false; }
        Some(value) => { return utf16_fits(value, 2097152); }
    }
}

fn version_ok(field: &Option<String>) -> bool {
    match field {
        None => { return false; }
        Some(value) => { return sha256_ok(value); }
    }
}

fn glob_pair(include: &GlobField, exclude: &GlobField) -> Option<GlobKeep> {
    let first = glob_keep(include);
    let second = glob_keep(exclude);
    match first {
        None => { return None; }
        Some(keep_include) => {
            match second {
                None => { return None; }
                Some(keep_exclude) => { return Some(GlobKeep { include: keep_include, exclude: keep_exclude }); }
            }
        }
    }
}

pub fn kind_of(s: &str) -> Option<FileKind> {
    if s == "list-dir" { return Some(FileKind::ListDir); }
    if s == "locate" { return Some(FileKind::Locate); }
    if s == "read-text" { return Some(FileKind::ReadText); }
    if s == "write-text" { return Some(FileKind::WriteText); }
    if s == "search" { return Some(FileKind::Search); }
    if s == "quick-open" { return Some(FileKind::QuickOpen); }
    if s == "create" { return Some(FileKind::Create); }
    if s == "rename" { return Some(FileKind::Rename); }
    if s == "trash" { return Some(FileKind::Trash); }
    if s == "replace" { return Some(FileKind::Replace); }
    if s == "exists" { return Some(FileKind::Exists); }
    if s == "scripts" { return Some(FileKind::Scripts); }
    None
}

/// list-dir and locate.
pub fn list_dir(folder: &Option<String>, path: &Option<String>) -> bool {
    path_ok(folder) && field_ok(path, 4096, true)
}

pub fn read_text(folder: &Option<String>, path: &Option<String>) -> bool {
    if path_ok(folder) && path_ok(path) { return true; }
    false
}

pub fn write_text(folder: &Option<String>, path: &Option<String>, text: &Option<String>, version: &Option<String>) -> bool {
    path_ok(folder) && path_ok(path) && body_ok(text) && version_ok(version)
}

pub fn search(folder: &Option<String>, query: &Option<String>, include: &GlobField, exclude: &GlobField,
              budget: Option<i64>) -> Option<SearchKeep> {
    if !path_ok(folder) || !field_ok(query, 1000, false) { return None; }
    match glob_pair(include, exclude) {
        None => { return None; }
        Some(globs) => {
            return Some(SearchKeep { include: globs.include, exclude: globs.exclude, budget: budget_kept(budget) });
        }
    }
}

/// `Some(keep)` says whether the time budget stays.
pub fn quick_open(folder: &Option<String>, query: &Option<String>, budget: Option<i64>) -> Option<bool> {
    if !path_ok(folder) || !field_ok(query, 200, true) { return None; }
    Some(budget_kept(budget))
}

/// `dir` is `None` when the slot is not a boolean.
pub fn create(folder: &Option<String>, path: &Option<String>, dir: Option<bool>) -> bool {
    match dir {
        None => { return false; }
        Some(_value) => { return read_text(folder, path); }
    }
}

pub fn rename(folder: &Option<String>, from: &Option<String>, to: &Option<String>) -> bool {
    path_ok(folder) && path_ok(from) && path_ok(to)
}

/// `Some(keep)` says whether the restore id stays.
pub fn trash(folder: &Option<String>, path: &Option<String>, restore: &GlobField) -> Option<bool> {
    if !read_text(folder, path) { return None; }
    match restore {
        GlobField::Wrong => { return None; }
        GlobField::Absent => { return Some(false); }
        GlobField::Text(value) => {
            if id_ok(value) { return Some(true); }
            return None;
        }
    }
}

/// `mode` is `None` when the slot is not in the picklist.
pub fn replace_head(folder: &Option<String>, mode: Option<ReplaceMode>, query: &Option<String>,
                    replacement: &Option<String>, include: &GlobField, exclude: &GlobField) -> Option<GlobKeep> {
    match mode {
        None => { return None; }
        Some(_phase) => {}
    }
    if !path_ok(folder) || !field_ok(query, 1000, false) || !field_ok(replacement, 10000, true) { return None; }
    glob_pair(include, exclude)
}

/// `input` is `None` when the paths are not an array of strings.
pub fn exists_read(folder: &Option<String>, input: &Option<ExistsInput>) -> bool {
    match input {
        None => { return false; }
        Some(list) => {
            if list.count > 20 || !path_ok(folder) { return false; }
            if list.paths.len() > list.count { return false; }
            let mut i: usize = 0;
            while i < list.paths.len() {
                if !text_ok(&list.paths[i], 4096, false) { return false; }
                i += 1;
            }
            return true;
        }
    }
}

pub fn scripts(folder: &Option<String>) -> bool { path_ok(folder) }

fn coordinates_ok(line: i64, start: i64, end: i64) -> bool {
    line >= 1 && line <= 9007199254740991 && start >= 0
        && end >= start && end <= 9007199254740991
}

pub fn match_ok(line: i64, start: i64, end: i64, text: &str) -> bool {
    coordinates_ok(line, start, end) && text_ok(text, 10000, true)
}

/// `count` is the array length with its holes; `targets` stops before the first item that is not a target.
pub fn replace_targets(count: usize, targets: &[ReplaceTarget]) -> bool {
    if count > 2000 || targets.len() < count { return false; }
    let mut i: usize = 0;
    let mut total: usize = 0;
    while i < count {
        let t = &targets[i];
        let size = t.matches.len();
        if !text_ok(&t.path, 4096, false) || !sha256_ok(&t.version) { return false; }
        if size > 20000 - total { return false; }
        total += size;
        let mut j: usize = 0;
        while j < size {
            let m = &t.matches[j];
            if !match_ok(m.line, m.start, m.end, &m.text) { return false; }
            j += 1;
        }
        i += 1;
    }
    true
}

pub fn action_ok(kind: Option<FileKind>, ok: bool) -> bool {
    match kind {
        None => { return false; }
        Some(_kind) => { return ok; }
    }
}
