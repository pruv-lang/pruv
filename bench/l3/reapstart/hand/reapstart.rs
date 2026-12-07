#[derive(Debug, PartialEq)]
pub enum Reap { Unconfirmed, Indeterminate }

#[derive(Debug)]
pub struct Span { pub found: bool, pub start: usize, pub end: usize }

fn missing() -> Span { Span { found: false, start: 0, end: 0 } }

fn space_at(b: &[u8], i: usize) -> usize {
    let c = b[i];
    if c < 128 {
        return if c == 32 || (9..=13).contains(&c) { 1 } else { 0 };
    }
    if c == 194 {
        return if i + 1 < b.len() && b[i + 1] == 160 { 2 } else { 0 };
    }
    if i + 2 >= b.len() { return 0; }
    let d = b[i + 1];
    let e = b[i + 2];
    if (c == 226 && d == 128 && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
        || (c == 226 && d == 129 && e == 159)
        || (c == 225 && d == 154 && e == 128)
        || (c == 227 && d == 128 && e == 128)
        || (c == 239 && d == 187 && e == 191) { return 3; }
    0
}

fn trim_start(b: &[u8]) -> usize {
    let mut i = 0;
    while i < b.len() {
        let width = space_at(b, i);
        if width == 0 { break; }
        i += width;
    }
    i
}

fn trim_end(b: &[u8], start: usize) -> usize {
    let mut end = b.len();
    while end > start {
        let mut width = 1;
        while width <= 3 && width <= end - start && space_at(b, end - width) != width {
            width += 1;
        }
        if width > 3 || width > end - start { break; }
        end -= width;
    }
    end
}

fn digits(b: &[u8], mut i: usize, end: usize) -> bool {
    if i == end { return false; }
    while i < end {
        if b[i] < 48 || b[i] > 57 { return false; }
        i += 1;
    }
    true
}

fn literal(b: &[u8], i: usize, lit: &[u8]) -> bool {
    if lit.len() > b.len() - i { return false; }
    let mut k = 0;
    while k < lit.len() {
        if b[i + k] != lit[k] { return false; }
        k += 1;
    }
    true
}

pub fn judge_reap(line: &str) -> Reap {
    let b = line.as_bytes();
    let start = trim_start(b);
    let end = trim_end(b, start);
    let mut i;
    if literal(b, start, b"reaped true tree=clean unbound=") {
        i = start + 31;
    } else if literal(b, start, b"reaped true tree=unknown unbound=") {
        i = start + 33;
    } else {
        return Reap::Unconfirmed;
    }
    if i < end && b[i] == 45 { i += 1; }
    if i < end && digits(b, i, end) { return Reap::Indeterminate; }
    Reap::Unconfirmed
}

pub fn stat_start_tick(stat: &str) -> Span {
    let b = stat.as_bytes();
    let mut i = b.len();
    while i > 0 && b[i - 1] != 41 { i -= 1; }
    if i == 0 || i == b.len() { return missing(); }
    i += 1;
    while i < b.len() && b[i] >= 128 && b[i] <= 191 { i += 1; }
    let mut field = 0;
    while i < b.len() && field < 19 {
        if b[i] == 32 { field += 1; }
        i += 1;
    }
    if field != 19 { return missing(); }
    let start = i;
    while i < b.len() && b[i] != 32 { i += 1; }
    Span { found: true, start, end: i }
}

pub fn start_id(text: &str, windows: bool, failed: bool) -> Span {
    if failed { return missing(); }
    let b = text.as_bytes();
    let start = trim_start(b);
    let end = trim_end(b, start);
    if start == end || (windows && !digits(b, start, end)) { return missing(); }
    Span { found: true, start, end }
}

#[derive(Debug)]
pub struct Hold { pub clean: bool, pub numeric_code: bool, pub helper_error: bool }

pub fn hold_fields(clean_true: bool, code_number: bool, error_present: bool) -> Hold {
    Hold { clean: clean_true, numeric_code: code_number, helper_error: error_present }
}

#[derive(Debug)]
pub struct Body { pub write: bool, pub include_i18n: bool, pub clean: bool }

pub fn result_body(has_id: bool, has_error: bool, truthy_i18n: bool, reaped: bool) -> Body {
    Body { write: has_id, include_i18n: has_id && has_error && truthy_i18n, clean: has_id && reaped }
}

#[derive(Debug)]
pub struct Ladder {
    pub close_stdin: bool,
    pub taskkill: bool,
    pub term: bool,
    pub kill: bool,
    pub first_wait: i64,
    pub first_poll: i64,
    pub reap_wait: i64,
    pub reap_poll: i64,
    pub clean: bool,
}

pub fn ladder_plan(windows: bool, initially_alive: bool, after_first: bool, after_reap: bool, hold_clean: bool) -> Ladder {
    if windows {
        return Ladder {
            close_stdin: true, taskkill: after_first, term: false, kill: false,
            first_wait: if initially_alive { 12000 } else { 0 }, first_poll: if initially_alive { 100 } else { 0 }, reap_wait: 0, reap_poll: 0,
            clean: !after_first && hold_clean,
        };
    }
    let kill = initially_alive && after_first;
    Ladder {
        close_stdin: false, taskkill: false, term: initially_alive, kill,
        first_wait: if initially_alive { 5000 } else { 0 },
        first_poll: if initially_alive { 100 } else { 0 },
        reap_wait: if kill { 3000 } else { 0 },
        reap_poll: if kill { 50 } else { 0 },
        clean: !initially_alive || !after_reap,
    }
}
