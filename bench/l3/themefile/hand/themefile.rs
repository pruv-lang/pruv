//! LMAP-AEH hand Rust port of Lair fc7754176 theme file and scene parsing.
#![allow(dead_code)] // Copied callees keep their full enums and helpers.
use serde_json::{Map, Value as Json};

// Copied from bench/l3/themecheck/hand/themecheck.rs (LMAP-AEG).
use std::collections::{HashMap, HashSet};

// Copied unchanged from bench/l3/themeapply/hand/themeapply.rs:4-130 (parse_color and its private fns).
pub struct Rgba { pub ok: bool, pub r: i64, pub g: i64, pub b: i64, pub a: i64 }
struct Decimal { end: usize, micro: i64 }

fn invalid() -> Rgba {
    Rgba { ok: false, r: 0, g: 0, b: 0, a: 0 }
}

fn ascii_space(byte: u8) -> bool {
    byte == 32 || (9 <= byte && byte <= 13)
}

fn skip_space(bytes: &[u8], mut at: usize, end: usize) -> usize {
    while at < end && ascii_space(bytes[at]) { at += 1; }
    at
}

fn fold(byte: u8) -> u8 {
    if 65 <= byte && byte <= 90 { return byte + 32; }
    byte
}

fn hex_digit(byte: u8) -> i64 {
    let lower = fold(byte);
    if 48 <= lower && lower <= 57 { return i64::from(lower - 48); }
    if 97 <= lower && lower <= 102 { return i64::from(lower - 87); }
    -1
}

fn hex_color(bytes: &[u8]) -> Rgba {
    let n = bytes.len();
    if n != 4 && n != 5 && n != 7 && n != 9 { return invalid(); }
    let mut channels = [0, 0, 0, 255];
    let mut at = 1;
    let mut channel = 0;
    while at < n {
        let hi = hex_digit(bytes[at]);
        if hi < 0 { return invalid(); }
        at += 1;
        let mut lo = hi;
        if n >= 7 {
            lo = hex_digit(bytes[at]);
            if lo < 0 { return invalid(); }
            at += 1;
        }
        channels[channel] = hi * 16 + lo;
        channel += 1;
    }
    Rgba { ok: true, r: channels[0], g: channels[1], b: channels[2], a: channels[3] }
}

fn decimal(bytes: &[u8], start: usize, end: usize) -> Decimal {
    let mut at = start;
    let mut whole = 0;
    while at < end && at - start < 3 && 48 <= bytes[at] && bytes[at] <= 57 {
        whole = whole * 10 + i64::from(bytes[at] - 48);
        at += 1;
    }
    let mut micro = whole * 1000000;
    if at < end && bytes[at] == 46 {
        at += 1;
        let first = at;
        let mut weight = 100000;
        while at < end && weight > 0 && 48 <= bytes[at] && bytes[at] <= 57 {
            micro += i64::from(bytes[at] - 48) * weight;
            weight /= 10;
            at += 1;
        }
        if at == first { return Decimal { end: at, micro: -1 }; }
    }
    if at == start { return Decimal { end: at, micro: -1 }; }
    Decimal { end: at, micro }
}

pub fn parse_color(s: &str) -> Rgba {
    let bytes = s.as_bytes();
    let n = bytes.len();
    if n == 0 { return invalid(); }
    if bytes[0] == 35 { return hex_color(bytes); }
    let start = skip_space(bytes, 0, n);
    let mut end = n;
    while end > start && ascii_space(bytes[end - 1]) { end -= 1; }
    if end - start < 6 || end - start > 66 || bytes[end - 1] != 41 { return invalid(); }
    if fold(bytes[start]) != 114 || fold(bytes[start + 1]) != 103 || fold(bytes[start + 2]) != 98 {
        return invalid();
    }
    let mut at = start + 3;
    if fold(bytes[at]) == 97 { at += 1; }
    end -= 1;
    if bytes[at] != 40 || end - at < 2 || end - at > 61 { return invalid(); }
    at = skip_space(bytes, at + 1, end);
    let mut channels = [0, 0, 0, 255];
    let mut comma = false;
    let mut channel = 0;
    while channel < 3 {
        let number = decimal(bytes, at, end);
        if number.micro < 0 || number.micro > 255000000 { return invalid(); }
        channels[channel] = (number.micro + 500000) / 1000000;
        at = skip_space(bytes, number.end, end);
        if channel == 0 { comma = at < end && bytes[at] == 44; }
        if channel < 2 {
            if comma {
                if at == end || bytes[at] != 44 { return invalid(); }
                at = skip_space(bytes, at + 1, end);
            } else if at == number.end {
                return invalid();
            }
        }
        channel += 1;
    }
    if at < end {
        if (comma && bytes[at] != 44) || (!comma && bytes[at] != 47) { return invalid(); }
        at = skip_space(bytes, at + 1, end);
        let alpha = decimal(bytes, at, end);
        if alpha.micro < 0 { return invalid(); }
        at = alpha.end;
        let mut unit = 1000000;
        if at < end && bytes[at] == 37 {
            at += 1;
            unit = 100000000;
        }
        if skip_space(bytes, at, end) != end { return invalid(); }
        let mut micro = alpha.micro;
        if micro > unit { micro = unit; }
        channels[3] = (micro * 255 + unit / 2) / unit;
    }
    Rgba { ok: true, r: channels[0], g: channels[1], b: channels[2], a: channels[3] }
}

// Copied unchanged from bench/l3/actgate/hand/actgate.rs:300-333 and 349-411 (JS trim set and UTF-16 counts, from actionpick).
// UTF-16 length of text[lo..hi] from UTF-8 bytes (4-byte sequences are two units), stopping once past `cap`.
// (copied from bench/l3/actionpick, LMAP-UW)
fn units_over(text: &str, lo: usize, hi: usize, cap: usize) -> bool {
    let b: &[u8] = text.as_bytes();
    let mut units: usize = 0;
    for &c in &b[lo..hi] {
        if c < 128 || c >= 192 {
            units += if c >= 240 { 2 } else { 1 };
            if units > cap { return true; }
        }
    }
    false
}

// UTF-16 prefix cut (copied from actionpick). KD: when `cap` falls inside an astral pair JS keeps the lone high
// surrogate, this drops the char.
fn units_prefix(text: &str, cap: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut cut: usize = 0;
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c: u8 = b[i];
        if c < 128 || c >= 192 {
            if text.is_char_boundary(i) { cut = i; }
            let w: usize = if c >= 240 { 2 } else { 1 };
            if units + w > cap { return cut; }
            units += w;
        }
        i += 1;
    }
    n
}

// JS String.prototype.trim set (copied from bench/l3/actionpick, LMAP-UW, which copied schedpick; `wide` is false here).
fn space_width(text: &str, i: usize, wide: bool) -> usize {
    let b: &[u8] = text.as_bytes();
    let a: u8 = b[i];
    if wide {
        if a < 32 || a == 127 { return 1; }
        if a == 194 && b.len() - i >= 2 && 128 <= b[i + 1] && b[i + 1] <= 159 { return 2; }
    }
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle: u8 = b[i + 1];
        let c: u8 = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    0
}

fn space_before(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    if space_width(text, hi - 1, wide) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2, wide) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3, wide) == 3 { return 3; }
    0
}

fn trim_start(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    let mut start: usize = lo;
    while start < hi {
        let width: usize = space_width(text, start, wide);
        if width == 0 || width > hi - start { break; }
        start += width;
    }
    start
}

fn trim_end(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    let mut end: usize = hi;
    while end > lo {
        let width: usize = space_before(text, lo, end, wide);
        if width == 0 { break; }
        end -= width;
    }
    end
}

// fold(c) == lit at text[at..] for an ASCII lowercase literal.
fn fold_at(b: &[u8], at: usize, lit: &str) -> bool {
    let l: &[u8] = lit.as_bytes();
    if b.len() - at < l.len() { return false; }
    let mut k: usize = 0;
    while k < l.len() {
        let mut c: u8 = b[at + k];
        if 65 <= c && c <= 90 { c += 32; }
        if c != l[k] { return false; }
        k += 1;
    }
    true
}


