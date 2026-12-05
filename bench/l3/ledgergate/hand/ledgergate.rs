pub fn max_safe() -> i64 {
    return 9007199254740991;
}

pub fn count_ok(v: i64) -> bool {
    return 0 <= v && v <= max_safe();
}

pub fn hex_byte(b: i64) -> bool {
    return (48 <= b && b <= 57) || (65 <= b && b <= 70) || (97 <= b && b <= 102);
}

pub fn id_byte(i: i64, b: i64) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 {
        return b == 45;
    }
    return hex_byte(b);
}

pub fn identifier_ok(v: &str) -> bool {
    if v.len() != 36 {
        return false;
    }
    let bytes = v.as_bytes();
    let mut i: i64 = 0;
    while i < 36 {
        if !id_byte(i, i64::from(bytes[i as usize])) {
            return false;
        }
        i = i + 1;
    }
    return true;
}

pub fn hash_ok(v: &str) -> bool {
    if v.len() != 64 {
        return false;
    }
    let bytes = v.as_bytes();
    let mut i: i64 = 0;
    while i < 64 {
        if !hex_byte(i64::from(bytes[i as usize])) {
            return false;
        }
        i = i + 1;
    }
    return true;
}

pub fn next_revision(rev: i64) -> i64 {
    return rev + 1;
}

pub fn save_draft_code(text_units: i64, expected: i64, current_rev: i64, same_text: bool) -> i64 {
    if text_units < 0 || text_units > 50000 || !count_ok(expected) {
        return 0;
    }
    if current_rev != expected {
        if expected < max_safe() && current_rev == expected + 1 && same_text {
            return 1;
        }
        return 2;
    }
    if current_rev == max_safe() {
        return 4;
    }
    return 3;
}

pub fn clear_if_sent(has_rev: bool, rev: i64, current_rev: i64, same_text: bool) -> i64 {
    if has_rev && current_rev == rev && same_text {
        if current_rev == max_safe() {
            return 2;
        }
        return 1;
    }
    return 0;
}

pub fn prepare_code(host_id: &str, request_id: &str, session_id: &str, kind_send: bool,
                    hash: &str, payload_units: i64, boot: i64, state: i64,
                    timestamp_ok: bool, has_draft_rev: bool, draft_rev: i64, current_rev: i64,
                    has_existing: bool, existing_hash: &str) -> i64 {
    if !identifier_ok(host_id) || !identifier_ok(request_id) || !identifier_ok(session_id)
        || !kind_send || !hash_ok(hash) || payload_units > 200000 || !count_ok(boot)
        || state != 0 || !timestamp_ok || (has_draft_rev && !count_ok(draft_rev)) {
        return 2;
    }
    if has_draft_rev && current_rev != draft_rev {
        return 3;
    }
    if has_existing {
        if existing_hash != hash {
            return 4;
        }
        return 1;
    }
    return 0;
}

pub fn list_args_ok(host_id: &str, session_id: &str) -> bool {
    return identifier_ok(host_id) && identifier_ok(session_id);
}

pub fn list_all_args_ok(host_id: &str) -> bool {
    return identifier_ok(host_id);
}

pub fn read_args_ok(host_id: &str, request_id: &str) -> bool {
    return identifier_ok(host_id) && identifier_ok(request_id);
}

pub fn prepared_row_ok(row_host: &str, row_session: &str, host: &str, session: &str,
                       state: i64, dismissed: bool) -> bool {
    return row_host == host && row_session == session && state == 0 && !dismissed;
}

pub fn prepared_all_row_ok(row_host: &str, host: &str, state: i64, dismissed: bool) -> bool {
    return row_host == host && state == 0 && !dismissed;
}

pub fn discard_ok(found: bool, state: i64, same_session: bool) -> bool {
    return found && same_session && state == 0;
}

pub fn withdraw_ok(found: bool, state: i64, same_session: bool) -> bool {
    return found && same_session && (state == 1 || state == 2);
}

pub fn dismiss_ok(found: bool, same_session: bool, dismissed: bool) -> bool {
    return found && same_session && !dismissed;
}

pub fn dispatch_args_ok(host_id: &str, boot: i64, ids: &Vec<String>) -> bool {
    if !identifier_ok(host_id) || !count_ok(boot) || ids.len() == 0 {
        return false;
    }
    let mut i: i64 = 0;
    while i < ids.len() as i64 {
        if !identifier_ok(&ids[i as usize]) {
            return false;
        }
        i = i + 1;
    }
    return true;
}

pub fn dispatch_step(found: bool, state: i64) -> i64 {
    if found && (state == 1 || state == 2) {
        return 0;
    }
    if found && (state == 3 || state == 4 || state == 5) {
        return 1;
    }
    return 2;
}

pub fn dispatch_all(states: &[i64]) -> i64 {
    let mut i: i64 = 0;
    while i < states.len() as i64 {
        let state = states[i as usize];
        if dispatch_step(state != -1, state) == 2 {
            return i;
        }
        i = i + 1;
    }
    return -1;
}

pub fn accept_code(found: bool, same_session: bool, state: i64, rebind: bool,
                   exec_id: &str, row_exec_id: &str) -> i64 {
    if found && same_session && state == 0 {
        return 0;
    }
    if !found || !same_session {
        return 1;
    }
    if state == 1 && rebind && exec_id.len() > 0 {
        return 2;
    }
    if state == 1 || state == 2 || state == 3 || state == 4 || state == 5 {
        if exec_id.len() > 0 && row_exec_id.len() > 0 && row_exec_id != exec_id {
            return 3;
        }
        return 4;
    }
    return 1;
}

pub fn complete_code(found: bool, state: i64, has_row_exec: bool, row_exec_id: &str,
                     exec_id: &str) -> i64 {
    if found && (state == 3 || state == 4 || state == 1) {
        return 0;
    }
    if found && state == 5 && has_row_exec && row_exec_id == exec_id {
        return 1;
    }
    return 2;
}
