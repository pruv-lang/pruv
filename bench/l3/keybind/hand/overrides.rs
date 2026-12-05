
pub struct BindFacts<'a> {
    pub fixed: &'a [bool],
    pub base: &'a [String],
    pub base_ends: &'a [usize],
    pub web_modes: &'a [i64],
    pub web: &'a [String],
    pub web_ends: &'a [usize],
    pub quit: i64,
    pub mac: bool,
    pub on_web: bool,
}

pub struct OverrideInput<'a> {
    pub has_record: bool,
    pub commands: &'a [i64],
    pub statuses: &'a [i64],
    pub keys: &'a [String],
    pub ends: &'a [usize],
}

pub struct LeaderInput<'a> {
    pub status: i64,
    pub commands: &'a [i64],
    pub strings: &'a [bool],
    pub tokens: &'a [String],
}

fn default_range(facts: &BindFacts, id: usize) -> (usize, usize, bool) {
    if facts.on_web && facts.web_modes[id] == 1 { return (0, 0, false); }
    if facts.on_web && facts.web_modes[id] == 2 {
        return (facts.web_ends[id], facts.web_ends[id + 1], true);
    }
    return (facts.base_ends[id], facts.base_ends[id + 1], false);
}

pub fn default_keys(facts: &BindFacts, id: usize) -> Vec<i64> {
    let (start, end, web_list) = default_range(facts, id);
    let mut keys = Vec::new();
    for index in start..end {
        if web_list {
            keys.push(-(index as i64 + facts.base.len() as i64 + 2));
        } else if !facts.on_web || web_key_class(&facts.base[index], facts.mac) == 0 {
            keys.push(-(index as i64 + 2));
        }
    }
    return keys;
}

fn default_text<'a>(facts: &BindFacts<'a>, key: i64) -> &'a str {
    let index = (-key - 2) as usize;
    if index < facts.base.len() { return &facts.base[index]; }
    return &facts.web[index - facts.base.len()];
}

fn stored_concrete(facts: &BindFacts, key: i64) -> i64 {
    if key < 0 { return concrete_code(parse_key(default_text(facts, key)), facts.mac); }
    return concrete_code(Parsed { mods: key / KEY_COUNT, key: key % KEY_COUNT }, facts.mac);
}

fn canonical_text_eq(mut text: &str, code: i64) -> bool {
    let mods = code / KEY_COUNT;
    for (bit, prefix) in [(CMD, "CmdOrCtrl+"), (CT, "Ctrl+"), (ALT, "Alt+"), (SHIFT, "Shift+")] {
        if mods & bit != 0 {
            let Some(rest) = text.strip_prefix(prefix) else { return false; };
            text = rest;
        }
    }
    return text == key_text(code % KEY_COUNT);
}

fn same_keys(keys: &[i64], defaults: &[i64], facts: &BindFacts) -> bool {
    if keys.len() != defaults.len() { return false; }
    for pos in 0..keys.len() {
        if !canonical_text_eq(default_text(facts, defaults[pos]), keys[pos]) { return false; }
    }
    return true;
}

struct Entries {
    order: Vec<usize>,
    starts: Vec<usize>,
    ends: Vec<usize>,
    keys: Vec<i64>,
}

impl Entries {
    fn new(commands: usize) -> Self {
        return Self {
            order: Vec::new(),
            starts: vec![usize::MAX; commands],
            ends: vec![usize::MAX; commands],
            keys: Vec::new(),
        };
    }

    fn set(&mut self, id: usize, keys: &[i64]) {
        if self.starts[id] == usize::MAX { self.order.push(id); }
        self.starts[id] = self.keys.len();
        self.keys.extend_from_slice(keys);
        self.ends[id] = self.keys.len();
    }

    fn delete(&mut self, id: usize) {
        self.starts[id] = usize::MAX;
        if let Some(pos) = self.order.iter().position(|&other| other == id) {
            self.order.remove(pos);
        }
    }

    fn get(&self, id: usize) -> Option<&[i64]> {
        let start = self.starts[id];
        if start == usize::MAX { return None; }
        return Some(&self.keys[start..self.ends[id]]);
    }
}

pub fn effective_keys(facts: &BindFacts, input: &OverrideInput, id: usize) -> Vec<i64> {
    if input.has_record && !facts.fixed[id] {
        for entry in 0..input.commands.len() {
            if input.commands[entry] == id as i64 {
                return (input.ends[entry]..input.ends[entry + 1]).map(|idx| idx as i64).collect();
            }
        }
    }
    return default_keys(facts, id);
}

fn clean_entry(facts: &BindFacts, input: &OverrideInput, entry: usize, sanitize: bool) -> Result<Vec<i64>, (i64, i64)> {
    let command = input.commands[entry];
    if facts.fixed[command as usize] { return Err((2, -1)); }
    if input.statuses[entry] != 0 { return Err((3, -1)); }
    let start = input.ends[entry];
    let end = input.ends[entry + 1];
    let mut count = end - start;
    if sanitize {
        for pos in start..end {
            if binding_issue(&input.keys[pos], facts.mac, command, facts.quit) == 4 { count -= 1; }
        }
        if count == 0 && end != start { return Err((4, -1)); }
    }
    if count > 2 { return Err((6, -1)); }
    let mut clean = Vec::with_capacity(count);
    let mut first_concrete = -1;
    for pos in start..end {
        let parsed = parse_key(&input.keys[pos]);
        let issue = binding_issue_for(parsed, facts.mac, command, facts.quit);
        if sanitize && issue == 4 { continue; }
        if issue != 0 { return Err((issue, pos as i64)); }
        let concrete = concrete_code(parsed, facts.mac);
        if concrete != first_concrete {
            if clean.is_empty() { first_concrete = concrete; }
            clean.push(parsed.mods * KEY_COUNT + parsed.key);
        }
    }
    return Ok(clean);
}

