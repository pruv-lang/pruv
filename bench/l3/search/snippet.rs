fn references(b: &[u8], from: usize, end: usize, mask: &mut [u8]) {
    let mut i = from;
    while i + 1 < end {
        let start = i;
        i += 1;
        if b[start] != 64 || b[i] != 91 {
            continue;
        }
        let mut j = i + 1;
        while j < end && !matches!(b[j], 93 | 91 | 10) {
            if b[j] == 92 {
                if j + 1 >= end || !matches!(b[j + 1], 92 | 91 | 93) {
                    break;
                }
                j += 1;
            }
            j += 1;
        }
        if j + 44 > end || &b[j..j + 7] != b"](chat:" || b[j + 43] != 41 {
            continue;
        }
        let mut valid = true;
        for k in 0..36 {
            let c = b[j + 7 + k];
            if matches!(k, 8 | 13 | 18 | 23) {
                if c != 45 {
                    valid = false
                }
            } else if !(c.is_ascii_digit() || (97..=102).contains(&c)) {
                valid = false
            }
        }
        if valid {
            mask[i - from] = 2;
            for a in j..j + 44 {
                mask[a - from] = 2;
            }
            i = j + 44;
        }
    }
}
fn reach() -> usize {
    400
}
fn head_limit() -> usize {
    14
}
fn tail_limit() -> usize {
    70
}

fn next_boundary(s: &str, i: usize, _end: usize) -> usize {
    let mut j = i + 1;
    while !s.is_char_boundary(j) {
        j = j + 1;
    }
    j
}

fn prev_boundary(s: &str, i: usize) -> usize {
    let mut j = i - 1;
    while !s.is_char_boundary(j) {
        j = j - 1;
    }
    j
}

fn units(byte: u8) -> usize {
    if byte >= 240 {
        return 2;
    }
    1
}

fn walk_left(s: &str, start: usize, limit: usize, widen: bool) -> usize {
    let bytes = s.as_bytes();
    let mut i = start;
    let mut used = 0;
    while i > 0 && used < limit {
        let j = prev_boundary(s, i);
        let added = units(bytes[j]);
        if used + added > limit {
            if widen {
                return j;
            }
            return i;
        }
        used = used + added;
        i = j;
    }
    i
}

fn walk_right(s: &str, start: usize, limit: usize, widen: bool) -> usize {
    let bytes = s.as_bytes();
    let mut i = start;
    let mut used = 0;
    while i < s.len() && used < limit {
        let j = next_boundary(s, i, s.len());
        let added = units(bytes[i]);
        if used + added > limit {
            if widen {
                return j;
            }
            return i;
        }
        used = used + added;
        i = j;
    }
    i
}

fn letter(c: u8) -> bool {
    (65 <= c && c <= 90) || (97 <= c && c <= 122)
}

fn name_byte(c: u8) -> bool {
    letter(c) || (48 <= c && c <= 57) || c == 95 || c == 58 || c == 46 || c == 45
}

