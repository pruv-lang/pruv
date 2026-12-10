// LMAP-KN / LMAP-XU hand Rust: the pure parts of the visit history replay (Lair dc75b4738,
// src/desktop/browser/history.ts), written before the Pruv port (README.md has the piece table).
// The host reads the file, splits it into non-empty lines and parses the JSON; it hands each line over as a `Line`.
// The redactUrlQuery block at the end is copied unchanged from bench/l3/textguards (LMAP-XT).
#![allow(dead_code)]
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Who { User, Agent }

// Bad: not JSON, or not an object. Meta: the meta line of this scope. Visit `v`, Title `t`, Other: any other object.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LineKind { Bad, Meta, Visit, Title, Other }

// `ok` is the host's field type check of a `v` or `t` line.
pub struct Line { pub kind: LineKind, pub ok: bool, pub id: String, pub url: String, pub title: String, pub at: i64, pub who: Who }

// Kept(k): a row made by this line; line k supplied its final title.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fate { Kept(usize), Damaged, Header, Skipped, Stopped }

// A kept row: the line that made it, the redacted address and the redacted, clipped title.
pub struct Row { pub line: usize, pub url: String, pub title: String }

pub struct Replay { pub fates: Vec<Fate>, pub rows: Vec<Row>, pub header: bool, pub file_lines: usize, pub need_rewrite: bool }

// ---------------------------------------------------------------- clipTitle, rowBytes
fn utf16_units(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut units = 0;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte < 128 || byte >= 192 {
            units += 1;
            if byte >= 240 {
                units += 1;
            }
        }
        i += 1;
    }
    units
}

pub fn row_units(url: &str, title: &str) -> usize {
    utf16_units(url) + utf16_units(title) + 64
}

// The byte length of the longest prefix of at most 300 UTF-16 units that ends between characters.
fn title_cut(title: &str) -> usize {
    let bytes = title.as_bytes();
    let mut units = 0;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte < 128 || byte >= 192 {
            units += 1;
            if byte >= 240 {
                units += 1;
            }
            if units > 300 {
                return i;
            }
        }
        i += 1;
    }
    i
}

pub fn clip_title(title: &str) -> String {
    let mut out = redact_url_query(title);
    let cut = title_cut(&out);
    out.truncate(cut);
    out
}

// ---------------------------------------------------------------- dropRows, expire, enforceLimits
pub struct RowSize { pub units: usize, pub dropped: bool }

pub struct Kept { pub total: usize, pub rows: Vec<usize> }

pub fn keep_rows(rows: &[RowSize]) -> Kept {
    let mut out = Vec::with_capacity(rows.len());
    let mut total = 0;
    let mut i = 0;
    while i < rows.len() {
        if !rows[i].dropped {
            total += rows[i].units;
            out.push(i);
        }
        i += 1;
    }
    Kept { total, rows: out }
}

pub fn expire_count(ats: &[i64], cutoff: i64) -> usize {
    let mut i = 0;
    while i < ats.len() && ats[i] < cutoff {
        i += 1;
    }
    i
}

const MAX_ROWS: usize = 10000;
const TARGET_ROWS: usize = 9000;
const MAX_UNITS: usize = 8388608;
const TARGET_UNITS: usize = 7340032;

pub fn limit_drop(units: &[usize]) -> usize {
    let n = units.len();
    if n == 0 {
        return 0;
    }
    let mut bytes = units[0];
    let mut i = 1;
    while i < n {
        bytes += units[i];
        i += 1;
    }
    if n <= MAX_ROWS && bytes <= MAX_UNITS {
        return 0;
    }
    let mut drop = 0;
    while drop < n {
        if n - drop <= TARGET_ROWS && bytes <= TARGET_UNITS {
            return drop;
        }
        if units[drop] <= bytes {
            bytes -= units[drop];
        } else {
            bytes = 0;
        }
        drop += 1;
    }
    drop
}

// ---------------------------------------------------------------- parse
// The longest text redact_url_query takes (16 GiB, past the file limit); replay drops a longer line.
const TEXT_MAX: usize = 17179869184;

