// LMAP-US hand Rust: Lair src/backend/git-changes.ts (f332d96f1) porcelain v2 status entries, list cut / picks, commit outside check,
// push / fetch remote picks, badge line, remote branch names, rename pairs, index / head / attribute reads, read kind.
// Idiomatic shape: enums, Option, usize, Vec<Struct>, sort_by. `path.slice(folderRel.length + 1)` is a byte slice (host contract:
// every path under a folder starts with `folderRel/`). Counts above 10^15 saturate (KD-3). Malformed status records are skipped (Lair throws).

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Group { Staged, Unstaged }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Added, Deleted, Modified, Conflict }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark { Untracked, Added, Deleted, Modified, Renamed, Conflict }

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub path: String, pub rel: String, pub group: Group, pub kind: Kind, pub mark: Mark, pub untracked: bool, pub submodule: bool,
    pub old_path: Option<String>, pub old_rel: Option<String>, pub stamp: Option<String>,
}
pub struct Track { pub upstream: Option<String>, pub ahead: Option<u64>, pub behind: Option<u64> }
pub struct Listing { pub entries: Vec<Entry>, pub track: Track }
pub struct Glance { pub branch: Option<String>, pub changed: usize }
pub struct Cut { pub shown: usize, pub dropped: usize }
pub struct Pick { pub index: usize, pub count: bool, pub stamp: bool }
pub struct Outside { pub count: usize, pub first: Vec<String> }
pub enum Chosen { Remote(String), NoRemote, Ambiguous }
pub struct Badge {
    pub has_counts: bool, pub ahead: usize, pub behind: usize, pub has_unpushed: bool, pub unpushed: usize,
    pub ask_host: bool, pub host_branch: String, pub has_host_push: bool, pub host_push: String,
}
pub struct RemoteRef { pub name: String, pub oid: String, pub symref: String }
pub struct RemoteBranch { pub name: String, pub remote: String, pub oid: String }
pub struct Pair { pub new_path: String, pub old_path: String }
pub struct IndexEntry { pub mode: String, pub sha: String, pub stage: usize }
pub struct Head { pub found: bool, pub mode: String, pub sha: String }
pub struct Attrs { pub blocked: bool, pub binary: bool }

const CAP: u64 = 1_000_000_000_000_000;

// ---- copied unchanged from bench/l3/gitfail (line_term, head_of, head_name, glance_branch) ----
// a JS line terminator (`.` does not match it) at t[i]
fn line_term(t: &[u8], i: usize) -> bool {
    t[i] == b'\n' || t[i] == b'\r' || (i + 3 <= t.len() && t[i] == 0xE2 && t[i + 1] == 0x80 && (t[i + 2] == 0xA8 || t[i + 2] == 0xA9))
}

// /^# branch\.head (.+)$/ on the NUL record t[a..b]: true when it matches (the head is t[a + 14..b])
fn head_of(t: &[u8], a: usize, b: usize) -> bool {
    if b - a <= 14 || &t[a..a + 14] != b"# branch.head " {
        return false;
    }
    let mut i = a + 14;
    while i < b {
        if line_term(t, i) { return false; }
        i += 1;
    }
    true
}

// the head name raw[h..b], None for `(detached)`
fn head_name(raw: &str, h: usize, b: usize) -> Option<String> {
    if &raw[h..b] == "(detached)" {
        return None;
    }
    Some(raw[h..b].to_string())
}

pub fn glance_branch(raw: &str) -> Option<String> {
    let t = raw.as_bytes();
    let mut a = 0;
    let mut i = 0;
    while i < t.len() {
        if t[i] == 0 {
            if head_of(t, a, i) {
                return head_name(raw, a + 14, i);
            }
            a = i + 1;
        }
        i += 1;
    }
    if head_of(t, a, t.len()) {
        return head_name(raw, a + 14, t.len());
    }
    None
}


fn is_digit(b: u8) -> bool { b >= b'0' && b <= b'9' }

// split_fields as in bench/l3/gitfail (copied unchanged)
fn split_fields(line: &str, count: usize) -> Vec<&str> {
    let t = line.as_bytes();
    let mut fields = Vec::new();
    let mut start = 0;
    let mut k = 1;
    while k < count {
        let mut at = start;
        while at < t.len() && t[at] != b' ' { at += 1; }
        if at == t.len() { break; }
        fields.push(&line[start..at]);
        start = at + 1;
        k += 1;
    }
    fields.push(&line[start..]);
    fields
}

