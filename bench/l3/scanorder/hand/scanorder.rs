use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScanState { Running, Paused, Done, Cancelled, Gone }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase { Idle, Starting, Live, Error }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StatusKind { Starting, Running, Paused, Done, Cancelled, Gone, Empty, Error }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Follow { Stop, FullPage, Running, Paused, Idle }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Other { Normal, Temporary, Missing, Automated, Unknown }

pub fn follow(state: ScanState, more: bool) -> Follow {
    if state == ScanState::Gone { return Follow::Stop; }
    if more { return Follow::FullPage; }
    if state == ScanState::Running { return Follow::Running; }
    if state == ScanState::Paused { return Follow::Paused; }
    Follow::Idle
}

pub fn status_kind(phase: Phase, has_state: bool, state: ScanState, pending_more: bool, rows: usize) -> StatusKind {
    if phase == Phase::Error { return StatusKind::Error; }
    if phase == Phase::Starting || !has_state { return StatusKind::Starting; }
    if state == ScanState::Done && !pending_more && rows == 0 { return StatusKind::Empty; }
    if state == ScanState::Running { return StatusKind::Running; }
    if state == ScanState::Paused { return StatusKind::Paused; }
    if state == ScanState::Done { return StatusKind::Done; }
    if state == ScanState::Cancelled { return StatusKind::Cancelled; }
    StatusKind::Gone
}

pub fn selectable(other: Other, lair_count: usize, total: usize, engines: usize, uninstalled: usize) -> bool {
    if lair_count > 0 && lair_count >= total { return false; }
    if other != Other::Normal && other != Other::Automated { return false; }
    if engines > 0 && uninstalled == engines { return false; }
    true
}

/// Counts above 2^40 are clamped so the sum stays in range (host counts are far below it).
pub fn total_of(counts: &[u64]) -> u64 {
    let mut sum: u64 = 0;
    let mut i: usize = 0;
    while i < counts.len() {
        sum += counts[i].min(1 << 40);
        i += 1;
    }
    sum
}

/// Row a sorts strictly before row b: newest first (a missing stamp is oldest), then id ascending by bytes.
fn row_before(ids: &[String], ts: &[i64], has_ts: &[bool], a: usize, b: usize) -> bool {
    if has_ts[a] != has_ts[b] { return has_ts[a]; }
    if has_ts[a] && ts[a] != ts[b] { return ts[a] > ts[b]; }
    ids[a].as_bytes() < ids[b].as_bytes()
}

fn key_count(repo_keys: &[String], has_repo: &[bool], other: &[bool], key: &str) -> usize {
    let mut count: usize = 0;
    let mut i: usize = 0;
    while i < repo_keys.len() {
        if !other[i] && has_repo[i] && repo_keys[i] == key { count += 1; }
        i += 1;
    }
    count
}

/// Children of repo group `key` in row order; empty when fewer than two main rows share the key.
pub fn group_children(ids: &[String], repo_keys: &[String], has_repo: &[bool], other: &[bool], ts: &[i64],
                      has_ts: &[bool], key: &str) -> Vec<i64> {
    let n = ids.len();
    let mut out: Vec<i64> = Vec::new();
    if key_count(repo_keys, has_repo, other, key) < 2 { return out; }
    out.reserve(n);
    let mut i: usize = 0;
    while i < n {
        if !other[i] && has_repo[i] && repo_keys[i] == key {
            out.push(i as i64);
            let mut at: usize = out.len() - 1;
            while at > 0 {
                let previous = out[at - 1];
                if !row_before(ids, ts, has_ts, i, previous as usize) { break; }
                out[at] = previous;
                out[at - 1] = i as i64;
                at -= 1;
            }
        }
        i += 1;
    }
    out
}

/// The `other` rows in display order.
pub fn others_order(ids: &[String], other: &[bool], ts: &[i64], has_ts: &[bool]) -> Vec<i64> {
    let n = ids.len();
    let mut out: Vec<i64> = Vec::new();
    out.reserve(n);
    let mut i: usize = 0;
    while i < n {
        if other[i] {
            out.push(i as i64);
            let mut at: usize = out.len() - 1;
            while at > 0 {
                let previous = out[at - 1];
                if !row_before(ids, ts, has_ts, i, previous as usize) { break; }
                out[at] = previous;
                out[at - 1] = i as i64;
                at -= 1;
            }
        }
        i += 1;
    }
    out
}

