const GONE: i64 = 1;
const RUNNING: i64 = 2;
const THREAD_REQUESTS: i64 = 3;
const THREAD_DRAFT: i64 = 4;
const THREAD_ATTACHMENTS: i64 = 5;
const THREAD_CHANGED: i64 = 6;
const THREAD_LINKED: i64 = 7;
const PROJECT_EXISTED: i64 = 8;
const PROJECT_CHATS: i64 = 9;
const PROJECT_SOURCES: i64 = 10;
const PROJECT_FOLDERS: i64 = 11;
const PROJECT_RULES: i64 = 12;
const PROJECT_CHANGED: i64 = 13;
const PROJECT_LINKED: i64 = 14;
const MCP_APPLIED: i64 = 15;
const MCP_CALLED: i64 = 16;
const MCP_CHANGED: i64 = 17;
const MEMORY_CHANGED: i64 = 20;
const UNKNOWN: i64 = 21;

pub fn undo_order(kinds: &[i64], seqs: &[i64]) -> Vec<i64> {
    let n: usize = kinds.len();
    let mut order: Vec<i64> = Vec::with_capacity(n);
    let mut i: usize = 0;
    while i < n {
        let kind: i64 = kinds[i];
        if 0 <= kind && kind <= 3 {
            order.push(i as i64);
            let mut at: usize = order.len() - 1;
            while at > 0 {
                let previous: usize = order[at - 1] as usize;
                if kinds[previous] < kind || (kinds[previous] == kind && seqs[previous] >= seqs[i]) {
                    break;
                }
                order[at] = previous as i64;
                order[at - 1] = i as i64;
                at = at - 1;
            }
        }
        i = i + 1;
    }
    return order;
}

pub fn is_open(created: bool, undone: bool) -> bool {
    return created && !undone;
}

pub fn is_target(created: bool, undone: bool, skipped_gone: bool) -> bool {
    return is_open(created, undone) && !skipped_gone;
}

pub fn empty_value(kind: i64, count: i64) -> bool {
    if kind == 0 { return true; }
    if kind == 1 || kind == 2 { return count == 0; }
    return false;
}

pub fn foreign_field(allowed: &[bool], empty: &[bool]) -> i64 {
    let mut i: usize = 0;
    while i < allowed.len() {
        if !allowed[i] && !empty[i] { return i as i64; }
        i = i + 1;
    }
    return -1;
}

pub fn thread_fields(allowed: &[bool], empty: &[bool], attach: &[bool]) -> i64 {
    let mut attachments: bool = false;
    let mut changed: bool = false;
    let mut i: usize = 0;
    while i < allowed.len() {
        if !allowed[i] && !empty[i] {
            if attach[i] { attachments = true; } else { changed = true; }
        }
        i = i + 1;
    }
    if attachments { return 2; }
    if changed { return 1; }
    return 0;
}

fn find(text: &[u8], start: usize, end: usize, byte: u8) -> usize {
    let mut at: usize = start;
    while at < end {
        if text[at] == byte { return at; }
        at = at + 1;
    }
    return at;
}

fn equal(a: &[u8], lo: usize, hi: usize, b: &[u8], other: usize, stop: usize) -> bool {
    if hi - lo != stop - other { return false; }
    let mut i: usize = 0;
    while i < hi - lo {
        if a[lo + i] != b[other + i] { return false; }
        i = i + 1;
    }
    return true;
}

pub fn judge_thread(found: bool, blocked: bool, bad_turns: bool, draft_nonblank: bool, attachments: bool, changed: bool,
                    baseline_object: bool, baseline_same: bool, source_ref: &str, folder_nonempty: bool,
                    origin_present: bool, origin_thread: &str, imported_at: i64, started_at: i64, path_same: bool,
                    slot_count: i64, slot_present: bool, slot_thread: &str, slot_last_ok: bool,
                    linked_ref: bool, linked_store: bool) -> i64 {
    if !found { return GONE; }
    if blocked { return RUNNING; }
    if bad_turns { return THREAD_REQUESTS; }
    if draft_nonblank { return THREAD_DRAFT; }
    if attachments { return THREAD_ATTACHMENTS; }
    if changed { return THREAD_CHANGED; }
    if !baseline_object { return THREAD_CHANGED; }
    if !baseline_same { return THREAD_CHANGED; }
    let source: &[u8] = source_ref.as_bytes();
    let n: usize = source.len();
    let split: usize = find(source, 0, n, 10);
    if split + 1 >= n || !folder_nonempty { return UNKNOWN; }
    let from: usize = split + 1;
    if !origin_present || !equal(source, from, n, origin_thread.as_bytes(), 0, origin_thread.len()) || imported_at < started_at {
        return THREAD_CHANGED;
    }
    if !path_same { return THREAD_CHANGED; }
    if slot_count != 1 || !slot_present || !equal(source, from, n, slot_thread.as_bytes(), 0, slot_thread.len()) || !slot_last_ok {
        return THREAD_CHANGED;
    }
    if linked_ref || linked_store { return THREAD_LINKED; }
    return 0;
}

pub fn judge_mcp(found: bool, applied: bool, called: bool, baseline_object: bool, baseline_same: bool,
                 tools_nonempty: bool, secret_lost: bool) -> i64 {
    if !found { return GONE; }
    if applied { return MCP_APPLIED; }
    if called { return MCP_CALLED; }
    if !baseline_object { return MCP_CHANGED; }
    if !baseline_same { return MCP_CHANGED; }
    if tools_nonempty { return MCP_CHANGED; }
    if secret_lost { return MCP_CHANGED; }
    return 0;
}

pub fn judge_memory(found: bool, rev_is_number: bool, rev_equal: bool) -> i64 {
    if !found { return GONE; }
    if rev_is_number && rev_equal { return 0; }
    return MEMORY_CHANGED;
}

pub fn judge_project(found: bool, created_at: i64, started_at: i64, chats_outside: bool, sources: bool, folders: bool,
                     rules_state: i64, foreign_index: i64, name_differs: bool, path_differs: bool,
                     worktrees: i64, schedules: i64, browser_keys: i64, checkpoints: i64, github_prs: i64,
                     rule_targets: i64, delegations: i64, memory_project: bool, doc_comments: bool,
                     mcp_scope: bool, skill_scope: bool, participants: i64, coedit_busy: bool) -> i64 {
    if !found { return GONE; }
    if created_at < started_at { return PROJECT_EXISTED; }
    if chats_outside { return PROJECT_CHATS; }
    if sources { return PROJECT_SOURCES; }
    if folders { return PROJECT_FOLDERS; }
    if rules_state == 1 { return PROJECT_RULES; }
    if foreign_index >= 0 || name_differs || path_differs { return PROJECT_CHANGED; }
    if worktrees > 0 || schedules > 0 || browser_keys > 0 || checkpoints > 0 || github_prs > 0
       || rule_targets > 0 || delegations > 0 { return PROJECT_LINKED; }
    if memory_project || doc_comments || mcp_scope || skill_scope || participants > 0 || coedit_busy {
        return PROJECT_LINKED;
    }
    if rules_state == 2 { return UNKNOWN; }
    return 0;
}