// Copied unchanged from bench/l3/themeratio/hand/themeratio.rs:1-7, 142-150 and 192-198 (compositeOver, luminance).
mod ratio {
#[derive(Clone, Copy)]
pub struct Rgba {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

pub fn composite_over(top: Rgba, base: Rgba) -> Rgba {
    let a = top.a;
    Rgba {
        r: top.r * a + base.r * (1.0 - a),
        g: top.g * a + base.g * (1.0 - a),
        b: top.b * a + base.b * (1.0 - a),
        a: 1.0,
    }
}

pub fn luminance(color: Rgba) -> f64 {
    fn linear(value: f64) -> f64 {
        let s = value / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    }
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}
}

// ---------------------------------------------------------------- LMAP-AEG: Lair fc7754176 src/logic/theme-values.ts

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pos { Center, Top, Bottom, Left, Right }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit { Cover, Contain, Tile, Center }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Area { Window, Sidebar, Chat, Panel, Target }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Img { Png, Jpeg, Webp }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Header { pub kind: Img, pub width: u32, pub height: u32 }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reject { UnknownKey, BadFormat, OutOfRange, ContrastLow, FontMissing, UnknownIcon }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Color, Length, Number, Choice, Font, FileMap }
pub struct Row { pub kind: Kind, pub min: Option<f64>, pub max: Option<f64>, pub step: Option<f64>, pub min_alpha: Option<f64>, pub options: Vec<String> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FontKey { Local, File, Other }
// One font list element: its single key (Other: not a one-key object), the key's string value ("" when it is not a
// string; a local name is NFC-normalized by the host) and the host verdict that every non-ASCII code point of the name is
// \p{L}, \p{N} or a JS whitespace char.
pub struct FontItem { pub key: FontKey, pub name: String, pub letters: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FontKind { Local, File }
#[derive(Clone, PartialEq, Debug)]
pub struct FontEntry { pub kind: FontKind, pub name: String }
pub enum RawIconName { Text(String), Null, Bool, Number, Array, Object }
pub struct FileMapItem { pub key: String, pub name: RawIconName }
pub struct ParsedFileMap { pub map: HashMap<String, String>, pub bad: bool, pub unknown: bool }
pub enum Val<'a> { Absent, Text(&'a str), Num(f64), List(&'a [FontItem]), Other, Object(&'a [FileMapItem]) }
#[derive(Clone, PartialEq, Debug)]
pub enum Value { Text(String), Num(f64), Fonts(Vec<FontEntry>) }
#[derive(Clone, PartialEq, Debug)]
pub struct WindowVideo { pub file: String, pub name: String, pub bytes: u64 }
#[derive(Clone, PartialEq, Debug)]
pub struct Bg {
    pub image: Option<String>,
    pub opacity: f64,
    pub fit: Fit,
    pub position: Pos,
    pub blur: f64,
    pub source: Option<String>,
    pub video: Option<WindowVideo>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BgField { Opacity, Fit, Position, Blur }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BgBad { pub field: BgField, pub code: Reject }
pub struct BgPatch<'a> { pub opacity: Val<'a>, pub fit: Val<'a>, pub position: Val<'a>, pub blur: Val<'a> }
pub struct PatchEntry<'a> { pub key: &'a str, pub value: Val<'a> }
pub struct PatchResult { pub applied: Vec<(String, Value)>, pub rejected: Vec<(String, Reject)> }

const NAME_MAX: usize = 40;
const FONT_LOCAL_NAME_MAX: usize = 64;
const FONT_LIST_MAX: usize = 4;

// ---- isThemeId / isHashName / isImageName / isFontName / isFontId (:20-25)
fn lower_hex(c: u8) -> bool {
    (48 <= c && c <= 57) || (97 <= c && c <= 102)
}

pub fn is_theme_id(v: &str) -> bool {
    let b: &[u8] = v.as_bytes();
    if b.len() != 14 || b[0] != b't' || b[1] != b'-' { return false; }
    for &c in &b[2..] {
        if !((48 <= c && c <= 57) || (97 <= c && c <= 122)) { return false; }
    }
    true
}

pub fn is_font_id(v: &str) -> bool {
    let b: &[u8] = v.as_bytes();
    if b.len() != 16 { return false; }
    for &c in b {
        if !lower_hex(c) { return false; }
    }
    true
}

// The extension is exactly `text` after the 17-byte "<hash>." head.
fn ext_is(b: &[u8], text: &[u8]) -> bool {
    b.len() == 17 + text.len() && ascii_at(b, 17, text)
}

// `^[0-9a-f]{16}\.(?:ext|..)$`: the extension list is a fixed table.
fn is_hash_name(v: &str, font: bool) -> bool {
    let b: &[u8] = v.as_bytes();
    if b.len() < 18 || b[16] != b'.' { return false; }
    for &c in &b[..16] {
        if !lower_hex(c) { return false; }
    }
    if font { return ext_is(b, b"ttf") || ext_is(b, b"otf") || ext_is(b, b"woff2"); }
    ext_is(b, b"jpg") || ext_is(b, b"png")
}

pub fn is_image_name(v: &str) -> bool {
    is_hash_name(v, false)
}

pub fn is_font_name(v: &str) -> bool {
    is_hash_name(v, true)
}

// ---- cleanThemeName (:63-68)
// [\u0000-\u001f\u007f-\u009f  ] at byte i (a lead byte or an ASCII byte).
fn control_at(b: &[u8], i: usize) -> bool {
    let c: u8 = b[i];
    if c < 32 || c == 127 { return true; }
    if c == 194 && i + 1 < b.len() && 128 <= b[i + 1] && b[i + 1] <= 159 { return true; }
    c == 226 && i + 2 < b.len() && b[i + 1] == 128 && (b[i + 2] == 168 || b[i + 2] == 169)
}

pub fn clean_theme_name(v: &str) -> Option<String> {
    let n: usize = v.len();
    let start: usize = trim_start(v, 0, n, false);
    let end: usize = trim_end(v, start, n, false);
    if end == start || units_over(v, start, end, NAME_MAX) { return None; }
    let b: &[u8] = v.as_bytes();
    for i in start..end {
        if control_at(b, i) { return None; }
    }
    Some(v[start..end].to_string())
}

// ---- themeImportName (:71-79). KD-2: names are compared with ASCII case folding (JS toLocaleLowerCase folds all of
// Unicode). The suffixes make every candidate distinct, so at most len(names) + 1 candidates are taken (one candidate
// can equal `base`): the loop bound never stops the search early.
fn taken(names: &[String], name: &str) -> bool {
    names.iter().any(|other| other.eq_ignore_ascii_case(name))
}

pub fn theme_import_name(base: &str, names: &[String]) -> String {
    let mut name: String = base.to_string();
    let mut index: usize = 2;
    while index <= names.len() + 2 && taken(names, &name) {
        let mut suffix: String = String::from(" (");
        push_int(&mut suffix, index);
        suffix.push(')');
        let cut: usize = units_prefix(base, NAME_MAX - suffix.len());
        let end: usize = trim_end(base, 0, cut, false);
        name.clear();
        name.push_str(&base[..end]);
        name.push_str(&suffix);
        index += 1;
    }
    name
}

fn push_int(out: &mut String, n: usize) {
    let mut digits: [u8; 20] = [0; 20];
    let mut k: usize = 0;
    let mut v: usize = n;
    loop {
        digits[k] = b'0' + (v % 10) as u8;
        k += 1;
        v /= 10;
        if v == 0 { break; }
    }
    while k > 0 {
        k -= 1;
        out.push(digits[k] as char);
    }
}

// ---- formatColor / normalizeColor (:145-147) and rgbFunctionToHex (:89-117) over the copied parse_color.
fn hex_char(d: i64) -> char {
    (if d < 10 { 48 + d } else { 87 + d }) as u8 as char
}

fn push_two(out: &mut String, n: i64) {
    out.push(hex_char(n / 16));
    out.push(hex_char(n % 16));
}

fn format_color(c: &Rgba) -> String {
    let mut out: String = String::with_capacity(9);
    out.push('#');
    push_two(&mut out, c.r);
    push_two(&mut out, c.g);
    push_two(&mut out, c.b);
    push_two(&mut out, c.a);
    out
}

pub fn normalize_color(v: &str) -> Option<String> {
    let c: Rgba = parse_color(v);
    if !c.ok { return None; }
    Some(format_color(&c))
}

// parse_color takes the CSS function grammar for every text not starting with '#'; RGB_FN never matches a '#' text.
pub fn rgb_function_to_hex(v: &str) -> Option<String> {
    let b: &[u8] = v.as_bytes();
    if b.is_empty() || b[0] == b'#' { return None; }
    normalize_color(v)
}

// ---- coercePositionText (:126-131). None: the value stays as it is.
fn position_word(b: &[u8], lo: usize, hi: usize) -> Option<Pos> {
    let n: usize = hi - lo;
    if n == 6 && fold_at(b, lo, "center") { return Some(Pos::Center); }
    if n == 3 && fold_at(b, lo, "top") { return Some(Pos::Top); }
    if n == 6 && fold_at(b, lo, "bottom") { return Some(Pos::Bottom); }
    if n == 4 && fold_at(b, lo, "left") { return Some(Pos::Left); }
    if n == 5 && fold_at(b, lo, "right") { return Some(Pos::Right); }
    None
}

pub fn coerce_position_text(v: &str) -> Option<Pos> {
    let b: &[u8] = v.as_bytes();
    let n: usize = b.len();
    let mut at: usize = trim_start(v, 0, n, false);
    let end: usize = trim_end(v, at, n, false);
    let mut words: usize = 0;
    let mut first_vertical: Option<Pos> = None;
    let mut first_side: Option<Pos> = None;
    loop {
        let mut stop: usize = at;
        while stop < end && space_width(v, stop, false) == 0 { stop += 1; }
        let word: Option<Pos> = position_word(b, at, stop);
        match word {
            None => return None,
            Some(Pos::Top) | Some(Pos::Bottom) => { if first_vertical.is_none() { first_vertical = word; } }
            Some(Pos::Left) | Some(Pos::Right) => { if first_side.is_none() { first_side = word; } }
            Some(Pos::Center) => {}
        }
        words += 1;
        if stop == end { break; }
        at = trim_start(v, stop, end, false);
    }
    if words < 2 { return None; }
    Some(first_vertical.or(first_side).unwrap_or(Pos::Center))
}

// ---- imageHeader (:476-502)
fn ascii_at(b: &[u8], at: usize, text: &[u8]) -> bool {
    at + text.len() <= b.len() && &b[at..at + text.len()] == text
}

fn be16(b: &[u8], at: usize) -> u32 {
    u32::from(b[at]) << 8 | u32::from(b[at + 1])
}

fn le16(b: &[u8], at: usize) -> u32 {
    u32::from(b[at]) | u32::from(b[at + 1]) << 8
}

fn le24(b: &[u8], at: usize) -> u32 {
    u32::from(b[at]) | u32::from(b[at + 1]) << 8 | u32::from(b[at + 2]) << 16
}

pub fn image_header(bytes: &[u8]) -> Option<Header> {
    let n: usize = bytes.len();
    if n >= 24 && bytes[0] == 0x89 && ascii_at(bytes, 1, b"PNG") && ascii_at(bytes, 12, b"IHDR") {
        let width: u32 = be16(bytes, 16) << 16 | be16(bytes, 18);
        let height: u32 = be16(bytes, 20) << 16 | be16(bytes, 22);
        return Some(Header { kind: Img::Png, width, height });
    }
    if n >= 4 && bytes[0] == 0xff && bytes[1] == 0xd8 {
        let mut at: usize = 2;
        while at + 9 < n {
            if bytes[at] != 0xff { at += 1; continue; }
            let marker: u8 = bytes[at + 1];
            if marker == 0xff { at += 1; continue; }
            if marker == 0xd8 || marker == 0x01 || (0xd0 <= marker && marker <= 0xd7) { at += 2; continue; }
            let size: usize = be16(bytes, at + 2) as usize;
            if 0xc0 <= marker && marker <= 0xcf && marker != 0xc4 && marker != 0xc8 && marker != 0xcc {
                return Some(Header { kind: Img::Jpeg, width: be16(bytes, at + 7), height: be16(bytes, at + 5) });
            }
            at += 2 + size;
        }
        return None;
    }
    if n >= 30 && ascii_at(bytes, 0, b"RIFF") && ascii_at(bytes, 8, b"WEBP") {
        if ascii_at(bytes, 12, b"VP8X") {
            return Some(Header { kind: Img::Webp, width: 1 + le24(bytes, 24), height: 1 + le24(bytes, 27) });
        }
        if ascii_at(bytes, 12, b"VP8 ") {
            return Some(Header { kind: Img::Webp, width: le16(bytes, 26) & 0x3fff, height: le16(bytes, 28) & 0x3fff });
        }
        if ascii_at(bytes, 12, b"VP8L") && bytes[20] == 0x2f {
            let bits: u32 = le16(bytes, 21) | le16(bytes, 23) << 16;
            return Some(Header { kind: Img::Webp, width: (bits & 0x3fff) + 1, height: (bits >> 14 & 0x3fff) + 1 });
        }
    }
    None
}

// ---------------------------------------------------------------- f64 part (Pruv: rs/rust only, LMAPPLAN103-G1)

// JS Math.round (the Pruv f64_round builtin, R-6z1-14): ties toward +inf, a zero result keeps the sign of x.
fn js_round(x: f64) -> f64 {
    let floor: f64 = x.floor();
    let r: f64 = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if r == 0.0 { r.copysign(x) } else { r }
}

// JS Math.min / Math.max on non-NaN operands (Rust f64::min/max leave the zero sign unspecified).
fn js_min(a: f64, b: f64) -> f64 {
    if a < b || (a == b && a.is_sign_negative()) { a } else { b }
}

fn js_max(a: f64, b: f64) -> f64 {
    if a > b || (a == b && !a.is_sign_negative()) { a } else { b }
}

// ---- coerceNumberText (:119-124) on a string value. None: the value stays as it is.
pub fn coerce_number_text(v: &str, allow_px: bool) -> Option<f64> {
    let n: usize = v.len();
    if units_over(v, 0, n, 24) { return None; }
    let b: &[u8] = v.as_bytes();
    let start: usize = trim_start(v, 0, n, false);
    let mut end: usize = trim_end(v, start, n, false);
    if allow_px && end - start >= 2 && fold(b[end - 2]) == b'p' && fold(b[end - 1]) == b'x' {
        end = trim_end(v, start, end - 2, false);
    }
    // /^-?\d+(?:\.\d+)?$/
    let mut at: usize = start;
    if at < end && b[at] == b'-' { at += 1; }
    let whole: usize = at;
    while at < end && b[at].is_ascii_digit() { at += 1; }
    if at == whole { return None; }
    if at < end && b[at] == b'.' {
        at += 1;
        let fraction: usize = at;
        while at < end && b[at].is_ascii_digit() { at += 1; }
        if at == fraction { return None; }
    }
    if at != end { return None; }
    v[start..end].parse::<f64>().ok()
}

// ---- bgOpacityMax / roundBgOpacity (:285-288)
pub fn bg_opacity_max(area: Area) -> f64 {
    if area == Area::Window { 1.0 } else { 0.6 }
}

pub fn round_bg_opacity(value: f64) -> f64 {
    js_round(value * 100.0) / 100.0
}

// ---- contrastRatio / contrastOfRgba (:150-170) over the copied compositeOver / luminance. Not in the Pruv port
// (LMAPRA-G1: no f64 power builtin).
fn unit(c: &Rgba) -> ratio::Rgba {
    ratio::Rgba { r: c.r as f64, g: c.g as f64, b: c.b as f64, a: c.a as f64 / 255.0 }
}

fn contrast_of(foreground: ratio::Rgba, base: ratio::Rgba) -> f64 {
    let a: f64 = ratio::luminance(ratio::composite_over(foreground, base));
    let b: f64 = ratio::luminance(base);
    (js_max(a, b) + 0.05) / (js_min(a, b) + 0.05)
}

pub fn contrast_ratio(foreground: &str, background: &str) -> Option<f64> {
    let fg: Rgba = parse_color(foreground);
    let bg: Rgba = parse_color(background);
    if !fg.ok || !bg.ok { return None; }
    let white: ratio::Rgba = ratio::Rgba { r: 255.0, g: 255.0, b: 255.0, a: 1.0 };
    Some(contrast_of(unit(&fg), ratio::composite_over(unit(&bg), white)))
}

// ---- normalizeLocalFontName (:178, trim; NFC is the host's) / FONT_LOCAL / checkFont (:180-199)
fn local_letters(name: &str, start: usize, end: usize, letters: bool) -> bool {
    let b: &[u8] = name.as_bytes();
    for i in start..end {
        let c: u8 = b[i];
        if c < 128 {
            if !(c.is_ascii_alphanumeric() || c == b' ' || c == b'_' || c == b'.' || c == b'-') { return false; }
        } else if space_width(name, i, false) > 0 {
            return false;
        }
    }
    letters
}

fn check_font(items: &[FontItem], font_ids: &[String]) -> Result<Value, Reject> {
    if items.is_empty() || items.len() > FONT_LIST_MAX { return Err(Reject::BadFormat); }
    let mut out: Vec<FontEntry> = Vec::new();
    for item in items {
        match item.key {
            FontKey::Local => {
                let name: &str = &item.name;
                let start: usize = trim_start(name, 0, name.len(), false);
                let end: usize = trim_end(name, start, name.len(), false);
                if end == start || units_over(name, start, end, FONT_LOCAL_NAME_MAX) || !local_letters(name, start, end, item.letters) {
                    return Err(Reject::BadFormat);
                }
                out.push(FontEntry { kind: FontKind::Local, name: name[start..end].to_string() });
            }
            FontKey::File => {
                if !is_font_id(&item.name) { return Err(Reject::BadFormat); }
                if !font_ids.iter().any(|id| *id == item.name) { return Err(Reject::FontMissing); }
                out.push(FontEntry { kind: FontKind::File, name: item.name.clone() });
            }
            FontKey::Other => return Err(Reject::BadFormat),
        }
    }
    Ok(Value::Fonts(out))
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(|c| matches!(c, '\u{9}'..='\u{d}' | ' ' | '\u{a0}' | '\u{1680}' |
        '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'))
}

pub fn parse_file_icon_map(text: &str, icon_names: &[&str]) -> ParsedFileMap {
    let mut parsed = ParsedFileMap { map: HashMap::new(), bad: false, unknown: false };
    for part in text.split(',') {
        if js_trim(part).is_empty() { continue; }
        let mut sides = part.split('=');
        let left = js_trim(sides.next().unwrap_or_default()).to_lowercase();
        let ext = left.strip_prefix('.').unwrap_or(&left);
        let name = js_trim(sides.next().unwrap_or_default());
        let mut bytes = ext.bytes();
        let first_ok = bytes.next().is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        if sides.next().is_some() || ext.len() > 12 || !first_ok ||
            !bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-') || name.is_empty() {
            parsed.bad = true;
        } else if !icon_names.contains(&name) {
            parsed.unknown = true;
        } else {
            parsed.map.insert(ext.to_string(), name.to_string());
        }
    }
    parsed
}

