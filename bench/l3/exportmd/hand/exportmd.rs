// LMAP-Z hand Rust: src/logic/reply-blocks.ts at Lair 657ef63e (whole file), with the fixed input copied from
// src/shared/reply-blocks.ts (NEXT_DELIM, REPORT_DELIM, MEMORY_DELIM, REPORT_HEADINGS ko + en) and
// src/shared/common-memory.ts (CANDIDATE_LINE behind hasCandidatePrefix). Same shape as root.pruv: UTF-8 bytes read as
// i64, i64 offsets, lines as flat (lo, hi) pairs, marks as flat (line, delimiter) pairs, every regex as a byte loop.
// Delimiter ids: 1 NEXT, 2 REPORT, 3 MEMORY (0 none). Report fields: 0 verified, 1 unverified, 2 remaining.
// Port rules (README known differences): KD-1 `\s`, trim() and trimEnd() are ASCII (TS: Unicode white space);
// KD-2 a 200-unit report cut that would split a surrogate pair cuts before the pair (TS keeps the high half).
#![allow(dead_code)]

const MAX_TEXT: i64 = 1073741824;

macro_rules! b {
    ($t:expr, $k:expr) => {
        $t.as_bytes()[($k) as usize] as i64
    };
}
macro_rules! sub {
    ($t:expr, $lo:expr, $hi:expr) => {
        &$t[($lo) as usize..($hi) as usize]
    };
}

pub struct Scan {
    pub marks: Vec<i64>,
    pub fenced: bool,
}

pub struct Chips {
    pub end: i64,
    pub items: Vec<String>,
}

// Flat like root.pruv (a Pruv record cannot hold an Option of a record or a record with collections).
pub struct ReportRead {
    pub end: i64,
    pub verified: Vec<String>,
    pub unverified: Vec<String>,
    pub remaining: Vec<String>,
    pub present: bool,
    pub keep: Vec<i64>,
}

pub struct Split {
    pub body: String,
    pub suggestions: Vec<String>,
    pub has_report: bool,
    pub verified: Vec<String>,
    pub unverified: Vec<String>,
    pub remaining: Vec<String>,
    pub memory: Vec<String>,
}

// ------------------------------------------------------------------ bytes
// `\s` and trim() in the port: tab, LF, VT, FF, CR, space (KD-1).
fn is_space(c: i64) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

// `\w` without the u flag: [A-Za-z0-9_].
fn is_word(c: i64) -> bool {
    (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95
}

// `/i` without the u flag folds ASCII letters only.
fn lower(c: i64) -> i64 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    c
}

