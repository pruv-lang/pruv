//! Local time zone lookup: the `TZ` variable, or the zone set in the system.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Bounds the declared contracts promise for an offset, in minutes.
const MAX_OFFSET: i64 = 1440;

#[derive(Clone)]
enum Zone {
    /// From the bundled IANA database.
    Named(tz::TimeZoneRef<'static>),
    /// From a zone file or a POSIX rule.
    Owned(Arc<tz::TimeZone>),
}

/// A zone captured for a batch. Transition rules still apply at each instant.
pub struct LocalZone(Option<Zone>);

/// UTC minus local time in whole minutes, as in Date.getTimezoneOffset().
pub fn local_offset_minutes(epoch_ms: i64) -> i64 {
    offset_minutes(&local_zone(), epoch_ms)
}

/// Read the zone once for callers that need a consistent one throughout a batch.
pub fn local_zone() -> LocalZone {
    LocalZone(match std::env::var("TZ") {
        Ok(value) => explicit(&value),
        Err(std::env::VarError::NotPresent) => system(),
        Err(std::env::VarError::NotUnicode(_)) => None,
    })
}

/// UTC minus local time in whole minutes for the captured zone.
pub fn offset_minutes(zone: &LocalZone, epoch_ms: i64) -> i64 {
    let seconds = epoch_ms.div_euclid(1000);
    let found = match &zone.0 {
        Some(Zone::Named(tz)) => tz.find_local_time_type(seconds),
        Some(Zone::Owned(tz)) => tz.find_local_time_type(seconds),
        None => return 0,
    };
    // A zone file or a POSIX rule can hold any offset, so keep to the promised range.
    found
        .map(|ty| -i64::from(ty.ut_offset()) / 60)
        .ok()
        .filter(|minutes| (-MAX_OFFSET..=MAX_OFFSET).contains(minutes))
        .unwrap_or(0)
}

/// Consume a Pruv foreign handle after its last lookup.
pub fn release_zone(_: LocalZone) {}

/// Resolve a `TZ` value: a zone file path, an IANA name or a POSIX rule.
fn explicit(value: &str) -> Option<Zone> {
    let value = value.strip_prefix(':').unwrap_or(value);
    if value == "/etc/localtime" {
        return system();
    }
    if value.starts_with('/') {
        return value
            .split_once("/zoneinfo/")
            .and_then(|(_, name)| named(name))
            .or_else(|| zone_file(value));
    }
    named(value).or_else(|| posix(value))
}

fn named(name: &str) -> Option<Zone> {
    let bare = name
        .strip_prefix("posix/")
        .or_else(|| name.strip_prefix("right/"));
    tzdb::tz_by_name(bare.unwrap_or(name)).map(Zone::Named)
}

fn zone_file(path: &str) -> Option<Zone> {
    // A device or a pipe could block or never end.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let zone = tz::TimeZone::from_tz_data(&std::fs::read(path).ok()?).ok()?;
    Some(Zone::Owned(Arc::new(zone)))
}

fn posix(rule: &str) -> Option<Zone> {
    // No directories and no reader: the rule text must not be looked up as a file.
    let parser = tz::TimeZoneSettings::new(&[], |_| Err("not a file".into()));
    let zone = parser
        .parse_posix_tz(rule)
        // Daylight saving time without dates means the current US rule, as in the C libraries.
        .or_else(|_| parser.parse_posix_tz(&format!("{rule},M3.2.0,M11.1.0")))
        .ok()?;
    Some(Zone::Owned(Arc::new(zone)))
}

/// The system zone. Identifying it takes tens of microseconds, so repeated calls share one
/// answer for up to a second. A zone changed while the program runs is then picked up.
fn system() -> Option<Zone> {
    static LAST: Mutex<Option<(Instant, Option<Zone>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((at, zone)) = &*last {
        if at.elapsed() < Duration::from_secs(1) {
            return zone.clone();
        }
    }
    let zone = tzdb::local_tz()
        .map(Zone::Named)
        .or_else(|| zone_file("/etc/localtime"));
    *last = Some((Instant::now(), zone.clone()));
    zone
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINTER: i64 = 1_800_014_400_000; // 2027-01-15T12:00Z
    const SUMMER: i64 = 1_815_652_800_000; // 2027-07-15T12:00Z

    fn offsets(value: &str) -> (i64, i64) {
        let zone = LocalZone(explicit(value));
        (offset_minutes(&zone, WINTER), offset_minutes(&zone, SUMMER))
    }

    #[test]
    fn tz_values() {
        for (value, want) in [
            ("America/New_York", (300, 240)),
            (":posix/America/New_York", (300, 240)),
            ("EST5EDT", (300, 240)),
            ("KST-9", (-540, -540)),
            ("EST5", (300, 300)),
            ("GMT+3", (180, 180)),
            ("<+0330>-3:30", (-210, -210)),
            ("EST5EDT4", (300, 240)),
            ("EST5EDT,M3.2.0,M11.1.0", (300, 240)),
            ("CET-1CEST,M3.5.0,M10.5.0/3", (-60, -120)),
            ("NZST-12NZDT,M9.5.0,M4.1.0/3", (-780, -720)),
            ("/usr/share/zoneinfo/America/New_York", (300, 240)),
            (":/var/db/timezone/zoneinfo/Europe/Paris", (-60, -120)),
            ("/usr/share/zoneinfo/right/America/New_York", (300, 240)),
            // Outside the promised range.
            ("XXX24:59", (0, 0)),
            ("", (0, 0)),
            (":", (0, 0)),
            ("localtime", (0, 0)),
            ("Unknown/Zone", (0, 0)),
            ("/no/such", (0, 0)),
            ("/", (0, 0)),
        ] {
            assert_eq!(offsets(value), want, "{value:?}");
        }
    }

    #[test]
    fn localtime_path_is_the_system_zone() {
        let want = LocalZone(system());
        let want = (offset_minutes(&want, WINTER), offset_minutes(&want, SUMMER));
        assert_eq!(offsets(":/etc/localtime"), want);
        assert_eq!(offsets("/etc/localtime"), want);
    }

    #[test]
    fn zone_file_outside_the_database_directory() {
        // Version 1 file with one type: UTC+9, no transitions.
        let mut data = b"TZif".to_vec();
        data.extend([0; 16]);
        for count in [0u32, 0, 0, 0, 1, 4] {
            data.extend(count.to_be_bytes());
        }
        data.extend(32_400i32.to_be_bytes());
        data.extend(*b"\0\0KST\0");
        let path = std::env::temp_dir().join(format!("pruv-zone-{}", std::process::id()));
        std::fs::write(&path, data).unwrap();
        let zone = LocalZone(zone_file(path.to_str().unwrap()));
        std::fs::remove_file(&path).unwrap();
        assert_eq!(offset_minutes(&zone, WINTER), -540);
    }
}