pub fn replay(lines: &[Line], cutoff: i64, ends_newline: bool) -> Replay {
    let n = lines.len();
    let mut fates = Vec::with_capacity(n);
    let mut rows: Vec<Row> = Vec::new();
    let mut by_id: HashMap<&str, usize> = HashMap::new();
    let mut header = false;
    let mut damaged = !ends_newline;
    let mut stopped = false;
    let mut file_lines = 0;
    let mut i = 0;
    while i < n {
        let line = &lines[i];
        let mut fate = Fate::Skipped;
        if stopped {
            fate = Fate::Stopped;
        } else if line.kind == LineKind::Bad {
            damaged = true;
            fate = Fate::Damaged;
        } else if !header {
            if line.kind == LineKind::Meta {
                header = true;
                fate = Fate::Header;
            } else {
                stopped = true;
                fate = Fate::Stopped;
            }
        } else {
            file_lines += 1;
            if line.kind == LineKind::Visit {
                if !line.ok || by_id.contains_key(line.id.as_str()) || line.at < cutoff
                    || line.url.len() > TEXT_MAX || line.title.len() > TEXT_MAX {
                    damaged = true;
                    fate = Fate::Damaged;
                } else {
                    let url = redact_url_query(&line.url);
                    let title = clip_title(&line.title);
                    if url != line.url || title != line.title {
                        damaged = true;
                    }
                    by_id.insert(&line.id, rows.len());
                    rows.push(Row { line: i, url, title });
                    fate = Fate::Kept(i);
                }
            } else if line.kind == LineKind::Title {
                if line.ok && line.title.len() <= TEXT_MAX {
                    match by_id.get(line.id.as_str()) {
                        Some(&row) => {
                            let title = clip_title(&line.title);
                            if title != line.title {
                                damaged = true;
                            }
                            rows[row].title = title;
                            fates[rows[row].line] = Fate::Kept(i);
                        }
                        None => {}
                    }
                }
            } else {
                damaged = true;
                fate = Fate::Damaged;
            }
        }
        fates.push(fate);
        i += 1;
    }
    let need_rewrite = !header || damaged || file_lines > rows.len() * 2;
    Replay { fates, rows, header, file_lines, need_rewrite }
}

// ---------------------------------------------------------------- applyRemove
pub struct Visit { pub id: String, pub who: Who, pub at: i64 }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Range { All, Hour, Day, Week, Month }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Removal { BrokenNone, BrokenDrop, Done, Flush, Rewrite }

pub fn remove_by_ids(rows: &[Visit], wanted: &[String]) -> Vec<usize> {
    let mut set: HashSet<&str> = HashSet::new();
    let mut i = 0;
    while i < wanted.len() {
        set.insert(&wanted[i]);
        i += 1;
    }
    let mut out = Vec::new();
    i = 0;
    while i < rows.len() {
        if set.contains(rows[i].id.as_str()) {
            out.push(i);
        }
        i += 1;
    }
    out
}

// None for `all`: no lower bound.
fn range_ms(range: Range) -> Option<i64> {
    match range {
        Range::All => None,
        Range::Hour => Some(3600000),
        Range::Day => Some(86400000),
        Range::Week => Some(604800000),
        Range::Month => Some(2419200000),
    }
}

fn who_matches(wanted: Option<Who>, who: Who) -> bool {
    match wanted {
        Some(w) => w == who,
        None => true,
    }
}

// `who` None is the TS 'all'.
pub fn remove_by_range(rows: &[Visit], who: Option<Who>, range: Range, now: i64) -> Vec<usize> {
    let span = range_ms(range);
    let mut out = Vec::new();
    let mut i = 0;
    while i < rows.len() {
        let recent = match span {
            Some(ms) => rows[i].at >= now - ms,
            None => true,
        };
        if who_matches(who, rows[i].who) && recent {
            out.push(i);
        }
        i += 1;
    }
    out
}

pub fn remove_outcome(broken: bool, selected: usize, need_rewrite: bool, buffered: bool) -> Removal {
    if broken {
        if selected == 0 {
            return Removal::BrokenNone;
        }
        return Removal::BrokenDrop;
    }
    if selected == 0 {
        if !need_rewrite && !buffered {
            return Removal::Done;
        }
        return Removal::Flush;
    }
    Removal::Rewrite
}

