//! Trusted host calls for ZIP entry data, zlib streams, JavaScript text,
//! randomness, clocks, local time, facts about the own process, its standard
//! input and output, and tying another process to it.
// Callers may build this crate as edition 2024, which rejects a bare `extern` block.
#![deny(missing_unsafe_on_extern)]

mod proc;
mod stdio;
mod sys;
mod tether;
mod zone;
mod zstream;
pub use proc::*;
pub use stdio::{stdin_read, stdout_write};
pub use sys::*;
pub use tether::{child_ended, tether, untether, Tether};
pub use zone::{local_offset_minutes, local_zone, offset_minutes, release_zone, LocalZone};
pub use zstream::*;

/// Decode one raw DEFLATE stream. The caller chooses a budget independent of ZIP metadata.
pub fn inflate_raw(data: &[u8], cap: i64) -> Option<Vec<u8>> {
    let limit = usize::try_from(cap).ok()?;
    miniz_oxide::inflate::decompress_to_vec_with_limit(data, limit).ok()
}

/// Byte length of the ECMAScript whitespace prefix up to (but excluding) LF.
/// JavaScript includes BOM and excludes NEXT LINE, unlike Rust's is_whitespace.
#[inline]
pub fn js_indent_bytes(text: &str) -> i64 {
    let rest = text.trim_start_matches(|c: char| {
        c == '\u{feff}' || (c != '\n' && c != '\u{85}' && c.is_whitespace())
    });
    (text.len() - rest.len()) as i64
}

#[cfg(test)]
mod tests {
    use super::js_indent_bytes;

    #[test]
    fn javascript_indent_stops_at_lf_or_non_space() {
        let prefix = "\t\r\u{b}\u{c} \u{a0}\u{1680}\u{2000}\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}";
        for suffix in ["", "\n  ~~~", "\u{85}", "\u{200b}", "x", "~~~"] {
            assert_eq!(
                js_indent_bytes(&format!("{prefix}{suffix}")),
                prefix.len() as i64
            );
        }
        assert_eq!(js_indent_bytes(""), 0);
    }
}
