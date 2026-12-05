// LMAP-FN hand Rust: the decision half of Lair src/backend/store-memory-expiry.ts (commit d4ba65e3), written as a Rust
// programmer would (std only, byte work on the UTF-8 text, Hinnant civil math). Same fns in the same order as
// root.pruv. The host keeps the local time-zone half (`new Date(y, m - 1, d, h, mi)` and its round trip: LMAPBB-G2),
// the SQL reads / writes and the table loop.

const DAY_MS: i64 = 86_400_000;
const ISO_MIN_MS: i64 = -62_167_219_200_000;

/// `Date.UTC(1000, 0, 1)`
pub fn min_ms() -> i64 {
    -30_610_224_000_000
}

/// `Date.UTC(9999, 11, 31, 23, 59, 59, 999)`
pub fn max_ms() -> i64 {
    253_402_300_799_999
}

// bench/l3/lib/isotime.pruv days_from_civil (copied unchanged in root.pruv; this is its hand shape).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let yy = y + 400 - (14 - m) / 12;
    let era = yy / 400;
    let yoe = yy - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 865_565
}

// bench/l3/lib/isotime.pruv iso_from_ms (copied unchanged in root.pruv; this is its hand shape): JS toISOString.
pub fn iso_from_ms(ms: i64) -> String {
    let t0 = ms - ISO_MIN_MS;
    let n = t0 / DAY_MS;
    let t = t0 - n * DAY_MS;
    let zz = n + 146_037;
    let era = zz / 146_097;
    let doe = zz - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mut m = mp + 3;
    let mut y = yoe + era * 400 - 400;
    if mp >= 10 {
        m = mp - 9;
        y += 1;
    }
    let h = t / 3_600_000;
    let mi = (t / 60_000) % 60;
    let s = (t / 1000) % 60;
    let f = t % 1000;
    let mut b = *b"0000-00-00T00:00:00.000Z";
    for (at, v, w) in [(0, y, 4), (5, m, 2), (8, d, 2), (11, h, 2), (14, mi, 2), (17, s, 2), (20, f, 3)] {
        let mut v = v;
        for k in (at..at + w).rev() {
            b[k] = b'0' + (v % 10) as u8;
            v /= 10;
        }
    }
    String::from_utf8(b.to_vec()).unwrap()
}

/// `.trim()` whitespace, ASCII only (KD-1).
fn is_ws(c: u8) -> bool {
    c == b' ' || (b'\t'..=b'\r').contains(&c)
}

/// `.trim()` start: the first non-whitespace index.
fn trim_start(s: &str) -> usize {
    let b = s.as_bytes();
    let mut a = 0;
    while a < b.len() && is_ws(b[a]) {
        a += 1;
    }
    a
}

/// `.trim()` end: one past the last non-whitespace index at or after `from`.
fn trim_end(s: &str, from: usize) -> usize {
    let b = s.as_bytes();
    let mut e = b.len();
    while e > from && is_ws(b[e - 1]) {
        e -= 1;
    }
    e
}

/// Two ASCII digits at k as a number, or -1.
fn two(b: &[u8], k: usize) -> i64 {
    let (x, y) = (b[k], b[k + 1]);
    if !x.is_ascii_digit() || !y.is_ascii_digit() {
        return -1;
    }
    (x - b'0') as i64 * 10 + (y - b'0') as i64
}

fn month_len(y: i64, m: i64) -> i64 {
    if m == 2 {
        if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) {
            return 29;
        }
        return 28;
    }
    if m == 4 || m == 6 || m == 9 || m == 11 {
        return 30;
    }
    31
}

/// `validParts`: the `Date.UTC` round trip. Years 0..99 never round-trip (Date.UTC maps them to 1900..1999).
pub fn valid_parts(y: i64, m: i64, d: i64, h: i64, mi: i64) -> bool {
    y >= 100 && (1..=12).contains(&m) && d >= 1 && d <= month_len(y, m) && (0..24).contains(&h) && (0..60).contains(&mi)
}