fn digits_value(t: &[u8]) -> u64 {
    let mut v: u64 = 0;
    for &b in t {
        if v < CAP { v = v * 10 + (b - b'0') as u64; }
    }
    if v > CAP { CAP } else { v }
}

// `.+` of a JS regex without the s flag: non-empty and no line terminator (LF, CR, U+2028, U+2029).
fn dot_plus(t: &[u8]) -> bool {
    if t.is_empty() { return false; }
    let mut i = 0;
    while i < t.len() {
        let c = t[i];
        if c == 10 || c == 13 { return false; }
        if c == 0xe2 && i + 2 < t.len() && t[i + 1] == 0x80 && (t[i + 2] == 0xa8 || t[i + 2] == 0xa9) { return false; }
        i += 1;
    }
    true
}

// `# branch.ab +N -M` exactly
fn branch_counts(t: &[u8]) -> Option<(u64, u64)> {
    let head = b"# branch.ab +";
    if t.len() < head.len() + 4 || &t[..head.len()] != head { return None; }
    let mut i = head.len();
    let a0 = i;
    while i < t.len() && is_digit(t[i]) { i += 1; }
    if i == a0 || i + 2 >= t.len() || t[i] != b' ' || t[i + 1] != b'-' { return None; }
    let a1 = i;
    i += 2;
    let b0 = i;
    while i < t.len() && is_digit(t[i]) { i += 1; }
    if i == b0 || i != t.len() { return None; }
    Some((digits_value(&t[a0..a1]), digits_value(&t[b0..i])))
}

fn rel_of(path: &str, folder_rel: &str) -> String {
    let n = folder_rel.len();
    if n == 0 { return path.to_string(); }
    // off-contract paths (not under `folder/`) give "" (KD-5)
    if path.len() > n && path.as_bytes()[..n] == *folder_rel.as_bytes() && path.as_bytes()[n] == b'/' { path[n + 1..].to_string() } else { String::new() }
}

fn kind_of(c: u8) -> Kind { if c == b'A' { Kind::Added } else if c == b'D' { Kind::Deleted } else { Kind::Modified } }
fn mark_of(kind: Kind) -> Mark {
    match kind { Kind::Conflict => Mark::Conflict, Kind::Added => Mark::Added, Kind::Deleted => Mark::Deleted, Kind::Modified => Mark::Modified }
}

fn make(path: &str, folder_rel: &str, group: Group, kind: Kind, mark: Mark, submodule: bool) -> Entry {
    Entry { path: path.to_string(), rel: rel_of(path, folder_rel), group, kind, mark, untracked: false, submodule, old_path: None, old_rel: None, stamp: None }
}

