// LMAP-ACX hand Rust: Lair dc75b4738 src/logic/narration.ts splitProgress / stripMarkers (with isSeparator, splitInline,
// scan and the consts). Text is UTF-8 read as bytes; every cut point is an ASCII byte or the start of a multi-byte
// sequence matched whole ("› " = E2 80 BA 20, "。" = E3 80 82, "…" = E2 80 A6), so every span is a char boundary.
// `trim()` and `\s` are ASCII here (9..13 and 32, KD-1); the TS uses the Unicode white-space set.

// One line or piece of the text, as a span text[start..end]: Body(start, end, fenced), Progress(start, end).
#[derive(Clone, Copy, Debug)]
pub enum Item {
    Body(usize, usize, bool),
    Progress(usize, usize),
    Hidden,
}

#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

// A fence run at the start of a line.
#[derive(Clone, Copy, Debug)]
pub struct Fence {
    pub ch: u8,
    pub run: usize,
    pub rest: usize,
}

#[derive(Debug)]
pub struct Split {
    pub body: String,
    pub progress: Vec<String>,
    pub ends_with_progress: bool,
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
    while c <= hi {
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
    false
}

// FENCE = /^ {0,3}(`{3,}|~{3,})(.*)$/ : `.` stops at \r, U+2028, U+2029 (\n never occurs in a line), so a line
// whose rest holds one of them is no fence.
pub fn fence(t: &[u8], a: usize, b: usize) -> Option<Fence> {
    let mut i = a;
    while i < b && i - a < 3 && t[i] == b' ' {
        i += 1;
    }
    if i == b || (t[i] != b'`' && t[i] != b'~') {
        return None;
    }
    let ch = t[i];
    let mut j = i;
    while j < b && t[j] == ch {
        j += 1;
    }
    if j - i < 3 {
        return None;
    }
    let mut k = j;
    while k < b {
        if t[k] == 13 || (t[k] == 0xE2 && k + 2 < b && t[k + 1] == 0x80 && (t[k + 2] == 0xA8 || t[k + 2] == 0xA9)) {
            return None;
        }
        k += 1;
    }
    Some(Fence { ch, run: j - i, rest: j })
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

// a piece of an inline split: body when it is the first piece of an unmarked line
pub fn piece(first: bool, start: usize, end: usize) -> Item {
    if first {
        return Item::Body(start, end, false);
    }
    Item::Progress(start, end)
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
            items.push(piece(first, from, k + p));
            first = false;
            from = k + p + 5;
            k = from;
        } else {
            k += 1;
        }
    }
    items.push(piece(first, from, b));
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
    let mut opened: Option<Fence> = None;
    let mut in_table = false;
    let mut a = 0;
    while a <= n {
        let b = line_end(t, a);
        let last = b == n;
        match opened {
            Some(open) => {
                match fence(t, a, b) {
                    Some(close) => {
                        if close.ch == open.ch && close.run >= open.run && is_blank(t, close.rest, b) {
                            opened = None;
                        }
                    }
                    None => {}
                }
                items.push(Item::Body(a, b, true));
            }
            None => match fence(t, a, b) {
                Some(open) => {
                    opened = Some(open);
                    in_table = false;
                    items.push(Item::Body(a, b, true));
                }
                None => {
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
                        items.push(Item::Body(a, b, false));
                    } else if streaming && last && b - a == 3 && t[a] == 0xE2 && t[a + 1] == 0x80 && t[a + 2] == 0xBA {
                        items.push(Item::Hidden);
                    } else {
                        let marked = is_mark(t, a, b);
                        items = split_inline(items, t, if marked { a + 4 } else { a }, b, marked);
                    }
                }
            },
        }
        a = b + 1;
    }
    items
}

// the span of an item lies in the text (always true; the Pruv port tests it before reading the bytes)
pub fn span_ok(t: &[u8], s: usize, e: usize) -> bool {
    s <= e && e <= t.len()
}

// the text span an item carries
pub fn span_of(item: Item) -> Option<Span> {
    match item {
        Item::Body(start, end, _) => Some(Span { start, end }),
        Item::Progress(start, end) => Some(Span { start, end }),
        Item::Hidden => None,
    }
}

