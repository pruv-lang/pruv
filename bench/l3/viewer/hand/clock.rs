// LMAP-O hand Rust (written first): the record-bar clock text `format` of capture/record-bar.ts (Lair 657ef63e).
// clock/root.pruv has the same structure: one moved String, the integer text builder, no intermediate String.
#![allow(dead_code)]
use std::fmt::Write;

pub const MS_LIMIT: i64 = 9007199254740992;

/// `format(ms)`: whole seconds as `m:ss` (minutes not padded, seconds two digits). `ms` is whole and >= 0 (README.md).
pub fn format(ms: i64) -> String {
    let seconds = ms / 1000;
    let mut s = String::new();
    write!(s, "{}", seconds / 60).unwrap();
    s.push(':');
    write!(s, "{:02}", seconds % 60).unwrap();
    s
}

/// Empty outside the domain.
pub fn format_test(ms: i64) -> String {
    if ms < 0 || ms > MS_LIMIT {
        return String::new();
    }
    format(ms)
}
