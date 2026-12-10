// Hand Rust for the docaround port: Lair src/documents/preview.ts at dc75b4738, lines 101-220 (byte and line arithmetic).
// `scan_block` takes `Scan` by value like the Pruv side (LMAPPLAN196-G1) instead of the idiomatic `&mut Scan`.

#[derive(Clone, Copy)]
pub struct Range {
    pub target: usize, pub from: usize, pub to: usize, pub max_bytes: usize,
}

#[derive(Clone, Copy)]
pub struct Scan {
    pub from: usize, pub target: usize, pub to: usize,
    pub newlines: usize, pub start_offset: Option<usize>, pub end_offset: Option<usize>,
    pub target_start: Option<usize>, pub target_end: Option<usize>, pub last_start: usize,
    pub prev_start: usize, pub offset: usize, pub last: u8,
}

#[derive(Clone, Copy)]
pub struct Window {
    pub shown: usize, pub start_offset: usize, pub target_start: usize, pub target_end: usize, pub end: usize,
}

#[derive(Clone, Copy)]
pub struct Totals {
    pub total_lines: usize, pub window: Option<Window>,
}

#[derive(Clone, Copy)]
pub struct Budget {
    pub before_len: usize, pub target_len: usize, pub after_len: usize,
    pub target_cut: bool, pub before_cut: bool, pub after_cut: bool,
}

#[derive(Clone, Copy)]
pub struct Lines { pub from: usize, pub to: usize }

pub fn read_block() -> usize { return 1048576; }
pub fn default_before() -> i64 { return 200; }
pub fn default_after() -> i64 { return 200; }
pub fn default_max_bytes() -> usize { return 262144; }

pub fn min(a: usize, b: usize) -> usize {
    if a <= b { return a; }
    return b;
}

pub fn max(a: i64, b: i64) -> i64 {
    if a >= b { return a; }
    return b;
}

pub fn around_range(line: i64, before: Option<i64>, after: Option<i64>, max_bytes: Option<usize>) -> Range {
    assert!(-1099511627776 <= line && line <= 1099511627776);
    assert!(before.map_or(true, |x| -1099511627776 <= x && x <= 1099511627776));
    assert!(after.map_or(true, |x| -1099511627776 <= x && x <= 1099511627776));
    assert!(max_bytes.map_or(true, |x| x <= 1099511627776));
    let mut back: i64 = default_before();
    let mut ahead: i64 = default_after();
    let mut budget: usize = default_max_bytes();
    match before { Some(b) => { back = max(0, b); } None => {} }
    match after { Some(a) => { ahead = max(0, a); } None => {} }
    match max_bytes { Some(m) => { budget = m; } None => {} }
    let target: usize = max(1, line) as usize;
    let behind: usize = back as usize;
    let mut from: usize = 1;
    if target > behind { from = target - behind; }
    return Range { target: target, from: from, to: target + ahead as usize, max_bytes: budget };
}

pub fn new_scan(from: usize, target: usize, to: usize) -> Scan {
    assert!(1 <= from && from <= target && target <= to && to <= 2199023255552);
    let mut start_offset: Option<usize> = None;
    let mut target_start: Option<usize> = None;
    if from == 1 { start_offset = Some(0); }
    if target == 1 { target_start = Some(0); }
    return Scan { from: from, target: target, to: to, newlines: 0,
        start_offset: start_offset, end_offset: None, target_start: target_start,
        target_end: None, last_start: 0, prev_start: 0, offset: 0, last: 0 };
}

