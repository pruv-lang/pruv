// LMAP-AA hand Rust: src/logic/narration.ts splitProgress / stripMarkers (with isSeparator, splitInline, scan and the
// consts) at Lair 657ef63e. Text is UTF-8 read as bytes; every cut point is an ASCII byte or the start of a multi-byte
// sequence matched whole ("› " = E2 80 BA 20, "。" = E3 80 82, "…" = E2 80 A6), so every span is a char boundary.
// `trim()` and `\s` are ASCII here (9..13 and 32, KD-1); the TS uses the Unicode white-space set.

// TS Item kinds: body (fenced or not), progress, hidden. `fenced` is folded into the kind.
pub const BODY: i64 = 0;
pub const FENCED: i64 = 1;
pub const PROGRESS: i64 = 2;
pub const HIDDEN: i64 = 3;

// text[start..end]; a hidden item has an empty span.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub kind: i64,
    pub start: usize,
    pub end: usize,
}

// A fence run at the start of a line: `len` 0 is no fence.
#[derive(Clone, Copy, Debug)]
pub struct Fence {
    pub ch: u8,
    pub len: usize,
    pub rest: usize,
}

// `\s` / `trim()` white space, ASCII form (KD-1).
pub fn is_ws(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

// first index in a..b that is not white space
pub fn trim_start(t: &[u8], a: usize, b: usize) -> usize {
    let mut i = a;
    while i < b && is_ws(t[i]) {
        i += 1;
    }
    i
}

// end of a..b without trailing white space (never below a)
pub fn trim_end(t: &[u8], a: usize, b: usize) -> usize {
    let mut i = b;
    while i > a && is_ws(t[i - 1]) {
        i -= 1;
    }
    i
}

// !text.slice(a, b).trim()
pub fn is_blank(t: &[u8], a: usize, b: usize) -> bool {
    trim_start(t, a, b) == b
}

// text.slice(a, b).includes(String.fromCharCode(c))
pub fn has_byte(t: &[u8], a: usize, b: usize, c: u8) -> bool {
    let mut i = a;
    while i < b {
        if t[i] == c {
            return true;
        }
        i += 1;
    }
    false
}

// SEPARATOR_CELL = /^\s*:?-{3,}:?\s*$/
pub fn separator_cell(t: &[u8], a: usize, b: usize) -> bool {
    let mut lo = trim_start(t, a, b);
    let mut hi = trim_end(t, lo, b);
    if lo < hi && t[lo] == b':' {
        lo += 1;
    }
    if lo < hi && t[hi - 1] == b':' {
        hi -= 1;
    }
    if hi - lo < 3 {
        return false;
    }
    let mut i = lo;
    while i < hi {
        if t[i] != b'-' {
            return false;
        }
        i += 1;
    }
    true
}

// isSeparator: every "|" cell of the trimmed line (one outer "|" dropped at each end) is a separator cell.
pub fn is_separator(t: &[u8], a: usize, b: usize) -> bool {
    if !has_byte(t, a, b, b'|') {
        return false;
    }
    let mut lo = trim_start(t, a, b);
    let mut hi = trim_end(t, lo, b);
    if lo < hi && t[lo] == b'|' {
        lo += 1;
    }
    if lo < hi && t[hi - 1] == b'|' {
        hi -= 1;
    }
    let mut c = lo;
    loop {
        let mut e = c;
        while e < hi && t[e] != b'|' {
            e += 1;
        }
        if !separator_cell(t, c, e) {
            return false;
        }
        if e == hi {
            return true;
        }
        c = e + 1;
    }
}

// FENCE = /^ {0,3}(`{3,}|~{3,})(.*)$/ : `.` stops at \r, U+2028, U+2029 (\n never occurs in a line), so a line
// whose rest holds one of them is no fence.
pub fn fence(t: &[u8], a: usize, b: usize) -> Fence {
    let none = Fence { ch: 0, len: 0, rest: b };
    let mut i = a;
    while i < b && i - a < 3 && t[i] == b' ' {
        i += 1;
    }
    if i == b || (t[i] != b'`' && t[i] != b'~') {
        return none;
    }
    let ch = t[i];
    let mut j = i;
    while j < b && t[j] == ch {
        j += 1;
    }
    if j - i < 3 {
        return none;
    }
    let mut k = j;
    while k < b {
        if t[k] == 13 || (t[k] == 0xE2 && k + 2 < b && t[k + 1] == 0x80 && (t[k + 2] == 0xA8 || t[k + 2] == 0xA9)) {
            return none;
        }
        k += 1;
    }
    Fence { ch, len: j - i, rest: j }
}

// LIST = /^(?:[-*+]|\d{1,9}[.)]) /
pub fn is_list(t: &[u8], a: usize, b: usize) -> bool {
    if a + 1 < b && (t[a] == b'-' || t[a] == b'*' || t[a] == b'+') && t[a + 1] == b' ' {
        return true;
    }
    let mut d = a;
    while d < b && t[d] >= b'0' && t[d] <= b'9' {
        d += 1;
    }
    d > a && d - a <= 9 && d + 1 < b && (t[d] == b'.' || t[d] == b')') && t[d + 1] == b' '
}

// MARK = "› " at t[i..b]
pub fn is_mark(t: &[u8], i: usize, b: usize) -> bool {
    i + 4 <= b && t[i] == 0xE2 && t[i + 1] == 0x80 && t[i + 2] == 0xBA && t[i + 3] == b' '
}

// byte length of [.!?。…] at t[i..b], 0 when none
pub fn punct_len(t: &[u8], i: usize, b: usize) -> usize {
    let c = t[i];
    if c == b'.' || c == b'!' || c == b'?' {
        return 1;
    }
    if i + 3 <= b && ((c == 0xE3 && t[i + 1] == 0x80 && t[i + 2] == 0x82) || (c == 0xE2 && t[i + 1] == 0x80 && t[i + 2] == 0xA6)) {
        return 3;
    }
    0
}

// splitInline(text.slice(a, b)) then scan's forEach: INLINE = /[.!?。…] › /g; each piece ends after its mark
// character; the first piece is body unless the line was marked.
pub fn split_inline(mut items: Vec<Item>, t: &[u8], a: usize, b: usize, marked: bool) -> Vec<Item> {
    let mut from = a;
    let mut first = !marked;
    let mut k = a;
    while k < b {
        let p = punct_len(t, k, b);
        if p > 0 && k + p + 1 <= b && t[k + p] == b' ' && is_mark(t, k + p + 1, b) {
            let kind = if first { BODY } else { PROGRESS };
            items.push(Item { kind, start: from, end: k + p });
            first = false;
            from = k + p + 5;
            k = from;
        } else {
            k += 1;
        }
    }
    let kind = if first { BODY } else { PROGRESS };
    items.push(Item { kind, start: from, end: b });
    items
}

// end of the line starting at a ('\n' or the text end)
pub fn line_end(t: &[u8], a: usize) -> usize {
    let mut i = a;
    while i < t.len() && t[i] != b'\n' {
        i += 1;
    }
    i
}

// scan: one pass over text.split('\n').
pub fn scan(text: &str, streaming: bool) -> Vec<Item> {
    let t = text.as_bytes();
    let n = t.len();
    let mut items: Vec<Item> = Vec::new();
    let mut fence_ch: u8 = 0;
    let mut fence_len: usize = 0;
    let mut in_table = false;
    let mut a = 0;
    loop {
        let b = line_end(t, a);
        let last = b == n;
        if fence_len > 0 {
            let close = fence(t, a, b);
            if close.len > 0 && close.ch == fence_ch && close.len >= fence_len && is_blank(t, close.rest, b) {
                fence_len = 0;
            }
            items.push(Item { kind: FENCED, start: a, end: b });
        } else {
            let open = fence(t, a, b);
            if open.len > 0 {
                fence_ch = open.ch;
                fence_len = open.len;
                in_table = false;
                items.push(Item { kind: FENCED, start: a, end: b });
            } else {
                let indented = a < b && (t[a] == b' ' || t[a] == b'\t');
                let mut table = false;
                if !has_byte(t, a, b, b'|') {
                    in_table = false;
                } else if !indented
                    && (is_separator(t, a, b) || (!last && is_separator(t, b + 1, line_end(t, b + 1))) || in_table)
                {
                    in_table = true;
                    table = true;
                }
                if table || indented || (a < b && (t[a] == b'>' || t[a] == b'|')) || is_list(t, a, b) {
                    items.push(Item { kind: BODY, start: a, end: b });
                } else if streaming && last && b - a == 3 && t[a] == 0xE2 && t[a + 1] == 0x80 && t[a + 2] == 0xBA {
                    items.push(Item { kind: HIDDEN, start: a, end: a });
                } else {
                    let marked = is_mark(t, a, b);
                    items = split_inline(items, t, if marked { a + 4 } else { a }, b, marked);
                }
            }
        }
        if last {
            return items;
        }
        a = b + 1;
    }
}

// the span of an item lies in the text (always true; the Pruv port tests it before reading the bytes)
pub fn span_ok(t: &[u8], s: usize, e: usize) -> bool {
    s <= e && e <= t.len()
}

// blank(item): a body line (not fenced) that trims to nothing
pub fn blank_item(t: &[u8], kind: i64, s: usize, e: usize) -> bool {
    kind == BODY && span_ok(t, s, e) && is_blank(t, s, e)
}

// a kept line that trims to nothing (fenced lines too: TS `line.trim()` in lines.some / shift / pop)
pub fn blank_line(t: &[u8], s: usize, e: usize) -> bool {
    span_ok(t, s, e) && is_blank(t, s, e)
}

// lines[lo..hi] joined by '\n' (TS lines.join('\n'))
pub fn join_lines(text: &str, lines: &[Item], lo: usize, hi: usize) -> String {
    let t = text.as_bytes();
    let mut cap = 0;
    let mut i = lo;
    while i < hi {
        cap += lines[i].end - lines[i].start + 1;
        i += 1;
    }
    let mut out = String::with_capacity(cap);
    i = lo;
    while i < hi {
        if i > lo {
            out.push('\n');
        }
        if span_ok(t, lines[i].start, lines[i].end) {
            out.push_str(&text[lines[i].start..lines[i].end]);
        }
        i += 1;
    }
    out
}

// splitProgress body: body lines in order. Blank lines touching a progress line go; between two body parts around a
// removed progress line one empty line is kept; outside fences a blank run keeps at most two. A blank run has the same
// neighbours for every line in it, so it is decided once.
pub fn body_of(text: &str, items: &[Item]) -> String {
    let t = text.as_bytes();
    let count = items.len();
    let mut lines: Vec<Item> = Vec::new();
    let mut run = 0;
    let mut gap = false;
    let mut any_text = false;
    let mut i = 0;
    while i < count {
        if items[i].kind == PROGRESS {
            gap = true;
            i += 1;
        } else if items[i].kind == HIDDEN {
            i += 1;
        } else if blank_item(t, items[i].kind, items[i].start, items[i].end) {
            let mut j = i;
            while j < count && blank_item(t, items[j].kind, items[j].start, items[j].end) {
                j += 1;
            }
            if (i > 0 && items[i - 1].kind == PROGRESS) || (j < count && items[j].kind == PROGRESS) {
                i = j;
            } else {
                while i < j {
                    if run < count {
                        run += 1;
                    }
                    if run <= 2 {
                        lines.push(items[i]);
                    }
                    i += 1;
                }
            }
        } else {
            run = 0;
            if gap && any_text {
                lines.push(Item { kind: BODY, start: 0, end: 0 });
            }
            gap = false;
            lines.push(items[i]);
            if !blank_line(t, items[i].start, items[i].end) {
                any_text = true;
            }
            i += 1;
        }
    }
    let mut lo = 0;
    while lo < lines.len() && blank_line(t, lines[lo].start, lines[lo].end) {
        lo += 1;
    }
    let mut hi = lines.len();
    while hi > lo && blank_line(t, lines[hi - 1].start, lines[hi - 1].end) {
        hi -= 1;
    }
    join_lines(text, &lines, lo, hi)
}

// endsWithProgress: content.at(-1) is the last item that is neither hidden nor blank
pub fn ends_of(text: &str, items: &[Item]) -> bool {
    let t = text.as_bytes();
    let mut i = items.len();
    while i > 0 {
        if items[i - 1].kind != HIDDEN && !blank_item(t, items[i - 1].kind, items[i - 1].start, items[i - 1].end) {
            return items[i - 1].kind == PROGRESS;
        }
        i -= 1;
    }
    false
}

// stripMarkers: every body line and progress piece, joined by '\n'
pub fn strip_markers(text: &str) -> String {
    let items = scan(text, false);
    join_lines(text, &items, 0, items.len())
}

pub fn split_progress_body(text: &str, streaming: bool) -> String {
    body_of(text, &scan(text, streaming))
}

pub fn split_progress_ends(text: &str, streaming: bool) -> bool {
    ends_of(text, &scan(text, streaming))
}

// ------------------------------------------------------------------ ENTRIES (rs/llvm: wait, Vec<String> has no C ABI)
// splitProgress progress: the progress pieces that do not trim to nothing
pub fn progress_of(text: &str, items: &[Item]) -> Vec<String> {
    let t = text.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let it = items[i];
        if it.kind == PROGRESS && span_ok(t, it.start, it.end) && !is_blank(t, it.start, it.end) {
            out.push(String::from(&text[it.start..it.end]));
        }
        i += 1;
    }
    out
}

pub fn split_progress_progress(text: &str, streaming: bool) -> Vec<String> {
    progress_of(text, &scan(text, streaming))
}
