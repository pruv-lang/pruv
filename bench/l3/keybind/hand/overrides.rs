
pub struct BindFacts<'a> {
    pub fixed: &'a [bool],
    pub base: &'a [String],
    pub base_ends: &'a [i64],
    pub web_modes: &'a [i64],
    pub web: &'a [String],
    pub web_ends: &'a [i64],
    pub quit: i64,
    pub mac: bool,
    pub on_web: bool,
}

pub struct OverrideInput<'a> {
    pub has_record: bool,
    pub commands: &'a [i64],
    pub statuses: &'a [i64],
    pub keys: &'a [String],
    pub ends: &'a [i64],
}

pub struct LeaderInput<'a> {
    pub status: i64,
    pub commands: &'a [i64],
    pub strings: &'a [bool],
    pub tokens: &'a [String],
}


struct KeyRange {
    start: i64,
    end: i64,
    web_list: bool,
}

fn default_range(facts: &BindFacts, id: usize) -> KeyRange {
    if facts.on_web && facts.web_modes[id] == 1 {
        return KeyRange { start: 0, end: 0, web_list: false };
    }
    if facts.on_web && facts.web_modes[id] == 2 {
        return KeyRange { start: facts.web_ends[id], end: facts.web_ends[id + 1], web_list: true };
    }
    return KeyRange { start: facts.base_ends[id], end: facts.base_ends[id + 1], web_list: false };
}

pub fn default_keys(facts: &BindFacts, id: usize) -> Vec<i64> {
    let range = default_range(facts, id);
    let mut keys = Vec::new();
    let limit = if range.web_list { facts.web.len() } else { facts.base.len() } as i64;
    if range.start < 0 || range.end < range.start || range.end > limit { return keys; }
    for index in range.start..range.end {
        if range.web_list {
            keys.push(-(index + facts.base.len() as i64 + 2));
        } else if !facts.on_web || web_key_class(&facts.base[index as usize], facts.mac) == 0 {
            keys.push(-(index + 2));
        }
    }
    return keys;
}

fn default_parsed(facts: &BindFacts, key: i64) -> Parsed {
    if key < -2000002 || key > -2 { return Parsed { mods: 0, key: -1 }; }
    let index = (-key - 2) as usize;
    if index < facts.base.len() { return parse_key(&facts.base[index]); }
    if index - facts.base.len() < facts.web.len() {
        return parse_key(&facts.web[index - facts.base.len()]);
    }
    return Parsed { mods: 0, key: -1 };
}

fn stored_concrete(facts: &BindFacts, key: i64) -> i64 {
    if key < 0 { return concrete_code(default_parsed(facts, key), facts.mac); }
    if key >= 16 * KEY_COUNT { return -1; }
    return concrete_code(Parsed { mods: key / KEY_COUNT, key: key % KEY_COUNT }, facts.mac);
}

fn parsed_code(parsed: Parsed) -> i64 {
    if parsed.key < 0 { return -1; }
    return parsed.mods * KEY_COUNT + parsed.key;
}

