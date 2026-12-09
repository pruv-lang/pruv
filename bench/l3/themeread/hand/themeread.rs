//! LMAP-VT hand Rust: Lair ef6c8adb0 src/logic/theme-values.ts `isObject` 256, `upgrade` 260-268, `versionOf` 269-271,
//! `isImageRange` 285-286, `readBackground` 288-303, `parseThemeState` 369-378, `parseTargetsFile` 380-395 (see ../README.md).
//! The host passes the file bytes; this module reads them with serde_json into a `Value` (features
//! `preserve_order`: JSON.parse key order and duplicate keys = last value at the first place; `arbitrary_precision`: a
//! number keeps its text and is read with `str::parse::<f64>`, so 1e400 is +inf as in JS) and walks `&Value`.
#![allow(dead_code)] // copied callees keep their full enums / is_font_id (LMAP-VU reads fonts)
use serde_json::{Map, Value};

// ---------------------------------------------------------------- copied callees (read-only)
// Copied unchanged from bench/l3/themecheck/hand/themecheck.rs (LMAP-VL): fold 20-23, units_over / units_prefix 135-167,
// space_width / space_before / trim_start / trim_end / fold_at 169-232, the type block 263-268 / 273-274 / 291-297,
// is_theme_id / lower_hex / ext_is / is_hash_name / is_image_name 306-346, position_word / coerce_position_text 446-481,
// ascii_at 484-486, js_round 539-544, coerce_number_text 555-579, bg_opacity_max / round_bg_opacity 582-588, integer 650-652,
// fit_of / pos_of / bad / check_background_fields 715-780.
fn fold(byte: u8) -> u8 {
    if 65 <= byte && byte <= 90 { return byte + 32; }
    byte
}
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
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pos { Center, Top, Bottom, Left, Right }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit { Cover, Contain, Tile, Center }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Area { Window, Sidebar, Chat, Panel, Target }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reject { UnknownKey, BadFormat, OutOfRange, ContrastLow, FontMissing }
pub enum Val<'a> { Absent, Text(&'a str), Num(f64), Other }
#[derive(Clone, PartialEq, Debug)]
pub struct Bg { pub image: Option<String>, pub opacity: f64, pub fit: Fit, pub position: Pos, pub blur: f64, pub source: Option<String> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BgField { Opacity, Fit, Position, Blur }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BgBad { pub field: BgField, pub code: Reject }
pub struct BgPatch<'a> { pub opacity: Val<'a>, pub fit: Val<'a>, pub position: Val<'a>, pub blur: Val<'a> }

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
// ---- coercePositionText (:93-98). None: the value stays as it is.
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

// ---- imageHeader (:399-425)
fn ascii_at(b: &[u8], at: usize, text: &[u8]) -> bool {
    at + text.len() <= b.len() && &b[at..at + text.len()] == text
}
// JS Math.round (the Pruv f64_round builtin, R-6z1-14): ties toward +inf, a zero result keeps the sign of x.
fn js_round(x: f64) -> f64 {
    let floor: f64 = x.floor();
    let r: f64 = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if r == 0.0 { r.copysign(x) } else { r }
}
// ---- coerceNumberText (:86-91) on a string value. None: the value stays as it is.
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

// ---- bgOpacityMax / roundBgOpacity (:219-222)
pub fn bg_opacity_max(area: Area) -> f64 {
    if area == Area::Window { 1.0 } else { 0.6 }
}

pub fn round_bg_opacity(value: f64) -> f64 {
    js_round(value * 100.0) / 100.0
}
fn integer(x: f64) -> bool {
    x.is_finite() && x.trunc() == x
}
// ---- checkBackgroundFields (:228-252)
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
// From shared/hand/shared.rs:25-49 and 160-200 (LMAP-H validRef: targets.ts HOST / TARGET_ID), unchanged.
fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut k = 0;
    while k < a.len() {
        if a[k] != b[k] {
            return false;
        }
        k += 1;
    }
    true
}

