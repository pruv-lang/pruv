// Reachable keybind port at Lair 8bd72631.
const KEY_COUNT: i64 = 86;

const CT: i64 = 1;

const ALT: i64 = 2;

const SHIFT: i64 = 4;

const CMD: i64 = 8;

#[derive(Clone, Copy)]
struct Parsed {
    mods: i64,
    key: i64,
}

fn lower(byte: u8) -> u8 {
    if byte >= b'A' && byte <= b'Z' { return byte + 32; }
    return byte;
}

fn fold_eq(data: &[u8], start: usize, end: usize, name: &str) -> bool {
    let expected = name.as_bytes();
    if end - start != expected.len() { return false; }
    let mut pos = start;
    while pos < end {
        if lower(data[pos]) != expected[pos - start] { return false; }
        pos += 1;
    }
    return true;
}

fn ascii_blank(byte: u8) -> bool {
    return byte == 32 || (byte >= 9 && byte <= 13);
}

fn function_key(data: &[u8], start: usize, end: usize, prefix: u8) -> i64 {
    if end - start < 2 || end - start > 3 || data[start] != prefix { return -1; }
    let first = data[start + 1];
    if first < b'1' || first > b'9' { return -1; }
    if end - start == 2 { return 35 + i64::from(first - b'0'); }
    let second = data[start + 2];
    if second < b'0' || second > b'9' || first > b'2' || (first == b'2' && second > b'4') {
        return -1;
    }
    return 35 + 10 * i64::from(first - b'0') + i64::from(second - b'0');
}

fn key_name(data: &[u8], start: usize, end: usize) -> i64 {
    if end - start == 1 {
        let byte = lower(data[start]);
        if byte >= b'a' && byte <= b'z' { return i64::from(byte - b'a'); }
        if byte >= b'0' && byte <= b'9' { return 26 + i64::from(byte - b'0'); }
        if byte == b'-' { return 75; }
        if byte == b'=' { return 76; }
        if byte == b',' { return 77; }
        if byte == b'.' { return 78; }
        if byte == b'/' { return 79; }
        if byte == b';' { return 80; }
        if byte == b'\'' { return 81; }
        if byte == b'[' { return 82; }
        if byte == b']' { return 83; }
        if byte == b'\\' { return 84; }
        if byte == 96 { return 85; }
        return -1;
    }
    if end > start && lower(data[start]) == b'f' {
        return function_key(data, start, end, data[start]);
    }
    return named_key(data, start, end);
}

fn parse_key(text: &str) -> Parsed {
    let data = text.as_bytes();
    let mut mods = 0;
    let mut start = 0;
    let mut pos = 0;
    loop {
        if pos == data.len() || data[pos] == b'+' {
            let mut end = pos;
            while start < end && ascii_blank(data[start]) { start += 1; }
            while start < end && ascii_blank(data[end - 1]) { end -= 1; }
            if pos == data.len() {
                return Parsed { mods, key: key_name(data, start, end) };
            }
            let modifier = modifier_name(data, start, end);
            if modifier < 0 { return Parsed { mods: 0, key: -1 }; }
            mods |= modifier;
            start = pos + 1;
        }
        pos += 1;
    }
}

fn join_key(mods: i64, key: i64, concrete: bool) -> String {
    let mut out = String::with_capacity(32);
    if !concrete && mods & CMD != 0 { out.push_str("CmdOrCtrl+"); }
    if mods & CT != 0 { out.push_str("Ctrl+"); }
    if mods & ALT != 0 { out.push_str("Alt+"); }
    if mods & SHIFT != 0 { out.push_str("Shift+"); }
    if concrete && mods & CMD != 0 { out.push_str("Cmd+"); }
    return push_key_text(out, key);
}

pub fn normalize_key(text: &str) -> Option<String> {
    let parsed = parse_key(text);
    if parsed.key < 0 { return None; }
    return Some(join_key(parsed.mods, parsed.key, false));
}

fn concrete_mods(mods: i64, mac: bool) -> i64 {
    if !mac && mods & CMD != 0 { return (mods & 7) | CT; }
    return mods;
}

fn concrete_code(parsed: Parsed, mac: bool) -> i64 {
    if parsed.key < 0 { return -1; }
    return concrete_mods(parsed.mods, mac) * KEY_COUNT + parsed.key;
}