fn overrides_record(input: &OverrideInput) -> bool {
    return input.has_record;
}

fn conflict_in(facts: &BindFacts, entries: &Entries) -> Option<(usize, usize, i64)> {
    let mut owners = vec![-1; (16 * KEY_COUNT) as usize];
    for id in 0..facts.fixed.len() {
        if entries.get(id).is_some() { continue; }
        for key in default_keys(facts, id) {
            let code = stored_concrete(facts, key);
            if code >= 0 && owners[code as usize] < 0 { owners[code as usize] = id as i64; }
        }
    }
    for &id in &entries.order {
        for &key in entries.get(id).unwrap() {
            let code = stored_concrete(facts, key);
            if code < 0 { continue; }
            let owner = owners[code as usize];
            if owner >= 0 && owner != id as i64 { return Some((id, owner as usize, key)); }
            owners[code as usize] = id as i64;
        }
    }
    return None;
}

pub fn find_conflict(facts: &BindFacts, input: &OverrideInput) -> Vec<i64> {
    let mut entries = Entries::new(facts.fixed.len());
    for entry in 0..input.commands.len() {
        let id = input.commands[entry] as usize;
        let mut keys = Vec::new();
        for pos in input.ends[entry]..input.ends[entry + 1] {
            let parsed = parse_key(&input.keys[pos]);
            if parsed.key >= 0 { keys.push(parsed.mods * KEY_COUNT + parsed.key); }
        }
        entries.set(id, &keys);
    }
    if let Some((id, owner, key)) = conflict_in(facts, &entries) {
        return vec![id as i64, owner as i64, key];
    }
    return Vec::new();
}

fn overrides_of(entries: &Entries) -> Vec<i64> {
    let mut out = vec![0, entries.order.len() as i64];
    for &id in &entries.order {
        let keys = entries.get(id).unwrap();
        out.push(id as i64);
        out.push(keys.len() as i64);
        out.extend_from_slice(keys);
    }
    return out;
}

fn with_leader(entries: &Entries, changed: &[i64]) -> Vec<i64> {
    let mut out = overrides_of(entries);
    out.extend_from_slice(changed);
    return out;
}

pub fn validate_overrides(facts: &BindFacts, input: &OverrideInput, leader: &LeaderInput) -> Vec<i64> {
    if !overrides_record(input) { return reject(3, -1, -1, -1, false); }
    let mut entries = Entries::new(facts.fixed.len());
    for entry in 0..input.commands.len() {
        let command = input.commands[entry];
        if command < 0 { return reject(1, -1, -1, -1, false); }
        let id = command as usize;
        let cleaned = match clean_entry(facts, input, entry, false) {
            Ok(cleaned) => cleaned,
            Err((issue, key)) => return reject(issue, command, key, -1, false),
        };
        if !same_keys(&cleaned, &default_keys(facts, id), facts) { entries.set(id, &cleaned); }
    }
    if let Some((id, owner, key)) = conflict_in(facts, &entries) {
        return reject(5, id as i64, key, owner as i64, false);
    }
    let changed = validate_leader(leader.status, leader.commands, leader.strings, leader.tokens);
    if changed.len() == 5 { return changed; }
    return with_leader(&entries, &changed);
}

pub fn sanitize_overrides(facts: &BindFacts, input: &OverrideInput, leader: &LeaderInput) -> Vec<i64> {
    let mut entries = Entries::new(facts.fixed.len());
    if overrides_record(input) {
        for entry in 0..input.commands.len() {
            let command = input.commands[entry];
            if command < 0 { continue; }
            let id = command as usize;
            if let Ok(cleaned) = clean_entry(facts, input, entry, true) {
                if !same_keys(&cleaned, &default_keys(facts, id), facts) { entries.set(id, &cleaned); }
            }
        }
    }
    for _ in 0..input.commands.len() + facts.fixed.len() {
        let Some((id, owner, _)) = conflict_in(facts, &entries) else { break; };
        if entries.get(owner).is_some() || facts.fixed[owner] {
            entries.delete(id);
            continue;
        }
        let mut used = vec![false; (16 * KEY_COUNT) as usize];
        for &command in &entries.order {
            for &key in entries.get(command).unwrap() {
                let code = stored_concrete(facts, key);
                if code >= 0 { used[code as usize] = true; }
            }
        }
        let mut defaults = default_keys(facts, owner);
        defaults.retain(|&key| {
            let code = stored_concrete(facts, key);
            code < 0 || !used[code as usize]
        });
        entries.set(owner, &defaults);
    }
    let status = if input.has_record { leader.status } else { 0 };
    let changed = sanitize_leader(status, leader.commands, leader.strings, leader.tokens);
    return with_leader(&entries, &changed);
}