pub fn status_entries(raw: &str, folder_rel: &str) -> Listing {
    let records: Vec<&str> = raw.split('\0').collect();
    let mut entries: Vec<Entry> = Vec::new();
    let mut track = Track { upstream: None, ahead: None, behind: None };
    let mut i = 0;
    while i < records.len() {
        let record = records[i];
        i += 1;
        if record.is_empty() { continue; }
        let t = record.as_bytes();
        if record.starts_with("# ") {
            if record.starts_with("# branch.upstream ") && dot_plus(&t[18..]) { track.upstream = Some(record[18..].to_string()); }
            if let Some((a, b)) = branch_counts(t) { track.ahead = Some(a); track.behind = Some(b); }
            continue;
        }
        if record.starts_with("? ") {
            let path = &record[2..];
            let mut e = make(path, folder_rel, Group::Unstaged, Kind::Added, Mark::Untracked, false);
            e.untracked = true;
            entries.push(e);
        } else if record.starts_with("1 ") {
            let f = split_fields(record, 9);
            if f.len() < 9 || f[1].len() < 2 { continue; }
            let xy = f[1].as_bytes();
            let sub = f[2].starts_with('S');
            if xy[0] != b'.' {
                let kind = kind_of(xy[0]);
                let mut e = make(f[8], folder_rel, Group::Staged, kind, mark_of(kind), sub);
                e.stamp = Some(f[7].to_string());
                entries.push(e);
            }
            if xy[1] != b'.' {
                let kind = kind_of(xy[1]);
                entries.push(make(f[8], folder_rel, Group::Unstaged, kind, mark_of(kind), sub));
            }
        } else if record.starts_with("2 ") {
            let f = split_fields(record, 10);
            // the old path is the next record, consumed whether or not it is empty
            let old_path = if i < records.len() { let r = records[i]; i += 1; r } else { "" };
            if f.len() < 10 || f[1].len() < 2 { continue; }
            let xy = f[1].as_bytes();
            let sub = f[2].starts_with('S');
            let renamed = f[8].starts_with('R') && !old_path.is_empty();
            if xy[0] != b'.' {
                let kind = if xy[0] == b'C' { Kind::Added } else { kind_of(xy[0]) };
                let mark = if renamed && xy[0] == b'R' { Mark::Renamed } else { mark_of(kind) };
                let mut e = make(f[9], folder_rel, Group::Staged, kind, mark, sub);
                if renamed { e.old_path = Some(old_path.to_string()); e.old_rel = Some(rel_of(old_path, folder_rel)); }
                e.stamp = Some(f[7].to_string());
                entries.push(e);
            }
            if xy[1] != b'.' {
                let kind = kind_of(xy[1]);
                let mark = if renamed && xy[1] == b'R' { Mark::Renamed } else { mark_of(kind) };
                entries.push(make(f[9], folder_rel, Group::Unstaged, kind, mark, sub));
            }
        } else if record.starts_with("u ") {
            let f = split_fields(record, 11);
            if f.len() < 11 { continue; }
            entries.push(make(f[10], folder_rel, Group::Unstaged, Kind::Conflict, Mark::Conflict, false));
        }
    }
    Listing { entries, track }
}


pub fn glance(raw: &str, folder_rel: &str) -> Glance {
    let listing = status_entries(raw, folder_rel);
    let mut paths: Vec<&str> = listing.entries.iter().map(|e| e.path.as_str()).collect();
    paths.sort();
    paths.dedup();
    Glance { branch: glance_branch(raw), changed: paths.len() }
}

pub fn cut_list(total: usize, limit: usize) -> Cut {
    if total > limit { Cut { shown: limit, dropped: total - limit } } else { Cut { shown: total, dropped: 0 } }
}

// Per shown entry: untracked non-directory entries are line-counted (first 200), unstaged non-conflict non-directory entries get a stamp.
pub fn list_picks(entries: &[Entry], limit: usize) -> Vec<Pick> {
    let shown = if entries.len() > limit { limit } else { entries.len() };
    let mut out = Vec::with_capacity(shown);
    let mut counted = 0;
    for (index, e) in entries[..shown].iter().enumerate() {
        let dir = e.path.ends_with('/');
        let mut count = false;
        if e.untracked && !dir && counted < 200 { count = true; counted += 1; }
        let stamp = e.group == Group::Unstaged && e.kind != Kind::Conflict && !dir;
        out.push(Pick { index, count, stamp });
    }
    out
}

fn js_space(b: u8) -> bool { b == b' ' || (b >= 9 && b <= 13) }

fn trimmed(s: &str) -> &str {
    let t = s.as_bytes();
    let mut a = 0;
    let mut b = t.len();
    while a < b && js_space(t[a]) { a += 1; }
    while b > a && js_space(t[b - 1]) { b -= 1; }
    &s[a..b]
}

// `git remote` output: lines, trimmed, non-empty (KD-4: only ASCII white space is trimmed)
pub fn remote_names(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in raw.split('\n') {
        let name = trimmed(line);
        if !name.is_empty() { out.push(name.to_string()); }
    }
    out
}

pub fn outside_staged(paths: &[String], folder_rel: &str) -> Outside {
    let mut count = 0;
    let mut first = Vec::new();
    if !folder_rel.is_empty() {
        for p in paths {
            let inside = p == folder_rel || (p.len() > folder_rel.len() && p.starts_with(folder_rel) && p.as_bytes()[folder_rel.len()] == b'/');
            if !inside {
                count += 1;
                if first.len() < 5 { first.push(p.clone()); }
            }
        }
    }
    Outside { count, first }
}

pub fn upstream_remote(configured: &str, upstream: &str) -> String {
    let c = trimmed(configured);
    if !c.is_empty() { return c.to_string(); }
    let u = trimmed(upstream);
    match u.find('/') { Some(at) => u[..at].to_string(), None => u.to_string() }
}

