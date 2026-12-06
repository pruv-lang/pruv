pub fn remote_text_total_max() -> i64 {
    20_000
}

fn is_lead(byte: u8) -> bool {
    byte < 128 || byte >= 192
}

pub fn code_points(text: &str) -> i64 {
    let mut count: usize = 0;
    for byte in text.bytes() {
        if is_lead(byte) {
            count += 1;
        }
    }
    count as i64
}

pub fn merge_verdict(has_last: bool, started: bool, last_is_text: bool, input_is_text: bool, last_count: i64, added: i64, max: i64) -> i64 {
    if has_last && !started && last_is_text && input_is_text && last_count + added <= max {
        return 1;
    }
    0
}

fn preview_end(text: &str, max_points: i64) -> usize {
    let limit = usize::try_from(max_points).unwrap_or(usize::MAX);
    let mut count: usize = 0;
    for (i, byte) in text.bytes().enumerate() {
        if is_lead(byte) {
            if count == limit {
                return i;
            }
            count += 1;
        }
    }
    text.len()
}

pub fn preview(text: &str, max_points: i64) -> String {
    let end = preview_end(text, max_points);
    let mut shown = text[..end].to_owned();
    if end < text.len() {
        shown.push_str("…");
    }
    shown
}

pub fn preview_cut(text: &str, max_points: i64) -> i64 {
    i64::from(preview_end(text, max_points) < text.len())
}

pub fn is_release(kind: i64, phase: i64) -> i64 {
    if kind == 1 && phase == 1 {
        return 1;
    }
    0
}
