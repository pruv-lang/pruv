// LMAP-CH hand Rust: the remote gate tables of Lair src/shared/remote-channels.ts and src/shared/host-admin.ts
// (commit cabeafa5), the shape reference for root.pruv. Each table is one fixed `[&str; N]` local, and the lookups
// compare the name against its entries directly in one loop (STRCOPY-F1: no per-element text-fn call, no HashSet).

// REMOTE_APP_COMMAND_REPLY (remote-channels.ts:6)
pub fn remote_app_command_reply() -> String {
    String::from("remote:app-command-reply")
}

// REMOTE_REQUEST_CHANNELS.length (remote-channels.ts:9-47)
pub fn remote_request_channel_count() -> i64 {
    37
}

// REMOTE_REQUEST_CHANNELS[i], 0 <= i < 37
pub fn remote_request_channel_at(i: i64) -> String {
    let table: [&str; 37] = [
        "remote:file-info", "remote:speech", "remote:export-session", "remote:export-delegation", "remote:export-note",
        "remote:export-browser-record", "remote:editors", "remote:open-in-editor", "remote:version-copy",
        "remote:host-admin", "remote:screen-settings", "remote:save-file", "remote:export-session-to",
        "remote:save-diagnostics", "remote:attach-pc-files", "remote:logs", "remote:restart", "remote:update",
        "remote:update-apply", "remote:browser", "remote:backup", "remote:restore-inspect", "remote:restore",
        "remote:last-restore", "remote:import-inspect", "remote:import-run", "remote:browse", "remote:pick",
        "remote:pc-presence", "remote:theme-asset-read", "remote:theme-read", "remote:theme-request",
        "remote:app-command-reply", "internal:dictation", "internal:canvas-source", "internal:file-source",
        "internal:commit-upload",
    ];
    String::from(table[i as usize])
}

// (REMOTE_REQUEST_CHANNELS as readonly string[]).includes(name)
pub fn is_remote_request_channel(name: &str) -> bool {
    let table: [&str; 37] = [
        "remote:file-info", "remote:speech", "remote:export-session", "remote:export-delegation", "remote:export-note",
        "remote:export-browser-record", "remote:editors", "remote:open-in-editor", "remote:version-copy",
        "remote:host-admin", "remote:screen-settings", "remote:save-file", "remote:export-session-to",
        "remote:save-diagnostics", "remote:attach-pc-files", "remote:logs", "remote:restart", "remote:update",
        "remote:update-apply", "remote:browser", "remote:backup", "remote:restore-inspect", "remote:restore",
        "remote:last-restore", "remote:import-inspect", "remote:import-run", "remote:browse", "remote:pick",
        "remote:pc-presence", "remote:theme-asset-read", "remote:theme-read", "remote:theme-request",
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

// DOOR_ACTIONS.length (remote-channels.ts:52-60)
pub fn door_action_count() -> i64 {
    7
}

// DOOR_ACTIONS[i], 0 <= i < 7
pub fn door_action_at(i: i64) -> String {
    let table: [&str; 7] = [
        "device.list", "device.rename", "device.rename-other", "device.lower-permission", "device.revoke",
        "remote.disable", "remote.status",
    ];
    String::from(table[i as usize])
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

// HOST_ADMIN_ACTIONS (host-admin.ts:3-28) as the callers read it: 0 when not an own key (request-gate.ts:203,
// remote-channels/host-admin.ts:64 and guest-mode.ts:1212 use hasOwnProperty / Object.hasOwn), 1 'view', 2 'change'.
pub fn host_admin_level(action: &str) -> i64 {
    let keys: [&str; 22] = [
        "status", "audit-list", "org-policy", "oidc-set", "oidc-remove", "oidc-test", "audit-export", "host-options",
        "revoke-all", "pairing-code", "tailscale-serve-state", "tailscale-serve", "cli-status", "cli-install",
        "cli-uninstall", "people-list", "invite-create", "invite-revoke", "person-set-role", "person-set-run",
        "person-remove-project", "person-remove",
    ];
    let levels: [i64; 22] = [1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 1, 2, 2, 1, 2, 2, 2, 2, 2, 2];
    let mut i = 0;
    while i < keys.len() {
        if action == keys[i] {
            return levels[i];
        }
        i += 1;
    }
    0
}
