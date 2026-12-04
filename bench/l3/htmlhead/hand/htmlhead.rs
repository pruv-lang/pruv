// LMAP-AF hand Rust: Lair 657ef63e src/backend/canvas-scrollbar.ts (canvasStyleOffset, canvasStyleFor,
// CANVAS_STYLE_SCAN, CANVAS_SCROLLBAR_STYLE) and src/backend/svg-image.ts (whole file).
// Written first; root.pruv follows its structure. Positions are i64 so the null / -1 sentinels of the TS stay as
// they are (`number | null` -> Option<i64>). `Number(text)` is the trusted crate `jsnum` (LMAPAF-G1).

// ---------------------------------------------------------------- canvas-scrollbar.ts

// CANVAS_SCROLLBAR_STYLE is fixed input bytes (harness / judge); the entry returns only "insert" (bool).

/// Bytes of the file head scanned for the insert position.
const CANVAS_STYLE_SCAN: i64 = 1024;

pub fn canvas_style_scan() -> i64 {
    CANVAS_STYLE_SCAN
}

/// ASCII lower case. Latin-1 / UTF-8 bytes >= 0x80 never equal an ASCII literal byte, so this is exact for
/// `toLowerCase()` compared with the ASCII literals below.
fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 { b + 32 } else { b }
}

/// canvasStyleFor: whether the canvas style is inserted (`type.toLowerCase().startsWith('text/html')`).
pub fn canvas_style_for(ty: &str) -> bool {
    let t = ty.as_bytes();
    let lit: &[u8] = b"text/html";
    if t.len() < lit.len() {
        return false;
    }
    let mut k = 0;
    while k < lit.len() {
        if lower(t[k]) != lit[k] {
            return false;
        }
        k += 1;
    }
    true
}

/// ' \t\r\n\f'
fn html_space(b: u8) -> bool {
    b == 32 || b == 9 || b == 13 || b == 10 || b == 12
}

/// `text.indexOf(pat, from)` on bytes; -1 when absent.
fn index_of(t: &[u8], pat: &[u8], from: i64) -> i64 {
    let n = t.len() as i64;
    let m = pat.len() as i64;
    let mut i = from;
    while i + m <= n {
        let mut k = 0;
        while k < m && t[(i + k) as usize] == pat[k as usize] {
            k += 1;
        }
        if k == m {
            return i;
        }
        i += 1;
    }
    -1
}

/// match: 1 when `lit` is at pos (case-insensitive), 0 when not, -1 when cut at the head end (complete false).
fn match_at(t: &[u8], complete: bool, lit: &[u8], pos: i64) -> i64 {
    let n = t.len() as i64;
    let m = lit.len() as i64;
    let avail = if n - pos < m { n - pos } else { m };
    let mut k = 0;
    while k < avail {
        if lower(t[(pos + k) as usize]) != lit[k as usize] {
            return 0;
        }
        k += 1;
    }
    if avail == m {
        return 1;
    }
    if complete { 0 } else { -1 }
}

/// skip: the position after spaces and comments; None when cut (complete false) or a comment does not end.
fn skip(t: &[u8], complete: bool, from: i64) -> Option<i64> {
    let n = t.len() as i64;
    let mut pos = from;
    loop {
        while pos < n && html_space(t[pos as usize]) {
            pos += 1;
        }
        if pos >= n {
            return if complete { Some(pos) } else { None };
        }
        let found = match_at(t, complete, b"<!--", pos);
        if found < 0 {
            return None;
        }
        if found == 0 {
            return Some(pos);
        }
        let close = index_of(t, b"-->", pos + 4);
        if close < 0 {
            return None;
        }
        pos = close + 3;
    }
}

