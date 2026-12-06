// Hand Rust for the network request ring bookkeeping and the edit-candidate pick (LMAP-OG). Bytes are u8 / positions usize.

// Byte end of the longest whole-char prefix of `s` that fits `max` UTF-16 units (JS `slice(0, max)`).
pub fn slice_end(s: &str, max: i64) -> i64 {
    let bytes = s.as_bytes();
    let n = bytes.len();
    let mut at = 0usize;
    let mut units = 0i64;
    while at < n {
        let c = bytes[at];
        if c < 128 || c >= 192 {
            let w = if c >= 240 { 2 } else { 1 };
            if units + w > max {
                return at as i64;
            }
            units += w;
        }
        at += 1;
    }
    n as i64
}

pub fn post_cut(post: &str) -> bool {
    slice_end(post, 2048) < post.len() as i64
}

pub fn header_cost(name: &str, value: &str) -> i64 {
    slice_end(name, 100) + slice_end(value, 1000)
}

pub fn net_weight(url: i64, post: i64, failure: i64, mime: i64, req_headers: i64, res_headers: i64) -> i64 {
    200 + url + post + failure + mime + req_headers + res_headers
}

pub fn bytes_after(bytes: i64, weight: i64, old: i64) -> i64 {
    bytes + weight - old
}

pub fn ring_evict(weights: &[i64], bytes: i64) -> i64 {
    let n = weights.len();
    let mut dropped = 0usize;
    let mut left = n;
    let mut total = bytes;
    while left > 200 || (total > 1048576 && left > 1) {
        let w = weights[dropped];
        if w < 0 || w > 1099511627776 {
            return -1;
        }
        total -= w;
        dropped += 1;
        left -= 1;
    }
    dropped as i64
}

pub fn confirm_pick(loader_set: bool, main: &[i64], is_doc: &[i64], loader_eq: &[i64], lift: &mut [i64]) -> i64 {
    let n = main.len();
    let mut count = 0i64;
    let mut i = 0usize;
    while i < n {
        let hit = loader_set && main[i] != 0 && is_doc[i] != 0 && loader_eq[i] != 0;
        lift[i] = if hit { 1 } else { 0 };
        if hit {
            count += 1;
        }
        i += 1;
    }
    count
}

pub fn is_main(frame_known: bool, same: bool) -> bool {
    if frame_known { same } else { true }
}

// kind: 0 Page.frameNavigated, 1 requestWillBeSent, 2 responseReceived, 3 dataReceived, 4 loadingFinished,
// 5 loadingFailed, anything else is another event.
// result: 0 nothing, 1 main frame only, 2 main frame + loader, 3 redirect, 4 new record, 5 response, 6 data,
// 7 finished, 8 failed canceled, 9 failed with text, 10 failed generic.
pub fn net_event_verdict(
    kind: i64, has_id: bool, has_existing: bool, redirect: bool, url_is_text: bool,
    frame_main: bool, loader_is_text: bool, data_ok: bool, canceled: bool, error_text: bool,
) -> i64 {
    if kind == 0 {
        if !frame_main { return 0; }
        if loader_is_text { return 2; }
        return 1;
    }
    if !has_id { return 0; }
    if kind == 1 {
        if !url_is_text { return 0; }
        if has_existing && redirect { return 3; }
        return 4;
    }
    if !has_existing { return 0; }
    if kind == 2 { return 5; }
    if kind == 3 {
        if data_ok { return 6; }
        return 0;
    }
    if kind == 4 { return 7; }
    if kind == 5 {
        if canceled { return 8; }
        if error_text { return 9; }
        return 10;
    }
    0
}

// editable: 0 other, 1 richtext, 2 plaintext. result: 0 not an editor, 1 plain editor, 2 richtext editor.
pub fn edit_candidate(editable: i64, focusable: bool) -> i64 {
    if (editable == 1 || editable == 2) && focusable {
        if editable == 1 { return 2; }
        return 1;
    }
    0
}

// kinds: 1 editable (value is the editable code), 2 focusable (value 1 when === true), other names are skipped.
pub fn edit_scan(kinds: &[i64], values: &[i64]) -> i64 {
    let n = kinds.len();
    let mut editable = 0i64;
    let mut focusable = false;
    let mut i = 0usize;
    while i < n {
        if kinds[i] == 1 {
            editable = values[i];
        } else if kinds[i] == 2 {
            focusable = values[i] == 1;
        }
        i += 1;
    }
    edit_candidate(editable, focusable)
}