fn canonical_key_eq(text: &[u8], pos: usize, key: i64) -> bool {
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

fn canonical_text_eq(text: &str, code: i64) -> bool {
    if code < 0 || code >= 16 * KEY_COUNT { return false; }
    let mods = code / KEY_COUNT;
    let data = text.as_bytes();
    let mut pos = 0;
    if mods & CMD != 0 {
        if !data[pos..].starts_with(b"CmdOrCtrl+") { return false; }
        pos += 10;
    }
    if mods & CT != 0 {
        if !data[pos..].starts_with(b"Ctrl+") { return false; }
        pos += 5;
    }
    if mods & ALT != 0 {
        if !data[pos..].starts_with(b"Alt+") { return false; }
        pos += 4;
    }
    if mods & SHIFT != 0 {
        if !data[pos..].starts_with(b"Shift+") { return false; }
        pos += 6;
    }
    return canonical_key_eq(data, pos, code % KEY_COUNT);
}

fn default_eq(facts: &BindFacts, key: i64, code: i64) -> bool {
    if key < -2002 || key > -2 { return false; }
    let index = (-key - 2) as usize;
    if index < facts.base.len() { return canonical_text_eq(&facts.base[index], code); }
    if index - facts.base.len() < facts.web.len() {
        return canonical_text_eq(&facts.web[index - facts.base.len()], code);
    }
    return false;
}

fn same_keys(keys: &[i64], defaults: &[i64], facts: &BindFacts) -> bool {
    if keys.len() != defaults.len() { return false; }
    for pos in 0..keys.len() {
        if !default_eq(facts, defaults[pos], keys[pos]) { return false; }
    }
    return true;
}

pub fn effective_keys(facts: &BindFacts, input: &OverrideInput, id: usize) -> Vec<i64> {
    if input.has_record && !facts.fixed[id] {
        for entry in 0..input.commands.len() {
            if input.commands[entry] == id as i64 {
                let start = input.ends[entry];
                let end = input.ends[entry + 1];
                let mut keys = Vec::new();
                if start < 0 || end < start || end > input.keys.len() as i64 { return keys; }
                for pos in start..end {
                    keys.push(pos);
                }
                return keys;
            }
        }
    }
    return default_keys(facts, id);
}

struct Cleaned {
    issue: i64,
    raw: i64,
    keys: Vec<i64>,
}

fn clean_entry(fixed: bool, status: i64, start: i64, end: i64, keys: &[String],
               mac: bool, command: i64, quit: i64, sanitize: bool) -> Cleaned {
    if fixed { return Cleaned { issue: 2, raw: -1, keys: Vec::new() }; }
    if status != 0 || start < 0 || end < start || end > keys.len() as i64 {
        return Cleaned { issue: 3, raw: -1, keys: Vec::new() };
    }
    let mut count = end - start;
    if sanitize {
        for pos in start..end {
            if binding_issue(&keys[pos as usize], mac, command, quit) == 4 { count -= 1; }
        }
        if count == 0 && start < end { return Cleaned { issue: 4, raw: -1, keys: Vec::new() }; }
    }
    if count > 2 { return Cleaned { issue: 6, raw: -1, keys: Vec::new() }; }
    let mut clean = Vec::with_capacity(count as usize);
    let mut first_concrete = -1;
    for pos in start..end {
        let parsed = parse_key(&keys[pos as usize]);
        let issue = binding_issue_for(parsed, mac, command, quit);
        if !(sanitize && issue == 4) {
            if issue != 0 { return Cleaned { issue, raw: pos, keys: Vec::new() }; }
            let concrete = concrete_code(parsed, mac);
            if concrete != first_concrete {
                if clean.is_empty() { first_concrete = concrete; }
                clean.push(parsed_code(parsed));
            }
        }
    }
    return Cleaned { issue: 0, raw: -1, keys: clean };
}

struct Entries {
    order: Vec<usize>,
    starts: Vec<i64>,
    ends: Vec<i64>,
    keys: Vec<i64>,
}

fn new_entries(count: usize) -> Entries {
    return Entries {
        order: Vec::new(),
        starts: vec![-1; count],
        ends: vec![-1; count],
        keys: Vec::new(),
    };
}

fn entry_set(entries: &mut Entries, id: usize, keys: Vec<i64>) {
    if entries.starts[id] < 0 { entries.order.push(id); }
    entries.starts[id] = entries.keys.len() as i64;
    for key in keys {
        entries.keys.push(key);
    }
    entries.ends[id] = entries.keys.len() as i64;
}

fn entry_delete(entries: &mut Entries, id: usize) {
    entries.starts[id] = -1;
    for pos in 0..entries.order.len() {
        if entries.order[pos] == id {
            entries.order.remove(pos);
            return;
        }
    }
}

struct Conflict {
    command: i64,
    owner: i64,
    key: i64,
}

fn conflict_in(facts: &BindFacts, entries: &Entries) -> Conflict {
    let mut owners = vec![-1; (16 * KEY_COUNT) as usize];
    for id in 0..facts.web_modes.len() {
        if entries.starts[id] < 0 {
            let defaults = default_keys(facts, id);
            for key in defaults {
                let code = stored_concrete(facts, key);
                if code >= 0 && owners[code as usize] < 0 { owners[code as usize] = id as i64; }
            }
        }
    }
    for &command in &entries.order {
        let start = entries.starts[command] as usize;
        let end = entries.ends[command] as usize;
        for pos in start..end {
            let key = entries.keys[pos];
            let code = stored_concrete(facts, key);
            if code >= 0 {
                let owner = owners[code as usize];
                if owner >= 0 && owner != command as i64 {
                    return Conflict { command: command as i64, owner, key };
                }
                owners[code as usize] = command as i64;
            }
        }
    }
    return Conflict { command: -1, owner: -1, key: -1 };
}

fn used_codes(facts: &BindFacts, entries: &Entries) -> Vec<bool> {
    let mut used = vec![false; (16 * KEY_COUNT) as usize];
    for &id in &entries.order {
        let start = entries.starts[id] as usize;
        let end = entries.ends[id] as usize;
        for pos in start..end {
            let code = stored_concrete(facts, entries.keys[pos]);
            if code >= 0 { used[code as usize] = true; }
        }
    }
    return used;
}

fn retain_unused(facts: &BindFacts, mut keys: Vec<i64>, used: &[bool]) -> Vec<i64> {
    let mut pos = 0;
    while pos < keys.len() {
        let code = stored_concrete(facts, keys[pos]);
        if code >= 0 && used[code as usize] {
            keys.remove(pos);
        } else {
            pos += 1;
        }
    }
    return keys;
}

fn overrides_of(entries: &Entries) -> Vec<i64> {
    let mut out = vec![0, entries.order.len() as i64];
    if entries.order.is_empty() { return out; }
    for &id in &entries.order {
        let start = entries.starts[id] as usize;
        let end = entries.ends[id] as usize;
        out.push(id as i64);
        out.push((end - start) as i64);
        for pos in start..end {
            out.push(entries.keys[pos]);
        }
    }
    return out;
}

fn overrides_record(has_record: bool) -> bool {
    return has_record;
}

fn with_leader(entries: &Entries, changed: [i64; 7]) -> Vec<i64> {
    return append_leader(overrides_of(entries), changed);
}

fn read_entries(entries: &mut Entries, facts: &BindFacts, input: &OverrideInput, mode: i64) -> Vec<i64> {
    for entry in 0..input.commands.len() {
        let command = input.commands[entry];
        if command < 0 || command >= facts.fixed.len() as i64 {
            if mode == 0 { return reject(1, -1, -1, -1, false); }
        } else if mode == 2 {
            let start = input.ends[entry];
            let end = input.ends[entry + 1];
            let mut parsed = Vec::new();
            if start >= 0 && start <= end && end <= input.keys.len() as i64 {
                for pos in start..end {
                    let code = parsed_code(parse_key(&input.keys[pos as usize]));
                    if code >= 0 { parsed.push(code); }
                }
            }
            entry_set(entries, command as usize, parsed);
        } else {
            let cleaned = clean_entry(
                facts.fixed[command as usize], input.statuses[entry], input.ends[entry], input.ends[entry + 1],
                input.keys, facts.mac, command, facts.quit, mode == 1,
            );
            if cleaned.issue != 0 {
                if mode == 0 { return reject(cleaned.issue, command, cleaned.raw, -1, false); }
            } else {
                let defaults = default_keys(facts, command as usize);
                if !same_keys(&cleaned.keys, &defaults, facts) {
                    entry_set(entries, command as usize, cleaned.keys);
                }
            }
        }
    }
    return Vec::new();
}

pub fn find_conflict(facts: &BindFacts, input: &OverrideInput) -> Vec<i64> {
    let mut entries = new_entries(facts.fixed.len());
    let _ = read_entries(&mut entries, facts, input, 2);
    let clash = conflict_in(facts, &entries);
    let mut out = Vec::new();
    if clash.command >= 0 {
        out.push(clash.command);
        out.push(clash.owner);
        out.push(clash.key);
    }
    return out;
}

pub fn validate_overrides(facts: &BindFacts, input: &OverrideInput, leader: &LeaderInput) -> Vec<i64> {
    if !overrides_record(input.has_record) { return reject(3, -1, -1, -1, false); }
    let mut entries = new_entries(facts.fixed.len());
    let rejected = read_entries(&mut entries, facts, input, 0);
    if rejected.len() == 5 { return rejected; }
    let clash = conflict_in(facts, &entries);
    if clash.command >= 0 { return reject(5, clash.command, clash.key, clash.owner, false); }
    let outcome = validate_leader(leader.status, leader.commands, leader.strings, leader.tokens);
    if outcome.len() == 5 { return outcome; }
    let mut changed = [-1; 7];
    for id in 0..7 {
        changed[id] = outcome[id];
    }
    return with_leader(&entries, changed);
}

pub fn sanitize_overrides(facts: &BindFacts, input: &OverrideInput, leader: &LeaderInput) -> Vec<i64> {
    let mut entries = new_entries(facts.fixed.len());
    if !overrides_record(input.has_record) { return with_leader(&entries, [-1; 7]); }
    let _ = read_entries(&mut entries, facts, input, 1);
    let mut budget = input.commands.len() + facts.fixed.len();
    while budget > 0 {
        let clash = conflict_in(facts, &entries);
        if clash.command < 0 { break; }
        let owner = clash.owner as usize;
        if entries.starts[owner] >= 0 || facts.fixed[owner] {
            entry_delete(&mut entries, clash.command as usize);
        } else {
            let used = used_codes(facts, &entries);
            let defaults = default_keys(facts, owner);
            let kept = retain_unused(facts, defaults, &used);
            entry_set(&mut entries, owner, kept);
        }
        budget -= 1;
    }
    let changed = leader_changes(leader.status, leader.commands, leader.strings, leader.tokens, true);
    return with_leader(&entries, changed);
}
