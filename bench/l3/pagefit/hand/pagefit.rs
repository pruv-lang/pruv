fn unit_width(byte: u8) -> usize {
    if byte >= 240 { return 2; }
    if byte >= 128 && byte < 192 { return 0; }
    return 1;
}

pub fn cut_end(text: &str, max: i64) -> usize {
    let bytes: &[u8] = text.as_bytes();
    let mut i: usize = 0;
    let mut left: usize = max as usize;
    while i < bytes.len() {
        let width: usize = unit_width(bytes[i]);
        if left < width { return i; }
        left = left - width;
        i = i + 1;
    }
    return i;
}

pub fn shown(text: &str, max: i64) -> String {
    if (cut_end(text, max) as i64) == (text.len() as i64) { return text.to_owned(); }
    let end: i64 = cut_end(text, max - 1) as i64;
    let mut out = String::with_capacity(end as usize + 3);
    out.push_str(&text[..end as usize]);
    out.push('\u{e000}');
    return out;
}

pub fn shown_tail(text: &str, max: i64) -> String {
    if (cut_end(text, max) as i64) == (text.len() as i64) { return text.to_owned(); }
    let bytes: &[u8] = text.as_bytes();
    let mut i: usize = bytes.len();
    let mut start: usize = i;
    let mut left: usize = (max - 1) as usize;
    while i > 0 {
        i = i - 1;
        let width: usize = unit_width(bytes[i]);
        if left < width { break; }
        if width != 0 {
            left = left - width;
            start = i;
        }
    }
    let mut out = String::with_capacity(text.len() - start + 3);
    out.push('\u{e000}');
    out.push_str(&text[start..]);
    return out;
}

fn ascii_space(byte: u8) -> bool {
    return byte == 32 || (9 <= byte && byte <= 13);
}

fn trim_matches(original: &str, message: &str) -> bool {
    let source: &[u8] = original.as_bytes();
    let target: &[u8] = message.as_bytes();
    let mut lo: usize = 0;
    let mut hi: usize = source.len();
    while lo < hi {
        if !ascii_space(source[lo]) { break; }
        lo = lo + 1;
    }
    while lo < hi {
        if !ascii_space(source[hi - 1]) { break; }
        hi = hi - 1;
    }
    if hi - lo != target.len() { return false; }
    let mut j: usize = 0;
    while j < target.len() {
        if source[lo + j] != target[j] { return false; }
        j = j + 1;
    }
    return true;
}

pub fn shown_reason(original: &str, message: &str, max: i64) -> String {
    if trim_matches(original, message) { return shown(message, max); }
    if max == 1 && (message.len() as i64) != 0 {
        let mut cut: String = String::new();
        cut.push('\u{e000}');
        return cut;
    }
    let truncated: bool = (cut_end(message, max - 1) as i64) < (message.len() as i64);
    let end: i64 = if truncated { cut_end(message, max - 2) as i64 } else { message.len() as i64 };
    let extra: i64 = if truncated { 6 } else { 3 };
    let mut out = String::with_capacity((end + extra) as usize);
    out.push('\u{e001}');
    out.push_str(&message[..end as usize]);
    if truncated { out.push('\u{e000}'); }
    return out;
}

pub fn page_offset(present: bool, integer: bool, value: i64) -> i64 {
    if !present { return 0; }
    if integer && value >= 0 { return value; }
    return -1;
}

fn page_result(status: i64, start: i64, end: i64, size: i64) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::with_capacity(4);
    out.push(status);
    out.push(start);
    out.push(end);
    out.push(if end < size { end } else { -1 });
    return out;
}

pub fn paged_data(sizes: &Vec<i64>, offset: i64, base_bytes: i64) -> Vec<i64> {
    let size: usize = sizes.len();
    let start: usize = if offset < (size as i64) { offset as usize } else { size };
    let mut end: usize = start;
    let mut budget: i64 = screen_command_data_max_bytes() - base_bytes;
    while end < size {
        let item: i64 = sizes[end];
        if item >= budget { break; }
        budget = budget.wrapping_add(-(item + 1));
        end = end + 1;
    }
    let status: i64 = if start < size && start == end { 1 } else { 0 };
    return page_result(status, start as i64, end as i64, size as i64);
}

pub fn progress_ms() -> i64 {
    return 200;
}

pub fn ai_inline_list_bytes() -> i64 {
    return 300;
}

pub fn ai_single_item_bytes() -> i64 {
    return 3800;
}

pub fn ai_page_max_items() -> i64 {
    return 1000;
}