// blank(item): a body line (not fenced) that trims to nothing
pub fn blank_item(t: &[u8], item: Item) -> bool {
    match item {
        Item::Body(s, e, fenced) => !fenced && span_ok(t, s, e) && is_blank(t, s, e),
        Item::Progress(_, _) => false,
        Item::Hidden => false,
    }
}

// a kept line that trims to nothing (fenced lines too: TS `line.trim()` in lines.some / shift / pop)
pub fn blank_line(t: &[u8], item: Item) -> bool {
    match span_of(item) {
        Some(sp) => span_ok(t, sp.start, sp.end) && is_blank(t, sp.start, sp.end),
        None => true,
    }
}

pub fn is_progress(item: Item) -> bool {
    match item {
        Item::Progress(_, _) => true,
        Item::Body(_, _, _) => false,
        Item::Hidden => false,
    }
}

pub fn is_hidden(item: Item) -> bool {
    match item {
        Item::Hidden => true,
        Item::Body(_, _, _) => false,
        Item::Progress(_, _) => false,
    }
}

// lines[lo..hi] joined by '\n' (TS lines.join('\n'))
pub fn join_lines(text: &str, lines: &[Item], lo: usize, hi: usize) -> String {
    let t = text.as_bytes();
    let mut cap = 0;
    let mut i = lo;
    while i < hi {
        match span_of(lines[i]) {
            Some(sp) => cap += sp.end - sp.start + 1,
            None => {}
        }
        i += 1;
    }
    let mut out = String::with_capacity(cap);
    i = lo;
    while i < hi {
        if i > lo {
            out.push('\n');
        }
        match span_of(lines[i]) {
            Some(sp) => {
                if span_ok(t, sp.start, sp.end) {
                    out.push_str(&text[sp.start..sp.end]);
                }
            }
            None => {}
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
        let item = items[i];
        if is_progress(item) {
            gap = true;
            i += 1;
        } else if is_hidden(item) {
            i += 1;
        } else if blank_item(t, item) {
            let mut j = i + 1;
            while j < count && blank_item(t, items[j]) {
                j += 1;
            }
            if (i > 0 && is_progress(items[i - 1])) || (j < count && is_progress(items[j])) {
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
                lines.push(Item::Body(0, 0, false));
            }
            gap = false;
            lines.push(item);
            if !blank_line(t, item) {
                any_text = true;
            }
            i += 1;
        }
    }
    let mut lo = 0;
    while lo < lines.len() && blank_line(t, lines[lo]) {
        lo += 1;
    }
    let mut hi = lines.len();
    while hi > lo && blank_line(t, lines[hi - 1]) {
        hi -= 1;
    }
    join_lines(text, &lines, lo, hi)
}

// endsWithProgress: content.at(-1) is the last item that is neither hidden nor blank
pub fn ends_of(text: &str, items: &[Item]) -> bool {
    let t = text.as_bytes();
    let mut i = items.len();
    while i > 0 {
        let item = items[i - 1];
        if !is_hidden(item) && !blank_item(t, item) {
            return is_progress(item);
        }
        i -= 1;
    }
    false
}

// stripMarkers: every body line and progress piece, joined by '\n' (not streaming, so nothing is hidden)
pub fn strip_markers(text: &str) -> String {
    let items = scan(text, false);
    join_lines(text, &items, 0, items.len())
}

// splitProgress progress: the progress pieces that do not trim to nothing
pub fn progress_of(text: &str, items: &[Item]) -> Vec<String> {
    let t = text.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < items.len() {
        match items[i] {
            Item::Progress(s, e) => {
                if span_ok(t, s, e) && !is_blank(t, s, e) {
                    out.push(String::from(&text[s..e]));
                }
            }
            Item::Body(_, _, _) => {}
            Item::Hidden => {}
        }
        i += 1;
    }
    out
}

pub fn split_progress(text: &str, streaming: bool) -> Split {
    let items = scan(text, streaming);
    let body = body_of(text, &items);
    let progress = progress_of(text, &items);
    let ends_with_progress = ends_of(text, &items);
    Split { body, progress, ends_with_progress }
}
