// LMAP-BJ hand Rust: Lair a82308fe src/backend/delegation/contract.ts report frame (`clip`, `stripFence`, the frame
// part of `parseReport` up to `JSON.parse`, `runEndOf`, `judgeRun`, `REPORT_OUTCOMES`) and the report constants of
// src/shared/delegation-types.ts, written first. Text is UTF-8 and is searched as bytes: the marker, the end marker
// and the fence are ASCII, so a byte search finds the same split as `lastIndexOf` / `indexOf` over UTF-16 units
// (README "Bytes and units"). Lengths against limits are counted in UTF-16 units. `trim()` is ASCII 9..13 and 32
// (KD-1). A cut inside a surrogate pair drops the whole pair (KD-2). The fns are in the same order as root.pruv.
#![allow(dead_code)]

const MAX_TEXT: i64 = 1073741824;

// REPORT_MARKER (l403)
pub fn report_marker() -> &'static str {
    return "LAIR_REPORT";
}

// REPORT_VERSION (l404)
pub fn report_version() -> &'static str {
    return "v1";
}

// REPORT_END (l405)
pub fn report_end() -> &'static str {
    return "<<<END_LAIR_REPORT>>>";
}

// REPORT_LIMITS (l408), one fn per field
pub fn report_limit_block() -> i64 {
    return 4000;
}

pub fn report_limit_raw() -> i64 {
    return 16000;
}

pub fn report_limit_summary() -> i64 {
    return 600;
}

pub fn report_limit_missing_items() -> i64 {
    return 10;
}

pub fn report_limit_missing_chars() -> i64 {
    return 300;
}

pub fn report_limit_evidence_items() -> i64 {
    return 10;
}

pub fn report_limit_evidence_chars() -> i64 {
    return 200;
}

// REPORT_OUTCOMES (l13) as a fn: the index of `s` in ['done', 'partial', 'blocked'], -1 when `!includes(s)`
pub fn report_outcome_code(s: &str) -> i64 {
    if s == "done" {
        return 0;
    }
    if s == "partial" {
        return 1;
    }
    if s == "blocked" {
        return 2;
    }
    return -1;
}

// UTF-16 length of t[a..b]
fn units(t: &str, a: usize, b: usize) -> i64 {
    let t = t.as_bytes();
    let mut n: i64 = 0;
    let mut i: usize = a;
    while i < b {
        let c = t[i];
        if c >= 240 {
            n = n + 2;
        } else if c < 128 || c >= 192 {
            n = n + 1;
        }
        i = i + 1;
    }
    return n;
}

// the byte end of value.slice(0, max): the longest prefix of at most `max` UTF-16 units that ends on a char
// boundary (a pair cut at the limit is left out whole, KD-2)
fn clip_end(value: &str, max: i64) -> usize {
    let b = value.as_bytes();
    let mut n: i64 = 0;
    let mut k: usize = 0;
    while k < b.len() {
        let c = b[k];
        if c < 128 || c >= 192 {
            let mut u: i64 = 1;
            if c >= 240 {
                u = 2;
            }
            if u > max - n {
                return k;
            }
            n = n + u;
        }
        k = k + 1;
    }
    return b.len();
}

// clip(value, max).text (l134)
pub fn clip_text(value: &str, max: i64) -> String {
    if units(value, 0, value.len()) > max {
        return value[..clip_end(value, max)].to_string();
    }
    return value.to_string();
}

// clip(value, max).cut (l134)
pub fn clip_cut(value: &str, max: i64) -> bool {
    return units(value, 0, value.len()) > max;
}

pub fn is_ws(b: u8) -> bool {
    return b == 32 || (b >= 9 && b <= 13);
}

// the first non-white byte of t[a..b] (b when none)
fn trim_lo(t: &str, a: usize, b: usize) -> usize {
    let t = t.as_bytes();
    let mut i: usize = a;
    while i < b && is_ws(t[i]) {
        i = i + 1;
    }
    return i;
}

// the end of t[lo..b] without its trailing white bytes
fn trim_hi(t: &str, lo: usize, b: usize) -> usize {
    let t = t.as_bytes();
    let mut i: usize = b;
    while i > lo && is_ws(t[i - 1]) {
        i = i - 1;
    }
    return i;
}

// t[a..b] starts / ends with "```"
fn fence_at(t: &str, at: usize) -> bool {
    let t = t.as_bytes();
    return t[at] == 96 && t[at + 1] == 96 && t[at + 2] == 96;
}

