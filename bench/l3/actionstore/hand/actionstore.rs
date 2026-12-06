pub fn claim_state(fresh: bool, saved_code: i64) -> i64 {
    if fresh {
        return 0;
    }
    if saved_code == 1 || saved_code == 2 || saved_code == 3 {
        return saved_code;
    }
    0
}

pub fn insert_event_allowed(open_exists: bool) -> bool {
    !open_exists
}

pub fn close_events_guard(n_states: i64) -> bool {
    n_states > 0
}

pub fn close_trim_needed(closed: i64) -> bool {
    closed > 0
}

pub fn update_trim_needed(state_code: i64) -> bool {
    state_code == 3
}

pub fn ai_accept_plan(fresh: bool, count_present: bool, count: i64) -> i64 {
    if !fresh {
        return -1;
    }
    if count_present {
        return count + 1;
    }
    1
}

pub fn ai_used_count(count_present: bool, count: i64) -> i64 {
    if count_present {
        return count;
    }
    0
}

pub fn answer_verdict(has_event: bool, state_code: i64) -> i64 {
    if has_event && state_code == 2 {
        return 1;
    }
    0
}