pub fn concrete_key(text: &str, mac: bool) -> String {
    let parsed = parse_key(text);
    if parsed.key < 0 { return text.to_owned(); }
    return join_key(concrete_mods(parsed.mods, mac), parsed.key, true);
}

pub fn menu_takes_key(text: &str) -> bool {
    let parsed = parse_key(text);
    return parsed.key >= 0 && parsed.mods & (CMD | CT) != 0;
}

pub fn web_key_class(key: &str, mac: bool) -> i64 {
    let code = concrete_code(parse_key(key), mac);
    if in_list(code, mac, 0) { return 1; }
    if in_list(code, mac, 1) { return 2; }
    return 0;
}

fn in_list(code: i64, mac: bool, list: i64) -> bool {
    if list == 0 { return web_uncatchable(code, mac) || (mac && web_uncatchable_mac(code)); }
    return web_browser_keys(code, mac);
}

fn named_key(data: &[u8], start: usize, end: usize) -> i64 {
    if fold_eq(data, start, end, "space") { return 60; }
    if fold_eq(data, start, end, "tab") { return 61; }
    if fold_eq(data, start, end, "enter") { return 62; }
    if fold_eq(data, start, end, "backspace") { return 63; }
    if fold_eq(data, start, end, "delete") { return 64; }
    if fold_eq(data, start, end, "insert") { return 65; }
    if fold_eq(data, start, end, "home") { return 66; }
    if fold_eq(data, start, end, "end") { return 67; }
    if fold_eq(data, start, end, "pageup") { return 68; }
    if fold_eq(data, start, end, "pagedown") { return 69; }
    if fold_eq(data, start, end, "up") { return 70; }
    if fold_eq(data, start, end, "down") { return 71; }
    if fold_eq(data, start, end, "left") { return 72; }
    if fold_eq(data, start, end, "right") { return 73; }
    if fold_eq(data, start, end, "escape") { return 74; }
    if fold_eq(data, start, end, "esc") { return 74; }
    if fold_eq(data, start, end, "return") { return 62; }
    if fold_eq(data, start, end, "del") { return 64; }
    if fold_eq(data, start, end, "ins") { return 65; }
    if fold_eq(data, start, end, "pgup") { return 68; }
    if fold_eq(data, start, end, "pgdn") { return 69; }
    if fold_eq(data, start, end, "arrowup") { return 70; }
    if fold_eq(data, start, end, "arrowdown") { return 71; }
    if fold_eq(data, start, end, "arrowleft") { return 72; }
    if fold_eq(data, start, end, "arrowright") { return 73; }
    return -1;
}

fn modifier_name(data: &[u8], start: usize, end: usize) -> i64 {
    if fold_eq(data, start, end, "cmdorctrl") { return 8; }
    if fold_eq(data, start, end, "ctrl") { return 1; }
    if fold_eq(data, start, end, "alt") { return 2; }
    if fold_eq(data, start, end, "shift") { return 4; }
    if fold_eq(data, start, end, "commandorcontrol") { return 8; }
    if fold_eq(data, start, end, "commandorctrl") { return 8; }
    if fold_eq(data, start, end, "cmdorcontrol") { return 8; }
    if fold_eq(data, start, end, "control") { return 1; }
    if fold_eq(data, start, end, "option") { return 2; }
    return -1;
}

