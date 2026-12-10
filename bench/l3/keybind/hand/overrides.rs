
// how a command's `web` field is written: absent (filter the desktop keys), null, one list, or { mac, other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WebMode { Filter, Off, Same, Split }

// one command's bind row; a desktop list that is not split by OS is `default_mac`, a `Same` web list is `web_mac`
pub struct Bind {
    pub split_default: bool,
    pub default_mac: Vec<String>,
    pub default_other: Vec<String>,
    pub web: WebMode,
    pub web_mac: Vec<String>,
    pub web_other: Vec<String>,
    pub fixed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeyList { DefaultMac, DefaultOther, WebMac, WebOther, Input }

// a key by place: entry `index` of one list of the command's bind row, or of the override input
#[derive(Clone, Copy)]
pub struct KeyRef {
    pub list: KeyList,
    pub index: usize,
}

pub struct BindFacts<'a> {
    pub binds: &'a [Bind],
    pub quit: usize,
    pub mac: bool,
    pub on_web: bool,
}

// one command's override as the host read it: `command` is None for an unknown id, `is_list` false when the value
// is not a list of strings
pub struct OverrideEntry {
    pub command: Option<usize>,
    pub is_list: bool,
    pub keys: Vec<String>,
}

pub struct OverrideInput<'a> {
    pub has_record: bool,
    pub entries: &'a [OverrideEntry],
}

pub struct LeaderInput<'a> {
    pub status: LeaderStatus,
    pub entries: &'a [LeaderEntry],
}


fn default_list(bind: &Bind, mac: bool, on_web: bool) -> Option<KeyList> {
    if on_web {
        match bind.web {
            WebMode::Off => return None,
            WebMode::Same => return Some(KeyList::WebMac),
            WebMode::Split => {
                if mac { return Some(KeyList::WebMac); }
                return Some(KeyList::WebOther);
            }
            WebMode::Filter => {}
        }
    }
    if bind.split_default && !mac { return Some(KeyList::DefaultOther); }
    return Some(KeyList::DefaultMac);
}

fn list_len(bind: &Bind, list: KeyList) -> usize {
    match list {
        KeyList::DefaultMac => bind.default_mac.len(),
        KeyList::DefaultOther => bind.default_other.len(),
        KeyList::WebMac => bind.web_mac.len(),
        KeyList::WebOther => bind.web_other.len(),
        KeyList::Input => 0,
    }
}

fn ref_parsed(bind: &Bind, key: KeyRef) -> Option<Key> {
    if key.index >= list_len(bind, key.list) { return None; }
    match key.list {
        KeyList::DefaultMac => parse_key(&bind.default_mac[key.index]),
        KeyList::DefaultOther => parse_key(&bind.default_other[key.index]),
        KeyList::WebMac => parse_key(&bind.web_mac[key.index]),
        KeyList::WebOther => parse_key(&bind.web_other[key.index]),
        KeyList::Input => None,
    }
}

fn listed_in_browser(bind: &Bind, key: KeyRef, mac: bool) -> bool {
    if key.index >= list_len(bind, key.list) { return false; }
    match key.list {
        KeyList::DefaultMac => web_key_class(&bind.default_mac[key.index], mac).is_none(),
        KeyList::DefaultOther => web_key_class(&bind.default_other[key.index], mac).is_none(),
        _ => false,
    }
}

pub fn default_keys(binds: &[Bind], id: usize, mac: bool, on_web: bool) -> Vec<KeyRef> {
    let bind = &binds[id];
    let mut keys = Vec::new();
    let list = match default_list(bind, mac, on_web) {
        Some(list) => list,
        None => return keys,
    };
    let filter = on_web && bind.web == WebMode::Filter;
    let count = list_len(bind, list);
    if count > 1000 { return keys; }
    for index in 0..count {
        let key = KeyRef { list, index };
        if !filter || listed_in_browser(bind, key, mac) {
            keys.push(key);
        }
    }
    return keys;
}

