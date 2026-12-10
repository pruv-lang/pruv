// LMAP-CL / LMAP-XY hand Rust: Lair dc75b4738 src/desktop/guest-events.ts (whole file: FORWARD_TO_WINDOW,
// REMOTE_LIBRARY_EVENTS = REMOTE_LIBRARY_EVENT_CHANNELS of src/shared/ipc-channels.ts:397, the routing decision of
// createGuestEventHandler), written first. The closure over host callbacks becomes an `Option<Route>`; the host calls
// the deps (and keeps the `args[0]` cast and `Number(args[0]) || 0`). Each constant name set is one fixed table whose
// entries are compared directly against the channel (STRCOPY-F1, no HashSet). The items are in the same order as
// root.pruv.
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

// FORWARD_TO_WINDOW.size (guest-events.ts:5)
pub fn forward_to_window_count() -> usize {
    9
}

// [...FORWARD_TO_WINDOW][i], i < 9
pub fn forward_to_window_at(i: usize) -> String {
    let table: [&str; 9] = [
        "lair:changed", "lair:error", "lair:draft-changed", "lair:notes-changed", "lair:boards-changed",
        "lair:file-changed", "lair:workspace-changed", "lair:coedit", "lair:comments-changed",
    ];
    String::from(table[i])
}

// REMOTE_LIBRARY_EVENTS.size (guest-events.ts:7, ipc-channels.ts:397)
pub fn remote_library_event_count() -> usize {
    4
}

// [...REMOTE_LIBRARY_EVENTS][i], i < 4
pub fn remote_library_event_at(i: usize) -> String {
    let table: [&str; 4] = [
        "lair:browser-downloads-changed", "lair:browser-history-changed", "lair:browser-bookmarks-changed",
        "lair:browser-detected",
    ];
    String::from(table[i])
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

// the remote events handed to the window as ('lair:remote-event', [channel, args[0]]) (guest-events.ts:31-35)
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

// createGuestEventHandler (guest-events.ts:23-40), the routing decision; None = no dep is called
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
    if is_remote_library_event(channel) {
        return Some(Route::RemoteLibraryEvent);
    }
    if is_forward_to_window(channel) {
        return Some(Route::ForwardToWindow);
    }
    None
}

// guest-events.ts:33: permissionChanged() runs before the remote event is handed on, for 'remote:permission' only
pub fn guest_event_permission_first(channel: &str) -> bool {
    channel == "remote:permission"
}
