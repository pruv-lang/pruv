fn id_byte(c: u8) -> bool {
    (48 <= c && c <= 57) || (65 <= c && c <= 90) || (97 <= c && c <= 122)
        || c == 95 || c == 46 || c == 45
}

pub fn plugin_id_ok(id: &str) -> bool {
    let bytes = id.as_bytes();
    let n = bytes.len();
    if n < 3 || n > 201 { return false; }
    let mut at = 0;
    let mut i = 0;
    while i < n {
        let c = bytes[i];
        if c == 64 {
            if at != 0 || i == 0 || i > 100 || n - i - 1 > 100 { return false; }
            at = i;
        } else if !id_byte(c) {
            return false;
        }
        i += 1;
    }
    at != 0 && at < n - 1
}

pub fn server_name_ok(name: &str) -> bool {
    let bytes = name.as_bytes();
    let n = bytes.len();
    if n == 0 || n > 100 { return false; }
    let mut i = 0;
    while i < n {
        let c = bytes[i];
        if !id_byte(c) && c != 64 && c != 32 { return false; }
        i += 1;
    }
    true
}

pub fn file_text_hit(size: i64, max: i64, text: &str) -> bool {
    if size > max { return false; }
    let bytes = text.as_bytes();
    let needle = b"claude/channel";
    let n = bytes.len();
    let width = needle.len();
    if n < width { return false; }
    let mut i = 0;
    while i <= n - width {
        let mut j = 0;
        while j < width && bytes[i + j] == needle[j] { j += 1; }
        if j == width { return true; }
        i += 1;
    }
    false
}

pub fn entry_action(is_dir: bool, is_file: bool, depth: i64, name_kind: i64, ext_is_code: bool) -> i64 {
    if is_dir {
        if depth < 1 && name_kind == 0 { return 1; }
        return 0;
    }
    if is_file && ext_is_code { return 2; }
    0
}

pub fn max_files() -> i64 { 200 }

fn code_table() -> &'static str { ".ts .mts.cts.js .mjs.cjs.py " }

fn separator(c: u8) -> bool { c == 47 || c == 92 }

fn lower(c: u8) -> u8 {
    if 65 <= c && c <= 90 { return c + 32; }
    c
}

pub fn ext_is_code(name: &str) -> bool {
    let bytes = name.as_bytes();
    let mut end = bytes.len();
    while end > 0 && separator(bytes[end - 1]) { end -= 1; }
    let mut dot = end;
    while dot > 0 && !separator(bytes[dot - 1]) && bytes[dot - 1] != 46 { dot -= 1; }
    if dot < 2 || bytes[dot - 1] != 46 || separator(bytes[dot - 2]) { return false; }
    let start = dot - 1;
    let width = end - start;
    if width < 3 || width > 4 { return false; }
    let table = code_table().as_bytes();
    let mut row = 0;
    while row < 7 {
        let offset = row * 4;
        let mut j = 0;
        while j < width && lower(bytes[start + j]) == table[offset + j] { j += 1; }
        if j == width && ((width == 3) == (table[offset + 3] == 32)) { return true; }
        row += 1;
    }
    false
}

fn absolute(word: &str, platform: i64) -> bool {
    let bytes = word.as_bytes();
    let n = bytes.len();
    if n == 0 { return false; }
    if bytes[0] == 47 { return true; }
    if platform != 0 { return false; }
    if bytes[0] == 92 { return true; }
    let drive = lower(bytes[0]);
    n >= 3 && 97 <= drive && drive <= 122 && bytes[1] == 58 && separator(bytes[2])
}

pub fn mcp_pick_limit() -> i64 { 40 }

pub fn word_picks(words: &[String], command_ok: bool, platform: i64) -> Vec<i64> {
    let mut out = Vec::new();
    if !command_ok { return out; }
    let mut i = 0;
    while i < words.len() && i < mcp_pick_limit() as usize {
        if absolute(&words[i], platform) { out.push(i as i64); }
        i += 1;
    }
    out
}

pub fn id_pick(ids: &[String], present: &[i64], installs_array: &[i64], max: i64, have: i64) -> Vec<i64> {
    let mut out = Vec::new();
    let mut count = have;
    let mut i = 0;
    while i < ids.len() && count < max {
        if present[i] == 0 && plugin_id_ok(&ids[i]) && installs_array[i] != 0 {
            out.push(i as i64);
            count += 1;
        }
        i += 1;
    }
    out
}

pub fn max_names() -> i64 { 100 }
pub fn max_bytes() -> i64 { 4194304 }
pub fn max_walk_up() -> i64 { 32 }
