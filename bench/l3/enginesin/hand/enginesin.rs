// Lair b7af0679. UUID checks and UTF-16 counting follow bench/l3/viewinput.
pub fn engine_pick_ok(s: &str) -> bool {
    return s == "codex" || s == "claude" || s == "agy" || s == "grok" || s == "opencode" || s == "kiro" || s == "qwen" || s == "gemini" || s == "copilot" || s == "cursor";
}

pub fn engine_list_ok(engines: &[String]) -> bool {
    let n = engines.len();
    if n > 10 { return false; }
    let mut i: usize = 0;
    while i < n {
        if !engine_pick_ok(&engines[i]) { return false; }
        i = i + 1;
    }
    return true;
}

fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return digit(c) || (c >= 97 && c <= 102) || (c >= 65 && c <= 70);
}
fn id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < s.len() {
        if !(id_byte(i, s.as_bytes()[i])) { return false; }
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
    let n: usize = s.len();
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

fn no_nul(s: &str) -> bool {
    let mut i: usize = 0;
    while i < s.len() {
        if !(s.as_bytes()[i] != 0) { return false; }
        i = i + 1;
    }
    return true;
}


fn digit(c: u8) -> bool { return c >= 48 && c <= 57; }
fn alnum(c: u8) -> bool { return digit(c) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122); }
fn thread_byte(c: u8) -> bool { return alnum(c) || c == 95 || c == 46 || c == 45; }
fn model_byte(c: u8) -> bool { return thread_byte(c) || c == 58 || c == 47 || c == 91 || c == 93; }
fn source_folder_ok(source: &str, folder: &str, absolute: bool) -> bool {
    return !source.is_empty() && utf16_fits(source, 80) && absolute && utf16_fits(folder, 8192);
}
pub fn batch_id_ok(s: &str) -> bool { return !s.is_empty() && utf16_fits(s, 100); }

pub fn thread_id_ok(s: &str) -> bool {
    if s.is_empty() || s.len() > 200 { return false; }
    let mut i: usize = 0;
    while i < s.len() {
        if !(thread_byte(s.as_bytes()[i])) { return false; }
        i = i + 1;
    }
    return true;
}

fn model_ok(s: &str) -> bool {
    if s.is_empty() || s.len() > 128 || !alnum(s.as_bytes()[0]) { return false; }
    let mut i: usize = 1;
    while i < s.len() {
        if !(model_byte(s.as_bytes()[i])) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn check_engine_verdict(engine_type: i64, engine: &str) -> i64 {
    if engine_type == 0 { return 1; }
    if engine_type == 1 && engine_pick_ok(engine) { return 2; }
    return 0;
}

pub fn engine_path_verdict(engine: &str, path_type: i64, path: &str) -> i64 {
    if !engine_pick_ok(engine) { return 0; }
    if path_type == 2 { return 2; }
    if path_type == 1 && utf16_fits(path, 4096) && no_nul(path) { return 1; }
    return 0;
}

pub fn engine_install_verdict(engine: &str) -> i64 {
    if engine_pick_ok(engine) { return 1; }
    return 0;
}

pub fn engine_install_cancel_verdict(engine: &str, job: &str) -> i64 {
    if engine_pick_ok(engine) && id_ok(job) { return 1; }
    return 0;
}

pub fn engine_update_verdict(engine: &str) -> i64 {
    if engine_pick_ok(engine) { return 1; }
    return 0;
}

pub fn engine_update_cancel_verdict(engine: &str, job: &str) -> i64 {
    if engine_pick_ok(engine) && id_ok(job) { return 1; }
    return 0;
}

pub fn engine_update_all_verdict(list_type: i64, engines: &[String]) -> i64 {
    if list_type == 0 { return 1; }
    if list_type == 1 && engine_list_ok(engines) { return 2; }
    return 0;
}

pub fn engine_update_all_cancel_verdict(batch: &str) -> i64 {
    if batch_id_ok(batch) { return 1; }
    return 0;
}

pub fn engine_auto_update_state_verdict() -> i64 {
    return 1;
}

pub fn engine_import_sources_verdict() -> i64 {
    return 1;
}

pub fn engine_import_list_verdict(source: &str, folder: &str, absolute: bool) -> i64 {
    if source_folder_ok(source, folder, absolute) { return 1; }
    return 0;
}

pub fn engine_import_open_verdict(source: &str, folder: &str, absolute: bool, thread: &str, mode_ok: bool, account_type: i64) -> i64 {
    if !source_folder_ok(source, folder, absolute) || !thread_id_ok(thread) || !mode_ok { return 0; }
    if account_type == 0 { return 1; }
    if account_type == 1 { return 2; }
    return 0;
}

pub fn sync_probe_verdict(host_verdict: i64) -> i64 {
    return host_verdict;
}

pub fn sync_create_verdict(host_verdict: i64) -> i64 {
    return host_verdict;
}

pub fn sync_join_verdict(host_verdict: i64) -> i64 {
    return host_verdict;
}

pub fn sync_rejoin_verdict(host_verdict: i64) -> i64 {
    return host_verdict;
}

pub fn sync_unlock_verdict(host_verdict: i64) -> i64 {
    return host_verdict;
}

pub fn sync_update_verdict(host_verdict: i64) -> i64 {
    return host_verdict;
}

pub fn sync_passphrase_verdict(host_verdict: i64) -> i64 {
    return host_verdict;
}

pub fn sync_now_verdict(host_verdict: i64) -> i64 {
    return host_verdict;
}

pub fn sync_remove_device_verdict(host_verdict: i64) -> i64 {
    return host_verdict;
}

pub fn sync_leave_verdict(host_verdict: i64) -> i64 {
    return host_verdict;
}

pub fn session_take_over_verdict(session: &str, request: &str, path: &str, absolute: bool) -> i64 {
    if id_ok(session) && id_ok(request) && absolute && utf16_fits(path, 8192) { return 1; }
    return 0;
}

pub fn system_resources_verdict(detail_type: i64) -> i64 {
    if detail_type == 0 { return 1; }
    if detail_type == 1 { return 2; }
    return 0;
}

pub fn system_resources_cleanup_verdict() -> i64 {
    return 1;
}

pub fn local_model_unload_verdict(provider_ok: bool, model: &str, url_type: i64, url: &str) -> i64 {
    if !provider_ok || !model_ok(model) { return 0; }
    if url_type == 0 { return 1; }
    if url_type == 1 && utf16_fits(url, 2048) { return 2; }
    return 0;
}
