pub fn next_delay(delay: i64) -> i64
{
    let doubled: i64 = delay * 2;
    if doubled > 10000 { return 10000; }
    return doubled;
}

pub fn poll_step(read_ok: bool, is_current: bool, failed_ms: i64, delay: i64, active: bool, delegations: bool, ending: bool, storage_error: bool) -> i64
{
    let mut next: i64 = delay;
    if read_ok {
        next = 1000;
    } else {
        if !is_current { return 0; } if failed_ms >= 120000 { return 1; }
        next = next_delay(next);
    }
    if !is_current { return 0; }
    if !read_ok || active || delegations || ending { return next; }
    if storage_error { return 3; } return 2;
}

pub fn schedule_gate(has_status: bool, applying: bool) -> i64
{
    if !has_status { return 1; }
    if applying { return 2; }
    return 0;
}

pub fn restart_gate(kind: i64, update_ready: bool, has_restart: bool) -> i64
{
    if kind == 1 {
        if !update_ready { return 1; }
        return 0;
    }
    if !has_restart { return 2; }
    return 0;
}
