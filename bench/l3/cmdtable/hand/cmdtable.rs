// LMAP-DG hand Rust: the command table of Lair src/shared/commands.ts (commit 125f84be), the shape reference for
// root.pruv. The `as const` object table is parallel code-indexed tables (one fixed local array per field, index =
// table order); the string unions are i64 codes; the `COMMAND_INFO` record lookup is one walk over the id table; the
// nested `MenuEntry` union is a flat i64 entry code table. Constants are fns.
//
// Codes: group 0 go, 1 chat, 2 pane, 3 view, 4 project, 5 settings, 6 help (= COMMAND_GROUP_ORDER);
// runs 0 screen, 1 main; target 0 window, 1 data; ai 0 view, 1 setting, 2 read, 3 change, 4 closed (ScreenCommandAi);
// menu mode 0 local, 1 remote; menu entry >= 0 command index, -1 '-', -2 sub start, -3 sub end,
// -10 - r 'role:' r (0 undo, 1 redo, 2 cut, 3 copy, 4 paste, 5 selectAll, 6 minimize).

// COMMAND_TABLE.length (commands.ts:51-292)
pub fn command_count() -> i64 {
    182
}

// COMMAND_GROUP_ORDER.length (commands.ts:9)
pub fn group_order_count() -> i64 {
    7
}

// COMMAND_GROUP_ORDER[k], 0 <= k < 7, as a group code
pub fn group_order_at(k: i64) -> i64 {
    let order: [i64; 7] = [0, 1, 2, 3, 4, 5, 6];
    order[k as usize]
}

// the CommandGroup text of a group code (the host builds `commands.group.<group>` from it)
pub fn group_name(g: i64) -> String {
    let names: [&str; 7] = ["go", "chat", "pane", "view", "project", "settings", "help"];
    String::from(names[g as usize])
}

// COMMAND_TABLE[i].id, 0 <= i < N
pub fn command_id(i: i64) -> String {
    let ids: [&str; 182] = [
        "command-palette", "go-home", "toggle-sidebar", "focus-composer", "workspace-1", "workspace-2", "workspace-3",
        "workspace-4", "workspace-5", "workspace-6", "workspace-7", "workspace-8", "workspace-9", "workspace-next",
        "workspace-previous", "focus-next-region", "focus-previous-region", "next-attention",
        "project-view-attention", "project-view-menu", "quick-open", "search-files", "next-tab", "previous-tab",
        "session-back", "session-forward", "close-tab", "close-window", "new-window", "open-computer-list",
        "switch-to-local", "new-chat", "role-policy-session", "delegate-direct", "temporary-chat", "stop-reply",
        "rename-chat", "copy-chat-name", "copy-chat-ref", "favorite-chat", "move-chat-folder", "export-chat",
        "share-chat", "restart-here", "mode-research", "mode-plan", "mode-run", "chat-approval-ask",
        "chat-approval-workspace", "chat-approval-full", "open-model-picker", "open-add-menu", "copy-last-reply",
        "reply.summarize", "find-in-chat", "find-next", "find-previous", "voice-chat", "dictation", "common-memory",
        "split", "split-down", "close-pane", "collapse-panes", "equalize-panes", "pane-focus-left",
        "pane-focus-right", "pane-focus-up", "pane-focus-down", "pane-swap-left", "pane-swap-right", "pane-swap-up",
        "pane-swap-down", "pane-zoom", "pane-last", "pane-sets", "pane-set-next", "pane-set-prev", "pane-set-last",
        "pane-set-new", "pane-set-move-left", "pane-set-move-right", "pane-set-1", "pane-set-2", "pane-set-3",
        "pane-set-4", "pane-set-5", "pane-set-6", "pane-set-7", "pane-set-8", "pane-set-9", "pane-leader",
        "file-library", "file-library-workspace", "file-library-session", "file-library-all", "file-library-filter",
        "attention", "schedule", "notepad", "board", "board-capture-area", "board-capture-window",
        "board-capture-display", "board-capture-lair-area", "board-capture-lair-screen", "board-record-web",
        "board-capture-browser", "board-capture-browser-area", "board-record-area", "board-record-window",
        "board-record-display", "board-new", "board-add-text", "theme-light", "theme-dark", "theme-system",
        "theme-custom-off", "theme-custom-next", "theme-custom-undo", "style-main", "style-line", "files-folder-view",
        "files-package-view", "status-bar", "open-resources", "md-change-next", "md-change-previous",
        "md-change-marks", "zoom-in", "zoom-out", "zoom-reset", "project-changes", "project-files", "project-search",
        "project-scripts", "project-browser", "project-sources", "issue-start", "terminal", "terminal-claude",
        "terminal-codex", "terminal-grok", "settings", "keyboard-shortcuts", "keyboard-cheatsheet",
        "settings-assistant", "settings-general", "check-local-providers", "settings-engines", "settings-mcp",
        "settings-skills", "settings-conversation", "settings-delegation", "settings-workspace", "settings-terminal",
        "settings-speech", "settings-remote", "settings-notify", "tool-ask-auto", "tool-ask-ask", "notify-os-on",
        "notify-os-off", "settings-data", "ui-language", "remote-connect", "remote-popover", "open-work-window",
        "backup", "restore", "import-lair", "diagnostics", "remote-backup", "remote-restore", "remote-import",
        "remote-restart", "remote-diagnostics", "remote-logs", "open-start-guide", "log-folder", "quit", "restart",
    ];
    String::from(ids[i as usize])
}

