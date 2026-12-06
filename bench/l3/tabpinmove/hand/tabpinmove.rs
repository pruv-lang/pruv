// Lair line 9.
pub fn max_tabs_per_project() -> i64 { 8 }
// Lair line 10.
pub fn max_tabs() -> i64 { 24 }

pub fn project_order(projects: &[i64], orders: &[i64], project: i64) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::with_capacity(projects.len());
    for i in 0..projects.len() {
        if projects[i] == project {
            let mut j = out.len();
            out.push(i as i64);
            while j > 0 {
                let previous = out[j - 1];
                if orders[previous as usize] <= orders[i] { break; }
                out[j] = previous;
                out[j - 1] = i as i64;
                j -= 1;
            }
        }
    }
    out
}

pub fn place_changed(orders: &[i64], closed: &[bool], force: i64, disposed: bool) -> Vec<i64> {
    let mut out = Vec::with_capacity(orders.len());
    for i in 0..orders.len() {
        if !disposed && !closed[i] && (orders[i] != i as i64 || i as i64 == force) {
            out.push(i as i64);
        }
    }
    out
}

pub fn move_slot(pinned_tab: bool, wanted: i64, boundary: i64, others: i64) -> i64 {
    if pinned_tab {
        if boundary < 0 || wanted > boundary { return boundary; }
        if wanted < 0 { return 0; }
        return wanted;
    }
    if boundary > others || wanted > others { return others; }
    if wanted < boundary { return boundary; }
    wanted
}

fn count_pinned_others(pinned: &[bool], tab: i64) -> i64 {
    let mut total = 0;
    for i in 0..pinned.len() {
        if i as i64 != tab && pinned[i] { total += 1; }
    }
    total
}

fn splice_plan(n: usize, tab: usize, index: usize) -> Vec<i64> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        if i == index {
            out.push(tab as i64);
        } else {
            let other = if i < index { i } else { i - 1 };
            let item = if other < tab { other } else { other + 1 };
            out.push(item as i64);
        }
    }
    out
}

pub fn pin_plan(pinned: &[bool], tab: i64, on: bool) -> Vec<i64> {
    if pinned[tab as usize] == on { return Vec::new(); }
    let boundary = count_pinned_others(pinned, tab);
    splice_plan(pinned.len(), tab as usize, boundary as usize)
}

pub fn move_plan(pinned: &[bool], tab: i64, to_index: i64) -> Vec<i64> {
    let boundary = count_pinned_others(pinned, tab);
    let index = move_slot(pinned[tab as usize], to_index, boundary, pinned.len() as i64 - 1);
    splice_plan(pinned.len(), tab as usize, index as usize)
}

pub fn add_order(projects: &[i64], project: i64) -> i64 {
    let mut total = 0;
    for i in 0..projects.len() {
        if projects[i] == project { total += 1; }
    }
    total
}

pub fn limit_code(projects: &[i64], agent: &[bool], project: i64, restoring: bool) -> i64 {
    let mut total = 0;
    for i in 0..projects.len() {
        if projects[i] == project && !(restoring && agent[i]) { total += 1; }
    }
    if total >= max_tabs_per_project() { return 1; }
    if projects.len() as i64 >= max_tabs() { return 2; }
    0
}

pub fn save_plan(agent: &[bool], web: &[bool]) -> Vec<i64> {
    let mut out = Vec::with_capacity(agent.len());
    for i in 0..agent.len() {
        if !agent[i] && web[i] { out.push(i as i64); }
    }
    out
}

pub fn save_pins(agent: &[bool], web: &[bool], pinned: &[bool]) -> Vec<i64> {
    let mut out = Vec::with_capacity(agent.len());
    let mut kept = 0;
    for i in 0..agent.len() {
        if !agent[i] && web[i] {
            if pinned[i] { out.push(kept); }
            kept += 1;
        }
    }
    out
}

fn has_url(next: &[String], url: &str) -> bool {
    for i in 0..next.len() {
        if next[i] == url { return true; }
    }
    false
}

pub fn left_new(next: &[String], left: &[String]) -> Vec<i64> {
    let mut out = Vec::with_capacity(left.len());
    for i in 0..left.len() {
        if !has_url(next, &left[i]) { out.push(i as i64); }
    }
    out
}

pub fn same_saved(next: &[String], saved: &[String], pins: &[i64], saved_pins: &[i64]) -> bool {
    if next.len() != saved.len() || pins.len() != saved_pins.len() { return false; }
    for i in 0..next.len() {
        if next[i] != saved[i] { return false; }
    }
    for j in 0..pins.len() {
        if pins[j] != saved_pins[j] { return false; }
    }
    true
}