/// tagEnd: for `lit` = "<name", the position after the first '>' outside quotes; -1 when not that tag; None when
/// unknown.
fn tag_end(t: &[u8], complete: bool, lit: &[u8], pos: i64) -> Option<i64> {
    let n = t.len() as i64;
    let found = match_at(t, complete, lit, pos);
    if found < 0 {
        return None;
    }
    if found == 0 {
        return Some(-1);
    }
    let mut at = pos + lit.len() as i64;
    if at >= n {
        return if complete { Some(-1) } else { None };
    }
    let c = t[at as usize];
    if !(html_space(c) || c == b'>' || c == b'/') {
        return Some(-1);
    }
    let mut quote: u8 = 0;
    while at < n {
        let ch = t[at as usize];
        if quote != 0 {
            if ch == quote {
                quote = 0;
            }
        } else if ch == b'"' || ch == b'\'' {
            quote = ch;
        } else if ch == b'>' {
            return Some(at + 1);
        }
        at += 1;
    }
    None
}

/// canvasStyleOffset: the byte position to insert at, or None (do not insert).
pub fn canvas_style_offset(head: &[u8], complete: bool) -> Option<i64> {
    let n = head.len() as i64;
    let mut pos: i64 = 0;
    if n >= 3 && head[0] == 0xEF && head[1] == 0xBB && head[2] == 0xBF {
        pos = 3;
    } else if !complete && n < 3 && (n < 1 || head[0] == 0xEF) && (n < 2 || head[1] == 0xBB) {
        return None;
    }
    pos = skip(head, complete, pos)?;
    let doctype = match_at(head, complete, b"<!doctype", pos);
    if doctype < 0 {
        return None;
    }
    if doctype > 0 {
        let end = index_of(head, b">", pos + 9);
        if end < 0 {
            return None;
        }
        pos = skip(head, complete, end + 1)?;
    }
    let html = tag_end(head, complete, b"<html", pos)?;
    if html < 0 {
        return Some(pos);
    }
    pos = skip(head, complete, html)?;
    let head_end = tag_end(head, complete, b"<head", pos)?;
    Some(if head_end < 0 { pos } else { head_end })
}

// ---------------------------------------------------------------- svg-image.ts

/// Largest SVG taken as a reply image.
const SVG_LIMIT: i64 = 1024 * 1024;
// DEFAULT_BOX 300x150 and MAX_RATIO 20 are inline f64 literals, as in root.pruv (LG-5).

