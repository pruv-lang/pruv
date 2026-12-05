use std::collections::HashMap;

pub fn sample_newest() -> i64 { 8 }
pub fn codex_scan_ms() -> i64 { 120000 }
pub fn codex_page() -> i64 { 50 }
pub fn codex_head_bytes() -> i64 { 16384 }
pub fn codex_fallback_code(code: &str) -> bool {
    code == "engine-missing" || code == "codex-unsupported" || code == "read-failed"
}

pub fn keep_newest(times: &mut [i64], ids: &mut [i64], count: i64, mtime: i64, id: i64) -> i64 {
    let cap = times.len();
    let count = count as usize;
    if cap == 0 { return 0; }
    if count == cap && times[cap - 1] >= mtime { return cap as i64; }
    let start = count.min(cap - 1);
    let mut at = start;
    while at > 0 && times[at - 1] < mtime {
        times[at] = times[at - 1];
        ids[at] = ids[at - 1];
        at -= 1;
    }
    times[at] = mtime;
    ids[at] = id;
    (start + 1) as i64
}

pub fn share_out(total: i64, weights: &[i64]) -> Vec<i64> {
    let n = weights.len();
    if !(0..=1073741824).contains(&total) || n > 1048576 { return Vec::new(); }
    let mut sum = 0;
    let mut i = 0;
    while i < n {
        let w = weights[i];
        if !(0..=1048576).contains(&w) { return Vec::new(); }
        sum += w;
        i += 1;
    }
    if sum == 0 { return Vec::new(); }
    let mut out = Vec::with_capacity(n);
    let mut given = 0;
    i = 0;
    while i < n {
        let w = weights[i];
        if !(0..=1048576).contains(&w) { return Vec::new(); }
        let mut part = total - given;
        if i + 1 < n {
            part = part.min((2 * total * w + sum) / (2 * sum));
        }
        out.push(part);
        given += part;
        i += 1;
    }
    out
}

fn append_row(mut out: Vec<i64>, first: i64, count: i64, lair: i64, human: i64,
              has_last: i64, last_ms: i64) -> Vec<i64> {
    out.push(first);
    out.push(count);
    out.push(lair);
    out.push(human);
    out.push(has_last);
    out.push(last_ms);
    out
}

fn flag(value: bool) -> i64 { if value { 1 } else { 0 } }

// Mode 0 samples, mode 1 Codex, mode 2 Opencode.
fn grouped_rows(mode: i64, total: i64, lair_total: i64, folders: &[String],
                selected: &[i64], human: &[i64], has_time: &[i64], times: &[i64]) -> Vec<i64> {
    let n = folders.len();
    let mut groups: HashMap<&str, i64> = HashMap::new();
    let mut first = Vec::new();
    let mut counts = Vec::new();
    let mut lairs = Vec::new();
    let mut humans = Vec::new();
    let mut newest = Vec::new();
    let mut i = 0;
    while i < n {
        if mode != 0 || selected[i] == 1 {
            let bound = flag(mode != 0 && selected[i] == 1);
            let person = flag(mode == 2 || human[i] == 1);
            let mut last = 0;
            if mode != 1 || has_time[i] == 1 { last = times[i].max(0); }
            match groups.get(folders[i].as_str()).copied() {
                None => {
                    groups.insert(&folders[i], first.len() as i64);
                    first.push(i as i64);
                    counts.push(1);
                    lairs.push(bound);
                    humans.push(person);
                    newest.push(last);
                }
                Some(at) => {
                    if at < 0 || at >= first.len() as i64 { return Vec::new(); }
                    let at = at as usize;
                    counts[at] += 1;
                    lairs[at] += bound;
                    humans[at] += person;
                    newest[at] = newest[at].max(last);
                }
            }
        }
        i += 1;
    }
    let m = first.len();
    let mut out = Vec::new();
    if mode == 0 && m == 0 {
        let mut last = 0;
        let mut people = 0;
        i = 0;
        while i < n {
            last = last.max(times[i]);
            people += flag(human[i] == 1);
            i += 1;
        }
        out.reserve(6);
        return append_row(out, -1, total, lair_total, people, flag(last > 0), last);
    }
    if mode == 0 {
        lairs = share_out(lair_total, &counts);
        counts = share_out(total, &counts);
        if counts.len() != m || lairs.len() != m { return out; }
    }
    out.reserve(6 * m);
    i = 0;
    while i < m {
        let last = newest[i];
        out = append_row(out, first[i], counts[i], lairs[i].min(counts[i]), humans[i],
                         flag(mode == 0 || last > 0), last);
        i += 1;
    }
    out
}

pub fn add_sampled(total: i64, lair_total: i64, has_cwd: &[i64], cwds: &[String],
                   human: &[i64], mtimes: &[i64]) -> Vec<i64> {
    grouped_rows(0, total, lair_total, cwds, has_cwd, human, &[], mtimes)
}

pub fn tally_rows(folders: &[String], lair: &[i64], human: &[i64], has_time: &[i64],
                  times: &[i64]) -> Vec<i64> {
    grouped_rows(1, 0, 0, folders, lair, human, has_time, times)
}

pub fn opencode_rows(directories: &[String], bound: &[i64], updated_ms: &[i64]) -> Vec<i64> {
    grouped_rows(2, 0, 0, directories, bound, &[], &[], updated_ms)
}