fn check_file_map(value: &Val, icon_names: &[&str]) -> Result<Value, Reject> {
    let owned;
    let text = match value {
        Val::Text(text) => *text,
        Val::Object(items) => {
            let mut pairs = Vec::new();
            for item in *items {
                let RawIconName::Text(name) = &item.name else { return Err(Reject::BadFormat); };
                if item.key.contains([',', '=']) || name.contains([',', '=']) { return Err(Reject::BadFormat); }
                pairs.push(format!("{}={name}", item.key));
            }
            owned = pairs.join(",");
            &owned
        }
        _ => return Err(Reject::BadFormat),
    };
    let parsed = parse_file_icon_map(text, icon_names);
    if parsed.unknown { return Err(Reject::UnknownIcon); }
    let mut entries: Vec<_> = parsed.map.into_iter().collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    if parsed.bad || entries.is_empty() { return Err(Reject::BadFormat); }
    if entries.len() > 60 { return Err(Reject::OutOfRange); }
    Ok(Value::Text(entries.into_iter().map(|(ext, name)| format!("{ext}={name}")).collect::<Vec<_>>().join(",")))
}

// ---- checkThemeValue (:233-261)
fn integer(x: f64) -> bool {
    x.is_finite() && x.trunc() == x
}

pub fn check_theme_value(row: &Row, value: &Val, font_ids: &[String], icon_names: &[&str]) -> Result<Value, Reject> {
    match row.kind {
        Kind::Color => {
            let c: Rgba = match value { Val::Text(t) => parse_color(t), _ => return Err(Reject::BadFormat) };
            if !c.ok { return Err(Reject::BadFormat); }
            if let Some(min_alpha) = row.min_alpha {
                if (c.a as f64) / 255.0 < min_alpha - 1e-9 { return Err(Reject::ContrastLow); }
            }
            Ok(Value::Text(format_color(&c)))
        }
        Kind::Length => {
            let v: f64 = match value {
                Val::Num(x) => *x,
                Val::Text(t) => coerce_number_text(t, true).ok_or(Reject::BadFormat)?,
                _ => return Err(Reject::BadFormat),
            };
            if !integer(v) { return Err(Reject::BadFormat); }
            if v < row.min.unwrap_or(0.0) || v > row.max.unwrap_or(0.0) { return Err(Reject::OutOfRange); }
            Ok(Value::Num(v))
        }
        Kind::Number => {
            let v: f64 = match value {
                Val::Num(x) => *x,
                Val::Text(t) => coerce_number_text(t, false).ok_or(Reject::BadFormat)?,
                _ => return Err(Reject::BadFormat),
            };
            if !v.is_finite() { return Err(Reject::BadFormat); }
            if v < row.min.unwrap_or(0.0) - 1e-9 || v > row.max.unwrap_or(0.0) + 1e-9 { return Err(Reject::OutOfRange); }
            let step: f64 = row.step.unwrap_or(0.01);
            let snapped: f64 = js_round(js_round(v / step) * step * 1e6) / 1e6;
            Ok(Value::Num(js_min(row.max.unwrap_or(snapped), js_max(row.min.unwrap_or(snapped), snapped))))
        }
        Kind::Choice => match value {
            Val::Text(t) if row.options.iter().any(|o| o == t) => Ok(Value::Text(t.to_string())),
            _ => Err(Reject::BadFormat),
        },
        Kind::Font => match value {
            Val::List(items) => check_font(items, font_ids),
            _ => Err(Reject::BadFormat),
        },
        Kind::FileMap => check_file_map(value, icon_names),
    }
}

