pub struct CardPlan {
    pub line: i64,
    pub pending_buttons: bool,
    pub now_disabled: bool,
    pub cancel_disabled: bool,
    pub no_account: bool,
    pub other_button: bool,
    pub other_disabled: bool,
    pub repaint: bool,
}

pub fn state_code(limited_now: bool, blocks: bool, state: i64) -> i64 {
    if limited_now { return if blocks { 0 } else { 1 }; }
    if state == 1 || state == 5 { return 2; }
    if state == 4 { return 3; }
    return 4;
}

pub fn unusable(blocks: bool, state: i64) -> bool {
    return blocks || state == 4;
}

pub fn default_is_metered(kind: i64) -> bool {
    return kind == 1 || kind == 2;
}

pub fn other_accounts(ids: &[String], mode: i64, current: &str) -> Vec<i64> {
    let mut out = Vec::new();
    if mode != 1 { out.push(0); }
    let mut i: usize = 0;
    while i < ids.len() {
        if mode != 2 || ids[i] != current { out.push(i as i64 + 1); }
        i = i + 1;
    }
    return out;
}

pub fn account_verdict(keep: &[i64], metered: &[bool], states: &[i64], blocks: &[bool]) -> i64 {
    let mut found = false;
    let mut i: usize = 0;
    while i < keep.len() {
        let index = keep[i];
        if index >= 0 && index < states.len() as i64 {
            let j = index as usize;
            if !metered[j] {
                if !unusable(blocks[j], states[j]) { return 2; }
                found = true;
            }
        }
        i = i + 1;
    }
    return if found { 1 } else { 0 };
}

fn key_code(state: i64, metered: bool, credit: bool, blocks: bool) -> i64 {
    let flags = (if metered { 4 } else { 0 }) + (if credit { 2 } else { 0 })
        + (if blocks { 1 } else { 0 });
    return state.wrapping_mul(8).wrapping_add(flags);
}

pub fn key_codes(states: &[i64], metered: &[bool], credit: &[bool], blocks: &[bool]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut i: usize = 0;
    while i < states.len() {
        out.push(key_code(states[i], metered[i], credit[i], blocks[i]));
        i = i + 1;
    }
    return out;
}

pub fn times_max() -> i64 {
    return 64;
}

fn insert_time(mut out: Vec<i64>, at: i64, _now: i64) -> Vec<i64> {
    let mut i: usize = 0;
    while i < out.len() && out[i] < at {
        i = i + 1;
    }
    if i < out.len() && out[i] == at { return out; }
    if i == times_max() as usize { return out; }
    if out.len() < times_max() as usize { out.push(at); }
    let mut j = out.len() - 1;
    while j > i {
        let previous = out[j - 1];
        out[j] = previous;
        j = j - 1;
    }
    out[i] = at;
    return out;
}

pub fn repaint_update(times: &[i64], now: i64, blocks: &[bool], next_at: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut i: usize = 0;
    while i < times.len() {
        if times[i] > now { out = insert_time(out, times[i], now); }
        i = i + 1;
    }
    let mut j: usize = 0;
    while j < next_at.len() {
        if blocks[j] && next_at[j] > now { out = insert_time(out, next_at[j], now); }
        j = j + 1;
    }
    return out;
}

pub fn timer_delay(times: &[i64], now: i64, has_timer: bool, armed_at: i64) -> i64 {
    if times.len() == 0 { return -1; }
    let earliest = times[0];
    if has_timer && earliest == armed_at { return -1; }
    if earliest <= now { return 1; }
    let wait = earliest - now;
    if wait >= 2147483646 { return 2147483647; }
    return wait + 1;
}

pub fn turn_reset_source(usage_limit: bool, ids: &[String], account_id: &str) -> i64 {
    if !usage_limit { return -2; }
    if account_id.len() == 0 { return -1; }
    let mut i: usize = 0;
    while i < ids.len() {
        if ids[i] == account_id { return i as i64; }
        i = i + 1;
    }
    return -2;
}

pub fn recovery_key(failed_status: bool, usage_limit_failure: bool, is_last: bool) -> i64 {
    let limited = failed_status && usage_limit_failure;
    if is_last { return if limited { 7 } else { 2 }; }
    return if limited { 1 } else { -1 };
}

pub fn any_running(statuses: &[i64]) -> bool {
    let mut i: usize = 0;
    while i < statuses.len() {
        let status = statuses[i];
        if status == 0 || status == 1 || status == 2 { return true; }
        i = i + 1;
    }
    return false;
}

pub fn card_plan(
    is_last: bool, has_pending_for_turn: bool, pending_kind: i64, has_end: bool,
    status: i64, persistence_error: bool, copied: bool, temporary: bool, run_as: bool,
    running: bool, usage_limit: bool, account_verdict: i64, blocked: bool,
    busy_now: bool, busy_cancel: bool, busy_account: bool
) -> CardPlan {
    let pending = is_last && has_pending_for_turn;
    let line = if pending {
        if pending_kind == 0 { 1 } else if pending_kind == 1 { 2 } else { 3 }
    } else if has_end { 4 } else { 0 };
    let repaint = usage_limit && is_last && status == 4 && !persistence_error
        && !copied && !temporary && !run_as && !running;
    let other_button = repaint && account_verdict == 2;
    return CardPlan {
        line: line,
        pending_buttons: pending,
        now_disabled: pending && (blocked || busy_now),
        cancel_disabled: pending && (blocked || busy_cancel),
        no_account: repaint && account_verdict == 1,
        other_button: other_button,
        other_disabled: other_button && (blocked || busy_account),
        repaint: repaint,
    };
}

pub fn bubble_kind(has_auto: bool, has_recovery: bool, kind: i64) -> i64 {
    if has_auto { return 0; }
    if !has_recovery { return -1; }
    return kind + 1;
}
