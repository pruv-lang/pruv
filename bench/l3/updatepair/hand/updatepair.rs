pub fn side_of(phase: i64, flags: i64) -> i64 {
    if (flags & 7) != 0 || (flags & 8) == 0 {
        return 0;
    }
    if phase == 3 {
        return 1;
    }
    if phase == 4 || phase == 5 {
        return 2;
    }
    if phase == 6 {
        return 3;
    }
    return 0;
}

pub fn pair_plan(flags: i64, host_side: i64, own_side: i64) -> i64 {
    if (flags & 1) != 0 {
        return 0;
    }
    if (flags & 14) != 14 {
        return 4;
    }
    if host_side == 0 || own_side == 0 {
        return 4;
    }
    if host_side == 3 && own_side == 3 {
        return 3;
    }
    if host_side == 1 || own_side == 1 {
        return 1;
    }
    return 2;
}

pub fn keeps_apply_error(phase: i64) -> bool {
    return phase == 6 || phase == 4 || phase == 5;
}

pub fn judge_host(
    has_result: bool,
    same_job: bool,
    outcome_updated: bool,
    same_build: bool,
    confirmed: bool,
) -> i64 {
    if has_result && !same_job && !outcome_updated {
        return 1;
    }
    if !same_build && confirmed {
        return 0;
    }
    return 2;
}

pub fn give_up_ms() -> i64 {
    return 600000;
}

pub fn is_overdue(elapsed_ms: i64) -> bool {
    return elapsed_ms > give_up_ms();
}

pub fn before_state(same_flow: bool, overdue: bool) -> i64 {
    if !same_flow {
        return 0;
    }
    if overdue {
        return 1;
    }
    return 2;
}

pub fn after_state(same_flow: bool, overdue: bool, conn: i64) -> i64 {
    if !same_flow {
        return 0;
    }
    if overdue {
        return 1;
    }
    if conn == 0 {
        return 2;
    }
    if conn != 1 && conn != 2 && conn != 3 {
        return 3;
    }
    if conn == 1 {
        return 4;
    }
    return 5;
}

pub fn after_status(same_flow: bool, overdue: bool, has_status: bool, verdict: i64) -> i64 {
    if !same_flow {
        return 0;
    }
    if overdue {
        return 1;
    }
    if has_status && verdict == 1 {
        return 2;
    }
    if has_status && verdict == 0 {
        return 3;
    }
    return 4;
}

pub fn after_apply(ok: bool, has_pending: bool) -> bool {
    return !ok && !has_pending;
}

pub fn clears_notice(
    notice: i64,
    own_applying: bool,
    own_phase: i64,
    host_applying: bool,
    plan: i64,
) -> bool {
    return (notice == 5 && (own_applying || !keeps_apply_error(own_phase)))
        || (notice == 6 && (host_applying || plan != 3));
}