// UTF-8 length of the char whose lead byte is c.
fn char_len(c: i64) -> i64 {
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

// UTF-16 units of t[lo..hi] (`length` in TS): one per char, two for a 4-byte char.
fn units(t: &str, lo: i64, hi: i64) -> i64 {
    let mut n: i64 = 0;
    let mut i = lo;
    while i < hi {
        let c = b!(t, i);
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

fn trim_lo(t: &str, lo: i64, hi: i64) -> i64 {
    let mut p = lo;
    while p < hi && is_space(b!(t, p)) {
        p += 1;
    }
    p
}

fn trim_hi(t: &str, lo: i64, hi: i64) -> i64 {
    let mut p = hi;
    while p > lo && is_space(b!(t, p - 1)) {
        p -= 1;
    }
    p
}

// t[p..] starts with lit inside hi.
fn eq_at(t: &str, p: i64, hi: i64, lit: &str) -> bool {
    let n = lit.len() as i64;
    if p < 0 || p + n > hi {
        return false;
    }
    let mut k: i64 = 0;
    while k < n {
        if b!(t, p + k) != b!(lit, k) {
            return false;
        }
        k += 1;
    }
    true
}

// Same, ASCII case-insensitive (lit is lower case).
fn eq_at_ci(t: &str, p: i64, hi: i64, lit: &str) -> bool {
    let n = lit.len() as i64;
    if p < 0 || p + n > hi {
        return false;
    }
    let mut k: i64 = 0;
    while k < n {
        if lower(b!(t, p + k)) != b!(lit, k) {
            return false;
        }
        k += 1;
    }
    true
}

// t[lo..hi] is a prefix of s (`s.startsWith(t[lo..hi])`).
fn is_prefix_of(t: &str, lo: i64, hi: i64, s: &str) -> bool {
    if hi - lo > s.len() as i64 {
        return false;
    }
    let mut k: i64 = 0;
    while lo + k < hi {
        if b!(t, lo + k) != b!(s, k) {
            return false;
        }
        k += 1;
    }
    true
}

fn has_byte(t: &str, lo: i64, hi: i64, c: i64) -> bool {
    let mut p = lo;
    while p < hi {
        if b!(t, p) == c {
            return true;
        }
        p += 1;
    }
    false
}

// out + t[lo..hi]
fn push_sub(out: &mut String, t: &str, lo: i64, hi: i64) {
    out.push_str(sub!(t, lo, hi));
}

// s + a
fn append(s: &mut String, a: &str) {
    s.push_str(a);
}

// t[lo..hi] as a new String
fn sub_string(t: &str, lo: i64, hi: i64) -> String {
    let mut out = String::with_capacity((hi - lo) as usize);
    push_sub(&mut out, t, lo, hi);
    out
}

// text.split(/\r?\n/): (lo, hi) per line, a CR right before LF left out.
fn line_bounds(t: &str) -> Vec<i64> {
    let n = t.len() as i64;
    let mut v: Vec<i64> = Vec::new();
    let mut lo: i64 = 0;
    let mut i: i64 = 0;
    while i < n {
        if b!(t, i) == 10 {
            let mut hi = i;
            if hi > lo && b!(t, hi - 1) == 13 {
                hi -= 1;
            }
            v.push(lo);
            v.push(hi);
            lo = i + 1;
        }
        i += 1;
    }
    v.push(lo);
    v.push(n);
    v
}

// lines[from..to].join('\n').trimEnd(), lines with keep[k] != 0 only (keep empty = all).
fn join_lines(t: &str, lines: &[i64], from: i64, to: i64, keep: &[i64]) -> String {
    let mut last: i64 = -1;
    let mut k = from;
    while k < to {
        let lo = lines[(2 * k) as usize];
        let hi = lines[(2 * k + 1) as usize];
        if (keep.is_empty() || keep[k as usize] != 0) && trim_hi(t, lo, hi) > lo {
            last = k;
        }
        k += 1;
    }
    let mut out = String::with_capacity(t.len());
    let mut first = true;
    k = from;
    while k <= last {
        if keep.is_empty() || keep[k as usize] != 0 {
            let lo = lines[(2 * k) as usize];
            let mut hi = lines[(2 * k + 1) as usize];
            if k == last {
                hi = trim_hi(t, lo, hi);
            }
            if !first {
                append(&mut out, "\n");
            }
            push_sub(&mut out, t, lo, hi);
            first = false;
        }
        k += 1;
    }
    out
}

// ------------------------------------------------------------------ delimiters (NEXT_DELIM, REPORT_DELIM, MEMORY_DELIM)
fn delim_text(id: i64) -> &'static str {
    if id == 1 {
        return "<<<LAIR_NEXT>>>";
    }
    if id == 2 {
        return "<<<LAIR_REPORT>>>";
    }
    "<<<LAIR_MEMORY>>>"
}

// d.slice(3, -3)
fn delim_name(id: i64) -> &'static str {
    if id == 1 {
        return "LAIR_NEXT";
    }
    if id == 2 {
        return "LAIR_REPORT";
    }
    "LAIR_MEMORY"
}

// JUNK = (?:[^\w\s<`]|<(?!<)){0,4}: up to 4 UTF-16 units of junk. Greedy and never ambiguous, because a junk unit is
// never the `<<` that has to follow it.
fn junk_end(t: &str, lo: i64, hi: i64) -> i64 {
    let mut p = lo;
    let mut n: i64 = 0;
    while p < hi {
        let c = b!(t, p);
        let mut w: i64 = 1;
        if c >= 240 {
            w = 2;
        }
        if n + w > 4 {
            return p;
        }
        if c == 60 {
            if p + 1 < hi && b!(t, p + 1) == 60 {
                return p;
            }
        } else if is_word(c) || is_space(c) || c == 96 {
            return p;
        }
        n += w;
        p += char_len(c);
        if p > hi {
            return hi;
        }
    }
    p
}

// DELIM_LINE = ^JUNK<{3,}\s*(\w+)\s*>*$ on the trimmed line, then the name must be one of the three.
fn delimiter_of(t: &str, lo: i64, hi: i64) -> i64 {
    let mut p = junk_end(t, lo, hi);
    let s = p;
    while p < hi && b!(t, p) == 60 {
        p += 1;
    }
    if p - s < 3 {
        return 0;
    }
    p = trim_lo(t, p, hi);
    let ns = p;
    while p < hi && is_word(b!(t, p)) {
        p += 1;
    }
    let ne = p;
    if ne == ns {
        return 0;
    }
    p = trim_lo(t, p, hi);
    while p < hi && b!(t, p) == 62 {
        p += 1;
    }
    if p != hi {
        return 0;
    }
    let mut id: i64 = 1;
    while id <= 3 {
        let name = delim_name(id);
        if ne - ns == name.len() as i64 && eq_at(t, ns, ne, name) {
            return id;
        }
        id += 1;
    }
    0
}

// A delimiter's start, or DELIM_PART = ^JUNK<{3,}\s*(\w*)$ with a name that starts with the word part.
fn is_delimiter_prefix(t: &str, lo: i64, hi: i64) -> bool {
    let mut id: i64 = 1;
    while id <= 3 {
        if is_prefix_of(t, lo, hi, delim_text(id)) {
            return true;
        }
        id += 1;
    }
    let mut p = junk_end(t, lo, hi);
    let s = p;
    while p < hi && b!(t, p) == 60 {
        p += 1;
    }
    if p - s < 3 {
        return false;
    }
    p = trim_lo(t, p, hi);
    let ns = p;
    while p < hi && is_word(b!(t, p)) {
        p += 1;
    }
    if p != hi {
        return false;
    }
    id = 1;
    while id <= 3 {
        if is_prefix_of(t, ns, p, delim_name(id)) {
            return true;
        }
        id += 1;
    }
    false
}

// /^(`{3,}|~{3,})/ on the trimmed line: the run length, 0 when it is not a fence.
fn fence_run(t: &str, lo: i64, hi: i64) -> i64 {
    if lo >= hi {
        return 0;
    }
    let c = b!(t, lo);
    if c != 96 && c != 126 {
        return 0;
    }
    let mut p = lo;
    while p < hi && b!(t, p) == c {
        p += 1;
    }
    if p - lo < 3 {
        return 0;
    }
    p - lo
}

// Delimiter lines outside code fences, and whether a fence is still open at the end.
fn scan(t: &str, lines: &[i64]) -> Scan {
    let n = (lines.len() / 2) as i64;
    let mut marks: Vec<i64> = Vec::new();
    let mut fence_c: i64 = 0;
    let mut fence_n: i64 = 0;
    let mut k: i64 = 0;
    while k < n {
        let lo = trim_lo(t, lines[(2 * k) as usize], lines[(2 * k + 1) as usize]);
        let hi = trim_hi(t, lo, lines[(2 * k + 1) as usize]);
        let r = fence_run(t, lo, hi);
        if r > 0 {
            if fence_n == 0 {
                fence_c = b!(t, lo);
                fence_n = r;
            } else if b!(t, lo) == fence_c && r >= fence_n && lo + r == hi {
                fence_n = 0;
            }
        } else if fence_n == 0 {
            let d = delimiter_of(t, lo, hi);
            if d > 0 {
                marks.push(k);
                marks.push(d);
            }
        }
        k += 1;
    }
    Scan { marks, fenced: fence_n > 0 }
}

// ------------------------------------------------------------------ visibleReply
// PLAN_MARKS.includes(trimmed)
fn is_plan_mark(t: &str, lo: i64, hi: i64) -> bool {
    (hi - lo == 6 && eq_at(t, lo, hi, "<plan>")) || (hi - lo == 7 && eq_at(t, lo, hi, "</plan>"))
}

// trimmed.length > 1 && PLAN_MARKS.some(mark => mark.startsWith(trimmed)) (a prefix of an ASCII mark is ASCII, so
// bytes count as units here)
fn is_plan_prefix(t: &str, lo: i64, hi: i64) -> bool {
    hi - lo > 1 && (is_prefix_of(t, lo, hi, "<plan>") || is_prefix_of(t, lo, hi, "</plan>"))
}

fn without_plan_marks(t: &str, streaming: bool) -> String {
    if !has_byte(t, 0, t.len() as i64, 60) {
        return sub_string(t, 0, t.len() as i64);
    }
    let lines = line_bounds(t);
    let n = (lines.len() / 2) as i64;
    let mut out = String::with_capacity(t.len());
    let mut changed = false;
    let mut first = true;
    let mut fence_c: i64 = 0;
    let mut fence_n: i64 = 0;
    let mut k: i64 = 0;
    while k < n {
        let lo = lines[(2 * k) as usize];
        let hi = lines[(2 * k + 1) as usize];
        let tl = trim_lo(t, lo, hi);
        let th = trim_hi(t, tl, hi);
        let r = fence_run(t, tl, th);
        let mut keep = true;
        if r > 0 {
            if fence_n == 0 {
                fence_c = b!(t, tl);
                fence_n = r;
            } else if b!(t, tl) == fence_c && r >= fence_n && tl + r == th {
                fence_n = 0;
            }
        } else if fence_n == 0 && (is_plan_mark(t, tl, th) || (streaming && k == n - 1 && is_plan_prefix(t, tl, th))) {
            changed = true;
            keep = false;
        }
        if keep {
            if !first {
                append(&mut out, "\n");
            }
            push_sub(&mut out, t, lo, hi);
            first = false;
        }
        k += 1;
    }
    if changed {
        return out;
    }
    sub_string(t, 0, t.len() as i64)
}

fn visible_blocks(t: &str, streaming: bool) -> String {
    let lines = line_bounds(t);
    let n = (lines.len() / 2) as i64;
    let sc = scan(t, &lines);
    if !sc.marks.is_empty() {
        return join_lines(t, &lines, 0, sc.marks[0], &[]);
    }
    let lo = trim_lo(t, lines[(2 * n - 2) as usize], lines[(2 * n - 1) as usize]);
    let hi = trim_hi(t, lo, lines[(2 * n - 1) as usize]);
    if streaming && !sc.fenced && hi > lo && is_delimiter_prefix(t, lo, hi) {
        return join_lines(t, &lines, 0, n - 1, &[]);
    }
    sub_string(t, 0, t.len() as i64)
}

pub fn visible_reply(t: &str, streaming: bool) -> String {
    let shown = visible_blocks(t, streaming);
    if shown.len() as i64 > MAX_TEXT {
        return shown;
    }
    without_plan_marks(&shown, streaming)
}

// ------------------------------------------------------------------ chip block
// One of [-*•·▪◦] at p: its byte length, else 0.
fn bullet_len(t: &str, p: i64, hi: i64) -> i64 {
    if p >= hi {
        return 0;
    }
    let c = b!(t, p);
    if c == 45 || c == 42 {
        return 1;
    }
    if eq_at(t, p, hi, "•") || eq_at(t, p, hi, "▪") || eq_at(t, p, hi, "◦") {
        return 3;
    }
    if eq_at(t, p, hi, "·") {
        return 2;
    }
    0
}

// \d+[.)]\s+ at p: its end, else p.
fn number_end(t: &str, p: i64, hi: i64) -> i64 {
    let mut q = p;
    while q < hi && b!(t, q) >= 48 && b!(t, q) <= 57 {
        q += 1;
    }
    if q == p || q >= hi || (b!(t, q) != 46 && b!(t, q) != 41) {
        return p;
    }
    q += 1;
    if q >= hi || !is_space(b!(t, q)) {
        return p;
    }
    trim_lo(t, q, hi)
}

// /^(?:[-*•·▪◦]+\s*|\d+[.)]\s+)/
fn chip_bullet_end(t: &str, lo: i64, hi: i64) -> i64 {
    let mut p = lo;
    let mut w = bullet_len(t, p, hi);
    if w > 0 {
        while w > 0 {
            p += w;
            w = bullet_len(t, p, hi);
        }
        return trim_lo(t, p, hi);
    }
    number_end(t, lo, hi)
}

// ^["'“‘「『]: its byte length, else 0.
fn open_quote_len(t: &str, lo: i64, hi: i64) -> i64 {
    if lo >= hi {
        return 0;
    }
    if b!(t, lo) == 34 || b!(t, lo) == 39 {
        return 1;
    }
    if eq_at(t, lo, hi, "“") || eq_at(t, lo, hi, "‘") || eq_at(t, lo, hi, "「") || eq_at(t, lo, hi, "『") {
        return 3;
    }
    0
}

// ["'”’」』]$: its byte length, else 0.
fn close_quote_len(t: &str, lo: i64, hi: i64) -> i64 {
    if lo >= hi {
        return 0;
    }
    if b!(t, hi - 1) == 34 || b!(t, hi - 1) == 39 {
        return 1;
    }
    let p = hi - 3;
    if p >= lo && (eq_at(t, p, hi, "”") || eq_at(t, p, hi, "’") || eq_at(t, p, hi, "」") || eq_at(t, p, hi, "』")) {
        return 3;
    }
    0
}

// /^#{1,6}\s/
fn is_heading(t: &str, lo: i64, hi: i64) -> bool {
    let mut p = lo;
    while p < hi && b!(t, p) == 35 {
        p += 1;
    }
    p > lo && p - lo <= 6 && p < hi && is_space(b!(t, p))
}

// <\/?br\s*\/?> (case-insensitive) at p: its end, else -1.
fn br_end(t: &str, p: i64, hi: i64) -> i64 {
    let mut q = p + 1;
    if q < hi && b!(t, q) == 47 {
        q += 1;
    }
    if q + 1 >= hi || lower(b!(t, q)) != 98 || lower(b!(t, q + 1)) != 114 {
        return -1;
    }
    q = trim_lo(t, q + 2, hi);
    if q < hi && b!(t, q) == 47 {
        q += 1;
    }
    if q < hi && b!(t, q) == 62 {
        return q + 1;
    }
    -1
}

// original.replace(/<\/?br\s*\/?>/gi, ' ')
fn without_br(t: &str, lo: i64, hi: i64) -> String {
    let mut out = String::with_capacity((hi - lo) as usize);
    let mut s = lo;
    let mut p = lo;
    while p < hi {
        if b!(t, p) == 60 {
            let e = br_end(t, p, hi);
            if e > 0 {
                push_sub(&mut out, t, s, p);
                append(&mut out, " ");
                p = e;
                s = e;
                continue;
            }
        }
        p += 1;
    }
    push_sub(&mut out, t, s, hi);
    out
}

// a == t[lo..hi]
fn same_text(a: &str, t: &str, lo: i64, hi: i64) -> bool {
    a.len() as i64 == hi - lo && is_prefix_of(t, lo, hi, a)
}

fn has_item(items: &[String], t: &str, lo: i64, hi: i64) -> bool {
    let mut k: usize = 0;
    while k < items.len() {
        if same_text(&items[k], t, lo, hi) {
            return true;
        }
        k += 1;
    }
    false
}

fn chip_block(t: &str, lines: &[i64], from: i64, to: i64) -> Chips {
    let mut items: Vec<String> = Vec::new();
    let mut end = from;
    let mut k = from;
    let mut bulleted = false;
    let mut gap = false;
    let mut count = 0;
    while k < to {
        let lo = trim_lo(t, lines[(2 * k) as usize], lines[(2 * k + 1) as usize]);
        let hi = trim_hi(t, lo, lines[(2 * k + 1) as usize]);
        if lo == hi {
            if !items.is_empty() {
                if !bulleted || count >= 3 {
                    break;
                }
                gap = true;
            }
            k += 1;
            continue;
        }
        if gap && chip_bullet_end(t, lo, hi) == lo {
            break;
        }
        gap = false;
        let raw = without_br(t, lo, hi);
        if raw.len() as i64 > MAX_TEXT {
            break;
        }
        let rn = raw.len() as i64;
        let rl = trim_lo(&raw, 0, rn);
        let rh = trim_hi(&raw, rl, rn);
        if rl == rh {
            if !items.is_empty() {
                end = k + 1;
            }
            k += 1;
            continue;
        }
        let p = chip_bullet_end(&raw, rl, rh);
        if items.is_empty() {
            bulleted = p > rl;
        }
        let mut ql = p + open_quote_len(&raw, p, rh);
        let mut qh = rh;
        let c = close_quote_len(&raw, p, rh);
        if c > 0 && rh - c >= ql {
            qh = rh - c;
        }
        ql = trim_lo(&raw, ql, qh);
        qh = trim_hi(&raw, ql, qh);
        if ql == qh || units(&raw, ql, qh) > 60 || has_byte(&raw, ql, qh, 96) || is_heading(&raw, ql, qh) {
            break;
        }
        count += 1;
        if !has_item(&items, &raw, ql, qh) {
            items.push(sub_string(&raw, ql, qh));
        }
        end = k + 1;
        k += 1;
    }
    items.truncate(3);
    Chips { end, items }
}

// ------------------------------------------------------------------ report block (REPORT_HEADINGS ko + en)
// Label k (0..5: ko verified, unverified, remaining, en verified, unverified, remaining) has label_words(k) words.
fn label_words(k: i64) -> i64 {
    if k == 1 {
        return 3;
    }
    if k == 2 || k == 4 {
        return 2;
    }
    1
}

// Word w of label k. English words are lower case (the label regex has the i flag).
fn label_word(k: i64, w: i64) -> &'static str {
    if k == 0 && w == 0 {
        return "확인함";
    }
    if k == 1 && w == 0 {
        return "확인";
    }
    if k == 1 && w == 1 {
        return "못";
    }
    if k == 1 && w == 2 {
        return "함";
    }
    if k == 2 && w == 0 {
        return "남은";
    }
    if k == 2 && w == 1 {
        return "일";
    }
    if k == 3 && w == 0 {
        return "verified";
    }
    if k == 4 && w == 0 {
        return "not";
    }
    if k == 4 && w == 1 {
        return "verified";
    }
    "remaining"
}

