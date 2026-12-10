#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform { Mac, Other }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab { First, Second, Third, Fourth, Fifth, Sixth, Seventh, Eighth, Last }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { Reload, ReloadHard, Address, Back, Forward, NewTab, CloseTab, NextTab, PreviousTab, SelectTab(Tab), Devtools }

pub struct KeyEvent {
    pub key: String,
    pub code: String,
    pub meta: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub alt_graph: bool,
    pub composing: bool,
    pub key_code: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureError { ModifierOnly, Invalid, NeedModifier }

fn is_composing(event: &KeyEvent) -> bool {
    return event.composing || event.key_code == 229;
}

fn fold_eq(key: &str, literal: &str) -> bool {
    let bytes = key.as_bytes();
    let expected = literal.as_bytes();
    if bytes.len() != expected.len() { return false; }
    let mut i: usize = 0;
    while i < expected.len() {
        let mut byte = bytes[i];
        if b'A' <= byte && byte <= b'Z' { byte = byte + 32; }
        if byte != expected[i] { return false; }
        i = i + 1;
    }
    return true;
}

fn digit_tab(code: &str) -> Option<Tab> {
    if code == "Digit1" { return Some(Tab::First); }
    if code == "Digit2" { return Some(Tab::Second); }
    if code == "Digit3" { return Some(Tab::Third); }
    if code == "Digit4" { return Some(Tab::Fourth); }
    if code == "Digit5" { return Some(Tab::Fifth); }
    if code == "Digit6" { return Some(Tab::Sixth); }
    if code == "Digit7" { return Some(Tab::Seventh); }
    if code == "Digit8" { return Some(Tab::Eighth); }
    if code == "Digit9" { return Some(Tab::Last); }
    return None;
}

pub fn browser_key_action(event: &KeyEvent, platform: Platform, typing: bool, web: bool) -> Option<Action> {
    if is_composing(event) { return None; }
    let key: &str = &event.key;
    let mac = match platform { Platform::Mac => true, Platform::Other => false };
    let meta = event.meta;
    let ctrl = event.ctrl;
    let alt = event.alt;
    let shift = event.shift;
    let command = (mac && meta && !ctrl) || (!mac && ctrl && !meta);
    let primary = command && !alt;
    let primary_alt = command && alt;
    let control = ctrl && !meta && !alt;
    let ctrl_alt = ctrl && alt && !meta && !event.alt_graph;
    let none = !ctrl && !meta && !alt;
    let alt_only = alt && !ctrl && !meta && !typing;
    if primary && !shift && fold_eq(key, "r") { return Some(Action::Reload); }
    if none && !shift && fold_eq(key, "f5") { return Some(Action::Reload); }
    if primary && shift && fold_eq(key, "r") { return Some(Action::ReloadHard); }
    if none && shift && fold_eq(key, "f5") { return Some(Action::ReloadHard); }
    if !mac && primary && !shift && fold_eq(key, "f5") { return Some(Action::ReloadHard); }
    if primary && !shift && fold_eq(key, "l") { return Some(Action::Address); }
    if mac && primary && !shift && fold_eq(key, "[") { return Some(Action::Back); }
    if !mac && alt_only && !shift && fold_eq(key, "arrowleft") { return Some(Action::Back); }
    if mac && primary && !shift && fold_eq(key, "]") { return Some(Action::Forward); }
    if !mac && alt_only && !shift && fold_eq(key, "arrowright") { return Some(Action::Forward); }
    if primary && !shift && fold_eq(key, "t") { return Some(Action::NewTab); }
    if primary && !shift && fold_eq(key, "w") { return Some(Action::CloseTab); }
    if control && !shift && fold_eq(key, "tab") { return Some(Action::NextTab); }
    if primary && shift && event.code == "BracketRight" { return Some(Action::NextTab); }
    if control && shift && fold_eq(key, "tab") { return Some(Action::PreviousTab); }
    if primary && shift && event.code == "BracketLeft" { return Some(Action::PreviousTab); }
    if !web && !shift && ((mac && control) || (!mac && ctrl_alt)) {
        match digit_tab(&event.code) {
            Some(tab) => { return Some(Action::SelectTab(tab)); }
            None => {}
        }
    }
    if mac && primary_alt && !shift && event.code == "KeyI" { return Some(Action::Devtools); }
    if !mac && primary && shift && fold_eq(key, "i") { return Some(Action::Devtools); }
    if none && !shift && fold_eq(key, "f12") { return Some(Action::Devtools); }
    return None;
}

fn modifier_only(key: &str) -> bool {
    return key == "Control" || key == "Shift" || key == "Alt" || key == "Meta"
        || key == "AltGraph" || key == "OS";
}

fn key_name(code: &str) -> &str {
    if code == "Space" { return "Space"; }
    if code == "Enter" { return "Return"; }
    if code == "Tab" { return "Tab"; }
    if code == "Backspace" { return "Backspace"; }
    if code == "Delete" { return "Delete"; }
    if code == "Insert" { return "Insert"; }
    if code == "Home" { return "Home"; }
    if code == "End" { return "End"; }
    if code == "PageUp" { return "PageUp"; }
    if code == "PageDown" { return "PageDown"; }
    if code == "ArrowUp" { return "Up"; }
    if code == "ArrowDown" { return "Down"; }
    if code == "ArrowLeft" { return "Left"; }
    if code == "ArrowRight" { return "Right"; }
    if code == "Minus" { return "-"; }
    if code == "Equal" { return "="; }
    if code == "Comma" { return ","; }
    if code == "Period" { return "."; }
    if code == "Slash" { return "/"; }
    if code == "Semicolon" { return ";"; }
    if code == "Quote" { return "'"; }
    if code == "BracketLeft" { return "["; }
    if code == "BracketRight" { return "]"; }
    if code == "Backslash" { return "\\"; }
    if code == "Backquote" { return "`"; }
    let bytes = code.as_bytes();
    let n = bytes.len();
    if n == 4 && bytes[0] == b'K' && bytes[1] == b'e' && bytes[2] == b'y'
        && b'A' <= bytes[3] && bytes[3] <= b'Z' {
        return &code[3..4];
    }
    if n == 6 && bytes[0] == b'D' && bytes[1] == b'i' && bytes[2] == b'g'
        && bytes[3] == b'i' && bytes[4] == b't' && b'0' <= bytes[5] && bytes[5] <= b'9' {
        return &code[5..6];
    }
    if n == 2 && bytes[0] == b'F' && b'1' <= bytes[1] && bytes[1] <= b'9' {
        return code;
    }
    if n == 3 && bytes[0] == b'F'
        && ((bytes[1] == b'1' && b'0' <= bytes[2] && bytes[2] <= b'9')
         || (bytes[1] == b'2' && b'0' <= bytes[2] && bytes[2] <= b'4')) {
        return code;
    }
    if n == 7 && bytes[0] == b'N' && bytes[1] == b'u' && bytes[2] == b'm'
        && bytes[3] == b'p' && bytes[4] == b'a' && bytes[5] == b'd'
        && b'0' <= bytes[6] && bytes[6] <= b'9' {
        return &code[6..7];
    }
    return "";
}

pub fn accelerator_of(event: &KeyEvent, platform: Platform) -> Result<String, CaptureError> {
    if modifier_only(&event.key) { return Err(CaptureError::ModifierOnly); }
    let code: &str = &event.code;
    let name = key_name(code);
    if name.len() == 0 { return Err(CaptureError::Invalid); }
    let meta = event.meta;
    let ctrl = event.ctrl;
    let alt = event.alt;
    let shift = event.shift;
    if !meta && !ctrl && !alt && !shift { return Err(CaptureError::NeedModifier); }

    let mut out = String::with_capacity(37);
    let mac = match platform { Platform::Mac => true, Platform::Other => false };
    if mac {
        if meta { out.push_str("Command+"); }
        if ctrl { out.push_str("Control+"); }
    } else {
        if ctrl { out.push_str("Control+"); }
        if meta { out.push_str("Super+"); }
    }
    if alt { out.push_str("Alt+"); }
    if shift { out.push_str("Shift+"); }
    // Only the numpad branch yields a one-byte name from a seven-byte code.
    if name.len() == 1 && code.len() == 7 { out.push_str("num"); }
    out.push_str(name);
    return Ok(out);
}