pub fn candidate_ttl_ms() -> i64 {
    return 60000;
}

pub fn ai_folder_head_bytes() -> i64 {
    return 1200;
}

pub fn screen_command_data_max_bytes() -> i64 {
    return 3000;
}

pub fn ai_result_bytes() -> i64 {
    return 3000;
}

pub fn safe_offset(is_safe_integer: bool, value: i64) -> i64 {
    if is_safe_integer && value > 0 { return value; }
    return 0;
}

fn fill_count(sizes: &Vec<i64>, from: usize, left: usize, head_bytes: i64) -> usize {
    let mut room: i64 = ai_result_bytes() - head_bytes;
    let mut kept: usize = 0;
    while kept < left {
        let item: i64 = sizes[from + kept];
        if item >= room { break; }
        room = room.wrapping_add(-(item + 1));
        kept = kept + 1;
    }
    return kept;
}

pub fn fit_page(sizes: &Vec<i64>, from: i64, head_bytes: i64, has_slim: bool, single_page_bytes: i64) -> Vec<i64> {
    let size: i64 = sizes.len() as i64;
    let left: i64 = if size - from < ai_page_max_items() { size - from } else { ai_page_max_items() };
    if left <= 0 { return page_result(0, size, size, size); }
    let kept: i64 = fill_count(sizes, from as usize, left as usize, head_bytes) as i64;
    let count: i64 = if kept < 1 { 1 } else { kept };
    let slim: bool = count == 1 && has_slim && single_page_bytes > ai_single_item_bytes();
    return page_result(if slim { 1 } else { 0 }, from, from + count, size);
}

pub fn fits_inline(sizes: &Vec<i64>) -> bool {
    let mut room: i64 = ai_inline_list_bytes() - 1;
    let mut i: usize = 0;
    while i < sizes.len() {
        let item: i64 = sizes[i];
        if item >= room { return false; }
        room = room.wrapping_add(-(item + 1));
        i = i + 1;
    }
    return true;
}

pub fn default_path_kept(default_path: &str, path: &str) -> bool {
    return !(default_path == path);
}

pub fn folder_paths_kept(paths_bytes: i64) -> bool {
    return paths_bytes <= ai_folder_head_bytes();
}

pub fn preview_keep(present: bool, inline: bool, sizes: &Vec<i64>) -> i64 {
    if !present { return 0; }
    if inline && fits_inline(sizes) { return 1; }
    if (sizes.len() as i64) > 0 { return 2; }
    return 0;
}

pub fn preview_side(excluded: i64, needs_value: i64, projects: i64, boards: i64) -> bool {
    return excluded > 0 || needs_value > 0 || projects > 0 || boards > 0;
}

pub fn preview_continue(side: bool, next: i64) -> bool {
    return side || next != -1;
}

fn has_feature(features: &Vec<String>, name: &str) -> bool {
    let mut i: usize = 0;
    while i < features.len() {
        if features[i].as_str() == name { return true; }
        i = i + 1;
    }
    return false;
}

pub fn peer_check(connected: bool, features: &Vec<String>, kind: i64, permission_full: bool, participant: bool) -> i64 {
    if !connected { return 1; }
    if !has_feature(features, "transfer") { return 2; }
    if (kind == 1 && !has_feature(features, "transfer-sessions"))
        || (kind == 2 && !has_feature(features, "transfer-pane-sets"))
        || (kind == 3 && !has_feature(features, "transfer-folder"))
        || (kind == 4 && !has_feature(features, "transfer-skills"))
        || (kind == 5 && !has_feature(features, "transfer-mcp")) { return 2; }
    if !permission_full || participant { return 3; }
    return 0;
}

pub fn error_code(transfer_error: &str, app_action_code: &str, code: &str, i18n_key: &str) -> i64 {
    if (transfer_error == "peer-offline") || (app_action_code == "computer-disconnected") || (app_action_code == "computer-not-found") { return 1; }
    if transfer_error == "peer-outdated" { return 2; }
    if transfer_error == "denied" { return 3; }
    if code == "too-large" { return 4; }
    if (code == "transfer-undo-blocked") || (i18n_key == "transfer.undoBlocked") { return 5; }
    return 0;
}

pub fn progress_action(cancelled: bool, last: i64, now: i64, has_timer: bool) -> i64 {
    if cancelled { return -1; }
    let wait: i64 = progress_ms() - (now - last);
    if wait <= 0 && !has_timer { return 0; }
    if has_timer { return -2; }
    return wait;
}
