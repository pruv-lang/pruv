use std::collections::HashSet;

// LMAP-QI. Inputs are in the host boundary domain described in README.md.

pub fn uuid_ok(text: &str) -> bool {
    let bytes: &[u8] = text.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    let mut i: usize = 0;
    while i < 36 {
        let b: u8 = bytes[i];
        if i == 8 || i == 13 || i == 18 || i == 23 {
            if b != 45 {
                return false;
            }
        } else {
            if !((48 <= b && b <= 57) || (97 <= b && b <= 102) || (65 <= b && b <= 70)) {
                return false;
            }
        }
        i = i + 1;
    }
    true
}

pub fn incoming_name_ok(text: &str) -> bool {
    let bytes: &[u8] = text.as_bytes();
    if bytes.len() != 40 && bytes.len() != 41 {
        return false;
    }
    let mut i: usize = 0;
    while i < 36 {
        let b: u8 = bytes[i];
        if !(b == 45 || (48 <= b && b <= 57) || (97 <= b && b <= 102)) {
            return false;
        }
        i = i + 1;
    }
    return bytes[36] == 46 && (
        (bytes.len() == 40 && bytes[37] == 112 && bytes[38] == 110 && bytes[39] == 103)
        || (bytes.len() == 41 && bytes[37] == 99 && bytes[38] == 108 && bytes[39] == 105 && bytes[40] == 112)
    );
}

pub fn png_head(head: &[u8]) -> bool {
    return head.len() >= 33
        && head[0] == 137 && head[1] == 80 && head[2] == 78 && head[3] == 71 && head[4] == 13 && head[5] == 10 && head[6] == 26 && head[7] == 10
        && head[8] == 0 && head[9] == 0 && head[10] == 0 && head[11] == 13 && head[12] == 73 && head[13] == 72 && head[14] == 68 && head[15] == 82;
}

pub fn png_width(head: &[u8]) -> i64 {
    if !png_head(head) {
        return -1;
    }
    let dimension: u32 = u32::from(head[16]) * 16777216 + u32::from(head[17]) * 65536 + u32::from(head[18]) * 256 + u32::from(head[19]);
    i64::from(dimension)
}

pub fn png_height(head: &[u8]) -> i64 {
    if !png_head(head) {
        return -1;
    }
    let dimension: u32 = u32::from(head[20]) * 16777216 + u32::from(head[21]) * 65536 + u32::from(head[22]) * 256 + u32::from(head[23]);
    i64::from(dimension)
}

pub fn is_webp(head: &[u8]) -> bool {
    return head.len() >= 12 && head[0] == 82 && head[1] == 73 && head[2] == 70 && head[3] == 70
        && head[8] == 87 && head[9] == 69 && head[10] == 66 && head[11] == 80;
}

pub fn board_id_code(text: &str, is_string: bool, is_card: bool) -> i64 {
    if is_string && uuid_ok(text) {
        return 0;
    }
    if is_card {
        return 2;
    }
    1
}

fn line_end(text: &str, start: usize) -> usize {
    let bytes: &[u8] = text.as_bytes();
    let n: usize = bytes.len();
    let mut end: usize = start;
    while end < n && bytes[end] != 10 {
        end = end + 1;
    }
    end
}

pub fn card_ids_code(joined: &str, is_array: bool) -> i64 {
    if !is_array {
        return 2;
    }
    if joined.len() == 0 || uuid_ok(joined) {
        return 0;
    }
    let n: usize = joined.len();
    let mut start: usize = 0;
    let mut count: usize = 0;
    while count < 500 {
        let end: usize = line_end(joined, start);
        if !uuid_ok(&joined[start..end]) {
            return 2;
        }
        if end == n {
            return 0;
        }
        start = end + 1;
        count = count + 1;
    }
    2
}

