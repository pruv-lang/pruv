// LMAP-CL hand Rust: Lair cabeafa5 src/desktop/guest-events.ts (whole file: FORWARD_TO_WINDOW, REMOTE_LIBRARY_EVENTS,
// the routing decision of createGuestEventHandler), written first. The closure over host callbacks becomes a route
// code; the host calls the deps (and keeps the `args[0]` cast and `Number(args[0]) || 0`). Each constant name set is
// one fixed table whose entries are compared directly against the channel (STRCOPY-F1, no HashSet). The fns are in
// the same order as root.pruv.
#![allow(dead_code)]

// FORWARD_TO_WINDOW.size (guest-events.ts:4)
pub fn forward_to_window_count() -> i64 {
    9
}

// [...FORWARD_TO_WINDOW][i], 0 <= i < 9
pub fn forward_to_window_at(i: i64) -> String {
    let table: [&str; 9] = [
        "lair:changed", "lair:error", "lair:draft-changed", "lair:notes-changed", "lair:boards-changed",
        "lair:file-changed", "lair:workspace-changed", "lair:coedit", "lair:comments-changed",
    ];
    String::from(table[i as usize])
}

// REMOTE_LIBRARY_EVENTS.size (guest-events.ts:6)
pub fn remote_library_event_count() -> i64 {
    3
}

// [...REMOTE_LIBRARY_EVENTS][i], 0 <= i < 3
pub fn remote_library_event_at(i: i64) -> String {
    let table: [&str; 3] =
        ["lair:browser-downloads-changed", "lair:browser-history-changed", "lair:browser-bookmarks-changed"];
    String::from(table[i as usize])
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
    let table: [&str; 3] =
        ["lair:browser-downloads-changed", "lair:browser-history-changed", "lair:browser-bookmarks-changed"];
    let mut i = 0;
    while i < table.len() {
        if channel == table[i] {
            return true;
        }
        i += 1;
    }
    false
}

// the remote events handed to the window as ('lair:remote-event', [channel, args[0]]) (guest-events.ts:27)
fn is_remote_event(channel: &str) -> bool {
    let table: [&str; 4] = ["remote:hello", "remote:permission", "remote:devices-changed", "remote:restarting"];
    let mut i = 0;
    while i < table.len() {
        if channel == table[i] {
            return true;
        }
        i += 1;
    }
    false
}

// createGuestEventHandler (guest-events.ts:20), the routing decision: 0 drop, 1 attention, 2 attention count,
// 3 speech status, 4 app command, 5 remote event, 6 remote library event, 7 forward to window
pub fn guest_event_route(channel: &str) -> i64 {
    if channel == "lair:attention" {
        return 1;
    }
    if channel == "remote:attention-count" {
        return 2;
    }
    if channel == "remote:speech-status" {
        return 3;
    }
    if channel == "lair:app-command" {
        return 4;
    }
    if is_remote_event(channel) {
        return 5;
    }
    if is_remote_library_event(channel) {
        return 6;
    }
    if is_forward_to_window(channel) {
        return 7;
    }
    0
}

// guest-events.ts:29: permissionChanged() runs before the remote event is handed on, for 'remote:permission' only
pub fn guest_event_permission_first(channel: &str) -> bool {
    channel == "remote:permission"
}