// (?:\*\*|__)? at p
fn bold_end(t: &str, p: i64, hi: i64) -> i64 {
    if eq_at(t, p, hi, "**") || eq_at(t, p, hi, "__") {
        return p + 2;
    }
    p
}

// [:：] at p: its end, else -1.
fn colon_end(t: &str, p: i64, hi: i64) -> i64 {
    if p < hi && b!(t, p) == 58 {
        return p + 1;
    }
    if eq_at(t, p, hi, "：") {
        return p + 3;
    }
    -1
}

// label(word) = ^(?:\*\*|__)?\s*W1\s*W2..\s*(?:\*\*|__)?\s*[:：]\s*(?:\*\*|__)?\s* (i): the match end, else -1.
fn label_end(t: &str, lo: i64, hi: i64, k: i64) -> i64 {
    let mut p = trim_lo(t, bold_end(t, lo, hi), hi);
    let mut w: i64 = 0;
    let nw = label_words(k);
    while w < nw {
        let word = label_word(k, w);
        if w > 0 {
            p = trim_lo(t, p, hi);
        }
        if !eq_at_ci(t, p, hi, word) {
            return -1;
        }
        p += word.len() as i64;
        w += 1;
    }
    p = trim_lo(t, bold_end(t, trim_lo(t, p, hi), hi), hi);
    p = colon_end(t, p, hi);
    if p < 0 {
        return -1;
    }
    trim_lo(t, bold_end(t, trim_lo(t, p, hi), hi), hi)
}

// /^(?:[-*•·▪◦]\s+|\d+[.)]\s+)/
fn report_bullet_end(t: &str, lo: i64, hi: i64) -> i64 {
    let w = bullet_len(t, lo, hi);
    if w > 0 {
        if lo + w < hi && is_space(b!(t, lo + w)) {
            return trim_lo(t, lo + w, hi);
        }
        return lo;
    }
    number_end(t, lo, hi)
}

// `.` stops at a line terminator: CR, U+2028, U+2029 (LF never reaches a line).
fn is_terminator(t: &str, p: i64, hi: i64) -> bool {
    // U+2028 / U+2029 = E2 80 A8 / E2 80 A9
    b!(t, p) == 13 || (p + 2 < hi && b!(t, p) == 226 && b!(t, p + 1) == 128 && (b!(t, p + 2) == 168 || b!(t, p + 2) == 169))
}

// .replace(/\*\*(.+?)\*\*/g, '$1')
fn unbold(t: &str, lo: i64, hi: i64) -> String {
    let mut out = String::with_capacity((hi - lo) as usize);
    let mut s = lo;
    let mut p = lo;
    while p + 1 < hi {
        if b!(t, p) == 42 && b!(t, p + 1) == 42 {
            let mut q = p + 2;
            let mut e: i64 = -1;
            while q < hi {
                if q > p + 2 && q + 1 < hi && b!(t, q) == 42 && b!(t, q + 1) == 42 {
                    e = q;
                    break;
                }
                if is_terminator(t, q, hi) {
                    break;
                }
                q += 1;
            }
            if e >= 0 {
                push_sub(&mut out, t, s, p);
                push_sub(&mut out, t, p + 2, e);
                p = e + 2;
                s = p;
                continue;
            }
        }
        p += 1;
    }
    push_sub(&mut out, t, s, hi);
    out
}

