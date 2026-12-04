// LMAP-G hand Rust: desktop keys and quit (Lair commit 657ef63e), written first, as a Rust programmer writes the job.
// root.pruv ports this file with the same structure (README.md, structure table).
#![allow(dead_code)]

// ---------------------------------------------------------------- shared: byte equality and prefix test
fn same_text(a: &str, b: &str) -> bool {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    if x.len() != y.len() {
        return false;
    }
    let mut k = 0;
    while k < x.len() {
        if x[k] != y[k] {
            return false;
        }
        k += 1;
    }
    true
}

fn starts_with(a: &str, prefix: &str) -> bool {
    let (x, y) = (a.as_bytes(), prefix.as_bytes());
    if x.len() < y.len() {
        return false;
    }
    let mut k = 0;
    while k < y.len() {
        if x[k] != y[k] {
            return false;
        }
        k += 1;
    }
    true
}

// ---------------------------------------------------------------- desktop/secure-desktop/keymap.ts
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SecureKey {
    pub vk: i64,
    pub extended: bool,
}

fn plain(vk: i64) -> SecureKey {
    SecureKey { vk, extended: false }
}

// The single-name table (`KEYS` before the range loop), in the TS order.
fn single_key(code: &str) -> Option<SecureKey> {
    let names: [&str; 48] = [
        "Enter", "NumpadEnter", "Backspace", "Delete", "Tab", "Escape", "Space",
        "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight",
        "Home", "End", "PageUp", "PageDown", "Insert",
        "PrintScreen", "ContextMenu",
        "Minus", "Equal", "BracketLeft", "BracketRight", "Backslash", "Semicolon",
        "Quote", "Backquote", "Comma", "Period", "Slash",
        "NumpadAdd", "NumpadSubtract", "NumpadMultiply", "NumpadDivide", "NumpadDecimal", "NumLock",
        "AudioVolumeMute", "AudioVolumeDown", "AudioVolumeUp",
        "ShiftLeft", "ShiftRight", "ControlLeft", "ControlRight", "AltLeft", "AltRight",
        "MetaLeft", "MetaRight", "OSLeft", "OSRight",
    ];
    let vks: [i64; 48] = [
        0x0d, 0x0d, 0x08, 0x2e, 0x09, 0x1b, 0x20,
        0x26, 0x28, 0x25, 0x27,
        0x24, 0x23, 0x21, 0x22, 0x2d,
        0x2c, 0x5d,
        0xbd, 0xbb, 0xdb, 0xdd, 0xdc, 0xba,
        0xde, 0xc0, 0xbc, 0xbe, 0xbf,
        0x6b, 0x6d, 0x6a, 0x6f, 0x6e, 0x90,
        0xad, 0xae, 0xaf,
        0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5,
        0x5b, 0x5c, 0x5b, 0x5c,
    ];
    let extended: [bool; 48] = [
        false, true, false, true, false, false, false,
        true, true, true, true,
        true, true, true, true, true,
        false, false,
        false, false, false, false, false, false,
        false, false, false, false, false,
        false, false, false, true, false, false,
        false, false, false,
        false, false, false, true, false, true,
        true, true, true, true,
    ];
    let mut i = 0;
    while i < names.len() {
        if same_text(code, names[i]) {
            return Some(SecureKey { vk: vks[i], extended: extended[i] });
        }
        i += 1;
    }
    None
}

// The one-character ranges (`RANGES` Key / Digit / Numpad): prefix + one byte in lo..=hi, VK = first + (byte - lo).
fn char_range_key(code: &str) -> Option<SecureKey> {
    let prefixes: [&str; 3] = ["Key", "Digit", "Numpad"];
    let lo: [i64; 3] = [65, 48, 48];
    let hi: [i64; 3] = [90, 57, 57];
    let first: [i64; 3] = [0x41, 0x30, 0x60];
    let b = code.as_bytes();
    let mut i = 0;
    while i < prefixes.len() {
        if b.len() == prefixes[i].len() + 1 && starts_with(code, prefixes[i]) {
            let c = b[b.len() - 1] as i64;
            if c >= lo[i] && c <= hi[i] {
                return Some(plain(first[i] + (c - lo[i])));
            }
        }
        i += 1;
    }
    None
}

