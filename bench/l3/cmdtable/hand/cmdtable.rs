// Hand Rust reference for the command table of Lair src/shared/commands.ts (dc75b4738), the shape reference
// for root.pruv. The `as const` object table is one table per column, index = table order; the string unions are
// enums; the nested `MenuEntry` union is a flat entry table. Functions shared with bench/l3/cmdgate have its bodies.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Group { Go, Chat, Pane, View, Project, Settings, Help }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Runs { Screen, Main }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target { Window, Data }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ai { View, Setting, Read, Change, Closed }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { Local, Remote }

// COMMAND_TABLE.length (commands.ts:51-293)
pub fn command_count() -> usize {
    180
}

// COMMAND_GROUP_ORDER.length (commands.ts:9)
pub fn group_order_count() -> usize {
    7
}

// COMMAND_GROUP_ORDER[k]
pub fn group_order_at(k: usize) -> Group {
    assert!(k < 7);
    match k {
        0 => Group::Go,
        1 => Group::Chat,
        2 => Group::Pane,
        3 => Group::View,
        4 => Group::Project,
        5 => Group::Settings,
        _ => Group::Help,
    }
}

// the CommandGroup text (the host builds `commands.group.<group>` from it)
pub fn group_name(g: Group) -> &'static str {
    match g {
        Group::Go => "go",
        Group::Chat => "chat",
        Group::Pane => "pane",
        Group::View => "view",
        Group::Project => "project",
        Group::Settings => "settings",
        Group::Help => "help",
    }
}

// COMMAND_TABLE[i].id
pub fn command_id(i: usize) -> String {
    let ids: [&str; 180] = [
        "command-palette", "go-home", "toggle-sidebar", "focus-composer", "workspace-1", "workspace-2",
        "workspace-3", "workspace-4", "workspace-5", "workspace-6", "workspace-7", "workspace-8", "workspace-9",
        "workspace-next", "workspace-previous", "focus-next-region", "focus-previous-region", "next-attention",
        "project-view-attention", "project-view-menu", "quick-open", "search-files", "next-tab", "previous-tab",
        "session-back", "session-forward", "close-tab", "close-window", "new-window", "open-computer-list",
        "switch-to-local", "new-chat", "role-policy-session", "delegate-direct", "temporary-chat", "stop-reply",
        "rename-chat", "copy-chat-name", "copy-chat-ref", "favorite-chat", "move-chat-folder", "export-chat",
        "share-chat", "restart-here", "mode-research", "mode-plan", "mode-run", "chat-approval-ask",
        "chat-approval-workspace", "chat-approval-full", "open-model-picker", "open-add-menu",
        "copy-last-reply", "reply.summarize", "find-in-chat", "find-next", "find-previous", "voice-chat",
        "dictation", "common-memory", "split", "split-down", "close-pane", "collapse-panes", "equalize-panes",
        "pane-focus-left", "pane-focus-right", "pane-focus-up", "pane-focus-down", "pane-swap-left",
        "pane-swap-right", "pane-swap-up", "pane-swap-down", "pane-zoom", "pane-last", "pane-sets",
        "pane-set-next", "pane-set-prev", "pane-set-last", "pane-set-new", "pane-set-move-left",
        "pane-set-move-right", "pane-set-1", "pane-set-2", "pane-set-3", "pane-set-4", "pane-set-5",
        "pane-set-6", "pane-set-7", "pane-set-8", "pane-set-9", "pane-leader", "file-library",
        "file-library-workspace", "file-library-session", "file-library-all", "file-library-filter",
        "attention", "schedule", "notepad", "board", "board-capture-area", "board-capture-window",
        "board-capture-display", "board-capture-lair-area", "board-capture-lair-screen", "board-record-web",
        "board-capture-browser", "board-capture-browser-area", "board-record-area", "board-record-window",
        "board-record-display", "board-new", "board-add-text", "theme-light", "theme-dark", "theme-system",
        "theme-custom-off", "theme-custom-next", "theme-custom-undo", "style-main", "style-line",
        "files-folder-view", "files-package-view", "status-bar", "open-resources", "md-change-next",
        "md-change-previous", "md-change-marks", "zoom-in", "zoom-out", "zoom-reset", "project-changes",
        "project-files", "project-search", "project-scripts", "project-browser", "project-sources",
        "issue-start", "terminal", "terminal-claude", "terminal-codex", "terminal-grok", "settings",
        "keyboard-shortcuts", "keyboard-cheatsheet", "settings-assistant", "settings-general",
        "check-local-providers", "settings-engines", "settings-mcp", "settings-skills", "settings-conversation",
        "settings-delegation", "settings-workspace", "settings-terminal", "settings-speech", "settings-remote",
        "settings-notify", "notify-os-on", "notify-os-off", "settings-data", "ui-language", "remote-connect",
        "remote-popover", "open-work-window", "backup", "restore", "import-lair", "diagnostics",
        "remote-backup", "remote-restore", "remote-import", "remote-restart", "remote-diagnostics",
        "remote-logs", "open-start-guide", "log-folder", "quit", "restart",
    ];
    String::from(ids[i])
}

