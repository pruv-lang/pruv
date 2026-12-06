// Lair 417befa1, src/remote/share-route.ts:49–79, 99–115.
#[derive(Clone, Copy)]
struct Decimal {
    whole: usize,
    dot: usize,
    frac: usize,
    end: usize,
    default_one: bool,
}

fn header_end(bytes: &[u8]) -> usize {
    let mut units = 0usize;
    let mut i = 0usize;
    while i < bytes.len() && i < 2000 {
        let byte = bytes[i];
        if byte < 128 || byte >= 192 {
            units += 1;
            if byte >= 240 { units += 1; }
            if units > 500 { return i; }
        }
        i += 1;
    }
    i
}

fn ascii_space(byte: u8) -> bool {
    byte == 32 || (9 <= byte && byte <= 13)
}

fn scan_to(bytes: &[u8], start: usize, end: usize, delimiter: u8) -> usize {
    let mut i = start;
    while i < end && bytes[i] != delimiter { i += 1; }
    i
}

fn trim_left(bytes: &[u8], start: usize, end: usize) -> usize {
    let mut i = start;
    while i < end && ascii_space(bytes[i]) { i += 1; }
    i
}

fn trim_right(bytes: &[u8], start: usize, end: usize) -> usize {
    let mut i = end;
    while start < i && ascii_space(bytes[i - 1]) { i -= 1; }
    i
}

fn constant_q(one: bool) -> Decimal {
    Decimal { whole: 0, dot: 0, frac: 0, end: 0, default_one: one }
}

fn parse_q(bytes: &[u8], start: usize, end: usize) -> Decimal {
    if start == end { return constant_q(true); }
    let mut dot = end;
    let mut repeated_dot = false;
    let mut i = start;
    while i < end {
        let byte = bytes[i];
        if byte == 46 {
            if dot == end { dot = i; } else { repeated_dot = true; }
        } else if byte < 48 || byte > 57 {
            return constant_q(true);
        }
        i += 1;
    }
    if repeated_dot || (dot == start && end - start == 1) { return constant_q(false); }

    let mut whole = start;
    while whole < dot && bytes[whole] == 48 { whole += 1; }
    let mut frac = dot;
    if dot < end { frac += 1; }
    let mut last = end;
    while frac < last && bytes[last - 1] == 48 { last -= 1; }
    Decimal { whole, dot, frac, end: last, default_one: false }
}

fn part_q(bytes: &[u8], semicolon: usize, end: usize) -> Decimal {
    let mut sep = semicolon;
    while sep < end {
        let item = sep + 1;
        let next = scan_to(bytes, item, end, 59);
        let lo = trim_left(bytes, item, next);
        if next - lo >= 2 && (bytes[lo] == 113 || bytes[lo] == 81) && bytes[lo + 1] == 61 {
            let start = lo + 2;
            return parse_q(bytes, start, trim_right(bytes, start, next));
        }
        sep = next;
    }
    constant_q(true)
}

fn q_greater(bytes: &[u8], a: Decimal, b: Decimal) -> bool {
    let mut a_len = a.dot - a.whole;
    let mut b_len = b.dot - b.whole;
    if a.default_one { a_len = 1; }
    if b.default_one { b_len = 1; }
    if a_len != b_len { return a_len > b_len; }

    let mut i = 0usize;
    while i < a_len {
        let x = if a.default_one { 49 } else { bytes[a.whole + i] };
        let y = if b.default_one { 49 } else { bytes[b.whole + i] };
        if x != y { return x > y; }
        i += 1;
    }
    let a_frac = a.end - a.frac;
    let b_frac = b.end - b.frac;
    i = 0;
    while i < a_frac && i < b_frac {
        let x = bytes[a.frac + i];
        let y = bytes[b.frac + i];
        if x != y { return x > y; }
        i += 1;
    }
    // A longer normalized fraction has a nonzero digit after the common prefix.
    a_frac > b_frac
}

pub fn rank_tags(header: &str) -> Vec<i64> {
    let bytes = header.as_bytes();
    let end = header_end(bytes);
    let mut order: Vec<i64> = Vec::new();
    let mut start = 0usize;
    while start < end {
        let stop = scan_to(bytes, start, end, 44);
        let semicolon = scan_to(bytes, start, stop, 59);
        let lo = trim_left(bytes, start, semicolon);
        let hi = trim_right(bytes, lo, semicolon);
        if lo < hi {
            let q = part_q(bytes, semicolon, stop);
            if q.default_one || q.whole < q.dot || q.frac < q.end {
                let mut at = order.len();
                order.push(start as i64);
                while at > 0 {
                    let previous = order[at - 1] as usize;
                    let prior_stop = scan_to(bytes, previous, end, 44);
                    let prior_sep = scan_to(bytes, previous, prior_stop, 59);
                    if !q_greater(bytes, q, part_q(bytes, prior_sep, prior_stop)) { break; }
                    order[at] = previous as i64;
                    order[at - 1] = start as i64;
                    at -= 1;
                }
            }
        }
        if stop == end { break; }
        start = stop + 1;
    }
    let mut out = Vec::new();
    for entry in order {
        let start = entry as usize;
        let stop = scan_to(bytes, start, end, 44);
        let semicolon = scan_to(bytes, start, stop, 59);
        let lo = trim_left(bytes, start, semicolon);
        let hi = trim_right(bytes, lo, semicolon);
        if lo < hi {
            out.push(lo as i64);
            out.push((hi - lo) as i64);
        }
    }
    out
}

pub fn window_prune(stamps: &[i64], head: usize, now: i64, window_ms: i64) -> usize {
    let cutoff = now - window_ms;
    let mut at = head;
    while at < stamps.len() && stamps[at] <= cutoff { at += 1; }
    at
}

pub fn window_retry(stamps: &[i64], head: usize, now: i64, count: usize, window_ms: i64) -> i64 {
    let at = window_prune(stamps, head, now, window_ms);
    if stamps.len() - at < count { return 0; }
    let stamp = stamps[at];
    if stamp > 9007199254740992 { return 1; }
    let delay = stamp + window_ms - now;
    (delay + 999) / 1000
}

pub fn window_idle(stamps: &[i64], head: usize) -> bool {
    head >= stamps.len()
}

pub fn map_max() -> i64 {
    2048
}

pub fn evict_plan(idle: &[i64], max: i64) -> i64 {
    let max = usize::try_from(max).expect("positive capacity");
    if idle.len() < max { return -1; }
    let mut remaining = 0;
    for &flag in idle {
        if flag == 0 { remaining += 1; }
    }
    if remaining < max { return 0; }
    (remaining - max + 1) as i64
}