// ---------------------------------------------------------------- redactUrlQuery (copied from bench/l3/textguards)
// The same set on UTF-8 bytes: the byte length of the white space character that starts at `i`, or 0.
fn space_at(s: &[u8], i: usize) -> usize {
    let n = s.len();
    let c = s[i];
    if (9..=13).contains(&c) || c == 32 {
        return 1;
    }
    if c == 0xC2 && i + 1 < n && s[i + 1] == 0xA0 {
        return 2;
    }
    if i + 2 < n {
        let (d, e) = (s[i + 1], s[i + 2]);
        if (c == 0xE1 && d == 0x9A && e == 0x80)
            || (c == 0xE2 && d == 0x80 && (e <= 0x8A || e == 0xA8 || e == 0xA9 || e == 0xAF))
            || (c == 0xE2 && d == 0x81 && e == 0x9F)
            || (c == 0xE3 && d == 0x80 && e == 0x80)
            || (c == 0xEF && d == 0xBB && e == 0xBF)
        {
            return 3;
        }
    }
    0
}

// TextDecoder('utf-8', { fatal: true }) on the bytes after the BOM: the text, or None on invalid UTF-8.
fn text_of(b: &[u8]) -> Option<String> {
    match std::str::from_utf8(b) {
        Ok(t) => Some(t.to_owned()),
        Err(_) => None,
    }
}

fn lower(c: u8) -> u8 {
    if (65..=90).contains(&c) { c + 32 } else { c }
}

// s[at..at + lit.len()] equals the lower-case ASCII `lit` with ASCII case folding (`/i` without `u`).
fn ci_at(s: &[u8], at: usize, hi: usize, lit: &str) -> bool {
    let l = lit.as_bytes();
    if at + l.len() > hi {
        return false;
    }
    let mut k = 0;
    while k < l.len() {
        if lower(s[at + k]) != l[k] {
            return false;
        }
        k += 1;
    }
    true
}

// The first `c` in s[lo..hi].
fn byte_pos(s: &[u8], lo: usize, hi: usize, c: u8) -> Option<usize> {
    let mut k = lo;
    while k < hi {
        if s[k] == c {
            return Some(k);
        }
        k += 1;
    }
    None
}

// `[\w-]` without the `u` flag: ASCII only.
fn name_byte(c: u8) -> bool {
    (48..=57).contains(&c) || (65..=90).contains(&c) || (97..=122).contains(&c) || c == 95 || c == 45
}

// s[lo..hi] is the lower-case ASCII `lit` with ASCII case folding.
fn ci_word(s: &[u8], lo: usize, hi: usize, lit: &str) -> bool {
    hi - lo == lit.len() && ci_at(s, lo, hi, lit)
}

// The word alternatives of SECRET_QUERY that may follow a `[\w-]*[_-]` prefix.
fn secret_word(s: &[u8], lo: usize, hi: usize) -> bool {
    ci_word(s, lo, hi, "token") || ci_word(s, lo, hi, "key") || ci_word(s, lo, hi, "secret")
        || ci_word(s, lo, hi, "auth") || ci_word(s, lo, hi, "authorization") || ci_word(s, lo, hi, "session")
        || ci_word(s, lo, hi, "sessionid") || ci_word(s, lo, hi, "sid") || ci_word(s, lo, hi, "code")
        || ci_word(s, lo, hi, "sig") || ci_word(s, lo, hi, "signature") || ci_word(s, lo, hi, "credential")
        || ci_word(s, lo, hi, "otp") || ci_word(s, lo, hi, "jwt") || ci_word(s, lo, hi, "password")
        || ci_word(s, lo, hi, "passwd") || ci_word(s, lo, hi, "passcode") || ci_word(s, lo, hi, "pwd")
        || ci_word(s, lo, hi, "pass") || ci_word(s, lo, hi, "apikey")
}

// The alternatives of SECRET_QUERY that must be the whole name.
fn secret_compound(s: &[u8], lo: usize, hi: usize) -> bool {
    ci_word(s, lo, hi, "accesstoken") || ci_word(s, lo, hi, "refreshtoken") || ci_word(s, lo, hi, "idtoken")
        || ci_word(s, lo, hi, "authcode") || ci_word(s, lo, hi, "authorizationcode")
        || ci_word(s, lo, hi, "verificationcode") || ci_word(s, lo, hi, "clientsecret")
}

