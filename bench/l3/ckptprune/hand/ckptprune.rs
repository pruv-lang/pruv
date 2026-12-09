// LMAP-VI hand Rust: Lair afb593333 src/backend/checkpoints.ts — DEFAULT_EXCLUDES / isDefaultExcluded (48-53), the
// decision of doomedEntries (1242-1328) over host facts, and the pure arithmetic of enforceLimit (1183-1233): the repo
// order by latest at (1211-1212), the oldest-first order of a size round (1223) and the round count (1224).
use std::collections::{HashMap, HashSet};

/// SIZE_RECENT_HOLD_MS (checkpoints.ts:32)
const SIZE_RECENT_HOLD_MS: i64 = 7 * 24 * 60 * 60 * 1000;
/// CHECKPOINT_KEEP_REQUESTS (write-undo.ts:4, ported in bench/l3/ckptkeep)
const KEEP_REQUESTS: usize = 100;
/// DEFAULT_EXCLUDES without the trailing '/' (checkpoints.ts:48)
const DEFAULT_EXCLUDES: [&str; 6] = [".git", "node_modules", ".venv", "dist", "build", ".lair-worktrees"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Age,
    Size,
    Unreachable,
}

/// One checkpoint index row in index order. `at` is the host's Date.parse(entry.at) (None for NaN).
pub struct Entry {
    pub id: String,
    pub key: String,
    pub session: String,
    pub turn: String,
    pub at: Option<i64>,
}

/// Host facts about one key (lstat / relative / join / the delegation store).
pub struct KeyFact {
    pub key: String,
    /// relative(placesRoot, key) is '..', starts with '..' + sep, or is absolute
    pub outside: bool,
    /// lstat(key) failed with ENOENT (read only for an outside key)
    pub gone: bool,
    /// relative(placesRoot, key) with '/' separators (read only for a place key)
    pub rel: String,
    /// key === join(placesRoot, ...parts)
    pub joined_same: bool,
    /// the lstat walk over placesRoot, placesRoot/parts[0] and key ended on ENOENT
    pub missing: bool,
    /// every live owner's delegation attempt is released (releasedCheckpointAttempt, bench/l3/ckptkeep)
    pub released: bool,
    /// referencedCheckpoints of the owners the loop passed before it stopped
    pub retained: Vec<String>,
}

/// recentCheckpointRequests(session) when the store returned a list
pub struct Recent {
    pub session: String,
    pub turns: Vec<String>,
}

pub struct Group {
    /// atOf.get(entry.id) ?? 0 for each doomed entry of the repo
    pub ats: Vec<i64>,
}

struct Ranked {
    at: i64,
    index: usize,
}

fn has_at(b: &[u8], at: usize, word: &str) -> bool {
    let w = word.as_bytes();
    if b.len() < at + w.len() {
        return false;
    }
    let mut q: usize = 0;
    while q < w.len() {
        if b[at + q] != w[q] {
            return false;
        }
        q += 1;
    }
    true
}

/// `${first}/` is a default exclude, or `/${item}` occurs in the path
pub fn is_default_excluded(path: &str) -> bool {
    let b = path.as_bytes();
    let mut first: usize = 0;
    while first < b.len() && b[first] != b'/' {
        first += 1;
    }
    let mut k: usize = 0;
    while k < DEFAULT_EXCLUDES.len() {
        let word = DEFAULT_EXCLUDES[k];
        if first == word.len() && has_at(b, 0, word) {
            return true;
        }
        let mut i: usize = 0;
        while i < b.len() {
            if b[i] == b'/' && has_at(b, i + 1, word) && i + 1 + word.len() < b.len() && b[i + 1 + word.len()] == b'/' {
                return true;
            }
            i += 1;
        }
        k += 1;
    }
    false
}

fn is_hex(c: u8) -> bool {
    (b'0'..=b'9').contains(&c) || (b'a'..=b'f').contains(&c)
}

/// /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/ over b[from..from + 36]
fn is_uuid(b: &[u8], from: usize) -> bool {
    let mut q: usize = 0;
    while q < 36 {
        let c = b[from + q];
        if q == 8 || q == 13 || q == 18 || q == 23 {
            if c != b'-' {
                return false;
            }
        } else if !is_hex(c) {
            return false;
        }
        q += 1;
    }
    true
}

/// rel.split(sep) has two parts and both are generator UUIDs
fn two_uuids(rel: &str) -> bool {
    let b = rel.as_bytes();
    b.len() == 73 && b[36] == b'/' && is_uuid(b, 0) && is_uuid(b, 37)
}

