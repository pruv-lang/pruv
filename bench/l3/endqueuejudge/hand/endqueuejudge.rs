use std::collections::HashMap;

fn empty(text: &str) -> bool { return text.len() == 0; }
fn byte(text: &str, i: i64) -> i64 { return i64::from(text.as_bytes()[i as usize]); }
fn fold(c: i64, ignore_case: bool) -> i64 {
    if ignore_case && c >= 65 && c <= 90 { return c + 32; }
    return c;
}
fn contains(text: &str, needle: &str, ignore_case: bool) -> bool {
    let n: i64 = text.len() as i64;
    let m: i64 = needle.len() as i64;
    let mut i: i64 = 0;
    while i <= n - m {
        let mut j: i64 = 0;
        while j < m && fold(byte(text, i + j), ignore_case) == byte(needle, j) {
            j = j + 1;
        }
        if j == m { return true; }
        i = i + 1;
    }
    return false;
}
pub fn progress_i18n_code(has_i18n: bool) -> i64 {
    if has_i18n { return 1; }
    return 0;
}
pub fn next_note(has_blocks: bool, has_activity: bool, is_note: &Vec<bool>, has_detail: &Vec<bool>, details: &Vec<String>, titles: &Vec<String>, before: i64) -> i64 {
    if has_blocks || !has_activity { return -1; }
    let mut i: i64 = before;
    if i < 0 { i = 0; }
    if i > is_note.len() as i64 { i = is_note.len() as i64; }
    while i > 0 {
        i = i - 1;
        if is_note[i as usize] {
            if has_detail[i as usize] {
                if contains(&details[i as usize], "LAIR_", false) { return i; }
            } else if contains(&titles[i as usize], "LAIR_", false) { return i; }
        }
    }
    return -1;
}
pub fn overflow_code(failure_is_cw: bool, text: &str) -> i64 {
    if !failure_is_cw || empty(text) { return 0; }
    if contains(text, "autocompact is thrashing", true) { return 1; }
    if (contains(text, "prompt is too long", true)
        || contains(text, "exceeds the context", true)
        || contains(text, "exceeds the available context", true)
        || contains(text, "too many tokens", true)
        || contains(text, "context length exceeded", true)
        || contains(text, "context window exceeded", true))
        && !contains(text, "output", true) { return 1; }
    return 0;
}
pub fn status_code(is_unknown_err: bool, is_abort_err: bool) -> i64 {
    if is_unknown_err { return 0; }
    if is_abort_err { return 1; }
    return 2;
}
pub fn error_i18n_code(has_wire: bool) -> i64 {
    if has_wire { return 1; }
    return 0;
}
pub fn cause_code(is_engine_failure: bool, has_cause: bool, local: bool, failure_is_cw: bool, text: &str) -> i64 {
    if !is_engine_failure { return 0; }
    if has_cause { return 1; }
    if local && overflow_code(failure_is_cw, text) == 1 { return 2; }
    return 0;
}
fn equal(a: &str, b: &str) -> bool { return a == b; }
fn find_back(ids: &Vec<String>, key: &str) -> i64 {
    let mut i: i64 = ids.len() as i64;
    while i > 0 {
        i = i - 1;
        if equal(&ids[i as usize], key) { return i; }
    }
    return -1;
}
pub fn origin_chain(ids: &Vec<String>, next_ids: &Vec<String>, start: i64) -> i64 {
    if empty(&next_ids[start as usize]) { return 2 * start; }
    let mut visited: Vec<bool> = Vec::new();
    let mut i: i64 = 0;
    while i < ids.len() as i64 {
        visited.push(false);
        i = i + 1;
    }
    let mut head: i64 = start;
    let mut remaining: i64 = ids.len() as i64;
    while remaining > 0 {
        visited[head as usize] = true;
        if empty(&next_ids[head as usize]) { return 2 * head; }
        let found: i64 = find_back(ids, &next_ids[head as usize]);
        if found < 0 { return 2 * head + 1; }
        if visited[found as usize] { return 2 * head; }
        head = found;
        remaining = remaining - 1;
    }
    return 2 * head;
}
pub fn human_steer(delivery_lens: &Vec<i64>, sending: &Vec<bool>, via_ai: &Vec<bool>) -> bool {
    let mut i: i64 = 0;
    while i < delivery_lens.len() as i64 {
        if delivery_lens[i as usize] == 0 && !sending[i as usize] && !via_ai[i as usize] { return true; }
        i = i + 1;
    }
    return false;
}
pub fn origin_code(completed: bool, plan_pending: bool, human_steer_turn: bool, human_steer_head: bool, head_via_ai: bool, head_delivery_only: bool) -> i64 {
    if !completed || plan_pending || human_steer_turn || human_steer_head { return 0; }
    if head_via_ai { return 1; }
    if head_delivery_only { return 2; }
    return 3;
}
pub fn notice_kind(status: i64) -> i64 {
    if status == 1 { return 0; }
    if status == 0 { return 1; }
    if status == 2 { return 2; }
    return 3;
}
pub fn notice_flags(status: i64, plan_pending: bool, auto: bool) -> i64 {
    if status != 0 { return 0; }
    return progress_i18n_code(plan_pending) + 2 * progress_i18n_code(auto);
}
pub fn result_body_code(has_line: bool) -> i64 {
    if has_line { return 1; }
    return 0;
}
pub fn failed_i18n_code(has_error_line: bool, has_error: bool, has_i18n: bool) -> i64 {
    if !has_error_line { return 0; }
    if !has_error || !has_i18n { return 1; }
    return 2;
}
pub fn hold_after(status: i64, waiting: bool) -> i64 {
    if waiting { return 0; }
    if status == 1 { return 1; }
    if status == 2 { return 2; }
    return 3;
}
pub fn recovery_hold_reason() -> String { return "자동으로 이어 가기를 기다리고 있어.".to_owned(); }
pub fn recovery_failed_hold_reason() -> String { return "앞 요청이 실패해 멈춰 뒀어.".to_owned(); }
pub fn hold_text(code: i64) -> String {
    if code == 0 { return "자동으로 이어 가기를 기다리고 있어.".to_owned(); }
    if code == 1 { return "중지해서 멈춰 뒀어.".to_owned(); }
    if code == 2 { return "앞 요청의 결과를 확인하지 못해 멈춰 뒀어.".to_owned(); }
    return "앞 요청이 실패해 멈춰 뒀어.".to_owned();
}
pub fn hold_key(code: i64) -> String {
    if code == 0 { return "wireWork.held.recoveryWaiting".to_owned(); }
    if code == 1 { return "wireWork.held.stopped".to_owned(); }
    if code == 2 { return "wireWork.held.previousUnknown".to_owned(); }
    return "wireWork.held.previousFailed".to_owned();
}
fn later(a: &str, b: &str) -> bool {
    let mut i: i64 = 0;
    while i < a.len() as i64 && i < b.len() as i64 {
        if byte(a, i) != byte(b, i) { return byte(a, i) > byte(b, i); }
        i = i + 1;
    }
    return a.len() > b.len();
}
pub fn queued_only_after_end(status: i64, completed_at: &str, states: &Vec<i64>, delivery: &Vec<bool>, created: &Vec<String>) -> bool {
    if status != 1 || empty(completed_at) { return false; }
    let mut seen: bool = false;
    let mut i: i64 = 0;
    while i < states.len() as i64 {
        if states[i as usize] == 0 {
            if delivery[i as usize] || !later(&created[i as usize], completed_at) { return false; }
            seen = true;
        }
        i = i + 1;
    }
    return seen;
}
fn hold_reason_matches(key: i64, expected_key: i64, reason: &str, expected_reason: &str) -> bool {
    if key == -1 { return equal(reason, expected_reason); }
    return key == expected_key;
}
pub fn release_hold(states: &Vec<i64>, held_for: &Vec<String>, origin: &str, key_codes: &Vec<i64>, reasons: &Vec<String>) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut i: i64 = 0;
    while i < states.len() as i64 {
        if states[i as usize] == 1 && equal(&held_for[i as usize], origin)
            && hold_reason_matches(key_codes[i as usize], 0, &reasons[i as usize], "자동으로 이어 가기를 기다리고 있어.") {
            out.push(i);
        }
        i = i + 1;
    }
    return out;
}
pub fn hold_for_recovery(states: &Vec<i64>, delivery: &Vec<bool>, held_for: &Vec<String>, key_codes: &Vec<i64>, reasons: &Vec<String>) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut i: i64 = 0;
    while i < states.len() as i64 {
        if delivery[i as usize] && states[i as usize] == 1 && empty(&held_for[i as usize])
            && hold_reason_matches(key_codes[i as usize], 1, &reasons[i as usize], "앞 요청이 실패해 멈춰 뒀어.") {
            out.push(i);
        }
        i = i + 1;
    }
    return out;
}
pub fn cancel_recovery(has_recovery: bool, ids: &Vec<String>, turn_id: &str) -> i64 {
    if !has_recovery { return -2; }
    let mut i: i64 = 0;
    while i < ids.len() as i64 {
        if equal(&ids[i as usize], turn_id) { return i; }
        i = i + 1;
    }
    return -1;
}
pub fn refusal_code(prep: bool, engine_update: bool, admin: bool, children: bool) -> i64 {
    if prep { return 0; }
    if engine_update { return 1; }
    if admin { return 2; }
    if children { return 3; }
    return 4;
}
pub fn batch(states: &Vec<i64>, delivery: &Vec<bool>, solo: &Vec<bool>, origin_codes: &Vec<i64>, ai_written: &Vec<bool>, budget_codes: &Vec<i64>, unit_lens: &Vec<i64>, file_counts: &Vec<i64>, user_first: bool) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut length: i64 = 0;
    let mut files: i64 = 0;
    let mut first_user: i64 = -1;
    let mut pass: i64 = 0;
    let passes: i64 = 1 + progress_i18n_code(user_first);
    while pass < passes {
        let mut i: i64 = 0;
        while i < states.len() as i64 {
            if states[i as usize] == 0 && (!user_first || delivery[i as usize] == (pass == 1)) {
                if solo[i as usize] {
                    if out.len() == 0 { out.push(i); }
                    return out;
                }
                if first_user >= 0 && !delivery[i as usize]
                    && (origin_codes[first_user as usize] != origin_codes[i as usize] || ai_written[first_user as usize] != ai_written[i as usize]) { return out; }
                let units: i64 = unit_lens[i as usize];
                let count: i64 = file_counts[i as usize];
                let mut added: i64 = units;
                if out.len() > 0 {
                    if budget_codes[out[0] as usize] != budget_codes[i as usize] { return out; }
                    if units > 0 { added = added + 2; }
                    if length + added > 50000 || files + count > 16 { return out; }
                }
                out.push(i);
                length = length + added;
                files = files + count;
                if first_user < 0 && !delivery[i as usize] { first_user = i; }
            }
            i = i + 1;
        }
        pass = pass + 1;
    }
    return out;
}
pub fn head_item(delivery: &Vec<bool>) -> i64 {
    let mut i: i64 = 0;
    while i < delivery.len() as i64 {
        if !delivery[i as usize] { return i; }
        i = i + 1;
    }
    return 0;
}
pub fn ai_written_all(delivery: &Vec<bool>, ai_written: &Vec<bool>) -> bool {
    let mut seen: bool = false;
    let mut i: i64 = 0;
    while i < delivery.len() as i64 {
        if !delivery[i as usize] {
            if !ai_written[i as usize] { return false; }
            seen = true;
        }
        i = i + 1;
    }
    return seen;
}
pub fn spec_flags(has_receipts: bool, has_origin: bool, ai: bool, has_execution: bool, has_topic: bool, folder_wait: bool, has_mode: bool, has_plan_of: bool, has_revise_of: bool) -> i64 {
    let mut bits: i64 = progress_i18n_code(has_receipts) + 2 * progress_i18n_code(has_origin)
        + 4 * progress_i18n_code(ai) + 8 * progress_i18n_code(has_execution) + 16 * progress_i18n_code(has_topic);
    if folder_wait {
        bits = bits + 32 * progress_i18n_code(has_mode) + 64 * progress_i18n_code(has_plan_of) + 128 * progress_i18n_code(has_revise_of);
    }
    return bits;
}
fn attachment_slot(slots: &HashMap<String, i64>, id: &str) -> Option<i64> {
    slots.get(id).copied()
}

