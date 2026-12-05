use std::collections::HashSet;
use std::fmt::Write;

pub fn version() -> i64 {
    1
}

pub fn save_ms() -> i64 {
    250
}

pub fn scope_limit() -> i64 {
    100
}

pub fn total_limit() -> i64 {
    2000
}

pub fn url_limit() -> i64 {
    8192
}

pub fn is_state(state: i64) -> bool {
    0 <= state && state <= 5
}

pub fn is_count(kind: i64, value: i64) -> bool {
    kind == 1 && value >= 0
}

fn url_fits(url: &str) -> bool {
    let bytes = url.as_bytes();
    let mut units = 0;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte < 128 || byte >= 192 {
            units += 1;
        }
        if byte >= 240 {
            units += 1;
        }
        if units > url_limit() {
            return false;
        }
        i += 1;
    }
    true
}

fn stored_state(state: i64) -> i64 {
    if state < 3 {
        return 2;
    }
    state
}

fn field(flag: i64, weight: i64) -> i64 {
    if flag == 1 {
        return weight;
    }
    0
}

pub fn read_entry(
    state: i64,
    id_string: i64,
    name_string: i64,
    received_ok: i64,
    started_ok: i64,
    origin_string: i64,
    url_string: i64,
    url: &str,
    path_string: i64,
    total_ok: i64,
    ended_ok: i64,
    session_string: i64,
    tab_string: i64,
) -> i64 {
    if !is_state(state) || id_string != 1 || name_string != 1 || received_ok != 1 || started_ok != 1 {
        return -1;
    }
    let mut bits = stored_state(state)
        + field(origin_string, 8)
        + field(path_string, 32)
        + field(total_ok, 64)
        + field(ended_ok, 128)
        + field(session_string, 256)
        + field(tab_string, 512);
    if url_string == 1 && url_fits(url) {
        bits += 16;
    }
    bits
}

fn scope_end(scopes: &[i64], head: usize) -> usize {
    let mut end = head + 1;
    while end < scopes.len() && scopes[end] == scopes[head] {
        end += 1;
    }
    end
}

fn scope_start(scopes: &[i64], target: i64) -> usize {
    let mut head = 0;
    while head < scopes.len() && scopes[head] != target {
        head += 1;
    }
    head
}

fn started_no_later(started: &[i64], a: i64, b: i64) -> bool {
    started[a as usize] <= started[b as usize]
}

fn stable_order(mut src: Vec<i64>, started: &[i64]) -> Vec<i64> {
    let n = src.len();
    let mut width = 1;
    while width < n {
        let mut dst = Vec::with_capacity(n);
        let mut lo = 0;
        while lo < n {
            let mid = (lo + width).min(n);
            let hi = (mid + width).min(n);
            let mut i = lo;
            let mut j = mid;
            while i < mid || j < hi {
                if j >= hi || (i < mid && started_no_later(started, src[i], src[j])) {
                    dst.push(src[i]);
                    i += 1;
                } else {
                    dst.push(src[j]);
                    j += 1;
                }
            }
            lo = hi;
        }
        src = dst;
        width *= 2;
    }
    src
}

// Scopes are contiguous in insertion order. Each ID code identifies one (scope, ID) pair.
pub fn enforce_limits(
    scopes: &[i64],
    ids: &[i64],
    live: &[i64],
    started: &[i64],
    target: i64,
    per_scope: i64,
    total_max: i64,
) -> Vec<i64> {
    let n = scopes.len();
    let mut out = Vec::new();
    // Select rows first, then remove every row with a selected ID in original list order.
    let mut local = HashSet::new();
    let target_head = scope_start(scopes, target);
    if target_head < n {
        let end = scope_end(scopes, target_head);
        let mut excess = end as i64 - target_head as i64 - per_scope;
        if excess > 0 {
            let mut i = target_head;
            while i < end && excess > 0 {
                if live[i] != 1 {
                    local.insert(ids[i]);
                    excess -= 1;
                }
                i += 1;
            }
            i = target_head;
            while i < end {
                if local.contains(&ids[i]) {
                    out.push(i as i64);
                }
                i += 1;
            }
        }
    }
    let excess = n as i64 - out.len() as i64 - total_max;
    if excess <= 0 {
        return out;
    }

    let mut heads = Vec::with_capacity(n);
    let mut candidates = Vec::with_capacity(n);
    let mut head = 0;
    while head < n {
        let end = scope_end(scopes, head);
        let mut i = head;
        while i < end {
            heads.push(head as i64);
            if live[i] != 1 && !local.contains(&ids[i]) {
                candidates.push(i as i64);
            }
            i += 1;
        }
        head = end;
    }
    let order = stable_order(candidates, started);
    let selected = (excess as usize).min(order.len());
    let mut global = HashSet::new();
    let mut i = 0;
    while i < selected {
        global.insert(ids[order[i] as usize]);
        i += 1;
    }
    // The first selected candidate for each scope determines its notification order.
    let mut notified = HashSet::new();
    i = 0;
    while i < selected {
        let start = heads[order[i] as usize];
        if !notified.contains(&start) {
            notified.insert(start);
            let mut row = start as usize;
            let end = scope_end(scopes, row);
            while row < end {
                if global.contains(&ids[row]) {
                    out.push(row as i64);
                }
                row += 1;
            }
        }
        i += 1;
    }
    out
}

