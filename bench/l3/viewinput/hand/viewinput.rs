// Lair 50cca85c: inputs/views.ts, inputs/common.ts and requests/common.ts.
pub struct Verdict {
    pub code: i64,
    pub excerpt: bool,
    pub expect_source: bool,
    pub remote_outside_ok: bool,
    pub by_device: bool,
    pub thumb: bool,
}

pub fn minimum() -> i64 { return 1; }
pub fn row_max() -> i64 { return 10_000_000; }
pub fn col_max() -> i64 { return 100_000; }
pub fn rows_max() -> i64 { return 1000; }
pub fn cols_max() -> i64 { return 200; }
pub fn sheet_max() -> i64 { return 200; }
pub fn line_max() -> i64 { return 2_000_000_000; }
pub fn context_max() -> i64 { return 5000; }
pub fn path_max() -> i64 { return 32768; }
pub fn capture_min() -> i64 { return 8; }
pub fn capture_max() -> i64 { return 64; }

fn str_len(s: &str) -> i64 { s.len() as i64 }
fn byte(s: &str, i: usize) -> i64 { s.as_bytes()[i] as i64 }

pub fn digit(c: i64) -> bool { return c >= 48 && c <= 57; }
pub fn lower_hex(c: i64) -> bool { return digit(c) || (c >= 97 && c <= 102); }
pub fn id_byte(i: i64, c: i64) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}
pub fn capture_byte(c: i64) -> bool {
    return digit(c) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 45;
}

