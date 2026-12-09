// LMAP-VG hand Rust: Lair src/backend/lair-custom-skills.ts (afb593333) pendingGlobalAccountCopies (534-536),
// claudeNameTargets (604-631) and customSkillDisableKeys (633-664); written first. Texts are UTF-8 `&str`.
// Host facts per record (not ported): `isGlobalSkill` is the `scope === 'global'` field read (`global`), the
// project path from the `projectPaths` map already `resolve()`d (`project`, None when the map has no truthy value),
// and the in-run answer `withinPath(root, runReal, true) || samePath(root, runReal)` on resolved paths (`in_run`).
// The record's `claudeAccountCopies` are the copies `copy_lo..copy_hi` of one flat list in `Object.values` order.
#![allow(dead_code)]

use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine {
    Claude,
    Codex,
}

pub struct Rec {
    pub id: String,
    pub enabled: bool,
    pub global: bool,
    /// engines.claude.destPath when the record has a Claude copy.
    pub claude: Option<String>,
    /// engines.codex is present.
    pub codex: bool,
    pub project: Option<String>,
    pub in_run: bool,
    pub folder: String,
    pub claude_key: Option<String>,
    pub codex_path: Option<String>,
    pub copy_lo: usize,
    pub copy_hi: usize,
}

pub struct Copy {
    pub account: String,
    pub dest: String,
}

pub struct Keys {
    pub claude: Vec<String>,
    pub codex: Vec<String>,
}

pub struct Target {
    pub dest: String,
    pub root: String,
    pub folder: String,
}

/// LMAP-CW acctname (hand/acctname.rs), copied unchanged: `/^acc_[a-f\d]{16}$/.test(value)`.
fn is_hex_lower(c: u8) -> bool { (c >= 48 && c <= 57) || (c >= 97 && c <= 102) }

pub fn valid_account_id(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 20 {
        return false;
    }
    if b[0] != 97 || b[1] != 99 || b[2] != 99 || b[3] != 95 {
        return false;
    }
    let mut k = 4;
    while k < 20 {
        if !is_hex_lower(b[k]) {
            return false;
        }
        k += 1;
    }
    true
}

/// `record.claudeAccountCopies?.[account]`: index of the copy in the record's range, if any.
fn copy_of(r: &Rec, copies: &[Copy], account: &str) -> Option<usize> {
    let hi = if r.copy_hi < copies.len() { r.copy_hi } else { copies.len() };
    let mut c = r.copy_lo;
    while c < hi {
        if copies[c].account == account {
            return Some(c);
        }
        c += 1;
    }
    None
}

/// The run account's copy of a global record when the account id is valid (`global && accountId && validAccountId`).
fn account_copy(r: &Rec, copies: &[Copy], account: Option<&str>) -> Option<usize> {
    if !r.global {
        return None;
    }
    match account {
        Some(a) if !a.is_empty() && valid_account_id(a) => copy_of(r, copies, a),
        _ => None,
    }
}

/// `pendingGlobalAccountCopies`: global records with a Claude copy, no copy for `account` and no handled
/// `id|account` key (the module set is the host's `handled` list). Returns the record ids in record order.
pub fn pending_copies(records: &[Rec], copies: &[Copy], account: &str, handled: &[String]) -> Vec<String> {
    let mut seen: HashSet<&str> = HashSet::with_capacity(handled.len());
    for h in handled {
        seen.insert(h.as_str());
    }
    let mut out = Vec::new();
    let mut key = String::new();
    for r in records {
        let has_claude = r.claude.is_some();
        if r.global && has_claude && copy_of(r, copies, account).is_none() {
            key.truncate(0);
            key.push_str(&r.id);
            key.push_str("|");
            key.push_str(account);
            if !seen.contains(key.as_str()) {
                out.push(r.id.clone());
            }
        }
    }
    out
}

/// End of node posix `dirname(p[..n])` as a prefix of `p`, or None for ".".
fn dir_end(p: &[u8], n: usize) -> Option<usize> {
    if n == 0 {
        return None;
    }
    let root = p[0] == 47;
    let mut matched = true;
    let mut end = 0;
    let mut i = n - 1;
    while i >= 1 {
        if p[i] == 47 {
            if !matched {
                end = i;
                break;
            }
        } else {
            matched = false;
        }
        i -= 1;
    }
    if end == 0 {
        return if root { Some(1) } else { None };
    }
    if root && end == 1 {
        return Some(2);
    }
    Some(end)
}