// .replace(/`([^`]+)`/g, '$1')
fn uncode(t: &str) -> String {
    let n = t.len() as i64;
    let mut out = String::with_capacity(t.len());
    let mut s: i64 = 0;
    let mut p: i64 = 0;
    while p < n {
        if b!(t, p) == 96 {
            let mut q = p + 1;
            while q < n && b!(t, q) != 96 {
                q += 1;
            }
            if q == n {
                break;
            }
            if q > p + 1 {
                push_sub(&mut out, t, s, p);
                push_sub(&mut out, t, p + 1, q);
                p = q + 1;
                s = p;
                continue;
            }
        }
        p += 1;
    }
    push_sub(&mut out, t, s, n);
    out
}

// content.length > 200 ? `${content.slice(0, 200)}…` : content, on UTF-16 units (KD-2 at a split pair).
fn cut_200(t: &str, lo: i64, hi: i64) -> String {
    if units(t, lo, hi) <= 200 {
        return sub_string(t, lo, hi);
    }
    let mut p = lo;
    let mut n: i64 = 0;
    while p < hi {
        let c = b!(t, p);
        let mut w: i64 = 1;
        if c >= 240 {
            w = 2;
        }
        if n + w > 200 {
            break;
        }
        n += w;
        p += char_len(c);
        if p > hi {
            p = hi;
        }
    }
    let mut out = String::with_capacity((p - lo + 3) as usize);
    push_sub(&mut out, t, lo, p);
    append(&mut out, "…");
    out
}

fn report_block(t: &str, lines: &[i64], from: i64, to: i64) -> ReportRead {
    let mut verified: Vec<String> = Vec::new();
    let mut unverified: Vec<String> = Vec::new();
    let mut remaining: Vec<String> = Vec::new();
    let mut current: i64 = -1;
    let mut end = from;
    let mut lead: Vec<i64> = Vec::new();
    let mut k = from;
    while k < to {
        let lo = trim_lo(t, lines[(2 * k) as usize], lines[(2 * k + 1) as usize]);
        let hi = trim_hi(t, lo, lines[(2 * k + 1) as usize]);
        if lo == hi {
            k += 1;
            continue;
        }
        let p = report_bullet_end(t, lo, hi);
        let mut found: i64 = -1;
        let mut cs = p;
        let mut j: i64 = 0;
        while j < 6 {
            let e = label_end(t, p, hi, j);
            if e >= 0 {
                found = j;
                cs = e;
                break;
            }
            j += 1;
        }
        if found < 0 && current < 0 && lead.len() < 2 && units(t, lo, hi) <= 120 {
            lead.push(k);
            k += 1;
            continue;
        }
        if found < 0 && (current < 0 || p == lo) {
            break;
        }
        if found >= 0 {
            current = found % 3;
        }
        end = k + 1;
        let plain = unbold(t, cs, hi);
        if plain.len() as i64 > MAX_TEXT {
            break;
        }
        let content = uncode(&plain);
        if content.len() as i64 > MAX_TEXT {
            break;
        }
        let cn = content.len() as i64;
        let cl = trim_lo(&content, 0, cn);
        let ch = trim_hi(&content, cl, cn);
        if current >= 0 && ch > cl {
            if current == 0 && verified.len() < 6 {
                verified.push(cut_200(&content, cl, ch));
            } else if current == 1 && unverified.len() < 6 {
                unverified.push(cut_200(&content, cl, ch));
            } else if current == 2 && remaining.len() < 6 {
                remaining.push(cut_200(&content, cl, ch));
            }
        }
        k += 1;
    }
    let present = verified.len() + unverified.len() + remaining.len() > 0;
    if end == from {
        lead.truncate(0);
    }
    ReportRead { end, verified, unverified, remaining, present, keep: lead }
}

// ------------------------------------------------------------------ memory block (common-memory.ts CANDIDATE_LINE)
fn candidate_word(k: i64) -> &'static str {
    if k == 0 {
        return "전역";
    }
    if k == 1 {
        return "프로젝트";
    }
    if k == 2 {
        return "이 대화";
    }
    if k == 3 {
        return "대화";
    }
    if k == 4 {
        return "규칙";
    }
    if k == 5 {
        return "global";
    }
    if k == 6 {
        return "project";
    }
    if k == 7 {
        return "session";
    }
    if k == 8 {
        return "conversation";
    }
    "rules"
}

// CANDIDATE_LINE.test(line). Every part is greedy and never has to give back: the bullet needs white space after it
// (so `**` is the bold), the bracket matches iff a `]` follows the `~`, and `(.*)$` only needs no line terminator in
// the rest.
fn has_candidate_prefix(t: &str, lo: i64, hi: i64) -> bool {
    let mut p = trim_lo(t, lo, hi);
    let bw = candidate_bullet_len(t, p, hi);
    if bw > 0 && p + bw < hi && is_space(b!(t, p + bw)) {
        p = trim_lo(t, p + bw, hi);
    }
    p = trim_lo(t, bold_end(t, p, hi), hi);
    let mut k: i64 = 0;
    let mut e: i64 = -1;
    while k < 10 {
        let word = candidate_word(k);
        if eq_at_ci(t, p, hi, word) {
            e = p + word.len() as i64;
            break;
        }
        k += 1;
    }
    if e < 0 {
        return false;
    }
    p = trim_lo(t, e, hi);
    if p < hi && b!(t, p) == 91 {
        let q = trim_lo(t, p + 1, hi);
        if q < hi && b!(t, q) == 126 {
            let mut r = q + 1;
            while r < hi && b!(t, r) != 93 {
                r += 1;
            }
            if r < hi {
                p = trim_lo(t, r + 1, hi);
            }
        }
    }
    p = trim_lo(t, bold_end(t, p, hi), hi);
    p = colon_end(t, p, hi);
    if p < 0 {
        return false;
    }
    p = trim_lo(t, bold_end(t, trim_lo(t, p, hi), hi), hi);
    while p < hi {
        if is_terminator(t, p, hi) {
            return false;
        }
        p += 1;
    }
    true
}

// [-*•·] (the candidate bullet has no ▪ ◦)
fn candidate_bullet_len(t: &str, p: i64, hi: i64) -> i64 {
    if p >= hi {
        return 0;
    }
    if b!(t, p) == 45 || b!(t, p) == 42 {
        return 1;
    }
    if eq_at(t, p, hi, "•") {
        return 3;
    }
    if eq_at(t, p, hi, "·") {
        return 2;
    }
    0
}

fn memory_block(t: &str, lines: &[i64], from: i64, to: i64) -> Chips {
    let mut items: Vec<String> = Vec::new();
    let mut end = from;
    let mut k = from;
    while k < to {
        let lo = lines[(2 * k) as usize];
        let hi = lines[(2 * k + 1) as usize];
        if trim_hi(t, lo, hi) == lo {
            if end > from {
                break;
            }
            k += 1;
            continue;
        }
        if has_candidate_prefix(t, lo, hi) {
            end = k + 1;
            items.push(sub_string(t, lo, hi));
        } else if end > from && has_text(t, lo, hi, "LAIR_MEMORY") {
            end = k + 1;
        } else {
            break;
        }
        k += 1;
    }
    Chips { end, items }
}

// t[lo..hi].includes(lit)
fn has_text(t: &str, lo: i64, hi: i64, lit: &str) -> bool {
    let mut p = lo;
    while p + lit.len() as i64 <= hi {
        if eq_at(t, p, hi, lit) {
            return true;
        }
        p += 1;
    }
    false
}

// ------------------------------------------------------------------ splitReply
// The line after mark i, and the next mark's line (or the line count).
fn block_to(marks: &[i64], i: i64, n: i64) -> i64 {
    if 2 * i + 2 < marks.len() as i64 {
        return marks[(2 * i + 2) as usize];
    }
    n
}

fn split_reply(t: &str) -> Split {
    let lines = line_bounds(t);
    let sc = scan(t, &lines);
    let marks = sc.marks;
    if marks.is_empty() {
        return Split {
            body: sub_string(t, 0, t.len() as i64),
            suggestions: Vec::new(),
            has_report: false,
            verified: Vec::new(),
            unverified: Vec::new(),
            remaining: Vec::new(),
            memory: Vec::new(),
        };
    }
    split_marked(t, &lines, &marks)
}

// k is one of v's entries
fn listed(v: &[i64], k: i64) -> bool {
    let mut j: usize = 0;
    while j < v.len() {
        if v[j] == k {
            return true;
        }
        j += 1;
    }
    false
}

