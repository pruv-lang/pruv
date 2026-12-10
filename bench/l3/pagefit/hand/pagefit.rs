#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Notes, Boards, Sessions, PaneSets, Folder, Skills, Mcp, Themes }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Peer { Ok, Offline, Outdated, Denied }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransferError { Failed, PeerOffline, PeerOutdated, Denied, TooLarge, UndoBlocked }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Progress { Ignore, SendNow, QueueOnly, Delay(u64) }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Keep { Absent, Inline, Listed }

/// `Null` is where Lair returns null.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paged { Null, Page(usize, usize, Option<usize>) }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitPage { pub slim: bool, pub start: usize, pub end: usize, pub next: Option<usize> }

fn unit_width(byte: u8) -> usize {
    if byte >= 240 { return 2; }
    if byte >= 128 && byte < 192 { return 0; }
    return 1;
}

pub fn cut_end(text: &str, max: usize) -> usize {
    let bytes: &[u8] = text.as_bytes();
    let mut i: usize = 0;
    let mut left: usize = max;
    while i < bytes.len() {
        let width: usize = unit_width(bytes[i]);
        if left < width { return i; }
        left = left - width;
        i = i + 1;
    }
    return i;
}

pub fn shown(text: &str, max: usize) -> String {
    if cut_end(text, max) == text.len() { return text.to_owned(); }
    let end: usize = cut_end(text, max - 1);
    let mut out = String::with_capacity(end + 3);
    out.push_str(&text[..end]);
    out.push('\u{e000}');
    return out;
}