// COMMAND_INFO lookup (commands.ts:300) as the callers guard it (Object.hasOwn): the table index, -1 when unknown
pub fn command_index(id: &str) -> i64 {
    let ids: [&str; 182] = [
        "command-palette", "go-home", "toggle-sidebar", "focus-composer", "workspace-1", "workspace-2", "workspace-3",
        "workspace-4", "workspace-5", "workspace-6", "workspace-7", "workspace-8", "workspace-9", "workspace-next",
        "workspace-previous", "focus-next-region", "focus-previous-region", "next-attention",
        "project-view-attention", "project-view-menu", "quick-open", "search-files", "next-tab", "previous-tab",
        "session-back", "session-forward", "close-tab", "close-window", "new-window", "open-computer-list",
        "switch-to-local", "new-chat", "role-policy-session", "delegate-direct", "temporary-chat", "stop-reply",
        "rename-chat", "copy-chat-name", "copy-chat-ref", "favorite-chat", "move-chat-folder", "export-chat",
        "share-chat", "restart-here", "mode-research", "mode-plan", "mode-run", "chat-approval-ask",
        "chat-approval-workspace", "chat-approval-full", "open-model-picker", "open-add-menu", "copy-last-reply",
        "reply.summarize", "find-in-chat", "find-next", "find-previous", "voice-chat", "dictation", "common-memory",
        "split", "split-down", "close-pane", "collapse-panes", "equalize-panes", "pane-focus-left",
        "pane-focus-right", "pane-focus-up", "pane-focus-down", "pane-swap-left", "pane-swap-right", "pane-swap-up",
        "pane-swap-down", "pane-zoom", "pane-last", "pane-sets", "pane-set-next", "pane-set-prev", "pane-set-last",
        "pane-set-new", "pane-set-move-left", "pane-set-move-right", "pane-set-1", "pane-set-2", "pane-set-3",
        "pane-set-4", "pane-set-5", "pane-set-6", "pane-set-7", "pane-set-8", "pane-set-9", "pane-leader",
        "file-library", "file-library-workspace", "file-library-session", "file-library-all", "file-library-filter",
        "attention", "schedule", "notepad", "board", "board-capture-area", "board-capture-window",
        "board-capture-display", "board-capture-lair-area", "board-capture-lair-screen", "board-record-web",
        "board-capture-browser", "board-capture-browser-area", "board-record-area", "board-record-window",
        "board-record-display", "board-new", "board-add-text", "theme-light", "theme-dark", "theme-system",
        "theme-custom-off", "theme-custom-next", "theme-custom-undo", "style-main", "style-line", "files-folder-view",
        "files-package-view", "status-bar", "open-resources", "md-change-next", "md-change-previous",
        "md-change-marks", "zoom-in", "zoom-out", "zoom-reset", "project-changes", "project-files", "project-search",
        "project-scripts", "project-browser", "project-sources", "issue-start", "terminal", "terminal-claude",
        "terminal-codex", "terminal-grok", "settings", "keyboard-shortcuts", "keyboard-cheatsheet",
        "settings-assistant", "settings-general", "check-local-providers", "settings-engines", "settings-mcp",
        "settings-skills", "settings-conversation", "settings-delegation", "settings-workspace", "settings-terminal",
        "settings-speech", "settings-remote", "settings-notify", "tool-ask-auto", "tool-ask-ask", "notify-os-on",
        "notify-os-off", "settings-data", "ui-language", "remote-connect", "remote-popover", "open-work-window",
        "backup", "restore", "import-lair", "diagnostics", "remote-backup", "remote-restore", "remote-import",
        "remote-restart", "remote-diagnostics", "remote-logs", "open-start-guide", "log-folder", "quit", "restart",
    ];
    let mut i = 0;
    while i < ids.len() {
        if id == ids[i] {
            return i as i64;
        }
        i += 1;
    }
    -1
}

// COMMAND_TABLE[i].group
pub fn command_group(i: i64) -> i64 {
    let group: [i64; 182] = [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1,
        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6,
    ];
    group[i as usize]
}

// COMMAND_TABLE[i].runs
pub fn command_runs(i: i64) -> i64 {
    let runs: [i64; 182] = [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1,
    ];
    runs[i as usize]
}

// COMMAND_TABLE[i].target
pub fn command_target(i: i64) -> i64 {
    let target: [i64; 182] = [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1,
        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
        1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 1, 0,
        1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0,
    ];
    target[i as usize]
}