pub fn doomed_entries(mode: Mode, entries: &[Entry], facts: &[KeyFact], live: &[String], protected_ids: &[String],
                      recent: &[Recent], cutoff: i64) -> Vec<usize> {
    let live_set: HashSet<&str> = live.iter().map(String::as_str).collect();
    // ownersOf: only whether some owner session is live is read
    let mut alive_of: HashMap<&str, bool> = HashMap::new();
    for e in entries {
        let alive = live_set.contains(e.session.as_str());
        let before = alive_of.get(e.key.as_str()).copied().unwrap_or(false);
        alive_of.insert(e.key.as_str(), before || alive);
    }
    let mut retired: HashSet<&str> = HashSet::new();
    let mut temporary: HashSet<&str> = HashSet::new();
    let mut unreachable: HashSet<&str> = HashSet::new();
    let mut protected: HashSet<&str> = protected_ids.iter().map(String::as_str).collect();
    for f in facts {
        let Some(&alive) = alive_of.get(f.key.as_str()) else { continue };
        if f.outside {
            if alive && mode == Mode::Age {
                continue;
            }
            if !alive && f.gone {
                retired.insert(f.key.as_str());
            }
            if mode != Mode::Age && (!alive || f.gone) {
                unreachable.insert(f.key.as_str());
            }
            continue;
        }
        temporary.insert(f.key.as_str());
        if !two_uuids(&f.rel) || !f.joined_same {
            continue;
        }
        if mode != Mode::Age && !alive {
            unreachable.insert(f.key.as_str());
        }
        if !f.missing {
            continue;
        }
        if mode != Mode::Age {
            unreachable.insert(f.key.as_str());
        }
        for id in &f.retained {
            protected.insert(id.as_str());
        }
        if f.released {
            retired.insert(f.key.as_str());
        }
    }
    // the last id of each key
    let mut last_of: HashMap<&str, usize> = HashMap::new();
    for (i, e) in entries.iter().enumerate() {
        last_of.insert(e.key.as_str(), i);
    }
    let mut latest: HashSet<&str> = HashSet::new();
    for (i, e) in entries.iter().enumerate() {
        if last_of.get(e.key.as_str()) == Some(&i) {
            latest.insert(e.id.as_str());
        }
    }
    // keepTurn: the store's recent list of a live session, else its last KEEP_REQUESTS turns by last use
    let mut keep: HashSet<(&str, &str)> = HashSet::new();
    if mode == Mode::Age {
        let mut given: HashSet<&str> = HashSet::new();
        for r in recent {
            if !live_set.contains(r.session.as_str()) {
                continue;
            }
            given.insert(r.session.as_str());
            for t in &r.turns {
                keep.insert((r.session.as_str(), t.as_str()));
            }
        }
        // walking back, the first KEEP_REQUESTS distinct turns of a session are its last ones by use
        let mut taken: HashMap<&str, usize> = HashMap::new();
        let mut i = entries.len();
        while i > 0 {
            i -= 1;
            let e = &entries[i];
            let s = e.session.as_str();
            if !live_set.contains(s) || given.contains(s) || keep.contains(&(s, e.turn.as_str())) {
                continue;
            }
            let count = taken.get(s).copied().unwrap_or(0);
            if count < KEEP_REQUESTS {
                keep.insert((s, e.turn.as_str()));
                taken.insert(s, count + 1);
            }
        }
    }
    let size_cutoff = cutoff - SIZE_RECENT_HOLD_MS;
    let mut out: Vec<usize> = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let Some(at) = e.at else { continue };
        if at > cutoff || protected.contains(e.id.as_str()) {
            continue;
        }
        let key = e.key.as_str();
        let doomed = if mode == Mode::Unreachable {
            retired.contains(key) || unreachable.contains(key)
        } else if retired.contains(key) {
            true
        } else if temporary.contains(key) || latest.contains(e.id.as_str()) {
            false
        } else if mode == Mode::Size {
            at <= size_cutoff
        } else {
            !keep.contains(&(e.session.as_str(), e.turn.as_str()))
        };
        if doomed {
            out.push(i);
        }
    }
    out
}

/// Stable order of indices by at ascending (`old.sort((a, b) => at(a) - at(b))`)
pub fn oldest_first(ats: &[i64]) -> Vec<usize> {
    let mut ranked: Vec<Ranked> = Vec::with_capacity(ats.len());
    for (index, &at) in ats.iter().enumerate() {
        ranked.push(Ranked { at, index });
    }
    ranked.sort_by_key(|r| r.at);
    let mut out: Vec<usize> = Vec::with_capacity(ranked.len());
    for r in &ranked {
        out.push(r.index);
    }
    out
}

/// Repos in first-sight order, sorted by their latest at (Math.max of the entries' at; none gives -Infinity)
pub fn repo_order(groups: &[Group]) -> Vec<usize> {
    let mut latest: Vec<i64> = Vec::with_capacity(groups.len());
    for g in groups {
        let mut top = i64::MIN;
        for &at in &g.ats {
            if at > top {
                top = at;
            }
        }
        latest.push(top);
    }
    oldest_first(&latest)
}

/// max(1, ceil(n * min(1/4, (total - target) / total)))
pub fn size_round_count(old: usize, total: i64, target: i64) -> usize {
    let over = (total as f64 - target as f64) / total as f64;
    let share = old as f64 * f64::min(0.25, over);
    let count = share.ceil();
    if !(count >= 1.0) {
        return 1;
    }
    if !(count <= 1099511627776.0) {
        return old;
    }
    count as usize
}
