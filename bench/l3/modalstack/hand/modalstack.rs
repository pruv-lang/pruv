// Pure decisions from Lair 8bd72631.
fn held_slot(groups: &[i64], held: &[i64], g: i64) -> usize {
    let mut slot = 0;
    while slot < held.len() {
        if groups[held[slot] as usize] == g {
            return slot;
        }
        slot += 1;
    }
    held.len()
}

pub fn radio_keep(groups: &[i64], checked: &[bool]) -> Vec<i64> {
    let n = groups.len();
    let mut held = Vec::new();
    let mut i = 0;
    while i < n {
        let g = groups[i];
        if g >= 0 {
            let slot = held_slot(groups, &held, g);
            if slot == held.len() {
                held.push(i as i64);
            } else {
                let prior = held[slot] as usize;
                if checked[i] && !checked[prior] {
                    let _prior = std::mem::replace(&mut held[slot], i as i64);
                }
            }
        }
        i += 1;
    }
    let mut out = Vec::with_capacity(n);
    i = 0;
    while i < n {
        let g = groups[i];
        let keep = g < 0 || held[held_slot(groups, &held, g)] == i as i64;
        if keep {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

pub fn top_in(in_doc: &[bool]) -> i64 {
    let mut i = in_doc.len();
    while i > 0 {
        i -= 1;
        if in_doc[i] { return i as i64; }
    }
    -1
}

pub fn want_children(children: &[i64], overlay_free: &[bool], top: i64) -> Vec<i64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < children.len() {
        let id = children[i];
        if id != top && !overlay_free[i] {
            out.push(id);
        }
        i += 1;
    }
    out
}

fn has_id(ids: &[i64], x: i64) -> bool {
    let mut i = 0;
    while i < ids.len() {
        if ids[i] == x { return true; }
        i += 1;
    }
    false
}

fn missing_from(list: &[i64], other: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < list.len() {
        let id = list[i];
        if !has_id(other, id) {
            out.push(id);
        }
        i += 1;
    }
    out
}

pub fn block_unmark(want: &[i64], marked: &[i64]) -> Vec<i64> {
    missing_from(marked, want)
}

pub fn block_mark(want: &[i64], marked: &[i64]) -> Vec<i64> {
    missing_from(want, marked)
}

pub fn is_top_modal(is_top: bool, has_active: bool, active_is_body: bool, overlay_contains: bool) -> bool {
    is_top && (!has_active || active_is_body || overlay_contains)
}

pub fn tab_wrap(shift: bool, active: i64, count: i64) -> i64 {
    if count == 0 { return -1; }
    if shift && active == 0 { return count - 1; }
    if !shift && active == count - 1 { return 0; }
    -1
}

pub fn release_none() -> i64 { 0 }
pub fn release_keep() -> i64 { 1 }
pub fn release_previous() -> i64 { 2 }
pub fn release_below_first() -> i64 { 3 }
pub fn release_ready() -> i64 { 4 }

pub fn release_focus(released: bool, was_top: bool, has_below: bool, has_previous: bool,
                     below_contains_previous: bool, below_focusables: i64) -> i64 {
    if released { return release_none(); }
    if !was_top { return release_keep(); }
    if has_below {
        if has_previous && below_contains_previous { return release_previous(); }
        if below_focusables > 0 { return release_below_first(); }
        return release_keep();
    }
    release_ready()
}

pub fn focus_tries() -> i64 { 6 }

pub fn focus_wait(is_active: bool, tries: i64) -> bool {
    !is_active && tries > 0
}

pub fn frame_retry(has_active: bool, active_is_body: bool, tries: i64) -> i64 {
    if has_active && !active_is_body { return -1; }
    tries - 1
}
