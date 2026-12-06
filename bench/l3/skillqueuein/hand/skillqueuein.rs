// Lair b7af0679. UUID and UTF-16 walks from bench/l3/viewinput.
fn digit(c: u8) -> bool { return c >= 48 && c <= 57; }
fn lower_hex(c: u8) -> bool { return digit(c) || (c >= 97 && c <= 102); }
fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}
fn skill_byte(c: u8) -> bool {
    return digit(c) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 45 || c == 95;
}

fn id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i, s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn skill_id_ok(s: &str) -> bool {
    let n = s.len();
    if n == 0 || n > 64 { return false; }
    let mut i: usize = 0;
    while i < n {
        if !skill_byte(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

fn width(c: u8) -> usize {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

fn utf16_fits(s: &str, max: usize) -> bool {
    let n = s.len();
    if n <= max { return true; }
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let w: usize = width(s.as_bytes()[i]);
        if w > max - units { return false; }
        units = units + w;
        i = i + 1;
    }
    return true;
}

// src/backend/input-limits.ts:8: /^[a-f0-9-]{36}$/i
fn custom_byte(c: u8) -> bool {
    return lower_hex(c) || (c >= 65 && c <= 70) || c == 45;
}

pub fn custom_skill_id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !custom_byte(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

fn engine_allowed(engine: &str) -> bool {
    return engine == "claude" || engine == "codex";
}

// slots counts holes, which Array.every skips.
pub fn engines_list_ok(is_array: bool, slots: i64, engines: &[String]) -> bool {
    if !is_array || slots < 1 || slots > 2 { return false; }
    let mut i: usize = 0;
    while i < engines.len() {
        if !engine_allowed(&engines[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn translate_target_keep(target_object: bool, target_engine: bool, model_type: i64, model: &str, effort_type: i64, effort: &str, account_type: i64, account: &str) -> bool {
    return target_object && target_engine && model_type == 1 && (effort_type == 0 || effort_type == 1) && (account_type == 0 || account_type == 1) && utf16_fits(model, 200) && (effort_type == 0 || utf16_fits(effort, 200)) && (account_type == 0 || utf16_fits(account, 200));
}

pub fn fingerprint_keep(is_string: bool, fingerprint: &str) -> bool {
    return is_string && utf16_fits(fingerprint, 800);
}

pub fn turn_limit_ok(is_int: bool, value: i64) -> bool {
    return is_int && value >= 1 && value <= 100000;
}

pub fn through_ok(through: &str, finite_date: bool) -> bool {
    return finite_date && utf16_fits(through, 40);
}

pub fn skills_list_verdict(is_object: bool, language: i64, project_type: i64, project_id: &str, refresh: i64) -> i64 {
    if is_object && language >= 0 && language <= 2 && (project_type == 0 || (project_type == 1 && id_ok(project_id))) && refresh >= 0 && refresh <= 2 { return 1; }
    return 0;
}

pub fn skill_translate_plan_verdict(list_id: &str, language: i64, stop: i64) -> i64 {
    if skill_id_ok(list_id) && (language == 1 || language == 2) && stop >= 0 && stop <= 2 { return 1; }
    return 0;
}

pub fn skill_translate_run_verdict(list_id: &str, language: i64, stop: i64, target_object: bool, target_engine: bool, model_type: i64, model: &str, effort_type: i64, effort: &str, account_type: i64, account: &str, fingerprint_string: bool, fingerprint: &str) -> i64 {
    if !(skill_id_ok(list_id) && (language == 1 || language == 2) && stop >= 0 && stop <= 2) { return 0; }
    let mut code: i64 = 1;
    if stop == 2 { code = code + 1; }
    if translate_target_keep(target_object, target_engine, model_type, model, effort_type, effort, account_type, account) { code = code + 2; }
    if fingerprint_keep(fingerprint_string, fingerprint) { code = code + 4; }
    return code;
}

pub fn lair_custom_skills_list_verdict(is_object: bool, project_type: i64, project_id: &str, include_global: i64) -> i64 {
    if is_object && (project_type == 0 || (project_type == 1 && id_ok(project_id))) && include_global >= 0 && include_global <= 2 && (project_type == 1 || include_global == 2) { return 1; }
    return 0;
}

pub fn lair_custom_skill_register_verdict(scope: i64, project_type: i64, project_id: &str, folder_type: bool, folder: &str, is_array: bool, slots: i64, engines: &[String]) -> i64 {
    if scope >= 0 && scope <= 2 && folder_type && folder.len() > 0 && (scope == 1 || (project_type == 1 && id_ok(project_id))) && utf16_fits(folder, 4096) && engines_list_ok(is_array, slots, engines) {
        return scope + 1;
    }
    return 0;
}

pub fn lair_custom_skill_set_enabled_verdict(project_type: i64, project_id: &str, skill_id: &str, enabled_type: bool) -> i64 {
    if (project_type == 0 || (project_type == 1 && id_ok(project_id))) && custom_skill_id_ok(skill_id) && enabled_type { return 1; }
    return 0;
}

pub fn lair_custom_skill_delete_verdict(project_type: i64, project_id: &str, skill_id: &str) -> i64 {
    if (project_type == 0 || (project_type == 1 && id_ok(project_id))) && custom_skill_id_ok(skill_id) { return 1; }
    return 0;
}

pub fn skills_off_list_verdict() -> i64 {
    return 1;
}

pub fn skills_off_restore_verdict(engine_ok: bool, key: &str) -> i64 {
    if engine_ok && key.len() > 0 && utf16_fits(key, 4096) { return 1; }
    return 0;
}

pub fn skill_read_verdict(list_id: &str, skill_id: &str) -> i64 {
    if skill_id_ok(list_id) && skill_id_ok(skill_id) { return 1; }
    return 0;
}

pub fn skill_set_off_verdict(list_id: &str, skill_id: &str, engine_ok: bool, off_type: bool, language: i64) -> i64 {
    if skill_id_ok(list_id) && skill_id_ok(skill_id) && engine_ok && off_type && language >= 0 && language <= 2 { return 1; }
    return 0;
}

pub fn snapshot_verdict(is_object: bool, session_type: i64, session_id: &str, turn_present: bool, is_int: bool, value: i64, record_scope: bool) -> i64 {
    if !(is_object && (session_type == 0 || (session_type == 1 && id_ok(session_id))) && (!turn_present || turn_limit_ok(is_int, value))) { return 0; }
    if record_scope { return 2; }
    return 1;
}

pub fn queue_edit_verdict(session_id: &str, item_id: &str, text_type: bool, text: &str) -> i64 {
    if id_ok(session_id) && id_ok(item_id) && text_type && utf16_fits(text, 50000) { return 1; }
    return 0;
}

pub fn queue_cancel_verdict(session_id: &str, item_id: &str) -> i64 {
    if id_ok(session_id) && id_ok(item_id) { return 1; }
    return 0;
}

pub fn queue_send_verdict(session_id: &str, item_id: &str) -> i64 {
    if id_ok(session_id) && id_ok(item_id) { return 1; }
    return 0;
}

pub fn queue_resume_verdict(session_id: &str) -> i64 {
    if id_ok(session_id) { return 1; }
    return 0;
}

pub fn queue_clear_verdict(session_id: &str) -> i64 {
    if id_ok(session_id) { return 1; }
    return 0;
}

pub fn delete_session_verdict(session_id: &str) -> i64 {
    if id_ok(session_id) { return 1; }
    return 0;
}

pub fn undo_delete_session_verdict(session_id: &str) -> i64 {
    if id_ok(session_id) { return 1; }
    return 0;
}

pub fn mark_seen_verdict(session_id: &str, through: &str, finite_date: bool) -> i64 {
    if id_ok(session_id) && through_ok(through, finite_date) { return 1; }
    return 0;
}

pub fn mark_all_seen_verdict() -> i64 {
    return 1;
}

pub fn end_temporary_verdict(session_id: &str, stop: i64) -> i64 {
    if id_ok(session_id) && (stop == 0 || stop == 2) { return 1 + stop / 2; }
    return 0;
}