// splitReply after the scan, one pass over the marks: each block sets its field (the last block of a kind wins) and
// keep gets 0 for the delimiter line and the block's lines (a report's lead lines stay), 1 for the rest.
// Blocks never overlap, so this is the TS order (chips, reports + kept lead lines, memory) in one pass.
fn split_marked(t: &str, lines: &[i64], marks: &[i64]) -> Split {
    let n = (lines.len() / 2) as i64;
    let nm = (marks.len() / 2) as i64;
    let mut keep: Vec<i64> = Vec::new();
    keep.reserve(n as usize);
    let mut suggestions: Vec<String> = Vec::new();
    let mut has_report = false;
    let mut verified: Vec<String> = Vec::new();
    let mut unverified: Vec<String> = Vec::new();
    let mut remaining: Vec<String> = Vec::new();
    let mut memory: Vec<String> = Vec::new();
    let mut i: i64 = 0;
    while i < nm {
        let m = marks[(2 * i) as usize];
        let d = marks[(2 * i + 1) as usize];
        let to = block_to(marks, i, n);
        while (keep.len() as i64) < m {
            keep.push(1);
        }
        keep.push(0);
        let from = m + 1;
        let mut end = from;
        let mut lead: Vec<i64> = Vec::new();
        if d == 1 {
            let c = chip_block(t, lines, from, to);
            end = c.end;
            suggestions = c.items;
        } else if d == 2 {
            let r = report_block(t, lines, from, to);
            end = r.end;
            has_report = r.present;
            lead = r.keep;
            verified = r.verified;
            unverified = r.unverified;
            remaining = r.remaining;
        } else {
            let c = memory_block(t, lines, from, to);
            end = c.end;
            memory = c.items;
        }
        let mut k = from;
        while k < end {
            if listed(&lead, k) {
                keep.push(1);
            } else {
                keep.push(0);
            }
            k += 1;
        }
        i += 1;
    }
    while (keep.len() as i64) < n {
        keep.push(1);
    }
    Split { body: join_lines(t, lines, 0, n, &keep), suggestions, has_report, verified, unverified, remaining, memory }
}

// ------------------------------------------------------------------ ENTRIES
// visibleReply(text) with the default streaming = false.
const RETIRED: usize = 0;

pub fn retired_index(is_string: bool, value: &str) -> i64 {
    // the table holds the RetiredEngineId placeholder 'none' and the walk covers the first RETIRED (0) entries
    let names: [&str; 1] = ["none"];
    if !is_string {
        return -1;
    }
    let mut k = 0;
    while k < RETIRED {
        if value == names[k] {
            return k as i64;
        }
        k += 1;
    }
    -1
}

pub fn engine_label(k: i64) -> String {
    let labels: [&str; 10] = ["Codex", "Claude", "Antigravity", "Grok", "OpenCode", "Kiro", "Qwen Code", "Gemini CLI",
                              "GitHub Copilot", "Cursor"];
    String::from(labels[k as usize])
}

pub fn retired_label(name: &str, language: i64) -> String {
    let mut s = String::from(name);
    if language == 0 {
        s.push_str("(지원 끝)");
    } else {
        s.push_str(" (retired)");
    }
    s
}

pub fn origin_label(id: &str, language: i64) -> String {
    let names: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
    let mut k = 0;
    while k < 10 {
        if id == names[k] {
            return engine_label(k as i64);
        }
        k += 1;
    }
    let r = retired_index(true, id);
    if r >= 0 {
        // RETIRED_ENGINE_LABELS in RETIRED_ENGINE_IDS order (the placeholder 'none' -> '')
        let retired_labels: [&str; 1] = [""];
        return retired_label(retired_labels[r as usize], language);
    }
    if id == "lair" {
        if language == 0 {
            return String::from("운영 Lair");
        }
        return String::from("Lair (production)");
    }
    String::from(id)
}

// Session Markdown export.

fn push_export_text(out: &mut String, text: &str) {
    if out.len() + text.len() <= 8 * MAX_TEXT as usize {
        append(out, text);
    }
}
use std::fmt::Write;

struct Range { lo: usize, hi: usize }

fn label_question_pre() -> i64 {
    return 0;
}

fn label_question_mid() -> i64 {
    return 1;
}

fn label_question_post() -> i64 {
    return 2;
}

fn label_answer_declined() -> i64 {
    return 3;
}

fn label_answer_pending() -> i64 {
    return 4;
}

fn label_answer_ended() -> i64 {
    return 5;
}

fn label_kind_command() -> i64 {
    return 6;
}

fn label_kind_change() -> i64 {
    return 7;
}

fn label_approval_pending() -> i64 {
    return 8;
}

fn label_approval_accepted() -> i64 {
    return 9;
}

fn label_approval_declined() -> i64 {
    return 10;
}

fn label_approval_expired() -> i64 {
    return 11;
}

fn label_reply_pre() -> i64 {
    return 12;
}

fn label_reply_post() -> i64 {
    return 13;
}

fn label_turn_running() -> i64 {
    return 14;
}

fn label_turn_waiting() -> i64 {
    return 15;
}

fn label_turn_stopping() -> i64 {
    return 16;
}

fn label_turn_completed() -> i64 {
    return 17;
}

fn label_turn_failed() -> i64 {
    return 18;
}

fn label_turn_interrupted() -> i64 {
    return 19;
}

fn label_turn_unknown() -> i64 {
    return 20;
}

fn label_reason_interrupted() -> i64 {
    return 21;
}

fn label_reason_unknown() -> i64 {
    return 22;
}

fn label_reason_failed() -> i64 {
    return 23;
}

fn label_attachments() -> i64 {
    return 24;
}

fn label_attachment_copy() -> i64 {
    return 25;
}

fn label_steers() -> i64 {
    return 26;
}

fn label_approvals() -> i64 {
    return 27;
}

fn label_report() -> i64 {
    return 28;
}

fn label_changes() -> i64 {
    return 29;
}

fn label_results() -> i64 {
    return 30;
}

fn label_result_changed() -> i64 {
    return 31;
}

fn label_delegations() -> i64 {
    return 32;
}

fn label_memories() -> i64 {
    return 33;
}

fn label_report_verified() -> i64 {
    return 34;
}

fn label_report_unverified() -> i64 {
    return 35;
}

fn label_report_remaining() -> i64 {
    return 36;
}

fn label_change_added() -> i64 {
    return 37;
}

fn label_change_deleted() -> i64 {
    return 38;
}

fn label_change_renamed() -> i64 {
    return 39;
}

fn label_change_modified() -> i64 {
    return 40;
}

fn label_delegation_running() -> i64 {
    return 41;
}

fn label_delegation_completed() -> i64 {
    return 42;
}

fn label_delegation_failed() -> i64 {
    return 43;
}

fn label_delegation_timeout() -> i64 {
    return 44;
}

fn label_delegation_stopped() -> i64 {
    return 45;
}

fn label_delegation_interrupted() -> i64 {
    return 46;
}

fn label_delegation_unknown() -> i64 {
    return 47;
}

fn label_compaction_pre() -> i64 {
    return 48;
}

fn label_compaction_mid1() -> i64 {
    return 49;
}

fn label_compaction_mid2() -> i64 {
    return 50;
}

fn label_compaction_post() -> i64 {
    return 51;
}

fn label_trigger_auto() -> i64 {
    return 52;
}

fn label_trigger_manual() -> i64 {
    return 53;
}

fn label_untitled() -> i64 {
    return 54;
}

fn label_no_folder() -> i64 {
    return 55;
}

fn label_folder_pre() -> i64 {
    return 56;
}

fn label_folder_post() -> i64 {
    return 57;
}

fn label_included() -> i64 {
    return 58;
}

fn line_end(text: &str, start: usize, limit: usize) -> usize {
    let mut end = start;
    while end < limit && text.as_bytes()[end] != 10 {
        end = end + 1;
    }
    return end;
}

fn first_bounds(text: &str) -> Range {
    let mut start = 0usize;
    while start < text.len() {
        let end = line_end(text, start, text.len());
        let lo = trim_lo(text, start as i64, end as i64) as usize;
        if lo < end {
            return Range { lo: lo, hi: (trim_hi(text, lo as i64, end as i64) as usize) };
        }
        if end == text.len() {
            return Range { lo: end, hi: end };
        }
        start = end + 1;
    }
    return Range { lo: start, hi: start };
}

fn cut_units(text: &str, lo: usize, hi: usize, maximum: i64) -> usize {
    let mut end = lo;
    let mut count = 0i64;
    while end < hi {
        let byte = text.as_bytes()[end];
        let mut width = 1usize;
        let mut units = (1) as i64;
        if byte >= 240 {
            width = 4;
            units = 2;
        } else if byte >= 224 {
            width = 3;
        } else if byte >= 192 {
            width = 2;
        }
        if count + units > maximum || end + width > hi {
            return end;
        }
        count = count + units;
        end = end + width;
    }
    return end;
}

fn push_range(out: &mut String, text: &str, lo: usize, hi: usize) {
    if lo == hi { return; }
    if text.is_char_boundary(lo) && text.is_char_boundary(hi) && out.len() + hi - lo <= 8 * MAX_TEXT as usize {
        push_sub(out, text, lo as i64, hi as i64);
    }
}

