#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { Miss, Reload, ReloadHard, Address, Back, Forward, NewTab, CloseTab, NextTab, PreviousTab, Devtools }

#[derive(Clone, Copy, PartialEq, Eq)]
enum Platform { Any, Mac, Other }

#[derive(Clone, Copy)]
enum Modifier { Primary, PrimaryAlt, Ctrl, Plain, Alt }

#[derive(Clone, Copy)]
enum KeyText { R, F5, L, Left, ArrowLeft, Right, ArrowRight, T, W, Tab, BracketRight, BracketLeft, KeyI, I, F12 }

#[derive(Clone, Copy)]
struct KeyRow {
    action: Action,
    text: KeyText,
    modifier: Modifier,
    shift: bool,
    platform: Platform,
}

const fn key_row(index: usize) -> KeyRow {
    use Action::*;
    use Modifier::*;
    use Platform::*;
    let (action, text, modifier, shift, platform) = match index {
        0 => (Reload, KeyText::R, Primary, false, Any),
        1 => (Reload, KeyText::F5, Plain, false, Any),
        2 => (ReloadHard, KeyText::R, Primary, true, Any),
        3 => (ReloadHard, KeyText::F5, Plain, true, Any),
        4 => (ReloadHard, KeyText::F5, Primary, false, Other),
        5 => (Address, KeyText::L, Primary, false, Any),
        6 => (Back, KeyText::Left, Primary, false, Mac),
        7 => (Back, KeyText::ArrowLeft, Alt, false, Other),
        8 => (Forward, KeyText::Right, Primary, false, Mac),
        9 => (Forward, KeyText::ArrowRight, Alt, false, Other),
        10 => (NewTab, KeyText::T, Primary, false, Any),
        11 => (CloseTab, KeyText::W, Primary, false, Any),
        12 => (NextTab, KeyText::Tab, Ctrl, false, Any),
        13 => (NextTab, KeyText::BracketRight, Primary, true, Any),
        14 => (PreviousTab, KeyText::Tab, Ctrl, true, Any),
        15 => (PreviousTab, KeyText::BracketLeft, Primary, true, Any),
        16 => (Devtools, KeyText::KeyI, PrimaryAlt, false, Mac),
        17 => (Devtools, KeyText::I, Primary, true, Other),
        18 => (Devtools, KeyText::F12, Plain, false, Any),
        _ => unreachable!(),
    };
    KeyRow { action, text, modifier, shift, platform }
}

fn fold_eq(key: &str, literal: &str) -> bool {
    let key = key.as_bytes();
    let expected = literal.as_bytes();
    if key.len() != expected.len() { return false; }
    let mut index = 0;
    while index < expected.len() {
        let mut byte = key[index];
        if b'A' <= byte && byte <= b'Z' { byte += 32; }
        if byte != expected[index] { return false; }
        index += 1;
    }
    true
}

fn row_matches(text: KeyText, key: &str, code: &str) -> bool {
    match text {
        KeyText::R => fold_eq(key, "r"),
        KeyText::F5 => fold_eq(key, "f5"),
        KeyText::L => fold_eq(key, "l"),
        KeyText::Left => fold_eq(key, "["),
        KeyText::ArrowLeft => fold_eq(key, "arrowleft"),
        KeyText::Right => fold_eq(key, "]"),
        KeyText::ArrowRight => fold_eq(key, "arrowright"),
        KeyText::T => fold_eq(key, "t"),
        KeyText::W => fold_eq(key, "w"),
        KeyText::Tab => fold_eq(key, "tab"),
        KeyText::BracketRight => code == "BracketRight",
        KeyText::BracketLeft => code == "BracketLeft",
        KeyText::KeyI => code == "KeyI",
        KeyText::I => fold_eq(key, "i"),
        KeyText::F12 => fold_eq(key, "f12"),
    }
}