fn id_byte(c: u8) -> bool {
    (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95 || c == 45
}

/// `^(?:local|h-[0-9A-Za-z_-]{1,64})$`
pub fn is_target_host(host: &str) -> bool {
    if same(host, "local") {
        return true;
    }
    let h = host.as_bytes();
    if h.len() < 3 || h.len() > 66 || h[0] != 104 || h[1] != 45 {
        return false;
    }
    let mut k = 2;
    while k < h.len() {
        if !id_byte(h[k]) {
            return false;
        }
        k += 1;
    }
    true
}

/// `^[0-9A-Za-z_.:-]{1,128}$`
pub fn is_target_ref(id: &str) -> bool {
    let d = id.as_bytes();
    if d.len() < 1 || d.len() > 128 {
        return false;
    }
    let mut k = 0;
    while k < d.len() {
        if !id_byte(d[k]) && d[k] != 46 && d[k] != 58 {
            return false;
        }
        k += 1;
    }
    true
}

// ---------------------------------------------------------------- LMAP-VT: Lair ef6c8adb0 src/logic/theme-values.ts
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
#[derive(Debug, PartialEq)]
pub struct ThemeState { pub active: Option<String>, pub order: Vec<String> }
/// THEME_TARGET_KINDS (theme-catalog.ts:132).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TargetKind { Set, Session }
/// `[min, max]` image channel range (0..=255 integers, min <= max).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ImageRange { pub lo: u8, pub hi: u8 }
/// ThemeBackground: the checked fields with image / source (themecheck `Bg`) and the optional range.
#[derive(Clone, PartialEq, Debug)]
pub struct Background { pub bg: Bg, pub range: Option<ImageRange> }
#[derive(Debug, PartialEq)]
pub struct TargetItem { pub host: String, pub kind: TargetKind, pub id: String, pub bg: Background, pub seen_at: String }
/// ThemeTargetsFile without its constant `format` / `formatVersion`; `revision` is a JS number (`Math.max(0, Math.trunc(r))`).
#[derive(Debug, PartialEq)]
pub struct TargetsFile { pub revision: f64, pub items: Vec<TargetItem> }

/// THEME_BG_DEFAULT (theme-catalog.ts:174).
fn bg_default() -> Bg {
    Bg { image: None, opacity: 0.12, fit: Fit::Cover, position: Pos::Center, blur: 0.0, source: None }
}

/// A JSON number as JS reads it (`arbitrary_precision` keeps the text; Rust's parse is correctly rounded like JSON.parse).
fn number(n: &serde_json::Number) -> f64 {
    n.as_str().parse::<f64>().unwrap_or(f64::NAN)
}

fn js_integer(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => {
            let x = number(n);
            if integer(x) { Some(x) } else { None }
        }
        _ => None,
    }
}

// isObject (:256) is `Value::as_object`.
/// upgrade (:260-268): MIGRATIONS is empty and versionOf requires >= 1, so at THEME_FORMAT_VERSION 1 the loop never
/// runs and the raw record comes back unchanged. The loop is kept over the empty table.
fn upgrade(raw: &Map<String, Value>, from: f64) -> Option<&Map<String, Value>> {
    let migrations: [fn(&Map<String, Value>) -> Map<String, Value>; 0] = [];
    let mut version = from;
    while version < FORMAT_VERSION {
        if migrations.is_empty() { return None; }
        version += 1.0;
    }
    Some(raw)
}

/// versionOf (:269-271): an object whose `formatVersion` is an integer >= 1.
fn version_of(raw: &Value) -> Option<(&Map<String, Value>, f64)> {
    let object = raw.as_object()?;
    let v = js_integer(object.get("formatVersion")?)?;
    if v >= 1.0 { Some((object, v)) } else { None }
}

fn val_of(v: Option<&Value>) -> Val<'_> {
    match v {
        None => Val::Absent,
        Some(Value::String(s)) => Val::Text(s),
        Some(Value::Number(n)) => Val::Num(number(n)),
        Some(_) => Val::Other,
    }
}