pub fn total_of(bytes: i64) -> i64 {
    if bytes > 0 {
        return bytes;
    }
    -1
}

pub fn refresh_state(interrupted: i64, paused: i64) -> i64 {
    if interrupted == 1 {
        return 2;
    }
    if paused == 1 {
        return 1;
    }
    0
}

pub fn refresh_notice(
    old_state: i64,
    new_state: i64,
    old_resume: i64,
    new_resume: i64,
    moved: i64,
    due: i64,
) -> i64 {
    if old_state != new_state || old_resume != new_resume {
        return 2;
    }
    if moved == 1 && due == 1 {
        return 1;
    }
    0
}

pub fn finish_state(event: i64) -> i64 {
    if event == 0 {
        return 3;
    }
    if event == 1 {
        return 5;
    }
    4
}

pub fn finish_received(event: i64, previous: i64, item: i64) -> i64 {
    if event == 0 || item >= previous {
        return item;
    }
    previous
}

pub fn control_code(
    action: i64,
    disposed: i64,
    found: i64,
    entry_live: i64,
    record_present: i64,
    state: i64,
    has_path: i64,
    file_ok: i64,
    disposed_after: i64,
    can_resume: i64,
    item_ok: i64,
) -> i64 {
    if disposed == 1 {
        return 1;
    }
    if action == 5 {
        return 0;
    }
    if found != 1 {
        return 1;
    }
    if action == 4 {
        if entry_live == 1 {
            return 2;
        }
        return 0;
    }
    if action == 3 {
        if state != 3 || has_path != 1 {
            return 4;
        }
        if file_ok != 1 {
            return 3;
        }
        if disposed_after == 1 {
            return 1;
        }
        return 0;
    }
    if record_present != 1 || entry_live != 1 {
        return 4;
    }
    if action == 0 && state != 0 {
        return 4;
    }
    if action == 1 && ((state != 1 && state != 2) || can_resume != 1) {
        return 4;
    }
    if item_ok != 1 {
        return 4;
    }
    0
}

pub fn download_action_allowed(
    state: i64,
    action: i64,
    live: i64,
    can_resume: i64,
    missing: i64,
) -> bool {
    if action == 0 {
        return live == 1 && state == 0;
    }
    if action == 1 {
        return live == 1 && (state == 1 || state == 2) && can_resume == 1;
    }
    if action == 2 {
        return live == 1;
    }
    if action == 3 {
        return state == 3 && missing != 1;
    }
    if action == 4 {
        return live != 1;
    }
    action == 5
}

fn row_bit(
    state: i64,
    action: i64,
    live: i64,
    can_resume: i64,
    missing: i64,
    web: i64,
    receive: i64,
) -> i64 {
    if !download_action_allowed(state, action, live, can_resume, missing) {
        return 0;
    }
    if action == 3 && web == 1 {
        return field(receive, 64);
    }
    1 << action
}

pub fn row_buttons(
    state: i64,
    live: i64,
    can_resume: i64,
    missing: i64,
    web: i64,
    receive: i64,
) -> i64 {
    row_bit(state, 0, live, can_resume, missing, web, receive)
        + row_bit(state, 1, live, can_resume, missing, web, receive)
        + row_bit(state, 2, live, can_resume, missing, web, receive)
        + row_bit(state, 3, live, can_resume, missing, web, receive)
        + row_bit(state, 4, live, can_resume, missing, web, receive)
}

pub fn finished(state: i64) -> bool {
    state == 3 || state == 4 || state == 5
}

const KB: i64 = 1024;
const MB: i64 = 1024 * KB;
const MAX_BYTES: i64 = 9_007_199_254_740_991;

fn rounded_units(bytes: i64, unit: i64) -> i64 {
    (bytes + unit / 2) / unit
}

pub fn bytes_text(bytes: i64) -> String {
    if bytes < 0 || bytes > MAX_BYTES {
        return String::from("invalid");
    }
    let mut out = String::new();
    if bytes < KB {
        write!(out, "{bytes}").unwrap();
    } else if bytes < MB {
        write!(out, "{}", rounded_units(bytes, KB)).unwrap();
        out.push_str("KB");
    } else if bytes < 10 * MB {
        let tenths = rounded_units(bytes * 10, MB);
        write!(out, "{}", tenths / 10).unwrap();
        out.push('.');
        out.push(char::from(b'0' + (tenths % 10) as u8));
        out.push_str("MB");
    } else {
        write!(out, "{}", rounded_units(bytes, MB)).unwrap();
        out.push_str("MB");
    }
    out
}

pub fn state_label(
    state: i64,
    live: i64,
    can_resume: i64,
    missing: i64,
    has_total: i64,
) -> i64 {
    if state == 0 {
        if has_total == 1 {
            return 0;
        }
        return 1;
    }
    if state == 1 {
        return 2;
    }
    if state == 2 {
        if live == 1 && can_resume == 1 {
            return 3;
        }
        return 4;
    }
    if state == 3 {
        if missing == 1 {
            return 6;
        }
        return 5;
    }
    if state == 4 {
        return 7;
    }
    if state == 5 {
        return 8;
    }
    -1
}

pub fn percent(received: f64, total: f64) -> f64 {
    let value = ((received / total) * 100.0).floor();
    if value > 100.0 {
        return 100.0;
    }
    value
}