fn own(text: &str) -> String { return text.to_owned(); }
pub fn attach_dedup(ids: &Vec<String>) -> Vec<i64> {
    let mut slots: HashMap<String, i64> = HashMap::new();
    let mut out: Vec<i64> = Vec::new();
    let mut i: i64 = 0;
    while i < ids.len() as i64 {
        match attachment_slot(&slots, &ids[i as usize]) {
            Some(slot) => { out[slot as usize] = i; },
            None => {
                slots.insert(own(&ids[i as usize]), out.len() as i64);
                out.push(i);
            }
        }
        i = i + 1;
    }
    return out;
}
fn push_text(mut out: String, text: &str) -> String {
    out.push_str(text);
    return out;
}
pub fn text_join(texts: &Vec<String>) -> String {
    let mut out: String = String::new();
    let mut i: i64 = 0;
    while i < texts.len() as i64 {
        if texts[i as usize].len() as i64 > 524288 { return out; }
        if !empty(&texts[i as usize]) {
            if out.len() != 0 { out.push_str("\n\n"); }
            out = push_text(out, &texts[i as usize]);
        }
        i = i + 1;
    }
    return out;
}
pub fn supersede(ids: &Vec<String>, pending: &Vec<bool>, turn_id: &str) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut i: i64 = 0;
    while i < ids.len() as i64 {
        if pending[i as usize] && !equal(&ids[i as usize], turn_id) { out.push(i); }
        i = i + 1;
    }
    return out;
}
