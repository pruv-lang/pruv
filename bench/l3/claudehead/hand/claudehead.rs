// Lair 8bd72631, Claude line decisions. UTF-8 byte walks with JS whitespace.

// Units a byte adds (copied unchanged from bench/l3/chunks `width`): 0 for a continuation byte (128..=191), 2 for a
// 4-byte lead (a surrogate pair), else 1.
fn width(c: u8) -> i64 {
    if c >= 128 && c < 192 {
        return 0;
    }
    if c >= 240 {
        return 2;
    }
    1
}

// JS `\s` at byte `i`: the byte length of the char there if it is one of TAB, LF, VT, FF, CR, SP, U+00A0, U+1680,
// U+2000..=U+200A, U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF, else 0.
fn space_at(s: &[u8], i: usize) -> usize {
    let n = s.len();
    let c = s[i];
    if c < 128 {
        if c == 32 || (c >= 9 && c <= 13) {
            return 1;
        }
        return 0;
    }
    if c == 0xC2 {
        if i + 1 < n && s[i + 1] == 0xA0 {
            return 2;
        }
        return 0;
    }
    if i + 2 >= n {
        return 0;
    }
    let d = s[i + 1];
    let e = s[i + 2];
    if c == 0xE2 {
        if d == 0x80 && ((e >= 0x80 && e <= 0x8A) || e == 0xA8 || e == 0xA9 || e == 0xAF) {
            return 3;
        }
        if d == 0x81 && e == 0x9F {
            return 3;
        }
        return 0;
    }
    if (c == 0xE1 && d == 0x9A && e == 0x80) || (c == 0xE3 && d == 0x80 && e == 0x80) || (c == 0xEF && d == 0xBB && e == 0xBF) {
        return 3;
    }
    0
}

// oneLine(text, max): `text.replace(/\s+/g, ' ').trim().slice(0, max)` in one pass. A non-space run is pushed as one
// borrowed copy, a gap between runs as one ' ' (only once a later run starts: so no leading or trailing space), and
// the pass stops at the first char that would pass `max` UTF-16 units (a 4-byte char that would split stops before
// it: KD-1).
pub fn one_line(text: &str, max: i64) -> String {
    let b = text.as_bytes();
    let n = b.len();
    let mut out = String::new();
    let mut units: i64 = 0;
    let mut gap = false;
    let mut run = false;
    let mut end: usize = n;
    let mut a: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c = b[i];
        if c >= 128 && c < 192 {
            i += 1;
        } else {
            let w = space_at(b, i);
            if w > 0 {
                if run {
                    out.push_str(&text[a..i]);
                    run = false;
                    gap = true;
                }
                i += w;
            } else if gap && units >= max {
                end = i;
                i = n;
            } else {
                if gap {
                    out.push(' ');
                    units += 1;
                    gap = false;
                }
                let u = width(c);
                if units + u > max {
                    end = i;
                    i = n;
                } else {
                    if !run {
                        a = i;
                        run = true;
                    }
                    units += u;
                    i += 1;
                }
            }
        }
    }
    if run {
        out.push_str(&text[a..end]);
    }
    out
}

fn trim_start(s: &[u8]) -> usize {
    skip_ws(s, 0)
}

fn space_before(s: &[u8], end: usize) -> usize {
    let mut w = 1;
    while w <= 3 && w <= end {
        if space_at(s, end - w) == w {
            return w;
        }
        w += 1;
    }
    0
}

fn trim_end(s: &[u8], from: usize) -> usize {
    let mut end = s.len();
    while end > from {
        let w = space_before(s, end);
        if w == 0 || w > end - from {
            break;
        }
        end -= w;
    }
    end
}

fn lit_at(t: &[u8], i: usize, lit: &[u8]) -> bool {
    if lit.len() > t.len() - i {
        return false;
    }
    let mut k = 0;
    while k < lit.len() {
        if t[i + k] != lit[k] {
            return false;
        }
        k += 1;
    }
    true
}

fn skip_ws(t: &[u8], mut i: usize) -> usize {
    while i < t.len() {
        let w = space_at(t, i);
        if w == 0 {
            return i;
        }
        i += w;
    }
    i
}

fn pair_at(t: &[u8], i: usize, key: &[u8], value: &[u8]) -> bool {
    if !lit_at(t, i, key) {
        return false;
    }
    let colon = skip_ws(t, i + key.len());
    colon < t.len() && t[colon] == b':' && lit_at(t, skip_ws(t, colon + 1), value)
}

fn find_pair(t: &[u8], key: &[u8], value: &[u8]) -> bool {
    let mut i = 0;
    while i < t.len() {
        if t[i] == b'"' && pair_at(t, i, key, value) {
            return true;
        }
        i += 1;
    }
    false
}

fn tool_result_head(t: &[u8]) -> bool {
    let mut i = 0;
    while i < t.len() {
        if t[i] == b'"' && lit_at(t, i, b"\"content\"") {
            let colon = skip_ws(t, i + 9);
            if colon < t.len() && t[colon] == b':' {
                let array = skip_ws(t, colon + 1);
                if array < t.len() && t[array] == b'[' {
                    let block = skip_ws(t, array + 1);
                    if block < t.len() && t[block] == b'{' {
                        let mut k = block + 1;
                        while k < t.len() && t[k] != b'{' && t[k] != b'}' {
                            if pair_at(t, k, b"\"type\"", b"\"tool_result\"") {
                                return true;
                            }
                            k += 1;
                        }
                    }
                }
            }
        }
        i += 1;
    }
    false
}

