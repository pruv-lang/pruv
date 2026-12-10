// Hand Rust reference for the Lair command gates and engine labels (Lair dc75b4738).

#[derive(Clone, Copy, PartialEq)]
pub enum Group { Go, Chat, Pane, View, Project, Settings, Help }
#[derive(Clone, Copy, PartialEq)]
pub enum Runs { Screen, Main }
#[derive(Clone, Copy, PartialEq)]
pub enum Mode { Local, Remote }
#[derive(Clone, Copy, PartialEq)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
// Empty is the placeholder key `none` of the label table; an unknown id has no name at all
#[derive(Clone, Copy, PartialEq)]
pub enum EngineName { Known(Engine), Empty }
#[derive(Clone, Copy, PartialEq)]
pub enum Origin { Engine(Engine), Lair, Verbatim }
#[derive(Clone, Copy, PartialEq)]
pub enum Phase { Receiving, Installing, Checking, Waiting }
#[derive(Clone, Copy)]
pub struct Install { pub update: bool, pub phase: Phase }
// Alias shows the alias itself; the other two pick the translated default name
#[derive(Clone, Copy, PartialEq)]
pub enum LoginLabel { Alias, Local, Remote }

pub fn command_count() -> usize {
    180
}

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

// only new-window is hidden from a guest
pub fn command_guest_hidden(i: usize) -> bool {
    i == 28
}

fn add_new(mut found: Vec<usize>, c: usize) -> Vec<usize> {
    if !found.contains(&c) {
        found.push(c);
    }
    found
}

// negative entries are separators, system roles and submenu openers
fn walk(entries: &[i64], mut found: Vec<usize>) -> Vec<usize> {
    for &c in entries {
        if c >= 0 {
            found = add_new(found, c as usize);
        }
    }
    found
}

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

fn menu_has(entries: &[usize], i: usize) -> bool {
    entries.contains(&i)
}

pub fn command_usable(i: usize, web: bool, mode: Mode) -> bool {
    if web && !command_web(i) {
        return false;
    }
    // the web-only board commands
    if !web && (i == 104 || i == 105 || i == 106) {
        return false;
    }
    let remote = mode == Mode::Remote;
    if remote && command_guest_hidden(i) {
        return false;
    }
    let here = menu_command_ids(mode);
    if command_runs(i) == Runs::Main {
        return menu_has(&here, i);
    }
    if menu_has(&here, i) {
        return true;
    }
    let other = menu_command_ids(if remote { Mode::Local } else { Mode::Remote });
    !menu_has(&other, i)
}

pub fn usable_commands(web: bool, mode: Mode) -> Vec<usize> {
    let mut out = Vec::new();
    for i in 0..command_count() {
        if command_usable(i, web, mode) {
            out.push(i);
        }
    }
    out
}

pub fn needs_workspace(i: usize) -> bool {
    if i == 26 || i == 0 || i == 58 {
        return false;
    }
    let group = command_group(i);
    if group == Group::Go || group == Group::Chat || group == Group::Project || group == Group::Pane {
        return true;
    }
    matches!(i, 60..=64 | 92..=100 | 102 | 106..=113 | 122 | 123)
}

fn engine_of(id: &str) -> Option<Engine> {
    match id {
        "codex" => Some(Engine::Codex),
        "claude" => Some(Engine::Claude),
        "agy" => Some(Engine::Agy),
        "grok" => Some(Engine::Grok),
        "opencode" => Some(Engine::Opencode),
        "kiro" => Some(Engine::Kiro),
        "qwen" => Some(Engine::Qwen),
        "gemini" => Some(Engine::Gemini),
        "copilot" => Some(Engine::Copilot),
        "cursor" => Some(Engine::Cursor),
        _ => None,
    }
}

pub fn engine_name(id: &str) -> Option<EngineName> {
    if let Some(engine) = engine_of(id) {
        return Some(EngineName::Known(engine));
    }
    if id == "none" {
        return Some(EngineName::Empty);
    }
    None
}

pub fn origin(id: &str) -> Origin {
    if let Some(engine) = engine_of(id) {
        return Origin::Engine(engine);
    }
    if id == "lair" {
        return Origin::Lair;
    }
    Origin::Verbatim
}

// None is an engine with no install record
pub fn install_busy(install: Option<Install>) -> bool {
    match install {
        Some(job) => !(job.update && job.phase == Phase::Waiting),
        None => false,
    }
}

// the host passes "" for a missing alias
pub fn login_label(alias: &str, remote: bool) -> LoginLabel {
    if !alias.is_empty() {
        return LoginLabel::Alias;
    }
    if remote {
        return LoginLabel::Remote;
    }
    LoginLabel::Local
}