pub fn svg_limit() -> i64 {
    SVG_LIMIT
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SvgBox {
    pub width: f64,
    pub height: f64,
}

/// XML space (SP, TAB, CR, LF).
fn space(code: u8) -> bool {
    code == 0x20 || code == 0x09 || code == 0x0d || code == 0x0a
}

/// svgCandidateHead: after a UTF-8 BOM and spaces the first byte is '<'.
pub fn svg_candidate_head(head: &[u8]) -> bool {
    let n = head.len();
    let mut at = if n >= 3 && head[0] == 0xef && head[1] == 0xbb && head[2] == 0xbf { 3 } else { 0 };
    while at < n && space(head[at]) {
        at += 1;
    }
    at < n && head[at] == 0x3c
}

/// positive: finite and > 0.
fn positive(value: f64) -> Option<f64> {
    if value.is_finite() && value > 0.0 { Some(value) } else { None }
}

/// JS `\s` / `trim()` below U+0080 (KD-1: the TS also trims Unicode spaces).
fn js_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

fn trim_lo(t: &[u8], lo: i64, hi: i64) -> i64 {
    let mut i = lo;
    while i < hi && js_space(t[i as usize]) {
        i += 1;
    }
    i
}

fn trim_hi(t: &[u8], lo: i64, hi: i64) -> i64 {
    let mut i = hi;
    while i > lo && js_space(t[(i - 1) as usize]) {
        i -= 1;
    }
    i
}

/// `t[at..]` starts with `p` (case-sensitive).
fn starts(t: &[u8], at: i64, p: &[u8]) -> bool {
    let n = t.len() as i64;
    let m = p.len() as i64;
    if at + m > n {
        return false;
    }
    let mut k = 0;
    while k < m {
        if t[(at + k) as usize] != p[k as usize] {
            return false;
        }
        k += 1;
    }
    true
}

/// `t[lo..hi]` equals `p`.
fn span_eq(t: &[u8], lo: i64, hi: i64, p: &[u8]) -> bool {
    hi - lo == p.len() as i64 && starts(t, lo, p)
}

/// Number(text) through the trusted crate; callers pass the value span.
fn num_at(text: &[u8]) -> f64 {
    jsnum::number(text)
}

/// width / height value (`lo < 0`: attribute absent). Unitless or px only.
fn length(t: &[u8], lo: i64, hi: i64) -> Option<f64> {
    if lo < 0 {
        return None;
    }
    let a = trim_lo(t, lo, hi);
    let mut b = trim_hi(t, a, hi);
    if b - a >= 2 && t[(b - 2) as usize] == b'p' && t[(b - 1) as usize] == b'x' {
        b -= 2;
    }
    if a == b {
        return None;
    }
    let mut i = a;
    while i < b {
        let c = t[i as usize];
        if !((c >= b'0' && c <= b'9') || c == b'.' || c == b'e' || c == b'E' || c == b'+' || c == b'-') {
            return None;
        }
        i += 1;
    }
    positive(num_at(&t[a as usize..b as usize]))
}

/// `/<!entity/i.test(text)`: ASCII case-free search.
fn has_entity(t: &[u8]) -> bool {
    let lit: &[u8] = b"<!entity";
    let n = t.len() as i64;
    let mut i: i64 = 0;
    while i + 8 <= n {
        let mut k = 0;
        while k < 8 && lower(t[(i + k) as usize]) == lit[k as usize] {
            k += 1;
        }
        if k == 8 {
            return true;
        }
        i += 1;
    }
    false
}

/// viewBox separator `[\s,]` (ASCII \s, KD-1).
fn sep(b: u8) -> bool {
    js_space(b) || b == b','
}

/// svgImage: the box to draw when the SVG is a candidate, else None.
fn svg_image(bytes: &[u8]) -> Option<SvgBox> {
    let end = bytes.len() as i64;
    if end == 0 || end > SVG_LIMIT {
        return None;
    }
    if std::str::from_utf8(bytes).is_err() {
        return None;
    }
    if has_entity(bytes) {
        return None;
    }
    // The decoder drops one leading BOM.
    let mut at: i64 = 0;
    if end >= 3 && bytes[0] == 239 && bytes[1] == 187 && bytes[2] == 191 {
        at = 3;
    }
    loop {
        while at < end && space(bytes[at as usize]) {
            at += 1;
        }
        if starts(bytes, at, b"<?") {
            let close = index_of(bytes, b"?>", at + 2);
            if close < 0 {
                return None;
            }
            at = close + 2;
        } else if starts(bytes, at, b"<!--") {
            let close = index_of(bytes, b"-->", at + 4);
            if close < 0 {
                return None;
            }
            at = close + 3;
        } else if starts(bytes, at, b"<!DOCTYPE") {
            let close = index_of(bytes, b">", at + 9);
            if close < 0 || index_of(&bytes[..close as usize], b"[", at) >= 0 {
                return None;
            }
            at = close + 1;
        } else {
            break;
        }
    }
    if !starts(bytes, at, b"<svg") {
        return None;
    }
    at += 4;
    if at >= end || !(space(bytes[at as usize]) || bytes[at as usize] == b'>' || bytes[at as usize] == b'/') {
        return None;
    }
    let mut view_lo: i64 = -1;
    let mut view_hi: i64 = -1;
    let mut width_lo: i64 = -1;
    let mut width_hi: i64 = -1;
    let mut height_lo: i64 = -1;
    let mut height_hi: i64 = -1;
    loop {
        while at < end && space(bytes[at as usize]) {
            at += 1;
        }
        if at >= end {
            return None;
        }
        if bytes[at as usize] == b'>' {
            break;
        }
        if bytes[at as usize] == b'/' {
            at += 1;
            continue;
        }
        let name_start = at;
        while at < end && !space(bytes[at as usize]) && bytes[at as usize] != b'=' && bytes[at as usize] != b'>'
            && bytes[at as usize] != b'/'
        {
            at += 1;
        }
        let name_end = at;
        while at < end && space(bytes[at as usize]) {
            at += 1;
        }
        if !(at < end && bytes[at as usize] == b'=') {
            continue;
        }
        at += 1;
        while at < end && space(bytes[at as usize]) {
            at += 1;
        }
        let mut value_lo: i64 = at;
        let mut value_hi: i64 = at;
        if at < end && (bytes[at as usize] == b'"' || bytes[at as usize] == b'\'') {
            let close = if bytes[at as usize] == b'"' {
                index_of(bytes, b"\"", at + 1)
            } else {
                index_of(bytes, b"'", at + 1)
            };
            if close < 0 {
                return None;
            }
            value_lo = at + 1;
            value_hi = close;
            at = close + 1;
        } else {
            while at < end && !space(bytes[at as usize]) && bytes[at as usize] != b'>' {
                at += 1;
            }
            value_hi = at;
        }
        if span_eq(bytes, name_start, name_end, b"viewBox") {
            if view_lo < 0 {
                view_lo = value_lo;
                view_hi = value_hi;
            }
        } else if span_eq(bytes, name_start, name_end, b"width") {
            if width_lo < 0 {
                width_lo = value_lo;
                width_hi = value_hi;
            }
        } else if span_eq(bytes, name_start, name_end, b"height") {
            if height_lo < 0 {
                height_lo = value_lo;
                height_hi = value_hi;
            }
        }
    }
    // viewBox first, then width and height (both), then 300x150.
    let mut have = false;
    let mut w: f64 = 0.0;
    let mut h: f64 = 0.0;
    if view_lo >= 0 {
        // `viewBox.trim().split(/[\s,]+/)`: count the parts, keep the bounds of parts 2 and 3.
        let lo = trim_lo(bytes, view_lo, view_hi);
        let hi = trim_hi(bytes, lo, view_hi);
        let mut count: i64 = 0;
        let mut start = lo;
        let mut p2_lo: i64 = 0;
        let mut p2_hi: i64 = 0;
        let mut p3_lo: i64 = 0;
        let mut p3_hi: i64 = 0;
        let mut i = lo;
        while i < hi {
            if sep(bytes[i as usize]) {
                if count == 2 {
                    p2_lo = start;
                    p2_hi = i;
                } else if count == 3 {
                    p3_lo = start;
                    p3_hi = i;
                }
                count += 1;
                i += 1;
                while i < hi && sep(bytes[i as usize]) {
                    i += 1;
                }
                start = i;
            } else {
                i += 1;
            }
        }
        if count == 3 {
            p3_lo = start;
            p3_hi = hi;
        }
        count += 1;
        if count == 4 {
            let pw = positive(num_at(&bytes[p2_lo as usize..p2_hi as usize]));
            let ph = positive(num_at(&bytes[p3_lo as usize..p3_hi as usize]));
            if let (Some(a), Some(b)) = (pw, ph) {
                have = true;
                w = a;
                h = b;
            }
        }
    }
    if !have {
        let lw = length(bytes, width_lo, width_hi);
        let lh = length(bytes, height_lo, height_hi);
        w = 300.0;
        h = 150.0;
        if let (Some(a), Some(b)) = (lw, lh) {
            w = a;
            h = b;
        }
    }
    if w > h * 20.0 {
        w = h * 20.0;
    } else if h > w * 20.0 {
        h = w * 20.0;
    }
    Some(SvgBox { width: w, height: h })
}

// Entries (LG-26 on rs/llvm, same three in root.pruv): the flag and the two fields.
pub fn svg_image_flag(bytes: &[u8]) -> bool {
    svg_image(bytes).is_some()
}

pub fn svg_image_width(bytes: &[u8]) -> f64 {
    match svg_image(bytes) {
        Some(b) => b.width,
        None => 0.0,
    }
}

pub fn svg_image_height(bytes: &[u8]) -> f64 {
    match svg_image(bytes) {
        Some(b) => b.height,
        None => 0.0,
    }
}