// COMMAND_INFO lookup (commands.ts:300) as the callers guard it (Object.hasOwn)
pub fn command_index(id: &str) -> Option<usize> {
    let ids: [&str; 180] = [
        "command-palette", "go-home", "toggle-sidebar", "focus-composer", "workspace-1", "workspace-2",
        "workspace-3", "workspace-4", "workspace-5", "workspace-6", "workspace-7", "workspace-8", "workspace-9",
        "workspace-next", "workspace-previous", "focus-next-region", "focus-previous-region", "next-attention",
        "project-view-attention", "project-view-menu", "quick-open", "search-files", "next-tab", "previous-tab",
        "session-back", "session-forward", "close-tab", "close-window", "new-window", "open-computer-list",
        "switch-to-local", "new-chat", "role-policy-session", "delegate-direct", "temporary-chat", "stop-reply",
        "rename-chat", "copy-chat-name", "copy-chat-ref", "favorite-chat", "move-chat-folder", "export-chat",
        "share-chat", "restart-here", "mode-research", "mode-plan", "mode-run", "chat-approval-ask",
        "chat-approval-workspace", "chat-approval-full", "open-model-picker", "open-add-menu",
        "copy-last-reply", "reply.summarize", "find-in-chat", "find-next", "find-previous", "voice-chat",
        "dictation", "common-memory", "split", "split-down", "close-pane", "collapse-panes", "equalize-panes",
        "pane-focus-left", "pane-focus-right", "pane-focus-up", "pane-focus-down", "pane-swap-left",
        "pane-swap-right", "pane-swap-up", "pane-swap-down", "pane-zoom", "pane-last", "pane-sets",
        "pane-set-next", "pane-set-prev", "pane-set-last", "pane-set-new", "pane-set-move-left",
        "pane-set-move-right", "pane-set-1", "pane-set-2", "pane-set-3", "pane-set-4", "pane-set-5",
        "pane-set-6", "pane-set-7", "pane-set-8", "pane-set-9", "pane-leader", "file-library",
        "file-library-workspace", "file-library-session", "file-library-all", "file-library-filter",
        "attention", "schedule", "notepad", "board", "board-capture-area", "board-capture-window",
        "board-capture-display", "board-capture-lair-area", "board-capture-lair-screen", "board-record-web",
        "board-capture-browser", "board-capture-browser-area", "board-record-area", "board-record-window",
        "board-record-display", "board-new", "board-add-text", "theme-light", "theme-dark", "theme-system",
        "theme-custom-off", "theme-custom-next", "theme-custom-undo", "style-main", "style-line",
        "files-folder-view", "files-package-view", "status-bar", "open-resources", "md-change-next",
        "md-change-previous", "md-change-marks", "zoom-in", "zoom-out", "zoom-reset", "project-changes",
        "project-files", "project-search", "project-scripts", "project-browser", "project-sources",
        "issue-start", "terminal", "terminal-claude", "terminal-codex", "terminal-grok", "settings",
        "keyboard-shortcuts", "keyboard-cheatsheet", "settings-assistant", "settings-general",
        "check-local-providers", "settings-engines", "settings-mcp", "settings-skills", "settings-conversation",
        "settings-delegation", "settings-workspace", "settings-terminal", "settings-speech", "settings-remote",
        "settings-notify", "notify-os-on", "notify-os-off", "settings-data", "ui-language", "remote-connect",
        "remote-popover", "open-work-window", "backup", "restore", "import-lair", "diagnostics",
        "remote-backup", "remote-restore", "remote-import", "remote-restart", "remote-diagnostics",
        "remote-logs", "open-start-guide", "log-folder", "quit", "restart",
    ];
    ids.iter().position(|&known| known == id)
}

// COMMAND_TABLE[i].group: the table is sorted by group
pub fn command_group(i: usize) -> Group {
    assert!(i < 180);
    if i < 31 {
        return Group::Go;
    }
    if i < 60 {
        return Group::Chat;
    }
    if i < 92 {
        return Group::Pane;
    }
    if i < 132 {
        return Group::View;
    }
    if i < 143 {
        return Group::Project;
    }
    if i < 165 {
        return Group::Settings;
    }
    Group::Help
}

// COMMAND_TABLE[i].runs
pub fn command_runs(i: usize) -> Runs {
    let main: [bool; 180] = [
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, true, true, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, true, true, true, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        true, true, true, true, true, false, false, false, false, false, false, false, true, true, true,
    ];
    if main[i] {
        return Runs::Main;
    }
    Runs::Screen
}

// COMMAND_TABLE[i].target
pub fn command_target(i: usize) -> Target {
    assert!(i < 180);
    match i {
        35 | 36 | 37 | 38 | 39 | 40 | 41 | 42 | 43 | 44 | 45 | 46 | 47 | 48 | 49 | 50 | 51 | 52 | 53 | 54
        | 55 | 56 | 59 | 92 | 93 | 94 | 95 | 96 | 97 | 98 | 99 | 100 | 101 | 102 | 103 | 104 | 105 | 106 | 107 | 108
        | 109 | 110 | 111 | 112 | 113 | 132 | 133 | 134 | 135 | 136 | 137 | 138 | 139 | 140 | 141 | 142 | 146 | 148 | 170 | 171
        | 172 | 173 | 174 | 175 | 176 => Target::Data,
        _ => Target::Window,
    }
}

