#![allow(dead_code)]

// Streaming terminal-text cleaner: drop CSI, OSC/DCS/SOS/PM/APC strings and C0/C1/DEL
// controls, keep tab/LF/CR, then fold CR and CRLF to a single LF.

// CtrlStringEsc: a control string right after ESC (possible ST).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Plain, Esc, EscInter, Csi, CtrlString, CtrlStringEsc }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Emit { Nothing, Char, Newline }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnitKind { Code, Other }
// skip_lf: an LF right after a CR must be skipped.
#[derive(Clone, Copy)]
pub struct AnsState { pub mode: Mode, pub skip_lf: bool }
#[derive(Clone, Copy)]
pub struct Step { pub state: AnsState, pub emit: Emit }
// Code: an ASCII or U+0080..U+009F character, its code in `code`. Other: anything else (`code` is 0, never read).
#[derive(Clone, Copy)]
pub struct Unit { pub kind: UnitKind, pub code: u8 }

// A step that emits nothing.
fn to(mode: Mode, skip_lf: bool) -> Step {
    Step { state: AnsState { mode, skip_lf }, emit: Emit::Nothing }
}

// Emit one kept character through the CR/LF fold.
fn emit(skip_lf: bool, u: Unit) -> Step {
    if skip_lf && u.kind == UnitKind::Code && u.code == 10 { return to(Mode::Plain, false); }
    if u.kind == UnitKind::Code && u.code == 13 {
        return Step { state: AnsState { mode: Mode::Plain, skip_lf: true }, emit: Emit::Newline };
    }
    Step { state: AnsState { mode: Mode::Plain, skip_lf: false }, emit: Emit::Char }
}

fn trans(st: AnsState, u: Unit) -> Step {
    let skip = st.skip_lf;
    let code = u.kind == UnitKind::Code;
    let c = u.code;
    let mut mode = st.mode;
    if mode == Mode::CtrlStringEsc {
        if code && c == b'\\' { return to(Mode::Plain, skip); }
        mode = Mode::CtrlString;
    }
    if mode == Mode::Esc || mode == Mode::EscInter {
        if code && 32 <= c && c <= 47 { return to(Mode::EscInter, skip); }
        if mode == Mode::Esc {
            if code && c == b'[' { return to(Mode::Csi, skip); }
            if code && (c == b']' || c == b'P' || c == b'X' || c == b'^' || c == b'_') { return to(Mode::CtrlString, skip); }
        }
        if code && 48 <= c && c <= 126 { return to(Mode::Plain, skip); }
        mode = Mode::Plain;
    }
    if mode == Mode::Csi {
        if code && 64 <= c && c <= 126 { return to(Mode::Plain, skip); }
        return to(Mode::Csi, skip);
    }
    if mode == Mode::CtrlString {
        if code && (c == 7 || c == 156) { return to(Mode::Plain, skip); }
        if code && c == 27 { return to(Mode::CtrlStringEsc, skip); }
        return to(Mode::CtrlString, skip);
    }
    if !code { return emit(skip, u); }
    if c == 27 { return to(Mode::Esc, skip); }
    if c == 155 { return to(Mode::Csi, skip); }
    if c == 157 || c == 144 || c == 159 || c == 158 || c == 152 { return to(Mode::CtrlString, skip); }
    if c == 9 || c == 10 || c == 13 { return emit(skip, u); }
    if c < 32 || c == 127 || (128 <= c && c <= 159) { return to(Mode::Plain, skip); }
    emit(skip, u)
}

// The character starting at byte i.
fn unit_at(s: &str, i: usize) -> Unit {
    let bytes = s.as_bytes();
    let b = bytes[i];
    if b < 128 { return Unit { kind: UnitKind::Code, code: b }; }
    if b == 194 && i + 1 < bytes.len() {
        if bytes[i + 1] < 160 { return Unit { kind: UnitKind::Code, code: bytes[i + 1] }; }
    }
    Unit { kind: UnitKind::Other, code: 0 }
}

// End of the character starting at boundary i.
fn next(s: &str, i: usize) -> usize {
    let mut j = i + 1;
    while j < s.len() && !s.is_char_boundary(j) { j += 1; }
    j
}

pub fn term_plain(state: AnsState, data: &str) -> String {
    let mut st = state;
    let mut out = String::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        let j = next(data, i);
        let t = trans(st, unit_at(data, i));
        st = t.state;
        if t.emit == Emit::Char { out.push_str(&data[i..j]); }
        if t.emit == Emit::Newline { out.push_str("\n"); }
        i = j;
    }
    out
}

pub fn term_state(state: AnsState, data: &str) -> AnsState {
    let mut st = state;
    let mut i = 0;
    while i < data.len() {
        st = trans(st, unit_at(data, i)).state;
        i = next(data, i);
    }
    st
}

