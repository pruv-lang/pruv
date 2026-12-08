// LMAP-UY hand Rust: Lair src/backend/sync-engine.ts (8abc683d7) push row plan, vv bump, manifest rewrite need, pull candidate order and
// filter, folder name dedupe. Idiomatic shape: enums, Option, usize, Vec<Struct>.
// KD-2 ids / keys compare in byte order. KD-4 only ASCII white space is trimmed. KD-8 an astral char that would straddle a UTF-16 cut is dropped.
// KD-9 a key without ':' is dropped. KD-10 folder names are lowered by ASCII only.
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct Ver { pub device: String, pub n: u64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Setting, Folder, Session }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act { Skip, Done, Same, Bump }
#[derive(Clone, Debug)]
pub struct Row { pub kind: Kind, pub reconciling: bool, pub vault_has: bool, pub present: bool, pub current: Option<String>, pub hash: Option<String> }
#[derive(Clone, Debug)]
pub struct Key { pub kind: Kind, pub id: String }
#[derive(Clone, Debug)]
pub struct Cand { pub device: String, pub name: String }
#[derive(Clone, Debug)]
pub struct Folder { pub id: String, pub name: String, pub auto: bool }
#[derive(Clone, Debug)]
pub struct Rename { pub id: String, pub name: String }

fn js_space(b: u8) -> bool { b == b' ' || (9..=13).contains(&b) }

// the largest char boundary r with UTF-16 units(t[..r]) <= max
fn cut_units(t: &str, max: usize) -> usize {
    if t.len() <= max {
        return t.len();
    }
    let mut units = 0;
    for (i, c) in t.char_indices() {
        units += c.len_utf16();
        if units > max {
            return i;
        }
    }
    t.len()
}

pub fn wanted(kind: Kind, settings: bool, records: bool) -> bool {
    match kind { Kind::Setting => settings, _ => records }
}

pub fn needs_stamp(kind: Kind, records: bool, live: bool, synced: bool) -> bool {
    kind == Kind::Session && wanted(kind, false, records) && live && !synced
}

pub fn push_act(row: &Row) -> Act {
    if row.reconciling && row.vault_has && row.current.is_none() {
        return Act::Skip;
    }
    if !row.present {
        return Act::Done;
    }
    if let (Some(c), Some(h)) = (&row.current, &row.hash) {
        if c == h {
            return Act::Same;
        }
    }
    Act::Bump
}

pub fn push_blobs(kind: Kind, attachments: bool, live: bool) -> bool {
    kind == Kind::Session && attachments && live
}

pub fn vv_bump(l: &[Ver], me: &str) -> Vec<Ver> {
    let mut out: Vec<Ver> = Vec::with_capacity(l.len() + 1);
    let mut found = false;
    for e in l {
        if e.device == me {
            found = true;
            out.push(Ver { device: e.device.clone(), n: if e.n < 9007199254740991 { e.n + 1 } else { e.n } });
        } else {
            out.push(e.clone());
        }
    }
    if !found {
        out.push(Ver { device: me.to_string(), n: 1 });
    }
    out
}

pub fn excluded_same(mine: &[String], config: &[String]) -> bool {
    mine == config
}

pub fn manifest_due(bumped: usize, stale: bool, has_mine: bool, name_same: bool, excluded_ok: bool) -> bool {
    bumped > 0 || stale || !has_mine || !name_same || !excluded_ok
}

pub fn last_push_due(bumped: usize, done: usize) -> bool {
    bumped > 0 || done > 0
}

fn rank(kind: Kind) -> u8 {
    match kind { Kind::Setting => 0, Kind::Folder => 1, Kind::Session => 2 }
}

fn kind_of(word: &str) -> Option<Kind> {
    match word { "setting" => Some(Kind::Setting), "folder" => Some(Kind::Folder), "session" => Some(Kind::Session), _ => None }
}

// `[A-Za-z0-9_-]{1,64}` (SAFE_ID, a 36-char uuid text, is inside it)
fn session_id_ok(t: &str) -> bool {
    (1..=64).contains(&t.len()) && t.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

pub fn pull_order(keys: &[String], settings: bool, records: bool) -> Vec<Key> {
    let mut out: Vec<Key> = Vec::new();
    for e in keys {
        let Some(at) = e.find(':') else { continue };
        let Some(k) = kind_of(&e[..at]) else { continue };
        if wanted(k, settings, records) && (k != Kind::Session || session_id_ok(&e[at + 1..])) {
            out.push(Key { kind: k, id: e[at + 1..].to_string() });
        }
    }
    out.sort_by(|a, b| rank(a.kind).cmp(&rank(b.kind)).then_with(|| a.id.cmp(&b.id)));
    out
}

pub fn sort_devices(mut c: Vec<Cand>) -> Vec<Cand> {
    c.sort_by(|a, b| a.device.cmp(&b.device));
    c
}

// `${name.slice(0, 60 - suffix.length).trimEnd()}${suffix}` for the first suffix ` n` (n >= 2) whose lowered name is not taken
fn fresh_name(name: &str, taken: &HashSet<String>) -> String {
    let mut n: u32 = 2;
    loop {
        let suffix = format!(" {n}");
        let cut = &name[..cut_units(name, 60 - suffix.len())];
        let mut end = cut.len();
        while end > 0 && js_space(cut.as_bytes()[end - 1]) { end -= 1; }
        let out = format!("{}{suffix}", &cut[..end]);
        n += 1;
        if !taken.contains(&out.to_ascii_lowercase()) {
            return out;
        }
    }
}

pub fn fix_folder_names(folders: &[Folder]) -> Vec<Rename> {
    struct Item { g: usize, id: String, name: String }
    let mut groups: HashMap<String, usize> = HashMap::new();
    let mut taken: HashSet<String> = HashSet::new();
    let mut items: Vec<Item> = Vec::new();
    for f in folders {
        if f.auto { continue; }
        let low = f.name.to_ascii_lowercase();
        let next = groups.len();
        let g = *groups.entry(low.clone()).or_insert(next);
        taken.insert(low);
        items.push(Item { g, id: f.id.clone(), name: f.name.clone() });
    }
    items.sort_by(|a, b| a.g.cmp(&b.g).then_with(|| a.id.cmp(&b.id)));
    let mut out: Vec<Rename> = Vec::new();
    let mut k = 0;
    while k < items.len() {
        let g = items[k].g;
        let mut e = k + 1;
        while e < items.len() && items[e].g == g {
            let name = fresh_name(&items[e].name, &taken);
            taken.insert(name.to_ascii_lowercase());
            out.push(Rename { id: items[e].id.clone(), name });
            e += 1;
        }
        k = e;
    }
    out
}
