use std::collections::HashSet;

// Narration at Lair 83dad069e. Each span denotes a UTF-8 byte range.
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

fn space_at(t: &str, k: usize) -> usize {
    let n = t.len();
    let c = t.as_bytes()[k];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if c == 194 && k + 1 < n && t.as_bytes()[k + 1] == 160 {
        return 2;
    }
    if k + 2 < n {
        let (d, e) = (t.as_bytes()[k + 1], t.as_bytes()[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226
                && d == 128
                && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

fn space_before(t: &str, lo: usize, hi: usize) -> usize {
    let c = t.as_bytes()[hi - 1];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if hi - lo >= 2 && t.as_bytes()[hi - 2] == 194 && c == 160 {
        return 2;
    }
    if hi - lo >= 3 {
        let (a, d) = (t.as_bytes()[hi - 3], t.as_bytes()[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226
                && d == 128
                && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        {
            return 3;
        }
    }
    0
}

fn trim_start(t: &str, mut a: usize, b: usize) -> usize {
    while a < b {
        let n = space_at(t, a);
        if n == 0 || a + n > b {
            break;
        }
        a += n;
    }
    a
}

fn trim_end(t: &str, a: usize, mut b: usize) -> usize {
    while b > a {
        let n = space_before(t, a, b);
        if n == 0 {
            break;
        }
        b -= n;
    }
    b
}

// !text.slice(a, b).trim()
fn is_blank(t: &str, a: usize, b: usize) -> bool {
    trim_start(t, a, b) == b
}

// text.slice(a, b).includes(String.fromCharCode(c))
fn has_byte(t: &str, a: usize, b: usize, c: u8) -> bool {
    let mut i = a;
    while i < b {
        if t.as_bytes()[i] == c {
            return true;
        }
        i += 1;
    }
    false
}

// SEPARATOR_CELL = /^\s*:?-{3,}:?\s*$/
fn separator_cell(t: &str, a: usize, b: usize) -> bool {
    let mut lo = trim_start(t, a, b);
    let mut hi = trim_end(t, lo, b);
    if lo < hi && t.as_bytes()[lo] == b':' {
        lo += 1;
    }
    if lo < hi && t.as_bytes()[hi - 1] == b':' {
        hi -= 1;
    }
    if hi - lo < 3 {
        return false;
    }
    let mut i = lo;
    while i < hi {
        if t.as_bytes()[i] != b'-' {
            return false;
        }
        i += 1;
    }
    true
}

// isSeparator: every "|" cell of the trimmed line (one outer "|" dropped at each end) is a separator cell.
fn is_separator(t: &str, a: usize, b: usize) -> bool {
    if !has_byte(t, a, b, b'|') {
        return false;
    }
    let mut lo = trim_start(t, a, b);
    let mut hi = trim_end(t, lo, b);
    if lo < hi && t.as_bytes()[lo] == b'|' {
        lo += 1;
    }
    if lo < hi && t.as_bytes()[hi - 1] == b'|' {
        hi -= 1;
    }
    let mut c = lo;
    while c <= hi {
        let mut e = c;
        while e < hi && t.as_bytes()[e] != b'|' {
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
fn fence(t: &str, a: usize, b: usize) -> Option<Fence> {
    let mut i = a;
    while i < b && i - a < 3 && t.as_bytes()[i] == b' ' {
        i += 1;
    }
    if i == b || (t.as_bytes()[i] != b'`' && t.as_bytes()[i] != b'~') {
        return None;
    }
    let ch = t.as_bytes()[i];
    let mut j = i;
    while j < b && t.as_bytes()[j] == ch {
        j += 1;
    }
    if j - i < 3 {
        return None;
    }
    let mut k = j;
    while k < b {
        if t.as_bytes()[k] == 13
            || (t.as_bytes()[k] == 0xE2
                && k + 2 < b
                && t.as_bytes()[k + 1] == 0x80
                && (t.as_bytes()[k + 2] == 0xA8 || t.as_bytes()[k + 2] == 0xA9))
        {
            return None;
        }
        k += 1;
    }
    Some(Fence {
        ch,
        run: j - i,
        rest: j,
    })
}

// LIST = /^(?:[-*+]|\d{1,9}[.)]) /
fn is_list(t: &str, a: usize, b: usize) -> bool {
    if a + 1 < b
        && (t.as_bytes()[a] == b'-' || t.as_bytes()[a] == b'*' || t.as_bytes()[a] == b'+')
        && t.as_bytes()[a + 1] == b' '
    {
        return true;
    }
    let mut d = a;
    while d < b && t.as_bytes()[d] >= b'0' && t.as_bytes()[d] <= b'9' {
        d += 1;
    }
    d > a
        && d - a <= 9
        && d + 1 < b
        && (t.as_bytes()[d] == b'.' || t.as_bytes()[d] == b')')
        && t.as_bytes()[d + 1] == b' '
}

// MARK = "› " at t.as_bytes()[i..b]
fn is_mark(t: &str, i: usize, b: usize) -> bool {
    i + 4 <= b
        && t.as_bytes()[i] == 0xE2
        && t.as_bytes()[i + 1] == 0x80
        && t.as_bytes()[i + 2] == 0xBA
        && t.as_bytes()[i + 3] == b' '
}

// byte length of [.!?。…] at t.as_bytes()[i..b], 0 when none
fn punct_len(t: &str, i: usize, b: usize) -> usize {
    let c = t.as_bytes()[i];
    if c == b'.' || c == b'!' || c == b'?' {
        return 1;
    }
    if i + 3 <= b
        && ((c == 0xE3 && t.as_bytes()[i + 1] == 0x80 && t.as_bytes()[i + 2] == 0x82)
            || (c == 0xE2 && t.as_bytes()[i + 1] == 0x80 && t.as_bytes()[i + 2] == 0xA6))
    {
        return 3;
    }
    0
}

// a piece of an inline split: body when it is the first piece of an unmarked line
fn piece(first: bool, start: usize, end: usize) -> Item {
    if first {
        return Item::Body(start, end, false);
    }
    Item::Progress(start, end)
}

// splitInline(text.slice(a, b)) then scan's forEach: INLINE = /[.!?。…] › /g; each piece ends after its mark
// character; the first piece is body unless the line was marked.
fn split_inline(mut items: Vec<Item>, t: &str, a: usize, b: usize, marked: bool) -> Vec<Item> {
    let mut from = a;
    let mut first = !marked;
    let mut k = a;
    while k < b {
        let p = punct_len(t, k, b);
        if p > 0 && k + p + 1 <= b && t.as_bytes()[k + p] == b' ' && is_mark(t, k + p + 1, b) {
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
fn line_end(t: &str, a: usize) -> usize {
    let mut i = a;
    while i < t.len() && t.as_bytes()[i] != b'\n' {
        i += 1;
    }
    i
}

// scan: one pass over text.split('\n').
fn scan(text: &str, streaming: bool) -> Vec<Item> {
    let t = text;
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
                        if close.ch == open.ch
                            && close.run >= open.run
                            && is_blank(t, close.rest, b)
                        {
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
                    let indented = a < b && (t.as_bytes()[a] == b' ' || t.as_bytes()[a] == b'\t');
                    let mut table = false;
                    if !has_byte(t, a, b, b'|') {
                        in_table = false;
                    } else if !indented
                        && (is_separator(t, a, b)
                            || (!last && is_separator(t, b + 1, line_end(t, b + 1)))
                            || in_table)
                    {
                        in_table = true;
                        table = true;
                    }
                    if table
                        || indented
                        || (a < b && (t.as_bytes()[a] == b'>' || t.as_bytes()[a] == b'|'))
                        || is_list(t, a, b)
                    {
                        items.push(Item::Body(a, b, false));
                    } else if streaming
                        && last
                        && b - a == 3
                        && t.as_bytes()[a] == 0xE2
                        && t.as_bytes()[a + 1] == 0x80
                        && t.as_bytes()[a + 2] == 0xBA
                    {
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
fn span_ok(t: &str, s: usize, e: usize) -> bool {
    s <= e && e <= t.len()
}

// the text span an item carries
fn span_of(item: Item) -> Option<Span> {
    match item {
        Item::Body(start, end, _) => Some(Span { start, end }),
        Item::Progress(start, end) => Some(Span { start, end }),
        Item::Hidden => None,
    }
}

// blank(item): a body line (not fenced) that trims to nothing
fn blank_item(t: &str, item: Item) -> bool {
    match item {
        Item::Body(s, e, fenced) => !fenced && span_ok(t, s, e) && is_blank(t, s, e),
        Item::Progress(_, _) => false,
        Item::Hidden => false,
    }
}

// a kept line that trims to nothing (fenced lines too: TS `line.trim()` in lines.some / shift / pop)
fn blank_line(t: &str, item: Item) -> bool {
    match span_of(item) {
        Some(sp) => span_ok(t, sp.start, sp.end) && is_blank(t, sp.start, sp.end),
        None => true,
    }
}

fn is_progress(item: Item) -> bool {
    match item {
        Item::Progress(_, _) => true,
        Item::Body(_, _, _) => false,
        Item::Hidden => false,
    }
}

fn is_hidden(item: Item) -> bool {
    match item {
        Item::Hidden => true,
        Item::Body(_, _, _) => false,
        Item::Progress(_, _) => false,
    }
}

// lines[lo..hi] joined by '\n' (TS lines.join('\n'))
fn join_lines(text: &str, lines: &[Item], lo: usize, hi: usize) -> String {
    let t = text;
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
fn body_of(text: &str, items: &[Item]) -> String {
    let t = text;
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
fn ends_of(text: &str, items: &[Item]) -> bool {
    let t = text;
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
    if !text.contains("›") {
        return text.to_owned();
    }
    let items = scan(text, false);
    join_lines(text, &items, 0, items.len())
}

// splitProgress progress: the progress pieces that do not trim to nothing
fn progress_of(text: &str, items: &[Item]) -> Vec<String> {
    let t = text;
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

fn slow_split(text: &str, streaming: bool) -> Split {
    let items = scan(text, streaming);
    let body = body_of(text, &items);
    let progress = progress_of(text, &items);
    let ends_with_progress = ends_of(text, &items);
    Split {
        body,
        progress,
        ends_with_progress,
    }
}

// Body-only reply block parsing. Lexical rules adapted from LMAP-ADQ.
const MAX_TEXT: usize = 1073741824;

#[derive(Clone, Copy)]
pub enum Delim {
    Next,
    Report,
    Memory,
}

#[derive(Clone, Copy)]
pub enum Field {
    Verified,
    Unverified,
    Remaining,
}

#[derive(Clone, Copy)]
pub struct BlockFence {
    pub mark: u8,
    pub run: usize,
}

fn is_word(c: u8) -> bool {
    (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95
}

fn lower(c: u8) -> u8 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    c
}

fn char_len(c: u8) -> usize {
    if c < 128 {
        return 1;
    }
    if c < 224 {
        return 2;
    }
    if c < 240 {
        return 3;
    }
    4
}

fn units(s: &str) -> usize {
    let b = s.as_bytes();
    let mut n: usize = 0;
    let mut i: usize = 0;
    while i < b.len() {
        let c = b[i];
        if c < 128 || c >= 192 {
            n += 1;
        }
        if c >= 240 {
            n += 1;
        }
        i += 1;
    }
    n
}

fn part(s: &str, lo: usize, hi: usize) -> &str {
    &s[lo..hi]
}

fn tail(s: &str, p: usize) -> &str {
    part(s, p, s.len())
}

fn skip_space(s: &str, p: usize) -> usize {
    trim_start(s, p, s.len())
}

fn trim_right(s: &str) -> &str {
    part(s, 0, trim_end(s, 0, s.len()))
}

fn trim(s: &str) -> &str {
    trim_right(tail(s, skip_space(s, 0)))
}

fn is_open(open: Option<BlockFence>) -> bool {
    open.is_some()
}

fn eq_at(s: &str, p: usize, lit: &str) -> bool {
    let b = s.as_bytes();
    let w = lit.as_bytes();
    if p + w.len() > b.len() {
        return false;
    }
    let mut k: usize = 0;
    while k < w.len() {
        if b[p + k] != w[k] {
            return false;
        }
        k += 1;
    }
    true
}

fn eq_at_ci(s: &str, p: usize, lit: &str) -> bool {
    let b = s.as_bytes();
    let w = lit.as_bytes();
    if p + w.len() > b.len() {
        return false;
    }
    let mut k: usize = 0;
    while k < w.len() {
        if lower(b[p + k]) != w[k] {
            return false;
        }
        k += 1;
    }
    true
}

fn is_prefix_of(s: &str, whole: &str) -> bool {
    s.len() <= whole.len() && eq_at(whole, 0, s)
}

fn delim_text(d: Delim) -> &'static str {
    match d {
        Delim::Next => "<<<LAIR_NEXT>>>",
        Delim::Report => "<<<LAIR_REPORT>>>",
        Delim::Memory => "<<<LAIR_MEMORY>>>",
    }
}

fn delim_name(d: Delim) -> &'static str {
    match d {
        Delim::Next => "LAIR_NEXT",
        Delim::Report => "LAIR_REPORT",
        Delim::Memory => "LAIR_MEMORY",
    }
}

fn delim_at(i: usize) -> Delim {
    if i == 0 {
        return Delim::Next;
    }
    if i == 1 {
        return Delim::Report;
    }
    Delim::Memory
}

fn junk_end(line: &str) -> usize {
    let b = line.as_bytes();
    let mut p: usize = 0;
    let mut n: usize = 0;
    while p < b.len() {
        let c = b[p];
        let mut w: usize = 1;
        if c >= 240 {
            w = 2;
        }
        if n + w > 4 {
            return p;
        }
        if c == 60 {
            if p + 1 < b.len() && b[p + 1] == 60 {
                return p;
            }
        } else if is_word(c) || space_at(line, p) > 0 || c == 96 {
            return p;
        }
        n += w;
        p += char_len(c);
        if p > b.len() {
            return b.len();
        }
    }
    p
}

fn name_start(line: &str) -> Option<usize> {
    let b = line.as_bytes();
    let mut p = junk_end(line);
    let s = p;
    while p < b.len() && b[p] == 60 {
        p += 1;
    }
    if p - s < 3 {
        return None;
    }
    Some(skip_space(line, p))
}

fn word_end(line: &str, p: usize) -> usize {
    let b = line.as_bytes();
    let mut q = p;
    while q < b.len() && is_word(b[q]) {
        q += 1;
    }
    q
}

fn delimiter_of(line: &str) -> Option<Delim> {
    let ns = match name_start(line) {
        Some(p) => p,
        None => return None,
    };
    let ne = word_end(line, ns);
    if ne == ns {
        return None;
    }
    let b = line.as_bytes();
    let mut p = skip_space(line, ne);
    while p < b.len() && b[p] == 62 {
        p += 1;
    }
    if p != b.len() {
        return None;
    }
    let name = part(line, ns, ne);
    let mut i: usize = 0;
    while i < 3 {
        let d = delim_at(i);
        if name == delim_name(d) {
            return Some(d);
        }
        i += 1;
    }
    None
}

fn is_delimiter_prefix(line: &str) -> bool {
    let mut i: usize = 0;
    while i < 3 {
        if is_prefix_of(line, delim_text(delim_at(i))) {
            return true;
        }
        i += 1;
    }
    let ns = match name_start(line) {
        Some(p) => p,
        None => return false,
    };
    if word_end(line, ns) != line.len() {
        return false;
    }
    let word = tail(line, ns);
    i = 0;
    while i < 3 {
        if is_prefix_of(word, delim_name(delim_at(i))) {
            return true;
        }
        i += 1;
    }
    false
}

fn fence_of(line: &str) -> Option<BlockFence> {
    let b = line.as_bytes();
    if b.is_empty() {
        return None;
    }
    let c = b[0];
    if c != 96 && c != 126 {
        return None;
    }
    let mut p: usize = 0;
    while p < b.len() && b[p] == c {
        p += 1;
    }
    if p < 3 {
        return None;
    }
    Some(BlockFence { mark: c, run: p })
}

fn fence_after(open: Option<BlockFence>, f: BlockFence, len: usize) -> Option<BlockFence> {
    match open {
        None => Some(f),
        Some(o) => {
            if f.mark == o.mark && f.run >= o.run && f.run == len {
                return None;
            }
            Some(o)
        }
    }
}

fn is_plan_mark(line: &str) -> bool {
    line == "<plan>" || line == "</plan>"
}

fn is_plan_prefix(line: &str) -> bool {
    line.len() > 1 && (is_prefix_of(line, "<plan>") || is_prefix_of(line, "</plan>"))
}

fn bullet_len(s: &str, p: usize) -> usize {
    if p >= s.len() {
        return 0;
    }
    let c = s.as_bytes()[p];
    if c == 45 || c == 42 {
        return 1;
    }
    if eq_at(s, p, "•") || eq_at(s, p, "▪") || eq_at(s, p, "◦") {
        return 3;
    }
    if eq_at(s, p, "·") {
        return 2;
    }
    0
}

fn number_end(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let mut q: usize = 0;
    while q < b.len() && b[q] >= 48 && b[q] <= 57 {
        q += 1;
    }
    if q == 0 || q >= b.len() || (b[q] != 46 && b[q] != 41) {
        return None;
    }
    q += 1;
    if q >= b.len() {
        return None;
    }
    let width = space_at(s, q);
    if width == 0 {
        return None;
    }
    Some(skip_space(s, q + width))
}

fn chip_bullet_end(s: &str) -> usize {
    let mut p: usize = 0;
    let mut w = bullet_len(s, p);
    if w > 0 {
        while w > 0 {
            p += w;
            w = bullet_len(s, p);
        }
        return skip_space(s, p);
    }
    match number_end(s) {
        Some(e) => e,
        None => 0,
    }
}

fn open_quote_len(s: &str) -> usize {
    if s.is_empty() {
        return 0;
    }
    let c = s.as_bytes()[0];
    if c == 34 || c == 39 {
        return 1;
    }
    if eq_at(s, 0, "“") || eq_at(s, 0, "‘") || eq_at(s, 0, "「") || eq_at(s, 0, "『") {
        return 3;
    }
    0
}

fn close_quote_len(s: &str) -> usize {
    let n = s.len();
    if n == 0 {
        return 0;
    }
    let c = s.as_bytes()[n - 1];
    if c == 34 || c == 39 {
        return 1;
    }
    if n >= 3
        && (eq_at(s, n - 3, "”")
            || eq_at(s, n - 3, "’")
            || eq_at(s, n - 3, "」")
            || eq_at(s, n - 3, "』"))
    {
        return 3;
    }
    0
}

fn is_heading(s: &str) -> bool {
    let b = s.as_bytes();
    let mut p: usize = 0;
    while p < b.len() && b[p] == 35 {
        p += 1;
    }
    p > 0 && p <= 6 && p < b.len() && (space_at(s, p) > 0)
}

fn br_end(s: &str, p: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut q = p + 1;
    if q < b.len() && b[q] == 47 {
        q += 1;
    }
    if q + 1 >= b.len() || lower(b[q]) != 98 || lower(b[q + 1]) != 114 {
        return None;
    }
    q = skip_space(s, q + 2);
    if q < b.len() && b[q] == 47 {
        q += 1;
    }
    if q < b.len() && b[q] == 62 {
        return Some(q + 1);
    }
    None
}

fn without_br(line: &str) -> String {
    let b = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut s: usize = 0;
    let mut p: usize = 0;
    while p < b.len() {
        if b[p] == 60 {
            if let Some(e) = br_end(line, p) {
                out.push_str(part(line, s, p));
                out.push_str(" ");
                p = e;
                s = e;
                continue;
            }
        }
        p += 1;
    }
    out.push_str(tail(line, s));
    out
}

fn field_at(i: usize) -> Field {
    if i == 0 {
        return Field::Verified;
    }
    if i == 1 {
        return Field::Unverified;
    }
    Field::Remaining
}

fn label_words(field: Field, english: bool) -> usize {
    match field {
        Field::Verified => 1,
        Field::Unverified => {
            if english {
                return 2;
            }
            3
        }
        Field::Remaining => {
            if english {
                return 1;
            }
            2
        }
    }
}

fn label_word(field: Field, english: bool, w: usize) -> &'static str {
    match field {
        Field::Verified => {
            if english {
                return "verified";
            }
            "확인함"
        }
        Field::Unverified => {
            if english {
                if w == 0 {
                    return "not";
                }
                return "verified";
            }
            if w == 0 {
                return "확인";
            }
            if w == 1 {
                return "못";
            }
            "함"
        }
        Field::Remaining => {
            if english {
                return "remaining";
            }
            if w == 0 {
                return "남은";
            }
            "일"
        }
    }
}

fn bold_end(s: &str, p: usize) -> usize {
    if eq_at(s, p, "**") || eq_at(s, p, "__") {
        return p + 2;
    }
    p
}

fn around_bold(s: &str, p: usize) -> usize {
    skip_space(s, bold_end(s, skip_space(s, p)))
}

fn colon_end(s: &str, p: usize) -> Option<usize> {
    if p < s.len() && s.as_bytes()[p] == 58 {
        return Some(p + 1);
    }
    if eq_at(s, p, "：") {
        return Some(p + 3);
    }
    None
}

fn label_in(s: &str, field: Field, english: bool) -> Option<usize> {
    let mut p = skip_space(s, bold_end(s, 0));
    let mut w: usize = 0;
    let nw = label_words(field, english);
    while w < nw {
        let word = label_word(field, english, w);
        if w > 0 {
            p = skip_space(s, p);
        }
        if !eq_at_ci(s, p, word) {
            return None;
        }
        p += word.len();
        w += 1;
    }
    match colon_end(s, around_bold(s, p)) {
        Some(e) => Some(around_bold(s, e)),
        None => None,
    }
}

fn label_end(s: &str, field: Field) -> Option<usize> {
    match label_in(s, field, false) {
        Some(e) => Some(e),
        None => label_in(s, field, true),
    }
}

fn report_bullet_end(s: &str) -> usize {
    let w = bullet_len(s, 0);
    if w > 0 {
        if w < s.len() && space_at(s, w) > 0 {
            return skip_space(s, w);
        }
        return 0;
    }
    match number_end(s) {
        Some(e) => e,
        None => 0,
    }
}

fn is_terminator(s: &str, p: usize) -> bool {
    // U+2028 / U+2029 = E2 80 A8 / E2 80 A9
    let b = s.as_bytes();
    b[p] == 13
        || (p + 2 < b.len()
            && b[p] == 226
            && b[p + 1] == 128
            && (b[p + 2] == 168 || b[p + 2] == 169))
}

fn candidate_word_end(s: &str, p: usize) -> Option<usize> {
    if eq_at_ci(s, p, "전역") {
        return Some(p + "전역".len());
    }
    if eq_at_ci(s, p, "프로젝트") {
        return Some(p + "프로젝트".len());
    }
    if eq_at_ci(s, p, "이 대화") {
        return Some(p + "이 대화".len());
    }
    if eq_at_ci(s, p, "대화") {
        return Some(p + "대화".len());
    }
    if eq_at_ci(s, p, "규칙") {
        return Some(p + "규칙".len());
    }
    if eq_at_ci(s, p, "global") {
        return Some(p + "global".len());
    }
    if eq_at_ci(s, p, "project") {
        return Some(p + "project".len());
    }
    if eq_at_ci(s, p, "session") {
        return Some(p + "session".len());
    }
    if eq_at_ci(s, p, "conversation") {
        return Some(p + "conversation".len());
    }
    if eq_at_ci(s, p, "rules") {
        return Some(p + "rules".len());
    }
    None
}

fn candidate_bullet_len(s: &str, p: usize) -> usize {
    if p >= s.len() {
        return 0;
    }
    let c = s.as_bytes()[p];
    if c == 45 || c == 42 {
        return 1;
    }
    if eq_at(s, p, "•") {
        return 3;
    }
    if eq_at(s, p, "·") {
        return 2;
    }
    0
}

fn until_end(s: &str, p: usize) -> usize {
    let b = s.as_bytes();
    if p < b.len() && b[p] == 91 {
        let q = skip_space(s, p + 1);
        if q < b.len() && b[q] == 126 {
            let mut r = q + 1;
            while r < b.len() && b[r] != 93 {
                r += 1;
            }
            if r < b.len() {
                return skip_space(s, r + 1);
            }
        }
    }
    p
}

fn has_candidate_prefix(line: &str) -> bool {
    let b = line.as_bytes();
    let mut p = skip_space(line, 0);
    let bw = candidate_bullet_len(line, p);
    if bw > 0 && p + bw < b.len() && (space_at(line, p + bw) > 0) {
        p = skip_space(line, p + bw);
    }
    p = skip_space(line, bold_end(line, p));
    let e = match candidate_word_end(line, p) {
        Some(e) => e,
        None => return false,
    };
    p = until_end(line, skip_space(line, e));
    p = skip_space(line, bold_end(line, p));
    p = match colon_end(line, p) {
        Some(c) => c,
        None => return false,
    };
    p = around_bold(line, p);
    while p < b.len() {
        if is_terminator(line, p) {
            return false;
        }
        p += 1;
    }
    true
}

// Fast path for ordinary replies and one trailing marker.
fn needs_scan(s: &str) -> bool {
    let b = s.as_bytes();
    if !b.is_empty() && space_at(s, 0) > 0 || s.contains("\n\n\n\n") {
        return true;
    }
    let mut i = 0;
    while i < b.len() {
        if b[i] == 10 {
            let mut p = i + 1;
            while p < b.len() && b[p] != 10 {
                let w = space_at(s, p);
                if w == 0 {
                    break;
                }
                p += w;
            }
            if p > i + 1 && p < b.len() && b[p] == 10 {
                return true;
            }
        }
        i += 1;
    }
    false
}

pub fn split_progress(s: &str, streaming: bool) -> Split {
    if is_blank(s, 0, s.len()) {
        return Split {
            body: String::new(),
            progress: Vec::new(),
            ends_with_progress: false,
        };
    }
    if needs_scan(s) {
        return slow_split(s, streaming);
    }
    let mut stop = s.len();
    let mut progress = Vec::new();
    if let Some(p) = s.find("›") {
        let rest = tail(s, p + 3);
        if p == 0
            || s.as_bytes()[p - 1] != 10
            || !rest.starts_with(" ")
            || rest.contains("\n")
            || rest.contains("›")
            || rest.contains("|")
            || s.contains("```")
            || s.contains("~~~")
        {
            return slow_split(s, streaming);
        }
        stop = p - 1;
        let last = tail(rest, 1);
        if !trim(last).is_empty() {
            progress.push(last.to_owned());
        }
    }
    let body = part(s, 0, stop);
    let cut = line_end(body, trim_right(body).len());
    Split {
        body: part(body, 0, cut).to_owned(),
        progress,
        ends_with_progress: stop < s.len(),
    }
}

fn raw_line(s: &str, p: usize, e: usize) -> &str {
    if e < s.len() && e > p && s.as_bytes()[e - 1] == 13 {
        return part(s, p, e - 1);
    }
    part(s, p, e)
}
#[derive(Clone, Copy)]
struct Boundary {
    at: usize,
    after: usize,
    kind: Delim,
}

fn next_block(s: &str, mut p: usize, streaming: bool) -> Option<Boundary> {
    let mut open = None;
    while p < s.len() {
        let e = line_end(s, p);
        let line = trim(raw_line(s, p, e));
        if let Some(f) = fence_of(line) {
            open = fence_after(open, f, line.len());
        } else if !is_open(open) {
            if let Some(kind) = delimiter_of(line) {
                return Some(Boundary {
                    at: p,
                    after: e + 1,
                    kind,
                });
            }
            if streaming && e == s.len() && !line.is_empty() && is_delimiter_prefix(line) {
                return Some(Boundary {
                    at: p,
                    after: e + 1,
                    kind: Delim::Next,
                });
            }
        }
        p = e + 1;
    }
    None
}

fn without_plan_marks(s: &str, streaming: bool) -> String {
    if !s.contains("<plan>")
        && !s.contains("</plan>")
        && (!streaming || !s.contains("<p") && !s.contains("</"))
    {
        return s.to_owned();
    }
    let mut out = String::new();
    let mut open = None;
    let mut kept = false;
    let mut changed = false;
    let mut p = 0;
    while p <= s.len() {
        let e = line_end(s, p);
        let raw = raw_line(s, p, e);
        let line = trim(raw);
        let mut drop = false;
        if let Some(f) = fence_of(line) {
            open = fence_after(open, f, line.len());
        } else if !is_open(open) {
            drop = is_plan_mark(line) || streaming && e == s.len() && is_plan_prefix(line);
        }
        if drop {
            changed = true;
        } else {
            if kept {
                out.push_str("\n");
            }
            out.push_str(raw);
            kept = true;
        }
        p = e + 1;
    }
    if changed || !s.contains("\r\n") {
        out
    } else {
        s.to_owned()
    }
}

pub fn visible_reply(s: &str, streaming: bool) -> String {
    if !s.contains("<") {
        return s.to_owned();
    }
    if !streaming && !s.contains("<<<") {
        return without_plan_marks(s, false);
    }
    if let Some(m) = next_block(s, 0, streaming) {
        let body = trim_right(part(s, 0, m.at));
        if !body.contains("\r\n") {
            return without_plan_marks(body, streaming);
        }
        let prefix = body.replace("\r\n", "\n");
        return without_plan_marks(trim_right(&prefix), streaming);
    }
    without_plan_marks(s, streaming)
}

fn heading(s: &str) -> bool {
    for i in 0..3 {
        if label_end(s, field_at(i)).is_some() {
            return true;
        }
    }
    false
}

struct Chip {
    empty: bool,
    valid: bool,
    bulleted: bool,
}
fn read_chip(line: &str) -> Chip {
    if !line.contains("<") {
        return classify_chip(line);
    }
    classify_chip(trim(&without_br(line)))
}
fn classify_chip(raw: &str) -> Chip {
    let offset = chip_bullet_end(raw);
    let rest = tail(raw, offset);
    let lo = open_quote_len(rest);
    let mut hi = rest.len();
    let n = close_quote_len(rest);
    if hi - n >= lo {
        hi -= n;
    }
    let chip = trim(part(rest, lo, hi));
    Chip {
        empty: raw.is_empty(),
        bulleted: offset > 0,
        valid: !chip.is_empty() && units(chip) <= 60 && !chip.contains("`") && !is_heading(chip),
    }
}
// Only the extent matters. Keep offsets for the two possible report lead lines.
#[derive(Clone, Copy)]
struct Extent {
    end: usize,
    first: usize,
    second: usize,
}

fn extent(s: &str, kind: Delim, from: usize, to: usize) -> Extent {
    let mut p = from;
    let mut end = from;
    let mut first = to;
    let mut second = to;
    let mut bulleted = false;
    let mut gap = false;
    let mut count = 0;
    while p < to {
        let e = line_end(s, p);
        let raw = raw_line(s, p, e);
        let line = trim(raw);
        match kind {
            Delim::Memory => {
                if line.is_empty() {
                    if end > from {
                        break;
                    }
                } else if has_candidate_prefix(raw) || end > from && raw.contains("LAIR_MEMORY") {
                    end = e + 1;
                } else {
                    break;
                }
            }
            Delim::Report => {
                if !line.is_empty() {
                    let k = report_bullet_end(line);
                    if heading(tail(line, k)) || end > from && k > 0 {
                        end = e + 1;
                    } else if end == from && second == to && units(line) <= 120 {
                        if first == to {
                            first = p;
                        } else {
                            second = p;
                        }
                    } else {
                        break;
                    }
                }
            }
            Delim::Next => {
                if line.is_empty() {
                    if count > 0 {
                        if !bulleted || count >= 3 {
                            break;
                        }
                        gap = true;
                    }
                } else {
                    if gap && chip_bullet_end(line) == 0 {
                        break;
                    }
                    gap = false;
                    let chip = read_chip(line);
                    if chip.empty {
                        if count > 0 {
                            end = e + 1;
                        }
                    } else {
                        if !chip.valid {
                            break;
                        }
                        if count == 0 {
                            bulleted = chip.bulleted;
                        }
                        count += 1;
                        end = e + 1;
                    }
                }
            }
        }
        p = e + 1;
    }
    Extent { end, first, second }
}

pub fn split_reply_body(s: &str) -> String {
    if !s.contains("<<<") {
        return s.to_owned();
    }
    let Some(mut mark) = next_block(s, 0, false) else {
        return s.to_owned();
    };
    let mut out = String::with_capacity(s.len());
    let mut p = 0;
    let mut skip = Extent {
        end: 0,
        first: 0,
        second: 0,
    };
    while p < s.len() {
        let e = line_end(s, p);
        if p == mark.at {
            let kind = mark.kind;
            let from = mark.after;
            mark = next_block(s, from, false).unwrap_or(Boundary {
                at: s.len(),
                after: s.len(),
                kind: Delim::Next,
            });
            skip = extent(s, kind, from, mark.at);
        } else if p >= skip.end || p == skip.first || p == skip.second {
            out.push_str(raw_line(s, p, e));
            out.push_str("\n");
        }
        p = e + 1;
    }
    out.truncate(trim_end(&out, 0, out.len()));
    out
}
pub struct Activity {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub progress_only: bool,
    pub truncated: bool,
    pub asks_user: Option<bool>,
    pub note_id: Option<String>,
}
pub struct Approval {
    pub item_id: Option<String>,
    pub kind: String,
}
pub struct Turn {
    pub reply: String,
    pub status: String,
    pub narration: Option<bool>,
    pub activity: Vec<Activity>,
    pub approvals: Vec<Approval>,
}
pub struct Note {
    pub id: String,
    pub text: String,
    pub truncated: bool,
}
pub struct TurnDisplay {
    pub body: String,
    pub notes: Vec<Note>,
    pub live: Option<String>,
    pub last: Option<String>,
    pub reply_progress: Vec<String>,
}

pub fn narration_on(t: &Turn) -> bool {
    t.narration == Some(true)
}

fn note_text(a: &Activity) -> &str {
    if a.detail.is_empty() {
        &a.title
    } else {
        &a.detail
    }
}

fn question_ids(t: &Turn) -> HashSet<&str> {
    let mut ids = HashSet::new();
    for x in &t.approvals {
        if x.kind == "question" || x.kind == "elicitation" {
            if let Some(id) = x.item_id.as_deref() {
                ids.insert(id);
            }
        }
    }
    ids
}

fn asks_user(ids: &HashSet<&str>, a: &Activity) -> bool {
    if let Some(asks) = a.asks_user {
        if asks {
            return true;
        }
    } else {
        let s = a.title.as_str();
        if s == "질문 ·"
            || s == "새로 시작 예약 ·"
            || s.starts_with("질문 · ")
            || s.starts_with("새로 시작 예약 · ")
            || s == "질문 준비 중"
            || s == "새로 시작 예약 준비 중"
            || a.kind == "plan" && (s == "계획을 앱에 넘겼어" || s == "계획 넘김 준비 중")
        {
            return true;
        }
    }
    ids.contains(a.id.as_str())
}

pub fn folds_as_progress(t: &Turn, at: usize) -> bool {
    folds_with_ids(t, at, &question_ids(t))
}

fn folds_with_ids(t: &Turn, at: usize, ids: &HashSet<&str>) -> bool {
    if at >= t.activity.len() {
        return false;
    }
    let a = &t.activity[at];
    if a.kind != "note" || a.progress_only || a.truncated {
        return false;
    }
    let s = trim(note_text(a));
    if s.is_empty()
        || s.len() > 1200
        || units(s) > 400
        || s.matches('\n').count() >= 4
        || !split_progress(s, false).progress.is_empty()
    {
        return false;
    }
    let mut grouped = false;
    let mut legacy = false;
    let mut asked = false;
    for i in at + 1..t.activity.len() {
        let tool = &t.activity[i];
        if tool.kind == "note" {
            break;
        }
        if tool.kind == "reasoning" || tool.kind == "notice" {
            continue;
        }
        if tool.note_id.as_deref() == Some(&a.id) {
            grouped = true;
            if asks_user(ids, tool) {
                return false;
            }
        } else if !grouped && tool.note_id.as_deref().unwrap_or("").is_empty() {
            legacy = true;
            asked = asked || asks_user(ids, tool);
        }
    }
    grouped || legacy && !asked
}

fn first_line(s: &str, strip: bool) -> Option<String> {
    let mut p = 0;
    while p < s.len() {
        let e = line_end(s, p);
        let mut a = p;
        if strip && is_mark(s, p, e) {
            a += 4
        }
        let line = trim(part(s, a, e));
        if !line.is_empty() {
            return Some(line.to_owned());
        }
        p = e + 1;
    }
    None
}

fn latest(split: &Split) -> Option<String> {
    split.progress.last().cloned()
}

fn recent(t: &Turn, at: usize, folded: bool, full: bool) -> Option<String> {
    if at >= t.activity.len() {
        return None;
    }
    let a = &t.activity[at];
    let text = note_text(a);
    if !folded && a.progress_only {
        return first_line(text, true);
    }
    let split = split_progress(text, false);
    if !split.progress.is_empty() || !folded {
        return latest(&split);
    }
    if !full {
        return first_line(text, false);
    }
    let line = trim(text);
    if line.is_empty() {
        return None;
    }
    Some(line.to_owned())
}
// Avoid copying the entire input before the progress split on plain turns.
fn split_content(s: &str, reply: bool, growing: bool) -> Split {
    if reply {
        if !s.contains("<") {
            return split_progress(s, growing);
        }
        return split_progress(&visible_reply(s, growing), growing);
    }
    if !s.contains("<<<") {
        return split_progress(s, false);
    }
    split_progress(&split_reply_body(s), false)
}

pub fn turn_display(t: &Turn, growing: bool) -> TurnDisplay {
    let mut notes = Vec::new();
    if !narration_on(t) {
        return TurnDisplay {
            body: visible_reply(&t.reply, growing),
            notes,
            live: None,
            last: None,
            reply_progress: Vec::new(),
        };
    }
    let mut split = split_content(&t.reply, true, growing);
    let raw = trim(&t.reply);
    let ids = question_ids(t);
    let mut folded = HashSet::new();
    let mut at = t.activity.len();
    for i in 0..t.activity.len() {
        let a = &t.activity[i];
        if a.kind == "note" {
            at = i;
            if folds_with_ids(t, i, &ids) {
                folded.insert(a.id.as_str());
            }
        }
    }
    for a in &t.activity {
        if a.kind != "note" || a.progress_only || folded.contains(a.id.as_str()) {
            continue;
        }
        let source = note_text(a);
        if !a.truncated && trim(source) == raw {
            continue;
        }
        let note = split_content(source, false, false);
        if trim(&note.body).is_empty() {
            continue;
        }
        notes.push(Note {
            id: a.id.clone(),
            text: note.body,
            truncated: a.truncated,
        });
    }
    let mut same = false;
    let mut fold = false;
    if at < t.activity.len() {
        let a = &t.activity[at];
        same = !a.truncated && trim(note_text(a)) == raw;
        fold = folded.contains(a.id.as_str());
    }
    let hidden = (growing || t.status != "completed") && same && fold;
    if hidden {
        split.body = String::new();
    }
    let mut live = None;
    let mut last = None;
    let empty = trim(&split.body).is_empty();
    if growing && (split.ends_with_progress || empty) {
        live = if split.ends_with_progress && !split.progress.is_empty() {
            latest(&split)
        } else {
            recent(t, at, fold, true)
        };
    }
    if !growing && empty && notes.is_empty() {
        last = if (!hidden || split.ends_with_progress) && !split.progress.is_empty() {
            latest(&split)
        } else {
            recent(t, at, fold, false)
        };
    }
    if same {
        split.progress = Vec::new();
    }
    TurnDisplay {
        body: split.body,
        notes,
        live,
        last,
        reply_progress: split.progress,
    }
}

pub fn display_text(view: &TurnDisplay) -> String {
    let mut out = String::new();
    for n in &view.notes {
        if !trim(&n.text).is_empty() {
            if !out.is_empty() {
                out.push_str("\n\n");
            }
            out.push_str(&n.text);
        }
    }
    if !trim(&view.body).is_empty() {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(&view.body);
    }
    if out.is_empty() {
        if let Some(last) = &view.last {
            out.push_str(last);
        }
    }
    out
}
