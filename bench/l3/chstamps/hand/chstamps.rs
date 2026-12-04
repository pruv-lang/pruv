// LMAP-DZ hand Rust (written first): Lair b64726c5 src/backend/change-stamps.ts, `createChangeStamps` minus the timer
// object: the state, `arm`'s delay, the timer fire decision, `memoryChanged`, `rulesChanged`, `fields`, `dispose`, as an
// op-stream fold (README.md "Entries"), with `EXPIRY_TIMER_MAX_DELAY_MS` of src/shared/common-memory.ts:10 as a fn.
// `iso_parse` / `digits` / `days_from_civil` are copied unchanged from bench/l3/isotime/hand/isotime.rs (the hand side
// of `ms_from_iso`).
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

// EXPIRY_TIMER_MAX_DELAY_MS (common-memory.ts:10)
pub fn expiry_timer_max_delay_ms() -> i64 {
    2_147_483_647
}

// op codes of the fold
pub fn op_memory() -> i64 { 1 }
pub fn op_memory_edge() -> i64 { 2 }
pub fn op_rules() -> i64 { 3 }
pub fn op_fields() -> i64 { 4 }
pub fn op_fire() -> i64 { 5 }
pub fn op_dispose() -> i64 { 6 }

// output codes of the fold
pub fn out_arm() -> i64 { 1 }
pub fn out_fields() -> i64 { 2 }
pub fn out_notify() -> i64 { 3 }
pub fn out_stop_disposed() -> i64 { 4 }
pub fn out_stop_closed() -> i64 { 5 }

// `next ? Date.parse(next) : NaN` with `Number.isFinite`: the instant, or i64::MIN for no timer
pub fn next_at_ms(has_next: i64, next_at: &str) -> i64 {
    if has_next == 0 || next_at.is_empty() {
        return i64::MIN;
    }
    match iso_parse(next_at) {
        Some(v) => v,
        None => i64::MIN,
    }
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

// arm's timer delay for the host's next() answer, -1 = no timer
pub fn arm_delay(has_next: i64, next_at: &str, now: i64) -> i64 {
    let at = next_at_ms(has_next, next_at);
    if at == i64::MIN {
        return -1;
    }
    delay_for(at, now)
}

// the timer callback's `Date.now() >= at`
pub fn fire_due(at_ms: i64, now: i64) -> bool {
    now >= at_ms
}

// fields(): 1 = commonMemoryStamp present, 2 = commonMemoryEdges present
pub fn present_bits(common_memory: i64, edges: i64) -> i64 {
    let mut b = 0;
    if common_memory != 0 {
        b += 1;
    }
    if edges != 0 {
        b += 2;
    }
    b
}

// the change stamps over an op stream; args holds (at, now, closed) per op (only fire ops read them)
pub fn fold_stamps(start: i64, ops: &[i64], args: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut common_memory: i64 = 0;
    let mut edges: i64 = 0;
    let mut rules: i64 = start;
    let mut stale = true;
    let mut disposed = false;
    let mut i = 0;
    while i < ops.len() {
        let op = ops[i];
        if op == op_memory() {
            common_memory += 1;
            stale = true;
        } else if op == op_memory_edge() {
            common_memory += 1;
            edges += 1;
            stale = true;
        } else if op == op_rules() {
            rules += 1;
        } else if op == op_fields() {
            if stale {
                stale = false;
                if !disposed {
                    out.push(out_arm());
                }
            }
            out.push(out_fields());
            out.push(present_bits(common_memory, edges));
            out.push(common_memory);
            out.push(edges);
            out.push(rules);
        } else if op == op_fire() {
            if disposed {
                out.push(out_stop_disposed());
            } else if args[3 * i + 2] != 0 {
                out.push(out_stop_closed());
            } else if fire_due(args[3 * i], args[3 * i + 1]) {
                common_memory += 1;
                edges += 1;
                stale = true;
                out.push(out_notify());
            } else {
                stale = false;
                out.push(out_arm());
            }
        } else if op == op_dispose() {
            disposed = true;
        }
        i += 1;
    }
    out
}
