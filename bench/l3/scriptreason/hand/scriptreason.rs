fn byte_len(s: &str) -> usize {
    return s.len();
}

fn byte(s: &str, i: usize) -> u8 {
    return s.as_bytes()[i];
}

fn ascii_digit(c: u8) -> bool {
    return c >= 48 && c <= 57;
}

fn lower(c: u8) -> u8 {
    if c >= 65 && c <= 90 { return c + 32; }
    return c;
}

fn matches_at(s: &str, lo: usize, hi: usize, word: &str, fold: bool) -> bool {
    if lo > hi || byte_len(word) > hi - lo { return false; }
    let mut j: usize = 0;
    while j < byte_len(word) {
        let c: u8 = byte(s, lo + j);
        let want: u8 = byte(word, j);
        if fold {
            if lower(c) != want { return false; }
        } else {
            if c != want { return false; }
        }
        j = j + 1;
    }
    return true;
}

fn same(s: &str, a: usize, b: usize, width: usize) -> bool {
    let mut j: usize = 0;
    while j < width {
        if byte(s, a + j) != byte(s, b + j) { return false; }
        j = j + 1;
    }
    return true;
}

fn char_width(c: u8) -> usize {
    if c < 128 { return 1; }
    if c < 224 { return 2; }
    if c < 240 { return 3; }
    return 4;
}

// These byte patterns cover the ECMAScript WhiteSpace and LineTerminator sets.
fn space(s: &str, i: usize, end: usize) -> bool {
    let c: u8 = byte(s, i);
    if c < 128 { return c == 32 || (c >= 9 && c <= 13); }
    if end - i >= 2 && c == 194 && byte(s, i + 1) == 160 { return true; }
    if end - i < 3 { return false; }
    let d: u8 = byte(s, i + 1);
    let e: u8 = byte(s, i + 2);
    return (c == 225 && d == 154 && e == 128)
        || (c == 226 && d == 128 && ((e >= 128 && e <= 138) || e == 168 || e == 169 || e == 175))
        || (c == 226 && d == 129 && e == 159)
        || (c == 227 && d == 128 && e == 128)
        || (c == 239 && d == 187 && e == 191);
}

fn dot_stop(s: &str, i: usize, end: usize) -> bool {
    let c: u8 = byte(s, i);
    return c == 13 || c == 10
        || (end - i >= 3 && c == 226 && byte(s, i + 1) == 128
            && (byte(s, i + 2) == 168 || byte(s, i + 2) == 169));
}

fn prefix_cut(s: &str, lo: usize, hi: usize, cap: usize) -> usize {
    let mut i: usize = lo;
    let mut left: usize = cap;
    while i < hi {
        let width: usize = char_width(byte(s, i));
        let mut units: usize = 1;
        if width == 4 { units = 2; }
        if units > left || width > hi - i { return i; }
        left = left - units;
        i = i + width;
    }
    return hi;
}

fn suffix_cut(s: &str, lo: usize, hi: usize, cap: usize) -> usize {
    let mut i: usize = hi;
    let mut left: usize = cap;
    while i > lo {
        let mut start: usize = i - 1;
        while start > lo && byte(s, start) >= 128 && byte(s, start) < 192 {
            start = start - 1;
        }
        let mut units: usize = 1;
        if i - start == 4 { units = 2; }
        if units > left { return i; }
        left = left - units;
        i = start;
    }
    return lo;
}

fn error_at(s: &str, i: usize, hi: usize) -> bool {
    return matches_at(s, i, hi, "error", true) || matches_at(s, i, hi, "not found", true)
        || matches_at(s, i, hi, "cannot find", true) || matches_at(s, i, hi, "no such file", true)
        || matches_at(s, i, hi, "denied", true) || matches_at(s, i, hi, "enoent", true)
        || matches_at(s, i, hi, "eacces", true) || matches_at(s, i, hi, "exception", true);
}

