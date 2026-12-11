use std::fmt::Write;

fn panel_wait_ms() -> i64 { return 800; }
fn remote_panel_wait_ms() -> i64 { return 2500; }
fn remote_first_wait_ms() -> i64 { return 6000; }
fn remote_list_fresh_ms() -> i64 { return 7000; }

pub fn open_wait_ms(
    remote: bool, elapsed: i64, same_project: &[bool], closed: &[bool],
    remote_shown: &[bool], leased: &[bool], shown: &[bool]
) -> i64 {
    assert!(same_project.len() == closed.len() && closed.len() == remote_shown.len()
        && remote_shown.len() == leased.len() && leased.len() == shown.len());
    if remote && elapsed <= remote_list_fresh_ms() { return remote_first_wait_ms(); }
    let n: usize = shown.len();
    let mut i: usize = 0;
    while i < n {
        if same_project[i] && !closed[i] && (remote_shown[i] || leased[i]) {
            return remote_panel_wait_ms();
        }
        i = i + 1;
    }
    i = 0;
    while i < n {
        if shown[i] { return panel_wait_ms(); }
        i = i + 1;
    }
    return 0;
}

fn remote_seen(closed: bool, remote_shown: bool, visible: bool) -> bool {
    return !closed && remote_shown && !visible;
}

#[derive(PartialEq)]
pub enum Surface { Panel, Window }
pub enum ShownLabel { RemoteShown, WindowShown, WindowHidden, PanelShown, PanelHidden }
pub struct Notice { pub label: Option<ShownLabel>, pub told: bool }

pub fn shown_notice(
    told: bool, closed: bool, remote_shown: bool, visible: bool, surface: Surface, replaced: bool
) -> Notice {
    if remote_seen(closed, remote_shown, visible) {
        return Notice { label: Some(ShownLabel::RemoteShown), told: false };
    }
    if !visible && told { return Notice { label: None, told: true }; }
    let mark: bool = !visible && !replaced;
    if surface == Surface::Window {
        if visible { return Notice { label: Some(ShownLabel::WindowShown), told: mark }; }
        return Notice { label: Some(ShownLabel::WindowHidden), told: mark };
    }
    if visible { return Notice { label: Some(ShownLabel::PanelShown), told: mark }; }
    return Notice { label: Some(ShownLabel::PanelHidden), told: mark };
}

pub fn hidden_why(
    self_at: usize, self_closed: bool, self_shown: bool, visible: bool,
    remote_shown_self: bool, window: bool, minimized_throws: bool, minimized: bool,
    tab_shown: &[bool], tab_closed: &[bool]
) -> i64 {
    assert!(tab_shown.len() == tab_closed.len());
    if self_closed || visible || remote_seen(self_closed, remote_shown_self, visible) { return 0; }
    if window {
        if !minimized_throws && self_shown && minimized { return 3; }
        return 0;
    }
    let n: usize = tab_shown.len();
    let mut i: usize = 0;
    while i < n {
        if i != self_at && tab_shown[i] && !tab_closed[i] { return 2; }
        i = i + 1;
    }
    if self_shown { return 0; }
    return 1;
}

pub fn shown_short_code(
    self_at: usize, self_closed: bool, self_shown: bool, visible: bool,
    remote_shown_self: bool, window: bool, minimized_throws: bool, minimized: bool,
    tab_shown: &[bool], tab_closed: &[bool]
) -> i64 {
    let why: i64 = hidden_why(self_at, self_closed, self_shown, visible,
        remote_shown_self, window, minimized_throws, minimized, tab_shown, tab_closed);
    if why == 1 { return 5; }
    if why == 2 { return 6; }
    if why == 3 { return 7; }
    if remote_seen(self_closed, remote_shown_self, visible) { return 8; }
    if window {
        if visible { return 9; }
        return 10;
    }
    if visible { return 11; }
    return 12;
}

pub fn tab_list_line(
    id: &str, redacted_url: &str, redacted_title: &str, untitled: &str, blank: &str,
    has_owner: bool, owner: &str, session: &str, agent_label: &str, user_label: &str,
    shown_text: &str, has_permission: bool, perm_label: &str, perm_id: &str,
    redacted_permission_origin: &str, perm_kinds: &str, has_blocked: bool, blocked_label: &str,
    blocked_id: i64, redacted_blocked_origin: &str
) -> String {
    let base: usize = id.len() + redacted_url.len() + blank.len() + redacted_title.len() + untitled.len()
        + agent_label.len() + user_label.len() + shown_text.len() + 16;
    let pending: usize = if has_permission {
        perm_label.len() + perm_id.len() + redacted_permission_origin.len() + perm_kinds.len() + 14
    } else { 0 };
    let blocked: usize = if has_blocked { blocked_label.len() + redacted_blocked_origin.len() + 30 } else { 0 };
    let mut s: String = String::with_capacity(base + pending + blocked);
    s.push_str(id);
    s.push_str(" · ");
    if redacted_url.len() == 0 { s.push_str(blank); } else { s.push_str(redacted_url); }
    s.push_str(" · ");
    if redacted_title.len() == 0 { s.push_str(untitled); } else { s.push_str(redacted_title); }
    s.push_str(" · ");
    if has_owner && owner == session { s.push_str(agent_label); } else { s.push_str(user_label); }
    s.push_str(" · ");
    s.push_str(shown_text);
    if has_permission {
        s.push_str(" · ");
        s.push_str(perm_label);
        s.push_str(": ");
        s.push_str(perm_id);
        s.push_str(" · ");
        s.push_str(redacted_permission_origin);
        s.push_str(" · ");
        s.push_str(perm_kinds);
    }
    if has_blocked {
        s.push_str(" · ");
        s.push_str(blocked_label);
        s.push_str(": ");
        write!(&mut s, "{}", blocked_id).unwrap();
        s.push_str(" · ");
        s.push_str(redacted_blocked_origin);
    }
    return s;
}