pub fn table_action(key: &str, code: &str, mac: bool, meta: bool, ctrl: bool, alt: bool, shift: bool) -> Action {
    let command = (mac && meta && !ctrl) || (!mac && ctrl && !meta);
    let platform = if mac { Platform::Mac } else { Platform::Other };
    let mut index = 0;
    while index < 19 {
        let row = key_row(index);
        let modifier = match row.modifier {
            Modifier::Primary => command && !alt,
            Modifier::PrimaryAlt => command && alt,
            Modifier::Ctrl => ctrl && !meta && !alt,
            Modifier::Plain => !ctrl && !meta && !alt,
            Modifier::Alt => alt && !ctrl && !meta,
        };
        if (row.platform == Platform::Any || row.platform == platform) && row.shift == shift && modifier
            && row_matches(row.text, key, code) {
            return row.action;
        }
        index += 1;
    }
    Action::Miss
}

pub fn remote_owner(owner: &str) -> String {
    let mut result = String::with_capacity(7 + owner.len());
    result.push_str("remote:");
    result.push_str(owner);
    result
}

pub fn menu_hidden(item: &str) -> bool { item == "image-copy" || item == "inspect" }

pub fn find_clip(units: i64) -> i64 { if units <= 1000 { units } else { 1000 } }

#[derive(Clone, Copy, Debug)]
pub struct PushedOwner { pub id: i64, pub count: i64 }

pub fn push_owner(order: &[PushedOwner], owner: i64) -> Vec<PushedOwner> {
    let mut index: usize = 0;
    let mut slot = order.len();
    let mut count = 1;
    while index < order.len() {
        let entry = order[index];
        if entry.id == owner {
            slot = index;
            count = entry.count;
            if count < 9007199254740992 { count += 1; }
            break;
        }
        index += 1;
    }
    let mut result = Vec::with_capacity(if order.len() == 32 || slot < order.len() { order.len() } else { order.len() + 1 });
    index = if order.len() == 32 && slot == order.len() { 1 } else { 0 };
    while index < order.len() {
        if index != slot { result.push(order[index]); }
        index += 1;
    }
    result.push(PushedOwner { id: owner, count });
    result
}

pub fn uuid_ok(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        let b = bytes[i];
        if i == 8 || i == 13 || i == 18 || i == 23 {
            if b != b'-' { return false; }
        } else if !((b'0' <= b && b <= b'9') || (b'A' <= b && b <= b'F') || (b'a' <= b && b <= b'f')) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn large_file(size: i64) -> bool { size >= 104857600 }

pub fn image_dims_ok(width: i64, height: i64, safe_integer: bool) -> bool {
    if !safe_integer || width < 1 || height < 1 || width > 16384 || height > 16384 { return false; }
    width * height <= 16777216
}

#[derive(Debug, PartialEq, Eq)]
pub struct Dimensions { pub width: i64, pub height: i64 }

#[derive(Debug, PartialEq, Eq)]
pub enum PngError { Empty, OverLimit, Format, Dimensions }

fn header_word(bytes: &[u8], at: usize) -> u32 {
    u32::from(bytes[at]) * 16777216 + u32::from(bytes[at + 1]) * 65536
        + u32::from(bytes[at + 2]) * 256 + u32::from(bytes[at + 3])
}

pub fn png_dims(bytes: &[u8], size: i64) -> Result<Dimensions, PngError> {
    if size == 0 { return Err(PngError::Empty); }
    if size > 20971520 { return Err(PngError::OverLimit); }
    if bytes.len() < 33 || header_word(bytes, 0) != 2303741511 || header_word(bytes, 4) != 218765834
        || header_word(bytes, 8) != 13 || header_word(bytes, 12) != 1229472850 {
        return Err(PngError::Format);
    }
    let width = i64::from(header_word(bytes, 16));
    let height = i64::from(header_word(bytes, 20));
    if !image_dims_ok(width, height, true) { return Err(PngError::Dimensions); }
    Ok(Dimensions { width, height })
}

#[derive(Debug, PartialEq, Eq)]
pub enum OutputVerdict { Accepted, Unreadable, Dimensions, Mismatch, Size }

pub fn png_output(expected: Dimensions, width: i64, height: i64, safe_integer: bool, readable: bool, encoded_size: i64) -> OutputVerdict {
    if !readable { return OutputVerdict::Unreadable; }
    if !image_dims_ok(width, height, safe_integer) { return OutputVerdict::Dimensions; }
    if width != expected.width || height != expected.height { return OutputVerdict::Mismatch; }
    if encoded_size == 0 || encoded_size > 20971520 { return OutputVerdict::Size; }
    OutputVerdict::Accepted
}
