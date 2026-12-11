// LMAP-ADQ hand Rust: src/logic/reply-blocks.ts at Lair dc75b4738 (whole file), with the constants it imports from
// src/shared/reply-blocks.ts (the three delimiters, REPORT_HEADINGS ko + en) and src/shared/common-memory.ts
// (CANDIDATE_LINE behind hasCandidatePrefix). root.pruv follows it fn by fn. Lines are `&str` views of the text,
// positions and counts are usize, bytes u8, every regex a byte loop.
// Port rules (README known differences): KD-1 `\s`, trim() and trimEnd() are ASCII (TS: Unicode white space);
// KD-2 a 200-unit report cut that would split a surrogate pair cuts before the pair (TS keeps the high half).
#![allow(dead_code)]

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
pub struct Fence {
    pub mark: u8,
    pub run: usize,
}

pub struct Mark {
    pub at: usize,
    pub delimiter: Delim,
}

pub struct Scan {
    pub marks: Vec<Mark>,
    pub fenced: bool,
}

pub struct Chips {
    pub end: usize,
    pub items: Vec<String>,
}

pub struct AgentReport {
    pub verified: Vec<String>,
    pub unverified: Vec<String>,
    pub remaining: Vec<String>,
}

pub struct ReportRead {
    pub end: usize,
    pub report: Option<AgentReport>,
    pub keep: Vec<usize>,
}

pub struct Split {
    pub body: String,
    pub suggestions: Vec<String>,
    pub report: Option<AgentReport>,
    pub memory: Vec<String>,
}

// ------------------------------------------------------------------ bytes
// `\s` and trim() in the port: tab, LF, VT, FF, CR, space (KD-1).
fn is_space(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

// `\w` without the u flag: [A-Za-z0-9_].
fn is_word(c: u8) -> bool {
    (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95
}

// `/i` without the u flag folds ASCII letters only.
fn lower(c: u8) -> u8 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    c
}

// UTF-8 length of the char whose lead byte is c.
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

// UTF-16 units of s (`length` in TS): one per char, two for a 4-byte char.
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

// s[lo..hi]; every cut in this file is a char start.
fn part(s: &str, lo: usize, hi: usize) -> &str {
    &s[lo..hi]
}

// s from p on
fn tail(s: &str, p: usize) -> &str {
    part(s, p, s.len())
}

// The first position from p on that is not white space.
fn skip_space(s: &str, p: usize) -> usize {
    let b = s.as_bytes();
    let mut q = p;
    while q < b.len() && is_space(b[q]) {
        q += 1;
    }
    q
}

fn trim_end(s: &str) -> &str {
    let b = s.as_bytes();
    let mut p = b.len();
    while p > 0 && is_space(b[p - 1]) {
        p -= 1;
    }
    part(s, 0, p)
}

fn trim(s: &str) -> &str {
    trim_end(tail(s, skip_space(s, 0)))
}

// s[p..] starts with lit.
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

// Same, ASCII case-insensitive (lit is lower case).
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

// whole.startsWith(s)
fn is_prefix_of(s: &str, whole: &str) -> bool {
    s.len() <= whole.len() && eq_at(whole, 0, s)
}

fn has_byte(s: &str, c: u8) -> bool {
    let b = s.as_bytes();
    let mut p: usize = 0;
    while p < b.len() {
        if b[p] == c {
            return true;
        }
        p += 1;
    }
    false
}

// s + a
fn append(s: &mut String, a: &str) {
    s.push_str(a);
}

fn own(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    append(&mut out, s);
    out
}

// text.split(/\r?\n/): a CR right before LF is left out.
fn line_list(t: &str) -> Vec<&str> {
    let b = t.as_bytes();
    let mut v: Vec<&str> = Vec::new();
    let mut lo: usize = 0;
    let mut i: usize = 0;
    while i < b.len() {
        if b[i] == 10 {
            let mut hi = i;
            if hi > lo && b[hi - 1] == 13 {
                hi -= 1;
            }
            v.push(part(t, lo, hi));
            lo = i + 1;
        }
        i += 1;
    }
    v.push(tail(t, lo));
    v
}

// lines[..to] without the dropped ones (dropped empty = none), .join('\n').trimEnd(). size = the text's length.
fn join_lines(size: usize, lines: &[&str], to: usize, dropped: &[bool]) -> String {
    let mut last: Option<usize> = None;
    let mut k: usize = 0;
    while k < to {
        if (dropped.is_empty() || !dropped[k]) && !trim_end(lines[k]).is_empty() {
            last = Some(k);
        }
        k += 1;
    }
    let mut out = String::with_capacity(size);
    let last = match last {
        Some(l) => l,
        None => return out,
    };
    let mut first = true;
    k = 0;
    while k <= last {
        if dropped.is_empty() || !dropped[k] {
            let line = lines[k];
            if !first {
                append(&mut out, "\n");
            }
            if k == last {
                append(&mut out, trim_end(line));
            } else {
                append(&mut out, line);
            }
            first = false;
        }
        k += 1;
    }
    out
}

// ------------------------------------------------------------------ delimiters (NEXT_DELIM, REPORT_DELIM, MEMORY_DELIM)
fn delim_text(d: Delim) -> &'static str {
    match d {
        Delim::Next => "<<<LAIR_NEXT>>>",
        Delim::Report => "<<<LAIR_REPORT>>>",
        Delim::Memory => "<<<LAIR_MEMORY>>>",
    }
}

