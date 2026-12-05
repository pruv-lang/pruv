// Hand Rust reference for Lair 8bd72631. Copied table functions are listed in README.md.

const RETIRED: usize = 0;

pub fn command_count() -> i64 {
    182
}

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

pub fn engine_id(k: i64) -> String {
    let names: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
    String::from(names[k as usize])
}

pub fn engine_count() -> i64 {
    10
}

pub fn retired_engine_count() -> i64 {
    0
}

pub fn retired_index(is_string: bool, value: &str) -> i64 {
    // the table holds the RetiredEngineId placeholder 'none' and the walk covers the first RETIRED (0) entries
    let names: [&str; 1] = ["none"];
    if !is_string {
        return -1;
    }
    let mut k = 0;
    while k < RETIRED {
        if value == names[k] {
            return k as i64;
        }
        k += 1;
    }
    -1
}

fn menu_has(entries: &[i64], i: i64) -> bool {
    let mut k = 0;
    while k < entries.len() {
        if entries[k] == i {
            return true;
        }
        k += 1;
    }
    return false;
}

pub fn command_usable(i: i64, web: bool, remote: bool) -> bool {
    if web && !command_web(i) {
        return false;
    }
    if !web && (i == 104 || i == 105 || i == 106) {
        return false;
    }
    let mut mode = 0;
    if remote {
        mode = 1;
    }
    if remote && command_guest_hidden(i) {
        return false;
    }
    let here = menu_command_ids(mode);
    if command_runs(i) == 1 {
        return menu_has(&here, i);
    }
    if menu_has(&here, i) {
        return true;
    }
    let other = menu_command_ids(1 - mode);
    return !menu_has(&other, i);
}

pub fn usable_commands(web: bool, remote: bool) -> Vec<i64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < command_count() {
        if command_usable(i, web, remote) {
            out.push(i);
        }
        i += 1;
    }
    return out;
}

pub fn needs_workspace(i: i64) -> bool {
    if i == 26 || i == 0 || i == 58 {
        return false;
    }
    let group = command_group(i);
    if group == 0 || group == 1 || group == 4 || group == 2 {
        return true;
    }
    return i == 60 || i == 61 || i == 62 || i == 63 || i == 64 || i == 92 || i == 93 || i == 94
        || i == 95 || i == 96 || i == 97 || i == 98 || i == 99 || i == 100 || i == 102
        || i == 106 || i == 107 || i == 108 || i == 109 || i == 110 || i == 111 || i == 112
        || i == 113 || i == 122 || i == 123;
}

pub fn engine_name_code(id: &str) -> i64 {
    let r = retired_index(true, id);
    if r >= 0 {
        return 10 + r;
    }
    let names: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
    let mut k = 0;
    while k < names.len() {
        if id == names[k] {
            return k as i64;
        }
        k += 1;
    }
    if id == "none" {
        return -2;
    }
    return -1;
}

pub fn origin_code(id: &str) -> i64 {
    let name = engine_name_code(id);
    if name >= 0 {
        return name;
    }
    if id == "lair" {
        return -3;
    }
    return -4;
}

pub fn install_busy(has_install: bool, action: &str, phase: &str) -> bool {
    return has_install && !(action == "update" && phase == "waiting");
}