fn push_first_line(out: &mut String, text: &str, maximum: i64) {
    let bounds = first_bounds(text);
    let start = bounds.lo;
    let mut end = cut_units(text, start, bounds.hi, maximum);
    if maximum < 0 {
        let shifted = (bounds.hi - start) as i64 + maximum;
        end = start;
        if shifted > 0 && text.len() <= MAX_TEXT as usize {
            end = cut_units(text, start, bounds.hi, units(text, start as i64, bounds.hi as i64) + maximum);
        }
    }
    push_range(out, text, start, end);
    if maximum < 0 || end < bounds.hi {
        push_export_text(out, "…");
    }
}

fn push_block(out: &mut String, text: &str) {
    if text.len() == 0 { return; }
    let end = trim_hi(text, 0 as i64, text.len() as i64) as usize;
    let mut start = 0usize;
    let mut odd = false;
    while start < end {
        let line = line_end(text, start, end);
        let lo = trim_lo(text, start as i64, line as i64) as usize;
        if line - lo >= 3 && ((text.as_bytes()[lo] == 96 && text.as_bytes()[lo+1] == 96 && text.as_bytes()[lo+2] == 96) ||
            (text.as_bytes()[lo] == 126 && text.as_bytes()[lo+1] == 126 && text.as_bytes()[lo+2] == 126)) {
            odd = !odd;
        }
        start = line;
        if line < end {
            start = line + 1;
        }
    }
    push_range(out, text, 0, end);
    if odd {
        push_export_text(out, "\n```");
    }
}

fn push_code_parts(out: &mut String, text: &str, lo: usize, hi: usize, ellipsis: bool) {
    let mut i = lo;
    let mut wide = false;
    while i < hi {
        if text.as_bytes()[i] == 96 {
            wide = true;
        }
        i = i + 1;
    }
    if wide {
        push_export_text(out, "`` ");
    } else {
        push_export_text(out, "`");
    }
    i = lo;
    let mut start = lo;
    while i < hi {
        if text.as_bytes()[i] == 10 {
            push_range(out, text, start, i);
            push_export_text(out, " ");
            start = i + 1;
        }
        i = i + 1;
    }
    push_range(out, text, start, hi);
    if ellipsis {
        push_export_text(out, "…");
    }
    if wide {
        push_export_text(out, " ``");
    } else {
        push_export_text(out, "`");
    }
}

fn push_code_span(out: &mut String, text: &str) {
    return push_code_parts(out, text, 0, text.len(), false);
}

fn push_command(out: &mut String, text: &str) {
    let bounds = first_bounds(text);
    let end = cut_units(text, bounds.lo, bounds.hi, 300);
    return push_code_parts(out, text, bounds.lo, end, end < bounds.hi);
}

pub fn first_line(text: &str, maximum: i64) -> String {
    if text.len() == 0 {
        if maximum < 0 { return String::from("…"); }
        return String::new();
    }
    let mut out = String::new();
    push_first_line(&mut out, text, maximum);
    out
}

pub fn block_text(text: &str) -> String {
    if text.len() == 1 && !is_space(text.as_bytes()[0] as i64) {
        return String::from(text);
    }
    let mut out = String::new();
    push_block(&mut out, text);
    out
}

pub fn code_span(text: &str) -> String {
    if text.len() == 0 { return String::from("``"); }
    let mut out = String::new();
    push_code_span(&mut out, text);
    out
}

pub fn reply_choice(status: i64, reply: &str) -> String {
    if reply.len() == 0 { return String::new(); }
    if reply.len() == 1 && 97 <= reply.as_bytes()[0] && reply.as_bytes()[0] <= 122 {
        return String::from(reply);
    }
    if status >= 0 && status <= 2 {
        return visible_reply(reply, true);
    }
    let split = split_reply(reply);
    return split.body;
}

fn mentioned(path: &str, change_paths: &[String]) -> bool {
    let mut i = 0usize;
    while i < change_paths.len() {
        if path == &change_paths[i] { return true; }
        i = i + 1;
    }
    return false;
}

pub fn unmentioned_results(result_paths: &[String], change_paths: &[String]) -> Vec<i64> {
    let mut indexes = Vec::new();
    let mut i = 0usize;
    while i < result_paths.len() {
        if !mentioned(&result_paths[i], change_paths) {
            indexes.push(i as i64);
        }
        i = i + 1;
    }
    return indexes;
}

fn push_engine(out: &mut String, engine: &str, language: i64) {
    let name = origin_label(engine, language);
    push_export_text(out, &name);
}

fn push_report(out: &mut String, items: &[String], label_text: &str) {
    let mut i = 0usize;
    while i < items.len() {
        push_export_text(out, "- ");
        push_export_text(out, label_text);
        push_export_text(out, ": ");
        push_first_line(out, &items[i], 1000);
        push_export_text(out, "\n");
        i = i + 1;
    }
}

fn turn_status_label(raw: &str) -> i64 {
    if raw == "running" { return label_turn_running() + 0; }
    if raw == "waiting-approval" { return label_turn_running() + 1; }
    if raw == "stopping" { return label_turn_running() + 2; }
    if raw == "completed" { return label_turn_running() + 3; }
    if raw == "failed" { return label_turn_running() + 4; }
    if raw == "interrupted" { return label_turn_running() + 5; }
    if raw == "unknown" { return label_turn_running() + 6; }
    return -1;
}

fn change_kind_label(raw: &str) -> i64 {
    if raw == "added" { return label_change_added() + 0; }
    if raw == "deleted" { return label_change_added() + 1; }
    if raw == "renamed" { return label_change_added() + 2; }
    if raw == "modified" { return label_change_added() + 3; }
    return -1;
}

fn push_heading(out: &mut String, request: &str, engine: &str, model: &str, language: i64) {
    push_export_text(out, request);
    if engine.len() > 0 {
        push_export_text(out, " · ");
        push_engine(out, engine, language);
        if model.len() > 0 {
            push_export_text(out, " ");
            push_export_text(out, model);
        }
    }
    push_export_text(out, "\n\n");
}

fn push_handoff(
    out: &mut String,
    has_handoff: bool,
    handoff_from: &[String],
    handoff_pre: &str,
    handoff_post: &str,
    language: i64,
) {
    if has_handoff {
        push_export_text(out, handoff_pre);
        let mut i_handoff_from = 0usize;
        while i_handoff_from < handoff_from.len() {
            if i_handoff_from > 0 { push_export_text(out, "·"); }
            push_engine(out, &handoff_from[i_handoff_from], language);
            i_handoff_from = i_handoff_from + 1;
        }
        push_export_text(out, handoff_post);
        push_export_text(out, "\n\n");
    }
}

fn push_prompt(out: &mut String, delivery: &str, prompt: &str, displayed_prompt: &str) {
    if delivery.len() > 0 {
        push_export_text(out, delivery);
        push_export_text(out, "\n\n");
    }
    if (trim_lo(prompt, 0 as i64, prompt.len() as i64) as usize) < prompt.len() {
        push_block(out, displayed_prompt);
        push_export_text(out, "\n\n");
    }
}

fn push_attachments(
    out: &mut String,
    attachment_names: &[String],
    attachment_paths: &[String],
    attachment_copy: &[i64],
    labels: &[String],
) {
    if attachment_names.len() > 0 {
        push_export_text(out, &labels[label_attachments() as usize]);
        push_export_text(out, "\n");
        let mut i_attachment_names = 0usize;
        while i_attachment_names < attachment_names.len() {
            push_export_text(out, "- ");
            push_export_text(out, &attachment_names[i_attachment_names]);
            push_export_text(out, " (");
            push_code_span(out, &attachment_paths[i_attachment_names]);
            if attachment_copy[i_attachment_names] != 0 { push_export_text(out, &labels[label_attachment_copy() as usize]); }
            push_export_text(out, ")\n");
            i_attachment_names = i_attachment_names + 1;
        }
        push_export_text(out, "\n");
    }
}

fn push_steers(out: &mut String, steer_times: &[String], steer_texts: &[String], labels: &[String]) {
    if steer_times.len() > 0 {
        push_export_text(out, &labels[label_steers() as usize]);
        push_export_text(out, "\n");
        let mut i_steer_times = 0usize;
        while i_steer_times < steer_times.len() {
            push_export_text(out, "- ");
            push_export_text(out, &steer_times[i_steer_times]);
            push_export_text(out, " · ");
            push_first_line(out, &steer_texts[i_steer_times], 2000);
            push_export_text(out, "\n");
            i_steer_times = i_steer_times + 1;
        }
        push_export_text(out, "\n");
    }
}