// SECRET_QUERY.test(name). No word holds `_` or `-`, so the word of the first alternative is the part after the last one.
fn secret_query_name(name: &str) -> bool {
    let s = name.as_bytes();
    let n = s.len();
    if secret_compound(s, 0, n) {
        return true;
    }
    let mut cut = n;
    while cut > 0 && s[cut - 1] != 95 && s[cut - 1] != 45 {
        cut -= 1;
    }
    if !secret_word(s, cut, n) {
        return false;
    }
    let mut k = 0;
    while k < cut {
        if !name_byte(s[k]) {
            return false;
        }
        k += 1;
    }
    true
}

fn hex_value(c: u8) -> Option<usize> {
    if (48..=57).contains(&c) {
        return Some((c - 48) as usize);
    }
    if (65..=70).contains(&c) {
        return Some((c - 55) as usize);
    }
    if (97..=102).contains(&c) {
        return Some((c - 87) as usize);
    }
    None
}

// decodeURIComponent(name); None where it throws (a `%` without two hex digits, or bytes that are not UTF-8).
fn decode_name(name: &str) -> Option<String> {
    let s = name.as_bytes();
    let n = s.len();
    let mut buf = vec![0u8; n];
    let mut k = 0;
    let mut i = 0;
    while i < n {
        if s[i] == 37 {
            if n - i < 3 {
                return None;
            }
            match hex_value(s[i + 1]) {
                Some(h) => match hex_value(s[i + 2]) {
                    Some(l) => buf[k] = (h * 16 + l) as u8,
                    None => return None,
                },
                None => return None,
            }
            i += 3;
        } else {
            buf[k] = s[i];
            i += 1;
        }
        k += 1;
    }
    text_of(&buf[..k])
}

// The test of the replace callback: the name is decoded only when it holds `%`, and stays raw when decoding throws.
fn masked_name(name: &str) -> bool {
    let s = name.as_bytes();
    match byte_pos(s, 0, s.len(), 37) {
        Some(_) => match decode_name(name) {
            Some(decoded) => return secret_query_name(&decoded),
            None => {}
        },
        None => {}
    }
    secret_query_name(name)
}

// s[lo..hi] holds a JS `\s` character.
fn has_space(s: &[u8], lo: usize, hi: usize) -> bool {
    let mut k = lo;
    while k < hi {
        if space_at(s, k) > 0 {
            return true;
        }
        k += 1;
    }
    false
}

// QUERY_PAIR on the `&` segment url[lo..hi]: where its `=` is, when the value is to be masked.
fn pair_mask(url: &str, lo: usize, hi: usize) -> Option<usize> {
    let s = url.as_bytes();
    match byte_pos(s, lo, hi, 61) {
        Some(eq) => {
            if eq > lo && !has_space(s, lo, eq) && masked_name(&url[lo..eq]) {
                return Some(eq);
            }
            None
        }
        None => None,
    }
}

// redactUrlQuery, appended to `out`. Text between masked values is copied in one piece.
fn redact_query_into(url: &str, out: &mut String) {
    let s = url.as_bytes();
    let n = s.len();
    let query;
    match byte_pos(s, 0, n, 63) {
        Some(q) => query = q,
        None => {
            out.push_str(url);
            return;
        }
    }
    let mut end = n;
    match byte_pos(s, 0, n, 35) {
        Some(f) => {
            if f < query {
                out.push_str(url);
                return;
            }
            end = f;
        }
        None => {}
    }
    let mut run = 0;
    let mut lo = query + 1;
    while lo <= end {
        let mut hi = end;
        match byte_pos(s, lo, end, 38) {
            Some(a) => hi = a,
            None => {}
        }
        match pair_mask(url, lo, hi) {
            Some(eq) => {
                out.push_str(&url[run..eq + 1]);
                out.push_str("***");
                run = hi;
            }
            None => {}
        }
        lo = hi + 1;
    }
    out.push_str(&url[run..n]);
}

pub fn redact_url_query(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    redact_query_into(url, &mut out);
    out
}