struct Cut { start: usize, end: usize }

pub fn display_utf16_max() -> usize { 8000 }

pub fn raw_policy_max() -> usize { 8000 }

fn horizontal(b: u8) -> bool { b == b' ' || b == b'\t' }

fn is_decoration(cp: u32) -> bool {
    cp == 0x2705 || cp == 0x274c || cp == 0x26a0 || cp == 0x2713 ||
    cp == 0x2714 || cp == 0x2717 || cp == 0x2718 || cp == 0x2022 ||
    cp == 0x25cf || cp == 0x2728 || cp == 0x1f680 || cp == 0x1f389 || cp == 0x1f4e6
}

fn decoration_cut(line: &str) -> Cut {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && horizontal(bytes[i]) { i += 1; }
    if i == bytes.len() || !line.is_char_boundary(i) { return Cut { start: 0, end: 0 }; }
    let mut j = next(line, i);
    let mut cp = 0;
    if j - i == 3 {
        cp = (u32::from(bytes[i] & 15) << 12) |
             (u32::from(bytes[i + 1] & 63) << 6) | u32::from(bytes[i + 2] & 63);
    }
    if j - i == 4 {
        cp = (u32::from(bytes[i] & 7) << 18) |
             (u32::from(bytes[i + 1] & 63) << 12) |
             (u32::from(bytes[i + 2] & 63) << 6) | u32::from(bytes[i + 3] & 63);
    }
    if !is_decoration(cp) || (j < bytes.len() && !horizontal(bytes[j])) {
        return Cut { start: 0, end: 0 };
    }
    while j < bytes.len() && horizontal(bytes[j]) { j += 1; }
    if !line.is_char_boundary(j) { return Cut { start: 0, end: 0 }; }
    Cut { start: i, end: j }
}

fn push_stripped(mut out: String, line: &str) -> String {
    let cut = decoration_cut(line);
    out.push_str(&line[..cut.start]);
    out.push_str(&line[cut.end..]);
    out
}

pub fn strip_decoration(line: &str) -> String {
    if line.len() < 3 { return line.to_owned(); }
    let out = String::with_capacity(line.len());
    push_stripped(out, line)
}

fn tail_start(text: &str, budget: usize) -> usize {
    if text.len() <= budget { return 0; }
    let mut end = text.len();
    let mut left = budget;
    while end > 0 && left > 0 {
        let mut start = end - 1;
        while start > 0 && !text.is_char_boundary(start) { start -= 1; }
        let mut units = 1;
        if end - start == 4 { units = 2; }
        if units > left { break; }
        left -= units;
        end = start;
    }
    end
}

fn utf16_units(text: &str) -> usize {
    let mut i = 0;
    let mut units = 0;
    while i < text.len() {
        let j = next(text, i);
        units += 1;
        if j - i == 4 { units += 1; }
        i = j;
    }
    units
}

pub fn trim_utf16_tail(text: &str) -> String {
    let start = tail_start(text, display_utf16_max());
    text[start..].to_owned()
}

pub fn bounded_tail(current: &str, piece: &str) -> String {
    if piece.is_empty() { return current.to_owned(); }
    let budget = raw_policy_max();
    let start = tail_start(piece, budget);
    let mut current_start = current.len();
    if start == 0 {
        let units = utf16_units(piece);
        if units <= budget { current_start = tail_start(current, budget - units); }
    }
    let mut out = String::with_capacity(current.len() - current_start + piece.len() - start);
    out.push_str(&current[current_start..]);
    out.push_str(&piece[start..]);
    out
}

pub fn last_lines(text: &str, count: usize) -> String {
    if count == 0 { return String::new(); }
    let bytes = text.as_bytes();
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b'\n' && text.is_char_boundary(end - 1) { end -= 1; }
    let mut start = end;
    let mut left = count;
    while start > 0 {
        if bytes[start - 1] == b'\n' && text.is_char_boundary(start) {
            if left == 1 { return text[start..end].to_owned(); }
            left -= 1;
        }
        start -= 1;
    }
    text[..end].to_owned()
}

pub fn sanitize_display(data: &str) -> String {
    let fresh = AnsState { mode: Mode::Plain, skip_lf: false };
    let plain = term_plain(fresh, data);
    let bytes = plain.as_bytes();
    let mut out = String::with_capacity(plain.len());
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' && plain.is_char_boundary(i) && plain.is_char_boundary(i + 1) {
            out = push_stripped(out, &plain[start..i]);
            out.push_str("\n");
            start = i + 1;
        }
        i += 1;
    }
    out = push_stripped(out, &plain[start..]);
    let cut = tail_start(&out, display_utf16_max());
    if cut == 0 { return out; }
    out[cut..].to_owned()
}
