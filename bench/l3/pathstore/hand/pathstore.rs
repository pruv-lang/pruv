// LMAP-ACB hand Rust: the engine path store decisions of Lair dc75b4738 src/backend/engine-paths.ts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style { Posix, Win32 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RecordKind { Object, Array, Other }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SetVerdict { Set, Clear, Reject }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rollback { Restore, Delete }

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

pub fn path_usable(path: &str, max: usize, style: Style) -> bool {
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
    match style {
        Style::Posix => bytes[0] == b'/',
        Style::Win32 => {
            win_sep(bytes[0]) || (n > 2 && drive_letter(bytes[0]) && bytes[1] == b':' && win_sep(bytes[2]))
        }
    }
}

pub fn load_accepts(version_ok: bool, platform_eq: bool, home_eq: bool, record: RecordKind) -> bool {
    match record {
        RecordKind::Object => version_ok && platform_eq && home_eq,
        _ => false,
    }
}

pub fn set_verdict(path: &Option<String>, max: usize, style: Style) -> SetVerdict {
    match path {
        None => SetVerdict::Clear,
        Some(p) => {
            if path_usable(p, max, style) { return SetVerdict::Set; }
            SetVerdict::Reject
        }
    }
}

pub fn rollback(before_present: bool) -> Rollback {
    if before_present { return Rollback::Restore; }
    Rollback::Delete
}

fn code_byte(byte: u8) -> bool {
    (b'A' <= byte && byte <= b'Z') || (b'0' <= byte && byte <= b'9') || byte == b'_'
}

pub fn cause_head_end(message: &str) -> Option<usize> {
    let bytes = message.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    while i < n && code_byte(bytes[i]) {
        i += 1;
    }
    if i == 0 || i + 2 >= n || bytes[i] != b':' || bytes[i + 1] != b' ' {
        return None;
    }
    i += 2;
    if bytes[i] == b',' { return None; }
    while i < n && bytes[i] != b',' {
        i += 1;
    }
    Some(i)
}
