use super::scan_broad::compute_broad;

pub fn files_max() -> i64 {
    200
}

pub fn cache_bytes_max() -> i64 {
    262144
}

pub fn suggest_keys_max() -> i64 {
    50
}

fn suffix(name: &str, ext: &str) -> bool {
    let name = name.as_bytes();
    let ext = ext.as_bytes();
    if ext.len() > name.len() {
        return false;
    }
    let start = name.len() - ext.len();
    let mut i = 0;
    while i < ext.len() {
        if name[start + i] != ext[i] {
            return false;
        }
        i += 1;
    }
    true
}

pub fn record_candidates(names: &[String], ext: &str, max: i64) -> Vec<i64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < names.len() && (out.len() as i64) < max {
        if suffix(&names[i], ext) {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

pub fn record_found(is_file: bool, size: i64) -> bool {
    is_file && size > 0
}

pub fn cache_ok(is_file: bool, size: i64, max: i64) -> bool {
    is_file && size <= max
}

fn win_sep(byte: u8) -> bool {
    byte == b'/' || byte == b'\\'
}

fn absolute(path: &str, platform: i64) -> bool {
    let bytes = path.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    if platform != 0 {
        return bytes[0] == b'/';
    }
    if win_sep(bytes[0]) {
        return true;
    }
    bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && win_sep(bytes[2])
}

pub fn key_candidates(keys: &[String], max: i64, platform: i64, home: &str) -> Vec<i64> {
    let folders = Vec::new();
    let mut out = Vec::new();
    let mut i = 0;
    while i < keys.len() && (i as i64) < max {
        let key = &keys[i];
        if absolute(key, platform) && key.len() <= 1073741824
            && !compute_broad(key, home, &folders, false, platform)
        {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

pub fn dir_keep(is_dir: bool, is_symlink: bool) -> bool {
    is_dir && !is_symlink
}

pub fn kiro_home_choice(has_env: bool, trimmed_len: i64) -> i64 {
    if has_env && trimmed_len > 0 {
        return 0;
    }
    1
}
