// LMAP-DZ / LMAP-ABO hand Rust (written first): Lair dc75b4738 src/backend/change-stamps.ts, `createChangeStamps` minus
// the timer object: the state, `arm`'s delay, the timer fire decision, `memoryChanged`, `rulesChanged`, `fields`,
// `dispose`, as a fold of a list of `Op` into a list of `Event` (README.md "Entries"), with `EXPIRY_TIMER_MAX_DELAY_MS`
// of src/shared/common-memory.ts:10 as a fn. `iso_parse` / `digits` / `days_from_civil` are copied unchanged from
// bench/l3/isotime/hand/isotime.rs (the hand side of `ms_from_iso`).
#![allow(dead_code)]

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

fn iso_parse(text: &str) -> Option<i64> {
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

// memoryChanged(), memoryChanged(true), rulesChanged(), fields(), the timer callback (the instant it was armed for, the
// clock at the wake, the host's edge.closed() answer), dispose()
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Op { Memory, MemoryEdge, Rules, Fields, Fire(i64, i64, bool), Dispose }

// an arm request, one fields() answer (common_memory, edges, rules), edge.notify(), a wake after dispose(), a wake while
// closing
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Event { Arm, Fields(usize, usize, i64), Notify, StopDisposed, StopClosed }

// EXPIRY_TIMER_MAX_DELAY_MS (common-memory.ts:10)
pub fn expiry_timer_max_delay_ms() -> i64 {
    2_147_483_647
}

// `next ? Date.parse(next) : NaN` with `Number.isFinite`: the instant, or None for no timer
pub fn next_at_ms(has_next: bool, next_at: &str) -> Option<i64> {
    if !has_next || next_at.len() == 0 {
        return None;
    }
    iso_parse(next_at)
}

// Math.min(EXPIRY_TIMER_MAX_DELAY_MS, Math.max(0, at - now + 50))
pub fn delay_for(at_ms: i64, now: i64) -> i64 {
    let d = at_ms - now + 50;
    if d < 0 {
        return 0;
    }
    if d > expiry_timer_max_delay_ms() {
        return expiry_timer_max_delay_ms();
    }
    d
}

// arm's timer delay for the host's next() answer, None = no timer
pub fn arm_delay(has_next: bool, next_at: &str, now: i64) -> Option<i64> {
    match next_at_ms(has_next, next_at) {
        None => { None }
        Some(at) => { Some(delay_for(at, now)) }
    }
}

// the timer callback's `Date.now() >= at`
pub fn fire_due(at_ms: i64, now: i64) -> bool {
    now >= at_ms
}

// the change stamps over a list of ops
pub fn fold_stamps(start: i64, ops: &[Op]) -> Vec<Event> {
    let mut out: Vec<Event> = Vec::new();
    let mut common_memory: usize = 0;
    let mut edges: usize = 0;
    let mut rules: i64 = start;
    let mut stale = true;
    let mut disposed = false;
    let n = ops.len();
    let mut i = 0;
    while i < n {
        let op = ops[i];
        match op {
            Op::Memory => {
                common_memory += 1;
                stale = true;
            }
            Op::MemoryEdge => {
                common_memory += 1;
                edges += 1;
                stale = true;
            }
            Op::Rules => {
                rules += 1;
            }
            Op::Fields => {
                if stale {
                    stale = false;
                    if !disposed {
                        out.push(Event::Arm);
                    }
                }
                out.push(Event::Fields(common_memory, edges, rules));
            }
            Op::Fire(at, now, closed) => {
                if disposed {
                    out.push(Event::StopDisposed);
                } else if closed {
                    out.push(Event::StopClosed);
                } else if fire_due(at, now) {
                    common_memory += 1;
                    edges += 1;
                    stale = true;
                    out.push(Event::Notify);
                } else {
                    stale = false;
                    out.push(Event::Arm);
                }
            }
            Op::Dispose => {
                disposed = true;
            }
        }
        i += 1;
    }
    out
}
