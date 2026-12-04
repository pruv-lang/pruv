// LMAP-EB hand Rust: Lair 38275d93 src/backend/app-action-names.ts (`WORK_FOLDERS_MAX`, `CARD_IDS_MAX`, `text`, the
// decision half of `actionTargetNames`) and the `ENGINE_LABELS` read of src/shared/contracts.ts:480, written as a Rust
// programmer would (README "Entries"): the host reads `args`, calls the probes in the TS order and calls these fns
// between them. Same pub fns in the same order as root.pruv.
use std::collections::{HashMap, HashSet};

// the insertion-ordered set of bench/l3/lib/ordset (a hash set plus the key order beside it)
struct OrdSet { set: HashSet<String>, order: Vec<String> }
fn os_new() -> OrdSet { OrdSet { set: HashSet::new(), order: Vec::new() } }
fn os_add(s: &mut OrdSet, k: String) -> bool {
    if s.set.contains(&k) { return false; }
    s.set.insert(k.clone());
    s.order.push(k);
    true
}

pub fn work_folders_max() -> i64 { 10 }

pub fn card_ids_max() -> i64 { 20 }

// `text(value)`: the host passes "" for a non-string
pub fn text(t: &str) -> bool { !t.is_empty() }

// action kind codes (README "Kinds"): 0 none, 1..15 the TS branches
pub fn action_kind(name: &str) -> i64 {
    if name == "notes.note-save" { return 1; }
    if name == "notes.note-delete" { return 2; }
    if name == "request.schedule-link" { return 3; }
    if name == "request.set-session-project" { return 4; }
    if name == "request.migrate-work-run" { return 5; }
    if name == "request.migrate-undo-run" { return 6; }
    if name == "request.import-summary-start" || name == "request.import-summary-decide" { return 7; }
    if name == "request.mcp-login" { return 8; }
    if name == "request.secret-store" { return 9; }
    if name == "request.mcp-save" { return 10; }
    if name == "request.transfer-pane-sets-inspect" { return 11; }
    if name == "request.transfer-pane-sets" { return 12; }
    if name == "boards.board-save-text" { return 14; }
    if name == "boards.board-attach" { return 15; }
    // `name.startsWith('boards.')`: a byte loop
    let b = name.as_bytes();
    let mut boards = b.len() >= 7;
    let mut i = 0;
    while boards && i < 7 {
        if b[i] as i64 != boards_prefix(i as i64) { boards = false; }
        i += 1;
    }
    if boards { return 13; }
    if name == "app.board-capture-screen" || name == "app.board-record" || name == "app.board-add-image" { return 13; }
    0
}

// the bytes of "boards."
fn boards_prefix(i: i64) -> i64 { b"boards."[i as usize] as i64 }

// `key.split('/')[0]`: the byte end of the text before the first '/'
pub fn secret_server(key: &str) -> i64 {
    let b = key.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i] != b'/' { i += 1; }
    i as i64
}

// `b` is byte `i` of "paneSet:"
pub fn pane_byte(i: i64, b: i64) -> bool { b"paneSet:"[i as usize] as i64 == b }

// `key.startsWith('paneSet:')`: the byte end of the prefix, -1 without it
pub fn pane_set_id(key: &str) -> i64 {
    let b = key.as_bytes();
    if b.len() < 8 { return -1; }
    let mut i = 0;
    while i < 8 {
        if !pane_byte(i as i64, b[i] as i64) { return -1; }
        i += 1;
    }
    8
}

// ENGINE_LABELS keys: 0 codex .. 9 cursor, 10 none (retired), -1 not a key
pub fn engine_code(raw: &str) -> i64 {
    if raw == "codex" { return 0; }
    if raw == "claude" { return 1; }
    if raw == "grok" { return 2; }
    if raw == "agy" { return 3; }
    if raw == "opencode" { return 4; }
    if raw == "kiro" { return 5; }
    if raw == "qwen" { return 6; }
    if raw == "gemini" { return 7; }
    if raw == "copilot" { return 8; }
    if raw == "cursor" { return 9; }
    if raw == "none" { return 10; }
    -1
}

// `ENGINE_LABELS[to] ?? to`
pub fn engine_label(code: i64, raw: &str) -> String {
    if code == 0 { return String::from("Codex"); }
    if code == 1 { return String::from("Claude"); }
    if code == 2 { return String::from("Grok"); }
    if code == 3 { return String::from("Antigravity"); }
    if code == 4 { return String::from("OpenCode"); }
    if code == 5 { return String::from("Kiro"); }
    if code == 6 { return String::from("Qwen Code"); }
    if code == 7 { return String::from("Gemini CLI"); }
    if code == 8 { return String::from("GitHub Copilot"); }
    if code == 9 { return String::from("Cursor"); }
    if code == 10 { return String::new(); }
    String::from(raw)
}

// `${name} — ${path}`
pub fn project_label(name: &str, path: &str) -> String {
    let mut out = String::with_capacity(name.len() + path.len() + 5);
    out.push_str(name);
    out.push_str(" — ");
    out.push_str(path);
    out
}

// `boardIds.add(id)`
fn add_id(s: &mut OrdSet, id: &str) -> bool { os_add(s, String::from(id)) }

// the board id set in insertion order: the three ids when text, then the card boards as the probe gave them
pub fn board_ids(board: &str, from: &str, to: &str, card_boards: &[String]) -> Vec<String> {
    let mut s = os_new();
    if text(board) { add_id(&mut s, board); }
    if text(from) { add_id(&mut s, from); }
    if text(to) { add_id(&mut s, to); }
    let mut i = 0;
    while i < card_boards.len() {
        add_id(&mut s, card_boards[i].as_str());
        i += 1;
    }
    s.order
}

// `found.get(id) ?? ''` per id in order
pub fn board_names(order: &[String], found: &HashMap<String, String>) -> Vec<String> {
    let mut out = Vec::with_capacity(order.len());
    let mut i = 0;
    while i < order.len() {
        match found.get(order[i].as_str()) {
            Some(v) => out.push(String::from(v.as_str())),
            None => out.push(String::new()),
        }
        i += 1;
    }
    out
}

fn is_space(b: u8) -> bool { b == 32 || (9..=13).contains(&b) }

// `item.trim()`, kept when non-empty: first-wins add to the ordered set
fn add_trimmed(s: &mut OrdSet, item: &str) -> bool {
    let b = item.as_bytes();
    let mut lo = 0;
    while lo < b.len() && is_space(b[lo]) { lo += 1; }
    let mut hi = b.len();
    while hi > lo && is_space(b[hi - 1]) { hi -= 1; }
    if hi > lo && item.is_char_boundary(lo) && item.is_char_boundary(hi) {
        return os_add(s, String::from(&item[lo..hi]));
    }
    false
}

// `[...new Set(names.map(item => item.trim()).filter(item => item))]` (ASCII trim, KD-1)
pub fn target_names(names: &[String]) -> Vec<String> {
    let mut s = os_new();
    let mut i = 0;
    while i < names.len() {
        add_trimmed(&mut s, names[i].as_str());
        i += 1;
    }
    s.order
}
