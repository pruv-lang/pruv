pub fn requested_cookies(kind_is_browser: bool, cookies_flag: bool) -> bool {
    return kind_is_browser && cookies_flag;
}

pub fn login_code(has_password: bool, origin_storable: bool, has_otp: bool, otp_ok: bool) -> i64 {
    if !has_password { return 1; }
    if !origin_storable { return 2; }
    if has_otp && !otp_ok { return 3; }
    return 0;
}

pub fn skip_add(count: i64, delta: i64) -> i64 {
    if delta > 0 { return count + delta; }
    return count;
}

pub fn add_skip(counts: &mut [i64], reason: usize, delta: i64) {
    counts[reason] = skip_add(counts[reason], delta);
}

pub fn progress_delay(now_ms: i64, last_ms: i64) -> i64 {
    let elapsed: i64 = now_ms - last_ms;
    if elapsed >= 200 { return 0; }
    return 200 - elapsed;
}

pub fn progress_due(now_ms: i64, last_ms: i64) -> bool {
    return progress_delay(now_ms, last_ms) == 0;
}

pub fn cookie_batch(total: i64) -> i64 {
    if total < 16 { return total; }
    return 16;
}

pub fn sources_timeout_ms() -> i64 {
    return 15000;
}

pub fn part_failed(cancelled: bool, fatal: bool, requested: bool, part_done: bool, has_error: bool) -> bool {
    return !cancelled && !fatal && requested && !part_done && !has_error;
}

pub fn save_passwords(cancelled: bool, fatal: bool, requested: bool, has_logins: bool) -> bool {
    return !cancelled && !fatal && requested && has_logins;
}

pub fn final_status(cancelled: bool, committed: bool, fatal: bool) -> i64 {
    if fatal { return 1; }
    if cancelled && !committed { return 2; }
    return 0;
}

pub fn start_code(running: bool, switching: bool) -> i64 {
    if running { return 1; }
    if switching { return 2; }
    return 0;
}

pub fn save_error_code(cancelled: bool, no_keyring: bool, broken: bool) -> i64 {
    if cancelled { return 0; }
    if no_keyring { return 1; }
    if broken { return 2; }
    return 3;
}

pub struct JobResult {
    pub status: i64,
    pub error: i64,
    pub passwords_requested: bool,
    pub cookies_requested: bool,
    pub passwords_read: i64,
    pub passwords_added: i64,
    pub passwords_updated: i64,
    pub passwords_kept: i64,
    pub cookies_read: i64,
    pub cookies_added: i64,
}

pub fn blank_result(kind_is_browser: bool, passwords: bool, cookies: bool) -> JobResult {
    JobResult {
        status: 0, error: 0,
        passwords_requested: passwords,
        cookies_requested: requested_cookies(kind_is_browser, cookies),
        passwords_read: 0, passwords_added: 0, passwords_updated: 0, passwords_kept: 0,
        cookies_read: 0, cookies_added: 0,
    }
}

pub fn failed_result(kind_is_browser: bool, passwords: bool, cookies: bool, error: i64) -> JobResult {
    let mut result = blank_result(kind_is_browser, passwords, cookies);
    result.status = 1;
    result.error = error;
    result
}

pub struct LoginBatch {
    pub codes: Vec<i64>,
    pub no_password: i64,
    pub unsupported_origin: i64,
    pub bad_otp: i64,
}

pub fn login_batch(password: &[i64], origin: &[i64], otp: &[i64], valid: &[i64]) -> LoginBatch {
    let mut codes = Vec::new();
    let mut no_password = 0;
    let mut unsupported_origin = 0;
    let mut bad_otp = 0;
    let mut i: usize = 0;
    while i < password.len()
    {
        let code = login_code(password[i] != 0, origin[i] != 0, otp[i] != 0, valid[i] != 0);
        if code == 1 { no_password = no_password + 1; }
        if code == 2 { unsupported_origin = unsupported_origin + 1; }
        if code == 3 { bad_otp = bad_otp + 1; }
        codes.push(code);
        i += 1;
    }
    LoginBatch { codes: codes, no_password, unsupported_origin, bad_otp }
}
