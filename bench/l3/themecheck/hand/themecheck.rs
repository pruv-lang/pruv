// LMAP-AEG hand Rust port of Lair fc7754176 src/logic/theme-values.ts (see ../README.md).

use std::collections::HashMap;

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

pub fn parse_file_icon_map(text: &str, icon_names: &[String]) -> ParsedFileMap {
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
        } else if !icon_names.iter().any(|icon| icon == name) {
            parsed.unknown = true;
        } else {
            parsed.map.insert(ext.to_string(), name.to_string());
        }
    }
    parsed
}

fn check_file_map(value: &Val, icon_names: &[String]) -> Result<Value, Reject> {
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

pub fn check_theme_value(row: &Row, value: &Val, font_ids: &[String], icon_names: &[String]) -> Result<Value, Reject> {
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
pub fn check_theme_patch(patch: &[PatchEntry], catalog: &HashMap<String, Row>, font_ids: &[String], icon_names: &[String]) -> PatchResult {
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
