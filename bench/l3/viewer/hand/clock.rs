// LMAP-O / LMAP-ADN hand Rust (written first): the record-bar clock text `format` of capture/record-bar.ts
// (Lair dc75b4738). clock/root.pruv has the same structure: one moved String, the integer text builder.
#![allow(dead_code)]
use std::fmt::Write;

/// `format(ms)`: whole seconds as `m:ss` (minutes not padded, seconds two digits).
pub fn format(ms: u64) -> String {
    let seconds = ms / 1000;
    let mut s = String::new();
    write!(s, "{}", seconds / 60).unwrap();
    s.push(':');
    write!(s, "{:02}", seconds % 60).unwrap();
    s
}
