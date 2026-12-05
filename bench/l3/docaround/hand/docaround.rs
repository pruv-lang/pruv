pub struct Range {
    pub target: i64, pub from: i64, pub to: i64, pub max_bytes: i64,
}

pub struct Scan {
    pub from: i64, pub target: i64, pub to: i64,
    pub newlines: i64, pub start_offset: i64, pub end_offset: i64,
    pub target_start: i64, pub target_end: i64, pub last_start: i64,
    pub prev_start: i64, pub offset: i64, pub last: u8,
}

pub struct Totals {
    pub ok: bool, pub total_lines: i64, pub shown: i64,
    pub start_offset: i64, pub target_start: i64, pub target_end: i64, pub end: i64,
}

pub struct Budget {
    pub before_len: i64, pub target_len: i64, pub after_len: i64,
    pub target_cut: bool, pub before_cut: bool, pub after_cut: bool,
}

pub struct Lines { pub from: i64, pub to: i64 }

pub fn read_block() -> usize { return 1048576; }
pub fn default_before() -> i64 { return 200; }
pub fn default_after() -> i64 { return 200; }
pub fn default_max_bytes() -> i64 { return 262144; }

pub fn min(a: i64, b: i64) -> i64 {
    if a <= b { return a; }
    return b;
}

pub fn max(a: i64, b: i64) -> i64 {
    if a >= b { return a; }
    return b;
}

pub fn around_range(line: i64, has_before: bool, before: i64, has_after: bool, after: i64, has_max: bool, max_bytes: i64) -> Range {
    assert!(-1099511627776 <= line && line <= 1099511627776);
    assert!(-1099511627776 <= before && before <= 1099511627776);
    assert!(-1099511627776 <= after && after <= 1099511627776);
    assert!(0 <= max_bytes && max_bytes <= 1099511627776);
    let mut back: i64 = default_before();
    let mut ahead: i64 = default_after();
    let mut budget: i64 = default_max_bytes();
    if has_before { back = max(0, before); }
    if has_after { ahead = max(0, after); }
    if has_max { budget = max_bytes; }
    let target: i64 = max(1, line);
    return Range { target: target, from: max(1, target - back), to: target + ahead, max_bytes: budget };
}

pub fn new_scan(from: i64, target: i64, to: i64) -> Scan {
    assert!(1 <= from && from <= target && target <= to && to <= 2199023255552);
    let mut start_offset: i64 = -1;
    let mut target_start: i64 = -1;
    if from == 1 { start_offset = 0; }
    if target == 1 { target_start = 0; }
    return Scan { from: from, target: target, to: to, newlines: 0,
        start_offset: start_offset, end_offset: -1, target_start: target_start,
        target_end: -1, last_start: 0, prev_start: 0, offset: 0, last: 0 };
}

pub fn scan_block(state: &mut Scan, block: &[u8]) {
    assert!(block.len() > 0 && block.len() <= read_block());
    assert!(1 <= state.from && state.from <= state.target && state.target <= state.to && state.to <= 2199023255552);
    assert!(0 <= state.offset && state.offset <= 1099511627776);
    assert!(state.offset + block.len() as i64 <= 1099511627776);
    assert!(0 <= state.newlines && state.newlines <= state.last_start);
    assert!(0 <= state.prev_start && state.prev_start <= state.last_start && state.last_start <= state.offset);
    assert!(-1 <= state.start_offset && state.start_offset <= state.last_start);
    assert!(-1 <= state.target_start && state.target_start <= state.last_start);
    assert!(-1 <= state.target_end && state.target_end <= state.last_start);
    assert!(-1 <= state.end_offset && state.end_offset <= state.last_start);
    assert!((state.start_offset >= 0) == (state.newlines + 1 >= state.from));
    assert!((state.target_start >= 0) == (state.newlines + 1 >= state.target));
    assert!((state.target_end >= 0) == (state.newlines >= state.target));
    assert!((state.end_offset >= 0) == (state.newlines >= state.to));
    assert!(!(state.target_start >= 0) || (state.start_offset <= state.target_start));
    assert!(!(state.target_end >= 0) || (state.target_start <= state.target_end));
    assert!(!(state.end_offset >= 0) || (state.target_end <= state.end_offset));
    assert!(!(state.newlines + 1 > state.from) || (state.start_offset <= state.prev_start));
    assert!(!(state.last == 10) || (state.last_start == state.offset && state.newlines > 0));
    let n: usize = block.len();
    let mut i: usize = 0;
    while i < n {
        let b: u8 = block[i];
        i = i + 1;
        if b == 10 {
            state.newlines = state.newlines + 1;
            state.prev_start = state.last_start;
            state.last_start = state.offset + i as i64;
            if state.newlines + 1 == state.from { state.start_offset = state.last_start; }
            if state.newlines + 1 == state.target { state.target_start = state.last_start; }
            if state.newlines == state.target { state.target_end = state.last_start; }
            if state.newlines == state.to { state.end_offset = state.last_start; }
        }
    }
    state.last = block[n - 1];
    state.offset = state.offset + n as i64;
}

