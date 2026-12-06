pub fn wait_text_limit() -> i64
{
    return 200 * 1024;
}

pub fn wait_poll_ms() -> i64
{
    return 200;
}

pub fn wait_value_code(kind: i64, value_code: i64) -> i64
{
    if kind == 1 && value_code == 2 { return 5; }
    if kind == 2 && value_code == 4 { return 6; }
    if value_code == 1 { return 1; }
    if value_code == 0 || (kind == 2 && value_code == 2) { return 0; }
    return 2;
}

fn matches_direction(gone: bool, found_code: i64) -> bool
{
    return (!gone && found_code == 1) || (gone && found_code == 0);
}

pub fn wait_step(has_text: bool, has_selector: bool, has_ref: bool, gone: bool, found_code: i64, now: i64, deadline: i64) -> i64
{
    if !(has_text || has_selector || has_ref) { return 10; }
    if found_code == 5 || found_code == 6 { return 1; }
    if matches_direction(gone, found_code) {
        if has_text {
            if gone { return 3; }
            return 2;
        }
        if gone { return 5; }
        return 4;
    }
    if now >= deadline {
        if has_text { return 6; }
        return 7;
    }
    let mut ms: i64 = deadline - now;
    if ms < 0 { ms = 0; }
    if ms > wait_poll_ms() { ms = wait_poll_ms(); }
    return 1000 + ms;
}

pub fn text_found(body: &str, needle: &str) -> i64
{
    let n: usize = body.len();
    let m: usize = needle.len();
    if m == 0 { return 1; }
    if m > n { return 0; }
    let windows: usize = n - m + 1;
    let mut i: usize = 0;
    while i < windows
    {
        let mut j: usize = 0;
        while j < m && body.as_bytes()[i + j] == needle.as_bytes()[j]
        {
            j = j + 1;
        }
        if j == m { return 1; }
        i = i + 1;
    }
    return 0;
}