pub fn push_remote(remotes: &[String]) -> Chosen {
    if remotes.is_empty() { return Chosen::NoRemote; }
    if remotes.len() == 1 { return Chosen::Remote(remotes[0].clone()); }
    for r in remotes { if r == "origin" { return Chosen::Remote(r.clone()); } }
    Chosen::Ambiguous
}

pub fn fetch_targets(upstream: &Option<String>, push: &Option<String>, names: &[String]) -> Vec<String> {
    let mut targets: Vec<String> = Vec::new();
    if let Some(u) = upstream { if u != "." { targets.push(u.to_string()); } }
    if let Some(p) = push { if !p.is_empty() && !targets.iter().any(|t| t == p) { targets.push(p.to_string()); } }
    if targets.is_empty() && names.len() == 1 { targets.push(names[0].clone()); }
    let mut usable = Vec::new();
    for t in targets { if !t.starts_with('-') { usable.push(t); } }
    usable
}

// /ahead (\d+)/ or /behind (\d+)/ first match, 0 when absent
fn count_after(t: &[u8], word: &[u8]) -> u64 {
    let mut i = 0;
    while i + word.len() < t.len() {
        if &t[i..i + word.len()] == word && is_digit(t[i + word.len()]) {
            let a = i + word.len();
            let mut j = a;
            while j < t.len() && is_digit(t[j]) { j += 1; }
            return digits_value(&t[a..j]);
        }
        i += 1;
    }
    0
}

pub fn badge_line(raw: &str) -> Option<Badge> {
    for line in raw.split('\n') {
        let f: Vec<&str> = line.split('\0').collect();
        if f[0] != "*" { continue; }
        let at = |k: usize| if k < f.len() { f[k] } else { "" };
        let (r, upstream, track, push, push_track) = (at(1), at(2), at(3), at(4), at(5));
        let mut badge = Badge { has_counts: false, ahead: 0, behind: 0, has_unpushed: false, unpushed: 0, ask_host: false,
            host_branch: String::new(), has_host_push: false, host_push: String::new() };
        if !upstream.is_empty() && track != "gone" {
            badge.has_counts = true;
            badge.ahead = count_after(track.as_bytes(), b"ahead ") as usize;
            badge.behind = count_after(track.as_bytes(), b"behind ") as usize;
        }
        if push.starts_with("refs/remotes/") && push_track != "gone" {
            badge.has_unpushed = true;
            badge.unpushed = count_after(push_track.as_bytes(), b"ahead ") as usize;
        } else {
            badge.ask_host = true;
            badge.host_branch = r.strip_prefix("refs/heads/").unwrap_or(r).to_string();
            if !push.is_empty() && push_track != "gone" { badge.has_host_push = true; badge.host_push = push.to_string(); }
        }
        return Some(badge);
    }
    None
}

// UTF-16 length of a text (hand: count from UTF-8 lead bytes)
fn units(s: &str) -> usize {
    let mut n = 0;
    for &b in s.as_bytes() {
        if b >= 240 { n += 2; } else if b < 128 || b >= 192 { n += 1; }
    }
    n
}

pub fn remote_branches(refs: &[RemoteRef], names: &[String]) -> Vec<RemoteBranch> {
    let mut longest: Vec<&String> = names.iter().collect();
    longest.sort_by(|a, b| units(b).cmp(&units(a)));
    let mut out: Vec<RemoteBranch> = Vec::new();
    for item in refs {
        if !item.symref.is_empty() { continue; }
        let name = item.name.strip_prefix("refs/remotes/").unwrap_or(&item.name);
        let mut remote: Option<&str> = None;
        for c in &longest {
            if name.len() > c.len() && name.starts_with(c.as_str()) && name.as_bytes()[c.len()] == b'/' { remote = Some(c.as_str()); break; }
        }
        let remote = match remote { Some(r) => r.to_string(), None => match name.find('/') { Some(at) => name[..at].to_string(), None => String::new() } };
        out.push(RemoteBranch { name: name.to_string(), remote, oid: item.oid.clone() });
    }
    out.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    out.truncate(2000);
    out
}

// `R<digits>` or (with copy) `C<digits>`
fn status_word(t: &[u8], copy: bool) -> bool {
    if t.is_empty() || !(t[0] == b'R' || (copy && t[0] == b'C')) { return false; }
    t[1..].iter().all(|&b| is_digit(b))
}

