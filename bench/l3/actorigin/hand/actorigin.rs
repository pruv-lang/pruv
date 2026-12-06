pub fn window_origin_code(has_page: bool) -> i64 {
    if has_page { 1 } else { 0 }
}

fn origin_window() -> i64 {
    0
}

fn origin_not_connected() -> i64 {
    1
}

fn origin_participant() -> i64 {
    2
}

fn origin_view_only() -> i64 {
    3
}

fn origin_live() -> i64 {
    4
}

fn origin_registry() -> i64 {
    5
}

pub fn origin_verdict(
    via_local: bool,
    host_on: bool,
    has_state: bool,
    has_device: bool,
    device_revoked: bool,
    has_live: bool,
    live_revoked: bool,
    web_credential: bool,
    last_rev_zero: bool,
    has_person: bool,
    device_full: bool,
    live_full: bool
) -> i64 {
    if via_local {
        return origin_window();
    }
    if !host_on || !has_state || !has_device || device_revoked {
        return origin_not_connected();
    }
    if has_live && live_revoked {
        return origin_not_connected();
    }
    if !has_live && web_credential {
        return origin_not_connected();
    }
    if !has_live && last_rev_zero {
        return origin_not_connected();
    }
    if has_person {
        return origin_participant();
    }
    if !device_full || (has_live && !live_full) {
        return origin_view_only();
    }
    if has_live {
        return origin_live();
    }
    origin_registry()
}
