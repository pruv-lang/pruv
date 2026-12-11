// LMAP-CH / LMAP-XX hand Rust: the remote gate tables of Lair src/shared/remote-channels.ts and
// src/shared/host-admin.ts (commit dc75b4738), the shape reference for root.pruv. Each table is one fixed `[&str; N]`
// local, and the lookups compare the name against its entries directly in one loop (STRCOPY-F1: no per-element
// text-fn call, no HashSet).

// Plain Rust would export the lists as `pub const` tables; Pruv has no `pub const` of `str` / `[str; N]`
// (P7-4 / LMAPAL-G2), so both sides use fns.

// the value of a HOST_ADMIN_ACTIONS entry
#[derive(Clone, Copy)]
pub enum AdminLevel {
    View,
    Change,
}

// REMOTE_APP_COMMAND_REPLY (remote-channels.ts:6)
pub fn remote_app_command_reply() -> String {
    String::from("remote:app-command-reply")
}

// REMOTE_REQUEST_CHANNELS (remote-channels.ts:9-49), in order
pub fn remote_request_channels() -> Vec<String> {
    let table: [&str; 39] = [
        "remote:file-info", "remote:speech", "remote:export-session", "remote:export-delegation",
        "remote:export-note", "remote:export-browser-record", "remote:editors", "remote:open-in-editor",
        "remote:version-copy", "remote:host-admin", "remote:screen-settings", "remote:save-file",
        "remote:export-session-to", "remote:save-diagnostics", "remote:attach-pc-files", "remote:logs",
        "remote:restart", "remote:update", "remote:update-apply", "remote:browser", "remote:backup",
        "remote:restore-inspect", "remote:restore", "remote:last-restore", "remote:import-inspect",
        "remote:import-run", "remote:browse", "remote:pick", "remote:pc-presence", "remote:theme-asset-read",
        "remote:theme-read", "remote:theme-transfer", "remote:theme-request", "remote:theme-package",
        "remote:app-command-reply", "internal:dictation", "internal:canvas-source", "internal:file-source",
        "internal:commit-upload",
    ];
    let mut out: Vec<String> = Vec::with_capacity(39);
    let mut i = 0;
    while i < 39 {
        out.push(String::from(table[i]));
        i += 1;
    }
    out
}

// (REMOTE_REQUEST_CHANNELS as readonly string[]).includes(name)
pub fn is_remote_request_channel(name: &str) -> bool {
    let table: [&str; 39] = [
        "remote:file-info", "remote:speech", "remote:export-session", "remote:export-delegation",
        "remote:export-note", "remote:export-browser-record", "remote:editors", "remote:open-in-editor",
        "remote:version-copy", "remote:host-admin", "remote:screen-settings", "remote:save-file",
        "remote:export-session-to", "remote:save-diagnostics", "remote:attach-pc-files", "remote:logs",
        "remote:restart", "remote:update", "remote:update-apply", "remote:browser", "remote:backup",
        "remote:restore-inspect", "remote:restore", "remote:last-restore", "remote:import-inspect",
        "remote:import-run", "remote:browse", "remote:pick", "remote:pc-presence", "remote:theme-asset-read",
        "remote:theme-read", "remote:theme-transfer", "remote:theme-request", "remote:theme-package",
        "remote:app-command-reply", "internal:dictation", "internal:canvas-source", "internal:file-source",
        "internal:commit-upload",
    ];
    let mut i = 0;
    while i < table.len() {
        if name == table[i] {
            return true;
        }
        i += 1;
    }
    false
}

// DOOR_ACTIONS (remote-channels.ts:54-62), in order
pub fn door_actions() -> Vec<String> {
    let table: [&str; 7] = [
        "device.list", "device.rename", "device.rename-other", "device.lower-permission", "device.revoke",
        "remote.disable", "remote.status",
    ];
    let mut out: Vec<String> = Vec::with_capacity(7);
    let mut i = 0;
    while i < 7 {
        out.push(String::from(table[i]));
        i += 1;
    }
    out
}

// (DOOR_ACTIONS as readonly string[]).includes(name)
pub fn is_door_action(name: &str) -> bool {
    let table: [&str; 7] = [
        "device.list", "device.rename", "device.rename-other", "device.lower-permission", "device.revoke",
        "remote.disable", "remote.status",
    ];
    let mut i = 0;
    while i < table.len() {
        if name == table[i] {
            return true;
        }
        i += 1;
    }
    false
}

// HOST_ADMIN_ACTIONS (host-admin.ts:3-28) as the callers read it: None when not an own key (src/host/request-gate.ts:203,
// src/host/remote-channels/host-admin.ts:64 and src/desktop/guest-mode.ts:1214 use hasOwnProperty / Object.hasOwn).
// One table per level, as root.pruv (LMAPPLAN136-G1).
pub fn host_admin_level(action: &str) -> Option<AdminLevel> {
    let views: [&str; 5] = [
        "status", "audit-list", "tailscale-serve-state", "cli-status", "people-list",
    ];
    let changes: [&str; 17] = [
        "org-policy", "oidc-set", "oidc-remove", "oidc-test", "audit-export", "host-options", "revoke-all",
        "pairing-code", "tailscale-serve", "cli-install", "cli-uninstall", "invite-create", "invite-revoke",
        "person-set-role", "person-set-run", "person-remove-project", "person-remove",
    ];
    let mut i = 0;
    while i < views.len() {
        if action == views[i] {
            return Some(AdminLevel::View);
        }
        i += 1;
    }
    let mut j = 0;
    while j < changes.len() {
        if action == changes[j] {
            return Some(AdminLevel::Change);
        }
        j += 1;
    }
    None
}
