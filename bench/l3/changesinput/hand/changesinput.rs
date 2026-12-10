// Hand Rust for Lair's changes-view input readers (src/backend/inputs/changes.ts at dc75b4738): which field shapes
// each reader accepts. root.pruv follows this file function by function and type by type.

#[derive(Clone, Debug)]
pub enum TextField { Absent, Wrong, Text(String) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeneratedKind { Save, Attach }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileVersionRead { Plain, WithBase }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushRead { Plain, WithTarget }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageRead { Plain, WithVersions }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind { Path, Url }

#[derive(Clone, Debug)]
pub struct VersionEntry { pub path: String, pub version: Option<String> }

#[derive(Clone, Debug)]
pub struct PushTarget { pub remote: Option<String>, pub branch: Option<String>, pub oid: Option<String> }

#[derive(Clone, Debug)]
pub enum Versions { Absent, NotObject, Entries(Vec<VersionEntry>) }

fn unit_width(b: u8) -> usize {
    if b >= 240 { return 2; }
    if b >= 128 && b < 192 { return 0; }
    return 1;
}

pub fn text_units(s: &str) -> usize {
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < s.len() {
        units = units + unit_width(s.as_bytes()[i]);
        i = i + 1;
    }
    return units;
}

pub fn text_ok(s: &str, max: usize, allow_empty: bool, ban_newline: bool) -> bool {
    if !allow_empty && s.len() == 0 { return false; }
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < s.len() {
        let b: u8 = s.as_bytes()[i];
        if b == 0 || (ban_newline && (b == 13 || b == 10)) { return false; }
        units = units + unit_width(b);
        if units > max { return false; }
        i = i + 1;
    }
    return true;
}

fn lower_hex_ok(s: &str) -> bool {
    let mut i: usize = 0;
    while i < s.len() {
        let b: u8 = s.as_bytes()[i];
        if !((48 <= b && b <= 57) || (97 <= b && b <= 102)) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn version_or_empty_ok(s: &str) -> bool {
    return s.len() == 0 || (s.len() == 64 && lower_hex_ok(s));
}

pub fn oid_ok(s: &str) -> bool {
    return (s.len() == 40 || s.len() == 64) && lower_hex_ok(s);
}

pub fn version_hex_ok(s: &str) -> bool {
    return 40 <= s.len() && s.len() <= 64 && lower_hex_ok(s);
}

pub fn count_ok(number: Option<i64>) -> bool {
    match number {
        None => { return false; }
        Some(n) => { return 1 <= n && n <= 2147483647; }
    }
}

fn is_hex(b: u8) -> bool {
    return (48 <= b && b <= 57) || (65 <= b && b <= 70) || (97 <= b && b <= 102);
}

fn uuid_byte(b: u8, i: usize) -> bool {
    let dash: bool = i == 8 || i == 13 || i == 18 || i == 23;
    return (dash && b == 45) || (!dash && is_hex(b));
}

pub fn id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < s.len() {
        if !uuid_byte(s.as_bytes()[i], i) { return false; }
        i = i + 1;
    }
    return true;
}

fn text_field(s: &Option<String>, max: usize, ban_newline: bool) -> bool {
    match s {
        None => { return false; }
        Some(t) => { return text_ok(t, max, false, ban_newline); }
    }
}

fn id_field(s: &Option<String>) -> bool {
    match s {
        None => { return false; }
        Some(t) => { return id_ok(t); }
    }
}

pub fn list_ok(items: &[String], kind: ListKind, min: usize, max: usize) -> bool {
    if items.len() < min || items.len() > max { return false; }
    let ban: bool = match kind { ListKind::Path => false, ListKind::Url => true };
    let mut i: usize = 0;
    while i < items.len() {
        if !text_ok(&items[i], 4096, false, ban) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn entries_ok(entries: &[VersionEntry], max: usize) -> bool {
    if entries.len() > max { return false; }
    let mut i: usize = 0;
    while i < entries.len() {
        let e: &VersionEntry = &entries[i];
        if !text_ok(&e.path, 4096, false, false) { return false; }
        match &e.version {
            None => { return false; }
            Some(v) => { if !version_or_empty_ok(v) { return false; } }
        }
        i = i + 1;
    }
    return true;
}

pub fn folder_only(folder: &Option<String>) -> bool {
    return text_field(folder, 4096, false);
}

pub fn folder_and_path(folder: &Option<String>, path: &Option<String>) -> bool {
    return folder_only(folder) && text_field(path, 4096, false);
}

pub fn generated(kind: GeneratedKind, session_id: &Option<String>, turn_id: &Option<String>, path: &Option<String>, target_session_id: &Option<String>) -> Option<GeneratedKind> {
    if !(id_field(session_id) && id_field(turn_id) && text_field(path, 4096, false)) { return None; }
    match kind {
        GeneratedKind::Save => { return Some(GeneratedKind::Save); }
        GeneratedKind::Attach => {}
    }
    if !id_field(target_session_id) { return None; }
    return Some(GeneratedKind::Attach);
}

pub fn issue_number(folder: &Option<String>, number: Option<i64>) -> bool {
    return folder_only(folder) && count_ok(number);
}

pub fn file_version(folder: &Option<String>, path: &Option<String>, id: &Option<String>, base: &TextField) -> Option<FileVersionRead> {
    if !(folder_and_path(folder, path) && text_field(id, 128, false)) { return None; }
    match base {
        TextField::Absent => { return Some(FileVersionRead::Plain); }
        TextField::Wrong => { return None; }
        TextField::Text(b) => {
            if !text_ok(b, 128, false, false) { return None; }
            return Some(FileVersionRead::WithBase);
        }
    }
}

pub fn write(folder: &Option<String>, path: &Option<String>, text: &Option<String>, version: &Option<String>) -> bool {
    if !folder_and_path(folder, path) { return false; }
    match text {
        None => { return false; }
        Some(t) => { if text_units(t) > 2097152 { return false; } }
    }
    match version {
        None => { return false; }
        Some(v) => { return version_hex_ok(v); }
    }
}

pub fn push(folder: &Option<String>, target: &Option<PushTarget>, urls: &Option<Vec<String>>) -> Option<PushRead> {
    if !folder_only(folder) { return None; }
    match target {
        None => { return Some(PushRead::Plain); }
        Some(t) => {
            match &t.remote {
                None => { return None; }
                Some(r) => { if !(text_ok(r, 255, false, true) && r.as_bytes()[0] != 45) { return None; } }
            }
            match &t.branch {
                None => { return None; }
                Some(b) => { if !text_ok(b, 255, false, true) { return None; } }
            }
            match &t.oid {
                None => { return None; }
                Some(o) => { if !oid_ok(o) { return None; } }
            }
            match urls {
                None => { return None; }
                Some(u) => { if !list_ok(u, ListKind::Url, 0, 32) { return None; } }
            }
            return Some(PushRead::WithTarget);
        }
    }
}

pub fn stage_all(folder: &Option<String>, versions: &Versions) -> Option<StageRead> {
    if !folder_only(folder) { return None; }
    match versions {
        Versions::Absent => { return Some(StageRead::Plain); }
        Versions::NotObject => { return None; }
        Versions::Entries(entries) => {
            if !entries_ok(entries, 5000) { return None; }
            return Some(StageRead::WithVersions);
        }
    }
}

pub fn stage_files(folder: &Option<String>, paths: &Option<Vec<String>>, versions: &Versions) -> Option<StageRead> {
    if !folder_only(folder) { return None; }
    match paths {
        None => { return None; }
        Some(p) => { if !list_ok(p, ListKind::Path, 1, 2000) { return None; } }
    }
    match versions {
        Versions::Absent => { return Some(StageRead::Plain); }
        Versions::NotObject => { return None; }
        Versions::Entries(entries) => {
            if !entries_ok(entries, 2000) { return None; }
            return Some(StageRead::WithVersions);
        }
    }
}
