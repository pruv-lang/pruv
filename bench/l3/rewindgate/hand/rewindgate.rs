pub fn text_max() -> i64 { return 50000; }
pub fn file_path_max() -> i64 { return 4096; }
pub fn array_max() -> i64 { return 5000; }
pub fn ids_max() -> i64 { return 100; }
pub fn reason_max() -> i64 { return 500; }

fn lower_hex(c: i64) -> bool {
    return (48 <= c && c <= 57) || (97 <= c && c <= 102);
}

pub fn identifier_ok(s: &str) -> bool {
    if (s.len() as i64) != 36 { return false; }
    let mut i: i64 = 0;
    while i < (s.len() as i64) {
        let c: i64 = (s.as_bytes()[i as usize] as i64);
        if i == 8 || i == 13 || i == 18 || i == 23 {
            if c != 45 { return false; }
        } else if !(lower_hex(c) || (65 <= c && c <= 70)) {
            return false;
        }
        i = i + 1;
    }
    return true;
}

pub fn request_number_ok(s: &str) -> bool {
    if (s.len() as i64) < 8 || (s.len() as i64) > 200 { return false; }
    let mut i: i64 = 0;
    while i < (s.len() as i64) {
        let c: i64 = (s.as_bytes()[i as usize] as i64);
        if !((48 <= c && c <= 57) || (65 <= c && c <= 90) || (97 <= c && c <= 122)
            || c == 46 || c == 95 || c == 45) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn sha256_ok(s: &str) -> bool {
    if (s.len() as i64) != 64 { return false; }
    let mut i: i64 = 0;
    while i < (s.len() as i64) {
        if !lower_hex((s.as_bytes()[i as usize] as i64)) { return false; }
        i = i + 1;
    }
    return true;
}

fn unit_size(c: i64) -> i64 {
    if 128 <= c && c <= 191 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

pub fn overwrite_path_ok(s: &str) -> bool {
    if (s.len() as i64) == 0 { return false; }
    let mut units: i64 = 0;
    let mut i: i64 = 0;
    while i < (s.len() as i64) {
        let c: i64 = (s.as_bytes()[i as usize] as i64);
        if c == 0 { return false; }
        units = units + unit_size(c);
        if units > file_path_max() { return false; }
        i = i + 1;
    }
    return true;
}

pub fn trashed_path_ok(s: &str) -> bool {
    let mut units: i64 = 0;
    let mut i: i64 = 0;
    while i < (s.len() as i64) {
        let c: i64 = (s.as_bytes()[i as usize] as i64);
        units = units + unit_size(c);
        if units > file_path_max() { return false; }
        i = i + 1;
    }
    return true;
}

pub fn overwrite_ok(items: &Vec<String>) -> bool {
    if (items.len() as i64) > array_max() { return false; }
    let mut i: i64 = 0;
    while i < (items.len() as i64) {
        if !overwrite_path_ok(&items[i as usize]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn trashed_paths_ok(items: &Vec<String>) -> bool {
    if (items.len() as i64) > array_max() { return false; }
    let mut i: i64 = 0;
    while i < (items.len() as i64) {
        if !trashed_path_ok(&items[i as usize]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn attachment_ids_ok(items: &Vec<String>) -> bool {
    let mut i: i64 = 0;
    while i < (items.len() as i64) {
        if !identifier_ok(&items[i as usize]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn branch_input_code(
    kind: i64, input_state: i64, text_state: i64, text_units: i64,
    attachments_state: i64, send_state: i64, allow_missing_state: i64, check_state: i64,
    send_text_state: i64, send_text_units: i64, extra_state: i64, extra_units: i64,
    ids_state: i64, attachment_count: i64, ids_all_valid: bool, approve_plan_state: i64
) -> i64 {
    if input_state == 0 { return 0; }
    if input_state != 1 { return 1; }
    if text_state != 0 && (text_state != 1 || text_units > text_max()) { return 2; }
    if attachments_state != 0 && attachments_state != 1 { return 3; }
    if send_state == 0 { return 0; }
    if (kind != 1 && kind != 2 && kind != 3) || text_state != 0 || attachments_state != 0 { return 4; }
    if send_state != 1 { return 5; }
    if allow_missing_state != 0 && allow_missing_state != 1 { return 6; }
    if check_state != 0 && check_state != 1 { return 7; }
    if send_text_state != 0 && (send_text_state != 1 || send_text_units > text_max()) { return 8; }
    if extra_state != 0 && (extra_state != 1 || extra_units > text_max()) { return 9; }
    if ids_state != 0 && (ids_state != 1 || attachment_count > ids_max() || !ids_all_valid) { return 10; }
    if approve_plan_state != 0 && approve_plan_state != 1 { return 11; }
    if (kind == 2 || kind == 3) && (send_text_state != 0 || extra_state != 0 || ids_state != 0) { return 12; }
    return 0;
}

pub fn branch_create_ok(
    session_id: &str, at_turn_id: &str, kind: i64, request_id: &str, start_op_state: i64,
    start_op: &str, engine_state: i64, model_state: i64, effort_state: i64, whole_state: i64,
    input_present: bool, input_code: i64
) -> bool {
    if !identifier_ok(session_id) || !identifier_ok(at_turn_id) || kind < 0 || kind > 3
        || !request_number_ok(request_id) { return false; }
    if start_op_state != 0 && (start_op_state != 1 || !identifier_ok(start_op)) { return false; }
    if engine_state == 2 || model_state == 2 || effort_state == 2 || whole_state == 3 { return false; }
    if input_code != 0 { return false; }
    if kind != 3 && (engine_state != 0 || model_state != 0 || effort_state != 0) { return false; }
    return whole_state != 2 || (kind == 0 && !input_present && start_op_state == 0);
}

pub fn restore_plan_pick(has_turn: bool, has_op: bool, has_apply: bool) -> i64 {
    if has_turn && !has_op && !has_apply { return 1; }
    if !has_turn && has_op && !has_apply { return 2; }
    if !has_turn && !has_op && has_apply { return 3; }
    return 0;
}

pub fn restore_plan_ok(
    session_id: &str, has_turn: bool, turn: &str, has_op: bool, op: &str, has_apply: bool, apply: &str
) -> i64 {
    if !identifier_ok(session_id) || (has_turn && !identifier_ok(turn))
        || (has_op && !identifier_ok(op)) || (has_apply && !identifier_ok(apply)) { return 0; }
    return restore_plan_pick(has_turn, has_op, has_apply);
}

pub fn restore_input_ok(request_id: &str, plan_hash: &str, overwrite_is_array: bool, overwrite: &Vec<String>) -> bool {
    return request_number_ok(request_id) && sha256_ok(plan_hash) && overwrite_is_array && overwrite_ok(overwrite);
}

pub fn restore_run_ok(
    session_id: &str, turn_id: &str, apply_state: i64, request_id: &str, plan_hash: &str,
    overwrite_is_array: bool, overwrite: &Vec<String>
) -> bool {
    return identifier_ok(session_id) && identifier_ok(turn_id) && (apply_state == 0 || apply_state == 1)
        && restore_input_ok(request_id, plan_hash, overwrite_is_array, overwrite);
}

pub fn restore_undo_ok(
    session_id: &str, op_id: &str, request_id: &str, plan_hash: &str, overwrite_is_array: bool, overwrite: &Vec<String>
) -> bool {
    return identifier_ok(session_id) && identifier_ok(op_id)
        && restore_input_ok(request_id, plan_hash, overwrite_is_array, overwrite);
}

pub fn restore_trashed_head_ok(op_id: &str, results_is_array: bool, count: i64) -> bool {
    return identifier_ok(op_id) && results_is_array && count <= array_max();
}

pub fn trashed_item_ok(path: &str, trashed_is_bool: bool, unknown_state: i64, reason_state: i64) -> bool {
    return trashed_path_ok(path) && trashed_is_bool && (unknown_state == 0 || unknown_state == 1)
        && (reason_state == 0 || reason_state == 1);
}

pub fn trashed_keep(trashed: bool, unknown: bool) -> bool {
    return unknown && !trashed;
}

pub fn reason_cut(s: &str) -> i64 {
    let mut units: i64 = 0;
    let mut i: i64 = 0;
    while i < (s.len() as i64) {
        let size: i64 = unit_size((s.as_bytes()[i as usize] as i64));
        if units + size > reason_max() { return i; }
        units = units + size;
        i = i + 1;
    }
    return i;
}
