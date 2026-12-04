// LG-TIME-F hand Rust: the same three Lair functions and the two ISO entries, written as a Rust programmer would
// (std only, byte work on the UTF-8 text, Hinnant civil math). Same pub fns in the same order as root.pruv.

const ISO_MIN_MS: i64 = -62_167_219_200_000;
const ISO_MAX_MS: i64 = 253_402_300_799_999;
const DAY_MS: i64 = 86_400_000;

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn push2(out: &mut Vec<u8>, v: i64) {
    out.push(b'0' + (v / 10) as u8);
    out.push(b'0' + (v % 10) as u8);
}

pub fn iso_text(ms: i64) -> String {
    assert!((ISO_MIN_MS..=ISO_MAX_MS).contains(&ms));
    let days = ms.div_euclid(DAY_MS);
    let t = ms.rem_euclid(DAY_MS);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    let mut out = Vec::with_capacity(24);
    push2(&mut out, y / 100);
    push2(&mut out, y % 100);
    out.push(b'-');
    push2(&mut out, m);
    out.push(b'-');
    push2(&mut out, d);
    out.push(b'T');
    push2(&mut out, t / 3_600_000);
    out.push(b':');
    push2(&mut out, t / 60_000 % 60);
    out.push(b':');
    push2(&mut out, t / 1000 % 60);
    out.push(b'.');
    out.push(b'0' + (t % 1000 / 100) as u8);
    push2(&mut out, t % 100);
    out.push(b'Z');
    String::from_utf8(out).unwrap()
}

fn digits(b: &[u8], at: usize, n: usize) -> Option<i64> {
    let mut v = 0;
    for &c in &b[at..at + n] {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as i64;
    }
    Some(v)
}

pub fn iso_parse(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let n = b.len();
    if ![10, 20, 24, 25, 29].contains(&n) || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, d) = (digits(b, 0, 4)?, digits(b, 5, 2)?, digits(b, 8, 2)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = days_from_civil(y, m, d) * DAY_MS;
    if n == 10 {
        return Some(day);
    }
    if b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (h, mi, s) = (digits(b, 11, 2)?, digits(b, 14, 2)?, digits(b, 17, 2)?);
    if h > 24 || mi > 59 || s > 59 {
        return None;
    }
    let mut zone = 19;
    let mut f = 0;
    if n == 24 || n == 29 {
        if b[19] != b'.' {
            return None;
        }
        f = digits(b, 20, 3)?;
        zone = 23;
    }
    if h == 24 && (mi | s | f) != 0 {
        return None;
    }
    let off = if n == 20 || n == 24 {
        if b[zone] != b'Z' {
            return None;
        }
        0
    } else {
        let sign = match b[zone] { b'+' => 1, b'-' => -1, _ => return None };
        if b[zone + 3] != b':' {
            return None;
        }
        let (oh, om) = (digits(b, zone + 1, 2)?, digits(b, zone + 4, 2)?);
        if oh > 23 || om > 59 {
            return None;
        }
        sign * (oh * 3_600_000 + om * 60_000)
    };
    Some(day + h * 3_600_000 + mi * 60_000 + s * 1000 + f - off)
}

pub fn evidence_alive(checked_at: &str, minutes: Option<i64>, now: i64) -> bool {
    let (Some(m), Some(checked)) = (minutes, iso_parse(checked_at)) else { return false };
    match checked.checked_add(m.saturating_mul(60_000)) {
        Some(end) => end > now,
        None => m > 0,
    }
}

pub fn reset_near_ms() -> i64 {
    48 * 60 * 60 * 1000
}

pub fn reset_is_near(resets_at: &Option<String>, now: i64) -> bool {
    match resets_at.as_deref().and_then(iso_parse) {
        Some(at) => at > now && at - now <= reset_near_ms(),
        None => false,
    }
}

pub fn budget_shown_minutes(active_ms: i64, active_since: &Option<String>, now: i64) -> i64 {
    let running = active_since.as_deref().and_then(iso_parse).map_or(0, |at| (now - at).max(0));
    (active_ms + running).div_euclid(60_000)
}
