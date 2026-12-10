//! Hand port of the pure keybinding logic at Lair dc75b4738.
include!("tables.rs");

const KEY_COUNT: usize = 86;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Mods {
    pub cmd_or_ctrl: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

#[derive(Clone, Copy)]
pub struct Key {
    pub mods: Mods,
    pub code: usize,
}

#[derive(Clone, Copy)]
pub enum Modifier { CmdOrCtrl, Ctrl, Alt, Shift }

// the modifier fields of a keyboard event
#[derive(Clone, Copy)]
pub struct EventMods {
    pub ctrl: bool,
    pub meta: bool,
    pub alt: bool,
    pub shift: bool,
    pub alt_graph: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Issue { InvalidKey, Protected }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WebClass { Uncatchable, Browser }

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LeaderToken {
    pub shift: bool,
    pub code: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LeaderIssue { Invalid, Reserved }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LeaderStatus { Absent, NotARecord, Record }

pub struct LeaderEntry {
    pub command: Option<usize>,
    pub is_string: bool,
    pub token: String,
}

// one leader slot that differs from its default
#[derive(Clone, Copy)]
pub struct LeaderChange {
    pub slot: usize,
    pub token: LeaderToken,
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

fn function_key(data: &[u8], start: usize, end: usize, prefix: u8) -> Option<usize> {
    if end - start < 2 || end - start > 3 || data[start] != prefix { return None; }
    let first = data[start + 1];
    if first < b'1' || first > b'9' { return None; }
    if end - start == 2 { return Some(35 + usize::from(first - b'0')); }
    let second = data[start + 2];
    if second < b'0' || second > b'9' || first > b'2' || (first == b'2' && second > b'4') {
        return None;
    }
    return Some(35 + 10 * usize::from(first - b'0') + usize::from(second - b'0'));
}

fn key_name(data: &[u8], start: usize, end: usize) -> Option<usize> {
    if end - start == 1 {
        let byte = lower(data[start]);
        if byte >= b'a' && byte <= b'z' { return Some(usize::from(byte - b'a')); }
        if byte >= b'0' && byte <= b'9' { return Some(26 + usize::from(byte - b'0')); }
        if byte == b'-' { return Some(75); }
        if byte == b'=' { return Some(76); }
        if byte == b',' { return Some(77); }
        if byte == b'.' { return Some(78); }
        if byte == b'/' { return Some(79); }
        if byte == b';' { return Some(80); }
        if byte == b'\'' { return Some(81); }
        if byte == b'[' { return Some(82); }
        if byte == b']' { return Some(83); }
        if byte == b'\\' { return Some(84); }
        if byte == 96 { return Some(85); }
        return None;
    }
    if end > start && lower(data[start]) == b'f' {
        return function_key(data, start, end, data[start]);
    }
    return named_key(data, start, end);
}

fn no_mods() -> Mods {
    return Mods { cmd_or_ctrl: false, ctrl: false, alt: false, shift: false };
}

fn with_modifier(mods: Mods, modifier: Modifier) -> Mods {
    match modifier {
        Modifier::CmdOrCtrl => Mods { cmd_or_ctrl: true, ..mods },
        Modifier::Ctrl => Mods { ctrl: true, ..mods },
        Modifier::Alt => Mods { alt: true, ..mods },
        Modifier::Shift => Mods { shift: true, ..mods },
    }
}

fn parse_key(text: &str) -> Option<Key> {
    let data = text.as_bytes();
    let mut mods = no_mods();
    let mut start = 0;
    let mut pos = 0;
    loop {
        if pos == data.len() || data[pos] == b'+' {
            let mut end = pos;
            while start < end && ascii_blank(data[start]) { start += 1; }
            while start < end && ascii_blank(data[end - 1]) { end -= 1; }
            if pos == data.len() {
                match key_name(data, start, end) {
                    Some(code) => return Some(Key { mods, code }),
                    None => return None,
                }
            }
            match modifier_name(data, start, end) {
                Some(modifier) => mods = with_modifier(mods, modifier),
                None => return None,
            }
            start = pos + 1;
        }
        pos += 1;
    }
}

fn join_key(key: Key, concrete: bool) -> String {
    let mut out = String::with_capacity(32);
    if !concrete && key.mods.cmd_or_ctrl { out.push_str("CmdOrCtrl+"); }
    if key.mods.ctrl { out.push_str("Ctrl+"); }
    if key.mods.alt { out.push_str("Alt+"); }
    if key.mods.shift { out.push_str("Shift+"); }
    if concrete && key.mods.cmd_or_ctrl { out.push_str("Cmd+"); }
    return push_key_text(out, key.code);
}

pub fn normalize_key(text: &str) -> Option<String> {
    match parse_key(text) {
        Some(key) => return Some(join_key(key, false)),
        None => return None,
    }
}

fn concrete_mods(mods: Mods, mac: bool) -> Mods {
    if !mac && mods.cmd_or_ctrl { return Mods { cmd_or_ctrl: false, ctrl: true, ..mods }; }
    return mods;
}

fn concrete(key: Key, mac: bool) -> Key {
    return Key { mods: concrete_mods(key.mods, mac), code: key.code };
}

// the position of a key with its modifiers in the 16 * 86 key space the protected tables use
fn key_slot(key: Key) -> usize {
    let mut slot = key.code;
    if key.mods.ctrl { slot += KEY_COUNT; }
    if key.mods.alt { slot += 2 * KEY_COUNT; }
    if key.mods.shift { slot += 4 * KEY_COUNT; }
    if key.mods.cmd_or_ctrl { slot += 8 * KEY_COUNT; }
    return slot;
}

fn concrete_slot(key: Key, mac: bool) -> usize {
    return key_slot(concrete(key, mac));
}

pub fn concrete_key(text: &str, mac: bool) -> String {
    match parse_key(text) {
        Some(key) => return join_key(concrete(key, mac), true),
        None => return text.to_owned(),
    }
}

pub fn menu_takes_key(text: &str) -> bool {
    match parse_key(text) {
        Some(key) => return key.mods.cmd_or_ctrl || key.mods.ctrl,
        None => return false,
    }
}

pub fn session_nav_typing_key(id: usize, back: usize, forward: usize, pressed: &str, mac: bool) -> bool {
    if mac { return false; }
    return (id == back && pressed == "Alt+Left") || (id == forward && pressed == "Alt+Right");
}

pub fn is_modifier_only_key(key: &str) -> bool {
    return modifier_only(key);
}

fn physical_letter(code: &str) -> Option<usize> {
    let data = code.as_bytes();
    if data.len() == 4 && data[0] == b'K' && data[1] == b'e' && data[2] == b'y'
        && data[3] >= b'A' && data[3] <= b'Z'
    {
        return Some(usize::from(data[3] - b'A'));
    }
    return None;
}

fn physical_digit(code: &str) -> Option<usize> {
    let data = code.as_bytes();
    if data.len() == 6 && data[0] == b'D' && data[1] == b'i' && data[2] == b'g'
        && data[3] == b'i' && data[4] == b't' && data[5] >= b'0' && data[5] <= b'9'
    {
        return Some(26 + usize::from(data[5] - b'0'));
    }
    return None;
}

pub fn event_key_name(key: &str, code: &str) -> Option<usize> {
    if is_modifier_only_key(key) { return None; }
    let data = key.as_bytes();
    if data.len() == 1 && lower(data[0]) >= b'a' && lower(data[0]) <= b'z' {
        return Some(usize::from(lower(data[0]) - b'a'));
    }
    if let Some(letter) = physical_letter(code) { return Some(letter); }
    if let Some(digit) = physical_digit(code) { return Some(digit); }
    if let Some(symbol) = event_symbol(code) { return Some(symbol); }
    if let Some(function) = function_key(code.as_bytes(), 0, code.len(), b'F') { return Some(function); }
    if let Some(named_code) = event_named(code) { return Some(named_code); }
    if let Some(named) = event_named(key) { return Some(named); }
    if let Some(function) = function_key(data, 0, data.len(), b'F') { return Some(function); }
    if code.is_empty() && data.len() == 1 && data[0] >= b'0' && data[0] <= b'9' {
        return Some(26 + usize::from(data[0] - b'0'));
    }
    return None;
}

fn event_parts(key: &str, code: &str, flags: EventMods, mac: bool) -> Option<Key> {
    if flags.alt_graph || (!mac && flags.meta) { return None; }
    match event_key_name(key, code) {
        Some(index) => {
            let mods = Mods {
                cmd_or_ctrl: (mac && flags.meta) || (!mac && flags.ctrl),
                ctrl: mac && flags.ctrl,
                alt: flags.alt,
                shift: flags.shift,
            };
            return Some(Key { mods, code: index });
        }
        None => return None,
    }
}

fn event_result(parts: Key, mac: bool, as_concrete: bool) -> String {
    if as_concrete { return join_key(concrete(parts, mac), true); }
    return join_key(parts, false);
}

pub fn key_from_event(key: &str, code: &str, flags: EventMods, mac: bool, as_concrete: bool) -> Option<String> {
    match event_parts(key, code, flags, mac) {
        Some(parts) => return Some(event_result(parts, mac, as_concrete)),
        None => return None,
    }
}

pub fn numpad_alias_key(key: &str, code: &str, flags: EventMods, mac: bool, as_concrete: bool) -> Option<String> {
    match numpad_alias(code) {
        Some(alias) => {
            if alias == 76 { return key_from_event(key, "Equal", flags, mac, as_concrete); }
            return key_from_event(key, "Minus", flags, mac, as_concrete);
        }
        None => return None,
    }
}

fn binding_issue_for(key: Key, mac: bool, command: usize, quit: usize) -> Option<Issue> {
    if !key.mods.cmd_or_ctrl && !key.mods.ctrl && !key.mods.alt && (key.code < 36 || key.code >= 60) {
        return Some(Issue::InvalidKey);
    }
    let slot = concrete_slot(key, mac);
    if key_protected(slot, mac) { return Some(Issue::Protected); }
    if mac && key_protected_mac(slot) && !(command == quit && slot == 704) { return Some(Issue::Protected); }
    if !mac && key_protected_other(slot) { return Some(Issue::Protected); }
    return None;
}

pub fn binding_issue(key: &str, mac: bool, command: usize, quit: usize) -> Option<Issue> {
    match parse_key(key) {
        Some(parsed) => return binding_issue_for(parsed, mac, command, quit),
        None => return Some(Issue::InvalidKey),
    }
}

pub fn web_key_class(key: &str, mac: bool) -> Option<WebClass> {
    match parse_key(key) {
        Some(parsed) => {
            let slot = concrete_slot(parsed, mac);
            if in_list(slot, mac, WebClass::Uncatchable) { return Some(WebClass::Uncatchable); }
            if in_list(slot, mac, WebClass::Browser) { return Some(WebClass::Browser); }
            return None;
        }
        None => return None,
    }
}

fn in_list(slot: usize, mac: bool, list: WebClass) -> bool {
    match list {
        WebClass::Uncatchable => web_uncatchable(slot, mac) || (mac && web_uncatchable_mac(slot)),
        WebClass::Browser => web_browser_keys(slot, mac),
    }
}

fn leader_allowed(code: &str) -> Option<usize> {
    if let Some(letter) = physical_letter(code) { return Some(letter); }
    if let Some(digit) = physical_digit(code) { return Some(digit); }
    if code == "Tab" { return Some(61); }
    return event_symbol(code);
}

pub fn parse_leader_token(token: &str) -> Option<LeaderToken> {
    if let Some(code) = token.strip_prefix("Shift+") {
        match leader_allowed(code) {
            Some(shifted) => return Some(LeaderToken { shift: true, code: shifted }),
            None => return None,
        }
    }
    match leader_allowed(token) {
        Some(key) => return Some(LeaderToken { shift: false, code: key }),
        None => return None,
    }
}

fn leader_text(token: LeaderToken, label: bool) -> String {
    let mut out = String::with_capacity(18);
    if token.shift { out.push_str("Shift+"); }
    if label { out = push_key_text(out, token.code); }
    else { out = push_event_code(out, token.code); }
    return out;
}

pub fn leader_token_from_event(code: &str, flags: EventMods) -> Option<String> {
    if flags.ctrl || flags.meta || flags.alt { return None; }
    match leader_allowed(code) {
        Some(key) => return Some(leader_text(LeaderToken { shift: flags.shift, code: key }, false)),
        None => return None,
    }
}

pub fn leader_token_label(token: &str) -> String {
    match parse_leader_token(token) {
        Some(parsed) => return leader_text(parsed, true),
        None => return token.to_owned(),
    }
}

pub fn is_leader_command(id: usize) -> bool {
    return id < 7;
}

pub fn leader_token_issue(token: &str, is_string: bool) -> Option<LeaderIssue> {
    if !is_string { return Some(LeaderIssue::Invalid); }
    match parse_leader_token(token) {
        Some(parsed) => {
            if leader_fixed(parsed.code) { return Some(LeaderIssue::Reserved); }
            return None;
        }
        None => return Some(LeaderIssue::Invalid),
    }
}

fn shifted_eq(token: &str, code: &str) -> bool {
    let token = token.as_bytes();
    return token.len() >= 6 && token.len() - 6 == code.len()
        && token.starts_with(b"Shift+") && &token[6..] == code.as_bytes();
}

pub fn leader_command_for(keys: &[String], code: &str, shift: bool) -> Option<usize> {
    if shift {
        let mut id = 0;
        while id < 7 {
            if shifted_eq(&keys[id], code) { return Some(id); }
            id += 1;
        }
    }
    let mut id = 0;
    while id < 7 {
        if keys[id] == code { return Some(id); }
        id += 1;
    }
    return None;
}

pub fn leader_key(command: usize, token: &str) -> String {
    if parse_leader_token(token).is_some() { return token.to_owned(); }
    return leader_text(leader_default(command), false);
}

fn change_position(changes: &[LeaderChange], slot: usize) -> Option<usize> {
    for pos in 0..changes.len() {
        if changes[pos].slot == slot { return Some(pos); }
    }
    return None;
}

fn change_set(changes: &mut Vec<LeaderChange>, slot: usize, token: LeaderToken) {
    match change_position(changes, slot) {
        Some(pos) => {
            changes.remove(pos);
            changes.insert(pos, LeaderChange { slot, token });
        }
        None => changes.push(LeaderChange { slot, token }),
    }
}

fn effective_leader(changes: &[LeaderChange], id: usize) -> LeaderToken {
    match change_position(changes, id) {
        Some(pos) => return changes[pos].token,
        None => return leader_default(id),
    }
}

fn same_token(a: LeaderToken, b: LeaderToken) -> bool {
    return a.shift == b.shift && a.code == b.code;
}

fn leader_duplicate(changes: &[LeaderChange], id: usize) -> Option<usize> {
    let token = effective_leader(changes, id);
    for other in 0..7 {
        if other != id && same_token(effective_leader(changes, other), token) { return Some(other); }
    }
    return None;
}

// removes the last changed slot that repeats another slot's token
fn drop_duplicate(changes: &mut Vec<LeaderChange>) -> bool {
    let mut id = 7;
    while id > 0 {
        id -= 1;
        if let Some(pos) = change_position(changes, id) {
            if leader_duplicate(changes, id).is_some() {
                changes.remove(pos);
                return true;
            }
        }
    }
    return false;
}

fn leader_changes(status: LeaderStatus, entries: &[LeaderEntry], sanitize: bool) -> Vec<LeaderChange> {
    let mut changes = Vec::new();
    if status != LeaderStatus::Record { return changes; }
    for pos in 0..entries.len() {
        let entry = &entries[pos];
        if let Some(command) = entry.command {
            if command < 7 && leader_token_issue(&entry.token, entry.is_string).is_none() {
                if let Some(parsed) = parse_leader_token(&entry.token) {
                    if !same_token(parsed, leader_default(command)) { change_set(&mut changes, command, parsed); }
                }
            }
        }
    }
    if sanitize {
        // Each restart removes one changed slot.
        let mut remaining = 7;
        while remaining > 0 {
            if !drop_duplicate(&mut changes) { break; }
            remaining -= 1;
        }
    }
    return changes;
}

// a key an override entry holds: a parsed key, or the default at `code` in the command's list for this platform
#[derive(Clone, Copy)]
pub struct StoredKey {
    pub source: KeySource,
    pub mods: Mods,
    pub code: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeySource { Parsed, Default }

pub struct Entry {
    pub command: usize,
    pub keys: Vec<StoredKey>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RejectKind {
    NotARecord, UnknownCommand, Fixed, InvalidEntry, InvalidKey, Protected, TooMany, Conflict,
    LeaderNotARecord, LeaderUnknownCommand, LeaderNotText, LeaderInvalidKey, LeaderReserved, LeaderDuplicate,
}

// the fields a kind does not use are zero: `raw` is a key's position in its input entry (a leader entry's position
// for leader kinds), `source` / `mods` / `code` the key of a conflict or a duplicate leader token
#[derive(Clone, Copy)]
pub struct Reject {
    pub kind: RejectKind,
    pub command: usize,
    pub owner: usize,
    pub raw: usize,
    pub source: KeySource,
    pub mods: Mods,
    pub code: usize,
}

// accepted overrides and leader changes, or the reason there are none
pub struct Checked {
    pub rejected: Option<Reject>,
    pub entries: Vec<Entry>,
    pub leader: Vec<LeaderChange>,
}

fn reject(kind: RejectKind, command: usize, owner: usize, raw: usize) -> Reject {
    return Reject { kind, command, owner, raw, source: KeySource::Parsed, mods: no_mods(), code: 0 };
}

fn reject_key(kind: RejectKind, command: usize, owner: usize, key: StoredKey) -> Reject {
    return Reject { kind, command, owner, raw: 0, source: key.source, mods: key.mods, code: key.code };
}

fn rejected(reason: Reject) -> Checked {
    return Checked { rejected: Some(reason), entries: Vec::new(), leader: Vec::new() };
}

pub fn validate_leader(status: LeaderStatus, entries: &[LeaderEntry]) -> Checked {
    if status == LeaderStatus::NotARecord { return rejected(reject(RejectKind::LeaderNotARecord, 0, 0, 0)); }
    if status != LeaderStatus::Record {
        return Checked { rejected: None, entries: Vec::new(), leader: Vec::new() };
    }
    for pos in 0..entries.len() {
        let entry = &entries[pos];
        let command = match entry.command {
            Some(command) => command,
            None => return rejected(reject(RejectKind::LeaderUnknownCommand, 0, 0, 0)),
        };
        if command >= 7 { return rejected(reject(RejectKind::LeaderUnknownCommand, 0, 0, 0)); }
        if !entry.is_string { return rejected(reject(RejectKind::LeaderNotText, command, 0, 0)); }
        match leader_token_issue(&entry.token, entry.is_string) {
            Some(LeaderIssue::Invalid) => return rejected(reject(RejectKind::LeaderInvalidKey, command, 0, pos)),
            Some(LeaderIssue::Reserved) => return rejected(reject(RejectKind::LeaderReserved, command, 0, pos)),
            None => {}
        }
    }
    let changes = leader_changes(status, entries, false);
    for id in 0..7 {
        if let Some(other) = leader_duplicate(&changes, id) {
            if change_position(&changes, id).is_some() || change_position(&changes, other).is_some() {
                let token = effective_leader(&changes, id);
                let key = StoredKey {
                    source: KeySource::Parsed,
                    mods: Mods { cmd_or_ctrl: false, ctrl: false, alt: false, shift: token.shift },
                    code: token.code,
                };
                return rejected(reject_key(RejectKind::LeaderDuplicate, id, other, key));
            }
        }
    }
    return Checked { rejected: None, entries: Vec::new(), leader: changes };
}

pub fn sanitize_leader(status: LeaderStatus, entries: &[LeaderEntry]) -> Vec<LeaderChange> {
    return leader_changes(status, entries, true);
}

pub fn leader_token_text(token: LeaderToken) -> String {
    return leader_text(token, false);
}

pub fn normalized_key_text(key: Key) -> String {
    return join_key(key, false);
}

include!("overrides.rs");
