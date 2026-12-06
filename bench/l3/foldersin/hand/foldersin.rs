// Shared validators copied from ../viewinput.
fn str_len(s: &str) -> i64 { s.len() as i64 }

fn byte(s: &str, i: usize) -> i64 { s.as_bytes()[i] as i64 }

pub fn digit(c: i64) -> bool { return c >= 48 && c <= 57; }

pub fn lower_hex(c: i64) -> bool { return digit(c) || (c >= 97 && c <= 102); }

pub fn id_byte(i: i64, c: i64) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}

pub fn id_ok(s: &str) -> bool {
    if str_len(s) != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i as i64, byte(s, i)) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn sha256_ok(s: &str) -> bool {
    if str_len(s) != 64 { return false; }
    let mut i: usize = 0;
    while i < 64 {
        if !lower_hex(byte(s, i)) { return false; }
        i = i + 1;
    }
    return true;
}


fn width(c: i64) -> i64 {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

pub fn utf16_fits(s: &str, max: i64) -> bool {
    let n: i64 = str_len(s);
    if n <= max { return true; }
    if max < 0 { return false; }
    let mut units: i64 = 0;
    let mut i: usize = 0;
    while i < n as usize {
        let w: i64 = width(byte(s, i));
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

pub struct NameVerdict {
    pub code: i64,
    pub start: usize,
    pub end: usize,
}

pub fn path_max() -> i64 { return 8192; }
pub fn project_folder_limit() -> usize { return 8; }

fn control_at(text: &str, k: usize, hi: usize) -> bool {
    let bytes = text.as_bytes();
    let c: u8 = bytes[k];
    return c < 32 || c == 127
        || (c == 194 && hi - k >= 2 && bytes[k + 1] >= 128 && bytes[k + 1] <= 159)
        || (c == 226 && hi - k >= 3 && bytes[k + 1] == 128
            && (bytes[k + 2] == 168 || bytes[k + 2] == 169));
}

pub fn folder_name_code(text: &str, is_string: bool) -> NameVerdict {
    if !is_string { return NameVerdict { code: -1, start: 0, end: 0 }; }
    let hi: usize = text.len();
    let bytes = text.as_bytes();
    if hi == 1 && bytes[0] >= 33 && bytes[0] <= 126 {
        return NameVerdict { code: 1, start: 0, end: 1 };
    }
    let mut k: usize = 0;
    let mut start: usize = 0;
    let mut end: usize = 0;
    let mut units: usize = 0;
    let mut trimmed: usize = 0;
    while k < hi {
        if control_at(text, k, hi) { return NameVerdict { code: -1, start: 0, end: 0 }; }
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
    if trimmed == 0 || trimmed > 60 { return NameVerdict { code: -2, start: 0, end: 0 }; }
    return NameVerdict { code: 1, start: start, end: end };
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

// Place kind: 0 absent, 1 new, 2 object, 3 other.
// Boolean flag: 0 absent, 1 false, 2 true, 3 other.
pub fn place_code(kind: i64, path: &str, is_string: bool, is_absolute: bool, trust: i64) -> i64 {
    if kind == 1 { return 1; }
    if kind == 2 && absolute_path(path, is_string, is_absolute) && trust >= 0 && trust <= 2 { return 2; }
    return -3;
}

pub fn create_session_folder_verdict(text: &str, is_string: bool, kind: i64, path: &str, path_string: bool, is_absolute: bool, trust: i64) -> NameVerdict {
    if kind != 0 && place_code(kind, path, path_string, is_absolute, trust) < 0 {
        return NameVerdict { code: -3, start: 0, end: 0 };
    }
    return folder_name_code(text, is_string);
}

pub fn set_session_folder_path_verdict(id: &str, kind: i64, path: &str, is_string: bool, is_absolute: bool, trust: i64) -> i64 {
    if !id_ok(id) { return 0; }
    if place_code(kind, path, is_string, is_absolute, trust) < 0 { return -3; }
    return 1;
}

pub fn rename_session_folder_verdict(id: &str, text: &str, is_string: bool) -> NameVerdict {
    if !id_ok(id) { return NameVerdict { code: 0, start: 0, end: 0 }; }
    return folder_name_code(text, is_string);
}

pub fn reorder_session_folders_verdict(is_array: bool, ids: &[String]) -> i64 {
    let n: usize = ids.len();
    if !is_array || n > 1000 { return 0; }
    let mut i: usize = 0;
    while i < n {
        if !id_ok(&ids[i]) { return 0; }
        i = i + 1;
    }
    return 1;
}

// Parallel host columns. 0 denotes an every()-skipped hole, 1 a
// present object, 2 a non-object, and 3 an object with a create value.
pub fn map_imported_folders_verdict(is_array: bool, trust_boolean: bool, ids: &[String], paths: &[String], facts: &[i64], absolute: &[i64]) -> i64 {
    let n: usize = ids.len();
    if !is_array || !trust_boolean || n > 100 || paths.len() != n || facts.len() != n || absolute.len() != n { return 0; }
    let mut i: usize = 0;
    while i < n {
        if facts[i] != 0 && (facts[i] != 1 || !id_ok(&ids[i]) || !absolute_path(&paths[i], true, absolute[i] == 1)) { return 0; }
        i = i + 1;
    }
    return 1;
}

pub fn set_project_folders_verdict(id: &str, is_array: bool, paths: &[String], facts: &[i64]) -> i64 {
    let n: usize = paths.len();
    if !id_ok(id) || !is_array || n > project_folder_limit() || facts.len() != n { return 0; }
    let mut i: usize = 0;
    while i < n {
        if facts[i] != 0 && (facts[i] != 1 || !absolute_path(&paths[i], true, true)) { return 0; }
        i = i + 1;
    }
    return 1;
}

// Optional value: 0 absent, 1 null, 2 value of expected type, 3 other.
pub fn nullable_id_code(kind: i64, id: &str) -> i64 {
    if kind == 0 || kind == 1 { return kind; }
    if kind == 2 && id_ok(id) { return 2; }
    return -1;
}

pub fn relocate_flags_ok(trust: i64, broad: i64, dry_run: i64) -> bool {
    return (trust == 0 || trust == 2) && (broad == 0 || broad == 2) && (dry_run == 0 || dry_run == 2);
}

fn optional_string(kind: i64) -> bool {
    return kind == 0 || kind == 2;
}

fn optional_path(kind: i64, path: &str, is_absolute: bool) -> bool {
    return kind == 0 || (kind == 2 && absolute_path(path, true, is_absolute));
}

pub fn relocate_project_verdict(id: &str, path: &str, is_string: bool, is_absolute: bool, expect: i64, plan: i64, trust: i64, broad: i64, dry_run: i64) -> i64 {
    if !id_ok(id) || !absolute_path(path, is_string, is_absolute) || !optional_string(expect) || !optional_string(plan) { return 0; }
    if !relocate_flags_ok(trust, broad, dry_run) { return 0; }
    return 1;
}

pub fn rename_project_verdict(id: &str, name: &str, is_string: bool, expect: i64, plan: i64, dry_run: i64) -> i64 {
    if !id_ok(id) || !path_text(name, is_string) || !optional_string(expect) || !optional_string(plan) { return 0; }
    if dry_run != 0 && dry_run != 2 { return 0; }
    return 1;
}

pub fn relocate_session_verdict(session: &str, path_kind: i64, path: &str, is_absolute: bool, no_folder: i64, expect_kind: i64, expect: &str, expect_absolute: bool, project_kind: i64, project: &str, undo_kind: i64, undo: &str) -> i64 {
    if !id_ok(session) || !optional_path(path_kind, path, is_absolute)
        || (no_folder != 0 && no_folder != 2) || !optional_path(expect_kind, expect, expect_absolute)
        || nullable_id_code(project_kind, project) < 0 || (undo_kind != 0 && (undo_kind != 2 || !id_ok(undo))) { return 0; }
    if no_folder != 2 && path_kind == 0 { return 0; }
    return 1;
}

pub fn move_session_folder_verdict(session: &str, kind: i64, id: &str) -> i64 {
    if id_ok(session) && nullable_id_code(kind, id) > 0 { return 1; }
    return 0;
}

pub fn set_session_project_verdict(session: &str, kind: i64, id: &str) -> i64 {
    if id_ok(session) && nullable_id_code(kind, id) > 0 { return 1; }
    return 0;
}

pub fn add_project_verdict(path: &str, is_string: bool, is_absolute: bool, trust: i64) -> i64 {
    if absolute_path(path, is_string, is_absolute) && trust >= 0 && trust <= 2 { return 1; }
    return 0;
}

pub fn set_folder_root_verdict(path: &str, is_string: bool, is_absolute: bool) -> i64 {
    if absolute_path(path, is_string, is_absolute) { return 1; }
    return 0;
}

pub fn inspect_folder_scope_verdict(path: &str, is_string: bool, is_absolute: bool) -> i64 {
    if absolute_path(path, is_string, is_absolute) { return 1; }
    return 0;
}

pub fn folder_status_verdict(path: &str, is_string: bool, is_absolute: bool) -> i64 {
    if is_string && status_path_ok(path, is_absolute) { return 1; }
    return 0;
}

pub fn set_workspace_verdict(path: &str, is_string: bool) -> i64 {
    if path_text(path, is_string) { return 1; }
    return 0;
}

pub fn remove_session_folder_verdict(id: &str) -> i64 {
    if id_ok(id) { return 1; }
    return 0;
}

pub fn remove_project_verdict(id: &str) -> i64 {
    if id_ok(id) { return 1; }
    return 0;
}

pub fn inspect_imported_folders_verdict() -> i64 { return 1; }

pub fn list_chat_folder_projects_verdict() -> i64 { return 1; }
