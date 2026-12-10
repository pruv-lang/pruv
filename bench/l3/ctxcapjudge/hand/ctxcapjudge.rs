#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stored { Inherit, Off, Tokens(u64) }
#[derive(Clone, Copy, Debug)]
pub struct Layer { pub parent: Option<usize>, pub stored: Stored }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Percent { P50, P70 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BodyKind { Tokens, Percent }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level { Ok, Over, Cap }

pub fn context_cap_tokens() -> u64 { 250000 }
pub fn auto_compact_default() -> u64 { 150000 }
pub fn legacy_percent_0() -> i64 { 50 }
pub fn legacy_tokens_0() -> u64 { 150000 }
pub fn legacy_percent_1() -> i64 { 70 }
pub fn legacy_tokens_1() -> u64 { 250000 }

pub fn session_layer(start: usize, chain: &Vec<Layer>, project: Stored) -> Stored {
    let n = chain.len();
    let mut at = start;
    let mut steps = 0;
    while steps < n {
        if at >= n { return project; }
        let layer = chain[at];
        match layer.stored {
            Stored::Inherit => {}
            _ => { return layer.stored; }
        }
        match layer.parent {
            Some(parent) => { at = parent; }
            None => { return project; }
        }
        steps += 1;
    }
    return project;
}

pub fn effective(global: Stored, layer: Stored) -> Option<u64> {
    let stored = match layer { Stored::Inherit => global, _ => layer };
    match stored {
        Stored::Off => { return None; }
        Stored::Tokens(n) => { return Some(n); }
        Stored::Inherit => { return Some(auto_compact_default()); }
    }
}

pub fn to_phone(tokens: Option<u64>) -> Option<Percent> {
    match tokens {
        None => { return None; }
        Some(value) => {
            if value == legacy_tokens_0() { return Some(Percent::P50); }
            if value == legacy_tokens_1() { return Some(Percent::P70); }
            return Some(Percent::P50);
        }
    }
}

pub fn from_phone(percent: Option<i64>) -> Option<u64> {
    match percent {
        None => { return None; }
        Some(value) => {
            if value == legacy_percent_0() { return Some(legacy_tokens_0()); }
            if value == legacy_percent_1() { return Some(legacy_tokens_1()); }
            return Some(legacy_tokens_0());
        }
    }
}

pub fn of_request(kind: BodyKind, tokens: Option<u64>, percent: Option<i64>) -> Option<u64> {
    match kind {
        BodyKind::Tokens => { return tokens; }
        BodyKind::Percent => { return from_phone(percent); }
    }
}

pub fn context_level(tokens: u64, threshold: Option<u64>) -> Level {
    if tokens >= context_cap_tokens() { return Level::Cap; }
    match threshold {
        Some(value) => { if tokens >= value { return Level::Over; } }
        None => {}
    }
    return Level::Ok;
}

pub fn last_exec(has_exec: &[bool]) -> Option<usize> {
    let mut i = has_exec.len();
    while i > 0 {
        i -= 1;
        if has_exec[i] { return Some(i); }
    }
    return None;
}

pub fn last_max(has_exec: &[bool], same_slot: &[bool], has_max: &[bool]) -> Option<usize> {
    if has_exec.len() != same_slot.len() || has_exec.len() != has_max.len() { return None; }
    let mut i = has_exec.len();
    while i > 0 {
        i -= 1;
        if has_exec[i] && same_slot[i] && has_max[i] { return Some(i); }
    }
    return None;
}

pub fn compacted_already(thread_ids: &Vec<String>, not_summary: &[bool],
                         after_ids: &Vec<String>, auto_failed: &[bool], thread: &str, turn: &str) -> bool {
    let n = thread_ids.len();
    if n != not_summary.len() || n != after_ids.len() || n != auto_failed.len() { return false; }
    let mut i = n;
    while i > 0 {
        i -= 1;
        if not_summary[i] && thread_ids[i] == thread {
            return after_ids[i] == turn || auto_failed[i];
        }
    }
    return false;
}

pub fn at_cap(restarting: bool, blocked: bool, completed: bool, is_last: bool, cap_reached: bool) -> bool {
    return !restarting && !blocked && completed && is_last && cap_reached;
}

pub fn after_compaction(is_auto: bool, is_completed: bool, is_failed: bool, temporary: bool,
                        run_as: bool, has_last: bool, last_is_after: bool) -> bool {
    return is_auto && (is_completed || is_failed) && !temporary && !run_as && has_last && last_is_after;
}

pub fn cap_fast_reject(has_exec: bool, tokens: Option<u64>, is_last: bool,
                       rec_after: &Vec<String>, rec_completed: &[bool], turn: &str) -> bool {
    if rec_after.len() != rec_completed.len() { return false; }
    match tokens {
        None => { return false; }
        Some(value) => { if !has_exec || value >= context_cap_tokens() || !is_last { return false; } }
    }
    let n = rec_after.len();
    let mut i = 0;
    while i < n {
        if rec_after[i] == turn && rec_completed[i] { return false; }
        i += 1;
    }
    return true;
}

pub fn cap_full(tokens: Option<u64>) -> bool {
    match tokens {
        Some(value) => { return value >= context_cap_tokens(); }
        None => { return false; }
    }
}

pub fn drain_now(started: bool, active: bool) -> bool {
    return started && !active;
}