fn stored_concrete(bind: &Bind, key: StoredKey, mac: bool, on_web: bool) -> Option<usize> {
    match key.source {
        KeySource::Parsed => {
            if key.code >= KEY_COUNT { return None; }
            return Some(concrete_slot(Key { mods: key.mods, code: key.code }, mac));
        }
        KeySource::Default => {
            if key.code >= 1000 { return None; }
            match default_list(bind, mac, on_web) {
                Some(list) => match ref_parsed(bind, KeyRef { list, index: key.code }) {
                    Some(parsed) => return Some(concrete_slot(parsed, mac)),
                    None => return None,
                },
                None => return None,
            }
        }
    }
}

fn stored_parsed(key: Key) -> StoredKey {
    return StoredKey { source: KeySource::Parsed, mods: key.mods, code: key.code };
}

fn canonical_key_eq(text: &[u8], pos: usize, key: usize) -> bool {
    match key {
        0 => &text[pos..] == b"A",
        1 => &text[pos..] == b"B",
        2 => &text[pos..] == b"C",
        3 => &text[pos..] == b"D",
        4 => &text[pos..] == b"E",
        5 => &text[pos..] == b"F",
        6 => &text[pos..] == b"G",
        7 => &text[pos..] == b"H",
        8 => &text[pos..] == b"I",
        9 => &text[pos..] == b"J",
        10 => &text[pos..] == b"K",
        11 => &text[pos..] == b"L",
        12 => &text[pos..] == b"M",
        13 => &text[pos..] == b"N",
        14 => &text[pos..] == b"O",
        15 => &text[pos..] == b"P",
        16 => &text[pos..] == b"Q",
        17 => &text[pos..] == b"R",
        18 => &text[pos..] == b"S",
        19 => &text[pos..] == b"T",
        20 => &text[pos..] == b"U",
        21 => &text[pos..] == b"V",
        22 => &text[pos..] == b"W",
        23 => &text[pos..] == b"X",
        24 => &text[pos..] == b"Y",
        25 => &text[pos..] == b"Z",
        26 => &text[pos..] == b"0",
        27 => &text[pos..] == b"1",
        28 => &text[pos..] == b"2",
        29 => &text[pos..] == b"3",
        30 => &text[pos..] == b"4",
        31 => &text[pos..] == b"5",
        32 => &text[pos..] == b"6",
        33 => &text[pos..] == b"7",
        34 => &text[pos..] == b"8",
        35 => &text[pos..] == b"9",
        36 => &text[pos..] == b"F1",
        37 => &text[pos..] == b"F2",
        38 => &text[pos..] == b"F3",
        39 => &text[pos..] == b"F4",
        40 => &text[pos..] == b"F5",
        41 => &text[pos..] == b"F6",
        42 => &text[pos..] == b"F7",
        43 => &text[pos..] == b"F8",
        44 => &text[pos..] == b"F9",
        45 => &text[pos..] == b"F10",
        46 => &text[pos..] == b"F11",
        47 => &text[pos..] == b"F12",
        48 => &text[pos..] == b"F13",
        49 => &text[pos..] == b"F14",
        50 => &text[pos..] == b"F15",
        51 => &text[pos..] == b"F16",
        52 => &text[pos..] == b"F17",
        53 => &text[pos..] == b"F18",
        54 => &text[pos..] == b"F19",
        55 => &text[pos..] == b"F20",
        56 => &text[pos..] == b"F21",
        57 => &text[pos..] == b"F22",
        58 => &text[pos..] == b"F23",
        59 => &text[pos..] == b"F24",
        60 => &text[pos..] == b"Space",
        61 => &text[pos..] == b"Tab",
        62 => &text[pos..] == b"Enter",
        63 => &text[pos..] == b"Backspace",
        64 => &text[pos..] == b"Delete",
        65 => &text[pos..] == b"Insert",
        66 => &text[pos..] == b"Home",
        67 => &text[pos..] == b"End",
        68 => &text[pos..] == b"PageUp",
        69 => &text[pos..] == b"PageDown",
        70 => &text[pos..] == b"Up",
        71 => &text[pos..] == b"Down",
        72 => &text[pos..] == b"Left",
        73 => &text[pos..] == b"Right",
        74 => &text[pos..] == b"Escape",
        75 => &text[pos..] == b"-",
        76 => &text[pos..] == b"=",
        77 => &text[pos..] == b",",
        78 => &text[pos..] == b".",
        79 => &text[pos..] == b"/",
        80 => &text[pos..] == b";",
        81 => &text[pos..] == b"'",
        82 => &text[pos..] == b"[",
        83 => &text[pos..] == b"]",
        84 => &text[pos..] == b"\\",
        85 => &text[pos..] == b"`",
        _ => false,
    }
}

