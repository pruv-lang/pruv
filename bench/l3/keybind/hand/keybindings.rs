//! Hand port of the pure keybinding logic at Lair 8bd72631.
include!("tables.rs");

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

pub fn session_nav_typing_key(id: i64, back: i64, forward: i64, pressed: &str, mac: bool) -> bool {
    if mac { return false; }
    return (id == back && pressed == "Alt+Left") || (id == forward && pressed == "Alt+Right");
}

pub fn is_modifier_only_key(key: &str) -> bool {
    return modifier_only(key) == 1;
}

fn physical_letter(code: &str) -> i64 {
    let data = code.as_bytes();
    if data.len() == 4 && data[0] == b'K' && data[1] == b'e' && data[2] == b'y'
        && data[3] >= b'A' && data[3] <= b'Z'
    {
        return i64::from(data[3] - b'A');
    }
    return -1;
}

fn physical_digit(code: &str) -> i64 {
    let data = code.as_bytes();
    if data.len() == 6 && data[0] == b'D' && data[1] == b'i' && data[2] == b'g'
        && data[3] == b'i' && data[4] == b't' && data[5] >= b'0' && data[5] <= b'9'
    {
        return 26 + i64::from(data[5] - b'0');
    }
    return -1;
}

pub fn event_key_name(key: &str, code: &str) -> i64 {
    if is_modifier_only_key(key) { return -1; }
    let data = key.as_bytes();
    if data.len() == 1 && lower(data[0]) >= b'a' && lower(data[0]) <= b'z' {
        return i64::from(lower(data[0]) - b'a');
    }
    let letter = physical_letter(code);
    if letter >= 0 { return letter; }
    let digit = physical_digit(code);
    if digit >= 0 { return digit; }
    let symbol = event_symbol(code);
    if symbol >= 0 { return symbol; }
    let function = function_key(code.as_bytes(), 0, code.len(), b'F');
    if function >= 0 { return function; }
    let named_code = event_named(code);
    if named_code >= 0 { return named_code; }
    let named_key = event_named(key);
    if named_key >= 0 { return named_key; }
    let function = function_key(data, 0, data.len(), b'F');
    if function >= 0 { return function; }
    if code.is_empty() && data.len() == 1 && data[0] >= b'0' && data[0] <= b'9' {
        return 26 + i64::from(data[0] - b'0');
    }
    return -1;
}

fn event_parts(key: &str, code: &str, flags: i64, mac: bool) -> Parsed {
    if flags & 16 != 0 || (!mac && flags & 2 != 0) { return Parsed { mods: 0, key: -1 }; }
    let index = event_key_name(key, code);
    let mut mods = 0;
    if (mac && flags & 2 != 0) || (!mac && flags & 1 != 0) { mods |= CMD; }
    if mac && flags & 1 != 0 { mods |= CT; }
    if flags & 4 != 0 { mods |= ALT; }
    if flags & 8 != 0 { mods |= SHIFT; }
    return Parsed { mods, key: index };
}

fn event_result(parts: Parsed, mac: bool, concrete: bool) -> Option<String> {
    if parts.key < 0 { return None; }
    if concrete { return Some(join_key(concrete_mods(parts.mods, mac), parts.key, true)); }
    return Some(join_key(parts.mods, parts.key, false));
}

pub fn key_from_event(key: &str, code: &str, flags: i64, mac: bool, concrete: bool) -> Option<String> {
    return event_result(event_parts(key, code, flags, mac), mac, concrete);
}

pub fn numpad_alias_key(key: &str, code: &str, flags: i64, mac: bool, concrete: bool) -> Option<String> {
    let alias = numpad_alias(code);
    if alias == 76 { return key_from_event(key, "Equal", flags, mac, concrete); }
    if alias == 75 { return key_from_event(key, "Minus", flags, mac, concrete); }
    return None;
}

// Reject codes shared by the aggregate and scalar entries.
fn binding_issue_for(parsed: Parsed, mac: bool, command: i64, quit: i64) -> i64 {
    if parsed.key < 0 || (parsed.mods & 11 == 0 && (parsed.key < 36 || parsed.key >= 60)) { return 3; }
    let code = concrete_code(parsed, mac);
    if key_protected(code, mac) { return 4; }
    if mac && key_protected_mac(code) && !(command == quit && code == 704) { return 4; }
    if !mac && key_protected_other(code) { return 4; }
    return 0;
}

