pub fn path_max() -> usize { return 4096; }
pub fn name_max() -> usize { return 255; }
pub fn id_max() -> usize { return 128; }
pub fn host_max() -> usize { return 253; }
pub fn user_max() -> usize { return 100; }
pub fn search_max() -> usize { return 2000; }
pub fn write_max() -> usize { return 2097152; }
pub fn urls_max() -> usize { return 32; }
pub fn stage_files_max() -> usize { return 2000; }
pub fn stage_all_max() -> usize { return 5000; }
pub fn path_kind() -> usize { return 0; }
pub fn url_kind() -> usize { return 1; }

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

pub fn count_ok(is_int: bool, n: i64) -> bool {
    return is_int && 1 <= n && n <= 2147483647;
}

fn is_hex(b: u8) -> bool {
    (48 <= b && b <= 57) || (65 <= b && b <= 70) || (97 <= b && b <= 102)
}

fn uuid_byte(b: u8, i: usize) -> bool {
    let dash = i == 8 || i == 13 || i == 18 || i == 23;
    (dash && b == 45) || (!dash && is_hex(b))
}

pub fn id_ok(s: &str) -> bool {
    if s.len() != 36 {
        return false;
    }
    let mut i: usize = 0;
    while i < s.len() {
        if !uuid_byte(s.as_bytes()[i], i) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn list_ok(items: &[String], kind: usize, min: usize, max: usize) -> bool {
    if items.len() < min || items.len() > max { return false; }
    let mut i: usize = 0;
    while i < items.len() {
        if !text_ok(&items[i], path_max(), false, kind == url_kind()) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn entries_ok(paths: &[String], versions: &[String], max: usize) -> bool {
    if paths.len() != versions.len() || paths.len() > max { return false; }
    let mut i: usize = 0;
    while i < paths.len() {
        if !text_ok(&paths[i], path_max(), false, false) || !version_or_empty_ok(&versions[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn folder_only_verdict(folder_is_str: bool, folder: &str) -> i64 {
    if !(folder_is_str && text_ok(folder, path_max(), false, false)) { return 0; }
    return 1;
}

pub fn folder_and_path_verdict(folder_is_str: bool, folder: &str, path_is_str: bool, path: &str) -> i64 {
    if !(folder_only_verdict(folder_is_str, folder) == 1 && path_is_str && text_ok(path, path_max(), false, false)) { return 0; }
    return 1;
}

pub fn generated_verdict(is_save: bool, session_id_is_str: bool, session_id: &str, turn_id_is_str: bool, turn_id: &str, path_is_str: bool, path: &str, target_session_id_is_str: bool, target_session_id: &str) -> i64 {
    if !(session_id_is_str && id_ok(session_id) && turn_id_is_str && id_ok(turn_id) && path_is_str && text_ok(path, path_max(), false, false)) { return 0; }
    if is_save { return 1; }
    if !(target_session_id_is_str && id_ok(target_session_id)) { return 0; }
    return 2;
}

pub fn issue_number_verdict(folder_is_str: bool, folder: &str, number_is_int: bool, number: i64) -> i64 {
    if !(folder_only_verdict(folder_is_str, folder) == 1 && count_ok(number_is_int, number)) { return 0; }
    return 1;
}

pub fn file_version_verdict(folder_is_str: bool, folder: &str, path_is_str: bool, path: &str, id_is_str: bool, id: &str, base_present: bool, base_is_str: bool, base: &str) -> i64 {
    if !(folder_and_path_verdict(folder_is_str, folder, path_is_str, path) == 1 && id_is_str && text_ok(id, id_max(), false, false)) { return 0; }
    if !base_present { return 1; }
    if !(base_is_str && text_ok(base, id_max(), false, false)) { return 0; }
    return 2;
}

pub fn write_verdict(folder_is_str: bool, folder: &str, path_is_str: bool, path: &str, text_is_str: bool, text: &str, version_is_str: bool, version: &str) -> i64 {
    if !(folder_and_path_verdict(folder_is_str, folder, path_is_str, path) == 1 && text_is_str && text_units(text) <= write_max() && version_is_str && version_hex_ok(version)) { return 0; }
    return 1;
}

pub fn push_verdict(folder_is_str: bool, folder: &str, target_present: bool, target_is_object: bool, remote_is_str: bool, remote: &str, branch_is_str: bool, branch: &str, oid_is_str: bool, oid: &str, urls_is_array: bool, urls_all_str: bool, urls: &[String]) -> i64 {
    if !(folder_only_verdict(folder_is_str, folder) == 1) { return 0; }
    if !target_present { return 1; }
    if !(target_is_object && remote_is_str && text_ok(remote, name_max(), false, true) && remote.as_bytes()[0] != 45 && branch_is_str && text_ok(branch, name_max(), false, true) && oid_is_str && oid_ok(oid) && urls_is_array && urls_all_str && list_ok(urls, url_kind(), 0, urls_max())) { return 0; }
    return 2;
}

pub fn stage_all_verdict(folder_is_str: bool, folder: &str, versions_present: bool, versions_is_object: bool, values_all_str: bool, keys: &[String], values: &[String]) -> i64 {
    if !(folder_only_verdict(folder_is_str, folder) == 1) { return 0; }
    if !versions_present { return 1; }
    if !(versions_is_object && values_all_str && entries_ok(keys, values, stage_all_max())) { return 0; }
    return 2;
}

pub fn stage_files_verdict(folder_is_str: bool, folder: &str, paths_is_array: bool, paths_all_str: bool, paths: &[String], versions_present: bool, versions_is_object: bool, values_all_str: bool, keys: &[String], values: &[String]) -> i64 {
    if !(folder_only_verdict(folder_is_str, folder) == 1 && paths_is_array && paths_all_str && list_ok(paths, path_kind(), 1, stage_files_max())) { return 0; }
    if !versions_present { return 1; }
    if !(versions_is_object && values_all_str && entries_ok(keys, values, stage_files_max())) { return 0; }
    return 2;
}