fn canonical_text_eq(text: &str, mods: Mods, code: usize) -> bool {
    if code >= KEY_COUNT { return false; }
    let data = text.as_bytes();
    let mut pos = 0;
    if mods.cmd_or_ctrl {
        if !data[pos..].starts_with(b"CmdOrCtrl+") { return false; }
        pos += 10;
    }
    if mods.ctrl {
        if !data[pos..].starts_with(b"Ctrl+") { return false; }
        pos += 5;
    }
    if mods.alt {
        if !data[pos..].starts_with(b"Alt+") { return false; }
        pos += 4;
    }
    if mods.shift {
        if !data[pos..].starts_with(b"Shift+") { return false; }
        pos += 6;
    }
    return canonical_key_eq(data, pos, code);
}

fn default_eq(bind: &Bind, key: KeyRef, stored: StoredKey) -> bool {
    if stored.source != KeySource::Parsed || key.index >= list_len(bind, key.list) { return false; }
    match key.list {
        KeyList::DefaultMac => canonical_text_eq(&bind.default_mac[key.index], stored.mods, stored.code),
        KeyList::DefaultOther => canonical_text_eq(&bind.default_other[key.index], stored.mods, stored.code),
        KeyList::WebMac => canonical_text_eq(&bind.web_mac[key.index], stored.mods, stored.code),
        KeyList::WebOther => canonical_text_eq(&bind.web_other[key.index], stored.mods, stored.code),
        KeyList::Input => false,
    }
}

fn same_keys(keys: &[StoredKey], defaults: &[KeyRef], bind: &Bind) -> bool {
    if keys.len() != defaults.len() { return false; }
    for pos in 0..keys.len() {
        if !default_eq(bind, defaults[pos], keys[pos]) { return false; }
    }
    return true;
}

pub fn effective_keys(binds: &[Bind], input: &OverrideInput, id: usize, mac: bool, on_web: bool) -> Vec<KeyRef> {
    if input.has_record && !binds[id].fixed {
        for entry in 0..input.entries.len() {
            if input.entries[entry].command == Some(id) {
                let count = input.entries[entry].keys.len();
                let mut keys = Vec::new();
                if count > 1000 { return keys; }
                for index in 0..count {
                    keys.push(KeyRef { list: KeyList::Input, index });
                }
                return keys;
            }
        }
    }
    return default_keys(binds, id, mac, on_web);
}

struct Cleaned {
    issue: Option<RejectKind>,
    raw: usize,
    keys: Vec<StoredKey>,
}

fn refused(kind: RejectKind, raw: usize) -> Cleaned {
    return Cleaned { issue: Some(kind), raw, keys: Vec::new() };
}