pub fn around_totals(state: Scan, size: i64) -> Totals {
    assert!(1 <= state.from && state.from <= state.target && state.target <= state.to && state.to <= 2199023255552);
    assert!(0 <= state.offset && state.offset <= 1099511627776);
    assert!(0 <= state.newlines && state.newlines <= state.last_start);
    assert!(0 <= state.prev_start && state.prev_start <= state.last_start && state.last_start <= state.offset);
    assert!(-1 <= state.start_offset && state.start_offset <= state.last_start);
    assert!(-1 <= state.target_start && state.target_start <= state.last_start);
    assert!(-1 <= state.target_end && state.target_end <= state.last_start);
    assert!(-1 <= state.end_offset && state.end_offset <= state.last_start);
    assert!((state.start_offset >= 0) == (state.newlines + 1 >= state.from));
    assert!((state.target_start >= 0) == (state.newlines + 1 >= state.target));
    assert!((state.target_end >= 0) == (state.newlines >= state.target));
    assert!((state.end_offset >= 0) == (state.newlines >= state.to));
    assert!(!(state.target_start >= 0) || (state.start_offset <= state.target_start));
    assert!(!(state.target_end >= 0) || (state.target_start <= state.target_end));
    assert!(!(state.end_offset >= 0) || (state.target_end <= state.end_offset));
    assert!(!(state.newlines + 1 > state.from) || (state.start_offset <= state.prev_start));
    assert!(!(state.last == 10) || (state.last_start == state.offset && state.newlines > 0));
    assert!(size == state.offset);
    let mut total_lines: i64 = state.newlines;
    if state.last != 10 { total_lines = total_lines + 1; }
    if size == 0 { total_lines = 0; }
    if total_lines == 0 || state.from > total_lines || state.start_offset < 0 {
        return Totals { ok: false, total_lines: total_lines, shown: 0,
            start_offset: 0, target_start: 0, target_end: 0, end: 0 };
    }
    let shown: i64 = min(state.target, total_lines);
    let mut target_start: i64 = state.target_start;
    let mut target_end: i64 = state.target_end;
    let mut end: i64 = size;
    if target_start < 0 || state.target > total_lines {
        target_start = state.last_start;
        if state.last == 10 { target_start = state.prev_start; }
    }
    if target_end < 0 || state.target > total_lines { target_end = size; }
    if state.end_offset >= 0 { end = state.end_offset; }
    return Totals { ok: true, total_lines: total_lines, shown: shown,
        start_offset: state.start_offset, target_start: target_start, target_end: target_end, end: end };
}

pub fn split_budget(start_offset: i64, target_start: i64, target_end: i64, end: i64, max_bytes: i64) -> Budget {
    assert!(0 <= start_offset && start_offset <= target_start && target_start <= target_end && target_end <= end && end <= 1099511627776);
    assert!(0 <= max_bytes && max_bytes <= 1099511627776);
    let target_bytes: i64 = target_end - target_start;
    let target_cut: bool = target_bytes > max_bytes;
    let target_len: i64 = min(target_bytes, max_bytes);
    let before_need: i64 = target_start - start_offset;
    let after_need: i64 = end - target_end;
    let mut before_budget: i64 = (max_bytes - target_len) / 2;
    let mut after_budget: i64 = max_bytes - target_len - before_budget;
    if before_need < before_budget {
        after_budget = after_budget + (before_budget - before_need);
    } else if after_need < after_budget {
        before_budget = before_budget + (after_budget - after_need);
    }
    let before_len: i64 = min(before_need, before_budget);
    let after_len: i64 = min(after_need, after_budget);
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

pub fn count_lf(buf: &[u8]) -> i64 {
    let n: usize = buf.len();
    let mut i: usize = 0;
    let mut count: i64 = 0;
    while i < n {
        if buf[i] == 10 { count = count + 1; }
        i = i + 1;
    }
    return count;
}

pub fn window_lines(text: &str, used_len: i64, shown: i64, before_lines: i64, total_lines: i64) -> Lines {
    assert!(0 <= used_len && used_len <= 1099511627776 && text.len() <= 3298534883328);
    assert!(1 <= shown && shown <= total_lines && total_lines <= 1099511627777);
    assert!(0 <= before_lines && before_lines < shown);
    let bytes: &[u8] = text.as_bytes();
    let n: usize = bytes.len();
    let mut lines: i64 = count_lf(bytes) + 1;
    if n > 0 && bytes[n - 1] == 10 { lines = lines - 1; }
    if n == 0 && used_len == 0 { lines = 0; }
    let from: i64 = shown - before_lines;
    return Lines { from: from, to: min(from + lines - 1, total_lines) };
}
