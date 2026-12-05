// LMAP-HJ: delegation card decisions from Lair 6e7cbdaa.
// The JS `\s` char starting at `k` (U+0009-000D, U+0020, U+00A0, U+1680, U+2000-200A, U+2028, U+2029, U+202F,
// U+205F, U+3000, U+FEFF): its UTF-8 length, 0 if none. (LMAP-AZ diagredact `space_len`.)
fn space_len(b: &[u8], k: usize) -> usize {
    let n = b.len();
    let c = b[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 194 && k + 1 < n && b[k + 1] == 160 {
        return 2;
    }
    if k + 2 >= n {
        return 0;
    }
    let (c1, c2) = (b[k + 1], b[k + 2]);
    if c == 225 && c1 == 154 && c2 == 128 {
        return 3;
    }
    if c == 226 && c1 == 128 && (c2 <= 138 || c2 == 168 || c2 == 169 || c2 == 175) && c2 >= 128 {
        return 3;
    }
    if c == 226 && c1 == 129 && c2 == 159 {
        return 3;
    }
    if c == 227 && c1 == 128 && c2 == 128 {
        return 3;
    }
    if c == 239 && c1 == 187 && c2 == 191 {
        return 3;
    }
    0
}

#[derive(Clone, Copy)]
pub struct ByteRange { pub first: i64, pub last: i64 }

fn trim_end(b: &[u8], start: usize, mut end: usize) -> usize {
    while end > start {
        let mut p = end - 1;
        while p > start && b[p] >= 128 && b[p] < 192 {
            p -= 1;
        }
        if space_len(b, p) == 0 { break; }
        end = p;
    }
    end
}

fn line_break(b: &[u8], p: usize) -> bool {
    b[p] == 10 || b[p] == 13
        || (b[p] == 226 && p + 2 < b.len() && b[p + 1] == 128
            && (b[p + 2] == 168 || b[p + 2] == 169))
}

pub fn split_tag_range(name: &str) -> ByteRange {
    let b = name.as_bytes();
    let n = b.len();
    let miss = ByteRange { first: n as i64, last: -1 };
    if n < 3 || b[n - 1] != 41 { return miss; }
    let mut open = n - 2;
    while open > 0 && b[open] != 40 && b[open] != 41 {
        open -= 1;
    }
    if open == 0 || b[open] != 40 { return miss; }
    let end = trim_end(b, 0, open);
    if end == 0 { return miss; }
    let mut p = end;
    while p > 0 {
        p -= 1;
        if line_break(b, p) { return miss; }
    }
    ByteRange { first: end as i64, last: open as i64 }
}

pub fn first_line_range(input: &str) -> ByteRange {
    let b = input.as_bytes();
    let n = b.len();
    let mut start = 0;
    while start < n {
        let width = space_len(b, start);
        if width == 0 { break; }
        start += width;
    }
    if start == n { return ByteRange { first: 0, last: 0 }; }
    let mut end = start + 1;
    while end < n && b[end] != 10 { end += 1; }
    ByteRange { first: start as i64, last: trim_end(b, start, end) as i64 }
}

pub fn never() -> i64 { 17_280_000_000_000_001 }
pub fn command_warn() -> i64 { 180_000 }
pub fn soon_limit() -> i64 { 300_000 }

pub fn long_ms(is_command: bool, long_sec: i64) -> i64 {
    if is_command { long_sec * 1000 } else { never() }
}

pub fn warn_ms(is_command: bool, created_known: bool, created_ms: i64, warn_known: bool, warn_at_ms: i64) -> i64 {
    if is_command { return command_warn(); }
    if !created_known || !warn_known { return never(); }
    let delta = warn_at_ms - created_ms;
    if delta < 0 { 0 } else { delta }
}

pub fn ended_code(status: i64, outcome: i64, apply_waiting: bool) -> i64 {
    if status == 1 {
        if outcome == 1 { return 7; }
        if outcome == 2 { return 8; }
        if outcome == 4 { return 9; }
        if apply_waiting { return 11; }
    }
    if status == 2 && outcome == 3 { return 10; }
    status
}

pub fn deadline_code(left_known: bool, left_ms: i64) -> i64 {
    if !left_known || left_ms > soon_limit() { return 0; }
    if left_ms > 0 { 1 } else { 2 }
}

pub fn running_code(elapsed_known: bool, elapsed_ms: i64, warn_ms: i64, long_ms: i64) -> i64 {
    if !elapsed_known { return 0; }
    let elapsed = if elapsed_ms < 0 { 0 } else { elapsed_ms };
    if elapsed >= long_ms { return 2; }
    if elapsed >= warn_ms { return 1; }
    0
}

#[derive(Clone, Copy)]
pub struct StateParts { pub label: i64, pub took_ms: i64, pub exit_suffix: bool }

pub fn state_parts(
    status: i64, outcome: i64, apply_waiting: bool,
    created_known: bool, created_ms: i64, completed_known: bool, completed_ms: i64,
    with_exit: bool, is_command: bool, has_exit_code: bool, exit_code: i64,
) -> StateParts {
    let mut took_ms = -1;
    if created_known && completed_known {
        let delta = completed_ms - created_ms;
        if delta >= 0 { took_ms = if delta < 1000 { 1000 } else { delta }; }
    }
    let exit_suffix = with_exit && is_command && has_exit_code && !(exit_code == 0 && status == 1);
    StateParts { label: ended_code(status, outcome, apply_waiting), took_ms, exit_suffix }
}

pub fn correction_pending(has_corrected_at: bool, has_correction_delivered: bool) -> bool {
    has_corrected_at && !has_correction_delivered
}

pub fn active(status: i64) -> bool { status == 0 || status == 1 || status == 2 }

pub fn wait_reason(
    turn_ids: &[i64], turn_statuses: &[i64], ids: &[i64], delegation_turns: &[i64],
    statuses: &[i64], canceled: &[bool], id: i64, turn_id: i64,
) -> i64 {
    let mut turn_active = false;
    let mut t = 0;
    while t < turn_ids.len() {
        if turn_ids[t] == turn_id {
            turn_active = active(turn_statuses[t]);
            break;
        }
        t += 1;
    }
    let mut i = 0;
    while i < ids.len() {
        if ids[i] != id && delegation_turns[i] == turn_id && statuses[i] == 0 && !canceled[i] {
            return 10;
        }
        i += 1;
    }
    if turn_active { 9 } else { 10 }
}

pub fn steer_state_code(status: i64) -> i64 {
    if status == 0 { return 12; }
    if status == 1 { return 5; }
    if status == 2 { return 6; }
    7
}

fn contains(ids: &[i64], start: usize, end: usize, id: i64) -> bool {
    let mut i = start;
    while i < end {
        if ids[i] == id { return true; }
        i += 1;
    }
    false
}

pub fn delivery_code(
    status: i64, delivered: bool, corrected: bool, correction_delivered: bool, delivery_wait: bool,
    queue_held: &[bool], queue_ids: &[i64], queue_ends: &[i64],
    steer_statuses: &[i64], steer_ids: &[i64], steer_ends: &[i64], turn_delivery: &[i64],
    turn_ids: &[i64], turn_statuses: &[i64], ids: &[i64], delegation_turns: &[i64],
    statuses: &[i64], canceled: &[bool], id: i64, turn_id: i64,
) -> i64 {
    if status == 0 { return 0; }
    let pending = correction_pending(corrected, correction_delivered);
    if status == 5 && !(delivered && pending) { return 1; }
    if delivered { return if pending { 2 } else { 0 }; }
    let mut q = 0;
    let mut start = 0;
    while q < queue_ends.len() {
        let end = queue_ends[q] as usize;
        if contains(queue_ids, start, end, id) {
            return if queue_held[q] { 3 } else { 4 };
        }
        start = end;
        q += 1;
    }
    let mut s = steer_ends.len();
    while s > 0 {
        s -= 1;
        let from = if s == 0 { 0 } else { steer_ends[s - 1] as usize };
        if contains(steer_ids, from, steer_ends[s] as usize, id) {
            let code = steer_state_code(steer_statuses[s]);
            return if code == 12 { 0 } else { code };
        }
    }
    if contains(turn_delivery, 0, turn_delivery.len(), id) { return 8; }
    if delivery_wait {
        return wait_reason(turn_ids, turn_statuses, ids, delegation_turns, statuses, canceled, id, turn_id);
    }
    11
}

pub fn usage_code(input: i64, cached_known: bool, cached: i64) -> i64 {
    if !cached_known || cached > input { return 0; }
    if cached > 0 { 1 } else { 2 }
}

pub fn usage_title_code(input: i64, cached_known: bool, cached: i64) -> i64 {
    if !cached_known { return 1; }
    if cached > input { return 0; }
    2
}

pub fn usage_fresh(input: i64, cached: i64) -> i64 {
    let delta = input - cached;
    if delta < 0 { 0 } else { delta }
}
