//! Trusted host calls for ZIP entry data, zlib streams, JavaScript text,
//! randomness, clocks and local time.

use std::sync::OnceLock;

mod sys;
mod zstream;
pub use sys::*;
pub use zstream::*;

/// Decode one raw DEFLATE stream. The caller chooses a budget independent of ZIP metadata.
pub fn inflate_raw(data: &[u8], cap: i64) -> Option<Vec<u8>> {
    let limit = usize::try_from(cap).ok()?;
    miniz_oxide::inflate::decompress_to_vec_with_limit(data, limit).ok()
}

/// UTC minus local time in whole minutes, as in Date.getTimezoneOffset().
pub fn local_offset_minutes(epoch_ms: i64) -> i64 {
    offset_minutes(&local_zone(), epoch_ms)
}

/// A zone identity for a batch. Transition rules still apply at each instant.
pub struct LocalZone(Option<tz::TimeZoneRef<'static>>);

/// Read TZ once for callers that need a consistent zone throughout a batch.
pub fn local_zone() -> LocalZone {
    // Resolve the system zone only once, but honor an explicit IANA TZ on every platform.
    static SYSTEM: OnceLock<Option<tz::TimeZoneRef<'static>>> = OnceLock::new();
    let zone = match std::env::var("TZ") {
        Ok(name) => {
            let name = name.strip_prefix(':').unwrap_or(&name);
            let zone = name
                .strip_prefix("posix/")
                .or_else(|| name.strip_prefix("right/"));
            tzdb::tz_by_name(zone.unwrap_or(name))
        }
        Err(std::env::VarError::NotPresent) => *SYSTEM.get_or_init(tzdb::local_tz),
        Err(std::env::VarError::NotUnicode(_)) => None,
    };
    LocalZone(zone)
}

/// UTC minus local time in whole minutes for the captured zone.
pub fn offset_minutes(zone: &LocalZone, epoch_ms: i64) -> i64 {
    zone.0
        .and_then(|tz| tz.find_local_time_type(epoch_ms.div_euclid(1000)).ok())
        .map_or(0, |ty| -i64::from(ty.ut_offset()) / 60)
}

/// Consume a Pruv foreign handle after its last lookup.
pub fn release_zone(_: LocalZone) {}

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