/// isImageRange (:285-286).
fn image_range(v: Option<&Value>) -> Option<ImageRange> {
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

/// readBackground (:288-303).
pub fn read_background(raw: Option<&Value>, area: Area, warnings: &mut Vec<String>, where_: &str) -> Option<Background> {
    let raw = raw?.as_object()?;
    let image: Option<&str> = match raw.get("image") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if is_image_name(s) => Some(s),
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
    let range = if image.is_some() { image_range(raw.get("range")) } else { None };
    if area == Area::Target {
        if let Some(source) = raw.get("source") {
            match (image, source) {
                (Some(image), Value::String(s)) if bg.blur > 0.0 && is_image_name(s) && s != image => bg.source = Some(s.clone()),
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
fn read_json(input: &[u8]) -> Option<Value> {
    if too_deep(input) { return None; }
    let mut de = serde_json::Deserializer::from_slice(input);
    de.disable_recursion_limit();
    let value = <Value as serde::Deserialize>::deserialize(&mut de).ok()?;
    de.end().ok()?;
    Some(value)
}

/// parseThemeState (:369-378).
pub fn parse_theme_state(input: &[u8]) -> ThemeParse<ThemeState> {
    let Some(raw) = read_json(input) else { return ThemeParse::LoadFailed };
    let Some((object, version)) = version_of(&raw) else { return ThemeParse::LoadFailed };
    if version > FORMAT_VERSION { return ThemeParse::FormatNewer; }
    let Some(source) = upgrade(object, version) else { return ThemeParse::LoadFailed };
    let Some(Value::Array(list)) = source.get("order") else { return ThemeParse::LoadFailed };
    // [...new Set(order.filter(isThemeId))].slice(0, maxThemes): first-seen order, cut at 20 (at most 20 compares each).
    let mut order: Vec<String> = Vec::new();
    for item in list {
        if order.len() == MAX_THEMES { break; }
        if let Value::String(s) = item {
            if is_theme_id(s) && !order.iter().any(|o| o == s) { order.push(s.clone()); }
        }
    }
    let active = match source.get("active") {
        Some(Value::String(s)) if is_theme_id(s) => Some(s.clone()),
        _ => None,
    };
    ThemeParse::Ready { value: ThemeState { active, order }, warnings: Vec::new() }
}

fn item_where(index: usize, tail: &str) -> String {
    let mut w = String::from("items.");
    w.push_str(&index.to_string());
    w.push_str(tail);
    w
}

/// parseTargetsFile (:380-395).
pub fn parse_targets_file(input: &[u8]) -> ThemeParse<TargetsFile> {
    let Some(raw) = read_json(input) else { return ThemeParse::LoadFailed };
    let Some((object, version)) = version_of(&raw) else { return ThemeParse::LoadFailed };
    let format_ok = matches!(object.get("format"), Some(Value::String(s)) if s == TARGETS_FORMAT);
    let Some(Value::Number(revision)) = object.get("revision") else { return ThemeParse::LoadFailed };
    if !format_ok || !matches!(object.get("items"), Some(Value::Array(_))) { return ThemeParse::LoadFailed; }
    if version > FORMAT_VERSION { return ThemeParse::FormatNewer; }
    let Some(source) = upgrade(object, version) else { return ThemeParse::LoadFailed };
    let Some(Value::Array(list)) = source.get("items") else { return ThemeParse::LoadFailed };
    let mut warnings: Vec<String> = Vec::new();
    let mut items: Vec<TargetItem> = Vec::new();
    for (index, item) in list.iter().enumerate() {
        let head = item.as_object().and_then(|o| {
            let host = match o.get("host") { Some(Value::String(s)) if is_target_host(s) => s, _ => return None };
            let kind = match o.get("kind") {
                Some(Value::String(s)) if s == "set" => TargetKind::Set,
                Some(Value::String(s)) if s == "session" => TargetKind::Session,
                _ => return None,
            };
            let id = match o.get("id") { Some(Value::String(s)) if is_target_ref(s) => s, _ => return None };
            Some((o, host, kind, id))
        });
        let Some((o, host, kind, id)) = head else { warn(&mut warnings, "bad-value:", &item_where(index, ""), ""); continue; };
        let where_ = item_where(index, ".bg");
        let bg = read_background(o.get("bg"), Area::Target, &mut warnings, &where_);
        let Some(bg) = bg.filter(|b| b.bg.image.is_some()) else { warn(&mut warnings, "bad-value:", &where_, ""); continue; };
        let seen_at = match o.get("seenAt") {
            Some(Value::String(s)) => s[..units_prefix(s, SEEN_AT_UNITS)].to_owned(),
            _ => String::new(),
        };
        // items.slice(0, targetItems) after the walk: later items still add their warnings.
        if items.len() < TARGET_ITEMS {
            items.push(TargetItem { host: host.clone(), kind, id: id.clone(), bg, seen_at });
        }
    }
    let r = number(revision);
    let t = if r.is_finite() { r.trunc() } else { r };
    let revision = if t > 0.0 { t } else { 0.0 };
    ThemeParse::Ready { value: TargetsFile { revision, items }, warnings }
}

