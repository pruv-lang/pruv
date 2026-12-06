// Lair b7af0679. Identifier and UTF-16 byte walks from ../viewinput.
#![allow(dead_code)]

pub fn id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    for (i, byte) in s.bytes().enumerate() {
        if i == 8 || i == 13 || i == 18 || i == 23 {
            if byte != b'-' { return false; }
        } else if !byte.is_ascii_hexdigit() {
            return false;
        }
    }
    return true;
}

fn width(c: u8) -> usize {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

pub fn utf16_fits(s: &str, max: usize) -> bool {
    if s.len() <= max { return true; }
    let mut units = 0;
    for byte in s.bytes() {
        let w = width(byte);
        if w > max - units { return false; }
        units += w;
    }
    return true;
}

pub fn no_nul(s: &str) -> bool {
    return !s.as_bytes().contains(&0);
}

fn all_in(values: &[i64], min: i64, max: i64) -> bool {
    return values.iter().all(|&value| min <= value && value <= max);
}

pub fn keep(present: bool, weight: i64) -> i64 {
    if present { return weight; }
    return 0;
}

pub fn identifier_verdict(s: &str) -> i64 {
    if id_ok(s) { return 1; }
    return 0;
}

pub fn memory_text_verdict(is_string: bool, text: &str) -> i64 {
    if is_string && utf16_fits(text, 262144) { return 1; }
    return 0;
}

pub fn archive_path_verdict(is_absolute: bool, path: &str) -> i64 {
    if is_absolute && utf16_fits(path, 8192) && no_nul(path) { return 1; }
    return 0;
}

pub fn scan_id_ok(n: i64) -> bool {
    return 1 <= n && n <= 64;
}

pub fn row_id_ok(n: i64) -> bool {
    return 1 <= n && n <= 32;
}

pub fn offset_ok(integer: bool, value: i64) -> bool {
    return integer && value >= 0;
}

pub fn id_only_verdict(id: i64) -> i64 {
    if scan_id_ok(id) {
        return 1;
    }
    return 0;
}

pub fn read_verdict(id: i64, integer: bool, offset: i64) -> i64 {
    if scan_id_ok(id) && offset_ok(integer, offset) {
        return 1;
    }
    return 0;
}

pub fn threads_verdict(id: i64, row: i64, present: bool, integer: bool, offset: i64) -> i64 {
    if scan_id_ok(id) && row_id_ok(row) && (!present || offset_ok(integer, offset)) {
        return 1 + keep(present, 1);
    }
    return 0;
}

pub fn rule_verdict(id: i64, row: i64, key: i64, present: bool, integer: bool, offset: i64) -> i64 {
    if scan_id_ok(id) && row_id_ok(row) && 1 <= key && key <= 64 && (!present || offset_ok(integer, offset)) {
        return 1 + keep(present, 1);
    }
    return 0;
}

pub fn first_work_verdict(id: i64, row: i64) -> i64 {
    if scan_id_ok(id) && row_id_ok(row) {
        return 1;
    }
    return 0;
}

pub fn run_id_verdict(id: i64) -> i64 {
    if scan_id_ok(id) {
        return 1;
    }
    return 0;
}

pub fn run_read_verdict(id: i64, integer: bool, offset: i64) -> i64 {
    if scan_id_ok(id) && offset_ok(integer, offset) {
        return 1;
    }
    return 0;
}

pub fn history_verdict(integer: bool, offset: i64) -> i64 {
    if offset_ok(integer, offset) {
        return 1;
    }
    return 0;
}

pub fn thread_verdict(object: bool, source: i64, thread: i64) -> i64 {
    if object && 1 <= source && source <= 128 && 1 <= thread && thread <= 256 {
        return 1;
    }
    return 0;
}

pub fn row_verdict(object: bool, row: i64, present: bool, threads: bool) -> i64 {
    if object && row_id_ok(row) && (!present || threads) {
        return 1 + keep(present, 1);
    }
    return 0;
}

pub fn mcp_import_verdict(id: i64, row: i64, keys: bool) -> i64 {
    if scan_id_ok(id) && row_id_ok(row) && keys {
        return 1;
    }
    return 0;
}

pub fn rule_key_verdict(key: i64) -> i64 {
    if 1 <= key && key <= 1200 {
        return 1;
    }
    return 0;
}

pub fn rules_preview_verdict(id: i64, row: i64, key: i64) -> i64 {
    if scan_id_ok(id) && row_id_ok(row) && 1 <= key && key <= 1200 {
        return 1;
    }
    return 0;
}

pub fn rules_apply_verdict(id: i64, row: i64, keys: &[i64], present: bool, engines: &[i64], array: bool) -> i64 {
    if scan_id_ok(id) && row_id_ok(row) && 1 <= keys.len() && keys.len() <= 60 && all_in(keys, 1, 1200) && (!present || (array && engines.len() <= 2 && all_in(engines, 1, 2))) {
        return 1 + keep(present, 1);
    }
    return 0;
}

pub fn memory_app_verdict(app: &str) -> i64 {
    if app == "chatgpt" || app == "claude" || app == "gemini" || app == "copilot" || app == "perplexity" || app == "other" {
        return 1;
    }
    return 0;
}

pub fn memory_scan_verdict(id: i64, row: i64, present: bool, integer: bool, offset: i64) -> i64 {
    if scan_id_ok(id) && row_id_ok(row) && (!present || offset_ok(integer, offset)) {
        return 1 + keep(present, 1);
    }
    return 0;
}

pub fn memory_paste_verdict(app: i64, text: i64, present: bool, integer: bool, offset: i64) -> i64 {
    if app == 1 && text == 1 && (!present || offset_ok(integer, offset)) {
        return 1 + keep(present, 1);
    }
    return 0;
}

pub fn memory_item_verdict(object: bool, key: i64, scope: i64, project: i64, text: i64, confirm: i64) -> i64 {
    if object && 1 <= key && key <= 1200 && (scope == 1 || scope == 2) && (project == -2 || (1 <= project && project <= 80)) && (text == -2 || (0 <= text && text <= 20000)) && 0 <= confirm && confirm <= 1 {
        return 1 + keep(project != -2, 1) + keep(text != -2, 2) + keep(confirm == 1, 4);
    }
    return 0;
}

pub fn memory_row_source_verdict(object: bool, kind: i64, id: i64, row: i64) -> i64 {
    if object && kind == 1 && scan_id_ok(id) && row_id_ok(row) {
        return 1;
    }
    return 0;
}

pub fn memory_paste_source_verdict(object: bool, kind: i64, app: i64, text: i64) -> i64 {
    if object && kind == 2 && app == 1 && text == 1 {
        return 1;
    }
    return 0;
}

pub fn memory_source_verdict(row: i64, paste: i64) -> i64 {
    if row == 1 { return 1; }
    if paste == 1 { return 2; }
    return 0;
}

pub fn memory_apply_verdict(source: i64, items: &[i64]) -> i64 {
    if (source == 1 || source == 2) && 1 <= items.len() && items.len() <= 60 && all_in(items, 1, 8) {
        return 1;
    }
    return 0;
}

pub fn archive_source_id_verdict(id: i64) -> i64 {
    if 1 <= id && id <= 64 {
        return 1;
    }
    return 0;
}

pub fn archive_offset_verdict(present: bool, integer: bool, offset: i64) -> i64 {
    if !present || offset_ok(integer, offset) {
        return 1 + keep(present, 1);
    }
    return 0;
}

pub fn archive_conversations_verdict(present: bool, integer: bool, offset: i64, source: i64) -> i64 {
    if (!present || offset_ok(integer, offset)) && (source == -2 || (1 <= source && source <= 64)) {
        return 1 + keep(present, 1) + keep(source != -2, 2);
    }
    return 0;
}

pub fn archive_read_verdict(conversation_integer: bool, conversation: i64, present: bool, integer: bool, offset: i64, from_present: bool, from_integer: bool, from: i64) -> i64 {
    if conversation_integer && conversation >= 1 && (!present || offset_ok(integer, offset)) && (!from_present || offset_ok(from_integer, from)) {
        return 1 + keep(present, 1) + keep(from_present, 2);
    }
    return 0;
}

pub fn archive_import_verdict(paths: &[i64]) -> i64 {
    if 1 <= paths.len() && paths.len() <= 1000 && all_in(paths, 1, 1) {
        return 1;
    }
    return 0;
}

pub fn archive_source_verdict(id: i64) -> i64 {
    if 1 <= id && id <= 64 {
        return 1;
    }
    return 0;
}

pub fn suggest_add_verdict(paths: &[i64]) -> i64 {
    if 1 <= paths.len() && paths.len() <= 10 && all_in(paths, 1, 1) {
        return 1;
    }
    return 0;
}

pub fn run_verdict(id: i64, rows: &[i64]) -> i64 {
    if scan_id_ok(id) && 1 <= rows.len() && rows.len() <= 200 && all_in(rows, 1, 2) {
        return 1;
    }
    return 0;
}

pub fn session_verdict(session: i64) -> i64 {
    if session == 1 {
        return 1;
    }
    return 0;
}

pub fn import_start_verdict(session: i64, request: i64, to: i64, account: i64, summarizer: i64, summarizer_account: i64) -> i64 {
    if session == 1 && request == 1 && 1 <= to && to <= 10 && 1 <= summarizer && summarizer <= 10 && 0 <= account && account <= 1 && 0 <= summarizer_account && summarizer_account <= 1 {
        return 1 + keep(account == 1, 1) + keep(summarizer_account == 1, 2);
    }
    return 0;
}

pub fn import_decide_verdict(session: i64, compaction: i64, decision: i64) -> i64 {
    if session == 1 && compaction == 1 && 1 <= decision && decision <= 3 {
        return 1;
    }
    return 0;
}

pub fn import_confirm_verdict(to: i64, account: i64) -> i64 {
    if 1 <= to && to <= 10 && 0 <= account && account <= 1 {
        return 1 + keep(account == 1, 1);
    }
    return 0;
}

pub fn import_summary_decide_verdict(base: i64, decision: i64, confirm: i64) -> i64 {
    if base == 1 && decision == 1 && confirm == 1 { return 3; }
    if base == 1 && decision == 1 && confirm == 2 { return 4; }
    if base == 1 && decision == 2 { return 1; }
    if base == 1 && decision == 3 { return 2; }
    return 0;
}

pub fn migrate_scan_start_verdict() -> i64 {
    return 1;
}

pub fn migrate_scan_read_verdict(id: i64, integer: bool, offset: i64) -> i64 {
    return read_verdict(id, integer, offset);
}

pub fn migrate_scan_continue_verdict(id: i64) -> i64 {
    return id_only_verdict(id);
}

pub fn migrate_scan_cancel_verdict(id: i64) -> i64 {
    return id_only_verdict(id);
}

pub fn migrate_scan_main_verdict(id: i64, integer: bool, offset: i64) -> i64 {
    return read_verdict(id, integer, offset);
}

pub fn migrate_work_threads_verdict(id: i64, row: i64, present: bool, integer: bool, offset: i64) -> i64 {
    return threads_verdict(id, row, present, integer, offset);
}

pub fn migrate_work_checkup_verdict(id: i64, row: i64) -> i64 {
    return first_work_verdict(id, row);
}

pub fn migrate_work_rule_verdict(id: i64, row: i64, key: i64, present: bool, integer: bool, offset: i64) -> i64 {
    return rule_verdict(id, row, key, present, integer, offset);
}

pub fn migrate_mcp_scan_verdict(id: i64, row: i64) -> i64 {
    return first_work_verdict(id, row);
}

pub fn migrate_mcp_import_verdict(id: i64, row: i64, keys: bool) -> i64 {
    return mcp_import_verdict(id, row, keys);
}

pub fn migrate_rules_scan_verdict(id: i64, row: i64) -> i64 {
    return first_work_verdict(id, row);
}

pub fn migrate_rules_preview_verdict(id: i64, row: i64, key: i64) -> i64 {
    return rules_preview_verdict(id, row, key);
}

pub fn migrate_rules_apply_verdict(id: i64, row: i64, keys: &[i64], present: bool, engines: &[i64], array: bool) -> i64 {
    return rules_apply_verdict(id, row, keys, present, engines, array);
}

pub fn migrate_memory_scan_verdict(id: i64, row: i64, present: bool, integer: bool, offset: i64) -> i64 {
    return memory_scan_verdict(id, row, present, integer, offset);
}

pub fn migrate_memory_paste_verdict(app: i64, text: i64, present: bool, integer: bool, offset: i64) -> i64 {
    return memory_paste_verdict(app, text, present, integer, offset);
}

pub fn migrate_memory_apply_verdict(source: i64, items: &[i64]) -> i64 {
    return memory_apply_verdict(source, items);
}

pub fn migrate_archive_sources_verdict(present: bool, integer: bool, offset: i64) -> i64 {
    return archive_offset_verdict(present, integer, offset);
}

pub fn migrate_archive_conversations_verdict(present: bool, integer: bool, offset: i64, source: i64) -> i64 {
    return archive_conversations_verdict(present, integer, offset, source);
}

pub fn migrate_archive_read_verdict(conversation_integer: bool, conversation: i64, present: bool, integer: bool, offset: i64, from_present: bool, from_integer: bool, from: i64) -> i64 {
    return archive_read_verdict(conversation_integer, conversation, present, integer, offset, from_present, from_integer, from);
}

pub fn migrate_archive_import_verdict(paths: &[i64]) -> i64 {
    return archive_import_verdict(paths);
}

pub fn migrate_archive_resume_verdict(id: i64) -> i64 {
    return archive_source_verdict(id);
}

pub fn migrate_archive_delete_verdict(id: i64) -> i64 {
    return archive_source_verdict(id);
}

pub fn migrate_archive_stop_verdict() -> i64 {
    return 1;
}

pub fn migrate_work_run_verdict(id: i64, rows: &[i64]) -> i64 {
    return run_verdict(id, rows);
}

pub fn migrate_first_work_verdict(id: i64, row: i64) -> i64 {
    return first_work_verdict(id, row);
}

pub fn migrate_suggest_add_verdict(paths: &[i64]) -> i64 {
    return suggest_add_verdict(paths);
}

pub fn migrate_run_read_verdict(id: i64, integer: bool, offset: i64) -> i64 {
    return run_read_verdict(id, integer, offset);
}

pub fn migrate_run_cancel_verdict(id: i64) -> i64 {
    return run_id_verdict(id);
}

pub fn migrate_undo_preview_verdict(id: i64, integer: bool, offset: i64) -> i64 {
    return run_read_verdict(id, integer, offset);
}

pub fn migrate_undo_run_verdict(id: i64) -> i64 {
    return run_id_verdict(id);
}

pub fn migrate_history_verdict(integer: bool, offset: i64) -> i64 {
    return history_verdict(integer, offset);
}

pub fn import_summary_preview_verdict(session: i64) -> i64 {
    return session_verdict(session);
}

pub fn import_summary_start_verdict(session: i64, request: i64, to: i64, account: i64, summarizer: i64, summarizer_account: i64) -> i64 {
    return import_start_verdict(session, request, to, account, summarizer, summarizer_account);
}

pub fn import_card_folder_verdict(session: i64) -> i64 {
    return session_verdict(session);
}

pub fn thread_list_ok(sources: &[i64], threads: &[i64]) -> bool {
    return sources.len() == threads.len() && sources.len() <= 100 && all_in(sources, 1, 128) && all_in(threads, 1, 256);
}

