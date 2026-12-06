// LMAP-PY. See README.md for host normalization and the judged ranges.

pub fn effect_code(result_code: i64) -> i64
{
    if result_code == 3 { return 2; }
    if result_code == 2 { return 1; }
    return 0;
}

pub fn period_ms(has_seconds: bool, seconds: i64) -> i64
{
    if !has_seconds { return -1; }
    return seconds * 1000;
}

pub fn same_spec(
    a_kind: i64, b_kind: i64,
    a_has_url: bool, a_url: &str, b_has_url: bool, b_url: &str,
    a_has_profile: bool, a_profile: &str, b_has_profile: bool, b_profile: &str,
    a_on: bool, b_on: bool,
    a_command: &str, b_command: &str, a_timeout: i64, b_timeout: i64,
    a_cwd: &str, b_cwd: &str,
    a_has_seconds: bool, a_seconds: i64, b_has_seconds: bool, b_seconds: i64
) -> i64
{
    if a_kind != b_kind { return 0; }
    if a_has_url != b_has_url || (a_has_url && !string_eq(a_url, b_url)) { return 0; }
    if a_has_profile != b_has_profile || (a_has_profile && !string_eq(a_profile, b_profile)) { return 0; }
    if a_on != b_on { return 0; }
    if !string_eq(a_command, b_command) { return 0; }
    if a_timeout != b_timeout { return 0; }
    if !string_eq(a_cwd, b_cwd) { return 0; }
    if a_has_seconds != b_has_seconds || (a_has_seconds && a_seconds != b_seconds) { return 0; }
    return 1;
}

pub fn grid_after(next: i64, period: i64, now: i64) -> i64
{
    if next > now { return next; }
    return next + ((now - next) / period + 1) * period;
}

pub fn clamp_next(next: i64, now: i64, period: i64) -> i64
{
    if next - now > period { return now + period; }
    return next;
}

pub fn target_min(has_target: bool, target: i64, candidate: i64) -> i64
{
    if !has_target || candidate < target { return candidate; }
    return target;
}

pub fn missed_count(from: i64, to: i64, period: i64) -> i64
{
    if to <= from { return 0; }
    return (to - from) / period;
}

fn stall_threshold(period: i64) -> i64
{
    let twice: i64 = 2 * period;
    if twice > 10000 { return twice; }
    return 10000;
}

pub fn stalled(now: i64, next: i64, period: i64) -> i64
{
    if now - next > stall_threshold(period) { return 1; }
    return 0;
}

pub fn wake_missed(has_since: bool, now: i64, seen_at: i64, period: i64) -> i64
{
    if has_since || now - seen_at > stall_threshold(period) { return 1; }
    return 0;
}

pub fn wake_covered(has_stall: bool, stall_at: i64, has_since: bool, since: i64, now: i64) -> i64
{
    if !has_stall { return 0; }
    let mut start: i64 = now - 60000;
    if has_since { start = since; }
    if stall_at >= start { return 1; }
    return 0;
}

// This adapter mirrors the Pruv string_eq builtin for borrowed strings.
fn string_eq(a: &str, b: &str) -> bool {
    a == b
}