/// `WITH_OFFSET` (with `i`) on b[a..e], `validParts`, `second > 59` and the `Date.parse` of the rebuilt text: the UTC ms,
/// or None (no match, invalid parts or an offset Date.parse rejects).
fn zoned_in(b: &[u8], a: usize, e: usize) -> Option<i64> {
    if e - a < 17 {
        return None;
    }
    let (y1, y2, mo, d, h, mi) = (two(b, a), two(b, a + 2), two(b, a + 5), two(b, a + 8), two(b, a + 11), two(b, a + 14));
    let sep = b[a + 10];
    if y1 < 0 || y2 < 0 || mo < 0 || d < 0 || h < 0 || mi < 0 || b[a + 4] != b'-' || b[a + 7] != b'-'
        || (sep != b'T' && sep != b't' && sep != b' ') || b[a + 13] != b':' {
        return None;
    }
    let mut p = a + 16;
    let mut sec = 0;
    let mut frac = 0;
    if b[p] == b':' {
        if p + 3 > e {
            return None;
        }
        sec = two(b, p + 1);
        if sec < 0 {
            return None;
        }
        p += 3;
        if p < e && b[p] == b'.' {
            let mut q = p + 1;
            while q < e && b[q].is_ascii_digit() {
                if q - p <= 3 {
                    frac = frac * 10 + (b[q] - b'0') as i64;
                }
                q += 1;
            }
            if q == p + 1 {
                return None;
            }
            if q - p == 2 {
                frac *= 100;
            } else if q - p == 3 {
                frac *= 10;
            }
            p = q;
        }
    }
    if p >= e {
        return None;
    }
    let c = b[p];
    let mut off = 0;
    if c == b'Z' || c == b'z' {
        if p + 1 != e {
            return None;
        }
    } else if c == b'+' || c == b'-' {
        let mut om = -1;
        if e - p == 6 && b[p + 3] == b':' {
            om = two(b, p + 4);
        } else if e - p == 5 {
            om = two(b, p + 3);
        }
        let mut oh = -1;
        if e - p >= 5 {
            oh = two(b, p + 1);
        }
        if oh < 0 || om < 0 || oh > 23 || om > 59 {
            return None;
        }
        off = oh * 3_600_000 + om * 60_000;
        if c == b'-' {
            off = -off;
        }
    } else {
        return None;
    }
    let y = y1 * 100 + y2;
    if !valid_parts(y, mo, d, h, mi) || sec > 59 {
        return None;
    }
    Some(days_from_civil(y, mo, d) * DAY_MS + h * 3_600_000 + mi * 60_000 + sec * 1000 + frac - off)
}

/// `LOCAL` on b[a..e] and `validParts` (hour 23, minute 59 for a date alone).
fn local_ok(b: &[u8], a: usize, e: usize) -> bool {
    let n = e - a;
    if n != 10 && n != 16 {
        return false;
    }
    let (y1, y2, mo, d) = (two(b, a), two(b, a + 2), two(b, a + 5), two(b, a + 8));
    if y1 < 0 || y2 < 0 || mo < 0 || d < 0 || b[a + 4] != b'-' || b[a + 7] != b'-' {
        return false;
    }
    let mut h = 23;
    let mut mi = 59;
    if n == 16 {
        h = two(b, a + 11);
        mi = two(b, a + 14);
        if (b[a + 10] != b'T' && b[a + 10] != b' ') || b[a + 13] != b':' || h < 0 || mi < 0 {
            return false;
        }
    }
    valid_parts(y1 * 100 + y2, mo, d, h, mi)
}

/// `readable`: the toISOString text of an ms in MIN_MS..=MAX_MS, else None.
pub fn canonical_text(ms: i64) -> Option<String> {
    if ms < min_ms() || ms > max_ms() {
        return None;
    }
    Some(iso_from_ms(ms))
}

/// `CANONICAL.test(text)` on the raw text: `YYYY-MM-DDTHH:MM:SS.mmmZ`.
pub fn is_canonical(text: &str) -> bool {
    let b = text.as_bytes();
    if b.len() != 24 {
        return false;
    }
    two(b, 0) >= 0 && two(b, 2) >= 0 && b[4] == b'-' && two(b, 5) >= 0 && b[7] == b'-' && two(b, 8) >= 0 && b[10] == b'T'
        && two(b, 11) >= 0 && b[13] == b':' && two(b, 14) >= 0 && b[16] == b':' && two(b, 17) >= 0 && b[19] == b'.'
        && two(b, 20) >= 0 && b[22].is_ascii_digit() && b[23] == b'Z'
}

/// The zoned half of `canonical`: the UTC ms of the trimmed text, or None when it does not read (before `readable`).
pub fn zoned_ms(text: &str) -> Option<i64> {
    let a = trim_start(text);
    let e = trim_end(text, a);
    zoned_in(text.as_bytes(), a, e)
}

/// The local form of the trimmed text as [year, month, day, hour, minute] for the host's local Date, or empty.
pub fn local_parts(text: &str) -> Vec<i64> {
    let a = trim_start(text);
    let e = trim_end(text, a);
    let b = text.as_bytes();
    if !local_ok(b, a, e) {
        return Vec::new();
    }
    let mut h = 23;
    let mut mi = 59;
    if e - a == 16 {
        h = two(b, a + 11);
        mi = two(b, a + 14);
    }
    vec![two(b, a) * 100 + two(b, a + 2), two(b, a + 5), two(b, a + 8), h, mi]
}

/// The row decision of `migrateMemoryExpiry`: the value to write, or None to leave the row. `local_ms` / `local_same`
/// are the host's local Date of `local_parts(text)` (ignored for other texts).
pub fn fix_row(text: &str, local_ms: i64, local_same: bool) -> Option<String> {
    if is_canonical(text) {
        return None;
    }
    let a = trim_start(text);
    let e = trim_end(text, a);
    let b = text.as_bytes();
    match zoned_in(b, a, e) {
        Some(ms) => return canonical_text(ms),
        None => {}
    }
    if !local_ok(b, a, e) || !local_same {
        return None;
    }
    canonical_text(local_ms)
}
