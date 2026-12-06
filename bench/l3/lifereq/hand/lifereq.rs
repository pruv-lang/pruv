pub fn max_sock_path(darwin: bool) -> i64 {
    if darwin {
        return 104;
    }
    return 108;
}

pub fn max_line() -> i64 {
    return 131072;
}

pub fn request_line_ok(line: &str) -> i64 {
    if line.len() <= max_line() as usize {
        return 1;
    }
    return 0;
}

pub fn sock_path_ok(socket: &str, darwin: bool) -> i64 {
    if socket.len() <= max_sock_path(darwin) as usize {
        return 1;
    }
    return 0;
}

fn equal_bytes(bytes: &[u8], expected: &str) -> bool {
    let target = expected.as_bytes();
    let n: usize = bytes.len();
    if n != target.len() {
        return false;
    }
    let mut i: usize = 0;
    while i < n {
        if bytes[i] != target[i] {
            return false;
        }
        i += 1;
    }
    return true;
}

pub fn action_code(name: &str) -> i64 {
    let bytes = name.as_bytes();
    if bytes.len() == 0 {
        return 0;
    }
    let first: u8 = bytes[0];
    if first == 97 {
        if equal_bytes(bytes, "address-list") {
            return 9;
        }
        if equal_bytes(bytes, "address-add") {
            return 10;
        }
        if equal_bytes(bytes, "address-remove") {
            return 11;
        }
        if equal_bytes(bytes, "address-via") {
            return 12;
        }
    }
    if first == 98 {
        if equal_bytes(bytes, "backup") {
            return 13;
        }
    }
    if first == 100 {
        if equal_bytes(bytes, "devices") {
            return 5;
        }
        if equal_bytes(bytes, "device-rename") {
            return 6;
        }
        if equal_bytes(bytes, "device-permission") {
            return 7;
        }
        if equal_bytes(bytes, "device-revoke") {
            return 8;
        }
    }
    if first == 106 {
        if equal_bytes(bytes, "job-status") {
            return 15;
        }
    }
    if first == 109 {
        if equal_bytes(bytes, "maintenance-start") {
            return 17;
        }
        if equal_bytes(bytes, "maintenance-status") {
            return 18;
        }
        if equal_bytes(bytes, "maintenance-cancel") {
            return 19;
        }
    }
    if first == 112 {
        if equal_bytes(bytes, "pair") {
            return 3;
        }
        if equal_bytes(bytes, "password-create") {
            return 4;
        }
    }
    if first == 114 {
        if equal_bytes(bytes, "restore") {
            return 14;
        }
    }
    if first == 115 {
        if equal_bytes(bytes, "status") {
            return 1;
        }
        if equal_bytes(bytes, "shutdown") {
            return 2;
        }
    }
    if first == 116 {
        if equal_bytes(bytes, "terminal-forget") {
            return 16;
        }
    }
    if first == 117 {
        if equal_bytes(bytes, "update-restart") {
            return 20;
        }
    }
    return 0;
}

pub fn nonce_ok(has_nonce: bool, nonce: &str, boot: &str) -> i64 {
    let bytes = nonce.as_bytes();
    if has_nonce && equal_bytes(bytes, boot) {
        return 1;
    }
    return 0;
}

fn units(byte: u8) -> usize {
    if byte >= 240 {
        return 2;
    }
    if byte < 128 || byte >= 192 {
        return 1;
    }
    return 0;
}

fn reason_cut(text: &str) -> (usize, bool) {
    let bytes = text.as_bytes();
    let n: usize = bytes.len();
    let mut i: usize = 0;
    let mut u: usize = 0;
    while i < n {
        let width: usize = units(bytes[i]);
        // Zero-width continuation bytes still belong to the prefix.
        if u + width > 200 {
            return (i, u == 199 && width == 2);
        }
        u += width;
        i += 1;
    }
    return (n, false);
}

pub fn reason_cut_len(text: &str) -> i64 {
    return reason_cut(text).0 as i64;
}

pub fn reason_cut_split(text: &str) -> bool {
    return reason_cut(text).1;
}

pub fn address_units(text: &str) -> i64 {
    let bytes = text.as_bytes();
    let n: usize = bytes.len();
    let mut i: usize = 0;
    let mut u: usize = 0;
    while i < n {
        let width: usize = units(bytes[i]);
        u += width;
        if u > 300 {
            return 301;
        }
        i += 1;
    }
    return u as i64;
}

pub fn addresses_ok(is_array: bool, count: i64, every_string: bool, max_units: i64) -> i64 {
    if is_array && count <= 16 && every_string && max_units <= 300 {
        return 1;
    }
    return 0;
}

pub fn manage_dir_code(is_symlink: bool, is_dir: bool, mode: i64, has_uid: bool, uid_match: bool) -> i64 {
    if is_symlink || !is_dir {
        return 1;
    }
    if (mode & 511) != 448 {
        return 2;
    }
    if has_uid && !uid_match {
        return 3;
    }
    return 0;
}

pub fn socket_file_code(is_symlink: bool, mode: i64, has_uid: bool, uid_match: bool) -> i64 {
    if is_symlink {
        return 1;
    }
    if (mode & 61440) != 49152 {
        return 2;
    }
    if (mode & 511) != 384 {
        return 3;
    }
    if has_uid && !uid_match {
        return 4;
    }
    return 0;
}

pub fn request_field_ok(has_action: bool, action: &str, has_boot_nonce: bool, nonce: &str, boot: &str) -> i64 {
    if !has_action || action_code(action) == 0 {
        return 2;
    }
    if nonce_ok(has_boot_nonce, nonce, boot) == 0 {
        return 3;
    }
    return 0;
}

pub fn forget_code(has: bool, forget: &str) -> i64 {
    if !has {
        return 0;
    }
    let bytes = forget.as_bytes();
    if equal_bytes(bytes, "terminal-helper") {
        return 1;
    }
    if equal_bytes(bytes, "last-cleanup") {
        return 2;
    }
    return 0;
}