pub fn binding_issue(key: &str, mac: bool, command: i64, quit: i64) -> i64 {
    return binding_issue_for(parse_key(key), mac, command, quit);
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

fn leader_allowed(code: &str) -> i64 {
    let letter = physical_letter(code);
    if letter >= 0 { return letter; }
    let digit = physical_digit(code);
    if digit >= 0 { return digit; }
    if code == "Tab" { return 61; }
    return event_symbol(code);
}

pub fn parse_leader_token(token: &str) -> i64 {
    if let Some(code) = token.strip_prefix("Shift+") {
        let shifted = leader_allowed(code);
        if shifted < 0 { return -1; }
        return KEY_COUNT + shifted;
    }
    let key = leader_allowed(token);
    if key < 0 { return -1; }
    return key;
}

fn leader_text(token: i64, label: bool) -> String {
    let key = token % 86;
    let mut out = String::with_capacity(18);
    if token >= 86 { out.push_str("Shift+"); }
    if label { out = push_key_text(out, key); }
    else { out = push_event_code(out, key); }
    return out;
}

pub fn leader_token_from_event(code: &str, flags: i64) -> Option<String> {
    if flags & 7 != 0 { return None; }
    let key = leader_allowed(code);
    if key < 0 { return None; }
    if flags & 8 != 0 { return Some(leader_text(86 + key, false)); }
    return Some(leader_text(key, false));
}

pub fn leader_token_label(token: &str) -> String {
    let parsed = parse_leader_token(token);
    if parsed < 0 { return token.to_owned(); }
    return leader_text(parsed, true);
}

pub fn is_leader_command(id: i64) -> bool {
    return id >= 0 && id < 7;
}

pub fn leader_token_issue(token: &str, is_string: bool) -> i64 {
    if !is_string { return 8; }
    let parsed = parse_leader_token(token);
    if parsed < 0 { return 8; }
    if leader_fixed(parsed % 86) { return 9; }
    return 0;
}

fn shifted_eq(token: &str, code: &str) -> bool {
    let token = token.as_bytes();
    return token.len() >= 6 && token.len() - 6 == code.len()
        && token.starts_with(b"Shift+") && &token[6..] == code.as_bytes();
}

pub fn leader_command_for(keys: &[String], code: &str, shift: bool) -> i64 {
    if shift {
        let mut id = 0;
        while id < 7 {
            if shifted_eq(&keys[id], code) { return id as i64; }
            id += 1;
        }
    }
    let mut id = 0;
    while id < 7 {
        if keys[id] == code { return id as i64; }
        id += 1;
    }
    return -1;
}

pub fn leader_key(command: i64, token: &str) -> String {
    let parsed = parse_leader_token(token);
    if parsed >= 0 { return token.to_owned(); }
    return leader_text(leader_default(command), false);
}

fn leader_changes(status: i64, commands: &[i64], strings: &[bool], tokens: &[String], sanitize: bool) -> [i64; 7] {
    let mut changed = [-1; 7];
    if status != 2 { return changed; }
    for entry in 0..commands.len() {
        let command = commands[entry];
        if command >= 0 && command < 7 && leader_token_issue(&tokens[entry], strings[entry]) == 0 {
            let parsed = parse_leader_token(&tokens[entry]);
            if parsed != leader_default(command) { changed[command as usize] = parsed; }
        }
    }
    if sanitize {
        // Each restart removes one changed slot.
        let mut remaining = 7;
        while remaining > 0 {
            let mut id = 6;
            while id >= 0 {
                let slot = id as usize;
                if changed[slot] >= 0 && leader_duplicate(&changed, slot) >= 0 {
                    changed[slot] = -1;
                    break;
                }
                id -= 1;
            }
            if id < 0 { break; }
            remaining -= 1;
        }
    }
    return changed;
}

fn effective_leader(changed: &[i64; 7], id: usize) -> i64 {
    if changed[id] >= 0 { return changed[id]; }
    return leader_default(id as i64);
}

fn leader_duplicate(changed: &[i64; 7], id: usize) -> i64 {
    let token = effective_leader(changed, id);
    for other in 0..7 {
        if other != id && effective_leader(changed, other) == token { return other as i64; }
    }
    return -1;
}

// Aggregate result header: reject code, command, raw input index or leader
// token, conflict owner. The fifth word distinguishes leader rejections.
fn reject(code: i64, command: i64, key: i64, owner: i64, leader: bool) -> Vec<i64> {
    return vec![code, command, key, owner, i64::from(leader)];
}

fn append_leader(mut out: Vec<i64>, changed: [i64; 7]) -> Vec<i64> {
    for value in changed {
        out.push(value);
    }
    return out;
}

pub fn validate_leader(status: i64, commands: &[i64], strings: &[bool], tokens: &[String]) -> Vec<i64> {
    if status == 1 { return reject(8, -1, -1, -1, true); }
    if status != 2 { return append_leader(Vec::new(), [-1; 7]); }
    for entry in 0..commands.len() {
        let command = commands[entry];
        if command < 0 || command >= 7 { return reject(1, -1, -1, -1, true); }
        let issue = leader_token_issue(&tokens[entry], strings[entry]);
        if issue != 0 {
            let key = if strings[entry] { entry as i64 } else { -1 };
            return reject(issue, command, key, -1, true);
        }
    }
    let changed = leader_changes(status, commands, strings, tokens, false);
    for id in 0..7 {
        let other = leader_duplicate(&changed, id);
        if other >= 0 && (changed[id] >= 0 || changed[other as usize] >= 0) {
            return reject(10, id as i64, effective_leader(&changed, id), other, true);
        }
    }
    return append_leader(Vec::new(), changed);
}

pub fn sanitize_leader(status: i64, commands: &[i64], strings: &[bool], tokens: &[String]) -> Vec<i64> {
    return append_leader(Vec::new(), leader_changes(status, commands, strings, tokens, true));
}

pub fn leader_token_text(token: i64) -> String {
    return leader_text(token, false);
}

pub fn normalized_code_text(code: i64) -> String {
    return join_key(code / KEY_COUNT, code % KEY_COUNT, false);
}

include!("overrides.rs");
