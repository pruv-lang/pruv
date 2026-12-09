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
pub fn visible_reply_default(t: &str) -> String {
    visible_reply(t, false)
}

pub fn split_reply_body(t: &str) -> String {
    split_reply(t).body
}

pub fn split_reply_suggestions(t: &str) -> Vec<String> {
    split_reply(t).suggestions
}

pub fn split_reply_memory(t: &str) -> Vec<String> {
    split_reply(t).memory
}

// items appended to out, ends[at..] = their end offsets.
fn push_field(out: &mut String, ends: &mut [i64], at: i64, items: &[String]) {
    let mut a = at;
    let mut k: usize = 0;
    while k < items.len() {
        append(out, &items[k]);
        ends[a as usize] = out.len() as i64;
        a += 1;
        k += 1;
    }
}

// report driver: out[0] = 1 when the report is there, out[1..4] = item counts (verified, unverified, remaining),
// out[4..] = end offsets of the items in the returned text (the items joined). out[0] = -1 when out is shorter
// than 22 (3 fields of at most 6 items).
pub fn split_reply_report(t: &str, out: &mut [i64]) -> String {
    let mut joined = String::new();
    if out.len() < 22 {
        out[0] = -1;
        return joined;
    }
    let s = split_reply(t);
    out[0] = 0;
    if s.has_report {
        out[0] = 1;
    }
    out[1] = s.verified.len() as i64;
    out[2] = s.unverified.len() as i64;
    out[3] = s.remaining.len() as i64;
    let nv = s.verified.len() as i64;
    let nu = s.unverified.len() as i64;
    push_field(&mut joined, out, 4, &s.verified);
    push_field(&mut joined, out, 4 + nv, &s.unverified);
    push_field(&mut joined, out, 4 + nv + nu, &s.remaining);
    joined
}

use std::collections::{HashMap, HashSet};

pub fn steer_limit() -> i64 { 50000 }
pub fn path_max() -> i64 { 8192 }
pub fn suggestion_cap() -> i64 { 3 }
pub fn model_cap() -> i64 { 8 }
pub fn file_cap() -> i64 { 100 }
pub fn item_max() -> i64 { 200 }

pub fn first_line(value: &str, maximum: i64) -> String {
    let mut start = 0;
    while start < value.len() {
        let mut end = start;
        while end < value.len() && value.as_bytes()[end] != b'\n' { end += 1; }
        let lo = trim_lo(value, start as i64, end as i64);
        let hi = trim_hi(value, lo, end as i64) as usize;
        if (lo as usize) < hi {
            let mut cut = lo as usize;
            let mut used = 0;
            while cut < hi && used < maximum {
                let width = char_len(value.as_bytes()[cut] as i64) as usize;
                let cost = if width == 4 { 2 } else { 1 };
                if used + cost > maximum || cut + width > hi { break; }
                used += cost;
                cut += width;
            }
            return sub_string(value, lo, cut as i64);
        }
        if end == value.len() { break; }
        start = end + 1;
    }
    String::new()
}

pub fn body_of(kinds: &[i64], texts: &[String]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < kinds.len() {
        let k = kinds[i];
        let item = &texts[i];
        if k == 3 || ((k == 0 || k == 2) && !item.is_empty()) {
            // A larger joined string cannot be represented by the Pruv runtime.
            if out.len() as u64 + item.len() as u64 + 3 > 1_u64 << 40 { return out; }
            if !out.is_empty() { append(&mut out, "\n"); }
            if k == 3 { append(&mut out, "["); }
            append(&mut out, item);
            if k == 3 { append(&mut out, "]"); }
        }
        i += 1;
    }
    out
}