/// `dirname(dirname(dest))` (node posix rules, a byte walk; "." when a step has no directory part).
fn grand_dir(dest: &str) -> String {
    let p = dest.as_bytes();
    let e = match dir_end(p, p.len()) {
        None => return String::from("."),
        Some(e) => e,
    };
    match dir_end(p, e) {
        None => String::from("."),
        Some(f) => String::from(&dest[..f]),
    }
}

/// One target.
fn push_target(out: &mut Vec<Target>, dest: &str, global: bool, project: &str, folder: &str) {
    if global {
        out.push(Target { dest: String::from(dest), root: grand_dir(dest), folder: String::from(folder) });
    } else {
        out.push(Target { dest: String::from(dest), root: String::from(project), folder: String::from(folder) });
    }
}

/// `claudeNameTargets`: copy spots of disabled Claude records in scope. `scoped` is `scope !== undefined`, `account`
/// is `scope.accountId`, a record's `in_run` already folds `scope.runDir === undefined` to false.
pub fn name_targets(records: &[Rec], copies: &[Copy], scoped: bool, account: Option<&str>) -> Vec<Target> {
    let mut out = Vec::new();
    for r in records {
        let has_project = r.project.is_some();
        let keep = !r.enabled && (r.global || (has_project && (!scoped || r.in_run)));
        if keep {
            if let Some(dest) = &r.claude {
                match &r.project {
                    Some(p) => push_target(&mut out, dest, r.global, p, &r.folder),
                    None => push_target(&mut out, dest, r.global, "", &r.folder),
                }
                if r.global {
                    if scoped {
                        if let Some(c) = account_copy(r, copies, account) {
                            push_target(&mut out, &copies[c].dest, true, "", &r.folder);
                        }
                    } else {
                        let hi = if r.copy_hi > copies.len() { copies.len() } else { r.copy_hi };
                        let mut c = r.copy_lo;
                        while c < hi {
                            push_target(&mut out, &copies[c].dest, true, "", &r.folder);
                            c += 1;
                        }
                    }
                }
            }
        }
    }
    out
}

/// Push an owned copy of a borrowed text (the same helper as the Pruv port, LMAPFA-G1).
fn push_text(list: &mut Vec<String>, s: &str) {
    list.push(String::from(s));
}

/// Push the current name read for `dest` unless empty or already in the list (`claude.includes` stays linear).
fn push_name(claude: &mut Vec<String>, names: &HashMap<&str, usize>, name_key: &[String], dest: &str) {
    if let Some(&k) = names.get(dest) {
        if k < name_key.len() && !name_key[k].is_empty() {
            let mut found = false;
            let mut j = 0;
            while j < claude.len() {
                if claude[j] == name_key[k] {
                    found = true;
                    break;
                }
                j += 1;
            }
            if !found {
                push_text(claude, &name_key[k]);
            }
        }
    }
}

/// `customSkillDisableKeys`. `run_set` is `runProjectPath !== undefined`; the names map is the pairs
/// `name_dest[k] -> name_key[k]` (a later pair wins, as `Map.set`); `account` is `basename(options.claudeHome)`.
pub fn disable_keys(
    records: &[Rec],
    copies: &[Copy],
    name_dest: &[String],
    name_key: &[String],
    run_set: bool,
    engine: Option<Engine>,
    account: Option<&str>,
) -> Keys {
    let mut names: HashMap<&str, usize> = HashMap::with_capacity(name_dest.len());
    let n = if name_key.len() < name_dest.len() { name_key.len() } else { name_dest.len() };
    let mut k = 0;
    while k < n {
        names.insert(name_dest[k].as_str(), k);
        k += 1;
    }
    let mut want_claude = true;
    let mut want_codex = true;
    if let Some(e) = engine {
        if e == Engine::Codex { want_claude = false; }
        if e == Engine::Claude { want_codex = false; }
    }
    let mut claude = Vec::new();
    let mut codex = Vec::new();
    for r in records {
        let has_project = r.project.is_some();
        let keep = !r.enabled && (r.global || (run_set && has_project && r.in_run));
        if keep {
            if want_claude {
                if let Some(dest) = &r.claude {
                    if let Some(key) = &r.claude_key {
                        if !key.is_empty() {
                            claude.push(key.clone());
                        }
                    }
                    push_name(&mut claude, &names, name_key, dest);
                    if let Some(c) = account_copy(r, copies, account) {
                        push_name(&mut claude, &names, name_key, &copies[c].dest);
                    }
                }
            }
            if want_codex && r.codex {
                if let Some(p) = &r.codex_path {
                    if !p.is_empty() {
                        codex.push(p.clone());
                    }
                }
            }
        }
    }
    Keys { claude, codex }
}