pub fn card_ids_dedup(joined: &str) -> String {
    if joined.len() == 0 || uuid_ok(joined) {
        return joined.to_owned();
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: String = String::new();
    let n: usize = joined.len();
    let mut start: usize = 0;
    loop {
        let end: usize = line_end(joined, start);
        let id: &str = &joined[start..end];
        let separator = !seen.is_empty();
        if seen.insert(id) {
            if separator {
                out.push_str("\n");
            }
            out.push_str(id);
        }
        if end == n {
            break;
        }
        start = end + 1;
    }
    out
}

fn control(b: u8) -> bool {
    b <= 31 || b == 127
}

fn next_point(text: &str, start: usize) -> usize {
    let bytes: &[u8] = text.as_bytes();
    let n: usize = bytes.len();
    let mut end: usize = start + 1;
    while end < n && bytes[end] >= 128 && bytes[end] < 192 {
        end = end + 1;
    }
    end
}

// ES String.trim whitespace after ASCII control normalization.
fn name_space(bytes: &[u8], start: usize, end: usize) -> bool {
    let a: u8 = bytes[start];
    if control(a) || a == 32 {
        return true;
    }
    if end - start == 2 {
        return a == 194 && bytes[start + 1] == 160;
    }
    if end - start != 3 {
        return false;
    }
    let b: u8 = bytes[start + 1];
    let c: u8 = bytes[start + 2];
    return (a == 225 && b == 154 && c == 128)
        || (a == 226 && b == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
        || (a == 226 && b == 129 && c == 159)
        || (a == 227 && b == 128 && c == 128)
        || (a == 239 && b == 187 && c == 191);
}

pub fn name_clean(text: &str) -> String {
    let bytes: &[u8] = text.as_bytes();
    let n: usize = bytes.len();
    if n == 0 {
        return String::new();
    }
    if n == 1 {
        if control(bytes[0]) || bytes[0] == 32 {
            return String::new();
        }
        return text.to_owned();
    }
    let mut start: usize = 0;
    let mut kept_end: usize = 0;
    let mut cursor: usize = 0;
    let mut points: usize = 0;
    while cursor < n && points < 60 {
        let end: usize = next_point(text, cursor);
        if name_space(bytes, cursor, end) {
            if points == 0 {
                start = end;
                kept_end = end;
            } else {
                points = points + 1;
            }
        } else {
            points = points + 1;
            kept_end = end;
        }
        cursor = end;
    }
    let mut out: String = String::new();
    cursor = start;
    let mut run: usize = start;
    while cursor < kept_end {
        if control(bytes[cursor]) {
            out.push_str(&text[run..cursor]);
            out.push_str(" ");
            run = cursor + 1;
        }
        cursor = cursor + 1;
        // cursor can be in a continuation byte; only run must stay a boundary.
    }
    out.push_str(&text[run..kept_end]);
    out
}

pub fn name_code(text: &str, is_string: bool) -> i64 {
    if !is_string {
        return 1;
    }
    let clean: String = name_clean(text);
    if clean.len() == 0 {
        return 2;
    }
    0
}

pub fn geometry_code(x: i64, y: i64, w: i64, h: i64, kinds: bool) -> i64 {
    if kinds && -1000000 <= x && x <= 1000000 && -1000000 <= y && y <= 1000000
        && 1 <= w && w <= 100000 && 1 <= h && h <= 100000 { return 0; }
    1
}

pub fn image_limits_ok(bytes: i64, width: i64, height: i64) -> bool {
    return 1 <= bytes && bytes <= 41943040 && 1 <= width && width <= 16384
        && 1 <= height && height <= 16384 && width * height <= 40000000;
}

pub fn thumb_ok(head: &[u8], bytes: i64, present: bool, typed: bool) -> bool {
    !present || (typed && 1 <= bytes && bytes <= 2097152 && is_webp(head))
}

pub fn attach_limits_ok(bytes: i64, width: i64, height: i64) -> bool {
    bytes <= 20971520 && width <= 16384 && height <= 16384 && width * height <= 16777216
}