fn matches_at(bytes: &[u8], at: usize, needle: &[u8]) -> bool {
    if at > bytes.len() || needle.len() > bytes.len() - at { return false; }
    let mut i = 0;
    while i < needle.len() {
        if bytes[at + i] != needle[i] { return false; }
        i += 1;
    }
    true
}

pub fn claude_human(has_entrypoint: bool, entrypoint: &str) -> bool {
    !has_entrypoint || !matches_at(entrypoint.as_bytes(), 0, b"sdk")
}

pub fn codex_automated(has_originator: bool, originator: &str, source_kind: i64, source: &str) -> bool {
    (has_originator && matches_at(originator.as_bytes(), 0, b"lair"))
        || (source_kind == 1 && source == "exec") || source_kind == 2
}

pub fn server_thread_keep(is_record: bool, ephemeral_true: bool, id: &str, id_valid: bool, cwd: &str) -> bool {
    is_record && !ephemeral_true && !id.is_empty() && id_valid && !cwd.is_empty()
}

pub fn rollout_keep(session_meta: bool, id: &str, id_valid: bool, cwd: &str) -> bool {
    session_meta && !id.is_empty() && id_valid && !cwd.is_empty()
}

pub fn is_session_meta(head: &str) -> bool {
    let bytes = head.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if matches_at(bytes, i, b"\"type\":\"session_meta\"") { return true; }
        i += 1;
    }
    false
}

pub fn source_is_object(head: &str) -> bool {
    let bytes = head.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if matches_at(bytes, i, b"\"source\":") {
            let mut j = i + 9;
            while j < bytes.len() && (bytes[j] == 32 || (9 <= bytes[j] && bytes[j] <= 13)) {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'{' { return true; }
        }
        i += 1;
    }
    false
}

fn quote_end(bytes: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < bytes.len() {
        if bytes[i] == b'"' { return i; }
        if bytes[i] == b'\\' {
            i += 1;
            // U+2028 and U+2029 also terminate a JavaScript regex dot match.
            if i == bytes.len() || bytes[i] == 10 || bytes[i] == 13
              || (bytes.len() - i >= 3 && bytes[i] == 226 && bytes[i + 1] == 128
                && (bytes[i + 2] == 168 || bytes[i + 2] == 169)) {
                return bytes.len();
            }
        }
        i += 1;
    }
    bytes.len()
}

fn hex_quad(bytes: &[u8], start: usize, end: usize) -> i64 {
    if end > bytes.len() || start > end || end - start < 4 { return -1; }
    let mut value = 0;
    let mut i = 0;
    while i < 4 {
        let b = bytes[start + i];
        let digit;
        if b'0' <= b && b <= b'9' { digit = b - b'0'; }
        else if b'a' <= b && b <= b'f' { digit = b - b'a' + 10; }
        else if b'A' <= b && b <= b'F' { digit = b - b'A' + 10; }
        else { return -1; }
        value = value * 16 + i64::from(digit);
        i += 1;
    }
    value
}

fn decode(head: &str, start: usize, end: usize) -> Option<String> {
    let bytes = head.as_bytes();
    let mut out = String::new();
    let mut i = start;
    while i < end {
        if bytes[i] < 32 { return None; }
        if bytes[i] != b'\\' {
            let lo = i;
            i += 1;
            while i < end && bytes[i] >= 32 && bytes[i] != b'\\' { i += 1; }
            if !head.is_char_boundary(lo) || !head.is_char_boundary(i) { return None; }
            out.push_str(&head[lo..i]);
            continue;
        }
        i += 1;
        if i == end { return None; }
        let escape = bytes[i];
        i += 1;
        let mut scalar = i64::from(escape);
        if escape == b'b' { scalar = 8; }
        else if escape == b'f' { scalar = 12; }
        else if escape == b'n' { scalar = 10; }
        else if escape == b'r' { scalar = 13; }
        else if escape == b't' { scalar = 9; }
        else if escape == b'u' {
            scalar = hex_quad(bytes, i, end);
            if scalar < 0 || end - i < 4 { return None; }
            i += 4;
            if (0xd800..=0xdbff).contains(&scalar) && end - i >= 6
                && bytes[i] == b'\\' && bytes[i + 1] == b'u' {
                let low = hex_quad(bytes, i + 2, end);
                if (0xdc00..=0xdfff).contains(&low) {
                    scalar = 0x10000 + (scalar - 0xd800) * 1024 + low - 0xdc00;
                    i += 6;
                }
            }
            if (0xd800..=0xdfff).contains(&scalar) { scalar = 0xfffd; }
        } else if escape != b'"' && escape != b'\\' && escape != b'/' {
            return None;
        }
        out.push(char::from_u32(scalar as u32).unwrap());
    }
    Some(out)
}

pub fn head_field(head: &str, key: &str) -> Option<String> {
    let bytes = head.as_bytes();
    let key = key.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    while i < n {
        if bytes[i] == b'"' && matches_at(bytes, i + 1, key) && n - i - 1 - key.len() >= 3 {
            let suffix = i + 1 + key.len();
            if matches_at(bytes, suffix, b"\":\"") {
                let start = suffix + 3;
                let end = quote_end(bytes, start);
                if end < n { return decode(head, start, end); }
            }
        }
        i += 1;
    }
    None
}
