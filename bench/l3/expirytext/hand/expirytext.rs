pub const MARGIN_MS: i64 = 500;
pub const MINUTE: i64 = 60_000;
pub const RESYNC_MS: i64 = 30_000;

pub fn is_expired(expired: bool) -> bool {
    expired
}

pub fn is_timed(expired: bool, expires_at: Option<&str>) -> bool {
    !is_expired(expired) && expires_at.is_some()
}

#[derive(Debug)]
pub enum LeftBucket { Ended, Minutes(usize), Hours(usize), Today, Tomorrow, Date }

fn remaining_ms_rounded_up(at: i64, now: i64) -> i64 {
    if at <= now { MINUTE } else { ((at - now - 1) / MINUTE + 1) * MINUTE }
}

fn minutes_left(at: i64, now: i64) -> usize {
    (remaining_ms_rounded_up(at, now) / MINUTE) as usize
}

pub fn left_bucket(expired: bool, at: i64, now: i64, day_diff: i64) -> LeftBucket {
    if expired { return LeftBucket::Ended; }
    match minutes_left(at, now) {
        n @ 1..=59 => LeftBucket::Minutes(n),
        n @ 60..=179 => LeftBucket::Hours(n / 60),
        _ => match day_diff {
            0 => LeftBucket::Today,
            1 => LeftBucket::Tomorrow,
            _ => LeftBucket::Date,
        },
    }
}

pub fn next_text_change(at: i64, now: i64, next_midnight: i64) -> i64 {
    const HOUR: i64 = 60 * MINUTE;
    let remaining = remaining_ms_rounded_up(at, now);
    if remaining < HOUR {
        at - (remaining - MINUTE)
    } else if remaining < 3 * HOUR {
        at - (remaining / HOUR * HOUR - MINUTE)
    } else {
        next_midnight.min(at - 179 * MINUTE)
    }
}

pub fn due(at: i64, since: i64) -> i64 {
    if at > since { at } else { since + RESYNC_MS }
}

pub fn is_due(at: i64, since: i64, woke: i64) -> bool {
    at <= woke && (at > since || woke - since >= RESYNC_MS)
}

#[derive(Clone, Copy)]
pub enum ExpiryKey { Keep, Unset, Clear, Hour, Today, Tomorrow, Week, Custom }

#[derive(Debug)]
pub enum Resolved { Keep, Clear, Invalid, At(i64) }

pub fn resolve_expiry(key: ExpiryKey, picked_at: Option<i64>, now: i64,
                      today: i64, tomorrow: i64, custom_at: i64, custom_ok: bool) -> Resolved {
    let base = picked_at.unwrap_or(now);
    let at = match key {
        ExpiryKey::Keep => return Resolved::Keep,
        ExpiryKey::Unset => return Resolved::Invalid,
        ExpiryKey::Clear => return Resolved::Clear,
        ExpiryKey::Hour => base + 3_600_000,
        ExpiryKey::Today => today,
        ExpiryKey::Tomorrow => tomorrow,
        ExpiryKey::Week => base + 7 * 86_400_000,
        ExpiryKey::Custom if custom_ok => custom_at,
        ExpiryKey::Custom => return Resolved::Invalid,
    };
    if at > now { Resolved::At(at) } else { Resolved::Invalid }
}

#[derive(Debug)]
pub struct Fields {
    pub year: usize,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

pub fn parse_custom(date: &str, time: &str) -> Option<Fields> {
    fn pair(a: u8, b: u8) -> Option<u8> {
        (a.is_ascii_digit() && b.is_ascii_digit()).then(|| (a - b'0') * 10 + (b - b'0'))
    }
    let &[y0, y1, y2, y3, b'-', m0, m1, b'-', d0, d1] = date.as_bytes() else {
        return None;
    };
    let &[h0, h1, b':', n0, n1] = time.as_bytes() else {
        return None;
    };
    Some(Fields {
        year: usize::from(pair(y0, y1)?) * 100 + usize::from(pair(y2, y3)?),
        month: pair(m0, m1)?,
        day: pair(d0, d1)?,
        hour: pair(h0, h1)?,
        minute: pair(n0, n1)?,
    })
}
