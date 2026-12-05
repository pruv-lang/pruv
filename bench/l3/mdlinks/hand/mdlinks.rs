fn max_text() -> usize { return 1000; }
fn max_target() -> usize { return 1024; }

fn byte(s: &str, i: usize) -> u8 {
    let bytes = s.as_bytes();
    if i < bytes.len() { return bytes[i]; }
    return 0;
}

fn units(b: u8) -> usize {
    if b >= 240 { return 2; }
    if 128 <= b && b < 192 { return 0; }
    return 1;
}

// Advance past one UTF-8 scalar after an escape.
fn skip_scalar(s: &str, i: usize) -> usize {
    let n = s.len();
    let b = byte(s, i);
    let width: usize = if b >= 240 { 4 } else if b >= 224 { 3 } else if b >= 192 { 2 } else { 1 };
    if width <= n - i { return i + width; }
    return n;
}

fn letter(b: u8) -> bool {
    return (65 <= b && b <= 90) || (97 <= b && b <= 122);
}

fn escape(b: u8) -> bool {
    return b == b'(' || b == b')' || b == b'\\';
}

fn local(s: &str, i: usize) -> bool {
    let a = byte(s, i);
    let b = byte(s, i + 1);
    let c = byte(s, i + 2);
    return (a == b'/' && b != b'/') || (a == b'~' && b == b'/')
        || (letter(a) && b == b':' && (c == b'/' || c == b'\\'));
}

