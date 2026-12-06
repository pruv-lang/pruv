fn byte_len(s: &str) -> usize {
    s.len()
}

fn byte(s: &str, i: usize) -> u8 {
    s.as_bytes()[i]
}

// ATTACHMENTS_PER_REQUEST (src/shared/session-run.ts:7)
fn per_request() -> i64 {
    16
}

// PATH_MAX (src/shared/input-limits.ts:3), UTF-16 units
fn path_cap() -> usize {
    8192
}

// value.length > cap in UTF-16 units: one byte walk (a 4-byte lead is 2 units, continuation bytes are 0).
fn units_over(s: &str, cap: usize) -> bool {
    let n = byte_len(s);
    let mut u: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c = byte(s, i);
        if c < 128 || (c >= 192 && c < 240) {
            u += 1;
        } else if c >= 240 {
            u += 2;
        }
        if u > cap {
            return true;
        }
        i += 1;
    }
    false
}

// typeof path === 'string' && isAbsolute(path) (one host flag) && path.length <= PATH_MAX: 0 ok, 1 bad.
pub fn path_verdict(is_abs: bool, path: &str) -> i64 {
    if !is_abs || units_over(path, path_cap()) {
        return 1;
    }
    0
}

// l29-33: 0 ok, 1 pick refusal, 2 upload id invalid.
pub fn import_input_verdict(session_is_text: bool, session_id_ok: bool, paths_is_array: bool, paths_n: i64,
                            paths_ok_all: bool, upload_given: bool, upload_is_text: bool, upload_ok: bool) -> i64 {
    if !session_is_text || !session_id_ok || !paths_is_array || paths_n == 0 || paths_n > per_request() || !paths_ok_all {
        return 1;
    }
    if upload_given && (!upload_is_text || !upload_ok || paths_n != 1) {
        return 2;
    }
    0
}

// l35-39: 0 go on, 1 session missing, 2 existing upload (return the state, no copy).
pub fn session_verdict(session_found: bool, existing_found: bool) -> i64 {
    if !session_found {
        return 1;
    }
    if existing_found {
        return 2;
    }
    0
}

// l41: 1 over the per-request limit, 0 ok.
pub fn limit_verdict(pending_n: i64, new_n: i64) -> i64 {
    if pending_n + new_n > per_request() {
        return 1;
    }
    0
}

// l48: the file indexes that get `scene` (flag set and a file at that index).
pub fn scene_plan(flags: &[i64], file_count: i64) -> Vec<i64> {
    let n = flags.len();
    let files = file_count as usize;
    let mut out: Vec<i64> = Vec::new();
    let mut i: usize = 0;
    while i < n && i < files {
        if flags[i] != 0 {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}
