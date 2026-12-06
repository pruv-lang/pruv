pub fn eval_value_bytes() -> i64 {
    return 6144;
}

pub fn eval_error_bytes() -> i64 {
    return 1024;
}

pub fn text_bytes(text: &str) -> i64 {
    return text.len() as i64;
}

pub fn needs_ellipsis(n: i64, limit: i64) -> i64 {
    if n > limit { return 1; }
    return 0;
}

pub fn page_cut_len(text: &str, limit: i64) -> i64 {
    if text.len() as i64 <= limit { return text.len() as i64; }
    let mut at: usize = limit as usize;
    while at > 0 && text.as_bytes()[at] >= 128 && text.as_bytes()[at] < 192 {
        at = at - 1;
    }
    return at as i64;
}

pub fn cut_bytes_len(text: &str, limit: i64) -> i64 {
    if text.len() as i64 <= limit { return text.len() as i64; }
    let mut end: usize = page_cut_len(text, limit) as usize;
    while end >= 3 && text.as_bytes()[end - 3] == 239 && text.as_bytes()[end - 2] == 191 && text.as_bytes()[end - 1] == 189 {
        end = end - 3;
    }
    return end as i64;
}

pub fn pack_first_room() -> i64 {
    return eval_value_bytes() - 64;
}

pub fn pack_room(round_in: i64, room: i64, out_bytes: i64) -> i64 {
    if out_bytes <= eval_value_bytes() { return -1; }
    if round_in == 11 { return -2; }
    let overshoot: i64 = out_bytes - eval_value_bytes();
    if room <= overshoot + 16 { return 0; }
    return room - overshoot - 16;
}
