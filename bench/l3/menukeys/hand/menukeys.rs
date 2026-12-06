pub struct OpenFlags { pub anchored: bool, pub origin_is_hit: bool, pub refocus: bool }
#[derive(Clone, Copy)]
pub struct KeyFacts {
    pub shift: bool, pub ctrl: bool, pub meta: bool, pub alt: bool, pub ready: bool,
    pub focus_in_menu: bool, pub in_sub: bool, pub has_current: bool, pub current_has_sub: bool, pub has_sub_owner: bool,
}
pub struct KeyAct { pub action: i64, pub target: i64 }

pub fn kept_groups(sizes: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    out.reserve(sizes.len());
    let mut i = 0;
    while i < sizes.len() {
        if sizes[i] > 0 { out.push(i as i64); }
        i += 1;
    }
    return out;
}

pub fn any_group(sizes: &[i64]) -> bool {
    let mut i = 0;
    while i < sizes.len() {
        if sizes[i] > 0 { return true; }
        i += 1;
    }
    return false;
}

pub fn activate_code(ready: bool, disabled: bool, has_sub: bool, in_main: bool) -> i64 {
    if !ready { return 0; }
    if disabled { return 1; }
    if has_sub && in_main { return 2; }
    return 3;
}

pub fn reopen_blocked(same_anchor: bool, elapsed: i64) -> bool {
    return same_anchor && elapsed < 600;
}

pub fn selection_extra_applies(has_button: bool, has_extra: bool, has_text: bool, touches: bool,
                               has_menu: bool, fallback: bool) -> bool {
    return !has_button && has_extra && has_text && touches && (has_menu || fallback);
}

pub fn open_flags(has_button: bool, reg_anchored: bool, el_is_html: bool, keyboard: bool,
                  terminal: bool) -> OpenFlags {
    let anchored: bool = reg_anchored || has_button;
    return OpenFlags { anchored: anchored, origin_is_hit: !has_button && anchored && el_is_html,
                       refocus: keyboard || terminal };
}

pub fn open_decision(any_kept: bool, has_hook: bool, hook_open_after_close: bool, state_changed: bool,
                     state_after_close: bool, hook_open_after_own_close: bool, has_main: bool) -> i64 {
    if !any_kept { return 1; }
    if has_hook && (hook_open_after_close || state_changed) { return 2; }
    if state_after_close || (has_hook && hook_open_after_own_close) { return 3; }
    if !has_main { return 4; }
    return 0;
}

pub fn menu_key(key: i64, facts: KeyFacts, index: i64, count: i64) -> KeyAct {
    if !facts.ready { return KeyAct { action: 0, target: -1 }; }
    if key == 0 || (key == 1 && facts.shift) { return KeyAct { action: 1, target: -1 }; }
    if !facts.focus_in_menu { return KeyAct { action: 2, target: -1 }; }
    if 2 <= key && key <= 5 {
        if count == 0 { return KeyAct { action: 4, target: -1 }; }
        let to: i64 = if key == 2 {
            if index < 0 { 0 } else { index + 1 }
        } else if key == 3 {
            if index < 0 { count - 1 } else { index - 1 }
        } else if key == 4 { 0 } else { count - 1 };
        return KeyAct { action: 3, target: (to + count) % count };
    }
    if key == 6 {
        if !facts.in_sub && facts.has_current && facts.current_has_sub {
            return KeyAct { action: 5, target: -1 };
        }
        return KeyAct { action: 4, target: -1 };
    }
    if key == 7 || key == 8 {
        if facts.in_sub && facts.has_sub_owner { return KeyAct { action: 6, target: -1 }; }
        if key == 8 { return KeyAct { action: 1, target: -1 }; }
        return KeyAct { action: 4, target: -1 };
    }
    if key == 9 || key == 10 {
        if facts.has_current && index >= 0 { return KeyAct { action: 7, target: -1 }; }
        return KeyAct { action: 4, target: -1 };
    }
    if key == 11 { return KeyAct { action: 1, target: -1 }; }
    if key == 12 && !facts.ctrl && !facts.meta && !facts.alt {
        return KeyAct { action: 8, target: index };
    }
    return KeyAct { action: 0, target: -1 };
}

pub fn typeahead(firsts: &[i64], index: i64, letter: i64) -> i64 {
    // The index contract makes max(index, -1) equal to index.
    let start = (index + 1) as usize;
    let mut i = start;
    while i < firsts.len() {
        if firsts[i] == letter { return i as i64; }
        i += 1;
    }
    i = 0;
    while i < start {
        if firsts[i] == letter { return i as i64; }
        i += 1;
    }
    return -1;
}

pub fn context_event_gate(in_menu: bool, prevented: bool, web: bool, shift: bool, skip: bool,
                          since_menu_key: i64, terminal: bool, has_state: bool, since_key_open: i64,
                          kind: i64, since_touch: i64, long_press: bool, press_pending: bool) -> i64 {
    if in_menu { return 1; }
    if prevented || (web && shift) { return 0; }
    if skip && (since_menu_key < 400 || !terminal) { return 0; }
    if has_state && since_key_open < 400 { return 1; }
    let from_touch: bool = kind == 1 || (kind == 0 && since_touch < 800);
    if from_touch {
        if !long_press { return 0; }
        if press_pending { return 3; }
        return 1;
    }
    return 2;
}