fn push_approvals(
    out: &mut String,
    approval_kinds: &[i64],
    approval_statuses: &[i64],
    approval_texts: &[String],
    approval_answered: &[i64],
    approval_answers: &[String],
    labels: &[String],
) {
    if approval_kinds.len() > 0 {
        push_export_text(out, &labels[label_approvals() as usize]);
        push_export_text(out, "\n");
        let mut i_approval_kinds = 0usize;
        while i_approval_kinds < approval_kinds.len() {

            let decision = approval_statuses[i_approval_kinds];
            if approval_kinds[i_approval_kinds] == 0 {
                push_export_text(out, &labels[label_question_pre() as usize]);
                push_first_line(out, &approval_texts[i_approval_kinds], 300);
                push_export_text(out, &labels[label_question_mid() as usize]);
                if approval_answered[i_approval_kinds] != 0 {
                    push_first_line(out, &approval_answers[i_approval_kinds], 500);
                } else {
                    let mut fallback = label_answer_ended();
                    if decision == 2 { fallback = label_answer_declined(); }
                    if decision == 0 { fallback = label_answer_pending(); }
                    push_first_line(out, &labels[fallback as usize], 500);
                }
                push_export_text(out, &labels[label_question_post() as usize]);
                push_export_text(out, "\n");
            } else {
                let mut kind = label_kind_change();
                if approval_kinds[i_approval_kinds] == 1 { kind = label_kind_command(); }
                push_export_text(out, "- ");
                push_export_text(out, &labels[kind as usize]);
                push_export_text(out, " ");
                if 0 <= decision && decision < 4 {
                    push_export_text(out, &labels[(label_approval_pending() + decision) as usize]);
                }
                if text_length(&approval_texts[i_approval_kinds]) > 0 {
                    push_export_text(out, ": ");
                    push_command(out, &approval_texts[i_approval_kinds]);
                }
                push_export_text(out, "\n");
            }
            i_approval_kinds = i_approval_kinds + 1;
        }
        push_export_text(out, "\n");
    }
}

fn push_reply_section(
    out: &mut String,
    status: i64,
    has_completed: bool,
    completed: &str,
    reply: &str,
    labels: &[String],
) {
    push_export_text(out, &labels[label_reply_pre() as usize]);
    push_export_text(out, &labels[(label_turn_running() + status) as usize]);
    push_export_text(out, &labels[label_reply_post() as usize]);
    if has_completed { push_export_text(out, " · ");
        push_export_text(out, completed); }
    push_export_text(out, "\n\n");
    let shown = reply_choice(status, reply);
    if (trim_lo(&shown, 0 as i64, shown.len() as i64) as usize) < shown.len() {
        push_block(out, &shown);
        push_export_text(out, "\n\n");
    }
}

fn push_error(out: &mut String, error: &str, status: i64, labels: &[String]) {
    if error.len() > 0 {
        let mut reason = label_reason_failed();
        if status == 5 { reason = label_reason_interrupted(); }
        if status == 6 { reason = label_reason_unknown(); }
        push_export_text(out, "> ");
        push_export_text(out, &labels[reason as usize]);
        push_export_text(out, ": ");
        push_first_line(out, error, 1000);
        push_export_text(out, "\n\n");
    }
}

fn push_report_section(
    out: &mut String,
    verified: &[String],
    unverified: &[String],
    remaining: &[String],
    labels: &[String],
) {
    if verified.len() > 0 || unverified.len() > 0 || remaining.len() > 0 {
        push_export_text(out, &labels[label_report() as usize]);
        push_export_text(out, "\n");
        push_report(out, verified, &labels[label_report_verified() as usize]);
        push_report(out, unverified, &labels[label_report_unverified() as usize]);
        push_report(out, remaining, &labels[label_report_remaining() as usize]);
        push_export_text(out, "\n");
    }
}

fn push_changes(
    out: &mut String,
    change_paths: &[String],
    change_kinds: &[String],
    change_added: &[i64],
    change_removed: &[i64],
    changes_more: &str,
    labels: &[String],
) {
    if change_paths.len() > 0 {
        push_export_text(out, &labels[label_changes() as usize]);
        push_export_text(out, "\n");
        let mut i_change_paths = 0usize;
        while i_change_paths < change_paths.len() {
            push_export_text(out, "- ");
            push_code_span(out, &change_paths[i_change_paths]);
            push_export_text(out, " · ");
            let kind_index = change_kind_label(&change_kinds[i_change_paths]);
            if kind_index >= 0 { push_export_text(out, &labels[kind_index as usize]); } else { push_export_text(out, &change_kinds[i_change_paths]); }
            push_export_text(out, " (+");
            if out.len() <= 8 * MAX_TEXT as usize { write!(out, "{}", change_added[i_change_paths]).unwrap(); }
            push_export_text(out, " −");
            if out.len() <= 8 * MAX_TEXT as usize { write!(out, "{}", change_removed[i_change_paths]).unwrap(); }
            push_export_text(out, ")\n");
            i_change_paths = i_change_paths + 1;
        }
        if changes_more.len() > 0 { push_export_text(out, changes_more);
            push_export_text(out, "\n"); }
        push_export_text(out, "\n");
    }
}

fn push_results(
    out: &mut String,
    change_paths: &[String],
    result_paths: &[String],
    result_changed: &[i64],
    labels: &[String],
) {
    let mut results_started = false;
    let mut i_result_paths = 0usize;
    while i_result_paths < result_paths.len() {
        if !mentioned(&result_paths[i_result_paths], change_paths) {
            if !results_started {
                push_export_text(out, &labels[label_results() as usize]);
                push_export_text(out, "\n");
                results_started = true;
            }
            push_export_text(out, "- ");
            push_code_span(out, &result_paths[i_result_paths]);
            if result_changed[i_result_paths] != 0 { push_export_text(out, &labels[label_result_changed() as usize]); }
            push_export_text(out, "\n");
        }
        i_result_paths = i_result_paths + 1;
    }
    if results_started { push_export_text(out, "\n"); }
}

fn push_delegations(
    out: &mut String,
    turn_id: &str,
    delegation_ids: &[String],
    delegation_engines: &[String],
    delegation_models: &[String],
    delegation_modes: &[String],
    delegation_statuses: &[i64],
    delegation_tasks: &[String],
    language: i64,
    labels: &[String],
) {
    let mut delegations_started = false;
    let mut i_delegation_ids = 0usize;
    while i_delegation_ids < delegation_ids.len() {
        if &delegation_ids[i_delegation_ids] == turn_id {
            if !delegations_started {
                push_export_text(out, &labels[label_delegations() as usize]);
                push_export_text(out, "\n");
                delegations_started = true;
            }
            push_export_text(out, "- ");
            if text_length(&delegation_engines[i_delegation_ids]) > 0 { push_engine(out, &delegation_engines[i_delegation_ids], language); }
            push_export_text(out, " ");
            push_export_text(out, &delegation_models[i_delegation_ids]);
            push_export_text(out, " · ");
            push_export_text(out, &delegation_modes[i_delegation_ids]);
            push_export_text(out, " · ");
            let delegation_status = delegation_statuses[i_delegation_ids];
            if 0 <= delegation_status && delegation_status < 7 { push_export_text(out, &labels[(label_delegation_running() + delegation_status) as usize]); }
            push_export_text(out, ": ");
            push_first_line(out, &delegation_tasks[i_delegation_ids], 300);
            push_export_text(out, "\n");
        }
        i_delegation_ids = i_delegation_ids + 1;
    }
    if delegations_started { push_export_text(out, "\n"); }
}

fn push_compactions(
    out: &mut String,
    turn_id: &str,
    compaction_ids: &[String],
    compaction_times: &[String],
    compaction_auto: &[i64],
    compaction_statuses: &[String],
    labels: &[String],
) {
    let mut i_compaction_ids = 0usize;
    while i_compaction_ids < compaction_ids.len() {
        if &compaction_ids[i_compaction_ids] == turn_id {
            push_export_text(out, &labels[label_compaction_pre() as usize]);
            push_export_text(out, &compaction_times[i_compaction_ids]);
            push_export_text(out, &labels[label_compaction_mid1() as usize]);
            if compaction_auto[i_compaction_ids] != 0 { push_export_text(out, &labels[label_trigger_auto() as usize]); } else { push_export_text(out, &labels[label_trigger_manual() as usize]); }
            push_export_text(out, &labels[label_compaction_mid2() as usize]);
            let status_index = turn_status_label(&compaction_statuses[i_compaction_ids]);
            if status_index >= 0 { push_export_text(out, &labels[status_index as usize]); } else { push_export_text(out, &compaction_statuses[i_compaction_ids]); }
            push_export_text(out, &labels[label_compaction_post() as usize]);
            push_export_text(out, "\n\n");
        }
        i_compaction_ids = i_compaction_ids + 1;
    }
}