fn push_key_text(mut out: String, key: i64) -> String {
    match key {
        0 => out.push_str("A"),
        1 => out.push_str("B"),
        2 => out.push_str("C"),
        3 => out.push_str("D"),
        4 => out.push_str("E"),
        5 => out.push_str("F"),
        6 => out.push_str("G"),
        7 => out.push_str("H"),
        8 => out.push_str("I"),
        9 => out.push_str("J"),
        10 => out.push_str("K"),
        11 => out.push_str("L"),
        12 => out.push_str("M"),
        13 => out.push_str("N"),
        14 => out.push_str("O"),
        15 => out.push_str("P"),
        16 => out.push_str("Q"),
        17 => out.push_str("R"),
        18 => out.push_str("S"),
        19 => out.push_str("T"),
        20 => out.push_str("U"),
        21 => out.push_str("V"),
        22 => out.push_str("W"),
        23 => out.push_str("X"),
        24 => out.push_str("Y"),
        25 => out.push_str("Z"),
        26 => out.push_str("0"),
        27 => out.push_str("1"),
        28 => out.push_str("2"),
        29 => out.push_str("3"),
        30 => out.push_str("4"),
        31 => out.push_str("5"),
        32 => out.push_str("6"),
        33 => out.push_str("7"),
        34 => out.push_str("8"),
        35 => out.push_str("9"),
        36 => out.push_str("F1"),
        37 => out.push_str("F2"),
        38 => out.push_str("F3"),
        39 => out.push_str("F4"),
        40 => out.push_str("F5"),
        41 => out.push_str("F6"),
        42 => out.push_str("F7"),
        43 => out.push_str("F8"),
        44 => out.push_str("F9"),
        45 => out.push_str("F10"),
        46 => out.push_str("F11"),
        47 => out.push_str("F12"),
        48 => out.push_str("F13"),
        49 => out.push_str("F14"),
        50 => out.push_str("F15"),
        51 => out.push_str("F16"),
        52 => out.push_str("F17"),
        53 => out.push_str("F18"),
        54 => out.push_str("F19"),
        55 => out.push_str("F20"),
        56 => out.push_str("F21"),
        57 => out.push_str("F22"),
        58 => out.push_str("F23"),
        59 => out.push_str("F24"),
        60 => out.push_str("Space"),
        61 => out.push_str("Tab"),
        62 => out.push_str("Enter"),
        63 => out.push_str("Backspace"),
        64 => out.push_str("Delete"),
        65 => out.push_str("Insert"),
        66 => out.push_str("Home"),
        67 => out.push_str("End"),
        68 => out.push_str("PageUp"),
        69 => out.push_str("PageDown"),
        70 => out.push_str("Up"),
        71 => out.push_str("Down"),
        72 => out.push_str("Left"),
        73 => out.push_str("Right"),
        74 => out.push_str("Escape"),
        75 => out.push_str("-"),
        76 => out.push_str("="),
        77 => out.push_str(","),
        78 => out.push_str("."),
        79 => out.push_str("/"),
        80 => out.push_str(";"),
        81 => out.push_str("'"),
        82 => out.push_str("["),
        83 => out.push_str("]"),
        84 => out.push_str("\\"),
        85 => out.push_str("`"),
        _ => {}
    }
    return out;
}

fn web_uncatchable(code: i64, mac: bool) -> bool {
    if mac { return code == 701 || code == 707 || code == 710 || code == 1045 || code == 1051 || code == 1054 || code == 147 || code == 491 || code == 715 || code == 716 || code == 717 || code == 718 || code == 719 || code == 720 || code == 721 || code == 722 || code == 723; }
    return code == 99 || code == 105 || code == 108 || code == 443 || code == 449 || code == 452 || code == 147 || code == 491 || code == 113 || code == 114 || code == 115 || code == 116 || code == 117 || code == 118 || code == 119 || code == 120 || code == 121;
}

fn web_uncatchable_mac(code: i64) -> bool {
    return code == 704;
}

fn web_browser_keys(code: i64, mac: bool) -> bool {
    if mac { return code == 1033 || code == 1044 || code == 1041 || code == 1040 || code == 1034 || code == 1032 || code == 765 || code == 691 || code == 689 || code == 699 || code == 705 || code == 1049 || code == 695 || code == 697 || code == 706 || code == 702 || code == 708 || code == 692 || code == 764 || code == 763 || code == 714 || code == 40 || code == 46 || code == 47 || code == 932 || code == 933; }
    return code == 431 || code == 442 || code == 439 || code == 438 || code == 432 || code == 430 || code == 163 || code == 89 || code == 87 || code == 97 || code == 103 || code == 447 || code == 93 || code == 95 || code == 104 || code == 100 || code == 106 || code == 90 || code == 162 || code == 161 || code == 112 || code == 40 || code == 46 || code == 47 || code == 330 || code == 331;
}

use std::collections::HashSet;

pub struct Tables {
    pub found: Vec<i64>,
    pub menu: Vec<i64>,
}

fn valid_offsets(offs: &[i64], size: i64) -> bool {
    let mut previous = 0;
    let mut offset = 0;
    while offset < offs.len() {
        let current = offs[offset];
        if current < previous || current > size { return false; }
        previous = current;
        offset += 1;
    }
    true
}

