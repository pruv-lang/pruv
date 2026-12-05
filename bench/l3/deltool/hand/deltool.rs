// LMAP-FM hand Rust: Lair d4ba65e3 src/backend/delegation/tool.ts (`workerMinutes`, `requestedInput`, `remainingMs`,
// the deadline decision of `deadlineGuard`, `delegationMinutes`) and the constants of src/shared/contracts.ts:1085-1087
// and src/shared/delegation-write-limits.ts:4, written as a Rust programmer would: per-field params, i64 mode / kind
// codes (README "Entries"), `Date.parse` as the ISO parse of the isotime lib (copied unchanged below from
// bench/l3/ckptkeep/hand, itself the bench/l3/isotime/hand `iso_parse`). Same pub fns in the same order as root.pruv.

// mode codes: research 0, generate 1, write 2, check 3, command 4, any other text / absent 5
const WRITE: i64 = 2;
const CHECK: i64 = 3;
// value kind codes (host `typeof` / `Number.isInteger`): absent 0, integer 1, other number 2, not a number 3
const ABSENT: i64 = 0;
const INTEGER: i64 = 1;
const OTHER_NUMBER: i64 = 2;
// delegation_minutes error codes
const NO_ERROR: i64 = 0;
const RANGE_ERROR: i64 = 1;
const MINUTE_MS: i64 = 60_000;

// isotime (copied unchanged)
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

// isotime ms_from_iso (R-6k-1): the two ISO forms Lair writes, None for any other text
fn ms_from_iso(text: &str) -> Option<i64> {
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

// ---------------------------------------------------------------- constants (contracts.ts:1085-1087, delegation-write-limits.ts:4)

pub fn delegation_timeout_default() -> i64 {
    15
}

pub fn check_timeout_default() -> i64 {
    30
}

pub fn delegation_timeout_max() -> i64 {
    120
}

pub fn write_timeout_default() -> i64 {
    30
}

// ---------------------------------------------------------------- tool.ts

// `workerMinutes` (tool.ts:38): the stored minutes, else the mode default
pub fn worker_minutes(mode: i64, has_timeout: bool, timeout: i64) -> i64 {
    if has_timeout {
        return timeout;
    }
    if mode == WRITE {
        return write_timeout_default();
    }
    if mode == CHECK {
        return check_timeout_default();
    }
    delegation_timeout_default()
}

// `requestedInput` (tool.ts:41): keep mask [target, role, mode code or -1, folder, timeoutMinutes]
pub fn requested_mask(mode: i64, has_target: bool, has_role: bool, folder: &str, has_folder_text: bool, timeout_kind: i64) -> Vec<i64> {
    let mut out = Vec::with_capacity(5);
    out.push(has_target as i64);
    out.push(has_role as i64);
    out.push(if mode <= CHECK { mode } else { -1 });
    out.push((has_folder_text && !folder.is_empty()) as i64);
    out.push((timeout_kind == INTEGER || timeout_kind == OTHER_NUMBER) as i64);
    out
}

// `remainingMs` (tool.ts:48): None when the date is unreadable (NaN in TS)
pub fn remaining_ms(deadline_at: &str, has_deadline: bool, created_at: &str, mode: i64, has_timeout: bool, timeout: i64, now_ms: i64) -> Option<i64> {
    if has_deadline && !deadline_at.is_empty() {
        return match ms_from_iso(deadline_at) {
            None => None,
            Some(d) => Some(d - now_ms),
        };
    }
    match ms_from_iso(created_at) {
        None => None,
        Some(c) => Some(c + worker_minutes(mode, has_timeout, timeout) * MINUTE_MS - now_ms),
    }
}

// the deadline decision of `deadlineGuard` (tool.ts:56): -1 never fires, else the timer delay
pub fn guard_delay(deadline_at: &str, has_deadline: bool, now_ms: i64) -> i64 {
    if !has_deadline || deadline_at.is_empty() {
        return -1;
    }
    match ms_from_iso(deadline_at) {
        None => -1,
        Some(d) => {
            if d - now_ms > 0 {
                d - now_ms
            } else {
                0
            }
        }
    }
}

// `delegationMinutes` (tool.ts:74): [minutes, error code]
pub fn delegation_minutes(mode: i64, kind: i64, value: i64) -> Vec<i64> {
    let fallback = worker_minutes(mode, false, 0);
    let mut out = Vec::with_capacity(2);
    if kind == ABSENT {
        out.push(fallback);
        out.push(NO_ERROR);
        return out;
    }
    if kind != INTEGER || value < 1 || value > delegation_timeout_max() {
        out.push(fallback);
        out.push(RANGE_ERROR);
        return out;
    }
    out.push(value);
    out.push(NO_ERROR);
    out
}
