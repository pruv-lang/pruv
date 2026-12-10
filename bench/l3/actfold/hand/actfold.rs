// LMAP-ABQ hand Rust (written first): Lair dc75b4738 src/backend/delegation-activity.ts, `record` / `take` /
// `progress` / `markDropped` of `createDelegationActivity` as one fold over a delegation's event list,
// `attachActivity` as a verdict, and the UTF-16 unit cuts of `slice(0, n)` / `slice(-n)` as byte positions. SEEN_MAX of
// that file, the limits of src/shared/delegation-types.ts and the kind / state lists of src/shared/schedule-lists.ts
// (README.md "Entries").
#![allow(dead_code, clippy::needless_return)]
use std::collections::HashMap;

// WORKER_ACTIVITY_KINDS / WORKER_ACTIVITY_STATES, in list order
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Read, Search, List, Command, Web, Edit, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State { Started, Ok, Error, Unknown }

// the fields of one ActivityEvent the fold reads
pub struct Activity { pub id: String, pub kind: Option<Kind>, pub state: Option<State> }

// what one event did: it belongs to kept detail `slot`, to no kept detail, or is a new id over SEEN_MAX
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seen { Kept(usize), NoDetail, Ignored }

// the final kind and state of one call
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Detail { pub kind: Kind, pub state: State }

pub struct Summary {
    pub total: usize, pub read: usize, pub search: usize, pub list: usize, pub command: usize, pub web: usize,
    pub edit: usize, pub other: usize, pub failed: usize, pub unconfirmed: usize, pub capped: bool,
}

// `details` in first-seen order; `last` is the event that set `run.last`
pub struct Fold { pub seen: Vec<Seen>, pub details: Vec<Detail>, pub summary: Summary, pub tools: usize, pub last: Option<usize> }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Attach { Nothing, Summary, Details }

// SEEN_MAX
pub fn seen_max() -> usize {
    return 10_000;
}
// DELEGATION_ACTIVITY_MAX / _TARGET_MAX / _OUTPUT_MAX
pub fn activity_max() -> usize {
    return 300;
}
pub fn target_max() -> usize {
    return 500;
}
pub fn output_max() -> usize {
    return 600;
}
// `run.last = item.title.slice(0, 200)` and the default tool `item.title.slice(0, 100)`
pub fn last_max() -> usize {
    return 200;
}
pub fn tool_max() -> usize {
    return 100;
}

// the counter of a kind / a state
fn kind_index(k: Kind) -> usize {
    match k {
        Kind::Read => { return 0; }
        Kind::Search => { return 1; }
        Kind::List => { return 2; }
        Kind::Command => { return 3; }
        Kind::Web => { return 4; }
        Kind::Edit => { return 5; }
        Kind::Other => { return 6; }
    }
}

fn state_index(s: State) -> usize {
    match s {
        State::Started => { return 0; }
        State::Ok => { return 1; }
        State::Error => { return 2; }
        State::Unknown => { return 3; }
    }
}

// `n` counters at 0 (Pruv has no [usize] array, LMAPABQ-V2)
fn zeros(n: usize) -> Vec<usize> {
    let mut v: Vec<usize> = Vec::new();
    while v.len() < n {
        v.push(0);
    }
    return v;
}

// the UTF-16 width of the char a byte starts: 0 for a continuation byte, 2 for a 4-byte lead, else 1
fn width(c: u8) -> usize {
    let mut w: usize = 0;
    if c < 128 || c >= 192 {
        w = 1;
    }
    if c >= 240 {
        w = 2;
    }
    return w;
}

// `t.slice(0, units)`: the byte end of the longest char prefix of at most `units` UTF-16 units
pub fn cut_head(t: &str, units: usize) -> usize {
    let b = t.as_bytes();
    let mut u: usize = 0;
    let mut i: usize = 0;
    while i < b.len() {
        let w = width(b[i]);
        if w > 0 {
            if u + w > units {
                return i;
            }
            u += w;
        }
        i += 1;
    }
    return b.len();
}

