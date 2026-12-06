// Hand Rust for the pure judgement parts of Lair src/remote/receipt-store.ts (54e1878a).
// Byte walks use u8 / usize. SQL, the transaction, JSON.parse and the log stay on the host.

pub struct EvictPlan {
    pub drop_n: i64,
    pub new_count: i64,
    pub new_bytes: i64,
    pub dropped_at: i64,
}

fn day_ms() -> i64 {
    86_400_000
}

fn max_rows() -> i64 {
    10_000
}

fn max_bytes() -> i64 {
    16 * 1024 * 1024
}

fn byte_len(s: &str) -> usize {
    s.len()
}

fn byte(s: &str, i: usize) -> u8 {
    s.as_bytes()[i]
}

// JS `.length` of the text: one UTF-16 unit per ASCII / 2-byte / 3-byte code point, two for a 4-byte one.
fn utf16_units(s: &str) -> usize {
    let n = byte_len(s);
    let mut i = 0;
    let mut units = 0;
    while i < n {
        let b = byte(s, i);
        if b >= 240 {
            units += 2;
        } else if b >= 192 || b < 128 {
            units += 1;
        }
        i += 1;
    }
    units
}

// get (l69): 0 interrupted (anything else), 1 processing, 2 done.
pub fn state_code(state: &str) -> i64 {
    if state == "done" {
        return 2;
    }
    if state == "processing" {
        return 1;
    }
    0
}

// get (l69-74): state * 2 + 1 when a done row keeps its parsed result (result column not NULL and JSON.parse ok).
pub fn receipt_code(state: &str, result_null: bool, parse_ok: bool) -> i64 {
    let code = state_code(state);
    if code == 2 && !result_null && parse_ok {
        return code * 2 + 1;
    }
    code * 2
}

// begin (l84): Buffer.byteLength(requestId) + hash.length.
pub fn row_size(request_id: &str, hash: &str) -> i64 {
    byte_len(request_id) as i64 + utf16_units(hash) as i64
}

// trim (l115-124): `at` / `size` are the non-processing rows left after the 24 h delete, ordered by `at` ascending.
pub fn evict_plan(at: &[i64], size: &[i64], count0: i64, bytes0: i64, now: i64) -> EvictPlan {
    let n = at.len();
    let mut i = 0;
    let mut count = count0;
    let mut bytes = bytes0;
    let mut dropped = 0;
    while i < n && (count > max_rows() || bytes > max_bytes()) {
        count -= 1;
        bytes = bytes.wrapping_sub(size[i]);
        if now.wrapping_sub(at[i]) <= day_ms() && at[i] > dropped {
            dropped = at[i];
        }
        i += 1;
    }
    EvictPlan { drop_n: i as i64, new_count: count, new_bytes: bytes, dropped_at: dropped }
}

// trim (l125-127): the new droppedBefore, or -1 for no write.
pub fn dropped_update(dropped: i64, current: i64) -> i64 {
    if dropped > 0 && dropped > current {
        return dropped;
    }
    -1
}

// droppedBefore (l149): Number(value) for a plain decimal integer up to 2^53 - 1; -1 for every other text (host runs Number()).
pub fn dropped_value(text: &str) -> i64 {
    let n = byte_len(text);
    if n == 0 {
        return -1;
    }
    let mut i = 0;
    let mut value: i64 = 0;
    while i < n {
        let b = byte(text, i);
        if b < 48 || b > 57 {
            return -1;
        }
        value = value * 10 + (b - 48) as i64;
        if value > 9007199254740991 {
            return -1;
        }
        i += 1;
    }
    value
}