pub fn id_ok(s: &str) -> bool {
    if str_len(s) != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i as i64, byte(s, i)) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn sha256_ok(s: &str) -> bool {
    if str_len(s) != 64 { return false; }
    let mut i: usize = 0;
    while i < 64 {
        if !lower_hex(byte(s, i)) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn capture_id_ok(s: &str) -> bool {
    let n: i64 = str_len(s);
    if n < capture_min() || n > capture_max() { return false; }
    let mut i: usize = 0;
    while i < n as usize {
        if !capture_byte(byte(s, i)) { return false; }
        i = i + 1;
    }
    return true;
}

fn width(c: i64) -> i64 {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

pub fn utf16_fits(s: &str, max: i64) -> bool {
    let n: i64 = str_len(s);
    if n <= max { return true; }
    if max < 0 { return false; }
    let mut units: i64 = 0;
    let mut i: usize = 0;
    while i < n as usize {
        let w: i64 = width(byte(s, i));
        if w > max - units { return false; }
        units = units + w;
        i = i + 1;
    }
    return true;
}

pub fn no_nul(s: &str) -> bool {
    let n: i64 = str_len(s);
    let mut i: usize = 0;
    while i < n as usize {
        if byte(s, i) == 0 { return false; }
        i = i + 1;
    }
    return true;
}

pub fn path_ok(path: &str, is_absolute: bool) -> bool {
    return str_len(path) > 0 && utf16_fits(path, path_max()) && is_absolute && no_nul(path);
}

pub fn size_ok(present: bool, is_int: bool, value: i64, max: i64) -> bool {
    return !present || (is_int && value >= minimum() && value <= max);
}

pub fn doc_target_ok(is_object: bool, project_id: &str, source_id: &str,
                     session_string: bool, workspace_string: bool) -> bool {
    return is_object && ((id_ok(project_id) && id_ok(source_id)) || session_string || workspace_string);
}

pub fn doc_view_ok(is_object: bool, kind: i64, sheet_type: i64, sheet: &str,
                   row_p: bool, row_i: bool, row: i64, col_p: bool, col_i: bool, col: i64,
                   rows_p: bool, rows_i: bool, rows: i64, cols_p: bool, cols_i: bool, cols: i64,
                   line_p: bool, line_i: bool, line: i64, before_p: bool, before_i: bool, before: i64,
                   after_p: bool, after_i: bool, after: i64) -> bool {
    return is_object && (kind == 1
        || (kind == 2 && (sheet_type == 0 || (sheet_type == 1 && utf16_fits(sheet, sheet_max())))
            && size_ok(row_p, row_i, row, row_max()) && size_ok(col_p, col_i, col, col_max())
            && size_ok(rows_p, rows_i, rows, rows_max()) && size_ok(cols_p, cols_i, cols, cols_max()))
        || (kind == 3 && size_ok(line_p, line_i, line, line_max()) && line_p
            && size_ok(before_p, before_i, before, context_max()) && size_ok(after_p, after_i, after, context_max())));
}

fn verdict(code: i64, excerpt: bool, expect_source: bool, remote_outside_ok: bool, by_device: bool, thumb: bool) -> Verdict {
    return Verdict { code: code, excerpt: excerpt, expect_source: expect_source,
                     remote_outside_ok: remote_outside_ok, by_device: by_device, thumb: thumb };
}

pub fn source_change_code(action: i64, project_id: &str, path: &str, is_absolute: bool, source_id: &str) -> Verdict {
    if !id_ok(project_id) { return verdict(0, false, false, false, false, false); }
    if action == 1 && path_ok(path, is_absolute) { return verdict(1, false, false, false, false, false); }
    if (action == 2 || action == 3) && id_ok(source_id) {
        return verdict(action, false, false, false, false, false);
    }
    return verdict(0, false, false, false, false, false);
}

pub fn source_view_code(action: i64, project_id: &str, session_id: &str, turn_id: &str,
                        s_int: bool, s: i64, c_int: bool, c: i64, excerpt: bool,
                        target_object: bool, target_project: &str, target_source: &str,
                        session_string: bool, workspace_string: bool,
                        view_object: bool, kind: i64, sheet_type: i64, sheet: &str,
                        row_p: bool, row_i: bool, row: i64, col_p: bool, col_i: bool, col: i64,
                        rows_p: bool, rows_i: bool, rows: i64, cols_p: bool, cols_i: bool, cols: i64,
                        line_p: bool, line_i: bool, line: i64, before_p: bool, before_i: bool, before: i64,
                        after_p: bool, after_i: bool, after: i64,
                        expect_type: i64, expect_source: &str, remote_outside_ok: bool, by_device: &str) -> Verdict {
    if action == 1 && id_ok(project_id) { return verdict(1, false, false, false, false, false); }
    if action == 2 && id_ok(session_id) && id_ok(turn_id) && s_int && s >= minimum() && c_int && c >= minimum() {
        return verdict(2, excerpt, false, false, false, false);
    }
    if action == 3 && doc_target_ok(target_object, target_project, target_source, session_string, workspace_string)
        && doc_view_ok(view_object, kind, sheet_type, sheet, row_p, row_i, row, col_p, col_i, col,
                       rows_p, rows_i, rows, cols_p, cols_i, cols, line_p, line_i, line,
                       before_p, before_i, before, after_p, after_i, after)
        && (expect_type == 0 || (expect_type == 1 && sha256_ok(expect_source))) {
        return verdict(3, false, expect_type == 1, remote_outside_ok, id_ok(by_device), false);
    }
    return verdict(0, false, false, false, false, false);
}

pub fn session_images_code(session_id: &str) -> Verdict {
    if id_ok(session_id) { return verdict(1, false, false, false, false, false); }
    return verdict(0, false, false, false, false, false);
}

pub fn browser_stop_code(session_id: &str, turn_id: &str) -> Verdict {
    if id_ok(session_id) && id_ok(turn_id) { return verdict(1, false, false, false, false, false); }
    return verdict(0, false, false, false, false, false);
}

pub fn browser_capture_code(session_id: &str, turn_id: &str, capture_id: &str, thumb_type: i64) -> Verdict {
    if id_ok(session_id) && id_ok(turn_id) && capture_id_ok(capture_id)
        && (thumb_type == 0 || thumb_type == 1 || thumb_type == 2) {
        return verdict(1, false, false, false, false, thumb_type == 1);
    }
    return verdict(0, false, false, false, false, false);
}
