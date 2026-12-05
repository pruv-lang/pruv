// Pure decisions from Lair 8bd72631.
#[allow(dead_code)]
fn status_running() -> i64 { 0 }
#[allow(dead_code)]
fn status_waiting_approval() -> i64 { 1 }
#[allow(dead_code)]
fn status_stopping() -> i64 { 2 }
#[allow(dead_code)]
fn status_completed() -> i64 { 3 }
#[allow(dead_code)]
fn status_failed() -> i64 { 4 }
#[allow(dead_code)]
fn status_interrupted() -> i64 { 5 }
#[allow(dead_code)]
fn status_unknown() -> i64 { 6 }
#[allow(dead_code)]
fn status_idle() -> i64 { 7 }

#[allow(dead_code)]
fn kind_worktree() -> i64 { 0 }
#[allow(dead_code)]
fn kind_copy() -> i64 { 1 }

#[allow(dead_code)]
fn stage_creating() -> i64 { 0 }
#[allow(dead_code)]
fn stage_preparing() -> i64 { 1 }
#[allow(dead_code)]
fn stage_setup_failed() -> i64 { 2 }
#[allow(dead_code)]
fn stage_ready() -> i64 { 3 }
#[allow(dead_code)]
fn stage_merging() -> i64 { 4 }
#[allow(dead_code)]
fn stage_recovery_needed() -> i64 { 5 }
#[allow(dead_code)]
fn stage_removed() -> i64 { 6 }
#[allow(dead_code)]
fn stage_broken() -> i64 { 7 }

#[allow(dead_code)]
fn dot_neutral() -> i64 { 0 }
#[allow(dead_code)]
fn dot_warn() -> i64 { 1 }
#[allow(dead_code)]
fn dot_live() -> i64 { 2 }
#[allow(dead_code)]
fn dot_info() -> i64 { 3 }
#[allow(dead_code)]
fn dot_danger() -> i64 { 4 }
#[allow(dead_code)]
fn dot_success() -> i64 { 5 }

#[allow(dead_code)]
fn text_ask_wait() -> i64 { 0 }
#[allow(dead_code)]
fn text_approval_wait() -> i64 { 1 }
#[allow(dead_code)]
fn text_browser_wait() -> i64 { 2 }
#[allow(dead_code)]
fn text_plan() -> i64 { 3 }
#[allow(dead_code)]
fn text_compact_summary() -> i64 { 4 }
#[allow(dead_code)]
fn text_compact_context() -> i64 { 5 }
#[allow(dead_code)]
fn text_replying() -> i64 { 6 }
#[allow(dead_code)]
fn text_stopping() -> i64 { 7 }
#[allow(dead_code)]
fn text_deleg_plain() -> i64 { 8 }
#[allow(dead_code)]
fn text_chip_queued() -> i64 { 9 }
#[allow(dead_code)]
fn text_held() -> i64 { 10 }
#[allow(dead_code)]
fn text_failed() -> i64 { 11 }
#[allow(dead_code)]
fn text_unknown() -> i64 { 12 }
#[allow(dead_code)]
fn text_stopped() -> i64 { 13 }
#[allow(dead_code)]
fn text_chip_idle() -> i64 { 14 }
#[allow(dead_code)]
fn text_chip_merged() -> i64 { 15 }
#[allow(dead_code)]
fn text_chip_done() -> i64 { 16 }

#[allow(dead_code)]
fn attention_plan() -> i64 { 1 }
#[allow(dead_code)]
fn attention_question() -> i64 { 2 }
#[allow(dead_code)]
fn attention_approval() -> i64 { 4 }
#[allow(dead_code)]
fn attention_browser_wait() -> i64 { 8 }

pub fn child_rows(parent_ids: &[String], temporary: &[bool], parent: &str) -> Vec<i64> {
    let mut out = Vec::new();
    if parent_ids.len() != temporary.len() || parent.is_empty() {
        return out;
    }
    let mut i = 0;
    while i < parent_ids.len() {
        if parent_ids[i] == parent && !temporary[i] {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

pub fn attention_mask(item_sessions: &[String], kinds: &[i64], session: &str) -> i64 {
    if item_sessions.len() != kinds.len() || session.is_empty() {
        return 0;
    }
    let mut mask = 0;
    let mut i = 0;
    while i < item_sessions.len() {
        if item_sessions[i] == session {
            let kind = kinds[i];
            if kind == 0 { mask |= attention_plan(); }
            if kind == 1 { mask |= attention_question(); }
            if kind == 2 { mask |= attention_approval(); }
            if kind == 3 { mask |= attention_browser_wait(); }
        }
        i += 1;
    }
    mask
}

pub fn worktree_pick(record_ids: &[String], id: &str) -> i64 {
    let mut i = record_ids.len();
    while i > 0 {
        i -= 1;
        if record_ids[i] == id {
            return i as i64;
        }
    }
    -1
}

pub fn sub_running(status: i64, compacting: bool) -> bool {
    status == status_running() || status == status_stopping() || compacting
}

pub fn mergeable(kind: i64, out_of_root: bool, stage: i64) -> bool {
    kind == kind_worktree() && !out_of_root && stage == stage_ready()
}

pub fn chip_state(
    status: i64, asking: bool, open_question: bool, compacting: bool, summarizing: bool,
    has_attention: bool, has_worktrees: bool, kinds: i64, delegating: i64,
    queued: i64, held: i64, merged_len: i64
) -> i64 {
    if status == status_waiting_approval() && asking {
        return dot_warn() * 100 + text_ask_wait();
    }
    if status == status_waiting_approval() {
        return dot_warn() * 100 + text_approval_wait();
    }
    if open_question {
        return dot_warn() * 100 + text_ask_wait();
    }
    if has_attention && (kinds & attention_browser_wait()) != 0 && status != status_running() && status != status_stopping() && !compacting {
        return dot_warn() * 100 + text_browser_wait();
    }
    if has_attention && (kinds & attention_plan()) != 0 {
        return dot_warn() * 100 + text_plan();
    }
    if has_attention && (kinds & attention_question()) != 0 {
        return dot_warn() * 100 + text_ask_wait();
    }
    if has_attention && (kinds & attention_approval()) != 0 {
        return dot_warn() * 100 + text_approval_wait();
    }
    if compacting && summarizing {
        return dot_live() * 100 + text_compact_summary();
    }
    if compacting {
        return dot_live() * 100 + text_compact_context();
    }
    if status == status_running() {
        return dot_live() * 100 + text_replying();
    }
    if status == status_stopping() {
        return dot_live() * 100 + text_stopping();
    }
    if delegating != 0 {
        return dot_live() * 100 + text_deleg_plain();
    }
    if queued != 0 {
        return dot_info() * 100 + text_chip_queued();
    }
    if held != 0 {
        return dot_info() * 100 + text_held();
    }
    if status == status_failed() {
        return dot_danger() * 100 + text_failed();
    }
    if status == status_unknown() {
        return dot_danger() * 100 + text_unknown();
    }
    if status == status_interrupted() {
        return dot_neutral() * 100 + text_stopped();
    }
    if status == status_idle() {
        return dot_neutral() * 100 + text_chip_idle();
    }
    if has_worktrees && merged_len > 0 {
        return dot_success() * 100 + text_chip_merged();
    }
    dot_neutral() * 100 + text_chip_done()
}