// The F range: "F" + String(n) for n in 1..=24 (no leading zero), VK = 0x70 + n - 1.
fn function_key(code: &str) -> Option<SecureKey> {
    let b = code.as_bytes();
    if b.len() < 2 || b.len() > 3 || b[0] != b'F' {
        return None;
    }
    let d1 = b[1] as i64 - 48;
    if d1 < 1 || d1 > 9 {
        return None;
    }
    if b.len() == 2 {
        return Some(plain(0x70 + d1 - 1));
    }
    let d2 = b[2] as i64 - 48;
    if d2 < 0 || d2 > 9 {
        return None;
    }
    let n = d1 * 10 + d2;
    if n > 24 {
        return None;
    }
    Some(plain(0x70 + n - 1))
}

pub fn secure_key(code: &str) -> Option<SecureKey> {
    match single_key(code) {
        Some(k) => return Some(k),
        None => {}
    }
    match char_range_key(code) {
        Some(k) => return Some(k),
        None => {}
    }
    function_key(code)
}

// ---------------------------------------------------------------- desktop/quit-wait.ts waitForQuit (one poll tick)
pub const RECORD_GRACE_MS: i64 = 10_000;
pub const DELIVERY_MS: i64 = 15_000;
pub const TIMEOUT_MS: i64 = 300_000;

// `readRecord`: the file is missing, cannot be read / parsed, or holds a positive integer pid.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Record {
    Missing,
    Unreadable,
    Pid(i64),
}

// `readOutcome`: no result file (or unreadable), one of the three outcomes, or any other value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seen {
    Absent,
    Received,
    Busy,
    Cancelled,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Decision {
    Wait,
    Cancelled,
    Gone,
    RecordChanged,
    NoDelivery,
    Timeout,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tick {
    pub decision: Decision,
    pub grace_start: Option<i64>,
    pub delivered: bool,
}

// `readInstancePid`: the recorded pid while that process is still there.
pub fn start_pid(record: Record, gone: bool) -> Option<i64> {
    match record {
        Record::Pid(pid) if !gone => Some(pid),
        _ => None,
    }
}

// `recordStillChanged`: the second read is missing or a different pid.
fn still_changed(recheck: Record, pid: i64) -> bool {
    match recheck {
        Record::Missing => true,
        Record::Pid(p) => p != pid,
        Record::Unreadable => false,
    }
}

// One `setInterval` callback. The caller reads `record`, `seen` and `gone` for this tick, and `recheck` (the second
// instance read) only matters when the grace has run out.
pub fn quit_tick(pid: i64, started_at: i64, grace_start: Option<i64>, delivered: bool, now: i64, record: Record, seen: Seen,
                 gone: bool, recheck: Record) -> Tick {
    let mut grace = grace_start;
    if record == Record::Pid(pid) {
        grace = None;
    } else if record != Record::Unreadable && grace.is_none() {
        grace = Some(now);
    }
    let now_delivered = delivered || seen == Seen::Received || seen == Seen::Busy || seen == Seen::Cancelled;
    if seen == Seen::Cancelled {
        return Tick { decision: Decision::Cancelled, grace_start: grace, delivered: now_delivered };
    }
    if gone {
        return Tick { decision: Decision::Gone, grace_start: grace, delivered: now_delivered };
    }
    match grace {
        Some(g) => {
            if now - g >= RECORD_GRACE_MS {
                if !still_changed(recheck, pid) {
                    return Tick { decision: Decision::Wait, grace_start: None, delivered: now_delivered };
                }
                return Tick { decision: Decision::RecordChanged, grace_start: grace, delivered: now_delivered };
            }
        }
        None => {}
    }
    if !now_delivered && now - started_at >= DELIVERY_MS {
        return Tick { decision: Decision::NoDelivery, grace_start: grace, delivered: now_delivered };
    }
    if now >= started_at + TIMEOUT_MS {
        return Tick { decision: Decision::Timeout, grace_start: grace, delivered: now_delivered };
    }
    Tick { decision: Decision::Wait, grace_start: grace, delivered: now_delivered }
}

// `host.exit` code per decision; None keeps waiting.
pub fn exit_code(decision: Decision) -> Option<i64> {
    match decision {
        Decision::Wait => None,
        Decision::Cancelled => Some(2),
        Decision::Gone | Decision::RecordChanged => Some(0),
        Decision::NoDelivery => Some(5),
        Decision::Timeout => Some(4),
    }
}