pub fn scan_block(state: Scan, block: &[u8]) -> Scan {
    assert!(block.len() > 0 && block.len() <= read_block());
    assert!(1 <= state.from && state.from <= state.target && state.target <= state.to && state.to <= 2199023255552);
    assert!(state.offset <= 1099511627776);
    assert!(state.offset + block.len() <= 1099511627776);
    assert!(state.newlines <= state.last_start);
    assert!(state.prev_start <= state.last_start && state.last_start <= state.offset);
    assert!(state.start_offset.map_or(true, |x| x <= state.last_start));
    assert!(state.target_start.map_or(true, |x| x <= state.last_start));
    assert!(state.target_end.map_or(true, |x| x <= state.last_start));
    assert!(state.end_offset.map_or(true, |x| x <= state.last_start));
    assert!(state.start_offset.is_some() == (state.newlines + 1 >= state.from));
    assert!(state.target_start.is_some() == (state.newlines + 1 >= state.target));
    assert!(state.target_end.is_some() == (state.newlines >= state.target));
    assert!(state.end_offset.is_some() == (state.newlines >= state.to));
    assert!(state.target_start.map_or(true, |x| state.start_offset.map_or(false, |s| s <= x)));
    assert!(state.target_end.map_or(true, |x| state.target_start.map_or(false, |s| s <= x)));
    assert!(state.end_offset.map_or(true, |x| state.target_end.map_or(false, |s| s <= x)));
    assert!(!(state.newlines + 1 > state.from) || state.start_offset.map_or(false, |s| s <= state.prev_start));
    assert!(!(state.last == 10) || (state.last_start == state.offset && state.newlines > 0));
    let mut s: Scan = state;
    let n: usize = block.len();
    let mut i: usize = 0;
    while i < n {
        let b: u8 = block[i];
        i = i + 1;
        if b == 10 {
            s.newlines = s.newlines + 1;
            s.prev_start = s.last_start;
            let at: usize = s.offset + i;
            s.last_start = at;
            if s.newlines + 1 == s.from { s.start_offset = Some(at); }
            if s.newlines + 1 == s.target { s.target_start = Some(at); }
            if s.newlines == s.target { s.target_end = Some(at); }
            if s.newlines == s.to { s.end_offset = Some(at); }
        }
    }
    s.last = block[n - 1];
    s.offset = s.offset + n;
    return s;
}

pub fn around_totals(state: Scan, size: usize) -> Totals {
    assert!(1 <= state.from && state.from <= state.target && state.target <= state.to && state.to <= 2199023255552);
    assert!(state.offset <= 1099511627776);
    assert!(state.newlines <= state.last_start);
    assert!(state.prev_start <= state.last_start && state.last_start <= state.offset);
    assert!(state.start_offset.map_or(true, |x| x <= state.last_start));
    assert!(state.target_start.map_or(true, |x| x <= state.last_start));
    assert!(state.target_end.map_or(true, |x| x <= state.last_start));
    assert!(state.end_offset.map_or(true, |x| x <= state.last_start));
    assert!(state.start_offset.is_some() == (state.newlines + 1 >= state.from));
    assert!(state.target_start.is_some() == (state.newlines + 1 >= state.target));
    assert!(state.target_end.is_some() == (state.newlines >= state.target));
    assert!(state.end_offset.is_some() == (state.newlines >= state.to));
    assert!(state.target_start.map_or(true, |x| state.start_offset.map_or(false, |s| s <= x)));
    assert!(state.target_end.map_or(true, |x| state.target_start.map_or(false, |s| s <= x)));
    assert!(state.end_offset.map_or(true, |x| state.target_end.map_or(false, |s| s <= x)));
    assert!(!(state.newlines + 1 > state.from) || state.start_offset.map_or(false, |s| s <= state.prev_start));
    assert!(!(state.last == 10) || (state.last_start == state.offset && state.newlines > 0));
    assert!(size == state.offset);
    let mut total_lines: usize = state.newlines;
    if state.last != 10 { total_lines = total_lines + 1; }
    if size == 0 { total_lines = 0; }
    if total_lines == 0 || state.from > total_lines {
        return Totals { total_lines: total_lines, window: None };
    }
    let mut start: usize = 0;
    match state.start_offset {
        Some(x) => { start = x; }
        None => { return Totals { total_lines: total_lines, window: None }; }
    }
    let shown: usize = min(state.target, total_lines);
    let past: bool = state.target > total_lines;
    let mut target_start: usize = state.last_start;
    if state.last == 10 { target_start = state.prev_start; }
    match state.target_start { Some(t) => { if !past { target_start = t; } } None => {} }
    let mut target_end: usize = size;
    match state.target_end { Some(t) => { if !past { target_end = t; } } None => {} }
    let mut end: usize = size;
    match state.end_offset { Some(e) => { end = e; } None => {} }
    return Totals { total_lines: total_lines,
        window: Some(Window { shown: shown, start_offset: start, target_start: target_start, target_end: target_end, end: end }) };
}