fn extension_end(s: &str, lo: usize, i: usize) -> bool {
    if i - lo >= 3 {
        let a: u8 = byte(s, i - 3);
        let b: u8 = byte(s, i - 2);
        let c: u8 = byte(s, i - 1);
        let script: bool = (b == 106 || b == 116) && c == 115;
        if a == 46 && (script || (b == 112 && c == 121)
            || (b == 115 && c == 104) || (b == 114 && c == 98)) { return true; }
        if i - lo >= 4 && byte(s, i - 4) == 46 {
            return (script && (a == 99 || a == 109)) || (a == 112 && b == 115 && c == 49);
        }
    }
    return false;
}

// The previous digit group carries the eligibility of its opening colon.
// The current group can end the expression directly or extend that group.
fn location_suffix(s: &str, lo: usize, hi: usize, stack: bool) -> bool {
    let mut end: usize = hi;
    if stack && byte(s, end - 1) == 41 { end = end - 1; }
    let mut i: usize = lo;
    let mut first: bool = false;
    let mut second: bool = false;
    let mut digits: bool = false;
    let mut before: bool = false;
    let mut node: bool = false;
    while i < end {
        let c: u8 = byte(s, i);
        if stack && dot_stop(s, i, end) && i - lo != 2 { return false; }
        if stack && matches_at(s, i, hi, "node:", false) { node = true; }
        if c == 58 {
            second = digits && first;
            if stack {
                first = before;
            } else {
                first = extension_end(s, lo, i);
            }
            digits = false;
        } else {
            if ascii_digit(c) {
                digits = true;
            } else {
                digits = false;
                first = false;
                second = false;
            }
        }
        before = i - lo > 2 && c != 58 && !space(s, i, end);
        let width: usize = char_width(c);
        if width > end - i { return false; }
        i = i + width;
    }
    if stack { return digits && second && !node; }
    return digits && (first || second);
}

fn python_place(s: &str, lo: usize, hi: usize) -> bool {
    if !matches_at(s, lo, hi, "File \"", false) { return false; }
    let mut i: usize = lo + 6;
    while i < hi {
        if dot_stop(s, i, hi) { return false; }
        if i > lo + 6 && hi - i >= 9 && matches_at(s, i, hi, "\", line ", false)
            && ascii_digit(byte(s, i + 8)) { return true; }
        let width: usize = char_width(byte(s, i));
        if width > hi - i { return false; }
        i = i + width;
    }
    return false;
}

