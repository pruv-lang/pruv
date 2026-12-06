pub fn signature_limit() -> i64 {
    return 100000;
}

pub fn fill_fields_limit() -> i64 {
    return 30;
}

fn units(b: u8) -> usize {
    if b >= 240 { return 2; }
    if b < 128 || b >= 192 { return 1; }
    return 0;
}

pub fn sig_units(sig: &str) -> i64 {
    let bytes = sig.as_bytes();
    let n: usize = bytes.len();
    let limit: usize = signature_limit() as usize;
    let mut i: usize = 0;
    let mut count: usize = 0;
    while i < n {
        let b: u8 = bytes[i];
        count = count + units(b);
        if count > limit { return 100001; }
        i = i + 1;
    }
    return count as i64;
}

pub fn code_field_ok(is_object: bool, e_is_int: bool, e: i64, expect: i64, sig_is_string: bool, units: i64) -> i64 {
    if is_object && e_is_int && e == expect && sig_is_string && units <= signature_limit() { return 1; }
    return 0;
}

pub fn groups_len_ok(is_object: bool, is_array: bool, len: i64) -> i64 {
    if is_object && is_array && len <= fill_fields_limit() { return 1; }
    return 0;
}

pub fn group_shape_ok(is_array: bool, len: i64) -> i64 {
    if is_array && 2 <= len && len <= 8 { return 1; }
    return 0;
}

pub fn meta_final_ok(count: i64, has_single: bool, group_count: i64) -> i64 {
    if count <= fill_fields_limit() && (has_single || group_count > 0) { return 1; }
    return 0;
}

pub fn max_length_known(is_array: bool, is_number: bool, is_integer: bool) -> i64 {
    if is_array && is_number && is_integer { return 1; }
    return 0;
}

pub fn option_count(is_array: bool, options_is_array: bool, len: i64) -> i64 {
    if is_array && options_is_array { return len; }
    return 0;
}

pub fn pick_code_fields(has_single: bool, max_known: bool, single_max: i64, digits: i64, group_lens: &[i64]) -> i64 {
    if has_single && max_known && (single_max < 0 || single_max >= digits) { return 1; }
    let n: usize = group_lens.len();
    let mut i: usize = 0;
    let mut matches: usize = 0;
    let mut first: usize = 0;
    while i < n {
        if group_lens[i] == digits {
            if matches == 0 { first = i; }
            matches = matches + 1;
        }
        i = i + 1;
    }
    if matches == 1 { return first as i64 + 2; }
    return 0;
}

pub fn need_kinds_mask(conv: i64, kind: i64) -> i64 {
    if conv == 1 || conv == 2 { return 3072; }
    return 1 << kind;
}