pub fn split_budget(start_offset: usize, target_start: usize, target_end: usize, end: usize, max_bytes: usize) -> Budget {
    assert!(start_offset <= target_start && target_start <= target_end && target_end <= end && end <= 1099511627776);
    assert!(max_bytes <= 1099511627776);
    let target_bytes: usize = target_end - target_start;
    let target_cut: bool = target_bytes > max_bytes;
    let target_len: usize = min(target_bytes, max_bytes);
    let before_need: usize = target_start - start_offset;
    let after_need: usize = end - target_end;
    let mut before_budget: usize = (max_bytes - target_len) / 2;
    let mut after_budget: usize = max_bytes - target_len - before_budget;
    if before_need < before_budget {
        after_budget = after_budget + (before_budget - before_need);
    } else if after_need < after_budget {
        before_budget = before_budget + (after_budget - after_need);
    }
    let before_len: usize = min(before_need, before_budget);
    let after_len: usize = min(after_need, after_budget);
    return Budget { before_len: before_len, target_len: target_len, after_len: after_len,
        target_cut: target_cut, before_cut: before_len < before_need, after_cut: after_len < after_need };
}

pub fn cut_before(buf: &[u8], edge: u8) -> usize {
    if edge == 10 { return 0; }
    let n: usize = buf.len();
    let mut i: usize = 0;
    while i < n {
        if buf[i] == 10 { return i + 1; }
        i = i + 1;
    }
    return n;
}

pub fn cut_after(buf: &[u8]) -> usize {
    let n: usize = buf.len();
    let mut i: usize = n;
    while i > 0 {
        if buf[i - 1] == 10 { return i; }
        i = i - 1;
    }
    return 0;
}

pub fn whole_len(buf: &[u8]) -> usize {
    let n: usize = buf.len();
    let mut at: usize = n;
    let mut back: usize = 0;
    while at > 0 && back < 4 && buf[at - 1] >= 128 && buf[at - 1] < 192 {
        at = at - 1;
        back = back + 1;
    }
    if at > 0 && buf[at - 1] >= 192 {
        let b: u8 = buf[at - 1];
        let mut need: usize = 2;
        if b >= 240 { need = 4; }
        else if b >= 224 { need = 3; }
        if back + 1 < need { return at - 1; }
    }
    return n;
}

pub fn count_lf(buf: &[u8]) -> usize {
    let n: usize = buf.len();
    let mut i: usize = 0;
    let mut count: usize = 0;
    while i < n {
        if buf[i] == 10 { count = count + 1; }
        i = i + 1;
    }
    return count;
}

pub fn window_lines(text: &str, used_len: usize, shown: usize, before_lines: usize, total_lines: usize) -> Lines {
    assert!(used_len <= 1099511627776 && text.len() <= 3298534883328);
    assert!(1 <= shown && shown <= total_lines && total_lines <= 1099511627777);
    assert!(before_lines < shown);
    let bytes: &[u8] = text.as_bytes();
    let n: usize = bytes.len();
    let mut lines: usize = count_lf(bytes) + 1;
    if n > 0 && bytes[n - 1] == 10 { lines = lines - 1; }
    if n == 0 && used_len == 0 { lines = 0; }
    let from: usize = shown - before_lines;
    return Lines { from: from, to: min(from + lines - 1, total_lines) };
}
