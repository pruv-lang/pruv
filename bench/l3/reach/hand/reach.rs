// LMAP-N hand Rust (written first): remote reach and request kinds of Lair 657ef63e.
// desktop/remote-guest.ts transientHttpStatus, remote/reachable.ts usable, web/bridge-prepared.ts preparedKind,
// host/request-gate.ts classifyAppRequestKind (VIEW_KINDS / READ_MARK_KINDS from shared/request-policy.ts).
// No IO. root.pruv has the same structure (README.md has the structure table).
#![allow(dead_code)]

// ---------------------------------------------------------------- byte helper
fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut k = 0;
    while k < a.len() {
        if a[k] != b[k] {
            return false;
        }
        k += 1;
    }
    true
}

// ---------------------------------------------------------------- desktop/remote-guest.ts
/// `transientHttpStatus(status)`: a short HTTP break (host restart, overload, Cloudflare edge 520..=524 and 530).
pub fn transient_http_status(status: i64) -> bool {
    status == 502 || status == 503 || status == 504 || status == 429 || (status >= 520 && status <= 524) || status == 530
}

// ---------------------------------------------------------------- remote/reachable.ts
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tunnel { Tailscale, Cloudflare }

/// `Record<Tunnel, boolean>`: two fixed keys, so a scalar record of two bools.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PerTunnel { pub tailscale: bool, pub cloudflare: bool }

/// `usable(settings, failed, tunnel)`: the tunnel is on and its port did not fail. `enabled` holds `settings[t].enabled`.
pub fn usable(enabled: PerTunnel, failed: PerTunnel, tunnel: Tunnel) -> bool {
    match tunnel {
        Tunnel::Tailscale => enabled.tailscale && !failed.tailscale,
        Tunnel::Cloudflare => enabled.cloudflare && !failed.cloudflare,
    }
}

// ---------------------------------------------------------------- web/bridge-prepared.ts
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PreparedKind { Sent, Waiting, Unclear }

/// `preparedKind(item)` on `item.state`: prepared waits, the seven accepted-or-later states were sent, else unclear.
pub fn prepared_kind(state: &str) -> PreparedKind {
    if same(state, "prepared") {
        return PreparedKind::Waiting;
    }
    if same(state, "accepted") || same(state, "queued") || same(state, "dispatching") || same(state, "running")
        || same(state, "completed") || same(state, "held") || same(state, "persist-pending") {
        return PreparedKind::Sent;
    }
    PreparedKind::Unclear
}

// ---------------------------------------------------------------- host/request-gate.ts
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group { View, Change, ReadMark, PcLook }

/// `VIEW_KINDS.has(kind)`: the `access: 'view'` rows of REQUEST_POLICY, in table order.
fn view_kind(kind: &str) -> bool {
    let names: [&str; 59] = [
        "transfer-inspect", "snapshot", "check-engine", "check-limits", "local-model-scan", "system-resources",
        "worktree-status", "worktree-list", "folder-status", "worktree-prep-view", "branch-view",
        "worktree-merge-view", "copy-view", "inspect-folder-scope", "inspect-imported-folders",
        "list-chat-folder-projects", "request-receipt", "list-prepared", "list-prepared-all", "command-allows-list",
        "browser-capture", "session-images", "source-view", "session-children", "local-handoff-draft",
        "reply-summary-list", "reply-summary-get", "reply-summary-settings", "pane-sets-read", "schedule-list",
        "skills-list", "lair-custom-skills-list", "skills-off-list", "delegation-view", "delegation-steer-text",
        "cli-overview", "engine-import-sources", "engine-import-list", "migrate-scan-start", "migrate-scan-read",
        "migrate-scan-continue", "migrate-scan-cancel", "migrate-scan-main", "migrate-work-threads",
        "migrate-work-checkup", "migrate-work-rule", "migrate-mcp-scan", "migrate-rules-scan",
        "migrate-rules-preview", "migrate-memory-scan", "migrate-memory-paste", "migrate-archive-sources",
        "migrate-archive-conversations", "migrate-archive-read", "migrate-run-read", "migrate-history",
        "migrate-undo-preview", "import-summary-preview", "import-card-folder",
    ];
    let mut i = 0;
    while i < names.len() {
        if same(kind, names[i]) {
            return true;
        }
        i += 1;
    }
    false
}

/// `READ_MARK_KINDS.has(kind)`: the `access: 'read-mark'` rows of REQUEST_POLICY.
fn read_mark_kind(kind: &str) -> bool {
    let names: [&str; 2] = ["mark-seen", "mark-all-seen"];
    let mut i = 0;
    while i < names.len() {
        if same(kind, names[i]) {
            return true;
        }
        i += 1;
    }
    false
}

/// `classifyAppRequestKind(kind)`: view, then read-mark, else change.
pub fn classify_app_request_kind(kind: &str) -> Group {
    if view_kind(kind) {
        return Group::View;
    }
    if read_mark_kind(kind) {
        return Group::ReadMark;
    }
    Group::Change
}

// ---------------------------------------------------------------- test drivers (harness only)
/// tunnel 0 tailscale, else cloudflare.
pub fn usable_test(ts_on: bool, cf_on: bool, ts_failed: bool, cf_failed: bool, tunnel: i64) -> bool {
    let mut t = Tunnel::Cloudflare;
    if tunnel == 0 { t = Tunnel::Tailscale; }
    usable(PerTunnel { tailscale: ts_on, cloudflare: cf_on }, PerTunnel { tailscale: ts_failed, cloudflare: cf_failed }, t)
}

/// 0 sent, 1 waiting, 2 unclear.
pub fn prepared_test(state: &str) -> i64 {
    match prepared_kind(state) {
        PreparedKind::Sent => 0,
        PreparedKind::Waiting => 1,
        PreparedKind::Unclear => 2,
    }
}

/// 0 view, 1 change, 2 read-mark, 3 pc-look.
pub fn kind_test(kind: &str) -> i64 {
    match classify_app_request_kind(kind) {
        Group::View => 0,
        Group::Change => 1,
        Group::ReadMark => 2,
        Group::PcLook => 3,
    }
}