fn clean_entry(fixed: bool, entry: &OverrideEntry, mac: bool, command: usize, quit: usize, sanitize: bool) -> Cleaned {
    if fixed { return refused(RejectKind::Fixed, 0); }
    if !entry.is_list { return refused(RejectKind::InvalidEntry, 0); }
    let total = entry.keys.len();
    let mut count = total;
    if sanitize {
        for pos in 0..total {
            if binding_issue(&entry.keys[pos], mac, command, quit) == Some(Issue::Protected) && count > 0 { count -= 1; }
        }
        if count == 0 && total > 0 { return refused(RejectKind::Protected, 0); }
    }
    if count > 2 { return refused(RejectKind::TooMany, 0); }
    let mut clean = Vec::with_capacity(count);
    let mut first_concrete = None;
    for pos in 0..total {
        match parse_key(&entry.keys[pos]) {
            Some(parsed) => match binding_issue_for(parsed, mac, command, quit) {
                Some(Issue::InvalidKey) => return refused(RejectKind::InvalidKey, pos),
                Some(Issue::Protected) => {
                    if !sanitize { return refused(RejectKind::Protected, pos); }
                }
                None => {
                    let slot = Some(concrete_slot(parsed, mac));
                    if slot != first_concrete {
                        if clean.is_empty() { first_concrete = slot; }
                        clean.push(stored_parsed(parsed));
                    }
                }
            },
            None => return refused(RejectKind::InvalidKey, pos),
        }
    }
    return Cleaned { issue: None, raw: 0, keys: clean };
}

fn entry_position(entries: &[Entry], id: usize) -> Option<usize> {
    for pos in 0..entries.len() {
        if entries[pos].command == id { return Some(pos); }
    }
    return None;
}

// like a JS Map: a command that is already there keeps its place
fn entry_set(entries: &mut Vec<Entry>, id: usize, keys: Vec<StoredKey>) {
    match entry_position(entries, id) {
        Some(pos) => {
            entries.remove(pos);
            entries.insert(pos, Entry { command: id, keys });
        }
        None => entries.push(Entry { command: id, keys }),
    }
}

fn entry_delete(entries: &mut Vec<Entry>, id: usize) {
    if let Some(pos) = entry_position(entries, id) {
        entries.remove(pos);
    }
}

#[derive(Clone, Copy)]
pub struct Conflict {
    pub command: usize,
    pub owner: usize,
    pub source: KeySource,
    pub mods: Mods,
    pub code: usize,
}

fn conflict_in(facts: &BindFacts, entries: &[Entry]) -> Option<Conflict> {
    let mut owners: Vec<Option<usize>> = vec![None; 16 * KEY_COUNT];
    for id in 0..facts.binds.len() {
        if entry_position(entries, id).is_none() {
            let defaults = default_keys(facts.binds, id, facts.mac, facts.on_web);
            for key in defaults {
                if let Some(parsed) = ref_parsed(&facts.binds[id], key) {
                    let slot = concrete_slot(parsed, facts.mac);
                    if owners[slot].is_none() { owners[slot] = Some(id); }
                }
            }
        }
    }
    for entry in entries {
        let command = entry.command;
        for &key in &entry.keys {
            if let Some(slot) = stored_concrete(&facts.binds[command], key, facts.mac, facts.on_web) {
                if let Some(owner) = owners[slot] {
                    if owner != command {
                        return Some(Conflict { command, owner, source: key.source, mods: key.mods, code: key.code });
                    }
                }
                owners[slot] = Some(command);
            }
        }
    }
    return None;
}

fn used_slots(facts: &BindFacts, entries: &[Entry]) -> Vec<bool> {
    let mut used = vec![false; 16 * KEY_COUNT];
    for entry in entries {
        for &key in &entry.keys {
            if let Some(slot) = stored_concrete(&facts.binds[entry.command], key, facts.mac, facts.on_web) {
                used[slot] = true;
            }
        }
    }
    return used;
}