/// str_cmp("g:" + key, id) without building the group id.
fn group_cmp(key: &str, id: &str) -> i64 {
    let id = id.as_bytes();
    if id.is_empty() { return 1; }
    if id[0] != 103 { return if 103 < id[0] { -1 } else { 1 }; }
    if id.len() == 1 { return 1; }
    if id[1] != 58 { return if 58 < id[1] { -1 } else { 1 }; }
    match key.as_bytes().cmp(&id[2..]) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

fn item_before(ids: &[String], repo_keys: &[String], ts: &[i64], has_ts: &[bool], rows: &[i64],
               is_group: &[bool], a: usize, b: usize) -> bool {
    let ra = rows[a] as usize;
    let rb = rows[b] as usize;
    if has_ts[ra] != has_ts[rb] { return has_ts[ra]; }
    if has_ts[ra] && ts[ra] != ts[rb] { return ts[ra] > ts[rb]; }
    let ga = is_group[a];
    let gb = is_group[b];
    if ga {
        if gb { return repo_keys[ra].as_bytes() < repo_keys[rb].as_bytes(); }
        return group_cmp(&repo_keys[ra], &ids[rb]) < 0;
    }
    if gb { return group_cmp(&repo_keys[rb], &ids[ra]) > 0; }
    ids[ra].as_bytes() < ids[rb].as_bytes()
}

/// Top-level list order as head row indices: a lone main row is its own head; a repo shared by two or more main rows
/// is one group item headed by its newest child (see group_children). `other` rows are left to others_order.
pub fn top_order(ids: &[String], repo_keys: &[String], has_repo: &[bool], other: &[bool], ts: &[i64],
                 has_ts: &[bool]) -> Vec<i64> {
    let n = ids.len();
    let mut index: HashMap<&str, i64> = HashMap::new();
    let mut count: Vec<i64> = Vec::new();
    let mut head: Vec<i64> = Vec::new();
    let mut i: usize = 0;
    while i < n {
        if !other[i] && has_repo[i] {
            match index.get(repo_keys[i].as_str()) {
                Some(&found) => {
                    let at = head[found as usize];
                    if row_before(ids, ts, has_ts, i, at as usize) {
                        head[found as usize] = i as i64;
                    }
                    let bumped = count[found as usize] + 1;
                    count[found as usize] = bumped;
                }
                None => {
                    let slot = count.len() as i64;
                    index.insert(&repo_keys[i], slot);
                    count.push(1);
                    head.push(i as i64);
                }
            }
        }
        i += 1;
    }
    let mut rows: Vec<i64> = Vec::new();
    let mut is_group: Vec<bool> = Vec::new();
    i = 0;
    while i < n {
        if !other[i] {
            let mut grouped = false;
            if has_repo[i] {
                match index.get(repo_keys[i].as_str()) {
                    Some(&found) => { grouped = count[found as usize] >= 2; }
                    None => { grouped = false; }
                }
            }
            if !grouped {
                rows.push(i as i64);
                is_group.push(false);
            }
        }
        i += 1;
    }
    let slots = count.len();
    let mut s: usize = 0;
    while s < slots {
        if count[s] >= 2 {
            let first = head[s];
            rows.push(first);
            is_group.push(true);
        }
        s += 1;
    }
    let m = rows.len();
    let mut order: Vec<i64> = Vec::new();
    order.reserve(m);
    let mut k: usize = 0;
    while k < m {
        order.push(k as i64);
        let mut at: usize = order.len() - 1;
        while at > 0 {
            let previous = order[at - 1];
            if !item_before(ids, repo_keys, ts, has_ts, &rows, &is_group, k, previous as usize) { break; }
            order[at] = previous;
            order[at - 1] = k as i64;
            at -= 1;
        }
        k += 1;
    }
    let mut heads: Vec<i64> = Vec::new();
    heads.reserve(m);
    k = 0;
    while k < m {
        heads.push(rows[order[k] as usize]);
        k += 1;
    }
    heads
}