pub fn shown_tail(text: &str, max: usize) -> String {
    if cut_end(text, max) == text.len() { return text.to_owned(); }
    let bytes: &[u8] = text.as_bytes();
    let mut i: usize = bytes.len();
    let mut start: usize = i;
    let mut left: usize = max - 1;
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

pub fn shown_reason(original: &str, message: &str, max: usize) -> String {
    if trim_matches(original, message) { return shown(message, max); }
    if max == 1 && !message.is_empty() {
        let mut cut: String = String::new();
        cut.push('\u{e000}');
        return cut;
    }
    let truncated: bool = cut_end(message, max - 1) < message.len();
    let end: usize = if truncated { cut_end(message, max - 2) } else { message.len() };
    let extra: usize = if truncated { 6 } else { 3 };
    let mut out = String::with_capacity(end + extra);
    out.push('\u{e001}');
    out.push_str(&message[..end]);
    if truncated { out.push('\u{e000}'); }
    return out;
}

pub fn page_offset(present: bool, integer: bool, value: i64) -> Option<usize> {
    if !present { return Some(0); }
    if integer && value >= 0 { return Some(value as usize); }
    return None;
}

fn next_page(end: usize, size: usize) -> Option<usize> {
    if end < size { return Some(end); }
    return None;
}

pub fn paged_data(sizes: &Vec<u64>, offset: usize, base_bytes: u64) -> Paged {
    let size: usize = sizes.len();
    let start: usize = if offset < size { offset } else { size };
    let mut end: usize = start;
    let limit: u64 = screen_command_data_max_bytes();
    let mut budget: u64 = if base_bytes < limit { limit - base_bytes } else { 0 };
    while end < size {
        let item: u64 = sizes[end];
        if item >= budget { break; }
        budget = budget - item - 1;
        end = end + 1;
    }
    if start < size && start == end { return Paged::Null; }
    return Paged::Page(start, end, next_page(end, size));
}

pub fn progress_ms() -> u64 {
    return 200;
}

pub fn ai_inline_list_bytes() -> u64 {
    return 300;
}

pub fn ai_single_item_bytes() -> u64 {
    return 3800;
}

pub fn ai_page_max_items() -> usize {
    return 1000;
}

pub fn candidate_ttl_ms() -> u64 {
    return 60000;
}

pub fn ai_folder_head_bytes() -> u64 {
    return 1200;
}

pub fn screen_command_data_max_bytes() -> u64 {
    return 3000;
}

pub fn ai_result_bytes() -> u64 {
    return 3000;
}

pub fn safe_offset(is_safe_integer: bool, value: i64) -> usize {
    if is_safe_integer && value > 0 { return value as usize; }
    return 0;
}

fn fill_count(sizes: &Vec<u64>, from: usize, left: usize, head_bytes: u64) -> usize {
    let limit: u64 = ai_result_bytes();
    let mut room: u64 = if head_bytes < limit { limit - head_bytes } else { 0 };
    let mut kept: usize = 0;
    while kept < left {
        let item: u64 = sizes[from + kept];
        if item >= room { break; }
        room = room - item - 1;
        kept = kept + 1;
    }
    return kept;
}

pub fn fit_page(sizes: &Vec<u64>, from: usize, head_bytes: u64, has_slim: bool, single_page_bytes: u64) -> FitPage {
    let size: usize = sizes.len();
    if from >= size { return FitPage { slim: false, start: size, end: size, next: None }; }
    let left: usize = if size - from < ai_page_max_items() { size - from } else { ai_page_max_items() };
    let kept: usize = fill_count(sizes, from, left, head_bytes);
    let count: usize = if kept < 1 { 1 } else { kept };
    let slim: bool = count == 1 && has_slim && single_page_bytes > ai_single_item_bytes();
    return FitPage { slim: slim, start: from, end: from + count, next: next_page(from + count, size) };
}

pub fn fits_inline(sizes: &Vec<u64>) -> bool {
    let mut room: u64 = ai_inline_list_bytes() - 1;
    let mut i: usize = 0;
    while i < sizes.len() {
        let item: u64 = sizes[i];
        if item >= room { return false; }
        room = room - item - 1;
        i = i + 1;
    }
    return true;
}

pub fn default_path_kept(default_path: &str, path: &str) -> bool {
    return !(default_path == path);
}

pub fn folder_paths_kept(paths_bytes: u64) -> bool {
    return paths_bytes <= ai_folder_head_bytes();
}

pub fn preview_keep(present: bool, inline: bool, sizes: &Vec<u64>) -> Keep {
    if !present { return Keep::Absent; }
    if inline && fits_inline(sizes) { return Keep::Inline; }
    if sizes.len() > 0 { return Keep::Listed; }
    return Keep::Absent;
}

pub fn preview_side(excluded: usize, needs_value: usize, projects: usize, boards: usize) -> bool {
    return excluded > 0 || needs_value > 0 || projects > 0 || boards > 0;
}

pub fn preview_continue(side: bool, next: Option<usize>) -> bool {
    match next {
        Some(_) => { return true; }
        None => { return side; }
    }
}

fn has_feature(features: &Vec<String>, name: &str) -> bool {
    let mut i: usize = 0;
    while i < features.len() {
        if features[i].as_str() == name { return true; }
        i = i + 1;
    }
    return false;
}

fn kind_ok(features: &Vec<String>, kind: Kind) -> bool {
    match kind {
        Kind::Sessions => { return has_feature(features, "transfer-sessions"); }
        Kind::PaneSets => { return has_feature(features, "transfer-pane-sets"); }
        Kind::Folder => { return has_feature(features, "transfer-folder"); }
        Kind::Skills => { return has_feature(features, "transfer-skills"); }
        Kind::Mcp => { return has_feature(features, "transfer-mcp"); }
        Kind::Themes => { return has_feature(features, "transfer-themes"); }
        Kind::Notes => { return true; }
        Kind::Boards => { return true; }
    }
}

pub fn peer_check(connected: bool, features: &Vec<String>, kind: Option<Kind>, permission_full: bool, participant: bool) -> Peer {
    if !connected { return Peer::Offline; }
    if !has_feature(features, "transfer") { return Peer::Outdated; }
    match kind {
        Some(wanted) => { if !kind_ok(features, wanted) { return Peer::Outdated; } }
        None => {}
    }
    if !permission_full || participant { return Peer::Denied; }
    return Peer::Ok;
}

pub fn error_code(transfer_error: &str, app_action_code: &str, code: &str, i18n_key: &str) -> TransferError {
    if (transfer_error == "peer-offline") || (app_action_code == "computer-disconnected") || (app_action_code == "computer-not-found") { return TransferError::PeerOffline; }
    if transfer_error == "peer-outdated" { return TransferError::PeerOutdated; }
    if transfer_error == "denied" { return TransferError::Denied; }
    if code == "too-large" { return TransferError::TooLarge; }
    if (code == "transfer-undo-blocked") || (i18n_key == "transfer.undoBlocked") { return TransferError::UndoBlocked; }
    return TransferError::Failed;
}

pub fn progress_action(cancelled: bool, last: i64, now: i64, has_timer: bool) -> Progress {
    if cancelled { return Progress::Ignore; }
    let wait: i64 = (progress_ms() as i64) - (now - last);
    if wait <= 0 && !has_timer { return Progress::SendNow; }
    if has_timer { return Progress::QueueOnly; }
    return Progress::Delay(wait as u64);
}
