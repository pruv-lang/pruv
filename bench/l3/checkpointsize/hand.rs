use std::collections::{HashMap, HashSet};

pub const MAX_FILE_BYTES: i64 = 20 * 1024 * 1024;
pub const CROSS_EDIT_LIMIT: i64 = 50;
pub const LARGE_FOLDER_RECHECK_MS: i64 = 30 * 60000;
const KEY_MAX: i64 = 256;
pub const NOTICE_MAX: i64 = 2048;

pub struct State {
    pub large_at: HashMap<String, i64>,
    pub folders: Vec<String>,
    pub noticed: HashSet<String>,
    pub sessions: Vec<String>,
    pub probing: HashMap<String, i64>,
}

pub fn new_state() -> State {
    State {
        large_at: HashMap::new(),
        folders: Vec::new(),
        noticed: HashSet::new(),
        sessions: Vec::new(),
        probing: HashMap::new(),
    }
}

pub fn is_large_folder(s: &mut State, key: &str, now: i64) -> bool {
    match s.large_at.get(key).copied() {
        None => return false,
        Some(at) if at > now - LARGE_FOLDER_RECHECK_MS => return true,
        _ => {}
    }
    s.large_at.remove(key);
    let mut i: usize = 0;
    while i < s.folders.len() {
        if s.folders[i] == key {
            s.folders.remove(i);
            break;
        }
        i += 1;
    }
    false
}

pub fn note_large_folder(s: &mut State, key: &str, reason: &Option<String>, now: i64) -> bool {
    match reason.as_deref() {
        Some("wireWork.checkpoint.tooManyFiles" | "wireWork.checkpoint.totalTooBig") => {}
        _ => return false,
    }
    if let Some(at) = s.large_at.get_mut(key) {
        *at = now;
        return true;
    }
    if s.folders.len() as i64 >= KEY_MAX {
        let oldest = s.folders.remove(0);
        s.large_at.remove(&oldest);
    }
    s.folders.push(key.to_owned());
    s.large_at.insert(key.to_owned(), now);
    true
}

pub fn pending_probe(s: &State, key: &str) -> Option<i64> {
    s.probing.get(key).copied()
}

pub fn begin_probe(s: &mut State, key: &str, id: i64) -> bool {
    if s.probing.contains_key(key) {
        return false;
    }
    s.probing.insert(key.to_owned(), id);
    true
}

pub fn done_probe(s: &mut State, key: &str, mine: bool) {
    if mine {
        s.probing.remove(key);
    }
}

pub fn take_large_notice(s: &mut State, session: &str, shown_before: bool) -> Option<String> {
    if s.noticed.contains(session) {
        return None;
    }
    if s.sessions.len() as i64 >= NOTICE_MAX {
        let oldest = s.sessions.remove(0);
        s.noticed.remove(&oldest);
    }
    s.noticed.insert(session.to_owned());
    s.sessions.push(session.to_owned());
    if shown_before {
        return None;
    }
    Some("wireWork.checkpoint.largeFolder".to_owned())
}
