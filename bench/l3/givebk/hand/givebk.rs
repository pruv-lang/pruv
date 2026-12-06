pub fn idle_ms() -> i64 {
    return 120000;
}

pub fn publish_step_ms() -> i64 {
    return 5000;
}

pub fn due_at(last: i64) -> i64 {
    return last + idle_ms();
}

pub fn rearm_after(last: i64, now: i64) -> i64 {
    return due_at(last) - now;
}

pub fn fire_step(is_current: bool, closed: bool, last: i64, now: i64, has_published: bool, published: i64, touched: bool) -> i64 {
    if !is_current { return 0; }
    if closed { return 1; }
    let due: i64 = due_at(last);
    let left: i64 = due - now;
    if left > 0 {
        if has_published && published == due { return 2; }
        return 3;
    }
    if touched { return 4; } else { return 5; }
}

pub fn input_verdict(has_published: bool, published: i64, last: i64) -> i64 {
    let due: i64 = due_at(last);
    if has_published && due - published >= 5000 {
        return 1;
    }
    return 0;
}
