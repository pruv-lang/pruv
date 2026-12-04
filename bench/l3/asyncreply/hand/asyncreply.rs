// LMAP-BC hand Rust: Lair 5a1b2e62 src/shared/async-reply.ts (OPEN, CLOSE, ITEM_KIND, QUESTION_BYTES, clipQuestion,
// buildAsyncReply), the reference the Pruv port (root.pruv) follows fn by fn. Constants are fns (LMAPAL-G2). The
// entries list `AsyncReplyEntry[]` as per-field columns (LMAPAM-P1). Text is UTF-8; JS `.length` counts UTF-16 units
// and is counted by hand. `trim()` is ASCII here (README KD-1).
#![allow(dead_code)]
use std::fmt::Write;

pub fn open() -> &'static str {
    "<send_user_message_question_reply>"
}

pub fn close() -> &'static str {
    "</send_user_message_question_reply>"
}

pub fn item_kind() -> &'static str {
    "request_user_input_async"
}

pub fn question_bytes() -> i64 {
    512
}

// the ASCII part of the JS `trim()` set (KD-1)
fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

// `text.trim()` as a byte range
fn trim_lo(t: &[u8]) -> usize {
    let mut lo = 0;
    while lo < t.len() && is_space(t[lo]) {
        lo += 1;
    }
    lo
}

fn trim_hi(t: &[u8], lo: usize) -> usize {
    let mut hi = t.len();
    while hi > lo && is_space(t[hi - 1]) {
        hi -= 1;
    }
    hi
}

// `text.length`: UTF-16 units, one per char below U+10000 and two above (a lead byte >= 0xF0).
fn utf16_len(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut units: i64 = 0;
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if c >= 0xF0 {
            units += 2;
        } else if c < 0x80 || c >= 0xC0 {
            units += 1;
        }
        k += 1;
    }
    units
}

// `question.replace(/[\r\n]/g, ' ')`
fn flatten(question: &str) -> String {
    let b = question.as_bytes();
    let mut out = String::with_capacity(b.len());
    let mut run = 0;
    let mut k = 0;
    while k < b.len() {
        if b[k] == 10 || b[k] == 13 {
            out.push_str(&question[run..k]);
            out.push_str(" ");
            run = k + 1;
        }
        k += 1;
    }
    out.push_str(&question[run..]);
    out
}

// the TS size rule of the char a byte starts: 4 for a pair (lead >= 0xF0), 1 below 0x80, 2 below 0x800 (lead below
// 0xE0), else 3; 0 for a continuation byte (no char starts there)
fn utf8_size(c: u8) -> i64 {
    if c >= 0xF0 {
        4
    } else if c < 0x80 {
        1
    } else if c < 0xC0 {
        0
    } else if c < 0xE0 {
        2
    } else {
        3
    }
}

// The code point walk: `bytes` before the char at `k`; the first char that does not fit ends the cut. In UTF-8 the
// TS `end` (UTF-16 units) is the byte offset `k` of that char.
fn cut_bytes(flat: &str) -> usize {
    let b = flat.as_bytes();
    let mut bytes: i64 = 0;
    let mut k = 0;
    while k < b.len() {
        let size = utf8_size(b[k]);
        if size != 0 && bytes + size > question_bytes() {
            return k;
        }
        bytes += size;
        k += 1;
    }
    k
}

// clipQuestion: CR / LF to spaces, then at most QUESTION_BYTES UTF-8 bytes, cut on a char boundary
pub fn clip_question(question: &str) -> String {
    let mut flat = flatten(question);
    if utf16_len(&flat) * 3 <= question_bytes() {
        return flat;
    }
    let end = cut_bytes(&flat);
    flat.truncate(end);
    flat
}

fn hex_digit(d: i64) -> char {
    (if d < 10 { 48 + d } else { 87 + d }) as u8 as char
}

// `\u` and four lowercase hex digits, as JSON.stringify writes a control char
fn push_unit(mut out: String, u: i64) -> String {
    out.push_str("\\u");
    out.push(hex_digit(u / 4096));
    out.push(hex_digit(u / 256 % 16));
    out.push(hex_digit(u / 16 % 16));
    out.push(hex_digit(u % 16));
    out
}

// The body of a JSON.stringify string: `"` `\` and the controls escaped (\b \t \n \f \r short), the rest as is.
fn push_json_text(mut out: String, t: &str) -> String {
    let b = t.as_bytes();
    let mut run = 0;
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if c < 32 || c == 34 || c == 92 {
            out.push_str(&t[run..k]);
            if c == 34 {
                out.push_str("\\\"");
            } else if c == 92 {
                out.push_str("\\\\");
            } else if c == 8 {
                out.push_str("\\b");
            } else if c == 9 {
                out.push_str("\\t");
            } else if c == 10 {
                out.push_str("\\n");
            } else if c == 12 {
                out.push_str("\\f");
            } else if c == 13 {
                out.push_str("\\r");
            } else {
                out = push_unit(out, c as i64);
            }
            run = k + 1;
        }
        k += 1;
    }
    out.push_str(&t[run..]);
    out
}

// JSON.stringify([ITEM_KIND, itemId, index]) (an integer index, README KD-3)
fn item_id_json(kind: &str, item_id: &str, index: i64) -> String {
    let mut id = String::with_capacity(kind.len() + item_id.len() + 28);
    id.push_str("[\"");
    id = push_json_text(id, kind);
    id.push_str("\",\"");
    id = push_json_text(id, item_id);
    id.push_str("\",");
    write!(id, "{}", index).unwrap();
    id.push(']');
    id
}

// the trimmed answer `answer[lo..hi]` as a JSON string body
fn push_answer(out: String, answer: &str, lo: usize, hi: usize) -> String {
    push_json_text(out, &answer[lo..hi])
}

// buildAsyncReply: one `{"answer","question","questionItemId"}` row per entry with a non-blank answer, the rows as a
// JSON array between OPEN and CLOSE lines; '' when no row is left.
pub fn build_async_reply(item_ids: &[String], indexes: &[i64], questions: &[String], answers: &[String]) -> String {
    let kind = item_kind();
    let mut out = String::new();
    let mut rows: i64 = 0;
    let mut k = 0;
    while k < answers.len() {
        let a = answers[k].as_bytes();
        let lo = trim_lo(a);
        let hi = trim_hi(a, lo);
        if lo < hi {
            if rows == 0 {
                out.push_str(open());
                out.push_str("\n[");
            } else {
                out.push(',');
            }
            out.push_str("{\"answer\":\"");
            out = push_answer(out, &answers[k], lo, hi);
            out.push_str("\",\"question\":\"");
            let question = clip_question(&questions[k]);
            out = push_json_text(out, &question);
            out.push_str("\",\"questionItemId\":\"");
            let id = item_id_json(kind, &item_ids[k], indexes[k]);
            out = push_json_text(out, &id);
            out.push_str("\"}");
            rows += 1;
        }
        k += 1;
    }
    if rows == 0 {
        return out;
    }
    out.push_str("]\n");
    out.push_str(close());
    out
}
