pub fn first_empty(panes: &[i64], quiet: bool) -> i64 {
    let mut i = 0;
    while i < panes.len() {
        let flag = panes[i];
        if flag == 1 || (flag == 2 && !quiet) { return i as i64; }
        i = i + 1;
    }
    return -1;
}

pub fn shown_here(panes: &[i64]) -> bool {
    let mut i = 0;
    while i < panes.len() {
        if panes[i] == 3 { return true; }
        i = i + 1;
    }
    return false;
}

pub fn sets_showing(ends: &[i64], leaves: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut set = 0;
    let mut start = 0;
    while set < ends.len() {
        let end_word = ends[set];
        if end_word < start as i64 || end_word > leaves.len() as i64 { return out; }
        let end = end_word as usize;
        let mut i = start;
        while i < end {
            if leaves[i] == 1 {
                out.push(set as i64);
                out.push((i - start + 1) as i64);
                break;
            }
            i = i + 1;
        }
        start = end;
        set = set + 1;
    }
    return out;
}

pub fn open_in_empty(quiet: bool) -> bool {
    return !quiet;
}

pub fn place_start(shown: bool, quiet: bool) -> i64 {
    if !shown { return 16; }
    if quiet { return 1; }
    return 15;
}

pub fn place_terminal(terminal: bool, quiet: bool) -> i64 {
    if !terminal { return 16; }
    if quiet { return 5; }
    return 10;
}

pub fn place_empty(has_empty: bool, quiet: bool) -> i64 {
    if !has_empty { return 16; }
    if quiet { return 11; }
    return 10;
}

pub fn place_mode(mode: i64, quiet: bool) -> i64 {
    if mode == 1 { return 3; }
    if mode == 2 {
        if quiet { return 13; }
        return 14;
    }
    return 12;
}

pub fn place_created(created: bool, quiet: bool) -> i64 {
    if !created { return 6; }
    if quiet { return 2; }
    return 10;
}

pub fn place_grown(grown: i64) -> i64 {
    if grown == 2 { return 6; }
    if grown != 1 { return 4; }
    return 16;
}

pub fn place_added(added: bool, quiet: bool) -> i64 {
    if !added { return 4; }
    if quiet { return 11; }
    return 10;
}

pub fn open_in_set(current: bool, any: bool) -> i64 {
    if current { return 17; }
    if !any { return 7; }
    return 16;
}

pub fn open_other(already: bool, terminal: bool) -> i64 {
    if already { return 1; }
    if terminal { return 5; }
    return 18;
}

pub fn open_other_done(kept: bool, mode: i64, result_code: i64) -> i64 {
    if !kept { return result_code; }
    if mode == 1 { return 3; }
    return 4;
}

pub fn close_in_set(other: bool) -> bool {
    return other;
}

pub fn close_done(removed: i64) -> i64 {
    if removed == 0 { return 7; }
    return removed;
}

pub fn quiet_here(opened: bool, created: bool) -> bool {
    return opened && !created;
}

pub fn quiet_brief(created: bool, new_set: i64, current_set: i64) -> i64 {
    if created { return new_set; }
    return current_set;
}

pub fn named_start(valid: bool, here: bool, elsewhere: bool, terminal: bool, current: bool, available: bool) -> i64 {
    if !valid { return 8; }
    if here { return 1; }
    if elsewhere { return 9; }
    if terminal { return 5; }
    if !current { return 18; }
    if !available { return 8; }
    return 11;
}

pub fn named_available(present: bool, terminal: bool, showing_new: bool, focused: bool, typed: bool, budget: bool) -> bool {
    return present && !terminal && showing_new && !focused && !typed && !budget;
}

pub fn named_done(placed: bool) -> i64 {
    if placed { return 2; }
    return 8;
}

pub fn brief_field(current: bool, live: i64, saved: i64) -> i64 {
    if current { return live; }
    return saved;
}

pub fn reveal_start(any: bool, current: bool, terminal: bool) -> i64 {
    if any {
        if current { return 10; }
        return 19;
    }
    if terminal { return 10; }
    return 16;
}

pub fn reveal_done(switched: bool) -> bool {
    return switched;
}

pub fn find_set(ids: &[i64], current: bool) -> i64 {
    let mut i = 0;
    while i < ids.len() {
        if (ids[i] == 0) == current { return i as i64; }
        i = i + 1;
    }
    return -1;
}
