fn is_composing(composing: bool, key_code: i64) -> bool {
    return composing || key_code == 229;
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

pub fn browser_key_action(
    key: &str, code: &str, mac: bool, meta: bool, ctrl: bool, alt: bool,
    shift: bool, composing: bool, key_code: i64, typing: bool
) -> i64 {
    if is_composing(composing, key_code) { return 0; }
    let command = (mac && meta && !ctrl) || (!mac && ctrl && !meta);
    let primary = command && !alt;
    let primary_alt = command && alt;
    let control = ctrl && !meta && !alt;
    let none = !ctrl && !meta && !alt;
    let alt_only = alt && !ctrl && !meta && !typing;
    if primary && !shift && fold_eq(key, "r") { return 1; }
    if none && !shift && fold_eq(key, "f5") { return 1; }
    if primary && shift && fold_eq(key, "r") { return 2; }
    if none && shift && fold_eq(key, "f5") { return 2; }
    if !mac && primary && !shift && fold_eq(key, "f5") { return 2; }
    if primary && !shift && fold_eq(key, "l") { return 3; }
    if mac && primary && !shift && fold_eq(key, "[") { return 4; }
    if !mac && alt_only && !shift && fold_eq(key, "arrowleft") { return 4; }
    if mac && primary && !shift && fold_eq(key, "]") { return 5; }
    if !mac && alt_only && !shift && fold_eq(key, "arrowright") { return 5; }
    if primary && !shift && fold_eq(key, "t") { return 6; }
    if primary && !shift && fold_eq(key, "w") { return 7; }
    if control && !shift && fold_eq(key, "tab") { return 8; }
    if primary && shift && code == "BracketRight" { return 8; }
    if control && shift && fold_eq(key, "tab") { return 9; }
    if primary && shift && code == "BracketLeft" { return 9; }
    if mac && primary_alt && !shift && code == "KeyI" { return 10; }
    if !mac && primary && shift && fold_eq(key, "i") { return 10; }
    if none && !shift && fold_eq(key, "f12") { return 10; }
    return 0;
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

pub fn accelerator_of(
    code: &str, key: &str, mac: bool, meta: bool, ctrl: bool, alt: bool, shift: bool
) -> Result<String, i64> {
    if modifier_only(key) { return Err(0); }
    let name = key_name(code);
    if name.len() == 0 { return Err(1); }
    if !meta && !ctrl && !alt && !shift { return Err(2); }

    let mut out = String::with_capacity(37);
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
