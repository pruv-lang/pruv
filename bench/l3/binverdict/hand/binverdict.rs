pub struct Span { pub lo: usize, pub hi: usize }
pub struct Attempt { pub ok: bool, pub retry: bool, pub error_code: i64 }
pub struct Step { pub action: i64, pub index: i64, pub code: i64 }

pub fn extname_span(path: &str, win32: bool) -> Span {
    let bytes = path.as_bytes();
    let n = bytes.len();
    let mut start = 0;
    if win32 && n >= 2 && bytes[1] == 58 {
        let drive = ascii_lower(bytes[0]);
        if drive >= 97 && drive <= 122 {
            start = 2;
        }
    }
    let mut part = start;
    let mut dot = n;
    let mut end = 0;
    let mut pre_dot: i64 = 0;
    let mut i = n;
    while i > start {
        i = i - 1;
        let b = bytes[i];
        if b == 47 || (win32 && b == 92) {
            if end != 0 {
                part = i + 1;
                break;
            }
        } else {
            if end == 0 {
                end = i + 1;
            }
            if b == 46 {
                if dot == n {
                    dot = i;
                } else if pre_dot != 1 {
                    pre_dot = 1;
                }
            } else if dot != n {
                pre_dot = -1;
            }
        }
    }
    if dot >= end || pre_dot == 0 || (pre_dot == 1 && dot + 1 == end && dot == part + 1) {
        return Span { lo: 0, hi: 0 };
    }
    Span { lo: dot, hi: end }
}

fn ascii_lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 {
        return b + 32;
    }
    b
}

fn ends_at(path: &str, end: usize, tail: &str, fold: bool) -> bool {
    let bytes = path.as_bytes();
    let suffix = tail.as_bytes();
    let m = suffix.len();
    if end < m {
        return false;
    }
    let mut i = 0;
    while i < m {
        let mut b = bytes[end - m + i];
        if fold {
            b = ascii_lower(b);
        }
        if b != suffix[i] {
            return false;
        }
        i = i + 1;
    }
    true
}

fn js_suffix(path: &str, fold: bool) -> bool {
    let n = path.len();
    ends_at(path, n, ".js", fold) || ends_at(path, n, ".cjs", fold) || ends_at(path, n, ".mjs", fold)
}

pub fn classify(
    resolved: &str, win32: bool, has_real: bool, real_is_file: bool,
    cand_is_link: bool, is_script: bool, can_run: bool,
) -> i64 {
    if !has_real || !real_is_file {
        if cand_is_link {
            return 2;
        }
        return 0;
    }
    if win32 {
        let ext = extname_span(resolved, true);
        if ext.hi - ext.lo != 4 || !ends_at(resolved, ext.hi, ".exe", true) {
            let n = resolved.len();
            if ends_at(resolved, n, ".cmd", true) || ends_at(resolved, n, ".bat", true)
                || ends_at(resolved, n, ".ps1", true)
            {
                return 3;
            }
            return 1;
        }
        if is_script || !can_run {
            return 3;
        }
        return 5;
    }
    if !can_run {
        return 4;
    }
    5
}

pub fn native_verdict(
    native: &str, resolved: &str, win32: bool, is_acp: bool, native_is_file: bool,
    has_real: bool, real_is_file: bool, is_link: bool, is_script: bool, can_run: bool,
) -> i64 {
    if win32 && is_acp && js_suffix(native, false) && native_is_file {
        return 6;
    }
    classify(resolved, win32, has_real, real_is_file, is_link, is_script, can_run)
}

pub fn choice_attempt(has_binary: bool, explicit_unusable: bool, has_i18n: bool) -> Attempt {
    if has_binary {
        return Attempt { ok: true, retry: false, error_code: 0 };
    }
    let mut error_code: i64 = 2;
    if has_i18n {
        error_code = 1;
    }
    Attempt { ok: false, retry: !explicit_unusable, error_code: error_code }
}

pub fn chosen_step(
    stage: i64, index: i64, count: i64, candidate: &str, win32: bool, is_acp: bool,
    candidate_is_file: bool, has_launcher: bool, has_npm: bool, has_root: bool,
    verdict: i64, first_verdict: i64,
) -> Step {
    if stage == 0 {
        if win32 && is_acp && js_suffix(candidate, true) && candidate_is_file {
            return Step { action: 0, index: 0, code: 5 };
        }
        return Step { action: 1, index: 0, code: first_verdict };
    }
    if stage == 1 {
        if verdict == 5 {
            return Step { action: 2, index: 0, code: 5 };
        }
        let mut action: i64 = 10;
        if win32 {
            let mut shim = verdict == 3;
            if verdict == 1 {
                let ext = extname_span(candidate, true);
                shim = ext.lo == ext.hi;
            }
            if shim {
                if has_launcher {
                    action = 3;
                } else if has_npm {
                    action = 5;
                }
            }
        }
        return Step { action: action, index: 0, code: verdict };
    }
    if stage == 2 {
        if count > 0 {
            return Step { action: 4, index: 0, code: first_verdict };
        }
    } else if stage == 3 {
        if verdict == 5 || verdict == 6 {
            return Step { action: 8, index: index, code: 5 };
        }
        if index + 1 < count {
            return Step { action: 4, index: index + 1, code: first_verdict };
        }
    } else if stage == 4 {
        if has_root {
            return Step { action: 6, index: 0, code: first_verdict };
        }
    } else if stage == 5 {
        if count > 0 {
            return Step { action: 7, index: 0, code: first_verdict };
        }
    } else if stage == 6 {
        if verdict == 5 || verdict == 6 {
            return Step { action: 9, index: index, code: 5 };
        }
        if index + 1 < count {
            return Step { action: 7, index: index + 1, code: first_verdict };
        }
    }
    if (stage == 2 || stage == 3) && has_npm {
        return Step { action: 5, index: 0, code: first_verdict };
    }
    Step { action: 10, index: 0, code: first_verdict }
}
