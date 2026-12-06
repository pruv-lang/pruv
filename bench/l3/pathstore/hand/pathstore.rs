fn byte_units(byte: u8) -> usize {
    if byte >= 240 { return 2; }
    if byte < 128 || byte >= 192 { return 1; }
    0
}

fn win_sep(byte: u8) -> bool {
    byte == b'/' || byte == b'\\'
}

fn drive_letter(byte: u8) -> bool {
    (b'A' <= byte && byte <= b'Z') || (b'a' <= byte && byte <= b'z')
}

pub fn path_usable(path: &str, max: usize, win32: bool) -> bool {
    let bytes = path.as_bytes();
    let n = bytes.len();
    if n == 0 { return false; }
    let mut units = 0;
    let mut i = 0;
    while i < n {
        units += byte_units(bytes[i]);
        if units > max { return false; }
        i += 1;
    }
    if !win32 { return bytes[0] == b'/'; }
    win_sep(bytes[0]) || (n > 2 && drive_letter(bytes[0]) && bytes[1] == b':' && win_sep(bytes[2]))
}

pub fn load_accepts(version_ok: bool, platform_eq: bool, home_eq: bool, record_kind: i64) -> bool {
    version_ok && platform_eq && home_eq && record_kind == 0
}

pub fn set_verdict(is_null: bool, usable: bool) -> i64 {
    if is_null { return 1; }
    if usable { return 0; }
    2
}

pub fn rollback(before_present: bool) -> i64 {
    if before_present { return 0; }
    1
}

fn code_byte(byte: u8) -> bool {
    (b'A' <= byte && byte <= b'Z') || (b'0' <= byte && byte <= b'9') || byte == b'_'
}

pub fn cause_head_end(message: &str) -> usize {
    let bytes = message.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    while i < n && code_byte(bytes[i]) {
        i += 1;
    }
    if i == 0 || i + 2 >= n || bytes[i] != b':' || bytes[i + 1] != b' ' {
        return 0;
    }
    i += 2;
    if bytes[i] == b',' { return 0; }
    while i < n && bytes[i] != b',' {
        i += 1;
    }
    i
}