// the first byte `c` in t[a..b], -1 when none
fn first_byte(t: &str, c: u8, a: usize, b: usize) -> i64 {
    let t = t.as_bytes();
    let mut i: usize = a;
    while i < b {
        if t[i] == c {
            return i as i64;
        }
        i = i + 1;
    }
    return -1;
}

// stripFence(raw) (l139)
pub fn strip_fence(raw: &str) -> String {
    let mut lo: usize = trim_lo(raw, 0, raw.len());
    let mut hi: usize = trim_hi(raw, lo, raw.len());
    if hi - lo >= 3 && fence_at(raw, lo) {
        let newline: i64 = first_byte(raw, 10, lo, hi);
        if newline < 0 {
            lo = hi;
        } else {
            lo = trim_lo(raw, newline as usize + 1, hi);
            hi = trim_hi(raw, lo, hi);
        }
    }
    if hi - lo >= 3 && fence_at(raw, hi - 3) {
        hi = hi - 3;
        lo = trim_lo(raw, lo, hi);
        hi = trim_hi(raw, lo, hi);
    }
    if raw.is_char_boundary(lo) && raw.is_char_boundary(hi) {
        return raw[lo..hi].to_string();
    }
    return String::new();
}

// text.lastIndexOf(needle) over bytes
fn last_index_of(text: &str, needle: &str) -> i64 {
    let t = text.as_bytes();
    let n = needle.as_bytes();
    if n.len() > t.len() {
        return -1;
    }
    let mut i: usize = t.len() - n.len() + 1;
    while i > 0 {
        i = i - 1;
        let mut k: usize = 0;
        while k < n.len() && t[i + k] == n[k] {
            k = k + 1;
        }
        if k == n.len() {
            return i as i64;
        }
    }
    return -1;
}

// text.indexOf(needle, from) over bytes
fn index_of(text: &str, needle: &str, from: usize) -> i64 {
    let t = text.as_bytes();
    let n = needle.as_bytes();
    let mut i: usize = from;
    while i + n.len() <= t.len() {
        let mut k: usize = 0;
        while k < n.len() && t[i + k] == n[k] {
            k = k + 1;
        }
        if k == n.len() {
            return i as i64;
        }
        i = i + 1;
    }
    return -1;
}

// `<<<${REPORT_MARKER} ${REPORT_VERSION} ${runId}>>>` (l154)
fn marker_of(run_id: &str) -> String {
    let mut m = String::with_capacity(run_id.len() + 21);
    m.push_str("<<<");
    m.push_str(report_marker());
    m.push(' ');
    m.push_str(report_version());
    m.push(' ');
    m.push_str(run_id);
    m.push_str(">>>");
    return m;
}

// the frame of parseReport (l151..166) as byte offsets into text: state parse 0 / unstructured 1 / empty 2, whole =
// text[lo..hi], before = text[..at], candidate = text[cand_lo..cand_hi], tail = text[tail_lo..]
pub struct Frame {
    pub state: i64,
    pub lo: usize,
    pub hi: usize,
    pub at: usize,
    pub cand_lo: usize,
    pub cand_hi: usize,
    pub tail_lo: usize,
}

fn report_frame(text: &str, run_id: &str) -> Frame {
    let n = text.len();
    let lo = trim_lo(text, 0, n);
    let hi = trim_hi(text, lo, n);
    let mut f = Frame { state: 1, lo: lo, hi: hi, at: 0, cand_lo: 0, cand_hi: 0, tail_lo: 0 };
    if hi == lo {
        f.state = 2;
    }
    if run_id.len() as i64 > MAX_TEXT {
        return f;
    }
    let marker = marker_of(run_id);
    let at = last_index_of(text, &marker);
    if at < 0 {
        return f;
    }
    let after = at as usize + marker.len();
    let end_at = index_of(text, report_end(), after);
    let mut cand_hi = n;
    let mut tail_lo = n;
    if end_at >= 0 {
        cand_hi = end_at as usize;
        tail_lo = end_at as usize + report_end().len();
    }
    f.state = 1;
    if units(text, after, cand_hi) > report_limit_raw() {
        return f;
    }
    f.state = 0;
    f.at = at as usize;
    f.cand_lo = after;
    f.cand_hi = cand_hi;
    f.tail_lo = tail_lo;
    return f;
}

// parse 0 / unstructured 1 / empty 2
pub fn report_frame_state(text: &str, run_id: &str) -> i64 {
    return report_frame(text, run_id).state;
}

