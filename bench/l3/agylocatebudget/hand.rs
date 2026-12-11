const LOCATE_RUN_BUDGET_MS: i64 = 5000;

pub fn locate_budget(timeout: i64, start: i64, now: i64) -> i64 {
    let elapsed = now - start;
    let remaining = timeout - elapsed;
    if remaining < LOCATE_RUN_BUDGET_MS {
        remaining
    } else {
        LOCATE_RUN_BUDGET_MS
    }
}
