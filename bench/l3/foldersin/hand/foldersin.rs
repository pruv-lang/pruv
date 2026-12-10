// Shared validators from ../viewinput, retyped to u8 / usize.
pub enum Slot { Hole, Object, NotObject, Create }
#[derive(Clone, Copy, PartialEq)]
pub enum OptFlag { Absent, False, True, Invalid }
#[derive(Clone, Copy, PartialEq)]
pub enum OptValue { Absent, Null, Value, Invalid }
#[derive(Clone, Copy, PartialEq)]
pub enum PlaceKind { Absent, New, Object, Invalid }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reject { Invalid, NameControl, NameLength, Place }

#[derive(Debug, PartialEq)]
pub struct NameRange {
    pub start: usize,
    pub end: usize,
}

pub struct ImportItem {
    pub slot: Slot,
    pub id: String,
    pub path: String,
    pub absolute: bool,
}

pub struct FolderItem {
    pub slot: Slot,
    pub path: String,
    pub absolute: bool,
}

pub fn digit(c: u8) -> bool { return c >= 48 && c <= 57; }

pub fn lower_hex(c: u8) -> bool { return digit(c) || (c >= 97 && c <= 102); }

pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}

pub fn id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    let bytes = s.as_bytes();
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i, bytes[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn sha256_ok(s: &str) -> bool {
    if s.len() != 64 { return false; }
    let bytes = s.as_bytes();
    let mut i: usize = 0;
    while i < 64 {
        if !lower_hex(bytes[i]) { return false; }
        i = i + 1;
    }
    return true;
}

fn width(c: u8) -> usize {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

pub fn utf16_fits(s: &str, max: usize) -> bool {
    let n: usize = s.len();
    if n <= max { return true; }
    let bytes = s.as_bytes();
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let w: usize = width(bytes[i]);
        if w > max - units { return false; }
        units = units + w;
        i = i + 1;
    }
    return true;
}

fn space_at(text: &str, k: usize, hi: usize) -> usize {
    let c: u8 = text.as_bytes()[k];
    if c == 32 || (c >= 9 && c <= 13) { return 1; }
    if c == 194 && hi - k >= 2 && text.as_bytes()[k + 1] == 160 { return 2; }
    if hi - k >= 3 {
        let d: u8 = text.as_bytes()[k + 1];
        let e: u8 = text.as_bytes()[k + 2];
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((e >= 128 && e <= 138) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        { return 3; }
    }
    return 0;
}

pub fn path_max() -> usize { return 8192; }
pub fn project_folder_limit() -> usize { return 8; }

fn control_at(text: &str, k: usize, hi: usize) -> bool {
    let bytes = text.as_bytes();
    let c: u8 = bytes[k];
    return c < 32 || c == 127
        || (c == 194 && hi - k >= 2 && bytes[k + 1] >= 128 && bytes[k + 1] <= 159)
        || (c == 226 && hi - k >= 3 && bytes[k + 1] == 128
            && (bytes[k + 2] == 168 || bytes[k + 2] == 169));
}

pub fn folder_name(text: &str, is_string: bool) -> Result<NameRange, Reject> {
    if !is_string { return Err(Reject::NameControl); }
    let hi: usize = text.len();
    let bytes = text.as_bytes();
    if hi == 1 && bytes[0] >= 33 && bytes[0] <= 126 {
        return Ok(NameRange { start: 0, end: 1 });
    }
    let mut k: usize = 0;
    let mut start: usize = 0;
    let mut end: usize = 0;
    let mut units: usize = 0;
    let mut trimmed: usize = 0;
    while k < hi {
        if control_at(text, k, hi) { return Err(Reject::NameControl); }
        let step: usize = space_at(text, k, hi);
        if step > 0 {
            k = k + step;
            if end == 0 { start = k; }
            if end != 0 && units <= 60 { units = units + 1; }
        } else {
            let c: u8 = bytes[k];
            if units <= 60 && (c < 128 || c >= 192) { units = units + 1; }
            if units <= 60 && c >= 240 { units = units + 1; }
            k = k + 1;
            end = k;
            trimmed = units;
        }
    }
    if trimmed == 0 || trimmed > 60 { return Err(Reject::NameLength); }
    return Ok(NameRange { start: start, end: end });
}

fn path_text(path: &str, is_string: bool) -> bool {
    return is_string && utf16_fits(path, path_max());
}

fn absolute_path(path: &str, is_string: bool, is_absolute: bool) -> bool {
    return is_absolute && path_text(path, is_string);
}

pub fn status_path_ok(path: &str, is_absolute: bool) -> bool {
    let hi: usize = path.len();
    if hi == 0 || !absolute_path(path, true, is_absolute) { return false; }
    let bytes = path.as_bytes();
    let mut k: usize = 0;
    while k < hi {
        if bytes[k] == 0 { return false; }
        k = k + 1;
    }
    return true;
}

pub fn place_check(kind: PlaceKind, path: &str, is_string: bool, is_absolute: bool, trust: OptFlag) -> Result<(), Reject> {
    if kind == PlaceKind::New { return Ok(()); }
    if kind == PlaceKind::Object && absolute_path(path, is_string, is_absolute) && trust != OptFlag::Invalid { return Ok(()); }
    return Err(Reject::Place);
}

pub fn create_session_folder(text: &str, is_string: bool, kind: PlaceKind, path: &str, path_string: bool, is_absolute: bool, trust: OptFlag) -> Result<NameRange, Reject> {
    if kind != PlaceKind::Absent {
        match place_check(kind, path, path_string, is_absolute, trust) {
            Ok(()) => {}
            Err(_) => { return Err(Reject::Place); }
        }
    }
    return folder_name(text, is_string);
}

pub fn set_session_folder_path(id: &str, kind: PlaceKind, path: &str, is_string: bool, is_absolute: bool, trust: OptFlag) -> Result<(), Reject> {
    if !id_ok(id) { return Err(Reject::Invalid); }
    return place_check(kind, path, is_string, is_absolute, trust);
}

pub fn rename_session_folder(id: &str, text: &str, is_string: bool) -> Result<NameRange, Reject> {
    if !id_ok(id) { return Err(Reject::Invalid); }
    return folder_name(text, is_string);
}

pub fn reorder_session_folders(is_array: bool, ids: &[String]) -> bool {
    let n: usize = ids.len();
    if !is_array || n > 1000 { return false; }
    let mut i: usize = 0;
    while i < n {
        if !id_ok(&ids[i]) { return false; }
        i = i + 1;
    }
    return true;
}

// A hole is skipped, as Array.prototype.every does.
pub fn map_imported_folders(is_array: bool, trust_boolean: bool, items: &[ImportItem]) -> bool {
    let n: usize = items.len();
    if !is_array || !trust_boolean || n > 100 { return false; }
    let mut i: usize = 0;
    while i < n {
        let it: &ImportItem = &items[i];
        match it.slot {
            Slot::Hole => {}
            Slot::Object => {
                if !id_ok(&it.id) || !absolute_path(&it.path, true, it.absolute) { return false; }
            }
            Slot::NotObject => { return false; }
            Slot::Create => { return false; }
        }
        i = i + 1;
    }
    return true;
}

pub fn set_project_folders(id: &str, is_array: bool, items: &[FolderItem]) -> bool {
    let n: usize = items.len();
    if !id_ok(id) || !is_array || n > project_folder_limit() { return false; }
    let mut i: usize = 0;
    while i < n {
        let it: &FolderItem = &items[i];
        match it.slot {
            Slot::Hole => {}
            Slot::Object => {
                if !absolute_path(&it.path, true, it.absolute) { return false; }
            }
            Slot::NotObject => { return false; }
            Slot::Create => { return false; }
        }
        i = i + 1;
    }
    return true;
}

pub fn nullable_id_ok(kind: OptValue, id: &str) -> bool {
    return kind == OptValue::Null || (kind == OptValue::Value && id_ok(id));
}

fn true_only(flag: OptFlag) -> bool {
    return flag == OptFlag::Absent || flag == OptFlag::True;
}

pub fn relocate_flags_ok(trust: OptFlag, broad: OptFlag, dry_run: OptFlag) -> bool {
    return true_only(trust) && true_only(broad) && true_only(dry_run);
}

fn optional_string(kind: OptValue) -> bool {
    return kind == OptValue::Absent || kind == OptValue::Value;
}

fn optional_path(kind: OptValue, path: &str, is_absolute: bool) -> bool {
    return kind == OptValue::Absent || (kind == OptValue::Value && absolute_path(path, true, is_absolute));
}

pub fn relocate_project(id: &str, path: &str, is_string: bool, is_absolute: bool, expect: OptValue, plan: OptValue, trust: OptFlag, broad: OptFlag, dry_run: OptFlag) -> bool {
    if !id_ok(id) || !absolute_path(path, is_string, is_absolute) || !optional_string(expect) || !optional_string(plan) { return false; }
    return relocate_flags_ok(trust, broad, dry_run);
}

pub fn rename_project(id: &str, name: &str, is_string: bool, expect: OptValue, plan: OptValue, dry_run: OptFlag) -> bool {
    if !id_ok(id) || !path_text(name, is_string) || !optional_string(expect) || !optional_string(plan) { return false; }
    return true_only(dry_run);
}

pub fn relocate_session(session: &str, path_kind: OptValue, path: &str, is_absolute: bool, no_folder: OptFlag, expect_kind: OptValue, expect: &str, expect_absolute: bool, project_kind: OptValue, project: &str, undo_kind: OptValue, undo: &str) -> bool {
    if !id_ok(session) || !optional_path(path_kind, path, is_absolute)
        || !true_only(no_folder) || !optional_path(expect_kind, expect, expect_absolute)
        || (project_kind != OptValue::Absent && !nullable_id_ok(project_kind, project))
        || (undo_kind != OptValue::Absent && (undo_kind != OptValue::Value || !id_ok(undo))) { return false; }
    return no_folder == OptFlag::True || path_kind != OptValue::Absent;
}

pub fn move_session_folder(session: &str, kind: OptValue, id: &str) -> bool {
    return id_ok(session) && nullable_id_ok(kind, id);
}

pub fn set_session_project(session: &str, kind: OptValue, id: &str) -> bool {
    return id_ok(session) && nullable_id_ok(kind, id);
}

pub fn add_project(path: &str, is_string: bool, is_absolute: bool, trust: OptFlag) -> bool {
    return absolute_path(path, is_string, is_absolute) && trust != OptFlag::Invalid;
}

pub fn set_folder_root(path: &str, is_string: bool, is_absolute: bool) -> bool {
    return absolute_path(path, is_string, is_absolute);
}

pub fn inspect_folder_scope(path: &str, is_string: bool, is_absolute: bool) -> bool {
    return absolute_path(path, is_string, is_absolute);
}

pub fn folder_status(path: &str, is_string: bool, is_absolute: bool) -> bool {
    return is_string && status_path_ok(path, is_absolute);
}

pub fn set_workspace(path: &str, is_string: bool) -> bool {
    return path_text(path, is_string);
}

pub fn remove_session_folder(id: &str) -> bool {
    return id_ok(id);
}

pub fn remove_project(id: &str) -> bool {
    return id_ok(id);
}

pub fn inspect_imported_folders() -> bool { return true; }

pub fn list_chat_folder_projects() -> bool { return true; }