// whole = text.trim(): the body of every unstructured / empty return and of a parse that the host rejects
pub fn report_frame_body(text: &str, run_id: &str) -> String {
    let f = report_frame(text, run_id);
    if text.is_char_boundary(f.lo) && text.is_char_boundary(f.hi) {
        return text[f.lo..f.hi].to_string();
    }
    return String::new();
}

// stripFence(candidate): the text JSON.parse reads ('' unless parse)
pub fn report_frame_json(text: &str, run_id: &str) -> String {
    let f = report_frame(text, run_id);
    if f.state == 0 && text.is_char_boundary(f.cand_lo) && text.is_char_boundary(f.cand_hi) {
        return strip_fence(&text[f.cand_lo..f.cand_hi]);
    }
    return String::new();
}

// before ('' unless parse)
pub fn report_frame_before(text: &str, run_id: &str) -> String {
    let f = report_frame(text, run_id);
    if f.state == 0 && text.is_char_boundary(f.at) {
        return text[..f.at].to_string();
    }
    return String::new();
}

// tail ('' unless parse)
pub fn report_frame_tail(text: &str, run_id: &str) -> String {
    let f = report_frame(text, run_id);
    if f.state == 0 && text.is_char_boundary(f.tail_lo) {
        return text[f.tail_lo..].to_string();
    }
    return String::new();
}

// `${before}${tail}`.trim() (l237): the body of a structured report ('' unless parse)
pub fn report_frame_kept(text: &str, run_id: &str) -> String {
    let f = report_frame(text, run_id);
    if f.state != 0 || !text.is_char_boundary(f.at) || !text.is_char_boundary(f.tail_lo) {
        return String::new();
    }
    // trim of before ++ tail, read in place: the white run where they meet is kept only between two non-white parts
    let n = text.len();
    let hi_t = trim_hi(text, f.tail_lo, n);
    let lo_t = trim_lo(text, f.tail_lo, hi_t);
    let lo_b = trim_lo(text, 0, f.at);
    if lo_b == f.at {
        if text.is_char_boundary(lo_t) && text.is_char_boundary(hi_t) {
            return text[lo_t..hi_t].to_string();
        }
        return String::new();
    }
    if lo_t == hi_t {
        let hi_b = trim_hi(text, lo_b, f.at);
        if text.is_char_boundary(lo_b) && text.is_char_boundary(hi_b) {
            return text[lo_b..hi_b].to_string();
        }
        return String::new();
    }
    if !text.is_char_boundary(lo_b) || !text.is_char_boundary(hi_t) {
        return String::new();
    }
    let mut both = String::with_capacity((f.at - lo_b) + (hi_t - f.tail_lo));
    both.push_str(&text[lo_b..f.at]);
    both.push_str(&text[f.tail_lo..hi_t]);
    return both;
}

// runEndOf (l242): status running 0, completed 1, failed 2, timeout 3, stopped 4, interrupted 5, unknown 6 -> end
// ok 0, failed 1, timeout 2, stopped 3, interrupted 4, unknown 5 (reap-failed 6 is never made here)
pub fn run_end_of(status: i64) -> i64 {
    if status == 1 {
        return 0;
    }
    if status == 2 {
        return 1;
    }
    if status == 3 {
        return 2;
    }
    if status == 4 {
        return 3;
    }
    if status == 5 {
        return 4;
    }
    return 5;
}

// judgeRun (l255): end as above; report_state structured 0, unstructured 1, empty 2, legacy 3; reported_outcome done
// 0, partial 1, blocked 2 (read only with has_report); missing_count = report.missing.length. Outcome: none 0, done 1,
// partial 2, blocked 3, empty 4, unstructured 5
fn judge_run(end: i64, report_state: i64, has_report: bool, reported_outcome: i64, missing_count: i64) -> i64 {
    if end != 0 {
        return 0;
    }
    if report_state == 2 {
        return 4;
    }
    if report_state == 0 && has_report {
        if reported_outcome == 0 && missing_count > 0 {
            return 2;
        }
        return reported_outcome + 1;
    }
    return 5;
}

// judgeRun(...).outcome
pub fn judge_run_outcome(end: i64, report_state: i64, has_report: bool, reported_outcome: i64, missing_count: i64) -> i64 {
    return judge_run(end, report_state, has_report, reported_outcome, missing_count);
}

// judgeRun(...).contractMet: only the structured branch sets it, to outcome === 'done'
pub fn judge_run_contract_met(end: i64, report_state: i64, has_report: bool, reported_outcome: i64, missing_count: i64) -> bool {
    return judge_run(end, report_state, has_report, reported_outcome, missing_count) == 1;
}