// 0 absent. Otherwise the one-based position of the first string field.
pub fn attachment_name_code(name: bool, filename: bool, original_name: bool, file_name: bool) -> i64 {
    if name { return 1; }
    if filename { return 2; }
    if original_name { return 3; }
    if file_name { return 4; }
    0
}
pub fn upload_prefix_len(url: &str) -> i64 {
    if url.as_bytes().starts_with(b"/uploads/") { return 9; }
    0
}
// None, stored, name and path, name, path.
pub fn attachment_code(has_name: bool, name_nonempty: bool, has_path: bool, path_nonempty: bool, url: &str) -> i64 {
    if upload_prefix_len(url) > 0 { return 1; }
    if has_name {
        if !name_nonempty { return 0; }
        if has_path && path_nonempty { return 2; }
        return 3;
    }
    if has_path && path_nonempty { return 4; }
    0
}
pub fn result_path_source(has_direct: bool, direct_nonempty: bool, url: &str) -> i64 {
    if has_direct && direct_nonempty { return 1; }
    if eq_at(url, 0, url.len() as i64, "/api/file?") { return 2; }
    0
}
pub fn result_path_ok(path: &str, is_absolute: bool) -> bool {
    is_absolute && !has_byte(path, 0, path.len() as i64, 0)
        && units(path, 0, path.len() as i64) <= path_max()
}
pub fn usage_delta_known(input: i64, has_cached: bool, cached: i64, output: i64,
    previous: bool, old_input: i64, old_has_cached: bool, old_cached: i64, old_output: i64) -> bool {
    !previous || (input >= old_input && output >= old_output
        && (!has_cached || !old_has_cached || cached >= old_cached))
}
pub fn usage_delta_input(input: i64, previous: bool, old_input: i64) -> i64 {
    if previous { return input - old_input; }
    input
}
pub fn usage_delta_output(output: i64, previous: bool, old_output: i64) -> i64 {
    if previous { return output - old_output; }
    output
}
pub fn usage_delta_cached_present(has_cached: bool, previous: bool, old_has_cached: bool) -> bool {
    has_cached && (!previous || old_has_cached)
}
pub fn usage_delta_cached(cached: i64, previous: bool, old_cached: i64) -> i64 {
    if previous { return cached - old_cached; }
    cached
}
pub fn add_usage_input(has_a: bool, a: i64, b: i64) -> i64 {
    if has_a { return a + b; }
    b
}
pub fn add_usage_output(has_a: bool, a: i64, b: i64) -> i64 {
    if has_a { return a + b; }
    b
}
pub fn add_usage_cached_present(has_a: bool, a_cached: bool, b_cached: bool) -> bool {
    b_cached && (!has_a || a_cached)
}
pub fn add_usage_cached(has_a: bool, a: i64, b: i64) -> i64 {
    if has_a { return a + b; }
    b
}
pub fn claude_usage_present(has_input: bool, has_output: bool) -> bool {
    has_input || has_output
}
pub fn claude_usage_input(has_input: bool, input: i64, has_creation: bool, creation: i64, has_read: bool, read: i64) -> i64 {
    let mut sum = 0;
    if has_input { sum += input; }
    if has_creation { sum += creation; }
    if has_read { sum += read; }
    sum
}
pub fn claude_usage_output(has_output: bool, output: i64) -> i64 {
    if has_output { return output; }
    0
}
pub fn claude_usage_cached(has_read: bool, read: i64) -> i64 {
    if has_read { return read; }
    0
}
pub fn totals_present(object: bool, input: bool, output: bool) -> bool {
    object && input && output
}
// 0 none, 1 totals, 2 direct, 3 Claude.
pub fn usage_kind(totals: bool, direct_input: bool, direct_output: bool, claude_input: bool, claude_output: bool) -> i64 {
    if totals { return 1; }
    if direct_input && direct_output { return 2; }
    if claude_input || claude_output { return 3; }
    0
}
pub fn last_conversation(roles: &[i64], has_time: &[bool], times: &[i64]) -> i64 {
    let mut best = -1;
    let mut latest = 0;
    let mut i = 0;
    while i < roles.len() {
        if (roles[i] == 1 || roles[i] == 2) && has_time[i] && (best < 0 || times[i] >= latest) {
            latest = times[i];
            best = i as i64;
        }
        i += 1;
    }
    best
}
pub fn steer_fits(current: i64, parent: i64, longest: i64) -> bool {
    current >= 0 && current == parent && longest <= steer_limit()
}
// Skipped, hidden, new user turn, steer, assistant, assistant opening.
pub fn steer_or_turn(roles: &[i64], cancelled: &[bool], cancelled_stub: &[bool], _is_deleg_notify: &[bool],
    has_id: &[bool], ids: &[String], has_parent: &[bool], parents: &[String], prompts: &[String],
    names: &[String], notes: &[String], ref_ends: &[i64], codes: &mut [i64], turns: &mut [i64]) -> i64 {
    let n = roles.len();
    let mut kept = HashSet::new();
    let mut last_user = -1;
    let mut i = 0;
    while i < n {
        if roles[i] != 0 && cancelled_stub[i] && last_user >= 0 { kept.insert(last_user); }
        if roles[i] == 1 { last_user = i as i64; }
        i += 1;
    }
    let mut questions = HashMap::new();
    let mut count = 0;
    let mut ref_start = 0;
    i = 0;
    while i < n {
        let role = roles[i];
        let ref_end = ref_ends[i] as usize;
        codes[i] = 0;
        turns[i] = -1;
        if role == 1 {
            if cancelled[i] && !kept.contains(&(i as i64)) {
                codes[i] = 1;
            } else {
                let prompt = &prompts[i];
                let lo = trim_lo(prompt, 0, prompt.len() as i64);
                let hi = trim_hi(prompt, lo, prompt.len() as i64);
                let mut longest = units(prompt, lo, hi);
                let mut r = ref_start;
                if r < ref_end { longest += 200; }
                while r < ref_end {
                    longest += units(&names[r], 0, names[r].len() as i64)
                        + units(&notes[r], 0, notes[r].len() as i64) + 50;
                    r += 1;
                }
                let mut parent = -1;
                if has_parent[i] {
                    if let Some(&turn) = questions.get(parents[i].as_str()) { parent = turn; }
                }
                if steer_fits(count - 1, parent, longest) {
                    codes[i] = 3;
                } else {
                    count += 1;
                    codes[i] = 2;
                }
                turns[i] = count - 1;
                if has_id[i] { questions.insert(ids[i].clone(), count - 1); }
            }
        }
        // Notifications have the same ownership as other assistant messages.
        if role == 2 {
            if count == 0 {
                count = 1;
                codes[i] = 5;
            } else {
                codes[i] = 4;
            }
            turns[i] = count - 1;
        }
        ref_start = ref_end;
        i += 1;
    }
    count
}
pub fn suggestion_source(own_len: i64) -> i64 {
    if own_len > 0 { return 1; }
    0
}
pub fn suggestions_kept(is_string: &[bool], items: &[String]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < items.len() && out.len() < suggestion_cap() as usize {
        let item = &items[i];
        let end = item.len() as i64;
        if is_string[i] && trim_lo(item, 0, end) < end && units(item, 0, end) <= item_max() {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}
fn import_trim(text: &str) -> String {
    let end = text.len() as i64;
    let lo = trim_lo(text, 0, end);
    let hi = trim_hi(text, lo, end);
    sub_string(text, lo, hi)
}
pub fn reply_body(body: &str) -> String {
    // Even a delimiter with no closing brackets needs at least twelve bytes.
    if body.len() < 12 { return import_trim(body); }
    let parsed = split_reply_body(body);
    import_trim(&parsed)
}
pub fn append_reply(reply: &str, body: &str) -> String {
    let mut out = String::new();
    if !reply.is_empty() {
        append(&mut out, reply);
        append(&mut out, "\n\n");
    }
    append(&mut out, body);
    out
}
pub fn status_code(prev: i64, stub: bool, stub_error: bool, has_reply: bool) -> i64 {
    if stub {
        if stub_error { return 1; }
        return 2;
    }
    if has_reply { return 0; }
    prev
}
pub fn dedup_result_files(known: &[String], paths: &[String], ok: &[bool]) -> Vec<i64> {
    let mut before = HashSet::new();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut i = 0;
    while i < known.len() {
        before.insert(known[i].clone());
        i += 1;
    }
    let mut candidates = 0;
    i = 0;
    while i < paths.len() && candidates < file_cap() {
        if ok[i] && !seen.contains(paths[i].as_str()) {
            seen.insert(paths[i].clone());
            candidates += 1;
            if known.len() + out.len() < file_cap() as usize && !before.contains(paths[i].as_str()) {
                out.push(i as i64);
            }
        }
        i += 1;
    }
    out
}
pub fn dedup_models(known: &[String], models: &[String]) -> Vec<i64> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut i = 0;
    while i < known.len() {
        seen.insert(known[i].clone());
        i += 1;
    }
    i = 0;
    while i < models.len() && known.len() + out.len() < model_cap() as usize {
        if units(&models[i], 0, models[i].len() as i64) <= item_max() && !seen.contains(models[i].as_str()) {
            seen.insert(models[i].clone());
            out.push(i as i64);
        }
        i += 1;
    }
    out
}
pub fn title_source(opt_first: &str, source_first: &str) -> i64 {
    if !opt_first.is_empty() { return 1; }
    if !source_first.is_empty() { return 2; }
    0
}
pub fn attachment_place(turn: &[i64], steer: &[i64], outcomes: &[i64], owner: &mut [i64],
    attached: &mut [bool], copied: &mut [bool], noted: &mut [bool]) {
    let mut i = 0;
    while i < outcomes.len() {
        owner[i] = turn[i];
        if steer[i] >= 0 { owner[i] = steer[i]; }
        attached[i] = outcomes[i] == 1;
        copied[i] = steer[i] >= 0 && outcomes[i] == 1;
        noted[i] = outcomes[i] != 1;
        i += 1;
    }
}
pub fn note_line(note: &str, reason: &str) -> String {
    let mut out = String::new();
    append(&mut out, "- ");
    append(&mut out, note);
    if !reason.is_empty() {
        append(&mut out, " (");
        append(&mut out, reason);
        append(&mut out, ")");
    }
    out
}
pub fn finish_text(base: &str, copied_head: &str, copied: &[String], notes_head: &str, notes: &[String]) -> String {
    let mut out = String::new();
    append(&mut out, base);
    if copied.is_empty() && notes.is_empty() { return out; }
    if !copied.is_empty() {
        append(&mut out, "\n\n");
        append(&mut out, copied_head);
        let mut i = 0;
        while i < copied.len() {
            append(&mut out, "\n- ");
            append(&mut out, &copied[i]);
            i += 1;
        }
    }
    if !notes.is_empty() {
        append(&mut out, "\n\n");
        append(&mut out, notes_head);
        let mut i = 0;
        while i < notes.len() {
            append(&mut out, "\n");
            append(&mut out, &notes[i]);
            i += 1;
        }
    }
    import_trim(&out)
}