// COMMAND_TABLE[i].web
pub fn command_web(i: i64) -> bool {
    let web: [bool; 182] = [
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, false, false, false, false, false, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, false, false, false, false, false, false,
        false, false, false, true, true, true, true, true, true, true, true, true, true, false, false, false, true,
        true, true, true, true, false, false, false, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, false, false, false, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, false, false, false, false, false, false, false, true, true, true, true,
        true, true, true, false, false, false,
    ];
    web[i as usize]
}

// COMMAND_TABLE[i].ai
pub fn command_ai(i: i64) -> i64 {
    let ai: [i64; 182] = [
        4, 4, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 4, 0, 0, 0, 0, 0, 4, 4, 4, 0, 4, 4, 0, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 0, 4, 4, 4, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 0, 4, 4, 4, 4, 0, 0, 0, 0, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 1, 1, 1, 4, 4, 4, 1, 1, 0, 0, 1, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 4, 4, 4, 4, 0, 0, 0, 4, 0,
        4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 4, 4, 4, 0, 0, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 0, 4, 0, 4, 4, 4,
    ];
    ai[i as usize]
}

// COMMAND_TABLE[i].keyOwner === 'renderer'
pub fn command_key_owner_renderer(i: i64) -> bool {
    let owner: [bool; 182] = [
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, true, true, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false,
    ];
    owner[i as usize]
}

// COMMAND_TABLE[i].menuLabel !== undefined (the label key text stays on the host)
pub fn command_has_menu_label(i: i64) -> bool {
    let label: [bool; 182] = [
        false, false, false, false, true, true, true, true, true, true, true, true, true, true, true, false, false,
        false, false, false, true, true, true, true, false, false, true, true, false, true, true, true, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, true, true, true, false, false, false, true, true, true, true, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, true, false, false, false,
        false, true, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, true, false, false, false,
        true, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, true, true, true, true, true, true, true, true, true,
        false, false, false, true, true, true,
    ];
    label[i as usize]
}

// COMMAND_TABLE[i].guestHidden === true
pub fn command_guest_hidden(i: i64) -> bool {
    let hidden: [bool; 182] = [
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, true, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
    ];
    hidden[i as usize]
}

// APP_COMMANDS (runs 0, commands.ts:303) and MAIN_COMMANDS (runs 1, commands.ts:305): the indices in table order
pub fn commands_run_by(want: i64) -> Vec<i64> {
    let runs: [i64; 182] = [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1,
    ];
    let mut out: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < runs.len() {
        if runs[i] == want {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

// found.add(c) when c is a command index not yet in found (the Set keeps first-seen order)
fn add_new(mut found: Vec<i64>, c: i64) -> Vec<i64> {
    let mut q = 0;
    while q < found.len() {
        if found[q] == c {
            return found;
        }
        q += 1;
    }
    found.push(c);
    found
}

// walk(entries) of menuCommandIds (commands.ts:339-344): the sub menu items sit in place between their start and end
// codes, so the recursion is one flat loop; separators, roles and sub marks are skipped
fn walk(entries: &[i64], found: Vec<i64>) -> Vec<i64> {
    let mut out = found;
    let mut k = 0;
    while k < entries.len() {
        let c = entries[k];
        if c >= 0 {
            out = add_new(out, c);
        }
        k += 1;
    }
    out
}

// menuCommandIds(mode) (commands.ts:337): the command indices of MENU_LAYOUT[mode] (commands.ts:316-334) in
// first-seen walk order over lair, file, edit, view, window; mode 0 local, 1 remote
pub fn menu_command_ids(mode: i64) -> Vec<i64> {
    let lair_local: [i64; 12] = [
        143, -1, 167, 29, 168, 169, 170, 171, 179, 181, -1, 180,
    ];
    let lair_remote: [i64; 13] = [
        143, -1, 172, 173, 174, 175, -1, 167, 29, 30, 179, -1, 180,
    ];
    let file: [i64; 4] = [
        31, -1, 26, 27,
    ];
    let edit: [i64; 11] = [
        -10, -11, -1, -12, -13, -14, -15, -1, 54, 55, 56,
    ];
    let view: [i64; 35] = [
        92, 97, 60, 61, 62, 63, 73, 139, 132, 20, 21, -1, 22, 23, 24, 25, -1, -2, 13, 14, -1, 4, 5, 6, 7, 8, 9, 10,
        11, 12, -3, -1, 129, 130, 131,
    ];
    let window: [i64; 3] = [
        -16, 28, 167,
    ];
    let mut found: Vec<i64> = Vec::new();
    if mode == 0 {
        found = walk(&lair_local, found);
    } else {
        found = walk(&lair_remote, found);
    }
    found = walk(&file, found);
    found = walk(&edit, found);
    found = walk(&view, found);
    found = walk(&window, found);
    found
}