pub fn turn_section(
    request: &str,
    engine: &str,
    model: &str,
    language: i64,
    has_handoff: bool,
    handoff_from: &[String],
    handoff_pre: &str,
    handoff_post: &str,
    delivery: &str,
    prompt: &str,
    displayed_prompt: &str,
    attachment_names: &[String],
    attachment_paths: &[String],
    attachment_copy: &[i64],
    steer_times: &[String],
    steer_texts: &[String],
    approval_kinds: &[i64],
    approval_statuses: &[i64],
    approval_texts: &[String],
    approval_answered: &[i64],
    approval_answers: &[String],
    status: i64,
    has_completed: bool,
    completed: &str,
    reply: &str,
    error: &str,
    verified: &[String],
    unverified: &[String],
    remaining: &[String],
    change_paths: &[String],
    change_kinds: &[String],
    change_added: &[i64],
    change_removed: &[i64],
    changes_more: &str,
    result_paths: &[String],
    result_changed: &[i64],
    turn_id: &str,
    delegation_ids: &[String],
    delegation_engines: &[String],
    delegation_models: &[String],
    delegation_modes: &[String],
    delegation_statuses: &[i64],
    delegation_tasks: &[String],
    usage: &str,
    compaction_ids: &[String],
    compaction_times: &[String],
    compaction_auto: &[i64],
    compaction_statuses: &[String],
    labels: &[String],
) -> String {
    if labels.len() != 59 ||
        language < 0 ||
        language > 1 ||
        status < 0 ||
        status > 6 ||
        reply.len() > MAX_TEXT as usize ||
        attachment_names.len() != attachment_paths.len() ||
        attachment_names.len() != attachment_copy.len() ||
        steer_times.len() != steer_texts.len() ||
        approval_kinds.len() != approval_statuses.len() ||
        approval_kinds.len() != approval_texts.len() ||
        approval_kinds.len() != approval_answered.len() ||
        approval_kinds.len() != approval_answers.len() ||
        change_paths.len() != change_kinds.len() ||
        change_paths.len() != change_added.len() ||
        change_paths.len() != change_removed.len() ||
        result_paths.len() != result_changed.len() ||
        delegation_ids.len() != delegation_engines.len() ||
        delegation_ids.len() != delegation_models.len() ||
        delegation_ids.len() != delegation_modes.len() ||
        delegation_ids.len() != delegation_statuses.len() ||
        delegation_ids.len() != delegation_tasks.len() ||
        compaction_ids.len() != compaction_times.len() ||
        compaction_ids.len() != compaction_auto.len() ||
        compaction_ids.len() != compaction_statuses.len() { return String::new(); }
    let mut out = String::from("---\n\n");
    push_heading(&mut out, request, engine, model, language);
    push_handoff(&mut out, has_handoff, handoff_from, handoff_pre, handoff_post, language);
    push_prompt(&mut out, delivery, prompt, displayed_prompt);
    push_attachments(&mut out, attachment_names, attachment_paths, attachment_copy, labels);
    push_steers(&mut out, steer_times, steer_texts, labels);
    push_approvals(
        &mut out,
        approval_kinds,
        approval_statuses,
        approval_texts,
        approval_answered,
        approval_answers,
        labels,
    );
    push_reply_section(&mut out, status, has_completed, completed, reply, labels);
    push_error(&mut out, error, status, labels);
    push_report_section(&mut out, verified, unverified, remaining, labels);
    push_changes(&mut out, change_paths, change_kinds, change_added, change_removed, changes_more, labels);
    push_results(&mut out, change_paths, result_paths, result_changed, labels);
    push_delegations(
        &mut out,
        turn_id,
        delegation_ids,
        delegation_engines,
        delegation_models,
        delegation_modes,
        delegation_statuses,
        delegation_tasks,
        language,
        labels,
    );
    if usage.len() > 0 { push_export_text(&mut out, usage);
        push_export_text(&mut out, "\n\n"); }
    push_compactions(
        &mut out,
        turn_id,
        compaction_ids,
        compaction_times,
        compaction_auto,
        compaction_statuses,
        labels,
    );
    return out;
}

pub fn head_section(
    title: &str,
    no_folder: bool,
    project_path: &str,
    times_line: &str,
    exported_line: &str,
    excluded_line: &str,
    labels: &[String],
) -> String {
    if labels.len() != 59 { return String::new(); }
    let mut out = String::from("# ");
    let bounds = first_bounds(title);
    if bounds.lo == bounds.hi {
        push_export_text(&mut out, &labels[label_untitled() as usize]);
    } else {
        push_first_line(&mut out, title, 300);
    }
    push_export_text(&mut out, "\n\n");
    if no_folder {
        push_export_text(&mut out, "- ");
        push_export_text(&mut out, &labels[label_no_folder() as usize]);
        push_export_text(&mut out, "\n");
    } else {
        push_export_text(&mut out, &labels[label_folder_pre() as usize]);
        push_code_span(&mut out, project_path);
        push_export_text(&mut out, &labels[label_folder_post() as usize]);
        push_export_text(&mut out, "\n");
    }
    push_export_text(&mut out, times_line);
    push_export_text(&mut out, "\n");
    push_export_text(&mut out, exported_line);
    push_export_text(&mut out, "\n");
    push_export_text(&mut out, &labels[label_included() as usize]);
    push_export_text(&mut out, "\n");
    push_export_text(&mut out, excluded_line);
    push_export_text(&mut out, "\n\n");
    return out;
}

pub fn memories_section(memories: &[String], labels: &[String]) -> String {
    if labels.len() != 59 || memories.len() == 0 { return String::new(); }
    let mut out = String::from("---\n\n");
    push_export_text(&mut out, &labels[label_memories() as usize]);
    push_export_text(&mut out, "\n\n");
    let mut i_memories = 0usize;
    while i_memories < memories.len() {
        push_export_text(&mut out, "- ");
        push_first_line(&mut out, &memories[i_memories], 1000);
        push_export_text(&mut out, "\n");
        i_memories = i_memories + 1;
    }
    push_export_text(&mut out, "\n");
    return out;
}

pub fn join_document(text: &str) -> String {
    let end = trim_hi(text, 0 as i64, text.len() as i64) as usize;
    if end == 0 { return String::from("\n"); }
    let mut capacity = end;
    if end < 1099511627776 { capacity = end + 1; }
    let mut out = String::with_capacity(capacity);
    let mut start = 0usize;
    let mut i = 0usize;
    let mut run = 0usize;
    while i < end {
        if text.as_bytes()[i] == 10 {
            if run == 2 {
                push_range(&mut out, text, start, i);
                start = i + 1;
            } else {
                run = run + 1;
            }
        } else {
            run = 0;
        }
        i = i + 1;
    }
    push_range(&mut out, text, start, end);
    push_export_text(&mut out, "\n");
    return out;
}

fn bad_filename_byte(byte: u8) -> bool {
    return byte < 32 || byte == 127 || byte == 92 || byte == 47 || byte == 58 ||
        byte == 42 || byte == 63 || byte == 34 || byte == 60 || byte == 62 || byte == 124;
}

pub fn export_name(title: &str, date_text: &str, fallback: &str) -> String {
    if title.is_empty() && fallback.is_empty() && date_text.is_empty() { return String::from("-.md"); }
    let bounds = first_bounds(title);
    let cut = cut_units(title, bounds.lo, bounds.hi, 40);
    let mut lo = bounds.lo;
    while lo < cut && title.as_bytes()[lo] == 46 {
        lo = lo + 1;
    }
    let mut hi = cut;
    while lo < hi && is_space(title.as_bytes()[hi-1] as i64) && !bad_filename_byte(title.as_bytes()[hi-1]) {
        hi = hi - 1;
    }
    while lo < hi && is_space(title.as_bytes()[lo] as i64) && !bad_filename_byte(title.as_bytes()[lo]) {
        lo = lo + 1;
    }
    let mut out = String::new();
    if lo == hi {
        push_export_text(&mut out, fallback);
    } else {
        let mut start = lo;
        let mut i = lo;
        while i < hi {
            if bad_filename_byte(title.as_bytes()[i]) {
                push_range(&mut out, title, start, i);
                push_export_text(&mut out, "_");
                start = i + 1;
            }
            i = i + 1;
        }
        push_range(&mut out, title, start, hi);
    }
    push_export_text(&mut out, "-");
    let mut date_end = date_text.len();
    if date_end > 10 { date_end = 10; }
    while date_end > 0 && !date_text.is_char_boundary(date_end) {
        date_end = date_end - 1;
    }
    push_range(&mut out, date_text, 0, date_end);
    push_export_text(&mut out, ".md");
    return out;
}

fn text_length(text: &str) -> usize {
    text.len()
}
