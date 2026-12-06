// Byte predicates follow bench/l3/viewinput.
pub fn digit(c: u8) -> bool { c >= 48 && c <= 57 }
pub fn lower_hex(c: u8) -> bool { digit(c) || (c >= 97 && c <= 102) }
pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    lower_hex(c) || (c >= 65 && c <= 70)
}

pub fn id_ok(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 36 { return false; }
    let mut i = 0;
    while i < 36 {
        if !id_byte(i, bytes[i]) { return false; }
        i += 1;
    }
    true
}

fn width(c: u8) -> usize {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    1
}

pub fn utf16_fits(s: &str, max: i64) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() as i64 <= max { return true; }
    if max < 0 { return false; }
    let max = max as usize;
    let mut units = 0;
    let mut i = 0;
    while i < bytes.len() {
        let w = width(bytes[i]);
        if w > max - units { return false; }
        units += w;
        i += 1;
    }
    true
}

pub fn ref_byte(i: usize, c: u8) -> bool {
    lower_hex(c) || (c >= 65 && c <= 70) || (i > 0 && c == 45)
}

pub fn schedule_ref_ok(s: &str) -> bool {
    // Every full identifier also matches the second arm of the Lair union.
    let bytes = s.as_bytes();
    let n = bytes.len();
    if n < 8 || n > 36 { return false; }
    let mut i = 0;
    while i < n {
        if !ref_byte(i, bytes[i]) { return false; }
        i += 1;
    }
    true
}

pub fn action_code(s: &str) -> i64 {
    if s == "pause" { return 1; }
    if s == "resume" { return 2; }
    if s == "run" { return 3; }
    if s == "delete" { return 4; }
    if s == "seen" { return 5; }
    0
}

// schedules.ts:21,92–93,97,101,104,109,111,114,118,123.
pub fn text_max(field: i64) -> i64 {
    if field == 1 { return 300; } // event key
    if field == 2 { return 2200; } // precheck command + 200
    if field == 3 || field == 8 { return 200; } // session, name/label/ref
    if field == 4 { return 4200; } // value + 200
    if field == 5 { return 100; } // shot name
    if field == 6 || field == 9 { return 64; } // need name, exportedAt
    if field == 7 { return 4000; } // wait answer value
    -1
}

pub fn text_ok(field: i64, s: &str, nonempty: bool) -> bool {
    (!nonempty || !s.is_empty()) && utf16_fits(s, text_max(field))
}

// Field state: 0 absent, 1 null, 2 expected type, 3 wrong type.
pub fn optional_ok(state: i64, valid: bool) -> bool { state == 0 || (state == 2 && valid) }
pub fn nullable_ok(state: i64, valid: bool) -> bool { state == 1 || (state == 2 && valid) }
pub fn keep(state: i64) -> i64 { if state == 0 { return 0; } 1 }

pub fn offset_ok(present: bool, integer: bool, value: i64) -> bool {
    !present || (integer && value >= 0)
}

pub fn schedule_save_verdict(request: bool, id: bool, form: bool, command: bool, schedule: bool) -> bool {
    request && id && form && command && schedule
}
pub fn schedule_link_verdict(id: bool, chat: bool) -> bool { id && chat }
pub fn schedule_precheck_verdict(id: bool) -> bool { id }
pub fn schedule_log_verdict(id: bool, offset: bool) -> bool { id && offset }
pub fn schedule_action_verdict(id: bool, action: i64, request: bool, event: bool) -> bool {
    id && action >= 1 && action <= 5 && request && event
}
pub fn schedule_list_verdict() -> bool { true }
pub fn schedule_finish_verdict(id: bool, note: bool) -> bool { id && note }

pub fn deliver_verdict(object: bool, session: bool, prefix: bool) -> bool { object && session && prefix }
pub fn chain_verdict(object: bool, depth: bool, root: bool, hour: bool) -> bool {
    object && depth && root && hour
}
pub fn settings_verdict(object: bool, command: bool, idle: bool, retry: bool, delay: bool,
                        daily: bool, deliver: bool, chain: bool) -> bool {
    object && command && idle && retry && delay && daily && deliver && chain
}
pub fn settings_keep(state: i64) -> i64 {
    if state == 1 { return 1; }
    if state == 2 { return 2; }
    0
}
pub fn dry_run_get_verdict(id: bool, run: bool) -> bool { id && run }
pub fn shot_get_verdict(id: bool, name: bool) -> bool { id && name }
pub fn retry_verdict(id: bool, event: bool) -> bool { id && event }
pub fn wait_field_verdict(key: bool, value: bool) -> bool { key && value }
pub fn wait_answer_verdict(id: bool, event: bool, record: bool, count: i64, entries: bool) -> bool {
    id && event && record && count >= 0 && count <= 20 && entries
}

pub fn transfer_count(count: i64) -> bool { count >= 1 && count <= 100 }
pub struct IdRows {
    ids: Vec<String>,
}

pub fn id_rows_new(ids: Vec<String>) -> IdRows {
    IdRows { ids }
}

pub fn export_verdict(array: bool, strings: bool, rows: &IdRows) -> bool {
    let ids = &rows.ids;
    let n = ids.len();
    if !array || !strings || !transfer_count(n as i64) { return false; }
    let mut i = 0;
    while i < n {
        if !id_ok(&ids[i]) { return false; }
        i += 1;
    }
    true
}

pub fn need_verdict(object: bool, name: bool, label: bool) -> bool { object && name && label }
pub fn needs_verdict(array: bool, count: i64, entries: bool) -> bool {
    array && count >= 0 && count <= 20 && entries
}
pub fn export_deliver_verdict(object: bool, prefix: bool) -> bool { object && prefix }
pub fn export_action_verdict(object: bool, command: bool, idle: bool, retry: bool, delay: bool,
                             daily: bool, deliver: bool, chain: bool) -> bool {
    object && command && idle && retry && delay && daily && deliver && chain
}
pub fn export_item_verdict(object: bool, reference: bool, name: bool, definition: bool,
                           action: bool, needs: bool) -> bool {
    object && reference && name && definition && action && needs
}
pub fn bundle_header_verdict(object: bool, format: &str, integer: bool, version: i64,
                             exported_at: bool) -> bool {
    object && format == "lair-task-export" && integer && version == 1 && exported_at
}
pub fn import_verdict(header: bool, array: bool, count: i64, entries: bool) -> bool {
    header && array && transfer_count(count) && entries
}
pub fn import_item_index(tasks: bool, numeric: bool, index: i64) -> i64 {
    if tasks && numeric && index >= 0 && index < 4294967295 { return index + 1; }
    0
}

// Codes 1..14 match the order of task readers in SCHEDULES_INPUTS.
pub fn task_verdict(kind: i64, id: bool, details: bool) -> bool {
    if kind == 12 || kind == 13 { return details; }
    if !id { return false; }
    if kind == 1 || kind == 3 || kind == 4 || kind == 5 || kind == 8 || kind == 9 || kind == 14 {
        return true;
    }
    if kind == 2 || kind == 6 || kind == 7 || kind == 10 || kind == 11 { return details; }
    false
}
