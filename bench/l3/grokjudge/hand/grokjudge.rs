// Hand implementation of the LMAP-NH decision kernel.

pub fn tool_code(tool: &str) -> i64 {
    if tool == "read_file" { return 1; }
    if tool == "list_dir" { return 2; }
    if tool == "grep" { return 3; }
    if tool == "web_search" { return 4; }
    if tool == "web_fetch" { return 5; }
    if tool == "write" { return 6; }
    if tool == "search_replace" { return 7; }
    if tool == "run_terminal_command" { return 8; }
    return 0;
}

pub fn max_command() -> i64 {
    65536
}

pub fn max_failures() -> i64 {
    20
}

pub fn max_failure_text() -> i64 {
    300
}

pub fn acp_target_max() -> i64 {
    500
}

pub fn boundary_code(mode_code: i64, web: bool, dim: i64) -> i64 {
    if mode_code == 0 {
        if dim == 0 { return 0; }
        if dim == 6 && web { return 2; }
        return 1;
    }
    if mode_code == 3 {
        if dim == 1 { return 2; }
        if dim == 2 || dim == 6 { return 1; }
        return 0;
    }
    if mode_code == 2 {
        if dim == 0 || dim == 2 { return 0; }
        return 1;
    }
    return 0;
}

pub fn acp_kind_code(kind: &str) -> i64 {
    if kind == "read" { return 1; }
    if kind == "search" { return 2; }
    if kind == "execute" { return 3; }
    if kind == "fetch" { return 4; }
    if kind == "edit" { return 5; }
    if kind == "delete" { return 5; }
    if kind == "move" { return 5; }
    return 0;
}

pub fn acp_target_field(command: &str, file_path: &str, path: &str, pattern: &str, url: &str, query: &str) -> i64 {
    if !command.is_empty() { return 1; }
    if !file_path.is_empty() { return 2; }
    if !path.is_empty() { return 3; }
    if !pattern.is_empty() { return 4; }
    if !url.is_empty() { return 5; }
    if !query.is_empty() { return 6; }
    0
}

pub fn acp_target_end(text: &str) -> i64 {
    let limit = acp_target_max() as usize;
    if text.len() <= limit { return text.len() as i64; }
    let mut units: usize = 0;
    for (i, &byte) in text.as_bytes().iter().enumerate() {
        if byte < 128 || byte >= 192 {
            units += 1;
            if byte >= 240 { units += 1; }
            if units > limit { return i as i64; }
        }
    }
    text.len() as i64
}

pub fn path_flags(path: &str) -> i64 {
    let bytes = path.as_bytes();
    let leading = i64::from(bytes.first() == Some(&126));
    let mut special = 0;
    for &byte in bytes {
        if byte == 36 || byte == 37 { special = 2; }
    }
    leading + special
}

pub fn write_field_pick(file_kind: i64, path_kind: i64) -> i64 {
    if file_kind != 0 { return 1; }
    if path_kind != 0 { return 2; }
    return 0;
}

pub fn judge_verdict(mode_code: i64, tool_code: i64, shell_approval: bool, web_on: bool, truncated: bool, field_kind: i64, path_flags: i64) -> i64 {
    if mode_code == 1 { return 1; }
    if mode_code == 2 && (tool_code == 6 || tool_code == 7) {
        if truncated { return 3; }
        if field_kind == 0 { return 4; }
        if field_kind == 1 { return 5; }
        return 7;
    }
    if shell_approval && tool_code == 8 { return 2; }
    if tool_code == 4 || tool_code == 5 {
        if web_on { return 0; }
        return 2;
    }
    if tool_code < 1 || tool_code > 3 { return 2; }
    if truncated { return 3; }
    if field_kind == 0 {
        if tool_code == 3 { return 0; }
        return 4;
    }
    if field_kind == 1 || path_flags != 0 { return 5; }
    return 6;
}