fn space(bytes: &[u8], i: usize, end: usize) -> bool {
    let a = bytes[i];
    if a == 32 || (9 <= a && a <= 13) {
        return true;
    }
    if end - i < 2 {
        return false;
    }
    let b = bytes[i + 1];
    if a == 194 && b == 160 {
        return true;
    }
    if end - i < 3 {
        return false;
    }
    let c = bytes[i + 2];
    (a == 225 && b == 154 && c == 128)
        || (a == 226 && b == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
        || (a == 226 && b == 129 && c == 159)
        || (a == 227 && b == 128 && c == 128)
        || (a == 239 && b == 187 && c == 191)
}

// The caller has located '<'. The slash and letter may straddle the window start.
fn name_start(bytes: &[u8], open: usize, end: usize) -> usize {
    let mut i = open + 1;
    if i < end && bytes[i] == 47 {
        i = i + 1;
    }
    if i < end && letter(bytes[i]) {
        return i;
    }
    end
}

pub fn tag_end(bytes: &[u8], open: usize, end: usize) -> usize {
    let mut i = name_start(bytes, open, end);
    if i == end {
        return open;
    }
    i = i + 1;
    while i < end && name_byte(bytes[i]) {
        i = i + 1;
    }
    if i < end && space(bytes, i, end) {
        i = i + 1;
        while i < end && bytes[i] != 60 && bytes[i] != 62 {
            i = i + 1;
        }
    } else {
        if i < end && bytes[i] == 47 {
            i = i + 1;
        }
    }
    if i < end && bytes[i] == 62 {
        return i + 1;
    }
    open
}

fn first_angle(bytes: &[u8], start: usize, end: usize) -> usize {
    let mut i = start;
    while i < end && bytes[i] != 60 && bytes[i] != 62 {
        i = i + 1;
    }
    i
}

fn last_angle(bytes: &[u8], start: usize, end: usize) -> usize {
    let mut i = end;
    while i > start {
        i = i - 1;
        if bytes[i] == 60 || bytes[i] == 62 {
            return i;
        }
    }
    end
}

pub fn open_tail(bytes: &[u8], start: usize, end: usize) -> usize {
    let open = last_angle(bytes, start, end);
    if open < end && bytes[open] == 60 && name_start(bytes, open, end) < end {
        return open;
    }
    end
}

fn erase(
    blank: &mut [u8],
    from: usize,
    start: usize,
    end: usize,
    match_start: usize,
    match_end: usize,
) {
    let mut i = start;
    while i < end {
        if i < match_start || i >= match_end {
            blank[i - from] = 1;
        }
        i = i + 1;
    }
}

// An empty mask selects unmasked input. The builder carries spaces across joins.
fn append(mut out: String, s: &str, blank: &[u8], from: usize, start: usize, end: usize) -> String {
    let bytes = s.as_bytes();
    let mut i = start;
    while i < end {
        let j = next_boundary(s, i, end);
        if !blank.is_empty() && blank[i - from] == 2 {
            i = j;
            continue;
        }
        if (blank.len() != 0 && blank[i - from] != 0) || space(bytes, i, end) {
            if out.len() == 0 || out.as_bytes()[out.len() - 1] != 32 {
                out.push_str(" ");
            }
        } else {
            out.push_str(&s[i..j]);
        }
        i = j;
    }
    out
}

fn finish(mut out: String, cut: bool) -> String {
    if cut {
        out.push_str("…");
    }
    out
}

pub fn snippet(value: &str, match_start: usize, match_end: usize, hide: bool) -> String {
    let bytes = value.as_bytes();
    let n = value.len();
    let from = walk_left(value, match_start, reach(), true);
    let to = walk_right(value, match_end, reach(), true);
    let mut blank = vec![0; to - from];

    let mut i = from;
    while i < to {
        if bytes[i] == 60 {
            let end = tag_end(bytes, i, to);
            if end > i {
                erase(&mut blank, from, i, end, match_start, match_end);
                i = end;
            } else {
                i = i + 1;
            }
        } else {
            i = i + 1;
        }
    }
    if from > 0 {
        let lead = walk_left(value, from, reach(), false);
        let open = last_angle(bytes, lead, from);
        let mut prefix_end = to;
        if to - from > 2 {
            prefix_end = from + 2;
        }
        if open < from && bytes[open] == 60 && name_start(bytes, open, prefix_end) < prefix_end {
            let close = first_angle(bytes, from, to);
            if close < to && bytes[close] == 62 {
                erase(&mut blank, from, from, close + 1, match_start, match_end);
            }
        }
    }
    if to < n {
        let open = open_tail(bytes, from, to);
        if open < to {
            let trail = walk_right(value, to, reach(), false);
            let close = first_angle(bytes, to, trail);
            if close < trail && bytes[close] == 62 {
                erase(&mut blank, from, open, to, match_start, match_end);
            }
        }
    }

    if !hide {
        references(bytes, from, to, &mut blank);
    }
    let empty: &[u8] = &[];
    let before = append(String::new(), value, &blank, from, from, match_start);
    let after = append(String::new(), value, &blank, from, match_end, to);
    let head = walk_left(&before, before.len(), head_limit(), false);
    let tail = walk_right(&after, 0, tail_limit(), false);
    let mut out = String::new();
    if from > 0 || head > 0 {
        out.push_str("…");
    }
    out = append(out, &before, empty, 0, head, before.len());
    out = append(out, value, &blank, from, match_start, match_end);
    out = append(out, &after, empty, 0, 0, tail);
    finish(out, to < n || tail < after.len())
}