// ---- checkThemePatch (:265-275). The patch is in Object.entries order.
pub fn check_theme_patch(patch: &[PatchEntry], catalog: &HashMap<String, Row>, font_ids: &[String], icon_names: &[&str]) -> PatchResult {
    let mut applied: Vec<(String, Value)> = Vec::new();
    let mut rejected: Vec<(String, Reject)> = Vec::new();
    for entry in patch {
        let row: &Row = match catalog.get(entry.key) {
            Some(row) => row,
            None => { rejected.push((entry.key.to_string(), Reject::UnknownKey)); continue; }
        };
        match check_theme_value(row, &entry.value, font_ids, icon_names) {
            Ok(value) => applied.push((entry.key.to_string(), value)),
            Err(code) => rejected.push((entry.key.to_string(), code)),
        }
    }
    PatchResult { applied, rejected }
}

// ---- checkBackgroundFields (:294-318)
fn fit_of(t: &str) -> Option<Fit> {
    match t { "cover" => Some(Fit::Cover), "contain" => Some(Fit::Contain), "tile" => Some(Fit::Tile), "center" => Some(Fit::Center), _ => None }
}

fn pos_of(t: &str) -> Option<Pos> {
    match t {
        "center" => Some(Pos::Center), "top" => Some(Pos::Top), "bottom" => Some(Pos::Bottom),
        "left" => Some(Pos::Left), "right" => Some(Pos::Right), _ => None,
    }
}

fn bad(field: BgField, code: Reject) -> Result<Bg, BgBad> {
    Err(BgBad { field, code })
}

pub fn check_background_fields(patch: &BgPatch, area: Area, base: &Bg) -> Result<Bg, BgBad> {
    let mut bg: Bg = base.clone();
    if area != Area::Target { bg.source = None; }
    if area != Area::Window { bg.video = None; }
    let opacity: Option<f64> = match patch.opacity {
        Val::Absent => None,
        Val::Num(x) => Some(x),
        Val::Text(t) => match coerce_number_text(t, false) {
            Some(x) => Some(x),
            None => return bad(BgField::Opacity, Reject::BadFormat),
        },
        _ => return bad(BgField::Opacity, Reject::BadFormat),
    };
    if let Some(x) = opacity {
        if !x.is_finite() { return bad(BgField::Opacity, Reject::BadFormat); }
        if x < 0.05 - 1e-9 || x > bg_opacity_max(area) + 1e-9 { return bad(BgField::Opacity, Reject::OutOfRange); }
        bg.opacity = round_bg_opacity(x);
    }
    match patch.fit {
        Val::Absent => {}
        Val::Text(t) => match fit_of(t) {
            Some(fit) => bg.fit = fit,
            None => return bad(BgField::Fit, Reject::BadFormat),
        },
        _ => return bad(BgField::Fit, Reject::BadFormat),
    }
    match patch.position {
        Val::Absent => {}
        Val::Text(t) => match coerce_position_text(t).or_else(|| pos_of(t)) {
            Some(position) => bg.position = position,
            None => return bad(BgField::Position, Reject::BadFormat),
        },
        _ => return bad(BgField::Position, Reject::BadFormat),
    }
    let blur: Option<f64> = match patch.blur {
        Val::Absent => None,
        Val::Num(x) => Some(x),
        Val::Text(t) => match coerce_number_text(t, true) {
            Some(x) => Some(x),
            None => return bad(BgField::Blur, Reject::BadFormat),
        },
        _ => return bad(BgField::Blur, Reject::BadFormat),
    };
    if let Some(x) = blur {
        if !integer(x) { return bad(BgField::Blur, Reject::BadFormat); }
        if x < 0.0 || x > 24.0 { return bad(BgField::Blur, Reject::OutOfRange); }
        bg.blur = x;
    }
    Ok(bg)
}

// Copied unchanged from bench/l3/themeread/hand/themeread.rs (LMAP-VT) 379-542 without ThemeState / TargetKind /
// TargetItem / TargetsFile (consts, ThemeParse, ImageRange, Background, bg_default, number, js_integer, upgrade,
// version_of, val_of, image_range, warn, field_name, read_background, too_deep, read_json).
// ---------------------------------------------------------------- LMAP-VT: Lair fc7754176 src/logic/theme-values.ts
/// THEME_FORMAT_VERSION (theme-catalog.ts:158).
const FORMAT_VERSION: f64 = 1.0;
/// THEME_TARGETS_FORMAT (theme-catalog.ts:160).
const TARGETS_FORMAT: &str = "lair-theme-targets";
/// THEME_LIMITS.maxThemes / targetItems (theme-catalog.ts:164, 179).
const MAX_THEMES: usize = 20;
const TARGET_ITEMS: usize = 200;
/// `seenAt.slice(0, 40)` (UTF-16 units).
const SEEN_AT_UNITS: usize = 40;

/// `ThemeParse<T>`: warnings are owned texts in TS order.
#[derive(Debug, PartialEq)]
pub enum ThemeParse<T> { Ready { value: T, warnings: Vec<String> }, FormatNewer, LoadFailed }
/// `[min, max]` image channel range (0..=255 integers, min <= max).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ImageRange { pub lo: u8, pub hi: u8 }
/// ThemeBackground: the checked fields with image / source (themecheck `Bg`) and the optional range.
#[derive(Clone, PartialEq, Debug)]
pub struct Background { pub bg: Bg, pub range: Option<ImageRange> }

/// THEME_BG_DEFAULT (theme-catalog.ts:174).
fn bg_default() -> Bg {
    Bg { image: None, opacity: 0.12, fit: Fit::Cover, position: Pos::Center, blur: 0.0, source: None, video: None }
}