pub fn rename_pairs(raw: &str) -> Vec<Pair> {
    let records: Vec<&str> = raw.split('\0').collect();
    let mut pairs: Vec<Pair> = Vec::new();
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut i = 0;
    while i < records.len() {
        if i + 2 < records.len() {
            let (old_path, new_path) = (records[i + 1], records[i + 2]);
            if status_word(records[i].as_bytes(), false) && !seen.contains(new_path) {
                seen.insert(new_path);
                pairs.push(Pair { new_path: new_path.to_string(), old_path: old_path.to_string() });
            }
        }
        if status_word(records[i].as_bytes(), true) { i += 3; } else { i += 2; }
    }
    pairs
}

fn is_hex(b: u8) -> bool { is_digit(b) || (b >= b'a' && b <= b'f') }

pub fn index_entries(raw: &str, path: &str) -> Vec<IndexEntry> {
    let mut out = Vec::new();
    for record in raw.split('\0') {
        let t = record.as_bytes();
        // ^(\d{6}) ([0-9a-f]{40,64}) (\d)\t(.*)$
        if t.len() < 6 + 1 + 40 + 1 + 1 + 1 || !t[..6].iter().all(|&b| is_digit(b)) || t[6] != b' ' { continue; }
        let mut j = 7;
        while j < t.len() && j < 7 + 64 && is_hex(t[j]) { j += 1; }
        let n = j - 7;
        if n < 40 || j + 3 > t.len() || t[j] != b' ' || !is_digit(t[j + 1]) || t[j + 2] != b'\t' { continue; }
        if &record[j + 3..] != path { continue; }
        out.push(IndexEntry { mode: record[..6].to_string(), sha: record[7..j].to_string(), stage: (t[j + 1] - b'0') as usize });
    }
    out
}

pub fn head_entry(raw: &str, path: &str) -> Head {
    for record in raw.split('\0') {
        let t = record.as_bytes();
        // ^(\d{6}) (\w+) ([0-9a-f]{40,64})\t(.*)$
        if t.len() < 6 + 1 + 1 + 1 + 40 + 1 || !t[..6].iter().all(|&b| is_digit(b)) || t[6] != b' ' { continue; }
        let mut j = 7;
        while j < t.len() && (is_digit(t[j]) || (t[j] >= b'a' && t[j] <= b'z') || (t[j] >= b'A' && t[j] <= b'Z') || t[j] == b'_') { j += 1; }
        if j == 7 || j >= t.len() || t[j] != b' ' { continue; }
        let a = j + 1;
        let mut k = a;
        while k < t.len() && k < a + 64 && is_hex(t[k]) { k += 1; }
        if k - a < 40 || k >= t.len() || t[k] != b'\t' { continue; }
        if &record[k + 1..] != path { continue; }
        return Head { found: true, mode: record[..6].to_string(), sha: record[a..k].to_string() };
    }
    Head { found: false, mode: String::new(), sha: String::new() }
}

pub fn attributes(raw: &str) -> Attrs {
    let parts: Vec<&str> = raw.split('\0').collect();
    let mut filter = "";
    let mut ident = "";
    let mut encoding = "";
    let mut diff: Option<&str> = None;
    let mut i = 0;
    while i + 2 < parts.len() {
        let value = parts[i + 2];
        match parts[i + 1] {
            "filter" => filter = value,
            "ident" => ident = value,
            "working-tree-encoding" => encoding = value,
            "diff" => diff = Some(value),
            _ => {}
        }
        i += 3;
    }
    let set = |v: &str| !v.is_empty() && v != "unspecified" && v != "unset";
    Attrs { blocked: set(filter) || set(ident) || set(encoding), binary: diff == Some("unset") }
}

pub fn read_kind(index: &[IndexEntry], unstaged: bool, work_exists: bool, has_head: bool) -> Kind {
    let mut conflict = false;
    let mut stage0 = false;
    for e in index { if e.stage != 0 { conflict = true; } else { stage0 = true; } }
    if conflict { return Kind::Conflict; }
    if unstaged {
        if !stage0 { Kind::Added } else if !work_exists { Kind::Deleted } else { Kind::Modified }
    } else if !has_head { Kind::Added } else if !stage0 { Kind::Deleted } else { Kind::Modified }
}
