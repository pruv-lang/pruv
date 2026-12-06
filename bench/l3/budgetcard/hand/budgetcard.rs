#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub time: i64,
    pub delegations: i64,
    pub commands: i64,
    pub reviews: i64,
    pub checks: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct ExtendItem {
    pub size: i64,
    pub lead: i64,
    pub value: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct Toggle {
    pub found: i64,
    pub next: bool,
    pub evict: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct Sections {
    pub incomplete: bool,
    pub collapsed: bool,
    pub body: bool,
    pub done: bool,
    pub verify: bool,
    pub targets: bool,
    pub note: bool,
    pub conflicts: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Render {
    pub clear: bool,
    pub usage: bool,
    pub bar: bool,
    pub card: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Bar {
    pub full: bool,
    pub title: bool,
    pub stopped_link: bool,
    pub after: bool,
    pub after_value: i64,
    pub overrun: bool,
    pub actions: bool,
    pub disabled: bool,
    pub blocked_title: bool,
}

pub fn size_at(i: i64) -> i64 {
    if i == 0 {
        return 1;
    }
    if i == 1 {
        return 2;
    }
    if i == 2 {
        return 4;
    }
    if i == 3 {
        return 8;
    }
    -1
}

pub fn default_budget() -> Limits {
    Limits {
        time: 120,
        delegations: 24,
        commands: 3,
        reviews: 2,
        checks: 1,
    }
}

pub fn card_folds_max() -> i64 {
    200
}

pub fn extended_limits(limits: Limits, has_unit: bool, unit: Limits, n: i64) -> Limits {
    let mut step: Limits = unit;
    if !has_unit {
        step = default_budget();
    }
    Limits {
        time: limits.time + n * step.time,
        delegations: limits.delegations + n * step.delegations,
        commands: limits.commands + n * step.commands,
        reviews: limits.reviews + n * step.reviews,
        checks: limits.checks + n * step.checks,
    }
}

pub fn extend_items_plan(
    reason: i64,
    limits: Limits,
    has_unit: bool,
    unit: Limits,
) -> Vec<ExtendItem> {
    let mut out: Vec<ExtendItem> = Vec::new();
    let mut i: i64 = 0;
    while i < 5 {
        let size: i64 = size_at(i);
        let mut lead: i64 = -1;
        let mut value: i64 = 0;
        if size != -1 {
            let next: Limits = extended_limits(limits, has_unit, unit, size);
            if reason >= 0 {
                lead = reason;
                value = limit_of(next, reason);
            }
        }
        out.push(ExtendItem { size, lead, value });
        i += 1;
    }
    out
}

pub fn planned_count(statuses: &[i64]) -> i64 {
    let mut count = 0;
    for &status in statuses {
        if status == 0 {
            count += 1;
        }
    }
    count
}

pub fn incomplete_of(has_card: bool, has_targets: bool, unknown: i64, statuses: &[i64]) -> bool {
    has_card && ((has_targets && unknown > 0) || planned_count(statuses) > 0)
}

pub fn visible_parts(
    has_budget: bool,
    state: i64,
    has_card: bool,
    has_auto: bool,
    auto_stopped: bool,
) -> i64 {
    if !has_budget || state == 2 {
        return 0;
    }
    if state == 1 {
        if has_card {
            return 2;
        }
        return 1;
    }
    if has_card && has_auto && !auto_stopped {
        return 3;
    }
    0
}

pub fn collapsed_of(chosen: i64, halted: bool, detail: i64, incomplete: bool) -> bool {
    if chosen != -1 {
        return chosen == 1;
    }
    if halted {
        return false;
    }
    if detail == 0 {
        return true;
    }
    if detail == 1 {
        return false;
    }
    !incomplete
}

pub fn toggle_card_plan(
    keys: &[String],
    flags: &[bool],
    key: &str,
    halted: bool,
    detail: i64,
    incomplete: bool,
) -> Toggle {
    let found: i64 = first_key(keys, key);
    let mut chosen: i64 = -1;
    let mut size = keys.len() as i64;
    if found >= 0 {
        chosen = 0;
        if flags[found as usize] {
            chosen = 1;
        }
    } else {
        size += 1;
    }
    let next: bool = !collapsed_of(chosen, halted, detail, incomplete);
    let mut evict: i64 = -1;
    if size > card_folds_max() {
        evict = 0;
        if found == 0 {
            evict = 1;
        }
    }
    Toggle { found, next, evict }
}

pub fn verify_state_code(status: i64) -> i64 {
    if status == 1 {
        return 1;
    }
    if status == 2 {
        return 2;
    }
    0
}

pub fn card_sections(
    collapsed: bool,
    done_len: i64,
    verify_len: i64,
    has_targets: bool,
    note_len: i64,
    conflicts_len: i64,
    incomplete: bool,
) -> Sections {
    Sections {
        incomplete,
        collapsed,
        body: !collapsed,
        done: !collapsed && done_len > 0,
        verify: !collapsed && verify_len > 0,
        targets: !collapsed && has_targets,
        note: !collapsed && has_targets && note_len > 0,
        conflicts: !collapsed && conflicts_len > 0,
    }
}

pub fn detail_gate(
    has_card: bool,
    has_turn_budget: bool,
    turn_id: &str,
    budget_id: &str,
    has_budget: bool,
    state: i64,
    has_auto: bool,
    auto_stopped: bool,
) -> bool {
    if !has_card || !has_turn_budget || turn_id != budget_id {
        return false;
    }
    let parts: i64 = visible_parts(has_budget, state, has_card, has_auto, auto_stopped);
    parts != 2 && parts != 3
}

pub fn go_next(has_last: bool, last: i64, n: i64) -> i64 {
    if n == 0 {
        return -1;
    }
    if !has_last {
        return 0;
    }
    (last + 1) % n
}

pub fn owner_pick(delegations: &[String], sessions: &[String], target: &str) -> i64 {
    if target.is_empty() {
        return -1;
    }
    let found: i64 = first_key(delegations, target);
    if found >= 0 && nonempty(&sessions[found as usize]) {
        return found;
    }
    -1
}

pub fn go_action(owner: &str, has_pane_session: bool, pane_id: &str, owner_exists: bool) -> i64 {
    if has_pane_session && owner == pane_id {
        return 1;
    }
    if !owner_exists {
        return 0;
    }
    2
}

pub fn clock_needed(
    terminal: bool,
    showing_new: bool,
    has_session: bool,
    active_since_len: i64,
) -> bool {
    !terminal && !showing_new && has_session && active_since_len > 0
}

pub fn clear_needed(has_key: bool, hidden: bool) -> bool {
    has_key || !hidden
}

pub fn menu_disabled(input_open: bool, block_reason_len: i64) -> bool {
    !input_open && block_reason_len > 0
}

pub fn render_gate(
    terminal: bool,
    showing_new: bool,
    has_session: bool,
    has_budget: bool,
    state: i64,
    has_card: bool,
    has_auto: bool,
    auto_stopped: bool,
) -> Render {
    let parts: i64 = visible_parts(has_budget, state, has_card, has_auto, auto_stopped);
    let clear: bool = terminal || showing_new || !has_session || parts == 0;
    let bar: bool = !clear && (parts == 1 || parts == 2);
    Render {
        clear,
        usage: bar,
        bar,
        card: !clear && (parts == 2 || parts == 3),
    }
}

pub fn redraw_code(hidden: bool, same_object: bool, fold_equal: bool, key_equal: bool) -> i64 {
    if !hidden && same_object && fold_equal {
        return 0;
    }
    if !hidden && key_equal {
        return 1;
    }
    2
}

pub fn menu_groups_plan(has_state: bool, halted: bool, has_card: bool, collapsed: bool) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    if !has_state {
        return out;
    }
    if halted {
        out.push(1);
        out.push(2);
    }
    if has_card {
        if collapsed {
            out.push(3);
        } else {
            out.push(4);
        }
    }
    out
}

pub fn bar_plan(
    halted: bool,
    reason: i64,
    stopped: i64,
    busy: bool,
    input_open: bool,
    block_reason_len: i64,
    limits: Limits,
    has_unit: bool,
    unit: Limits,
) -> Bar {
    let mut after_value: i64 = 0;
    let after: bool = halted && reason >= 0;
    if after {
        after_value = limit_of(extended_limits(limits, has_unit, unit, 1), reason);
    }
    let blocked: bool = halted && menu_disabled(input_open, block_reason_len);
    Bar {
        full: halted,
        title: after,
        stopped_link: halted && stopped > 0,
        after,
        after_value,
        overrun: halted && reason == 0,
        actions: halted,
        disabled: halted && (busy || blocked),
        blocked_title: blocked,
    }
}

fn first_key(keys: &[String], key: &str) -> i64 {
    for i in 0..keys.len() {
        if keys[i] == key {
            return i as i64;
        }
    }
    -1
}

fn nonempty(s: &str) -> bool {
    !s.is_empty()
}

fn limit_of(limits: Limits, reason: i64) -> i64 {
    if reason == 0 {
        return limits.time;
    }
    if reason == 1 {
        return limits.delegations;
    }
    if reason == 2 {
        return limits.commands;
    }
    if reason == 3 {
        return limits.reviews;
    }
    limits.checks
}
