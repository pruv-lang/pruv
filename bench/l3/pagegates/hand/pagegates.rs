// the tab a number key picks: the first to the eighth, or the last one
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab { First, Second, Third, Fourth, Fifth, Sixth, Seventh, Eighth, Last }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { Reload, ReloadHard, Address, Back, Forward, NewTab, CloseTab, NextTab, PreviousTab, SelectTab(Tab), Devtools }

#[derive(Clone, Copy, PartialEq, Eq)]
enum Platform { Any, Mac, Other }

#[derive(Clone, Copy)]
enum Modifier { Primary, PrimaryAlt, Ctrl, CtrlAlt, Plain, Alt }

#[derive(Clone, Copy)]
enum KeyText { R, F5, L, Left, ArrowLeft, Right, ArrowRight, T, W, Tab, BracketRight, BracketLeft, KeyI, I, F12, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9 }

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
        16 => (SelectTab(Tab::First), KeyText::Digit1, Ctrl, false, Mac),
        17 => (SelectTab(Tab::Second), KeyText::Digit2, Ctrl, false, Mac),
        18 => (SelectTab(Tab::Third), KeyText::Digit3, Ctrl, false, Mac),
        19 => (SelectTab(Tab::Fourth), KeyText::Digit4, Ctrl, false, Mac),
        20 => (SelectTab(Tab::Fifth), KeyText::Digit5, Ctrl, false, Mac),
        21 => (SelectTab(Tab::Sixth), KeyText::Digit6, Ctrl, false, Mac),
        22 => (SelectTab(Tab::Seventh), KeyText::Digit7, Ctrl, false, Mac),
        23 => (SelectTab(Tab::Eighth), KeyText::Digit8, Ctrl, false, Mac),
        24 => (SelectTab(Tab::Last), KeyText::Digit9, Ctrl, false, Mac),
        25 => (SelectTab(Tab::First), KeyText::Digit1, CtrlAlt, false, Other),
        26 => (SelectTab(Tab::Second), KeyText::Digit2, CtrlAlt, false, Other),
        27 => (SelectTab(Tab::Third), KeyText::Digit3, CtrlAlt, false, Other),
        28 => (SelectTab(Tab::Fourth), KeyText::Digit4, CtrlAlt, false, Other),
        29 => (SelectTab(Tab::Fifth), KeyText::Digit5, CtrlAlt, false, Other),
        30 => (SelectTab(Tab::Sixth), KeyText::Digit6, CtrlAlt, false, Other),
        31 => (SelectTab(Tab::Seventh), KeyText::Digit7, CtrlAlt, false, Other),
        32 => (SelectTab(Tab::Eighth), KeyText::Digit8, CtrlAlt, false, Other),
        33 => (SelectTab(Tab::Last), KeyText::Digit9, CtrlAlt, false, Other),
        34 => (Devtools, KeyText::KeyI, PrimaryAlt, false, Mac),
        35 => (Devtools, KeyText::I, Primary, true, Other),
        36 => (Devtools, KeyText::F12, Plain, false, Any),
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
        KeyText::Digit1 => code == "Digit1",
        KeyText::Digit2 => code == "Digit2",
        KeyText::Digit3 => code == "Digit3",
        KeyText::Digit4 => code == "Digit4",
        KeyText::Digit5 => code == "Digit5",
        KeyText::Digit6 => code == "Digit6",
        KeyText::Digit7 => code == "Digit7",
        KeyText::Digit8 => code == "Digit8",
        KeyText::Digit9 => code == "Digit9",
    }
}

// the ctrl-alt rows also need the typed text to be the digit itself (AltGr produces another character)
fn digit_key(text: KeyText, key: &str) -> bool {
    match text {
        KeyText::Digit1 => key == "1",
        KeyText::Digit2 => key == "2",
        KeyText::Digit3 => key == "3",
        KeyText::Digit4 => key == "4",
        KeyText::Digit5 => key == "5",
        KeyText::Digit6 => key == "6",
        KeyText::Digit7 => key == "7",
        KeyText::Digit8 => key == "8",
        KeyText::Digit9 => key == "9",
        _ => false,
    }
}

pub fn table_action(key: &str, code: &str, mac: bool, meta: bool, ctrl: bool, alt: bool, shift: bool) -> Option<Action> {
    let command = (mac && meta && !ctrl) || (!mac && ctrl && !meta);
    let platform = if mac { Platform::Mac } else { Platform::Other };
    let mut index = 0;
    while index < 37 {
        let row = key_row(index);
        let modifier = match row.modifier {
            Modifier::Primary => command && !alt,
            Modifier::PrimaryAlt => command && alt,
            Modifier::Ctrl => ctrl && !meta && !alt,
            Modifier::CtrlAlt => ctrl && alt && !meta && digit_key(row.text, key),
            Modifier::Plain => !ctrl && !meta && !alt,
            Modifier::Alt => alt && !ctrl && !meta,
        };
        if (row.platform == Platform::Any || row.platform == platform) && row.shift == shift && modifier
            && row_matches(row.text, key, code) {
            return Some(row.action);
        }
        index += 1;
    }
    None
}

pub fn remote_owner(owner: &str) -> String {
    let mut result = String::with_capacity(7 + owner.len());
    result.push_str("remote:");
    result.push_str(owner);
    result
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem { LinkNewTab, LinkCopy, ImageSave, ImageCopy, SelectionCopy, SelectionToChat, Back, Forward, Reload, Find, Inspect }

pub fn menu_hidden(item: MenuItem) -> bool {
    match item {
        MenuItem::ImageCopy | MenuItem::Inspect => true,
        _ => false,
    }
}

pub fn find_clip(units: usize) -> usize { if units <= 1000 { units } else { 1000 } }

#[derive(Clone, Copy, Debug)]
pub struct PushedOwner { pub id: usize, pub count: u64 }

pub fn push_owner(order: &[PushedOwner], owner: usize) -> Vec<PushedOwner> {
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

pub fn large_file(size: u64) -> bool { size >= 104857600 }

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

pub fn png_dims(bytes: &[u8], size: u64) -> Result<Dimensions, PngError> {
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

pub fn png_output(expected: Dimensions, width: i64, height: i64, safe_integer: bool, readable: bool, encoded_size: u64) -> OutputVerdict {
    if !readable { return OutputVerdict::Unreadable; }
    if !image_dims_ok(width, height, safe_integer) { return OutputVerdict::Dimensions; }
    if width != expected.width || height != expected.height { return OutputVerdict::Mismatch; }
    if encoded_size == 0 || encoded_size > 20971520 { return OutputVerdict::Size; }
    OutputVerdict::Accepted
}
