type Display = (i64, i64, i64, i64, i64, i64);

fn detail_of(time_minutes: i64, delegations: i64, commands: i64, reviews: i64, checks: i64) -> Display {
    (2, time_minutes, delegations, commands, reviews, checks)
}

pub fn row_detail(
    size: i64, has_open: bool, open_unlimited: bool,
    unit_time: i64, unit_delegations: i64, unit_commands: i64, unit_reviews: i64, unit_checks: i64,
    open_time: i64, open_delegations: i64, open_commands: i64, open_reviews: i64, open_checks: i64,
) -> Display {
    if has_open && open_unlimited {
        return (1, 0, 0, 0, 0, 0);
    }
    if size == 0 {
        return (0, 0, 0, 0, 0, 0);
    }
    if has_open && size == 1 {
        return (1, 0, 0, 0, 0, 0);
    }
    if !has_open {
        return detail_of(
            unit_time * size, unit_delegations * size, unit_commands * size,
            unit_reviews * size, unit_checks * size,
        );
    }
    let unit = [unit_time, unit_delegations, unit_commands, unit_reviews, unit_checks];
    let existing = [open_time, open_delegations, open_commands, open_reviews, open_checks];
    let mut next = existing;
    let mut changed = false;
    for key in 0..5 {
        let raised = unit[key] * size;
        if raised > next[key] {
            next[key] = raised;
            changed = true;
        }
    }
    if changed {
        detail_of(next[0], next[1], next[2], next[3], next[4])
    } else {
        (1, 0, 0, 0, 0, 0)
    }
}
