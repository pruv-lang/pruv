// Shared byte predicates mirror bench/l3/viewinput/root.pruv.
fn digit(c: u8) -> bool { c >= 48 && c <= 57 }
fn lower_hex(c: u8) -> bool { digit(c) || (c >= 97 && c <= 102) }

fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    lower_hex(c) || (c >= 65 && c <= 70)
}

fn id_ok(s: &str) -> bool {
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

fn utf16_fits(s: &str, max: usize) -> bool {
    let bytes = s.as_bytes();
    let n = bytes.len();
    if n <= max { return true; }
    let mut units = 0;
    let mut i = 0;
    while i < n {
        let w = width(bytes[i]);
        if w > max - units { return false; }
        units += w;
        i += 1;
    }
    true
}

pub fn mcp_id_max() -> usize {
    return 64;
}

pub fn mcp_id_ok(s: &str) -> bool {
    return !s.is_empty() && utf16_fits(s, mcp_id_max());
}

pub fn url_max() -> usize {
    return 8192;
}

pub fn url_ok(s: &str) -> bool {
    return !s.is_empty() && utf16_fits(s, url_max());
}

pub fn tool_max() -> usize {
    return 128;
}

pub fn tool_ok(s: &str) -> bool {
    return !s.is_empty() && utf16_fits(s, tool_max());
}

pub fn site_max() -> usize {
    return 300;
}

pub fn site_ok(s: &str) -> bool {
    return utf16_fits(s, site_max());
}

pub fn email_max() -> usize {
    return 320;
}

pub fn email_ok(s: &str) -> bool {
    return utf16_fits(s, email_max());
}

pub fn key_max() -> usize {
    return 1200;
}

fn key_ok(s: &str) -> bool {
    return !s.is_empty() && utf16_fits(s, key_max());
}

pub fn policy_code(s: &str) -> i64 {
    if s == "allow" { return 1; }
    if s == "ask" { return 2; }
    if s == "deny" { return 3; }
    return 0;
}

pub fn limit_ok(is_int: bool, v: i64) -> bool {
    return is_int && v >= 1 && v <= 100;
}

pub fn import_count_max() -> i64 {
    return 64;
}

pub struct KeyRows {
    keys: Vec<String>,
}

pub fn key_rows_new(keys: Vec<String>) -> KeyRows {
    KeyRows { keys }
}

pub fn import_keys_ok(rows: &KeyRows, original_len: i64) -> bool {
    let keys = &rows.keys;
    let n = keys.len();
    if original_len < 1 || original_len > import_count_max() || n > original_len as usize {
        return false;
    }
    let mut i = 0;
    while i < n {
        if !key_ok(&keys[i]) { return false; }
        i += 1;
    }
    true
}

pub struct Verdict {
    pub code: i64,
    pub keep: i64,
}

fn verdict(code: i64, keep: i64) -> Verdict {
    return Verdict { code: code, keep: keep };
}

fn kept(present: bool, flag: i64) -> i64 {
    if present { return flag; }
    return 0;
}

pub fn set_claude_user_mcp_verdict(enabled: bool) -> Verdict {
    if enabled {
        return verdict(1, 0);
    }
    return verdict(0, 0);
}

pub fn set_codex_user_mcp_verdict(enabled: bool) -> Verdict {
    if enabled {
        return verdict(1, 0);
    }
    return verdict(0, 0);
}

pub fn mcp_save_verdict(server_is_object: bool) -> Verdict {
    if server_is_object {
        return verdict(1, 0);
    }
    return verdict(0, 0);
}

pub fn set_session_mcp_verdict(session: &str, server: &str, off: bool) -> Verdict {
    if id_ok(session) && mcp_id_ok(server) && off {
        return verdict(1, 0);
    }
    return verdict(0, 0);
}

pub fn mcp_calls_verdict(id: &str, limit_type: i64, is_int: bool, limit: i64) -> Verdict {
    if mcp_id_ok(id) && (limit_type == 0 || (limit_type == 1 && limit_ok(is_int, limit))) {
        return verdict(1, kept(limit_type == 1, 1));
    }
    return verdict(0, 0);
}

pub fn mcp_login_finish_verdict(id: &str, url: &str) -> Verdict {
    if mcp_id_ok(id) && url_ok(url) {
        return verdict(1, 0);
    }
    return verdict(0, 0);
}

pub fn mcp_oauth_port_verdict(change: i64) -> Verdict {
    if change == 0 || change == 1 {
        return verdict(1, kept(change == 1, 2));
    }
    return verdict(0, 0);
}

pub fn mcp_delete_verdict(id: &str) -> Verdict {
    if mcp_id_ok(id) {
        return verdict(1, 0);
    }
    return verdict(0, 0);
}

pub fn mcp_get_verdict(id: &str) -> Verdict {
    if mcp_id_ok(id) {
        return verdict(1, 0);
    }
    return verdict(0, 0);
}

pub fn mcp_mentionable_verdict(session: &str, engine_ok: bool, mode: i64, project_type: i64, project: &str) -> Verdict {
    if id_ok(session) { return verdict(1, 0); }
    if engine_ok && (mode == 0 || mode == 1) && (project_type == 0 || (project_type == 1 && id_ok(project))) {
        return verdict(2, kept(mode == 1, 16) + kept(project_type == 1, 32));
    }
    return verdict(0, 0);
}

pub fn mcp_test_verdict(id: &str) -> Verdict {
    if mcp_id_ok(id) {
        return verdict(1, 0);
    }
    return verdict(0, 0);
}

pub fn mcp_login_verdict(id: &str, language: i64) -> Verdict {
    if mcp_id_ok(id) && (language == 0 || language == 1) {
        return verdict(1, kept(language == 1, 4));
    }
    return verdict(0, 0);
}

pub fn mcp_login_cancel_verdict(id: &str) -> Verdict {
    if mcp_id_ok(id) {
        return verdict(1, 0);
    }
    return verdict(0, 0);
}

pub fn mcp_logout_verdict(id: &str) -> Verdict {
    if mcp_id_ok(id) {
        return verdict(1, 0);
    }
    return verdict(0, 0);
}

pub fn issue_source_save_verdict(source: i64, jira_kind_ok: bool, site_type: bool, site: &str, email_type: i64, email: &str) -> Verdict {
    if source == 1 { return verdict(1, 0); }
    if source == 2 && jira_kind_ok && site_type && site_ok(site) && (email_type == 0 || (email_type == 1 && email_ok(email))) {
        return verdict(2, kept(email_type == 1, 8));
    }
    return verdict(0, 0);
}

pub fn issue_source_remove_verdict(source: i64) -> Verdict {
    if source == 1 || source == 2 {
        return verdict(1, 0);
    }
    return verdict(0, 0);
}

pub fn mcp_set_enabled_verdict(id: &str, enabled: bool) -> Verdict {
    if mcp_id_ok(id) && enabled {
        return verdict(1, 0);
    }
    return verdict(0, 0);
}

pub fn mcp_set_policy_verdict(id: &str, default_type: i64, default_policy: &str, tool_type: i64, tool: &str, policy_type: i64, policy: &str) -> Verdict {
    if mcp_id_ok(id) && (default_type == 0 || (default_type == 1 && policy_code(default_policy) != 0)) && (tool_type == 0 || (tool_type == 1 && tool_ok(tool))) && (policy_type == 0 || policy_type == 1 || (policy_type == 2 && policy_code(policy) != 0)) {
        return verdict(1, kept(default_type == 1, 64) + kept(tool_type == 1, 128) + kept(policy_type == 1, 256) + kept(policy_type == 2, 512));
    }
    return verdict(0, 0);
}

pub fn mcp_import_scan_verdict(project_type: i64, project: &str) -> Verdict {
    if project_type == 0 || (project_type == 1 && id_ok(project)) {
        return verdict(1, kept(project_type == 1, 32));
    }
    return verdict(0, 0);
}

pub fn mcp_import_verdict(keys_ok: bool, project_type: i64, project: &str) -> Verdict {
    if keys_ok && (project_type == 0 || (project_type == 1 && id_ok(project))) {
        return verdict(1, kept(project_type == 1, 32));
    }
    return verdict(0, 0);
}
