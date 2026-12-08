// LMAP-Y hand Rust, piece 1: src/backend/path-compare.ts at Lair 657ef63e
//   DRIVE_RELATIVE (16), windowsForm (19), comparePaths (33), samePath (46), withinKey (98).
// Strings are UTF-8 and read as bytes; every cut point is an ASCII byte.
// Case folding is ASCII only (TS toLowerCase is Unicode, KD-1). darwin compares as given: the caller passes NFC text
// (TS normalizes to NFC; Rust std has no NFC, LG-19, KD-2).

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PathPlatform {
    Win32,
    Darwin,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PathComparison {
    Same,
    Case,
    Different,
}

pub fn is_sep(b: u8) -> bool {
    b == b'\\' || b == b'/'
}

fn is_letter(b: u8) -> bool {
    (b >= b'A' && b <= b'Z') || (b >= b'a' && b <= b'z')
}

// `\\?\UNC\` (either separator, any case of UNC) at the start.
pub fn unc_prefix(b: &[u8]) -> bool {
    b.len() >= 8 && is_sep(b[0]) && is_sep(b[1]) && b[2] == b'?' && is_sep(b[3])
        && (b[4] | 32) == b'u' && (b[5] | 32) == b'n' && (b[6] | 32) == b'c' && is_sep(b[7])
}

// `X:\` or `X:/` at i.
fn drive_root_at(b: &[u8], i: usize) -> bool {
    b.len() >= i + 3 && is_letter(b[i]) && b[i + 1] == b':' && is_sep(b[i + 2])
}

// DRIVE_RELATIVE = /^[A-Za-z]:(?![\\/])/ on b[i..].
fn drive_relative_at(b: &[u8], i: usize) -> bool {
    b.len() >= i + 2 && is_letter(b[i]) && b[i + 1] == b':' && !(b.len() >= i + 3 && is_sep(b[i + 2]))
}

// `\\?\` and `\\.\` (either separator) at the start.
pub fn long_prefix(b: &[u8]) -> bool {
    b.len() >= 4 && is_sep(b[0]) && is_sep(b[1]) && b[2] == b'?' && is_sep(b[3])
}

pub fn device_prefix(b: &[u8]) -> bool {
    b.len() >= 4 && is_sep(b[0]) && is_sep(b[1]) && b[2] == b'.' && is_sep(b[3])
}

// windowsForm: `/` -> `\`, `\\?\UNC\` -> `\\`, `\\?\X:\` -> `X:\`, other `\\?\` and `\\.\` -> None, drive-relative
// `X:` -> None, drive letter upper-cased.
pub fn windows_form(path: &str) -> Option<String> {
    let b = path.as_bytes();
    let n = b.len();
    let mut start = 0;
    let mut unc = false;
    if long_prefix(b) {
        if unc_prefix(b) {
            start = 8;
            unc = true;
        } else if drive_root_at(b, 4) {
            start = 4;
        } else {
            return None;
        }
    } else if device_prefix(b) {
        return None;
    }
    if !unc && drive_relative_at(b, start) {
        return None;
    }
    let mut out = String::with_capacity(n - start + 2);
    let mut i = start;
    if unc {
        out.push_str("\\\\");
    } else if drive_root_at(b, start) {
        out.push(b[start].to_ascii_uppercase() as char);
        i = start + 1;
    }
    let mut run = i;
    while i < n {
        if b[i] == b'/' {
            out.push_str(&path[run..i]);
            out.push('\\');
            run = i + 1;
        }
        i += 1;
    }
    out.push_str(&path[run..]);
    Some(out)
}

// `same` when equal, `case` when equal up to ASCII case, else `different`.
fn compare_forms(left: &str, right: &str) -> PathComparison {
    if left == right {
        return PathComparison::Same;
    }
    if left.eq_ignore_ascii_case(right) {
        PathComparison::Case
    } else {
        PathComparison::Different
    }
}

pub fn compare_paths(actual: &str, given: &str, platform: PathPlatform) -> PathComparison {
    if platform == PathPlatform::Win32 {
        let a = windows_form(actual);
        let b = windows_form(given);
        return match (a, b) {
            (Some(left), Some(right)) => compare_forms(&left, &right),
            _ => PathComparison::Different,
        };
    }
    compare_forms(actual, given)
}

pub fn same_path(actual: &str, given: &str, platform: PathPlatform) -> bool {
    compare_paths(actual, given, platform) == PathComparison::Same
}

// withinKey: equal keys -> allow_same; else path_key starts with root_key plus one separator (root_key itself when it
// already ends with the separator).
pub fn within_key(root_key: &str, path_key: &str, allow_same: bool, platform: PathPlatform) -> bool {
    if root_key == path_key {
        return allow_same;
    }
    let sep = if platform == PathPlatform::Win32 { b'\\' } else { b'/' };
    let r = root_key.as_bytes();
    let p = path_key.as_bytes();
    if !r.is_empty() && r[r.len() - 1] == sep {
        return p.starts_with(r);
    }
    p.len() > r.len() && p.starts_with(r) && p[r.len()] == sep
}

// Platform code of the host entries (cmp.rs, pieces.rs): 0 win32, 1 darwin, anything else other.
pub fn platform_of(code: i64) -> PathPlatform {
    if code == 0 {
        PathPlatform::Win32
    } else if code == 1 {
        PathPlatform::Darwin
    } else {
        PathPlatform::Other
    }
}
