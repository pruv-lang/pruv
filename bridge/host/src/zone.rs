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

/// The system zone. Identifying it takes tens to hundreds of microseconds, so calls share one
/// answer for a second. After that a zone from the bundled database is kept while the operating
/// system's setting reads the same; a zone read from a file is read again, as its content can
/// change. A zone changed while the program runs is then picked up.
fn system() -> Option<Zone> {
    static LAST: Mutex<Option<Known<setting::Setting>>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    remembered(&mut last, Instant::now(), setting::read, identify)
}

fn identify() -> Option<Zone> {
    tzdb::local_tz()
        .map(Zone::Named)
        .or_else(|| zone_file("/etc/localtime"))
}

/// The last identified zone, when it was last checked and the setting it was read from.
struct Known<S> {
    checked: Instant,
    setting: Option<S>,
    zone: Option<Zone>,
}

fn remembered<S: PartialEq>(
    last: &mut Option<Known<S>>,
    now: Instant,
    read: impl FnOnce() -> Option<S>,
    identify: impl FnOnce() -> Option<Zone>,
) -> Option<Zone> {
    if let Some(known) = last {
        if now.saturating_duration_since(known.checked) < Duration::from_secs(1) {
            return known.zone.clone();
        }
    }
    // Read before identifying: a change made in between is seen at the next check.
    let setting = read();
    match last {
        Some(known)
            if matches!(known.zone, Some(Zone::Named(_)))
                && setting.is_some()
                && known.setting == setting =>
        {
            known.checked = now;
            known.zone.clone()
        }
        _ => {
            let zone = identify();
            *last = Some(Known {
                checked: now,
                setting,
                zone: zone.clone(),
            });
            zone
        }
    }
}

/// What the operating system stores about the system zone, read without identifying it.
/// `None` when it cannot be read; the zone is then identified again.
#[cfg(target_os = "macos")]
mod setting {
    use std::os::unix::fs::MetadataExt;

    /// The `/etc/localtime` link: a zone change replaces it, which gives a new identity.
    pub type Setting = (u64, u64, i64, i64);

    pub fn read() -> Option<Setting> {
        of("/etc/localtime")
    }

    pub fn of(path: &str) -> Option<Setting> {
        let m = std::fs::symlink_metadata(path).ok()?;
        Some((m.dev(), m.ino(), m.ctime(), m.ctime_nsec()))
    }
}

#[cfg(windows)]
mod setting {
    /// `DYNAMIC_TIME_ZONE_INFORMATION`: everything Windows stores about the zone. The region, which
    /// can pick another IANA name with the same current rules for one key, is not read: that
    /// takes about 25 us, and it is seen at the next zone change or restart.
    #[repr(C)]
    #[derive(PartialEq)]
    pub struct Setting {
        bias: i32,
        standard_name: [u16; 32],
        standard_date: [u16; 8],
        standard_bias: i32,
        daylight_name: [u16; 32],
        daylight_date: [u16; 8],
        daylight_bias: i32,
        key_name: [u16; 128],
        daylight_disabled: u8,
    }

    const _: () = assert!(std::mem::size_of::<Setting>() == 432);

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDynamicTimeZoneInformation(out: *mut Setting) -> u32;
    }

    pub fn read() -> Option<Setting> {
        const INVALID: u32 = u32::MAX;
        // SAFETY: the structure is plain integers, so zero is a value of it, and the call
        // writes at most its size.
        let mut info: Setting = unsafe { std::mem::zeroed() };
        if unsafe { GetDynamicTimeZoneInformation(&mut info) } == INVALID {
            return None;
        }
        Some(info)
    }
}

/// Elsewhere the zone is identified again each time. On Linux that reads one link, which costs
/// no more than looking for a change.
#[cfg(not(any(windows, target_os = "macos")))]
mod setting {
    pub type Setting = ();

    pub fn read() -> Option<Setting> {
        None
    }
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

    fn offset(zone: Option<Zone>) -> i64 {
        offset_minutes(&LocalZone(zone), WINTER)
    }

    #[test]
    fn a_zone_is_identified_again_only_when_the_setting_changes() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut last = None;
        let mut identified = 0;
        let mut ask = |ms, setting: Option<u8>, name| {
            let zone = remembered(
                &mut last,
                at(ms),
                || setting,
                || {
                    identified += 1;
                    named(name).or_else(|| posix(name))
                },
            );
            (offset(zone), identified)
        };
        assert_eq!(ask(0, Some(1), "Asia/Seoul"), (-540, 1));
        // Within the second the setting is not even read.
        assert_eq!(ask(999, Some(2), "America/Bogota"), (-540, 1));
        assert_eq!(ask(1000, Some(1), "America/Bogota"), (-540, 1));
        // The reading above started a new second.
        assert_eq!(ask(1999, Some(2), "America/Bogota"), (-540, 1));
        assert_eq!(ask(2000, Some(2), "America/Bogota"), (300, 2));
        // A setting that cannot be read is never taken as unchanged.
        assert_eq!(ask(3000, None, "Asia/Seoul"), (-540, 3));
        assert_eq!(ask(4000, None, "America/Bogota"), (300, 4));
        // A zone that came from a file or a rule is read again although the setting is the same.
        assert_eq!(ask(5000, Some(3), "KST-9"), (-540, 5));
        assert_eq!(ask(6000, Some(3), "EST5"), (300, 6));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_setting_reading_sees_a_new_link() {
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!("pruv-setting-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let link = dir.join("localtime");
        let next = dir.join("next");
        let read = || setting::of(link.to_str().unwrap());
        assert!(read().is_none());
        symlink("a", &link).unwrap();
        let first = read();
        assert!(first.is_some() && first == read());
        // Replaced the way `systemsetup` and `ln -sf` do it, also with the same target.
        for target in ["b", "b"] {
            let before = read();
            symlink(target, &next).unwrap();
            std::fs::rename(&next, &link).unwrap();
            assert!(read() != before);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Changes the zone of the machine, so it runs only where that is asked for (CI runners).
    #[test]
    #[ignore = "changes the system time zone"]
    fn a_running_program_follows_the_system_zone() {
        if std::env::var_os("PRUV_CHANGE_SYSTEM_ZONE").is_none() {
            return;
        }
        fn command(line: &[&str]) {
            let status = std::process::Command::new(line[0])
                .args(&line[1..])
                .status()
                .unwrap();
            assert!(status.success(), "{line:?}: {status}");
        }
        fn set(iana: &str, windows: &str) {
            if cfg!(windows) {
                command(&["tzutil", "/s", windows]);
            } else if cfg!(target_os = "macos") {
                command(&["sudo", "-n", "systemsetup", "-settimezone", iana]);
            } else {
                command(&["sudo", "-n", "timedatectl", "set-timezone", iana]);
            }
        }
        let now = || offset(system());
        // Twice, so that the second change finds a remembered setting.
        for (iana, windows, minutes) in [
            ("Asia/Tokyo", "Tokyo Standard Time", -540),
            ("America/Bogota", "SA Pacific Standard Time", 300),
        ] {
            set(iana, windows);
            std::thread::sleep(Duration::from_millis(1100));
            assert_eq!(now(), minutes, "{iana}");
            // An unchanged setting keeps the answer.
            std::thread::sleep(Duration::from_millis(1100));
            assert_eq!(now(), minutes, "{iana}");
        }
        // macOS lists no `Etc/UTC`.
        set(
            if cfg!(target_os = "macos") {
                "GMT"
            } else {
                "Etc/UTC"
            },
            "UTC",
        );
        std::thread::sleep(Duration::from_millis(1100));
        assert_eq!(now(), 0);
    }
}
