pub fn id_ok(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.len() < 10 || bytes.len() > 66 || bytes[0] != 104 || bytes[1] != 45 { return false; }
    let mut i = 2;
    while i < bytes.len() {
        let b = bytes[i];
        if !(b == 45 || (97 <= b && b <= 122) || (48 <= b && b <= 57)) { return false; }
        i += 1;
    }
    return true;
}

fn within_units(value: &str, cap: i64) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() as i64 <= cap { return true; }
    let mut units = 0;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 128 || b >= 192 { units += 1; }
        if b >= 240 { units += 1; }
        i += 1;
    }
    return units <= cap;
}

pub fn request_verdict(
    kind_ok: bool, id_is_str: bool, id: &str, op: i64, d_is_str: bool, d: &str,
    file_is_str: bool, file: &str, cwd_is_str: bool, cwd: &str, args_is_array: bool,
    args: &[String], args_all_str: bool, env_is_object: bool, env_count: i64,
    env_all_str: bool, cols_is_int: bool, cols: i64, rows_is_int: bool, rows: i64
) -> i64 {
    if !kind_ok || !id_is_str || !id_ok(id) { return 0; }
    if op == 1 { return 1; }
    if op == 2 {
        if d_is_str && within_units(d, 65536) { return 2; }
        return 0;
    }
    if op != 3 { return 0; }
    if !file_is_str || file.is_empty() || !within_units(file, 4096) { return 0; }
    if !cwd_is_str || cwd.is_empty() || !within_units(cwd, 4096) { return 0; }
    if !args_is_array || args.len() > 64 || !args_all_str { return 0; }
    let mut i = 0;
    while i < args.len() {
        if !within_units(&args[i], 4096) { return 0; }
        i += 1;
    }
    if !env_is_object || env_count > 1024 || !env_all_str { return 0; }
    if !cols_is_int || !rows_is_int || cols < 2 || cols > 1000 || rows < 1 || rows > 500 { return 0; }
    return 3;
}

pub fn command_code(op: i64) -> i64 {
    if op == 3 { return 1; }
    if op == 2 { return 2; }
    return 3;
}

pub fn event_code(event_type: i64) -> i64 {
    if 1 <= event_type && event_type <= 3 { return event_type; }
    return 0;
}

pub fn keeps_reason(has_reason: bool, reason: &str) -> bool {
    return has_reason && !reason.is_empty();
}
