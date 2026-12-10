// LMAP-DJ / LMAP-ACF hand Rust (written first): Lair dc75b4738 src/backend/engine-import/bound.ts, `sessionThreads`,
// `excludedFromBound`, `boundSessionIndex` and `boundThreadIndex`. Sessions are per-field slices (README.md "Entries");
// forks and slots are flat lists cut by cumulative ends. The generator is one loop that builds each
// `engine:thread` key in yield order (origin, forks, cli, slots) and keeps it when not seen yet.
// `bound_thread_keys` is the Set in insertion order, `bound_session_of` the Map's first-wins session index per key.
#![allow(dead_code)]
use std::collections::HashSet;

pub struct Bound {
    keys: Vec<String>,
    at: Vec<i64>,
}

// excludedFromBound: `session.temporary === true || isTemporary(session.id)`
pub fn excluded_from_bound(temporary: bool, host_temporary: bool) -> bool {
    temporary || host_temporary
}

// `slot.split(':', 1)[0]`: the byte index of the first ':' (or the length)
fn colon_at(s: &str) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i] != b':' {
        i += 1;
    }
    i
}

// `${engine}:${thread}`
// (a text over 2^39 bytes cannot reach here from a real host; it gives "" instead of a key, KD-3)
fn key(engine: &str, thread: &str) -> String {
    if engine.len() >= 549755813888 || thread.len() >= 549755813888 {
        return String::new();
    }
    let mut k = String::with_capacity(engine.len() + 1 + thread.len());
    k.push_str(engine);
    k.push(':');
    k.push_str(thread);
    k
}

// the cli key: `session.engine ?? 'codex'` ("" is absent, KD-2)
fn cli_key(engine: &str, cli: &str) -> String {
    if engine.is_empty() {
        return key("codex", cli);
    }
    key(engine, cli)
}

// a slot key: the engine is the slot name up to its first ':'
fn slot_key(slot: &str, thread: &str) -> String {
    let c = colon_at(slot);
    key(&slot[..c], thread)
}

// the keys of all non-excluded sessions, first seen first, and the session index that first bound each
fn walk(temporary: &[i64], host_temporary: &[i64], engine: &[String], origin_engine: &[String], origin_thread: &[String],
        fork_end: &[i64], forks: &[String], cli: &[String], slot_end: &[i64], slot: &[String], slot_thread: &[String])
        -> Bound {
    let mut seen: HashSet<String> = HashSet::new();
    let mut keys: Vec<String> = Vec::new();
    let mut at: Vec<i64> = Vec::new();
    let n = temporary.len();
    let mut fp: usize = 0;
    let mut sp: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let (f0, s0) = (fp, sp);
        fp = fork_end[i] as usize;
        sp = slot_end[i] as usize;
        if !excluded_from_bound(temporary[i] == 1, host_temporary[i] == 1) {
            if !origin_engine[i].is_empty() {
                let ko = key(&origin_engine[i], &origin_thread[i]);
                if !seen.contains(ko.as_str()) {
                    seen.insert(ko.clone());
                    keys.push(ko);
                    at.push(i as i64);
                }
                let mut j = f0;
                while j < fp {
                    let kf = key(&origin_engine[i], &forks[j]);
                    if !seen.contains(kf.as_str()) {
                        seen.insert(kf.clone());
                        keys.push(kf);
                        at.push(i as i64);
                    }
                    j += 1;
                }
            }
            if !cli[i].is_empty() {
                let kc = cli_key(&engine[i], &cli[i]);
                if !seen.contains(kc.as_str()) {
                    seen.insert(kc.clone());
                    keys.push(kc);
                    at.push(i as i64);
                }
            }
            let mut j = s0;
            while j < sp {
                if !slot_thread[j].is_empty() {
                    let ks = slot_key(&slot[j], &slot_thread[j]);
                    if !seen.contains(ks.as_str()) {
                        seen.insert(ks.clone());
                        keys.push(ks);
                        at.push(i as i64);
                    }
                }
                j += 1;
            }
        }
        i += 1;
    }
    Bound { keys, at }
}

// boundThreadIndex: the unique `engine:thread` keys in first-seen order (the host builds the Set)
pub fn bound_thread_keys(temporary: &[i64], host_temporary: &[i64], engine: &[String], origin_engine: &[String],
                         origin_thread: &[String], fork_end: &[i64], forks: &[String], cli: &[String], slot_end: &[i64],
                         slot: &[String], slot_thread: &[String]) -> Vec<String> {
    let b = walk(temporary, host_temporary, engine, origin_engine, origin_thread, fork_end, forks, cli, slot_end, slot,
                 slot_thread);
    b.keys
}

// boundSessionIndex: per key of bound_thread_keys, the index of the first session binding it (the host maps it to an id)
pub fn bound_session_of(temporary: &[i64], host_temporary: &[i64], engine: &[String], origin_engine: &[String],
                        origin_thread: &[String], fork_end: &[i64], forks: &[String], cli: &[String], slot_end: &[i64],
                        slot: &[String], slot_thread: &[String]) -> Vec<i64> {
    let b = walk(temporary, host_temporary, engine, origin_engine, origin_thread, fork_end, forks, cli, slot_end, slot,
                 slot_thread);
    b.at
}