fn ws(s: &str, i: usize) -> usize {
    let a = byte(s, i);
    let b = byte(s, i + 1);
    let c = byte(s, i + 2);
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if a == 194 && b == 160 { return 2; }
    if (a == 225 && b == 154 && c == 128)
        || (a == 226 && b == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
        || (a == 226 && b == 129 && c == 159) || (a == 227 && b == 128 && c == 128)
        || (a == 239 && b == 187 && c == 191) { return 3; }
    return 0;
}

fn ws_before(s: &str, lo: usize, hi: usize) -> usize {
    if hi > lo && ws(s, hi - 1) == 1 { return 1; }
    if hi >= lo && hi - lo >= 2 && ws(s, hi - 2) == 2 { return 2; }
    if hi >= lo && hi - lo >= 3 && ws(s, hi - 3) == 3 { return 3; }
    return 0;
}

fn trim_end(s: &str, lo: usize, hi: usize) -> usize {
    let mut j = hi;
    while j > lo {
        let width = ws_before(s, lo, j);
        if width == 0 { break; }
        j = j - width;
    }
    return j;
}

fn space(s: &str, lo: usize, hi: usize) -> bool {
    let mut i = lo;
    while i < hi {
        if byte(s, i) == b' ' { return true; }
        i = i + 1;
    }
    return false;
}

fn extension(s: &str, lo: usize, hi: usize) -> bool {
    let mut j = hi;
    while j > lo && hi - j < 8 {
        let b = byte(s, j - 1);
        if !(letter(b) || (48 <= b && b <= 57)) { break; }
        j = j - 1;
    }
    return j < hi && j > lo && byte(s, j - 1) == b'.';
}

fn paren_title(s: &str, lo: usize, hi: usize) -> bool {
    if hi <= lo || byte(s, hi - 1) != b')' { return false; }
    let mut j = hi - 1;
    while j > lo {
        let b = byte(s, j - 1);
        if b == b')' { return false; }
        if b == b'(' { return ws_before(s, lo, j - 1) > 0; }
        j = j - 1;
    }
    return false;
}

pub fn link_prefix(s: &str) -> i64 {
    if byte(s, 0) == b'!' && byte(s, 1) == b'[' { return 1; }
    if byte(s, 0) == b'[' { return 0; }
    return -1;
}

pub fn link_start(s: &str) -> i64 {
    let n = s.len();
    let mut open = n;
    let mut k = 0;
    while k < n {
        let b = byte(s, k);
        if b == b'\n' { open = n; }
        else if b == b'[' { open = k; }
        else if b == b']' && open < n && byte(s, k + 1) == b'(' && local(s, k + 2) {
            if open > 0 && byte(s, open - 1) == b'!' { return (open - 1) as i64; }
            return open as i64;
        }
        k = k + 1;
    }
    return -1;
}

fn miss() -> Vec<i64> {
    let mut out = Vec::new();
    out.push(0);
    return out;
}

fn read_ok(lo: i64, text_end: i64, target: i64, hi: i64, end: i64, posix: i64) -> Vec<i64> {
    let mut out = Vec::new();
    out.push(1);
    out.push(lo);
    out.push(text_end);
    out.push(target);
    out.push(hi);
    out.push(end);
    out.push(posix);
    return out;
}

fn tail_ok(start: i64, lo: i64, hi: i64, zero: i64) -> Vec<i64> {
    let mut out = Vec::new();
    out.push(1);
    out.push(start);
    out.push(lo);
    out.push(hi);
    out.push(zero);
    return out;
}

pub fn link_read(s: &str, open: i64) -> Vec<i64> {
    if open < 0 || open != link_prefix(s) { return miss(); }
    let n = s.len();
    let lo = open as usize + 1;
    let mut i = lo;
    let mut used = 0usize;
    while i < n && used < max_text() {
        let b = byte(s, i);
        if b == b'\n' || b == b'[' { return miss(); }
        if b == b']' { break; }
        i = i + 1;
        used = used + units(b);
        if b == b'\\' && i < n {
            used = used + units(byte(s, i));
            i = skip_scalar(s, i);
        }
    }
    if i >= n || used >= max_text() || byte(s, i) != b']' || byte(s, i + 1) != b'(' { return miss(); }
    let target = i + 2;
    if !local(s, target) { return miss(); }
    let posix = byte(s, target) == b'/' || byte(s, target) == b'~';
    let mut depth = 0usize;
    let mut has_space = false;
    let mut end = n;
    let mut first = n;
    let mut moved = false;
    let mut sep = false;
    let mut piece = target;
    let mut no_ext = false;
    let mut j = target;
    let mut taken = 0usize;
    while j < n && taken < max_target() {
        let b = byte(s, j);
        if b == b'\n' || b == b'\r' || b == b'<' || b == b'>' {
            if end == n { return miss(); }
            break;
        }
        if end < n && (b == b'[' || b == 96) { break; }
        if end < n {
            if b == b':' && byte(s, j + 1) == b'/' && byte(s, j + 2) == b'/' { break; }
            if b == b' ' && local(s, j + 1) { break; }
        }
        if end == n && posix && b == b'\\' && j + 1 < n && escape(byte(s, j + 1)) {
            j = j + 2;
            taken = taken + 2;
            continue;
        }
        if end == n && b == b' ' {
            has_space = true;
            let next = byte(s, j + 1);
            if next == b'"' || next == b'\'' { return miss(); }
        }
        if b == b'(' { depth = depth + 1; }
        else if b == b')' {
            if depth > 0 { depth = depth - 1; }
            else if end == n {
                end = j;
                first = j;
                no_ext = !extension(s, piece, j);
            } else if sep && no_ext {
                end = j;
                moved = true;
                sep = false;
                no_ext = !extension(s, piece, j);
            } else { break; }
        } else if b == b'/' || b == b'\\' {
            piece = j + 1;
            if end < n { sep = true; }
        }
        j = j + 1;
        taken = taken + units(b);
    }
    if end == n { return miss(); }
    let after = byte(s, first + 1);
    let keep_a = after == b'/';
    let keep_b = has_space && after == b' ';
    let keep_c = !no_ext && !space(s, first + 1, end);
    if moved && !keep_a && !keep_b && !keep_c {
        end = first;
        moved = false;
    }
    if !moved && !has_space { return miss(); }
    let hi = trim_end(s, target, end);
    if hi <= target || (!moved && !space(s, target, hi)) { return miss(); }
    if paren_title(s, target, hi) { return miss(); }
    return read_ok(lo as i64, i as i64, target as i64, hi as i64, (end + 1) as i64, if posix { 1 } else { 0 });
}

fn push_range(s: &str, lo: usize, hi: usize, mut out: String) -> String {
    if lo <= hi && hi <= s.len() && s.is_char_boundary(lo) && s.is_char_boundary(hi)
        && out.len() + hi - lo <= 1099511627776 {
        out.push_str(&s[lo..hi]);
    }
    return out;
}

pub fn link_href(s: &str, href_start: i64, href_end: i64, posix: i64) -> String {
    let mut out = String::new();
    if href_start < 0 || href_end < href_start || href_end as usize > s.len() { return out; }
    let mut lo = href_start as usize;
    let hi = href_end as usize;
    let mut i = lo;
    while posix == 1 && i + 1 < hi {
        if byte(s, i) == b'\\' && escape(byte(s, i + 1)) {
            out = push_range(s, lo, i, out);
            lo = i + 1;
            i = i + 2;
        } else { i = i + 1; }
    }
    return push_range(s, lo, hi, out);
}

fn skip_ws(s: &str, start: usize) -> usize {
    let n = s.len();
    let mut i = start;
    while i < n {
        let width = ws(s, i);
        if width == 0 || width > n - i { break; }
        i = i + width;
    }
    return i;
}

fn angle_closed(s: &str, target: usize) -> bool {
    let n = s.len();
    let mut i = target;
    while i < n && byte(s, i) != b'>' {
        i = i + 1;
    }
    if i == n { return false; }
    let mut j = skip_ws(s, i + 1);
    let b = byte(s, j);
    if b == b'"' || b == b'\'' || b == b'(' {
        let close = if b == b'(' { b')' } else { b };
        j = j + 1;
        while j < n && byte(s, j) != close {
            if b == b'(' && byte(s, j) == b'(' { return false; }
            j = j + 1;
        }
        if j >= n { return false; }
        j = skip_ws(s, j + 1);
    }
    return byte(s, j) == b')';
}

pub fn open_tail(s: &str) -> Vec<i64> {
    let n = s.len();
    let mut line = n;
    while line > 0 && byte(s, line - 1) != b'\n' {
        line = line - 1;
    }
    let mut mid = n;
    while mid > line {
        mid = mid - 1;
        if byte(s, mid) == b']' && byte(s, mid + 1) == b'(' { break; }
    }
    if byte(s, mid) != b']' || byte(s, mid + 1) != b'(' { return miss(); }
    let target = mid + 2;
    if byte(s, target) == b'<' {
        if angle_closed(s, target) { return miss(); }
    } else {
        let mut depth = 0usize;
        let mut i = target;
        while i < n {
            let b = byte(s, i);
            if b == b'\\' && i + 1 < n { i = skip_scalar(s, i + 1); continue; }
            if b == b'(' { depth = depth + 1; }
            else if b == b')' {
                if depth == 0 { return miss(); }
                depth = depth - 1;
            }
            i = i + 1;
        }
    }
    let mut nested = 0usize;
    let mut open = mid;
    let mut j = mid;
    while j > line {
        j = j - 1;
        if j > line && byte(s, j - 1) == b'\\' { continue; }
        let b = byte(s, j);
        if b == b']' { nested = nested + 1; }
        else if b == b'[' {
            if nested == 0 { open = j; break; }
            nested = nested - 1;
        }
    }
    if open == mid { return miss(); }
    let mut odd = false;
    let mut k = line;
    while k < open {
        if byte(s, k) == 96 { odd = !odd; }
        k = k + 1;
    }
    if odd { return miss(); }
    let mut start = open;
    if open > line && (byte(s, open - 1) == b'@' || byte(s, open - 1) == b'!') { start = open - 1; }
    return tail_ok(start as i64, (open + 1) as i64, mid as i64, if open + 1 == mid { 1 } else { 0 });
}

pub fn without_open_tail(s: &str) -> String {
    let plan = open_tail(s);
    let mut out = String::new();
    if plan.len() == 1 { return push_range(s, 0, s.len(), out); }
    out = push_range(s, 0, plan[1] as usize, out);
    if plan[4] == 1 { out.push_str("\u{200b}"); }
    else { out = push_range(s, plan[2] as usize, plan[3] as usize, out); }
    return out;
}