pub fn build_table(flags: &[i64], offs: &[i64], keys: &[String], web: bool, mac: bool) -> Tables {
    let mut found = Vec::new();
    let mut menu = Vec::new();
    if offs.len() != flags.len() + 1 || !valid_offsets(offs, keys.len() as i64) {
        return Tables { found, menu };
    }
    let mut seen_found = HashSet::new();
    let mut seen_menu = HashSet::new();
    let mut c = 0;
    while c < flags.len() {
        let flag = flags[c];
        if flag & 1 == 0 && (!web || flag & 2 != 0) && flag & 4 != 0 {
            let start = offs[c] as usize;
            let end = offs[c + 1] as usize;
            let mut i = start;
            while i < end {
                let key_index = i;
                let key: &str = &keys[key_index];
                if key_index == start && !web && flag & 8 != 0 && menu_takes_key(key) && flag & 16 == 0 {
                    let value = concrete_key(key, mac);
                    if seen_menu.insert(value) { menu.push(key_index as i64); }
                } else if !web || web_key_class(key, mac) != 1 {
                    let value = concrete_key(key, mac);
                    if seen_found.insert(value) { found.push(key_index as i64); }
                }
                i += 1;
            }
        }
        c += 1;
    }
    Tables { found, menu }
}

struct Span { start: usize, end: usize }

fn space_width(text: &str, i: usize) -> usize {
    let b = text.as_bytes();
    let a = b[i];
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle = b[i + 1];
        let c = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    0
}

fn space_before(text: &str, lo: usize, hi: usize) -> usize {
    if space_width(text, hi - 1) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3) == 3 { return 3; }
    0
}

fn trim_start(text: &str, lo: usize, hi: usize) -> usize {
    let mut start = lo;
    while start < hi {
        let width = space_width(text, start);
        if width == 0 || width > hi - start { break; }
        start += width;
    }
    start
}

fn trim_end(text: &str, lo: usize, hi: usize) -> usize {
    let mut end = hi;
    while end > lo {
        let width = space_before(text, lo, end);
        if width == 0 { break; }
        end -= width;
    }
    end
}

fn trim_span(text: &str, lo: usize, hi: usize) -> Span {
    let start = trim_start(text, lo, hi);
    let end = trim_end(text, start, hi);
    Span { start, end }
}

pub fn accel_concrete(accel: &str, mac: bool) -> Option<String> {
    let b = accel.as_bytes();
    let mut mapped = String::with_capacity(b.len());
    let mut start = 0;
    let mut end = 0;
    let mut done = 0;
    while done == 0 {
        if end == b.len() || b[end] == b'+' {
            let span = trim_span(accel, start, end);
            if fold_eq(b, span.start, span.end, "super") || fold_eq(b, span.start, span.end, "meta") {
                return None;
            }
            if mac && (fold_eq(b, span.start, span.end, "command") || fold_eq(b, span.start, span.end, "cmd")) {
                mapped.push_str("CmdOrCtrl");
            } else {
                mapped.push_str(&accel[start..end]);
            }
            if end == b.len() {
                done = 1;
            } else {
                mapped.push_str("+");
                start = end + 1;
            }
        }
        if done == 0 { end += 1; }
    }
    let normal = normalize_key(&mapped)?;
    Some(concrete_key(&normal, mac))
}

pub fn commands_on(concrete: &str, table_keys: &[String], table_cmds: &[i64],
                   menu_keys: &[String], menu_cmds: &[i64], same: i64) -> Vec<i64> {
    let mut out = Vec::new();
    if table_keys.len() != table_cmds.len() || menu_keys.len() != menu_cmds.len() {
        return out;
    }
    let mut direct = -1;
    let mut i = 0;
    while i < table_keys.len() {
        let key: &str = &table_keys[i];
        if key == concrete {
            direct = table_cmds[i];
            if same == -1 || direct != same { out.push(direct); }
            break;
        }
        i += 1;
    }
    let mut j = 0;
    while j < menu_keys.len() {
        let key: &str = &menu_keys[j];
        if key == concrete {
            let command = menu_cmds[j];
            if (same == -1 || command != same) && (out.is_empty() || command != direct) { out.push(command); }
            break;
        }
        j += 1;
    }
    out
}
