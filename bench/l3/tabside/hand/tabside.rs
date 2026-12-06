pub fn host_tab_id(id: &str) -> String {
    let mut out = String::with_capacity(5 + id.len());
    out.push_str("host:");
    out.push_str(id);
    out
}

pub fn is_host_tab_id(id: &str) -> bool {
    id.len() >= 5 && &id.as_bytes()[0..5] == b"host:"
}

fn host_on(participant: bool, sup_remote: bool) -> bool {
    !participant && sup_remote
}

fn host_mark(participant: bool, sup_remote: bool, sup_name: bool) -> bool {
    host_on(participant, sup_remote) && sup_name
}

pub fn host_ops(host: bool, participant: bool, sup_remote: bool, sup_page: bool) -> bool {
    !host || host_mark(participant, sup_remote, sup_page)
}

pub fn host_tab_ops(tab_id: &str, participant: bool, sup_remote: bool, sup_page: bool) -> bool {
    host_ops(is_host_tab_id(tab_id), participant, sup_remote, sup_page)
}

pub fn mixed_bridge(mode_local: bool, has_browser: bool, has_relay: bool) -> bool {
    !mode_local && has_browser && !has_relay
}

pub fn library_side_host(mixed: bool, side_tab: bool, side_hold: bool) -> bool {
    mixed && (side_tab || side_hold)
}

pub fn tab_side_host(mixed: bool, side_tab: bool) -> bool {
    mixed && side_tab
}

pub struct MoveSide {
    pub library: bool,
    pub tab: bool,
}

pub fn move_side(mixed: bool, old_tab: bool, old_hold: bool, new_tab: bool, new_hold: bool) -> MoveSide {
    if !mixed {
        return MoveSide { library: false, tab: false };
    }
    let before = library_side_host(true, old_tab, old_hold);
    let before_tab = tab_side_host(true, old_tab);
    let after = library_side_host(true, new_tab, new_hold);
    let after_tab = tab_side_host(true, new_tab);
    MoveSide { library: before != after, tab: before_tab != after_tab }
}

pub fn attach_code(
    has_browser: bool, has_attach_tab: bool, has_attach_check: bool, mode_local: bool,
    has_relay: bool, participant: bool, sup_remote: bool, sup_copy: bool,
) -> i64 {
    if !has_browser || !has_attach_tab || !has_attach_check {
        return 0;
    }
    if mixed_bridge(mode_local, has_browser, has_relay) {
        if host_mark(participant, sup_remote, sup_copy) {
            return 1;
        }
        return 0;
    }
    2
}

pub fn source_offset(mixed: bool, tab_id: &str) -> usize {
    if mixed && is_host_tab_id(tab_id) {
        return 5;
    }
    0
}

pub fn relay_code(has_web_relay: bool, mixed: bool, tab_id: &str) -> i64 {
    if has_web_relay {
        return 1;
    }
    if !mixed || !is_host_tab_id(tab_id) {
        return 0;
    }
    2
}

pub fn clear_side(mixed: bool, tab_id: &str, side_tab: bool, side_hold: bool) -> bool {
    if !mixed {
        return false;
    }
    if !tab_id.is_empty() {
        return is_host_tab_id(tab_id);
    }
    library_side_host(mixed, side_tab, side_hold)
}
