use std::collections::HashSet;

#[derive(Debug)]
pub struct Recorded {
    pub skip: bool,
    pub keep: i64,
    pub shift: bool,
    pub base: i64,
    pub cursor: i64,
}
#[derive(Debug)]
pub struct Step {
    pub pick: i64,
    pub pos: i64,
    pub kept: i64,
    pub count: i64,
    pub applied: i64,
    pub focus: i64,
    pub done: bool,
}

pub fn limit() -> i64 {
    50
}

pub fn duplicate_ms() -> i64 {
    150
}

pub fn record(from: &str, to: &str, replaying: bool, n: i64, base: i64, cursor: i64) -> Recorded {
    if replaying || from == to {
        return Recorded {
            skip: true,
            keep: n,
            shift: false,
            base,
            cursor,
        };
    }
    let keep: i64 = cursor - base;
    let mut size: i64 = keep + 1;
    let shift: bool = size > limit();
    let mut start: i64 = base;
    if shift {
        start = base + 1;
        size = size - 1;
    }
    return Recorded {
        skip: false,
        keep,
        shift,
        base: start,
        cursor: start + size,
    };
}

pub fn playable(
    entry_set: &str,
    set: &str,
    exists_pane: bool,
    chat: bool,
    live: bool,
    shown_elsewhere: bool,
) -> bool {
    return entry_set == set && exists_pane && chat && live && !shown_elsewhere;
}

pub fn viable(entry_set: &str, set: &str, exists_pane: bool, chat: bool, live: bool) -> bool {
    return entry_set == set && exists_pane && chat && live;
}

pub fn back_target(base: i64, cursor: i64, flags: &[bool]) -> i64 {
    let mut i: usize = (cursor - base) as usize;
    while i > 0 {
        i = i - 1;
        if flags[i] {
            return base + i as i64;
        }
    }
    return -1;
}

pub fn forward_target(base: i64, cursor: i64, flags: &[bool]) -> i64 {
    let mut i: usize = (cursor - base) as usize;
    let end: usize = flags.len();
    while i < end {
        if flags[i] {
            return base + i as i64 + 1;
        }
        i = i + 1;
    }
    return -1;
}

pub fn is_duplicate(
    last_dir: i64,
    last_origin: i64,
    last_at: i64,
    dir: i64,
    origin: i64,
    now: i64,
) -> bool {
    return last_dir == dir && last_origin != origin && now - last_at < duplicate_ms();
}

pub fn seek_clamp(target: i64, base: i64, n: i64) -> i64 {
    if target < base {
        return base;
    }
    if target > base + n {
        return base + n;
    }
    return target;
}

fn traversal_pos(low: usize, high: usize, back: bool, offset: usize) -> usize {
    if back {
        return high - 1 - offset;
    }
    return low + offset;
}

pub fn collect_wants(
    panes: &[String],
    viable_flags: &[bool],
    base: i64,
    cursor: i64,
    target: i64,
) -> Vec<i64> {
    let back: bool = target < cursor;
    let low: usize = ((if back { target } else { cursor }) - base) as usize;
    let high: usize = ((if back { cursor } else { target }) - base) as usize;
    let width: usize = high - low;
    let mut out: Vec<i64> = Vec::new();
    out.reserve(width);
    // Emit a pane at its first viable appearance in the traversal.
    let mut k: usize = 0;
    while k < width {
        let pos: usize = traversal_pos(low, high, back, k);
        if viable_flags[pos] {
            let mut seen: bool = false;
            let mut j: usize = 0;
            while j < k && !seen {
                let prior: usize = traversal_pos(low, high, back, j);
                if viable_flags[prior] && panes[prior] == panes[pos] {
                    seen = true;
                }
                j = j + 1;
            }
            if !seen {
                out.push(pos as i64);
                j = k + 1;
                while j < width {
                    let next: usize = traversal_pos(low, high, back, j);
                    if viable_flags[next] && panes[next] == panes[pos] {
                        out.push(next as i64);
                    }
                    j = j + 1;
                }
            }
        }
        k = k + 1;
    }
    return out;
}

pub fn pick(shown: &[bool]) -> i64 {
    let mut i: usize = shown.len();
    while i > 0 {
        i = i - 1;
        if !shown[i] {
            return i as i64;
        }
    }
    return -1;
}

pub fn apply_step(
    waiting: &mut [i64],
    pos: i64,
    kept: i64,
    count: i64,
    applied: i64,
    focus: i64,
    alive: bool,
    shown: &[bool],
) -> Step {
    let slot: i64 = waiting[pos as usize];
    let mut selected: i64 = -1;
    let mut next_kept: i64 = kept;
    let mut next_applied: i64 = applied;
    let mut next_focus: i64 = focus;
    if alive {
        selected = pick(shown);
        if selected < 0 {
            waiting[kept as usize] = slot;
            next_kept = kept + 1;
        } else {
            next_applied = applied + 1;
            next_focus = slot;
        }
    }
    let mut next_pos: i64 = pos + 1;
    let mut next_count: i64 = count;
    let mut done: bool = false;
    if next_pos == count {
        if next_kept == count {
            done = true;
        } else {
            next_count = next_kept;
            next_pos = 0;
            next_kept = 0;
            done = next_count == 0;
        }
    }
    return Step {
        pick: selected,
        pos: next_pos,
        kept: next_kept,
        count: next_count,
        applied: next_applied,
        focus: next_focus,
        done,
    };
}

pub fn nav_ids(from: &[String], to: &[String]) -> Vec<i64> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<i64> = Vec::new();
    let end: usize = from.len();
    let mut i: usize = 0;
    while i < end {
        let fresh = seen.insert(from[i].as_str());
        // The first key has no predecessor.
        if i == 0 || fresh {
            out.push(2 * i as i64);
        }
        if seen.insert(to[i].as_str()) {
            out.push(2 * i as i64 + 1);
        }
        i = i + 1;
    }
    return out;
}
