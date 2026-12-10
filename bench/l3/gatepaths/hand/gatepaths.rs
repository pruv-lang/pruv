// LMAP-UP / LMAP-YR hand Rust (written first): Lair dc75b4738 src/host/request-gate.ts, the pure decisions: read-action grade,
// remote channel grade table (REMOTE_CHANNEL_GROUPS with the spread tables resolved, later row wins), registered-channel
// check, AI app-action verdict, participant tables, path key / virtual root / hide / reveal per string, project-root
// check, AI sender title clip. root.pruv has the same fns in the same order. Bytes are walked as u8 with usize positions
// (LMAPHE-S1). The host keeps `walk`, the deps callbacks, the Error building and the async plumbing (README.md).

fn same(a: &str, b: &str) -> bool {
    a == b
}

// ---------------------------------------------------------------- copied callees
// bench/l3/reach hand/reach.rs `Group`, `view_kind`, `read_mark_kind`, `classify_app_request_kind`: logic unchanged; the
// `view_kind` table holds the 70 names of the pin, the same 70 reach (LMAP-YM) holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group { View, Change, ReadMark, PcLook }

fn view_kind(kind: &str) -> bool {
    let names: [&str; 70] = [
        "transfer-inspect", "snapshot", "check-engine", "check-limits", "local-model-scan", "system-resources",
        "worktree-status", "worktree-list", "folder-status", "worktree-prep-view", "branch-view",
        "worktree-merge-view", "copy-view", "inspect-folder-scope", "inspect-imported-folders",
        "list-chat-folder-projects", "request-receipt", "list-prepared", "list-prepared-all", "command-allows-list",
        "browser-capture", "session-images", "source-view", "session-children", "local-handoff-draft",
        "reply-summary-list", "reply-summary-get", "reply-summary-settings", "pane-sets-read", "role-policy-read",
        "new-chat-default-read", "engine-auto-update-state", "auto-compact-read", "recovery-read", "schedule-list",
        "list-effects", "schedule-local-log", "task-state-get", "task-state-detail-get", "task-dry-run-get",
        "task-shot-get", "skills-list", "lair-custom-skills-list", "skills-off-list", "delegation-view",
        "delegation-steer-text", "cli-overview", "engine-import-sources", "engine-import-list",
        "migrate-scan-start", "migrate-scan-read", "migrate-scan-continue", "migrate-scan-cancel",
        "migrate-scan-main", "migrate-work-threads", "migrate-work-checkup", "migrate-work-rule",
        "migrate-mcp-scan", "migrate-rules-scan", "migrate-rules-preview", "migrate-memory-scan",
        "migrate-memory-paste", "migrate-archive-sources", "migrate-archive-conversations", "migrate-archive-read",
        "migrate-run-read", "migrate-history", "migrate-undo-preview", "import-summary-preview",
        "import-card-folder",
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

pub fn classify_app_request_kind(kind: &str) -> Group {
    if view_kind(kind) {
        return Group::View;
    }
    if read_mark_kind(kind) {
        return Group::ReadMark;
    }
    Group::Change
}

// HOST_ADMIN_ACTIONS: None when not an own key, else 'view' / 'change' (bench/l3/gatetables `host_admin_level`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access { View, Change }

pub fn host_admin_level(action: &str) -> Option<Access> {
    let keys: [&str; 22] = [
        "status", "audit-list", "org-policy", "oidc-set", "oidc-remove", "oidc-test", "audit-export", "host-options",
        "revoke-all", "pairing-code", "tailscale-serve-state", "tailscale-serve", "cli-status", "cli-install",
        "cli-uninstall", "people-list", "invite-create", "invite-revoke", "person-set-role", "person-set-run",
        "person-remove-project", "person-remove",
    ];
    let change: [bool; 22] = [
        false, false, true, true, true, true, true, true, true, true, false, true, false, true, true, false, true, true,
        true, true, true, true,
    ];
    let mut i = 0;
    while i < keys.len() {
        if action == keys[i] {
            if change[i] {
                return Some(Access::Change);
            }
            return Some(Access::View);
        }
        i += 1;
    }
    None
}

fn starts(kind: &str, lit: &str) -> bool {
    kind.as_bytes().starts_with(lit.as_bytes())
}

// ---------------------------------------------------------------- readAction
// request-gate.ts:127-136. `preview` is `action.mode === 'preview'`.
pub fn read_action(kind: &str, preview: bool) -> Group {
    if same(kind, "scripts") || same(kind, "exists") {
        return Group::View;
    }
    if same(kind, "replace") && preview {
        return Group::View;
    }
    let prefixes: [&str; 11] = ["list", "read", "get", "search", "tree", "locate", "find", "status", "preview", "quick", "open"];
    let mut i = 0;
    while i < prefixes.len() {
        if starts(kind, prefixes[i]) {
            return Group::View;
        }
        i += 1;
    }
    if same(kind, "check-ignored") {
        return Group::View;
    }
    Group::Change
}

// ---------------------------------------------------------------- REMOTE_CHANNEL_GROUPS (request-gate.ts:141-247)
fn view_channel(c: &str) -> bool {
    let names: [&str; 58] = [
    "lair:notes-list", "lair:note-read", "lair:notes-search", "lair:boards-list", "lair:board-read",
    "lair:board-clip-frames", "lair:read-handoff", "lair:read-compaction", "lair:read-delegation",
    "lair:read-delivery", "lair:read-turn", "lair:find-in-session", "lair:session-state", "lair:list-projects",
    "lair:list-tags", "lair:list-project-groups", "lair:list-attention", "lair:list-schedules",
    "lair:read-schedule", "lair:list-worktrees", "lair:list-chat-folders", "lair:list-delegations",
    "lair:list-children", "lair:list-account-models", "lair:read-sync", "lair:list-session-files",
    "lair:list-file-sessions", "lair:list-computers", "lair:list-effects", "lair:list-restore-leftovers",
    "lair:session-turns", "lair:read-rule-file", "lair:search-sessions", "lair:list-workspace-files",
    "lair:preview-file", "lair:file-thumbnail", "lair:file-media", "remote:file-info", "lair:file-canvas",
    "lair:canvas-internet", "internal:canvas-source", "internal:file-source", "remote:export-session",
    "remote:export-delegation", "remote:export-note", "remote:export-browser-record", "remote:editors",
    "remote:version-copy", "remote:last-restore", "lair:watch-workspace", "lair:watch-file",
    "lair:terminal-shells", "lair:terminal-list", "lair:terminal-status", "remote:pc-presence",
    "remote:theme-read", "remote:app-command-reply", "lair:terminal-command",
    ];
    let mut i = 0;
    while i < names.len() {
        if same(c, names[i]) {
            return true;
        }
        i += 1;
    }
    false
}

fn change_channel(c: &str) -> bool {
    let names: [&str; 66] = [
    "lair:note-save", "lair:note-delete", "lair:board-create", "lair:board-rename", "lair:board-duplicate",
    "lair:board-delete", "lair:board-add-text", "lair:board-move", "lair:board-save-text",
    "lair:board-delete-cards", "lair:board-restore-cards", "lair:board-transfer", "lair:board-attach",
    "lair:board-set-thumb", "lair:board-capture-screen", "lair:board-record", "lair:board-record-stop",
    "lair:board-record-retry", "lair:board-record-cancel", "lair:board-open-capture-permission",
    "lair:save-capture", "lair:copy-capture", "lair:save-file-copy", "lair:save-version-copy",
    "lair:export-session", "lair:note-export", "lair:delegation-export", "lair:save-diagnostics",
    "lair:board-add-image", "lair:provider-key-clear", "lair:mcp-secret-clear", "lair:link-handler-set",
    "lair:remote-disable", "lair:remote-enable", "lair:browser-print", "lair:browser-pdf",
    "lair:records-backup", "lair:records-import", "lair:save-draft", "lair:remove-unused-files",
    "lair:remove-restore-leftover", "lair:write-rule-file", "lair:attach-text", "internal:dictation",
    "internal:commit-upload", "remote:open-in-editor", "remote:save-file", "remote:export-session-to",
    "remote:save-diagnostics", "remote:attach-pc-files", "remote:restart", "remote:update-apply",
    "remote:backup", "remote:restore-inspect", "remote:restore", "remote:import-inspect", "remote:import-run",
    "remote:pick", "lair:attach-workspace-files", "lair:attach-folder-files", "remote:theme-asset-read",
    "remote:theme-transfer", "remote:theme-request", "remote:theme-package", "lair:terminal-create",
    "lair:terminal-kill",
    ];
    let mut i = 0;
    while i < names.len() {
        if same(c, names[i]) {
            return true;
        }
        i += 1;
    }
    false
}

fn pc_look_channel(c: &str) -> bool {
    let names: [&str; 9] = [
    "lair:capture-state", "lair:board-list-windows", "lair:records-import-inspect", "lair:records-result",
    "lair:records-restore-inspect", "lair:build-diagnostics", "remote:logs", "remote:browse", "lair:list-folder",
    ];
    let mut i = 0;
    while i < names.len() {
        if same(c, names[i]) {
            return true;
        }
        i += 1;
    }
    false
}

fn app_view_channel(c: &str) -> bool {
    let names: [&str; 27] = [
    "lair:browser-attach-check", "lair:browser-login-states", "lair:browser-vault-list",
    "lair:browser-profile-get", "lair:browser-profile-fill-preview", "lair:browser-import-sources",
    "lair:host-admin-policy", "lair:host-admin-audit", "lair:runner-status", "lair:update-status",
    "lair:ui-theme", "lair:close-behavior", "lair:capture-shortcut-get", "lair:provider-key-status",
    "lair:mcp-secret-status", "lair:browser-storage-mode", "lair:remote-devices", "lair:remote-tailscale-state",
    "lair:remote-ssh-status", "lair:remote-ssh-keys", "lair:remote-cloudflare-status", "lair:remote-status",
    "lair:remote-check", "lair:remote-ssh-public-key", "lair:dictation-model-status", "lair:theme-asset-stage",
    "lair:theme-import-file-inspect",
    ];
    let mut i = 0;
    while i < names.len() {
        if same(c, names[i]) {
            return true;
        }
        i += 1;
    }
    false
}

fn app_change_channel(c: &str) -> bool {
    let names: [&str; 74] = [
    "lair:browser-attach-image", "lair:browser-attach-tab", "lair:browser-continue-certificate",
    "lair:browser-share", "lair:browser-takeover", "lair:browser-allow-blocked",
    "lair:browser-permission-answer", "lair:browser-login-answer", "lair:browser-vault-delete",
    "lair:browser-vault-code", "lair:browser-vault-code-remove", "lair:browser-profile-save",
    "lair:browser-profile-remove", "lair:browser-profile-fill", "lair:browser-import-pick",
    "lair:browser-import-start", "lair:browser-import-delete-file", "lair:provider-key-set",
    "lair:mcp-secret-set", "lair:remote-connect", "lair:remote-ssh-register",
    "lair:remote-cloudflare-save-token", "lair:records-restore", "lair:restart", "lair:update-apply",
    "lair:restart-cancel", "lair:remote-device-full", "lair:remote-screen-on", "lair:remote-secure-screen-on",
    "lair:remote-pairing-code", "lair:remote-reconnect", "lair:remote-update-address", "lair:remote-reregister",
    "lair:host-admin-policy-set", "lair:host-admin-oidc-set", "lair:host-admin-oidc-remove",
    "lair:host-admin-oidc-test", "lair:browser-import-cancel", "lair:runner-register",
    "lair:set-close-behavior", "lair:capture-shortcut-set", "lair:update-check", "lair:update-download",
    "lair:update-cancel", "lair:remote-device-rename", "lair:remote-device-view-only",
    "lair:remote-device-revoke", "lair:remote-screen-off", "lair:remote-screen-kick", "lair:remote-host-rename",
    "lair:remote-tailscale-serve", "lair:remote-tailscale-up", "lair:remote-ssh-enable",
    "lair:remote-ssh-allow-network", "lair:remote-ssh-key-add", "lair:remote-ssh-key-remove",
    "lair:remote-ssh-connect", "lair:remote-cloudflare-install", "lair:remote-cloudflare-login",
    "lair:remote-cloudflare-create", "lair:remote-cloudflare-start", "lair:remote-cloudflare-stop",
    "lair:remote-cloudflare-delete", "lair:remote-host-options", "lair:remote-device-revoke-all",
    "lair:remote-host-forget", "lair:remote-ssh-key-create", "lair:remote-open-permission-settings",
    "lair:remote-secure-screen-off", "lair:dictation-model-download", "lair:dictation-model-delete",
    "lair:dictation-model-cancel", "lair:theme-export-file", "lair:theme-import-file",
    ];
    let mut i = 0;
    while i < names.len() {
        if same(c, names[i]) {
            return true;
        }
        i += 1;
    }
    false
}

// Host-passed argument facts of one channel call: `kind` is `String(arg?.kind ?? '')` of the request / action value (None
// = absent), `action` the `request.action` text, `mode` the `action.mode` text, `raised` / `changes_raised` the
// request-raise verdicts (bench/l3/raiseverdict), `browser_view` REMOTE_BROWSER_VIEW_ACTIONS.has(action) (not ported),
// `prevent_sleep_set` is `request.preventSleep !== undefined`.
pub struct Args {
    pub kind: Option<String>,
    pub action: Option<String>,
    pub mode: Option<String>,
    pub raised: bool,
    pub changes_raised: bool,
    pub prevent_sleep_set: bool,
    pub browser_view: bool,
}

fn kind_group(a: &Args) -> Group {
    match &a.kind {
        Some(k) => classify_app_request_kind(k),
        None => classify_app_request_kind(""),
    }
}

fn kind_read(a: &Args, preview: bool) -> Group {
    match &a.kind {
        Some(k) => read_action(k, preview),
        None => read_action("", preview),
    }
}

fn kind_is(a: &Args, lit: &str) -> bool {
    match &a.kind {
        Some(k) => same(k, lit),
        None => false,
    }
}

fn action_is(a: &Args, lit: &str) -> bool {
    match &a.action {
        Some(k) => same(k, lit),
        None => false,
    }
}

fn mode_preview(a: &Args) -> bool {
    match &a.mode {
        Some(m) => same(m, "preview"),
        None => false,
    }
}

fn admin_view(a: &Args) -> bool {
    let level = match &a.kind {
        Some(k) => host_admin_level(k),
        None => host_admin_level(""),
    };
    match level {
        Some(l) => l == Access::View,
        None => false,
    }
}

fn view_or_change(view: bool) -> Group {
    if view { Group::View } else { Group::Change }
}

// the rows that are functions of the host arg facts (14 of them); None when `channel` is not one of them
fn fn_row_group(channel: &str, a: &Args) -> Option<Group> {
    if same(channel, "lair:request") {
        if a.raised {
            return Some(Group::Change);
        }
        return Some(kind_group(a));
    }
    if same(channel, "lair:common-rules") || same(channel, "lair:memory") || same(channel, "lair:common-memory")
        || same(channel, "lair:project-rules") || same(channel, "lair:project-files") {
        return Some(kind_read(a, mode_preview(a)));
    }
    if same(channel, "lair:comments") {
        return Some(view_or_change(kind_is(a, "list") || kind_is(a, "counts")));
    }
    if same(channel, "lair:coedit") {
        return Some(view_or_change(kind_is(a, "open") || kind_is(a, "pull") || kind_is(a, "presence") || kind_is(a, "close")));
    }
    if same(channel, "lair:changes") {
        if a.changes_raised {
            return Some(Group::Change);
        }
        return Some(kind_read(a, mode_preview(a)));
    }
    if same(channel, "remote:speech") {
        return Some(view_or_change(kind_is(a, "status")));
    }
    if same(channel, "remote:host-admin") {
        return Some(view_or_change(admin_view(a)));
    }
    if same(channel, "remote:screen-settings") {
        return Some(view_or_change(!kind_is(a, "set")));
    }
    if same(channel, "remote:update") {
        return Some(view_or_change(action_is(a, "status")));
    }
    if same(channel, "remote:browser") {
        return Some(view_or_change(a.browser_view));
    }
    None
}

// the rows with a fixed grade
fn static_group(channel: &str) -> Option<Group> {
    if view_channel(channel) {
        return Some(Group::View);
    }
    if change_channel(channel) {
        return Some(Group::Change);
    }
    if pc_look_channel(channel) {
        return Some(Group::PcLook);
    }
    None
}

// channelGroup (request-gate.ts:274-278)
pub fn channel_group(channel: &str, a: &Args) -> Option<Group> {
    if let Some(g) = fn_row_group(channel, a) {
        return Some(g);
    }
    static_group(channel)
}

// isRegisteredRemoteChannel (request-gate.ts:280-282)
pub fn is_registered(channel: &str) -> bool {
    let none = Args { kind: None, action: None, mode: None, raised: false, changes_raised: false, prevent_sleep_set: false, browser_view: false };
    fn_row_group(channel, &none).is_some() || static_group(channel).is_some()
}

// ---------------------------------------------------------------- AI app actions (request-gate.ts:250-272, 611-622)
// AI_APP_CHANNEL_GRADES entries that the table above does not shadow (the verdict reads channelGroup first)
fn ai_app_grade(channel: &str) -> Option<Group> {
    if app_view_channel(channel) {
        return Some(Group::View);
    }
    if app_change_channel(channel) {
        return Some(Group::Change);
    }
    None
}

// AI_APP_REMOTE_ONLY_IF: true when the channel has an entry and its check fails (the app action is pc-only)
fn remote_only_blocked(channel: &str, phone: bool, web_trusted: bool, a: &Args) -> bool {
    if same(channel, "lair:dictation-model-download") || same(channel, "lair:dictation-model-delete") || same(channel, "lair:dictation-model-cancel") {
        return !(phone || web_trusted);
    }
    if same(channel, "lair:remote-host-options") {
        return a.prevent_sleep_set;
    }
    same(channel, "lair:remote-check") || same(channel, "lair:remote-host-forget") || same(channel, "lair:remote-ssh-public-key")
        || same(channel, "lair:remote-ssh-key-create") || same(channel, "lair:remote-open-permission-settings")
        || same(channel, "lair:remote-secure-screen-off") || same(channel, "lair:remote-enable")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict { Pass, Participant, UnknownAction, ViewOnly, PcOnly }

// assertAppActionChannel + assertRemoteChannelRules as one verdict. The host calls `assertRemoteRegistryContext` between the
// Participant and the other verdicts (README.md).
pub fn app_action_verdict(remote: bool, participant: bool, full: bool, phone: bool, web_trusted: bool, channel: &str, a: &Args) -> Verdict {
    if !remote {
        return Verdict::Pass;
    }
    if participant {
        return Verdict::Participant;
    }
    let group = match channel_group(channel, a) {
        Some(g) => g,
        None => match ai_app_grade(channel) {
            Some(g) => g,
            None => return Verdict::UnknownAction,
        },
    };
    if !full && group != Group::View {
        return Verdict::ViewOnly;
    }
    if remote_only_blocked(channel, phone, web_trusted, a) {
        return Verdict::PcOnly;
    }
    Verdict::Pass
}

// outsideRecordsRefused (request-gate.ts:121)
pub fn outside_refused(full: bool, participant: bool) -> bool {
    !full || participant
}

// ---------------------------------------------------------------- participant tables (request-gate.ts:647-655)
pub fn is_run_kind(kind: &str) -> bool {
    same(kind, "create-session") || same(kind, "send") || same(kind, "stop") || same(kind, "participant-key")
}

pub fn is_run_provider(name: &str) -> bool {
    same(name, "anthropic") || same(name, "openai")
}

pub fn is_session_read(channel: &str) -> bool {
    same(channel, "lair:session-state") || same(channel, "lair:session-turns") || same(channel, "lair:find-in-session")
}

pub fn is_file_target(channel: &str) -> bool {
    same(channel, "lair:preview-file") || same(channel, "lair:file-thumbnail") || same(channel, "lair:file-media") || same(channel, "internal:file-source")
}

pub fn is_project_view_action(action: &str) -> bool {
    same(action, "list-dir") || same(action, "read-text") || same(action, "search") || same(action, "quick-open") || same(action, "locate") || same(action, "exists")
}

pub fn is_project_edit_action(action: &str) -> bool {
    same(action, "write-text") || same(action, "create") || same(action, "rename") || same(action, "trash")
}

pub fn is_collab_channel(channel: &str) -> bool {
    same(channel, "lair:comments") || same(channel, "lair:coedit")
}

// ---------------------------------------------------------------- path keys (request-gate.ts:676-678)
pub fn content_key(key: &str) -> bool {
    same(key, "text") || same(key, "after") || same(key, "lineText") || same(key, "replacement") || same(key, "query")
        || same(key, "include") || same(key, "exclude")
}

fn lower(c: u8) -> u8 {
    if c >= 65 && c <= 90 { c + 32 } else { c }
}

// the ASCII case-folded text `lit` (lower case) sits at `i`
fn has_at(s: &[u8], i: usize, lit: &str) -> bool {
    let l = lit.as_bytes();
    if i + l.len() > s.len() {
        return false;
    }
    let mut k = 0;
    while k < l.len() {
        if lower(s[i + k]) != l[k] {
            return false;
        }
        k += 1;
    }
    true
}

// /path|abs|real|root|folder|dir|files?$|existing|from|to$/i
pub fn path_key(key: &str) -> bool {
    let s = key.as_bytes();
    let n = s.len();
    let mut i = 0;
    while i < n {
        let c = lower(s[i]);
        let hit = match c {
            112 => has_at(s, i, "path"),
            97 => has_at(s, i, "abs"),
            114 => has_at(s, i, "real") || has_at(s, i, "root"),
            102 => has_at(s, i, "folder") || has_at(s, i, "from") || (i + 4 == n && has_at(s, i, "file")) || (i + 5 == n && has_at(s, i, "files")),
            100 => has_at(s, i, "dir"),
            101 => has_at(s, i, "existing"),
            116 => i + 2 == n && has_at(s, i, "to"),
            _ => false,
        };
        if hit {
            return true;
        }
        i += 1;
    }
    false
}

fn is_sep(c: u8) -> bool {
    c == 47 || c == 92
}

// /^(?:\/|[A-Za-z]:[\\/]|\\\\)/
fn absolute_look(s: &[u8]) -> bool {
    let n = s.len();
    if n >= 1 && s[0] == 47 {
        return true;
    }
    if n >= 3 && ((s[0] >= 65 && s[0] <= 90) || (s[0] >= 97 && s[0] <= 122)) && s[1] == 58 && (s[2] == 92 || s[2] == 47) {
        return true;
    }
    n >= 2 && s[0] == 92 && s[1] == 92
}

// `.replace(/[\\/]+$/, '')`: the end of the text without its trailing separators
fn strip_end(s: &[u8]) -> usize {
    let mut e = s.len();
    while e > 0 && is_sep(s[e - 1]) {
        e -= 1;
    }
    e
}

// out + t[lo..hi]
fn push_range(out: &mut String, t: &str, lo: usize, hi: usize) {
    if lo < hi {
        out.push_str(&t[lo..hi]);
    }
}

// `/shared/<id>/<last non-empty segment of the path, or project>`
pub fn virtual_root(id: &str, path: &str) -> String {
    let p = path.as_bytes();
    let e = strip_end(p);
    let mut s = e;
    while s > 0 && !is_sep(p[s - 1]) {
        s -= 1;
    }
    let mut out = String::with_capacity(10 + id.len() + (e - s).max(7));
    push_range(&mut out, "/shared/", 0, 8);
    push_range(&mut out, id, 0, id.len());
    push_range(&mut out, "/", 0, 1);
    if e == 0 {
        push_range(&mut out, "project", 0, 7);
    } else {
        push_range(&mut out, path, s, e);
    }
    out
}

pub struct Proj {
    pub id: String,
    pub path: String,
    pub real_path: String,
}

pub struct Root {
    pub root: String,
    pub virt: String,
}

// UTF-16 length of a UTF-8 text (JS `.length`)
fn units(s: &str) -> usize {
    let mut n = 0;
    for &b in s.as_bytes() {
        if b < 128 || b >= 192 {
            n += 1;
            if b >= 240 {
                n += 1;
            }
        }
    }
    n
}

// the sort key of the roots: longer first, ties keep their place (stable sort)
fn longer_first(a: &Root, b: &Root) -> std::cmp::Ordering {
    units(&b.root).cmp(&units(&a.root))
}

fn own(text: &str) -> String {
    text.to_string()
}

// the text without its trailing separators
fn cut_end(t: &str) -> String {
    let e = strip_end(t.as_bytes());
    let mut out = String::new();
    push_range(&mut out, t, 0, e);
    out
}

// the `roots` of hideProjectPaths (request-gate.ts:703-704): path and realPath deduped, trailing separators cut
pub fn hide_roots(projects: &[Proj]) -> Vec<Root> {
    let mut out: Vec<Root> = Vec::with_capacity(projects.len() * 2);
    for p in projects {
        let virt = virtual_root(&p.id, &p.path);
        out.push(Root { root: cut_end(&p.path), virt: own(&virt) });
        if !same(&p.path, &p.real_path) {
            out.push(Root { root: cut_end(&p.real_path), virt });
        }
    }
    out.sort_by(longer_first);
    out
}

// the root text sits at i (i + root.len() <= t.len())
fn match_at(t: &[u8], i: usize, r: &[u8]) -> bool {
    let mut k = 0;
    while k < r.len() {
        if t[i + k] != r[k] {
            return false;
        }
        k += 1;
    }
    true
}

// text.split(root).join(virt) for a non-empty root
fn replace_all(text: &str, root: &str, virt: &str) -> String {
    let t = text.as_bytes();
    let r = root.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    let mut i = 0;
    while i + r.len() <= t.len() {
        if match_at(t, i, r) {
            push_range(&mut out, text, from, i);
            push_range(&mut out, virt, 0, virt.len());
            i += r.len();
            from = i;
        } else {
            i += 1;
        }
    }
    push_range(&mut out, text, from, t.len());
    out
}

fn contains_at_all(text: &str, root: &str) -> bool {
    let t = text.as_bytes();
    let r = root.as_bytes();
    let mut i = 0;
    while i + r.len() <= t.len() {
        if match_at(t, i, r) {
            return true;
        }
        i += 1;
    }
    false
}

// the rest of a path after the root and its separator, with each `\` turned into `/`
fn slashed(out: String, t: &str, from: usize) -> String {
    let mut o = out;
    let b = t.as_bytes();
    let mut start = from;
    let mut i = from;
    while i < b.len() {
        if b[i] == 92 {
            push_range(&mut o, t, start, i);
            push_range(&mut o, "/", 0, 1);
            start = i + 1;
        }
        i += 1;
    }
    push_range(&mut o, t, start, b.len());
    o
}

// the per-string decision of hideProjectPaths (request-gate.ts:705-716); `key` is the walk key ('' at the top)
pub fn hide_text(text: &str, key: &str, roots: &[Root]) -> String {
    let pk = path_key(key);
    if !key.is_empty() && !pk {
        let mut out = text.to_string();
        for r in roots {
            if !r.root.is_empty() && contains_at_all(&out, &r.root) {
                let next = replace_all(&out, &r.root, &r.virt);
                out = next;
            }
        }
        return out;
    }
    for r in roots {
        if same(text, &r.root) {
            return own(&r.virt);
        }
        let rl = r.root.len();
        if text.len() > rl && starts(text, &r.root) && is_sep(text.as_bytes()[rl]) {
            let mut out = String::new();
            push_range(&mut out, &r.virt, 0, r.virt.len());
            push_range(&mut out, "/", 0, 1);
            return slashed(out, text, rl + 1);
        }
    }
    if pk && absolute_look(text.as_bytes()) && !starts(text, "/shared/") {
        return String::new();
    }
    text.to_string()
}

// the per-string decision of revealProjectPaths (request-gate.ts:692-700)
pub fn reveal_text(text: &str, key: &str, projects: &[Proj]) -> String {
    if !path_key(key) {
        return text.to_string();
    }
    for p in projects {
        let virt = virtual_root(&p.id, &p.path);
        if same(text, &virt) {
            return own(&p.path);
        }
        let vl = virt.len();
        if text.len() > vl && starts(text, &virt) && text.as_bytes()[vl] == 47 {
            let e = strip_end(p.path.as_bytes());
            let mut has_back = false;
            let mut has_fwd = false;
            for &b in p.path.as_bytes() {
                if b == 92 {
                    has_back = true;
                } else if b == 47 {
                    has_fwd = true;
                }
            }
            let mut out = String::new();
            push_range(&mut out, &p.path, 0, e);
            if has_back && !has_fwd {
                push_range(&mut out, "\\", 0, 1);
            } else {
                push_range(&mut out, "/", 0, 1);
            }
            push_range(&mut out, text, vl + 1, text.len());
            return out;
        }
    }
    text.to_string()
}

// isProjectRoot (request-gate.ts:658): no text, or only empty / "." pieces between separators
pub fn is_project_root(path: &Option<String>) -> bool {
    match path {
        Some(p) => dots_only(p),
        None => true,
    }
}

fn dots_only(text: &str) -> bool {
    let p = text.as_bytes();
    let mut i = 0;
    while i < p.len() {
        if is_sep(p[i]) {
            i += 1;
        } else {
            let mut j = i;
            while j < p.len() && !is_sep(p[j]) {
                j += 1;
            }
            if j - i != 1 || p[i] != 46 {
                return false;
            }
            i = j;
        }
    }
    true
}

// ---------------------------------------------------------------- takeAiSender title clip (request-gate.ts:74-81)
// Byte length of a JS white space / line terminator char starting at k, 0 if none (bench/l3/hostcli, unchanged).
fn space_at(t: &[u8], k: usize) -> usize {
    let n = t.len();
    let c = t[k];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if c == 194 && k + 1 < n && t[k + 1] == 160 { return 2; }
    if k + 2 < n {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        { return 3; }
    }
    0
}

// Byte length of a JS white space / line terminator char ending at hi (lo < hi), 0 if none (bench/l3/hostcli, unchanged).
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if hi - lo >= 2 && t[hi - 2] == 194 && c == 160 { return 2; }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226 && d == 128 && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        { return 3; }
    }
    0
}

// JS `trim()` (bench/l3/hostcli, unchanged)
fn js_trimmed(text: &str) -> &str {
    let t = text.as_bytes();
    let mut lo = 0;
    while lo < t.len() {
        let w = space_at(t, lo);
        if w == 0 { break; }
        lo += w;
    }
    let mut hi = t.len();
    while hi > lo {
        let w = space_before(t, lo, hi);
        if w == 0 { break; }
        hi -= w;
    }
    &text[lo..hi]
}

// `title.trim().slice(0, max)` of a string `sessionTitle`; None when the clip is empty (the `{}` case). `max` counts UTF-16
// units; a cut that would split a surrogate pair drops the whole char (KD-1: JS keeps the lone high surrogate).
pub fn clip_title(title: &Option<String>, max: usize) -> Option<String> {
    match title {
        Some(t) => clip_text(js_trimmed(t), max),
        None => None,
    }
}

fn clip_text(t: &str, max: usize) -> Option<String> {
    let b = t.as_bytes();
    let mut i = 0;
    let mut u = 0;
    while i < b.len() {
        let c = b[i];
        let mut w = 1;
        let mut l = 1;
        if c >= 240 {
            w = 2;
            l = 4;
        } else if c >= 224 {
            l = 3;
        } else if c >= 128 {
            l = 2;
        }
        if u + w > max {
            break;
        }
        if l > b.len() - i {
            l = b.len() - i;
        }
        u += w;
        i += l;
    }
    if i == 0 {
        return None;
    }
    let mut out = String::new();
    push_range(&mut out, t, 0, i);
    Some(out)
}
