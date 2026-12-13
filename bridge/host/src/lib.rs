//! Trusted host calls for ZIP entry data and local wall-clock formatting.

use std::sync::OnceLock;

/// Decode one raw DEFLATE stream. The caller chooses a budget independent of ZIP metadata.
pub fn inflate_raw(data: &[u8], cap: i64) -> Option<Vec<u8>> {
    let limit = usize::try_from(cap).ok()?;
    miniz_oxide::inflate::decompress_to_vec_with_limit(data, limit).ok()
}

/// UTC minus local time in whole minutes, as in Date.getTimezoneOffset().
pub fn local_offset_minutes(epoch_ms: i64) -> i64 {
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
    zone.and_then(|tz| tz.find_local_time_type(epoch_ms.div_euclid(1000)).ok())
        .map_or(0, |ty| -i64::from(ty.ut_offset()) / 60)
}
