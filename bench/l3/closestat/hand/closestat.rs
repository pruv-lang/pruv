pub fn ending(
    turn_ids: &[String],
    completed: &[bool],
    run_from: &[i64],
    run_to: &[i64],
    run_turn: &[String],
    compaction: &[bool],
) -> i64 {
    let mut count = 0;
    let mut r = 0;
    while r < run_turn.len() {
        if !compaction[r] {
            let start = run_from[r];
            let end = run_to[r];
            let mut i = end;
            let target = run_turn[r].as_str();
            while i > start && turn_ids[(i - 1) as usize].as_str() != target {
                i -= 1;
            }
            if i > start && completed[(i - 1) as usize] {
                count += 1;
            }
        }
        r += 1;
    }
    count
}

pub fn active_total(active: i64, preparing: i64, exporting: bool) -> i64 {
    let base = active + preparing;
    if exporting {
        return base + 1;
    }
    base
}

pub fn temporary_count(temporary: &[bool]) -> i64 {
    let mut count = 0;
    let mut i = 0;
    while i < temporary.len() {
        if temporary[i] {
            count += 1;
        }
        i += 1;
    }
    count
}

pub fn stricter_count(override_code: &[i64], run_as: &[bool], assistant: &[bool]) -> i64 {
    let mut count = 0;
    let mut i = 0;
    while i < override_code.len() {
        let code = override_code[i];
        if code != -1 && code != 0 && !run_as[i] && !assistant[i] {
            count += 1;
        }
        i += 1;
    }
    count
}
