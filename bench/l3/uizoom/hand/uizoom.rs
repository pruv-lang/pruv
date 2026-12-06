pub fn zoom_saved_index(version_ok: bool, is_number: bool, table_index: i64, reset_index: i64) -> i64 {
    if version_ok && is_number && table_index >= 0 {
        table_index
    } else {
        reset_index
    }
}

pub fn zoom_step_index(current: i64, direction: i64, n_steps: i64, reset_index: i64) -> i64 {
    if direction == 0 {
        reset_index
    } else if direction > 0 && current < n_steps - 1 {
        current + 1
    } else if direction < 0 && current > 0 {
        current - 1
    } else {
        current
    }
}

pub fn zoom_set_index(is_number: bool, table_index: i64) -> i64 {
    if is_number && table_index >= 0 {
        table_index
    } else {
        -1
    }
}

pub fn zoom_change_plan(next: i64, current: i64) -> i64 {
    if next == current {
        0
    } else {
        1
    }
}

pub fn zoom_action_steps(browser_consumed: bool) -> bool {
    !browser_consumed
}
