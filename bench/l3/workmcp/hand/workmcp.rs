pub fn import_refusal(undo_running: bool, importing: bool, has_line: bool) -> i64 {
    if undo_running || importing { return 1; }
    if !has_line { return 2; }
    return 0;
}

pub fn committed_verdict(recorded: bool) -> i64 {
    if recorded { return 1; }
    return 0;
}

pub fn outcome_plan(result_code: i64, has_server_id: bool, server_found: bool, has_code: bool) -> i64 {
    if result_code == 0 {
        if has_server_id && server_found { return 12; }
        if has_server_id { return 4; }
        return 0;
    }
    if result_code == 1 {
        if has_server_id { return 5; }
        return 1;
    }
    if has_code { return 18; }
    return 2;
}

pub fn secret_fix(code_is_secret_failed: bool, has_undo: bool) -> i64 {
    if !code_is_secret_failed { return 0; }
    if has_undo { return 3; }
    return 1;
}

pub fn source_kind_end(key: &str) -> usize {
    let bytes = key.as_bytes();
    let mut i: usize = 0;
    while i < bytes.len() {
        if bytes[i] == b':' { return i; }
        i = i + 1;
    }
    return i;
}

pub fn baseline_flags(has_auth: bool, confirm_writes: bool) -> i64 {
    let mut flags: i64 = 0;
    if has_auth { flags = flags + 1; }
    if confirm_writes { flags = flags + 2; }
    return flags;
}