// the defaults nobody else uses, stored by their index so their text stays as the table writes it
fn retain_unused(bind: &Bind, defaults: &[KeyRef], used: &[bool], mac: bool) -> Vec<StoredKey> {
    let mut keys = Vec::new();
    for pos in 0..defaults.len() {
        let key = defaults[pos];
        if let Some(parsed) = ref_parsed(bind, key) {
            if !used[concrete_slot(parsed, mac)] && key.index < 1000 {
                keys.push(StoredKey { source: KeySource::Default, mods: no_mods(), code: key.index });
            }
        }
    }
    return keys;
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReadMode { Validate, Sanitize, Parse }

fn parsed_keys(keys: &[String]) -> Vec<StoredKey> {
    let mut parsed = Vec::new();
    for pos in 0..keys.len() {
        if let Some(key) = parse_key(&keys[pos]) { parsed.push(stored_parsed(key)); }
    }
    return parsed;
}

fn read_entries(entries: &mut Vec<Entry>, facts: &BindFacts, input: &[OverrideEntry], mode: ReadMode) -> Option<Reject> {
    for pos in 0..input.len() {
        let item = &input[pos];
        let command = match item.command {
            Some(command) if command < facts.binds.len() => command,
            _ => {
                if mode == ReadMode::Validate { return Some(reject(RejectKind::UnknownCommand, 0, 0, 0)); }
                continue;
            }
        };
        if mode == ReadMode::Parse {
            entry_set(entries, command, parsed_keys(&item.keys));
        } else {
            let cleaned = clean_entry(
                facts.binds[command].fixed, item, facts.mac, command, facts.quit, mode == ReadMode::Sanitize,
            );
            match cleaned.issue {
                Some(kind) => {
                    if mode == ReadMode::Validate { return Some(reject(kind, command, 0, cleaned.raw)); }
                }
                None => {
                    let defaults = default_keys(facts.binds, command, facts.mac, facts.on_web);
                    if !same_keys(&cleaned.keys, &defaults, &facts.binds[command]) {
                        entry_set(entries, command, cleaned.keys);
                    }
                }
            }
        }
    }
    return None;
}

pub fn find_conflict(facts: &BindFacts, input: &OverrideInput) -> Option<Conflict> {
    let mut entries = Vec::new();
    let _ = read_entries(&mut entries, facts, input.entries, ReadMode::Parse);
    return conflict_in(facts, &entries);
}

pub fn validate_overrides(facts: &BindFacts, input: &OverrideInput, leader: &LeaderInput) -> Checked {
    if !input.has_record { return rejected(reject(RejectKind::NotARecord, 0, 0, 0)); }
    let mut entries = Vec::new();
    if let Some(reason) = read_entries(&mut entries, facts, input.entries, ReadMode::Validate) { return rejected(reason); }
    if let Some(clash) = conflict_in(facts, &entries) {
        let key = StoredKey { source: clash.source, mods: clash.mods, code: clash.code };
        return rejected(reject_key(RejectKind::Conflict, clash.command, clash.owner, key));
    }
    let outcome = validate_leader(leader.status, leader.entries);
    if outcome.rejected.is_some() { return outcome; }
    return Checked { rejected: None, entries, leader: outcome.leader };
}

pub fn sanitize_overrides(facts: &BindFacts, input: &OverrideInput, leader: &LeaderInput) -> Checked {
    let mut entries = Vec::new();
    if !input.has_record { return Checked { rejected: None, entries, leader: Vec::new() }; }
    let _ = read_entries(&mut entries, facts, input.entries, ReadMode::Sanitize);
    let mut budget = input.entries.len() + facts.binds.len();
    while budget > 0 {
        let clash = match conflict_in(facts, &entries) {
            Some(clash) => clash,
            None => break,
        };
        let owner = clash.owner;
        if entry_position(&entries, owner).is_some() || facts.binds[owner].fixed {
            entry_delete(&mut entries, clash.command);
        } else {
            let used = used_slots(facts, &entries);
            let defaults = default_keys(facts.binds, owner, facts.mac, facts.on_web);
            let kept = retain_unused(&facts.binds[owner], &defaults, &used, facts.mac);
            entry_set(&mut entries, owner, kept);
        }
        budget -= 1;
    }
    let changes = leader_changes(leader.status, leader.entries, true);
    return Checked { rejected: None, entries, leader: changes };
}
