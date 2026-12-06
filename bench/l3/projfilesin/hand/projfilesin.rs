fn digit(c: u8) -> bool { return c >= 48 && c <= 57; }
fn lower_hex(c: u8) -> bool { return digit(c) || (c >= 97 && c <= 102); }
fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}
pub fn id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i, s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}
pub fn sha256_ok(s: &str) -> bool {
    if s.len() != 64 { return false; }
    let mut i: usize = 0;
    while i < 64 {
        if !lower_hex(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}
fn width(c: u8) -> i64 {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}
pub fn utf16_fits(s: &str, max: i64) -> bool {
    let n = s.len();
    if n as i64 <= max { return true; }
    if max < 0 { return false; }
    let mut units: i64 = 0;
    let mut i: usize = 0;
    while i < n {
        let w = width(s.as_bytes()[i]);
        if w > max - units { return false; }
        units = units + w;
        i = i + 1;
    }
    return true;
}

pub fn text_ok(s: &str, max: i64, allow_empty: bool) -> bool {
    let n = s.len();
    if max < 0 || (!allow_empty && n == 0) { return false; }
    let mut units: i64 = 0;
    let mut i: usize = 0;
    while i < n {
        let c = s.as_bytes()[i];
        let w = width(c);
        if c == 0 || w > max - units { return false; }
        units = units + w;
        i = i + 1;
    }
    return true;
}

// Byte width of a trim character at a UTF-8 character boundary.
fn space_width(s: &str, i: usize) -> usize {
    let a = s.as_bytes()[i];
    if (a >= 9 && a <= 13) || a == 32 { return 1; }
    if s.len() - i < 2 { return 0; }
    let b = s.as_bytes()[i + 1];
    if a == 194 && b == 160 { return 2; }
    if s.len() - i < 3 { return 0; }
    let c = s.as_bytes()[i + 2];
    if (a == 225 && b == 154 && c == 128)
        || (a == 226 && b == 128 && ((c >= 128 && c <= 138) || c == 168 || c == 169 || c == 175))
        || (a == 226 && b == 129 && c == 159)
        || (a == 227 && b == 128 && c == 128)
        || (a == 239 && b == 187 && c == 191) { return 3; }
    return 0;
}

pub fn glob_code(present: bool, is_text: bool, s: &str) -> i64 {
    if !present { return 0; }
    if !is_text || !text_ok(s, 2000, true) { return -1; }
    let mut i: usize = 0;
    while i < s.len() {
        let w = space_width(s, i);
        if w == 0 { return 1; }
        i = i + w;
    }
    return 0;
}

pub fn budget_ok(is_int: bool, v: i64) -> bool { return is_int && v >= 1000 && v <= 8000; }
pub fn include_bit() -> i64 { return 1; }
pub fn exclude_bit() -> i64 { return 2; }
pub fn budget_bit() -> i64 { return 4; }
pub fn restore_bit() -> i64 { return 8; }

fn path_ok(is_text: bool, s: &str) -> bool { return is_text && text_ok(s, 4096, false); }

fn glob_mask(ip: bool, it: bool, inc: &str, ep: bool, et: bool, exc: &str) -> i64 {
    let include = glob_code(ip, it, inc);
    let exclude = glob_code(ep, et, exc);
    if include < 0 || exclude < 0 { return -1; }
    return include * include_bit() + exclude * exclude_bit();
}

pub fn list_dir_verdict(ft: bool, folder: &str, pt: bool, path: &str) -> i64 {
    if path_ok(ft, folder) && pt && text_ok(path, 4096, true) { return 0; }
    return -1;
}

pub fn read_text_verdict(ft: bool, folder: &str, pt: bool, path: &str) -> i64 {
    if path_ok(ft, folder) && path_ok(pt, path) { return 0; }
    return -1;
}

pub fn write_text_verdict(ft: bool, folder: &str, pt: bool, path: &str,
                          tt: bool, text: &str, vt: bool, version: &str) -> i64 {
    if path_ok(ft, folder) && path_ok(pt, path) && tt && utf16_fits(text, 2097152)
        && vt && sha256_ok(version) { return 0; }
    return -1;
}

pub fn search_verdict(ft: bool, folder: &str, qt: bool, query: &str,
                      ip: bool, it: bool, inc: &str, ep: bool, et: bool, exc: &str,
                      bi: bool, budget: i64) -> i64 {
    if !path_ok(ft, folder) || !qt || !text_ok(query, 1000, false) { return -1; }
    let mask = glob_mask(ip, it, inc, ep, et, exc);
    if mask < 0 { return -1; }
    if budget_ok(bi, budget) { return mask + budget_bit(); }
    return mask;
}

pub fn quick_open_verdict(ft: bool, folder: &str, qt: bool, query: &str, bi: bool, budget: i64) -> i64 {
    if !path_ok(ft, folder) || !qt || !text_ok(query, 200, true) { return -1; }
    if budget_ok(bi, budget) { return budget_bit(); }
    return 0;
}

pub fn create_verdict(ft: bool, folder: &str, pt: bool, path: &str, dir_bool: bool) -> i64 {
    if dir_bool { return read_text_verdict(ft, folder, pt, path); }
    return -1;
}

pub fn rename_verdict(ft: bool, folder: &str, at: bool, from: &str, bt: bool, to: &str) -> i64 {
    if path_ok(ft, folder) && path_ok(at, from) && path_ok(bt, to) { return 0; }
    return -1;
}

pub fn trash_verdict(ft: bool, folder: &str, pt: bool, path: &str,
                     rp: bool, rt: bool, restore: &str) -> i64 {
    if read_text_verdict(ft, folder, pt, path) < 0 { return -1; }
    if !rp { return 0; }
    if rt && id_ok(restore) { return restore_bit(); }
    return -1;
}

pub fn replace_head_verdict(ft: bool, folder: &str, mode: i64, qt: bool, query: &str,
                            rt: bool, replacement: &str,
                            ip: bool, it: bool, inc: &str, ep: bool, et: bool, exc: &str) -> i64 {
    if !path_ok(ft, folder) || (mode != 0 && mode != 1) || !qt || !text_ok(query, 1000, false)
        || !rt || !text_ok(replacement, 10000, true) { return -1; }
    return glob_mask(ip, it, inc, ep, et, exc);
}

pub fn exists_verdict(ft: bool, folder: &str, is_array: bool, count: i64, paths: &[String]) -> i64 {
    if !is_array || count < 0 || count > 20 || paths.len() as i64 > count || !path_ok(ft, folder) { return -1; }
    let mut i: usize = 0;
    while i < paths.len() {
        if !text_ok(&paths[i], 4096, false) { return -1; }
        i = i + 1;
    }
    return 0;
}

pub fn scripts_verdict(ft: bool, folder: &str) -> i64 {
    if path_ok(ft, folder) { return 0; }
    return -1;
}

fn coordinates_ok(line: i64, start: i64, end: i64) -> bool {
    return line >= 1 && line <= 9007199254740991 && start >= 0
        && end >= start && end <= 9007199254740991;
}

pub fn match_ok(line: i64, start: i64, end: i64, text: &str) -> bool {
    return coordinates_ok(line, start, end) && text_ok(text, 10000, true);
}

pub fn replace_targets_verdict(is_array: bool, count: i64, paths: &[String], versions: &[String],
                               counts: &[i64], lines: &[i64], starts: &[i64], ends: &[i64],
                               texts: &[String]) -> i64 {
    if !is_array || count < 0 || count > 2000 { return -1; }
    let mut i: usize = 0;
    let mut total: i64 = 0;
    while (i as i64) < count {
        if i >= paths.len() || i >= versions.len() || i >= counts.len() { return -1; }
        let size = counts[i];
        if !text_ok(&paths[i], 4096, false) || !sha256_ok(&versions[i]) || size < 0 { return -1; }
        if size > 20000 - total { return -1; }
        let limit = total + size;
        while total < limit {
            let j = total as usize;
            if j >= lines.len() || j >= starts.len() || j >= ends.len() || j >= texts.len() { return -1; }
            if !match_ok(lines[j], starts[j], ends[j], &texts[j]) { return -1; }
            total = total + 1;
        }
        i = i + 1;
    }
    return 0;
}

pub fn action_ok(has_record: bool, kind: i64, verdict: i64) -> bool {
    return has_record && kind >= 0 && kind <= 11 && verdict >= 0;
}
