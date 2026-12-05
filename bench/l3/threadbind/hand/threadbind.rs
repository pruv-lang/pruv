const EXTERNAL_FORKS_LIMIT: i64 = 20;

pub fn external_forks_limit() -> i64 {
    EXTERNAL_FORKS_LIMIT
}

pub fn bind_verdict(temporary: bool, has_before_id: bool, before_id: &str, new_id: &str,
                    before_fork: bool, dispatch_sent: bool, has_external: bool) -> i64 {
    if temporary || (has_before_id && before_id == new_id) {
        return 0;
    }
    let mut last = 0;
    if dispatch_sent {
        last = 2;
    } else if before_fork {
        last = 1;
    }
    let mut record = 0;
    if before_fork && has_external {
        record = 1;
    }
    1 + 2 * last + 8 * record
}

pub fn fork_keep(forks: &[String], new_id: &str) -> Vec<i64> {
    let mut kept = Vec::with_capacity((EXTERNAL_FORKS_LIMIT - 1) as usize);
    let mut i = forks.len() as i64;
    while i > 0 && (kept.len() as i64) < EXTERNAL_FORKS_LIMIT - 1 {
        i -= 1;
        if forks[i as usize] != new_id {
            kept.push(i);
        }
    }
    kept
}

pub fn thread_input_flags(has_fork: bool, has_rewind: bool) -> i64 {
    let mut flags = 0;
    if has_fork {
        flags += 1;
    }
    if has_rewind {
        flags += 2;
    }
    flags
}

pub fn compact_gate(has_fork: bool, has_rewind: bool) -> i64 {
    if has_fork {
        return 1;
    }
    if has_rewind {
        return 2;
    }
    0
}

pub fn without_usage_total(fields: i64) -> i64 {
    fields % 32 + (fields / 64 % 8) * 64
}

pub fn cost_base(has_before_id: bool, same_id: bool, has_total: bool) -> i64 {
    if !has_before_id {
        return 1;
    }
    if same_id && has_total {
        return 2;
    }
    0
}

pub fn cost_write(base: i64, not_smaller: bool) -> bool {
    base != 0 && not_smaller
}

pub fn usage_delta(base: i64, now: &[i64], prev: &[i64]) -> Vec<i64> {
    if base == 0 {
        return Vec::new();
    }
    let mut i = 0;
    while i < 4 {
        if base == 2 && now[i] < prev[i] {
            return Vec::new();
        }
        i += 1;
    }
    let mut delta = Vec::with_capacity(4);
    i = 0;
    while i < 4 {
        let mut value = now[i];
        if base == 2 {
            value -= prev[i];
        }
        delta.push(value);
        i += 1;
    }
    delta
}

pub fn write_back(has_bound_id: bool, bound_id: &str, thread_id: &str,
                  has_usage_total: bool) -> i64 {
    if !has_bound_id || bound_id != thread_id {
        return 0;
    }
    if has_usage_total {
        return 3;
    }
    1
}

pub fn handoff_reason(has_handoff: bool, omitted: i64, covers: i64) -> Vec<i64> {
    let mut code = 0;
    let mut covered = 0;
    let mut left = 0;
    if has_handoff {
        if omitted == 0 {
            code = 1;
        } else if covers >= omitted {
            code = 2;
            covered = omitted;
        } else {
            code = 3;
            covered = covers;
            left = omitted - covered;
        }
    }
    let mut result = Vec::with_capacity(3);
    result.push(code);
    result.push(covered);
    result.push(left);
    result
}

pub fn last_sent(has_execution: &[bool], pending: &[bool], app_exit: &[bool]) -> i64 {
    let mut i = has_execution.len() as i64;
    while i > 0 {
        i -= 1;
        if has_execution[i as usize] && !pending[i as usize] && !app_exit[i as usize] {
            return i;
        }
    }
    -1
}

pub fn summarizes_thread(engine: i64) -> bool {
    engine == 1
}

pub fn plan_choice(from: i64, to: i64, has_thread: bool, imported: bool, can_from: bool,
                   can_to: bool) -> i64 {
    if from >= 0 && has_thread && summarizes_thread(from) && !imported && can_from {
        return 0;
    }
    if can_to {
        return 1;
    }
    if from >= 0 && from != to {
        return 2;
    }
    3
}