// COMMAND_TABLE[i].web
pub fn command_web(i: usize) -> bool {
    let web: [bool; 180] = [
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, false, false, false, false, false, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        false, false, false, true, true, true, true, true, false, false, false, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, false, false, false, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, true, true, true, true, true, true, true, true, false, false, false, false,
        false, false, false, true, true, true, true, true, true, true, false, false, false,
    ];
    web[i]
}

// COMMAND_TABLE[i].ai
pub fn command_ai(i: usize) -> Ai {
    assert!(i < 180);
    match i {
        2 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18 | 21 | 22 | 23 | 24
        | 25 | 29 | 32 | 59 | 64 | 65 | 66 | 67 | 68 | 69 | 70 | 71 | 72 | 73 | 74 | 92 | 97 | 98 | 99 | 100
        | 122 | 123 | 126 | 127 | 128 | 129 | 130 | 131 | 132 | 133 | 134 | 135 | 136 | 137 | 143 | 144 | 145 | 147 | 149 | 150
        | 151 | 152 | 153 | 154 | 155 | 156 | 157 | 158 | 161 | 162 | 174 | 176 => Ai::View,
        47 | 48 | 49 | 114 | 115 | 116 | 120 | 121 | 124 | 159 | 160 => Ai::Setting,
        _ => Ai::Closed,
    }
}

// COMMAND_TABLE[i].keyOwner === 'renderer'
pub fn command_key_owner_renderer(i: usize) -> bool {
    let owner: [bool; 180] = [
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, true, true, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, true, true, true, true, true, true, true, true, true, true, true, true, true,
        true, true, true, true, false, false, false, false, false, false, false, false, false, true, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false,
    ];
    owner[i]
}

// COMMAND_TABLE[i].menuLabel !== undefined (the label key text stays on the host)
pub fn command_has_menu_label(i: usize) -> bool {
    let label: [bool; 180] = [
        false, false, false, false, true, true, true, true, true, true, true, true, true, true, true, false, false,
        false, false, false, true, true, true, true, false, false, true, true, false, true, true, true, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, true, true, true, false, false, false, true, true, true, true, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, true, false, false,
        false, false, true, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, false, false, false, false, true,
        false, false, false, true, false, false, false, false, false, false, false, false, false, false, false,
        false, false, false, false, false, false, false, false, false, false, true, true, true, true, true, true,
        true, true, true, false, false, false, true, true, true,
    ];
    label[i]
}

// only new-window is hidden from a guest
pub fn command_guest_hidden(i: usize) -> bool {
    i == 28
}

// APP_COMMANDS (Screen, commands.ts:303) and MAIN_COMMANDS (Main, commands.ts:305): positions in table order
pub fn commands_run_by(runs: Runs) -> Vec<usize> {
    let mut out = Vec::new();
    for i in 0..180 {
        if command_runs(i) == runs {
            out.push(i);
        }
    }
    out
}

// found.add(c): the Set keeps first-seen order
fn add_new(mut found: Vec<usize>, c: usize) -> Vec<usize> {
    if !found.contains(&c) {
        found.push(c);
    }
    found
}

// walk(entries) of menuCommandIds (commands.ts:338-347): sub menu items sit in place after their opener
// negative entries are separators, system roles and submenu openers
fn walk(entries: &[i64], mut found: Vec<usize>) -> Vec<usize> {
    for &c in entries {
        if c >= 0 {
            found = add_new(found, c as usize);
        }
    }
    found
}

// menuCommandIds(mode) (commands.ts:338) over MENU_LAYOUT (commands.ts:316-335)
pub fn menu_command_ids(mode: Mode) -> Vec<usize> {
    let lair_local: [i64; 12] = [
        143, -1, 165, 29, 166, 167, 168, 169, 177, 179, -1, 178,
    ];
    let lair_remote: [i64; 13] = [
        143, -1, 170, 171, 172, 173, -1, 165, 29, 30, 177, -1, 178,
    ];
    let file: [i64; 4] = [
        31, -1, 26, 27,
    ];
    let edit: [i64; 11] = [
        -10, -10, -1, -10, -10, -10, -10, -1, 54, 55, 56,
    ];
    let view: [i64; 44] = [
        92, 97, 60, 61, 62, 63, 73, 139, 132, 20, 21, -1, 22, 23, 24, 25, -1, -2, 13, 14, -1, 4, 5, 6, 7, 8, 9,
        10, 11, 12, -2, 82, 83, 84, 85, 86, 87, 88, 89, 90, -1, 129, 130, 131,
    ];
    let window: [i64; 3] = [
        -10, 28, 165,
    ];
    let mut found = Vec::new();
    if mode == Mode::Local {
        found = walk(&lair_local, found);
    } else {
        found = walk(&lair_remote, found);
    }
    found = walk(&file, found);
    found = walk(&edit, found);
    found = walk(&view, found);
    walk(&window, found)
}