/// A JSON number as JS reads it (`arbitrary_precision` keeps the text; Rust's parse is correctly rounded like JSON.parse).
fn number(n: &serde_json::Number) -> f64 {
    n.as_str().parse::<f64>().unwrap_or(f64::NAN)
}

fn js_integer(v: &Json) -> Option<f64> {
    match v {
        Json::Number(n) => {
            let x = number(n);
            if integer(x) { Some(x) } else { None }
        }
        _ => None,
    }
}

// isObject (:256) is `Json::as_object`.
/// upgrade (:260-268): MIGRATIONS is empty and versionOf requires >= 1, so at THEME_FORMAT_VERSION 1 the loop never
/// runs and the raw record comes back unchanged. The loop is kept over the empty table.
fn upgrade(raw: &Map<String, Json>, from: f64) -> Option<&Map<String, Json>> {
    let migrations: [fn(&Map<String, Json>) -> Map<String, Json>; 0] = [];
    let mut version = from;
    while version < FORMAT_VERSION {
        if migrations.is_empty() { return None; }
        version += 1.0;
    }
    Some(raw)
}

/// versionOf (:269-271): an object whose `formatVersion` is an integer >= 1.
fn version_of(raw: &Json) -> Option<(&Map<String, Json>, f64)> {
    let object = raw.as_object()?;
    let v = js_integer(object.get("formatVersion")?)?;
    if v >= 1.0 { Some((object, v)) } else { None }
}

fn val_of(v: Option<&Json>) -> Val<'_> {
    match v {
        None => Val::Absent,
        Some(Json::String(s)) => Val::Text(s),
        Some(Json::Number(n)) => Val::Num(number(n)),
        Some(_) => Val::Other,
    }
}

/// isImageRange (:285-286).
fn image_range(v: Option<&Json>) -> Option<ImageRange> {
    let list = v?.as_array()?;
    if list.len() != 2 { return None; }
    let lo = js_integer(&list[0])?;
    let hi = js_integer(&list[1])?;
    if lo < 0.0 || lo > 255.0 || hi < 0.0 || hi > 255.0 || lo > hi { return None; }
    Some(ImageRange { lo: lo as u8, hi: hi as u8 })
}

fn warn(warnings: &mut Vec<String>, kind: &str, where_: &str, field: &str) {
    let mut w = String::with_capacity(kind.len() + where_.len() + field.len() + 1);
    w.push_str(kind);
    w.push_str(where_);
    if !field.is_empty() { w.push('.'); w.push_str(field); }
    warnings.push(w);
}

fn field_name(f: BgField) -> &'static str {
    match f { BgField::Opacity => "opacity", BgField::Fit => "fit", BgField::Position => "position", BgField::Blur => "blur" }
}