pub fn stderr_reason(s: &str) -> Vec<i64> {
    let end: usize = byte_len(s);
    let mut tail_lo: usize = 0;
    let mut tail_hi: usize = 0;
    let mut error_lo: usize = 0;
    let mut error_hi: usize = 0;
    let mut stack_lo: usize = 0;
    let mut stack_hi: usize = 0;
    let mut python_lo: usize = 0;
    let mut python_hi: usize = 0;
    let mut suffix_lo: usize = 0;
    let mut suffix_hi: usize = 0;
    let mut cursor: usize = 0;
    while cursor < end {
        let mut lo: usize = cursor;
        let mut hi: usize = cursor;
        let mut caret_only: bool = true;
        let mut started: bool = false;
        while cursor < end && byte(s, cursor) != 10 {
            let c: u8 = byte(s, cursor);
            let width: usize = char_width(c);
            if width > end - cursor { break; }
            let next: usize = cursor + width;
            if !space(s, cursor, end) {
                if !started { lo = cursor; }
                started = true;
                hi = next;
                if c != 94 { caret_only = false; }
            } else {
                if started { caret_only = false; }
            }
            cursor = next;
        }
        // Trailing whitespace is already outside hi. Check the trimmed caret run.
        if started && !caret_only {
            let mut caret: usize = lo;
            while caret < hi && byte(s, caret) == 94 { caret = caret + 1; }
            caret_only = caret == hi;
        }
        if cursor < end { cursor = cursor + 1; }
        if !started || caret_only { continue; }
        if hi - lo >= 10 && matches_at(s, lo, hi, "Node.js v", false)
            && ascii_digit(byte(s, lo + 9)) { continue; }

        if hi - lo > 2 && byte(s, lo) == 97 && byte(s, lo + 1) == 116 && space(s, lo + 2, hi) {
            if stack_hi == 0 && location_suffix(s, lo, hi, true) {
                stack_lo = lo;
                stack_hi = hi;
            }
            continue;
        }
        tail_lo = lo;
        tail_hi = hi;
        let mut i: usize = lo;
        while i < hi {
            if error_at(s, i, hi) {
                error_lo = lo;
                error_hi = hi;
                break;
            }
            i = i + 1;
        }
        if python_place(s, lo, hi) {
            python_lo = lo;
            python_hi = hi;
        }
        if suffix_hi == 0 && !matches_at(s, lo, hi, "node:", false)
            && location_suffix(s, lo, hi, false) {
            suffix_lo = lo;
            suffix_hi = hi;
        }
    }
    if error_hi != 0 {
        tail_lo = error_lo;
        tail_hi = error_hi;
    }
    if stack_hi == 0 {
        stack_lo = python_lo;
        stack_hi = python_hi;
    }
    if stack_hi == 0 {
        stack_lo = suffix_lo;
        stack_hi = suffix_hi;
    }
    if stack_hi - stack_lo == tail_hi - tail_lo && same(s, stack_lo, tail_lo, tail_hi - tail_lo) {
        stack_lo = 0;
        stack_hi = 0;
    }
    tail_hi = prefix_cut(s, tail_lo, tail_hi, 200);
    stack_lo = suffix_cut(s, stack_lo, stack_hi, 199);
    let mut out: Vec<i64> = Vec::new();
    out.push(tail_lo as i64);
    out.push(tail_hi as i64);
    out.push(stack_lo as i64);
    out.push(stack_hi as i64);
    return out;
}

pub fn text_ok(kind: i64, units: i64, max_units: i64) -> bool {
    return kind == 1 && units > 0 && units <= max_units;
}

pub fn whole_kind(kind: i64, value: i64, max_value: i64) -> i64 {
    if kind == 0 { return -1; }
    if kind != 2 || value < 0 || value > max_value { return -2; }
    return value;
}

pub fn needs_plan(names: &str, labels: &str, layout: &[i64], max_count: usize,
                  name_max: usize, label_max: usize) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut i: usize = 0;
    let mut name_lo: usize = 0;
    let mut label_lo: usize = 0;
    while i + 1 < layout.len() && out.len() / 4 < max_count {
        let Ok(name_size) = usize::try_from(layout[i]) else { break; };
        if name_size > names.len() - name_lo { break; }
        let label_size: i64 = layout[i + 1];
        let name_hi: usize = name_lo + name_size;
        let mut label_hi: usize = label_lo;
        if label_size >= 0 {
            let Ok(width) = usize::try_from(label_size) else { break; };
            if width > labels.len() - label_lo { break; }
            label_hi = label_lo + width;
        }
        if name_size > 0 && prefix_cut(names, name_lo, name_hi, name_max) == name_hi {
            let mut duplicate: bool = false;
            let mut j: usize = 0;
            while j < out.len() {
                let Ok(prev) = usize::try_from(out[j + 1]) else { break; };
                let Ok(prev_hi) = usize::try_from(out[j + 2]) else { break; };
                if prev_hi < prev || prev_hi > names.len() { break; }
                if prev_hi - prev == name_size && same(names, prev, name_lo, name_size) {
                    duplicate = true;
                    break;
                }
                j = j + 4;
            }
            if !duplicate {
                let mut label_cut: i64 = -1;
                if label_size >= 0 {
                    label_cut = (prefix_cut(labels, label_lo, label_hi, label_max) - label_lo) as i64;
                }
                out.push((i / 2) as i64);
                out.push(name_lo as i64);
                out.push(name_hi as i64);
                out.push(label_cut);
            }
        }
        i = i + 2;
        name_lo = name_hi;
        label_lo = label_hi;
    }
    return out;
}
