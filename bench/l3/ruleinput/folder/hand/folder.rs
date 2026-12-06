// Hand Rust for the pure parts of Lair src/backend/folder-requests.ts (54e1878a): listFolderRequest / locatePath.
// Byte walks use u8 / usize (never widened to i64). Lengths are JS UTF-16 units counted from UTF-8 bytes.

fn byte_len(s: &str) -> usize {
    s.len()
}

fn byte(s: &str, i: usize) -> u8 {
    s.as_bytes()[i]
}

fn root_cap() -> usize {
    32768
}

// SEARCH_NAME_MAX (src/backend/inputs/common.ts:45).
fn search_cap() -> usize {
    200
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

// listFolderRequest input ladder: 0 ok, 1 closing, 2 root invalid, 3 path invalid, 4 search name refused.
pub fn list_input_verdict(closing: bool, root_is_text: bool, root_abs: bool, root: &str, path_given: bool,
    path_is_text: bool, path_abs: bool, path: &str, query_given: bool, query_is_text: bool, query: &str) -> i64 {
    if closing {
        return 1;
    }
    if !root_is_text || !root_abs || units_over(root, root_cap()) {
        return 2;
    }
    if path_given && (!path_is_text || !path_abs || units_over(path, root_cap())) {
        return 3;
    }
    if query_given && (!query_is_text || units_over(query, search_cap())) {
        return 4;
    }
    0
}

// locatePath checks before / after realpath and lstat: 0 ok, 1 closing, 2 invalid path, 3 sensitive, 4 link, 5 not a file.
pub fn locate_verdict(closing: bool, is_text: bool, is_abs: bool, value: &str, sensitive_real: bool,
    sensitive_given: bool, link_given: bool, link_real: bool, is_file: bool) -> i64 {
    if closing {
        return 1;
    }
    if !is_text || !is_abs || units_over(value, root_cap()) {
        return 2;
    }
    if sensitive_real || sensitive_given {
        return 3;
    }
    if link_given || link_real {
        return 4;
    }
    if !is_file {
        return 5;
    }
    0
}

// base known and (the path is within base, or a trusted project knows it): 1 inside, 0 outside.
pub fn inside_verdict(base_known: bool, within_base: bool, project_known: bool) -> i64 {
    if base_known && (within_base || project_known) {
        return 1;
    }
    0
}
