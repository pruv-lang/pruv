// LMAP-CL / XY / ADT hand Rust: Lair fc7754176 src/desktop/guest-events.ts (whole file: FORWARD_TO_WINDOW,
// REMOTE_LIBRARY_EVENTS = REMOTE_LIBRARY_EVENT_CHANNELS of src/shared/ipc-channels.ts:410, CHROME_EVENTS = the values of
// CHROME_EVENT_CHANNELS of src/shared/browser-chrome.ts:23-29, the routing decision of createGuestEventHandler),
// written first. The closure over host callbacks becomes an `Option<Route>`; the host calls the deps (and keeps the
// `args[0]` cast and `Number(args[0]) || 0`). Each constant name set is one fixed table whose entries are compared
// directly against the channel (STRCOPY-F1, no HashSet). The items are in the same order as root.pruv.
#![allow(dead_code)]

// which dep the handler calls, in handler order
#[derive(Clone, Copy)]
pub enum Route {
    Attention,
    AttentionCount,
    SpeechStatus,
    AppCommand,
    ThemeChanged,
    RemoteEvent,
    RemoteLibraryEvent,
    ForwardToWindow,
}

// [...FORWARD_TO_WINDOW] (guest-events.ts:6)
pub fn forward_to_window() -> Vec<String> {
    let table: [&str; 9] = [
        "lair:changed", "lair:error", "lair:draft-changed", "lair:notes-changed", "lair:boards-changed",
        "lair:file-changed", "lair:workspace-changed", "lair:coedit", "lair:comments-changed",
    ];
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < table.len() {
        out.push(String::from(table[i]));
        i += 1;
    }
    out
}

// [...REMOTE_LIBRARY_EVENTS] (guest-events.ts:8, ipc-channels.ts:410)
pub fn remote_library_events() -> Vec<String> {
    let table: [&str; 4] = [
        "lair:browser-downloads-changed", "lair:browser-history-changed", "lair:browser-bookmarks-changed",
        "lair:browser-detected",
    ];
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < table.len() {
        out.push(String::from(table[i]));
        i += 1;
    }
    out
}

// [...CHROME_EVENTS] (guest-events.ts:10, browser-chrome.ts:23-29)
pub fn chrome_events() -> Vec<String> {
    let table: [&str; 5] = [
        "lair:browser-chrome-changed", "lair:browser-chrome-frame", "lair:browser-chrome-stalled",
        "lair:browser-chrome-pointer", "lair:browser-chrome-activated",
    ];
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < table.len() {
        out.push(String::from(table[i]));
        i += 1;
    }
    out
}

// FORWARD_TO_WINDOW.has(channel)
fn is_forward_to_window(channel: &str) -> bool {
    let table: [&str; 9] = [
        "lair:changed", "lair:error", "lair:draft-changed", "lair:notes-changed", "lair:boards-changed",
        "lair:file-changed", "lair:workspace-changed", "lair:coedit", "lair:comments-changed",
    ];
    let mut i = 0;
    while i < table.len() {
        if channel == table[i] {
            return true;
        }
        i += 1;
    }
    false
}

// REMOTE_LIBRARY_EVENTS.has(channel)
fn is_remote_library_event(channel: &str) -> bool {
    let table: [&str; 4] = [
        "lair:browser-downloads-changed", "lair:browser-history-changed", "lair:browser-bookmarks-changed",
        "lair:browser-detected",
    ];
    let mut i = 0;
    while i < table.len() {
        if channel == table[i] {
            return true;
        }
        i += 1;
    }
    false
}

// CHROME_EVENTS.has(channel)
fn is_chrome_event(channel: &str) -> bool {
    let table: [&str; 5] = [
        "lair:browser-chrome-changed", "lair:browser-chrome-frame", "lair:browser-chrome-stalled",
        "lair:browser-chrome-pointer", "lair:browser-chrome-activated",
    ];
    let mut i = 0;
    while i < table.len() {
        if channel == table[i] {
            return true;
        }
        i += 1;
    }
    false
}

// the remote events handed to the window as ('lair:remote-event', [channel, args[0]]) (guest-events.ts:34-39)
fn is_remote_event(channel: &str) -> bool {
    let table: [&str; 4] = [
        "remote:hello", "remote:permission", "remote:devices-changed", "remote:restarting",
    ];
    let mut i = 0;
    while i < table.len() {
        if channel == table[i] {
            return true;
        }
        i += 1;
    }
    false
}

// createGuestEventHandler (guest-events.ts:26-43), the routing decision; None = no dep is called
pub fn guest_event_route(channel: &str) -> Option<Route> {
    if channel == "lair:attention" {
        return Some(Route::Attention);
    }
    if channel == "remote:attention-count" {
        return Some(Route::AttentionCount);
    }
    if channel == "remote:speech-status" {
        return Some(Route::SpeechStatus);
    }
    if channel == "lair:app-command" {
        return Some(Route::AppCommand);
    }
    if channel == "remote:theme-changed" {
        return Some(Route::ThemeChanged);
    }
    if is_remote_event(channel) {
        return Some(Route::RemoteEvent);
    }
    if is_remote_library_event(channel) || is_chrome_event(channel) {
        return Some(Route::RemoteLibraryEvent);
    }
    if is_forward_to_window(channel) {
        return Some(Route::ForwardToWindow);
    }
    None
}

// guest-events.ts:36: permissionChanged() runs before the remote event is handed on, for 'remote:permission' only
pub fn guest_event_permission_first(channel: &str) -> bool {
    channel == "remote:permission"
}