// `t.slice(-units)`: the byte start of the longest char suffix of at most `units` UTF-16 units
pub fn cut_tail(t: &str, units: usize) -> usize {
    let b = t.as_bytes();
    let mut u: usize = 0;
    let mut i: usize = b.len();
    let mut start: usize = b.len();
    while i > 0 {
        i -= 1;
        let w = width(b[i]);
        if w > 0 {
            if u + w > units {
                return start;
            }
            u += w;
            start = i;
        }
    }
    return 0;
}

// attachActivity: nothing without a call, else the summary, with the details when one is kept
pub fn attach(total: usize, kept: usize) -> Attach {
    if total == 0 {
        return Attach::Nothing;
    }
    if kept > 0 {
        return Attach::Details;
    }
    return Attach::Summary;
}

// `record` over the events in order (+ `markDropped` when `dropped`), then `take` / `progress`
pub fn fold_activity(events: &[Activity], dropped: bool) -> Fold {
    let n = events.len();
    let mut slot_of: HashMap<&str, usize> = HashMap::new();
    let mut slots: Vec<Detail> = Vec::new();
    let mut kinds: Vec<usize> = zeros(7);
    let mut states: Vec<usize> = zeros(4);
    let mut seen: Vec<Seen> = Vec::new();
    let mut tools: usize = 0;
    let mut capped: bool = dropped;
    let mut last: Option<usize> = None;
    let mut i: usize = 0;
    while i < n {
        let a: &Activity = &events[i];
        match slot_of.get(a.id.as_str()) {
            None => {
                if slots.len() >= seen_max() {
                    capped = true;
                    seen.push(Seen::Ignored);
                } else {
                    let mut k: Kind = Kind::Other;
                    match a.kind {
                        Some(v) => { k = v; }
                        None => {}
                    }
                    let mut s: State = State::Unknown;
                    match a.state {
                        Some(v) => { s = v; }
                        None => {}
                    }
                    let slot = slots.len();
                    slot_of.insert(a.id.as_str(), slot);
                    slots.push(Detail { kind: k, state: s });
                    let ki = kind_index(k);
                    let si = state_index(s);
                    kinds[ki] += 1;
                    states[si] += 1;
                    tools += 1;
                    last = Some(i);
                    if slot < activity_max() {
                        seen.push(Seen::Kept(slot));
                    } else {
                        capped = true;
                        seen.push(Seen::NoDetail);
                    }
                }
            }
            Some(&slot) => {
                // a stored slot is below `slots.len()` (map_get carries no fact about values in Pruv, LMAPDO-V1)
                if slot >= slots.len() {
                    seen.push(Seen::NoDetail);
                } else {
                    let old: Detail = slots[slot];
                    let mut s: State = old.state;
                    match a.state {
                        Some(v) => {
                            if v != State::Started || old.state == State::Started {
                                s = v;
                            }
                        }
                        None => {}
                    }
                    let mut k: Kind = old.kind;
                    match a.kind {
                        Some(v) => { k = v; }
                        None => {}
                    }
                    if s != old.state {
                        let from = state_index(old.state);
                        let to = state_index(s);
                        // a counted state has a count above 0 (not a fact the proof has, LMAPABQ-V1)
                        if states[from] > 0 {
                            states[from] -= 1;
                        }
                        states[to] += 1;
                    }
                    if k != old.kind {
                        let from = kind_index(old.kind);
                        let to = kind_index(k);
                        if kinds[from] > 0 {
                            kinds[from] -= 1;
                        }
                        kinds[to] += 1;
                    }
                    slots[slot] = Detail { kind: k, state: s };
                    if slot < activity_max() {
                        seen.push(Seen::Kept(slot));
                    } else {
                        seen.push(Seen::NoDetail);
                    }
                }
            }
        }
        i += 1;
    }
    let total = slots.len();
    let mut kept: usize = total;
    if kept > activity_max() {
        kept = activity_max();
    }
    let mut details: Vec<Detail> = Vec::new();
    let mut q: usize = 0;
    while q < kept {
        details.push(slots[q]);
        q += 1;
    }
    let summary = Summary {
        total, read: kinds[0], search: kinds[1], list: kinds[2], command: kinds[3], web: kinds[4], edit: kinds[5],
        other: kinds[6], failed: states[2], unconfirmed: states[0] + states[3], capped,
    };
    return Fold { seen, details, summary, tools, last };
}
