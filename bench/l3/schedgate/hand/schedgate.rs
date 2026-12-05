pub fn undecided_poll_ms() -> i64 {
    return 1000;
}

pub fn undecided_max_polls() -> i64 {
    return 30;
}

pub fn recovery_undecided_ms() -> i64 {
    return 5000;
}

pub fn recovery_undecided_max() -> i64 {
    return 6;
}

pub fn action_code(has_item: bool, has_script: bool, repeat_kind: i64,
                   paused: bool, done: bool, done_reason_once: bool) -> i64
{
    if !has_item || !has_script || repeat_kind == 1 {
        return 0;
    }
    if !paused && (!done || (repeat_kind == 0 && done_reason_once)) {
        return 2;
    }
    return 1;
}

pub fn ingest_code(has_item: bool, has_script_on: bool, paused: bool, done: bool) -> i64
{
    if !has_item || !has_script_on {
        return 0;
    }
    if !paused && !done {
        return 2;
    }
    return 1;
}

pub fn connector_code(has_item: bool, has_script_on: bool, source_is_connector: bool,
                      paused: bool, done: bool) -> i64
{
    if !has_item || !has_script_on || !source_is_connector {
        return 0;
    }
    if !paused && !done {
        return 2;
    }
    return 1;
}

pub fn connector_uses_cwd(has_cwd: bool, cwd: &str) -> bool
{
    return has_cwd && cwd.len() > 0;
}

pub fn settle_step(state: i64, closing: bool, polls: i64) -> i64
{
    if state != 2 {
        return state;
    }
    if closing || polls >= undecided_max_polls() {
        return 1;
    }
    return 2;
}

pub fn recovery_step(state: i64, old_polls: i64) -> Vec<i64>
{
    let polls = old_polls + 1;
    let mut result = Vec::new();
    if state != 2 || polls > recovery_undecided_max() {
        result.push(0);
        result.push(0);
        return result;
    }
    result.push(1);
    result.push(polls);
    return result;
}
