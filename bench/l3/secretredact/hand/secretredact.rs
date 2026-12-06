// Keep a captured field text only when its UTF-16 length is over 2 (the host passes the unit count, KD-2).
pub fn keep_secret(len_units: i64) -> bool
{
    return len_units > 2;
}

// 0: text unchanged, 1: the single square, 2: redact.
pub fn redact_verdict(has_values: bool, unknown_nodes: bool) -> i64
{
    if !has_values { return 0; }
    if unknown_nodes { return 1; }
    return 2;
}

// 0: text unchanged, 1: the single square, 2: apply the current set then the recent set.
pub fn network_verdict(has_current: bool, has_recent: bool, unknown_nodes: bool) -> i64
{
    if !has_current && !has_recent { return 0; }
    if unknown_nodes { return 1; }
    return 2;
}

fn match_at(t: &[u8], j: &[u8], i: usize, off: usize, l: usize) -> bool
{
    let mut k: usize = 0;
    while k < l {
        if t[i + k] != j[off + k] { return false; }
        k += 1;
    }
    return true;
}

// Longest stop of the values that start at byte i (0 when none starts there).
fn stop_at(t: &[u8], j: &[u8], lens: &[i64], i: usize) -> usize
{
    let n: usize = t.len();
    let mut stop: usize = 0;
    let mut off: usize = 0;
    let mut k: usize = 0;
    while k < lens.len() {
        let w: i64 = lens[k];
        if w > 0 && w as usize <= j.len() - off {
            let l: usize = w as usize;
            if l <= n - i && match_at(t, j, i, off, l) && i + l > stop {
                stop = i + l;
            }
            off += l;
        }
        k += 1;
    }
    return stop;
}

// The Pruv string catalogue caps a String at 2^40 bytes; the guards mirror its pushes.
const CAP: usize = 1099511627776;

// Left-to-right sweep equal to sorting every match by start and merging overlaps.
pub fn redact(text: &str, joined: &str, lens: &[i64]) -> String
{
    let mut out = String::new();
    let t: &[u8] = text.as_bytes();
    let j: &[u8] = joined.as_bytes();
    if lens.len() == 0 || t.len() == 0 {
        out.push_str(text);
        return out;
    }
    let n: usize = t.len();
    let mut end: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let stop: usize = stop_at(t, j, lens, i);
        if stop > 0 {
            if i >= end {
                if text.is_char_boundary(end) && text.is_char_boundary(i) && out.len() + (i - end) <= CAP {
                    out.push_str(&text[end..i]);
                }
                if out.len() + 3 <= CAP {
                    out.push_str("■");
                }
            }
            if stop > end { end = stop; }
        }
        i += 1;
    }
    if text.is_char_boundary(end) && out.len() + (n - end) <= CAP {
        out.push_str(&text[end..]);
    }
    return out;
}