pub fn dropped_user(head: &str) -> bool {
    let t = head.as_bytes();
    find_pair(t, b"\"type\"", b"\"user\"")
        && !tool_result_head(t)
        && !find_pair(t, b"\"isMeta\"", b"true")
        && !find_pair(t, b"\"isSidechain\"", b"true")
}

pub fn project_name(folder: &str, fixed: &str) -> String {
    let from = trim_start(fixed.as_bytes());
    if from < fixed.len() {
        let end = trim_end(fixed.as_bytes(), from);
        return fixed[from..end].to_owned();
    }
    let b = folder.as_bytes();
    let mut out = String::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if (c >= b'0' && c <= b'9') || (c >= b'A' && c <= b'Z') || (c >= b'a' && c <= b'z') {
            out.push(char::from(c));
        } else if c < 128 || c >= 192 {
            out.push('-');
            if c >= 240 {
                out.push('-');
            }
        }
        i += 1;
    }
    out
}

pub fn plain_name(name: &str) -> bool {
    let b = name.as_bytes();
    let n = b.len();
    if n == 0 || (n == 1 && b[0] == b'.') || (n == 2 && b[0] == b'.' && b[1] == b'.') {
        return false;
    }
    let mut i = 0;
    while i < n {
        if b[i] == 0 || b[i] == b'/' || b[i] == b'\\' {
            return false;
        }
        i += 1;
    }
    true
}

pub fn engine_line(origin_is_task: bool, text: &str) -> bool {
    let b = text.as_bytes();
    let a = trim_start(b);
    let end = trim_end(b, a);
    let n = end - a;
    (n == 29 && lit_at(b, a, b"[Request interrupted by user]"))
        || (n == 42 && lit_at(b, a, b"[Request interrupted by user for tool use]"))
        || (origin_is_task && n >= 39 && lit_at(b, a, b"<task-notification>")
            && lit_at(b, end - 20, b"</task-notification>"))
}

pub fn human_string(is_user: bool, is_meta: bool, is_side: bool, origin_is_task: bool, content: &str) -> bool {
    is_user && !is_meta && !is_side && trim_start(content.as_bytes()) < content.len()
        && !engine_line(origin_is_task, content)
}

pub struct Human {
    pub found: bool,
    pub text: String,
}

pub fn human_blocks(is_user: bool, is_meta: bool, is_side: bool, origin_is_task: bool, kinds: &[i64], texts: &[String]) -> Human {
    if !is_user || is_meta || is_side {
        return Human { found: false, text: String::new() };
    }
    let mut out = String::new();
    let mut first = true;
    let mut i = 0;
    while i < kinds.len() {
        if kinds[i] == 2 {
            return Human { found: false, text: String::new() };
        }
        if kinds[i] == 1 {
            let item = &texts[i];
            let sep: usize = if first { 0 } else { 2 };
            if out.len() + item.len() + sep > 1099511627776 {
                return Human { found: false, text: String::new() };
            }
            if !first {
                out.push_str("\n\n");
            }
            out.push_str(item);
            first = false;
        }
        i += 1;
    }
    if trim_start(out.as_bytes()) == out.len() || engine_line(origin_is_task, &out) {
        return Human { found: false, text: String::new() };
    }
    Human { found: true, text: out }
}

pub fn head_step(have_title: bool, have_cwd: bool, have_entry: bool, line_has_cwd: bool, line_has_entry: bool, line_human: bool) -> i64 {
    let mut bits = 0;
    if !have_title && line_human { bits += 1; }
    if !have_cwd && line_has_cwd { bits += 2; }
    if !have_entry && line_has_entry { bits += 4; }
    if (have_title || line_human) && (have_cwd || line_has_cwd) && (have_entry || line_has_entry) {
        bits += 8;
    }
    bits
}

pub struct TitlePick {
    pub rank: i64,
    pub field: i64,
}

pub fn title_pick(kind: i64, first: &str, second: &str) -> TitlePick {
    if kind < 1 || kind > 3 {
        return TitlePick { rank: 0, field: 0 };
    }
    if trim_start(first.as_bytes()) < first.len() {
        return TitlePick { rank: 4 - kind, field: 1 };
    }
    if trim_start(second.as_bytes()) < second.len() {
        return TitlePick { rank: 4 - kind, field: 2 };
    }
    TitlePick { rank: 0, field: 0 }
}

pub fn title_take(rank: i64, current: i64) -> bool {
    rank > 0 && rank >= current
}

pub fn tail_pick(ranks: &[i64]) -> i64 {
    let mut best: i64 = 0;
    let mut pick: i64 = -1;
    let mut i = 0;
    while i < ranks.len() {
        if title_take(ranks[i], best) {
            best = ranks[i];
            pick = i as i64;
        }
        i += 1;
    }
    pick
}

pub fn assistant_step(is_assistant: bool, is_side: bool, model: &str, api_error: bool) -> i64 {
    if !is_assistant || is_side {
        return 0;
    }
    if model.len() == 11 && lit_at(model.as_bytes(), 0, b"<synthetic>") {
        if !api_error { return 0; }
        return 1;
    }
    if model.is_empty() {
        return 1;
    }
    2
}