/// cleanVideoName, readThemeWindowVideo.
fn read_theme_window_video(raw: &Json) -> Option<WindowVideo> {
    let object = raw.as_object()?;
    let file = object.get("file")?.as_str()?;
    let stored = file.strip_prefix("videos/")?;
    if !hash_name(stored, "mp4") && !hash_name(stored, "webm") { return None; }
    let name = object.get("name")?.as_str()?.rsplit(['/', '\\']).next()?;
    let clean: String = name.chars().filter(|c| !matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{2028}' | '\u{2029}')).collect();
    let clean = js_trim(&clean);
    let clean = js_trim(&clean[..units_prefix(clean, 255)]);
    let bytes = js_integer(object.get("bytes")?)?;
    if clean.is_empty() || !(1.0..=67_108_864.0).contains(&bytes) { return None; }
    Some(WindowVideo { file: file.to_owned(), name: clean.to_owned(), bytes: bytes as u64 })
}

/// readBackground.
pub fn read_background(raw: Option<&Json>, area: Area, warnings: &mut Vec<String>, where_: &str) -> Option<Background> {
    let raw = raw?.as_object()?;
    let image: Option<&str> = match raw.get("image") {
        None | Some(Json::Null) => None,
        Some(Json::String(s)) if is_image_name(s) => Some(s),
        Some(_) => { warn(warnings, "bad-value:", where_, "image"); return None; }
    };
    let patch = BgPatch {
        opacity: val_of(raw.get("opacity")), fit: val_of(raw.get("fit")),
        position: val_of(raw.get("position")), blur: val_of(raw.get("blur")),
    };
    let mut bg = match check_background_fields(&patch, area, &bg_default()) {
        Ok(bg) => bg,
        Err(bad) => { warn(warnings, "bad-value:", where_, field_name(bad.field)); return None; }
    };
    if area == Area::Window {
        if let Some(video) = raw.get("video") {
            bg.video = image.and_then(|_| read_theme_window_video(video));
            if bg.video.is_none() { warn(warnings, "bad-value:", where_, "video"); }
        }
    }
    let range = if image.is_some() && bg.video.is_none() { image_range(raw.get("range")) } else { None };
    if area == Area::Target {
        if let Some(source) = raw.get("source") {
            match (image, source) {
                (Some(image), Json::String(s)) if bg.blur > 0.0 && is_image_name(s) && s != image => bg.source = Some(s.clone()),
                _ => warn(warnings, "bad-value:", where_, "source"),
            }
        }
    }
    bg.image = image.map(str::to_owned);
    Some(Background { bg, range })
}

/// Deepest container nesting the readers accept (pkgs/parse; the KD-2 spec row in judge.mjs). JSON.parse has no limit.
const MAX_DEPTH: usize = 128;

/// Nesting depth of the containers in `input`, stopping once it passes MAX_DEPTH (brackets inside strings skipped).
fn too_deep(input: &[u8]) -> bool {
    let (mut depth, mut in_string, mut escaped) = (0usize, false, false);
    for &b in input {
        if in_string {
            if escaped { escaped = false; } else if b == b'\\' { escaped = true; } else if b == b'"' { in_string = false; }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'[' | b'{' => { depth += 1; if depth > MAX_DEPTH { return true; } }
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    false
}

/// The file as a JSON value. serde_json's own limit refuses 128 levels, so the depth is checked first and its
/// limit turned off (feature `unbounded_depth`).
fn read_json(input: &[u8]) -> Option<Json> {
    if too_deep(input) { return None; }
    let mut de = serde_json::Deserializer::from_slice(input);
    de.disable_recursion_limit();
    let value = <Json as serde::Deserialize>::deserialize(&mut de).ok()?;
    de.end().ok()?;
    Some(value)
}

// ---------------------------------------------------------------- LMAP-VU: Lair fc7754176 src/logic/theme-values.ts
/// THEME_TOKENS (theme-catalog.ts, 152 rows) as a fixed table. themeToken (:14-15): the row number of `key`.
fn theme_token(key: &str) -> Option<usize> {
    match key {
        "surface.frame" => Some(0),
        "surface.paper" => Some(1),
        "surface.pop" => Some(2),
        "surface.hover" => Some(3),
        "surface.sunken" => Some(4),
        "bubble.user" => Some(5),
        "area.sidebar.bg" => Some(6),
        "area.header.bg" => Some(7),
        "area.status.bg" => Some(8),
        "area.chat.bg" => Some(9),
        "area.input.bg" => Some(10),
        "area.panel.bg" => Some(11),
        "area.sidebar.border" => Some(12),
        "area.header.border" => Some(13),
        "area.status.border" => Some(14),
        "area.input.border" => Some(15),
        "area.panel.border" => Some(16),
        "area.panelHead.bg" => Some(17),
        "area.panelHead.border" => Some(18),
        "text.primary" => Some(19),
        "text.secondary" => Some(20),
        "text.tertiary" => Some(21),
        "text.onAccent" => Some(22),
        "title.sidebar" => Some(23),
        "title.pane" => Some(24),
        "title.terminalPane" => Some(25),
        "text.onSolid" => Some(26),
        "accent.action" => Some(27),
        "accent.pick" => Some(28),
        "selection.bg" => Some(29),
        "accent.brand" => Some(30),
        "link" => Some(31),
        "focus.ring" => Some(32),
        "status.danger" => Some(33),
        "status.success" => Some(34),
        "status.warn" => Some(35),
        "status.info" => Some(36),
        "border.normal" => Some(37),
        "border.strong" => Some(38),
        "shadow.color" => Some(39),
        "shadow.strength" => Some(40),
        "shadow.softness" => Some(41),
        "shadow.hard" => Some(42),
        "control.bg" => Some(43),
        "control.border" => Some(44),
        "control.hover" => Some(45),
        "control.press" => Some(46),
        "control.lift" => Some(47),
        "control.borderWidth" => Some(48),
        "input.border" => Some(49),
        "input.bg" => Some(50),
        "switch.on" => Some(51),
        "overlay.bg" => Some(52),
        "overlay.fg" => Some(53),
        "media.button" => Some(54),
        "fileKind.video" => Some(55),
        "fileKind.audio" => Some(56),
        "fileKind.doc" => Some(57),
        "fileKind.code" => Some(58),
        "fileKind.broken" => Some(59),
        "tag.red" => Some(60),
        "tag.orange" => Some(61),
        "tag.amber" => Some(62),
        "tag.yellow" => Some(63),
        "tag.lime" => Some(64),
        "tag.green" => Some(65),
        "tag.emerald" => Some(66),
        "tag.teal" => Some(67),
        "tag.sky" => Some(68),
        "tag.blue" => Some(69),
        "tag.indigo" => Some(70),
        "tag.violet" => Some(71),
        "tag.purple" => Some(72),
        "tag.pink" => Some(73),
        "tag.brown" => Some(74),
        "tag.gray" => Some(75),
        "tag.sand" => Some(76),
        "tag.moss" => Some(77),
        "tag.slate" => Some(78),
        "tag.lavender" => Some(79),
        "tag.rose" => Some(80),
        "tag.stone" => Some(81),
        "tag.clay" => Some(82),
        "tag.olive" => Some(83),
        "tag.plum" => Some(84),
        "tag.radius" => Some(85),
        "tag.border" => Some(86),
        "tag.text" => Some(87),
        "tab.border" => Some(88),
        "tab.activeBg" => Some(89),
        "radius.row" => Some(90),
        "radius.control" => Some(91),
        "radius.float" => Some(92),
        "radius.modal" => Some(93),
        "radius.chip" => Some(94),
        "radius.round" => Some(95),
        "font.ui" => Some(96),
        "font.body" => Some(97),
        "font.mono" => Some(98),
        "font.terminal" => Some(99),
        "text.scale" => Some(100),
        "text.bodyScale" => Some(101),
        "text.monoScale" => Some(102),
        "terminal.ansi0" => Some(103),
        "terminal.ansi1" => Some(104),
        "terminal.ansi2" => Some(105),
        "terminal.ansi3" => Some(106),
        "terminal.ansi4" => Some(107),
        "terminal.ansi5" => Some(108),
        "terminal.ansi6" => Some(109),
        "terminal.ansi7" => Some(110),
        "terminal.ansi8" => Some(111),
        "terminal.ansi9" => Some(112),
        "terminal.ansi10" => Some(113),
        "terminal.ansi11" => Some(114),
        "terminal.ansi12" => Some(115),
        "terminal.ansi13" => Some(116),
        "terminal.ansi14" => Some(117),
        "terminal.ansi15" => Some(118),
        "terminal.selection" => Some(119),
        "terminal.background" => Some(120),
        "terminal.foreground" => Some(121),
        "terminal.cursor" => Some(122),
        "code.kw" => Some(123),
        "code.str" => Some(124),
        "code.com" => Some(125),
        "code.num" => Some(126),
        "code.fn" => Some(127),
        "code.type" => Some(128),
        "code.tag" => Some(129),
        "code.bad" => Some(130),
        "code.add" => Some(131),
        "code.addText" => Some(132),
        "code.del" => Some(133),
        "code.delText" => Some(134),
        "code.selection" => Some(135),
        "code.activeLine" => Some(136),
        "code.match" => Some(137),
        "code.matchSelected" => Some(138),
        "code.commentFlash" => Some(139),
        "icons.set" => Some(140),
        "icons.scale" => Some(141),
        "fileKind.pdf.color" => Some(142),
        "fileKind.doc.color" => Some(143),
        "fileKind.sheet.color" => Some(144),
        "fileKind.slide.color" => Some(145),
        "fileKind.code.color" => Some(146),
        "fileKind.video.color" => Some(147),
        "fileKind.audio.color" => Some(148),
        "fileKind.archive.color" => Some(149),
        "icons.fileLabel" => Some(150),
        "icons.files" => Some(151),
        _ => None,
    }
}

/// The scheme of row i: colors are `per` (light / dark), the rest `both`.
fn token_per(i: usize) -> bool {
    (0..=39).contains(&i) || (43..=47).contains(&i) || (49..=84).contains(&i) || (86..=89).contains(&i) || (103..=139).contains(&i) || (142..=149).contains(&i)
}

/// Row i of THEME_TOKENS (kind, min, max, step, minAlpha, options).
fn token_row(i: usize) -> Row {
    if i == 40 { return Row { kind: Kind::Number, min: Some(0.0), max: Some(2.0), step: Some(0.05), min_alpha: None, options: Vec::new() }; }
    if i == 41 { return Row { kind: Kind::Number, min: Some(0.0), max: Some(2.0), step: Some(0.05), min_alpha: None, options: Vec::new() }; }
    if i == 42 { return Row { kind: Kind::Length, min: Some(0.0), max: Some(12.0), step: Some(1.0), min_alpha: None, options: Vec::new() }; }
    if i == 48 { return Row { kind: Kind::Length, min: Some(0.0), max: Some(6.0), step: Some(1.0), min_alpha: None, options: Vec::new() }; }
    if i == 85 { return Row { kind: Kind::Length, min: Some(0.0), max: Some(12.0), step: Some(1.0), min_alpha: None, options: Vec::new() }; }
    if i == 90 { return Row { kind: Kind::Length, min: Some(0.0), max: Some(8.0), step: Some(1.0), min_alpha: None, options: Vec::new() }; }
    if i == 91 { return Row { kind: Kind::Length, min: Some(0.0), max: Some(12.0), step: Some(1.0), min_alpha: None, options: Vec::new() }; }
    if i == 92 { return Row { kind: Kind::Length, min: Some(0.0), max: Some(16.0), step: Some(1.0), min_alpha: None, options: Vec::new() }; }
    if i == 93 { return Row { kind: Kind::Length, min: Some(0.0), max: Some(20.0), step: Some(1.0), min_alpha: None, options: Vec::new() }; }
    if i == 94 { return Row { kind: Kind::Length, min: Some(0.0), max: Some(8.0), step: Some(1.0), min_alpha: None, options: Vec::new() }; }
    if i == 95 { return Row { kind: Kind::Length, min: Some(0.0), max: Some(12.0), step: Some(1.0), min_alpha: None, options: Vec::new() }; }
    if i == 96 { return Row { kind: Kind::Font, min: None, max: None, step: None, min_alpha: None, options: Vec::new() }; }
    if i == 97 { return Row { kind: Kind::Font, min: None, max: None, step: None, min_alpha: None, options: Vec::new() }; }
    if i == 98 { return Row { kind: Kind::Font, min: None, max: None, step: None, min_alpha: None, options: Vec::new() }; }
    if i == 99 { return Row { kind: Kind::Font, min: None, max: None, step: None, min_alpha: None, options: Vec::new() }; }
    if i == 100 { return Row { kind: Kind::Number, min: Some(0.85), max: Some(1.25), step: Some(0.05), min_alpha: None, options: Vec::new() }; }
    if i == 101 { return Row { kind: Kind::Number, min: Some(0.85), max: Some(1.4), step: Some(0.05), min_alpha: None, options: Vec::new() }; }
    if i == 102 { return Row { kind: Kind::Number, min: Some(0.85), max: Some(1.25), step: Some(0.05), min_alpha: None, options: Vec::new() }; }
    if i == 140 { return Row { kind: Kind::Choice, min: None, max: None, step: None, min_alpha: None, options: vec!["regular".to_string(), "thin".to_string(), "light".to_string(), "bold".to_string(), "fill".to_string(), "duotone".to_string()] }; }
    if i == 141 { return Row { kind: Kind::Number, min: Some(0.75), max: Some(1.75), step: Some(0.05), min_alpha: None, options: Vec::new() }; }
    if i == 150 { return Row { kind: Kind::Choice, min: None, max: None, step: None, min_alpha: None, options: vec!["on".to_string(), "off".to_string()] }; }
    if i == 151 { return Row { kind: Kind::FileMap, min: None, max: None, step: None, min_alpha: None, options: Vec::new() }; }
    let min_alpha = if i == 1 || i == 6 || i == 9 || i == 10 || i == 11 { Some(0.4) } else if i == 19 || i == 20 || i == 21 || i == 22 || i == 23 || i == 24 || i == 25 || i == 26 || i == 52 || i == 53 || i == 60 || i == 61 || i == 62 || i == 63 || i == 64 || i == 65 || i == 66 || i == 67 || i == 68 || i == 69 || i == 70 || i == 71 || i == 72 || i == 73 || i == 74 || i == 75 || i == 76 || i == 77 || i == 78 || i == 79 || i == 80 || i == 81 || i == 82 || i == 83 || i == 84 || i == 87 || i == 121 || (142..=149).contains(&i) { Some(0.7) } else if i == 50 || i == 120 { Some(1.0) } else { None };
    Row { kind: Kind::Color, min: None, max: None, step: None, min_alpha, options: Vec::new() }
}

/// THEME_FILE_FORMAT (theme-catalog.ts:159).
const FILE_FORMAT: &str = "lair-theme";
/// THEME_LIMITS.fontSourceMax / iconSourceMax (theme-catalog.ts:194 / 190), ICON_NAMES.length (icon-names.ts).
const FONT_SOURCE_MAX: usize = 512;
const ICON_SOURCE_MAX: usize = 300;
const ICON_NAMES: &[&str] = &[
    "alarm", "arrow-bend-up-left", "arrow-down", "arrow-elbow-down-right", "arrow-right",
    "arrow-square-out", "arrow-up", "arrows-clockwise", "arrows-in-simple", "bell", "bell-fill",
    "binoculars", "book-open", "brackets-curly", "broom", "calendar-blank", "calendar-dots",
    "caret-down", "caret-left", "caret-right", "caret-up", "chart-bar", "chat-circle",
    "chat-circle-fill", "check", "check-circle", "circle", "circle-half", "circle-half-tilt",
    "circle-notch", "clipboard", "clipboard-text", "clock", "cloud", "cloud-arrow-up", "cloud-sun",
    "code", "copy", "corners-in", "corners-out", "crop", "database", "device-mobile-speaker", "diamond",
    "dot", "dots-three", "dots-three-outline", "download-simple", "exclamation-mark", "export", "eye",
    "file", "file-archive", "file-arrow-down", "file-arrow-up", "file-audio", "file-c", "file-c-sharp",
    "file-cloud", "file-code", "file-cpp", "file-css", "file-csv", "file-dashed", "file-doc",
    "file-html", "file-image", "file-ini", "file-jpg", "file-js", "file-jsx", "file-lock", "file-md",
    "file-pdf", "file-png", "file-ppt", "file-py", "file-rs", "file-sql", "file-svg", "file-text",
    "file-ts", "file-tsx", "file-video", "file-vue", "file-x", "file-xls", "file-zip", "flow-arrow",
    "folder", "folder-fill", "folder-open", "gear-six", "gear-six-fill", "git-branch",
    "git-pull-request", "github-logo", "globe", "hourglass-high", "image", "info", "keyboard",
    "lightbulb", "lightning", "lightning-fill", "list", "list-bullets", "list-dashes", "lock",
    "magnifying-glass", "map-pin", "microphone", "microphone-fill", "monitor", "moon", "music-notes",
    "note-pencil", "notebook", "package", "panes", "panes-rows", "paper-plane-tilt",
    "paper-plane-tilt-fill", "paperclip", "pause", "pencil-simple", "play", "plus", "puzzle-piece",
    "question", "shield-check", "shuffle-angular", "sparkle", "speaker-high", "speaker-simple-high",
    "squares-four", "star", "star-fill", "stop", "stop-fill", "sun", "tag", "terminal-window",
    "text-aa", "trash", "tree-structure", "upload-simple", "user", "video-camera", "warning", "wrench",
    "x", "x-circle",
];

/// ThemeFontFile.notice: absent, null or a font id.
#[derive(Clone, PartialEq, Debug)]
pub enum Notice { Absent, Null, Id(String) }
/// ThemeFontFile (theme-catalog.ts:243).
#[derive(Clone, PartialEq, Debug)]
pub struct FontFile { pub file: String, pub family: String, pub weight: f64, pub style: String, pub license: String, pub source: String, pub notice: Notice }
/// THEME_ICON_LICENSES (theme-catalog.ts:207).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum License { Mit, Isc, Apache2, Ofl11, Cc0, User, Own }
/// ThemeIconSource (theme-catalog.ts:228).
#[derive(Clone, PartialEq, Debug)]
pub struct IconSource { pub license: License, pub source: Option<String>, pub notice: Option<String> }
/// ThemeIconsRef (theme-catalog.ts:232).
#[derive(Clone, PartialEq, Debug)]
pub struct IconsRef { pub file: String, pub count: usize, pub sources: Vec<IconSource> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SceneLayer { Back, Front }
#[derive(Clone, PartialEq, Debug)]
pub struct SceneFile { pub path: String, pub file: String, pub bytes: u64 }
#[derive(Clone, PartialEq, Debug)]
pub struct Scene { pub entry: String, pub layer: SceneLayer, pub files: Vec<SceneFile> }
/// ThemeFile without its constant `format` / `formatVersion`. The maps keep Object.entries order.
#[derive(Clone, PartialEq, Debug)]
pub struct ThemeFile {
    pub id: String, pub name: String, pub revision: f64, pub updated_at: String,
    pub values: Vec<(String, Value)>, pub light: Vec<(String, Value)>, pub dark: Vec<(String, Value)>,
    pub backgrounds: Vec<(Area, Background)>, pub fonts: Vec<(String, FontFile)>, pub icons: Option<IconsRef>,
    pub scene: Option<Scene>,
}

/// A canonical array index key ("0", "17"; at most 4294967294): Object.entries lists those first, ascending.
fn index_key(key: &str) -> Option<u32> {
    let b = key.as_bytes();
    if b.is_empty() || b.len() > 10 || (b[0] == b'0' && b.len() > 1) || !b.iter().all(u8::is_ascii_digit) { return None; }
    let n: u64 = key.parse().ok()?;
    if n <= 4_294_967_294 { Some(n as u32) } else { None }
}

/// Object.entries(map): serde_json's map already keeps JSON.parse's key order (a repeated key keeps its first place
/// and its last value); array index keys move to the front in ascending order.
fn entries(map: &Map<String, Json>) -> Vec<(&String, &Json)> {
    let mut out: Vec<(&String, &Json)> = map.iter().collect();
    if out.iter().any(|(k, _)| index_key(k).is_some()) {
        out.sort_by_key(|(k, _)| match index_key(k) { Some(n) => (0u8, n), None => (1u8, 0) });
    }
    out
}

/// `<kind><where>.<key>` (the key may be empty: JS still writes the dot).
fn warn_key(warnings: &mut Vec<String>, kind: &str, where_: &str, key: &str) {
    let mut w = String::with_capacity(kind.len() + where_.len() + key.len() + 1);
    w.push_str(kind);
    w.push_str(where_);
    w.push('.');
    w.push_str(key);
    warnings.push(w);
}

/// One font list element as checkFont sees it: its single key, that key's string value ("" for another type) and
/// whether every code point past ASCII is a JS space (KD-4: no NFC and no non-ASCII letters; trim drops such a space at
/// the ends and check_font refuses one inside).
fn font_item(v: &Json) -> FontItem {
    let other = FontItem { key: FontKey::Other, name: String::new(), letters: false };
    let Json::Object(m) = v else { return other };
    if m.len() != 1 { return other; }
    let (key, value) = m.iter().next().expect("one key");
    let kind = match key.as_str() { "local" => FontKey::Local, "file" => FontKey::File, _ => return other };
    let name = match value { Json::String(s) => s.clone(), _ => String::new() };
    let letters = name.char_indices().all(|(i, c)| c.is_ascii() || space_width(&name, i, false) > 0);
    FontItem { key: kind, name, letters }
}

/// readValues (:273-283).
fn read_values(raw: Option<&Json>, per: bool, where_: &str, font_ids: &[String], warnings: &mut Vec<String>) -> Vec<(String, Value)> {
    let mut out: Vec<(String, Value)> = Vec::new();
    let Some(Json::Object(map)) = raw else { return out };
    for (key, value) in entries(map) {
        let Some(i) = theme_token(key).filter(|&i| token_per(i) == per) else {
            warn_key(warnings, "unknown-key:", where_, key);
            continue;
        };
        // checkFont refuses more than fontListMax (4) elements before it reads one, so 5 are enough.
        let items: Vec<FontItem>;
        let file_items: Vec<FileMapItem>;
        let val = match value {
            Json::String(s) => Val::Text(s),
            Json::Number(n) => Val::Num(number(n)),
            Json::Array(list) => { items = list.iter().take(FONT_LIST_MAX + 1).map(font_item).collect(); Val::List(&items) }
            Json::Object(object) if i == 151 => {
                file_items = entries(object).into_iter().map(|(key, name)| FileMapItem {
                    key: key.clone(),
                    name: match name {
                        Json::String(text) => RawIconName::Text(text.clone()),
                        Json::Null => RawIconName::Null,
                        Json::Bool(_) => RawIconName::Bool,
                        Json::Number(_) => RawIconName::Number,
                        Json::Array(_) => RawIconName::Array,
                        Json::Object(_) => RawIconName::Object,
                    },
                }).collect();
                Val::Object(&file_items)
            }
            _ => Val::Other,
        };
        match check_theme_value(&token_row(i), &val, font_ids, ICON_NAMES) {
            Ok(v) => out.push((key.clone(), v)),
            Err(_) => warn_key(warnings, "bad-value:", where_, key),
        }
    }
    out
}

/// `text.slice(0, cap)` (UTF-16 units; KD-3: a cut inside an astral pair drops the char).
fn prefix(text: &str, cap: usize) -> String {
    text[..units_prefix(text, cap)].to_string()
}

/// One fonts row (:313-318); None when its asset reference cannot be trusted.
fn font_file(id: &str, item: &Json) -> Option<FontFile> {
    if !is_font_id(id) { return None; }
    let m = item.as_object()?;
    let file = match m.get("file") { Some(Json::String(s)) if is_font_name(s) => s, _ => return None };
    let notice = match m.get("notice") {
        None => Notice::Absent,
        Some(Json::Null) => Notice::Null,
        Some(Json::String(s)) if is_font_id(s) => Notice::Id(s.clone()),
        Some(_) => return None,
    };
    let family: &str = match m.get("family") { None => id, Some(Json::String(s)) => s, Some(_) => return None };
    let weight = match m.get("weight") { Some(Json::Number(n)) => number(n), _ => return None };
    let (Some(Json::String(style)), Some(Json::String(license)), Some(Json::String(source))) = (m.get("style"), m.get("license"), m.get("source")) else {
        return None;
    };
    Some(FontFile {
        file: file.clone(), family: prefix(family, 120), weight, style: prefix(style, 20), license: prefix(license, 40),
        source: prefix(source, FONT_SOURCE_MAX), notice,
    })
}

/// readFonts (:309-323). None: the whole file is load-failed.
fn read_fonts(raw: Option<&Json>, warnings: &mut Vec<String>) -> Option<Vec<(String, FontFile)>> {
    let mut out: Vec<(String, FontFile)> = Vec::new();
    let Some(raw) = raw else { return Some(out) };
    let Json::Object(map) = raw else { warnings.push("bad-value:fonts".to_string()); return None };
    for (id, item) in entries(map) {
        match font_file(id, item) {
            Some(f) => out.push((id.clone(), f)),
            None => { warn_key(warnings, "bad-value:", "fonts", id); return None; }
        }
    }
    Some(out)
}

/// `^[0-9a-f]{16}\.<ext>$` (isIconPackName: json, isIconNoticeName: txt; icon-pack.ts:28-29).
fn hash_name(v: &str, ext: &str) -> bool {
    let b = v.as_bytes();
    b.len() == 17 + ext.len() && b[..16].iter().all(|&c| lower_hex(c)) && b[16] == b'.' && &v[17..] == ext
}

fn scene_extension(path: &str) -> String {
    path.rsplit_once('.').map_or(path, |(_, extension)| extension).to_ascii_lowercase()
}

fn is_scene_path(path: &str) -> bool {
    let part_ok = |part: &str| {
        let mut chars = part.bytes();
        let base = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'-';
        chars.next().is_some_and(base) && chars.all(|c| base(c) || c == b'.')
    };
    !path.is_empty() && path.len() <= 120 && path.split('/').count() <= 4 && path.split('/').all(part_ok)
        && matches!(scene_extension(path).as_str(), "html" | "htm" | "js" | "mjs" | "json" | "txt" | "glsl" |
            "frag" | "vert" | "css" | "svg" | "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" |
            "mp4" | "webm" | "mp3" | "ogg" | "wav" | "woff2" | "ttf" | "otf" | "wasm")
}

/// readThemeScene (theme-scene.ts).
fn read_theme_scene(raw: &Json) -> Option<Scene> {
    const BYTE_CAP: f64 = 33_554_432.0;
    let object = raw.as_object()?;
    let raw_files = object.get("files")?.as_array()?;
    if raw_files.is_empty() || raw_files.len() > 32 { return None; }
    let layer = match object.get("layer")?.as_str()? {
        "back" => SceneLayer::Back,
        "front" => SceneLayer::Front,
        _ => return None,
    };
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    let mut total = 0.0;
    for item in raw_files {
        let item = item.as_object()?;
        let path = item.get("path")?.as_str()?;
        if !is_scene_path(path) || !seen.insert(path.to_ascii_lowercase()) { return None; }
        let file = item.get("file")?.as_str()?;
        if !hash_name(file, &scene_extension(path)) { return None; }
        let bytes = js_integer(item.get("bytes")?)?;
        if !(0.0..=BYTE_CAP).contains(&bytes) { return None; }
        total += bytes;
        files.push(SceneFile { path: path.to_owned(), file: file.to_owned(), bytes: bytes as u64 });
    }
    let entry = object.get("entry")?.as_str()?;
    let entry_lower = entry.to_ascii_lowercase();
    if total > BYTE_CAP || !(entry_lower.ends_with(".html") || entry_lower.ends_with(".htm"))
        || !files.iter().any(|file| file.path == entry) { return None; }
    Some(Scene { entry: entry.to_owned(), layer, files })
}

/// isIconLicense (icon-pack.ts:31).
fn license_of(v: Option<&Json>) -> Option<License> {
    match v? {
        Json::String(s) => match s.as_str() {
            "MIT" => Some(License::Mit), "ISC" => Some(License::Isc), "Apache-2.0" => Some(License::Apache2),
            "OFL-1.1" => Some(License::Ofl11), "CC0-1.0" => Some(License::Cc0), "user" => Some(License::User), "own" => Some(License::Own),
            _ => None,
        },
        _ => None,
    }
}

/// checkIconSource (icon-pack.ts:154-163).
pub fn check_icon_source(raw: &Json) -> Option<IconSource> {
    let m = raw.as_object()?;
    let license = license_of(m.get("license"))?;
    let source = match m.get("source") {
        None => None,
        Some(Json::String(s)) if !s.is_empty() && !units_over(s, 0, s.len(), ICON_SOURCE_MAX) && !s.bytes().any(|c| c < 0x20 || c == 0x7f) => Some(s.clone()),
        Some(_) => return None,
    };
    let notice = match m.get("notice") {
        None => None,
        Some(Json::String(s)) if hash_name(s, "txt") => Some(s.clone()),
        Some(_) => return None,
    };
    Some(IconSource { license, source, notice })
}

/// readIconsRef (:326-334).
fn read_icons_ref(raw: Option<&Json>, warnings: &mut Vec<String>) -> Option<IconsRef> {
    let raw = raw?;
    let m = raw.as_object();
    let sources: Option<Vec<IconSource>> = match m.and_then(|m| m.get("sources")) {
        Some(Json::Array(list)) if !list.is_empty() && list.len() <= ICON_NAMES.len() => list.iter().map(check_icon_source).collect(),
        _ => None,
    };
    let file = match m.and_then(|m| m.get("file")) { Some(Json::String(s)) if hash_name(s, "json") => Some(s), _ => None };
    let count = m.and_then(|m| m.get("count")).and_then(js_integer).filter(|&c| c >= 1.0 && c <= ICON_NAMES.len() as f64);
    match (file, count, sources) {
        (Some(file), Some(count), Some(sources)) => Some(IconsRef { file: file.clone(), count: count as usize, sources }),
        _ => { warnings.push("bad-value:icons".to_string()); None }
    }
}

/// THEME_BG_AREAS (theme-catalog.ts:130).
fn area_of(key: &str) -> Option<Area> {
    match key { "window" => Some(Area::Window), "sidebar" => Some(Area::Sidebar), "chat" => Some(Area::Chat), "panel" => Some(Area::Panel), _ => None }
}

/// parseThemeFile (:337-367). `expected_id` "" is absent (TS `expectedId &&`).
pub fn parse_theme_file(input: &[u8], expected_id: &str) -> ThemeParse<ThemeFile> {
    let Some(raw) = read_json(input) else { return ThemeParse::LoadFailed };
    let Some((object, version)) = version_of(&raw) else { return ThemeParse::LoadFailed };
    if !matches!(object.get("format"), Some(Json::String(s)) if s == FILE_FORMAT) { return ThemeParse::LoadFailed; }
    if version > FORMAT_VERSION { return ThemeParse::FormatNewer; }
    let Some(source) = upgrade(object, version) else { return ThemeParse::LoadFailed };
    let id = match source.get("id") { Some(Json::String(s)) if is_theme_id(s) => s, _ => return ThemeParse::LoadFailed };
    if !expected_id.is_empty() && id != expected_id { return ThemeParse::LoadFailed; }
    let Some(name) = (match source.get("name") { Some(Json::String(s)) => clean_theme_name(s), _ => None }) else {
        return ThemeParse::LoadFailed;
    };
    let revision = match source.get("revision").and_then(js_integer) { Some(r) if r >= 0.0 => r, _ => return ThemeParse::LoadFailed };
    let mut warnings: Vec<String> = Vec::new();
    let Some(fonts) = read_fonts(source.get("fonts"), &mut warnings) else { return ThemeParse::LoadFailed };
    let font_ids: Vec<String> = fonts.iter().map(|(id, _)| id.clone()).collect();
    let mut backgrounds: Vec<(Area, Background)> = Vec::new();
    if let Some(Json::Object(map)) = source.get("backgrounds") {
        for (key, value) in entries(map) {
            let Some(area) = area_of(key) else { warn_key(&mut warnings, "unknown-key:", "backgrounds", key); continue };
            let mut where_ = String::from("backgrounds.");
            where_.push_str(key);
            if let Some(bg) = read_background(Some(value), area, &mut warnings, &where_) { backgrounds.push((area, bg)); }
        }
    }
    let updated_at = match source.get("updatedAt") { Some(Json::String(s)) => s.clone(), _ => String::new() };
    let values = read_values(source.get("values"), false, "values", &font_ids, &mut warnings);
    let light = read_values(source.get("light"), true, "light", &font_ids, &mut warnings);
    let dark = read_values(source.get("dark"), true, "dark", &font_ids, &mut warnings);
    let icons = read_icons_ref(source.get("icons"), &mut warnings);
    let scene = source.get("scene").and_then(|raw| {
        let scene = read_theme_scene(raw);
        if scene.is_none() { warnings.push("bad-value:scene".to_string()); }
        scene
    });
    let value = ThemeFile { id: id.clone(), name, revision, updated_at, values, light, dark, backgrounds, fonts, icons, scene };
    ThemeParse::Ready { value, warnings }
}