// d.slice(3, -3)
fn delim_name(d: Delim) -> &'static str {
    match d {
        Delim::Next => "LAIR_NEXT",
        Delim::Report => "LAIR_REPORT",
        Delim::Memory => "LAIR_MEMORY",
    }
}

// The i-th of DELIMS.
fn delim_at(i: usize) -> Delim {
    if i == 0 {
        return Delim::Next;
    }
    if i == 1 {
        return Delim::Report;
    }
    Delim::Memory
}

// JUNK = (?:[^\w\s<`]|<(?!<)){0,4}: up to 4 UTF-16 units of junk. Greedy and never ambiguous, because a junk unit is
// never the `<<` that has to follow it.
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
        } else if is_word(c) || is_space(c) || c == 96 {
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

// JUNK<{3,}\s* : where the name starts, None without three `<`.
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

// \w* from p: its end.
fn word_end(line: &str, p: usize) -> usize {
    let b = line.as_bytes();
    let mut q = p;
    while q < b.len() && is_word(b[q]) {
        q += 1;
    }
    q
}

// DELIM_LINE = ^JUNK<{3,}\s*(\w+)\s*>*$ on the trimmed line, then the name must be one of the three.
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

// A delimiter's start, or DELIM_PART = ^JUNK<{3,}\s*(\w*)$ with a name that starts with the word part.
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

// /^(`{3,}|~{3,})/ on the trimmed line: the fence it opens.
fn fence_of(line: &str) -> Option<Fence> {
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
    Some(Fence { mark: c, run: p })
}

// The open fence after a fence line f (the trimmed line has len bytes): it opens one, and closes only a bare fence line
// of the same char that is at least as long.
fn fence_after(open: Option<Fence>, f: Fence, len: usize) -> Option<Fence> {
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

// Delimiter lines outside code fences, and whether a fence is still open at the end.
fn scan(lines: &[&str]) -> Scan {
    let mut marks: Vec<Mark> = Vec::new();
    let mut open: Option<Fence> = None;
    let mut k: usize = 0;
    while k < lines.len() {
        let line = trim(lines[k]);
        match fence_of(line) {
            Some(f) => {
                open = fence_after(open, f, line.len());
            }
            None => {
                if open.is_none() {
                    match delimiter_of(line) {
                        Some(d) => marks.push(Mark { at: k, delimiter: d }),
                        None => {}
                    }
                }
            }
        }
        k += 1;
    }
    Scan { marks, fenced: open.is_some() }
}

// ------------------------------------------------------------------ visibleReply
// PLAN_MARKS.includes(trimmed)
fn is_plan_mark(line: &str) -> bool {
    line == "<plan>" || line == "</plan>"
}

// trimmed.length > 1 && PLAN_MARKS.some(mark => mark.startsWith(trimmed)) (a prefix of an ASCII mark is ASCII, so
// bytes count as units here)
fn is_plan_prefix(line: &str) -> bool {
    line.len() > 1 && (is_prefix_of(line, "<plan>") || is_prefix_of(line, "</plan>"))
}

fn without_plan_marks(t: &str, streaming: bool) -> String {
    if !has_byte(t, 60) {
        return own(t);
    }
    let lines = line_list(t);
    let n = lines.len();
    let mut out = String::with_capacity(t.len());
    let mut changed = false;
    let mut first = true;
    let mut open: Option<Fence> = None;
    let mut k: usize = 0;
    while k < n {
        let line = trim(lines[k]);
        let mut keep = true;
        match fence_of(line) {
            Some(f) => {
                open = fence_after(open, f, line.len());
            }
            None => {
                if open.is_none() && (is_plan_mark(line) || (streaming && k == n - 1 && is_plan_prefix(line))) {
                    changed = true;
                    keep = false;
                }
            }
        }
        if keep {
            if !first {
                append(&mut out, "\n");
            }
            append(&mut out, lines[k]);
            first = false;
        }
        k += 1;
    }
    if changed {
        return out;
    }
    own(t)
}

fn visible_blocks(t: &str, streaming: bool) -> String {
    let lines = line_list(t);
    let n = lines.len();
    let sc = scan(&lines);
    let all: Vec<bool> = Vec::new();
    if !sc.marks.is_empty() {
        return join_lines(t.len(), &lines, sc.marks[0].at, &all);
    }
    let line = trim(lines[n - 1]);
    if streaming && !sc.fenced && !line.is_empty() && is_delimiter_prefix(line) {
        return join_lines(t.len(), &lines, n - 1, &all);
    }
    own(t)
}

pub fn visible_reply(t: &str, streaming: bool) -> String {
    let shown = visible_blocks(t, streaming);
    if shown.len() > MAX_TEXT {
        return shown;
    }
    without_plan_marks(&shown, streaming)
}

// ------------------------------------------------------------------ chip block
// One of [-*•·▪◦] at p: its byte length, else 0.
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

// \d+[.)]\s+ at the start: its end.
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
    if q >= b.len() || !is_space(b[q]) {
        return None;
    }
    Some(skip_space(s, q))
}

// /^(?:[-*•·▪◦]+\s*|\d+[.)]\s+)/: the length of the match, 0 without one.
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

// ^["'“‘「『]: its byte length, else 0.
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

// ["'”’」』]$: its byte length, else 0.
fn close_quote_len(s: &str) -> usize {
    let n = s.len();
    if n == 0 {
        return 0;
    }
    let c = s.as_bytes()[n - 1];
    if c == 34 || c == 39 {
        return 1;
    }
    if n >= 3 && (eq_at(s, n - 3, "”") || eq_at(s, n - 3, "’") || eq_at(s, n - 3, "」") || eq_at(s, n - 3, "』")) {
        return 3;
    }
    0
}

// /^#{1,6}\s/
fn is_heading(s: &str) -> bool {
    let b = s.as_bytes();
    let mut p: usize = 0;
    while p < b.len() && b[p] == 35 {
        p += 1;
    }
    p > 0 && p <= 6 && p < b.len() && is_space(b[p])
}

// <\/?br\s*\/?> (case-insensitive) at p: its end.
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

// original.replace(/<\/?br\s*\/?>/gi, ' ')
fn without_br(line: &str) -> String {
    let b = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut s: usize = 0;
    let mut p: usize = 0;
    while p < b.len() {
        if b[p] == 60 {
            if let Some(e) = br_end(line, p) {
                append(&mut out, part(line, s, p));
                append(&mut out, " ");
                p = e;
                s = e;
                continue;
            }
        }
        p += 1;
    }
    append(&mut out, tail(line, s));
    out
}

fn has_item(items: &[String], s: &str) -> bool {
    let mut k: usize = 0;
    while k < items.len() {
        if items[k] == s {
            return true;
        }
        k += 1;
    }
    false
}

fn chip_block(lines: &[&str], from: usize, to: usize) -> Chips {
    let mut items: Vec<String> = Vec::new();
    let mut end = from;
    let mut k = from;
    let mut bulleted = false;
    let mut gap = false;
    let mut count: usize = 0;
    while k < to {
        let line = trim(lines[k]);
        if line.is_empty() {
            if !items.is_empty() {
                if !bulleted || count >= 3 {
                    break;
                }
                gap = true;
            }
            k += 1;
            continue;
        }
        if gap && chip_bullet_end(line) == 0 {
            break;
        }
        gap = false;
        let unbroken = without_br(line);
        if unbroken.len() > MAX_TEXT {
            break;
        }
        let raw = trim(&unbroken);
        if raw.is_empty() {
            if !items.is_empty() {
                end = k + 1;
            }
            k += 1;
            continue;
        }
        let p = chip_bullet_end(raw);
        if items.is_empty() {
            bulleted = p > 0;
        }
        let rest = tail(raw, p);
        let ql = open_quote_len(rest);
        let mut qh = rest.len();
        let c = close_quote_len(rest);
        if c > 0 && qh - c >= ql {
            qh -= c;
        }
        let chip = trim(part(rest, ql, qh));
        if chip.is_empty() || units(chip) > 60 || has_byte(chip, 96) || is_heading(chip) {
            break;
        }
        count += 1;
        if !has_item(&items, chip) {
            items.push(own(chip));
        }
        end = k + 1;
        k += 1;
    }
    items.truncate(3);
    Chips { end, items }
}

// ------------------------------------------------------------------ report block (REPORT_HEADINGS ko + en)
// The i-th report field.
fn field_at(i: usize) -> Field {
    if i == 0 {
        return Field::Verified;
    }
    if i == 1 {
        return Field::Unverified;
    }
    Field::Remaining
}

// The number of words in a heading.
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

// Word w of a heading. English words are lower case (the label regex has the i flag).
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

// (?:\*\*|__)? at p
fn bold_end(s: &str, p: usize) -> usize {
    if eq_at(s, p, "**") || eq_at(s, p, "__") {
        return p + 2;
    }
    p
}

// \s*(?:\*\*|__)?\s*
fn around_bold(s: &str, p: usize) -> usize {
    skip_space(s, bold_end(s, skip_space(s, p)))
}

// [:：] at p: its end.
fn colon_end(s: &str, p: usize) -> Option<usize> {
    if p < s.len() && s.as_bytes()[p] == 58 {
        return Some(p + 1);
    }
    if eq_at(s, p, "：") {
        return Some(p + 3);
    }
    None
}

// label(word) = ^(?:\*\*|__)?\s*W1\s*W2..\s*(?:\*\*|__)?\s*[:：]\s*(?:\*\*|__)?\s* (i) in one language: the match end.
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

// The field's heading in either language (the two never both match).
fn label_end(s: &str, field: Field) -> Option<usize> {
    match label_in(s, field, false) {
        Some(e) => Some(e),
        None => label_in(s, field, true),
    }
}

// /^(?:[-*•·▪◦]\s+|\d+[.)]\s+)/: the length of the match, 0 without one.
fn report_bullet_end(s: &str) -> usize {
    let w = bullet_len(s, 0);
    if w > 0 {
        if w < s.len() && is_space(s.as_bytes()[w]) {
            return skip_space(s, w);
        }
        return 0;
    }
    match number_end(s) {
        Some(e) => e,
        None => 0,
    }
}

// `.` stops at a line terminator: CR, U+2028, U+2029 (LF never reaches a line).
fn is_terminator(s: &str, p: usize) -> bool {
    // U+2028 / U+2029 = E2 80 A8 / E2 80 A9
    let b = s.as_bytes();
    b[p] == 13 || (p + 2 < b.len() && b[p] == 226 && b[p + 1] == 128 && (b[p + 2] == 168 || b[p + 2] == 169))
}

// The closing `**` of a `**` at p, with at least one char between and no line terminator.
fn bold_close(s: &str, p: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut q = p + 2;
    while q < b.len() {
        if q > p + 2 && q + 1 < b.len() && b[q] == 42 && b[q + 1] == 42 {
            return Some(q);
        }
        if is_terminator(s, q) {
            return None;
        }
        q += 1;
    }
    None
}

// .replace(/\*\*(.+?)\*\*/g, '$1')
fn unbold(t: &str) -> String {
    let b = t.as_bytes();
    let mut out = String::with_capacity(t.len());
    let mut s: usize = 0;
    let mut p: usize = 0;
    while p + 1 < b.len() {
        if b[p] == 42 && b[p + 1] == 42 {
            if let Some(e) = bold_close(t, p) {
                append(&mut out, part(t, s, p));
                append(&mut out, part(t, p + 2, e));
                p = e + 2;
                s = p;
                continue;
            }
        }
        p += 1;
    }
    append(&mut out, tail(t, s));
    out
}

// .replace(/`([^`]+)`/g, '$1')
fn uncode(t: &str) -> String {
    let b = t.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(n);
    let mut s: usize = 0;
    let mut p: usize = 0;
    while p < n {
        if b[p] == 96 {
            let mut q = p + 1;
            while q < n && b[q] != 96 {
                q += 1;
            }
            if q == n {
                break;
            }
            if q > p + 1 {
                append(&mut out, part(t, s, p));
                append(&mut out, part(t, p + 1, q));
                p = q + 1;
                s = p;
                continue;
            }
        }
        p += 1;
    }
    append(&mut out, tail(t, s));
    out
}

// content.length > 200 ? `${content.slice(0, 200)}…` : content, on UTF-16 units (KD-2 at a split pair).
fn cut_200(t: &str) -> String {
    if units(t) <= 200 {
        return own(t);
    }
    let b = t.as_bytes();
    let mut p: usize = 0;
    let mut n: usize = 0;
    while p < b.len() {
        let c = b[p];
        let mut w: usize = 1;
        if c >= 240 {
            w = 2;
        }
        if n + w > 200 {
            break;
        }
        n += w;
        p += char_len(c);
        if p > b.len() {
            p = b.len();
        }
    }
    let mut out = String::with_capacity(p + 3);
    append(&mut out, part(t, 0, p));
    append(&mut out, "…");
    out
}

// list gets content, cut, when it has fewer than 6 items.
fn push_item(list: &mut Vec<String>, content: &str) {
    if list.len() < 6 {
        list.push(cut_200(content));
    }
}

fn report_block(lines: &[&str], from: usize, to: usize) -> ReportRead {
    let mut verified: Vec<String> = Vec::new();
    let mut unverified: Vec<String> = Vec::new();
    let mut remaining: Vec<String> = Vec::new();
    let mut current: Option<Field> = None;
    let mut end = from;
    let mut lead: Vec<usize> = Vec::new();
    let mut k = from;
    while k < to {
        let line = trim(lines[k]);
        if line.is_empty() {
            k += 1;
            continue;
        }
        let p = report_bullet_end(line);
        let rest = tail(line, p);
        let mut found: Option<Field> = None;
        let mut cs: usize = 0;
        let mut j: usize = 0;
        while j < 3 {
            let field = field_at(j);
            if let Some(e) = label_end(rest, field) {
                found = Some(field);
                cs = e;
                break;
            }
            j += 1;
        }
        match found {
            Some(field) => {
                current = Some(field);
            }
            None => {
                if current.is_none() && lead.len() < 2 && units(line) <= 120 {
                    lead.push(k);
                    k += 1;
                    continue;
                }
                if current.is_none() || p == 0 {
                    break;
                }
            }
        }
        end = k + 1;
        let plain = unbold(tail(rest, cs));
        if plain.len() > MAX_TEXT {
            break;
        }
        let code = uncode(&plain);
        if code.len() > MAX_TEXT {
            break;
        }
        let content = trim(&code);
        if !content.is_empty() {
            match current {
                Some(Field::Verified) => push_item(&mut verified, content),
                Some(Field::Unverified) => push_item(&mut unverified, content),
                Some(Field::Remaining) => push_item(&mut remaining, content),
                None => {}
            }
        }
        k += 1;
    }
    if end == from {
        lead.truncate(0);
    }
    let mut report: Option<AgentReport> = None;
    if !verified.is_empty() || !unverified.is_empty() || !remaining.is_empty() {
        report = Some(AgentReport { verified, unverified, remaining });
    }
    ReportRead { end, report, keep: lead }
}

// ------------------------------------------------------------------ memory block (common-memory.ts CANDIDATE_LINE)
// One of the candidate words at p, case-insensitive: its end.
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

// [-*•·] (the candidate bullet has no ▪ ◦): its byte length, else 0.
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

// (?:\[\s*~[^\]]*\])? at p, then \s*: the bracket matches iff a `]` follows the `~`.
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

// CANDIDATE_LINE.test(line). Every part is greedy and never has to give back: the bullet needs white space after it
// (so `**` is the bold), and `(.*)$` only needs no line terminator in the rest.
fn has_candidate_prefix(line: &str) -> bool {
    let b = line.as_bytes();
    let mut p = skip_space(line, 0);
    let bw = candidate_bullet_len(line, p);
    if bw > 0 && p + bw < b.len() && is_space(b[p + bw]) {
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

// s.includes(lit)
fn has_text(s: &str, lit: &str) -> bool {
    let mut p: usize = 0;
    while p + lit.len() <= s.len() {
        if eq_at(s, p, lit) {
            return true;
        }
        p += 1;
    }
    false
}

fn memory_block(lines: &[&str], from: usize, to: usize) -> Chips {
    let mut items: Vec<String> = Vec::new();
    let mut end = from;
    let mut k = from;
    while k < to {
        let line = lines[k];
        if trim_end(line).is_empty() {
            if end > from {
                break;
            }
            k += 1;
            continue;
        }
        if has_candidate_prefix(line) {
            end = k + 1;
            items.push(own(line));
        } else if end > from && has_text(line, "LAIR_MEMORY") {
            end = k + 1;
        } else {
            break;
        }
        k += 1;
    }
    Chips { end, items }
}

// ------------------------------------------------------------------ splitReply
// The next mark's line after mark i, or the line count.
fn block_to(marks: &[Mark], i: usize, n: usize) -> usize {
    if i + 1 < marks.len() {
        return marks[i + 1].at;
    }
    n
}

// k is one of v's entries
fn listed(v: &[usize], k: usize) -> bool {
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
// dropped is true for the delimiter line and the block's lines (a report's lead lines stay), false for the rest.
// Blocks never overlap, so this is the TS order (chips, reports + kept lead lines, memory) in one pass.
fn split_marked(size: usize, lines: &[&str], marks: &[Mark]) -> Split {
    let n = lines.len();
    let nm = marks.len();
    let mut dropped: Vec<bool> = Vec::with_capacity(n);
    let mut suggestions: Vec<String> = Vec::new();
    let mut report: Option<AgentReport> = None;
    let mut memory: Vec<String> = Vec::new();
    let mut i: usize = 0;
    while i < nm {
        let m = marks[i].at;
        let to = block_to(marks, i, n);
        while dropped.len() < m {
            dropped.push(false);
        }
        dropped.push(true);
        let from = m + 1;
        let end;
        let mut lead: Vec<usize> = Vec::new();
        match marks[i].delimiter {
            Delim::Next => {
                let c = chip_block(lines, from, to);
                end = c.end;
                suggestions = c.items;
            }
            Delim::Report => {
                let r = report_block(lines, from, to);
                end = r.end;
                lead = r.keep;
                report = r.report;
            }
            Delim::Memory => {
                let c = memory_block(lines, from, to);
                end = c.end;
                memory = c.items;
            }
        }
        let mut k = from;
        while k < end {
            dropped.push(!listed(&lead, k));
            k += 1;
        }
        i += 1;
    }
    while dropped.len() < n {
        dropped.push(false);
    }
    Split { body: join_lines(size, lines, n, &dropped), suggestions, report, memory }
}

// ------------------------------------------------------------------ ENTRIES
pub fn split_reply(t: &str) -> Split {
    let lines = line_list(t);
    let sc = scan(&lines);
    if sc.marks.is_empty() {
        return Split { body: own(t), suggestions: Vec::new(), report: None, memory: Vec::new() };
    }
    split_marked(t.len(), &lines, &sc.marks)
}
