use std::collections::HashSet;

// Shared validators copied from ../viewinput.
fn str_len(s: &str) -> i64 { s.len() as i64 }

fn byte(s: &str, i: usize) -> i64 { s.as_bytes()[i] as i64 }

pub fn digit(c: i64) -> bool { return c >= 48 && c <= 57; }

pub fn lower_hex(c: i64) -> bool { return digit(c) || (c >= 97 && c <= 102); }

pub fn id_byte(i: i64, c: i64) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}

pub fn id_ok(s: &str) -> bool {
    if str_len(s) != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i as i64, byte(s, i)) { return false; }
        i = i + 1;
    }
    return true;
}

fn width(c: i64) -> i64 {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

pub fn utf16_fits(s: &str, max: i64) -> bool {
    let n: i64 = str_len(s);
    if n <= max { return true; }
    if max < 0 { return false; }
    let mut units: i64 = 0;
    let mut i: usize = 0;
    while i < n as usize {
        let w: i64 = width(byte(s, i));
        if w > max - units { return false; }
        units = units + w;
        i = i + 1;
    }
    return true;
}

pub fn restart_document_limit() -> i64 { return 120; }
pub fn text_max() -> i64 { return 50000; }
pub fn file_path_max() -> i64 { return 4096; }
pub fn by_max() -> i64 { return 80; }
pub fn attachment_limit() -> i64 { return 16; }

fn space_at(text: &str, k: usize, hi: usize) -> usize {
    let c: u8 = text.as_bytes()[k];
    if c == 32 || (c >= 9 && c <= 13) { return 1; }
    if c == 194 && hi - k >= 2 && text.as_bytes()[k + 1] == 160 { return 2; }
    if hi - k >= 3 {
        let d: u8 = text.as_bytes()[k + 1];
        let e: u8 = text.as_bytes()[k + 2];
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((e >= 128 && e <= 138) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        { return 3; }
    }
    return 0;
}

pub fn has_non_ws(text: &str) -> bool {
    let hi: usize = text.len();
    let mut k: usize = 0;
    while k < hi {
        let step = space_at(text, k, hi);
        if step == 0 { return true; }
        k = k + step;
    }
    return false;
}

pub fn text_fits(text: &str, is_string: bool, attachment_count: i64) -> bool {
    return is_string && (has_non_ws(text) || attachment_count > 0) && utf16_fits(text, text_max());
}

pub fn revision_ok(present: bool, is_safe_int: bool, value: i64) -> bool {
    return !present || (is_safe_int && value >= 0 && value <= 9007199254740991);
}

pub fn any_hex(c: i64) -> bool {
    return lower_hex(c) || (c >= 65 && c <= 70);
}

pub fn hex64_any_case(s: &str) -> bool {
    if str_len(s) != 64 { return false; }
    let mut i: usize = 0;
    while i < 64 {
        if !any_hex(byte(s, i)) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn lower_alpha(c: i64) -> bool {
    return c >= 97 && c <= 122;
}

pub fn topic_byte(c: i64) -> bool {
    return lower_alpha(c) || digit(c) || c == 45;
}

pub fn topic_ok(s: &str) -> bool {
    let n = str_len(s);
    if n < 1 || n > 40 || !lower_alpha(byte(s, 0)) { return false; }
    let mut i: usize = 1;
    while i < n as usize {
        if !topic_byte(byte(s, i)) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn account_ok(t: i64, s: &str) -> bool {
    if t == 3 { return true; }
    if t != 1 || str_len(s) != 20 || byte(s, 0) != 97 || byte(s, 1) != 99 || byte(s, 2) != 99 || byte(s, 3) != 95 {
        return false;
    }
    let mut i: usize = 4;
    while i < 20 {
        if !lower_hex(byte(s, i)) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn opt_id_ok(t: i64, s: &str) -> bool {
    return t == 0 || (t == 1 && id_ok(s));
}

pub fn attachment_ids_ok(ids: &[String]) -> bool {
    let n = ids.len();
    if n > attachment_limit() as usize { return false; }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut i: usize = 0;
    while i < n {
        let id = ids[i].as_str();
        if !id_ok(id) { return false; }
        if !seen.insert(id) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn request_ids_verdict(session: &str, is_array: bool, ids: &[String]) -> Result<Vec<i64>, i64> {
    let n = ids.len();
    if !id_ok(session) || !is_array || n < 1 || n > 100 { return Err(0); }
    let mut i: usize = 0;
    while i < n {
        if !id_ok(ids[i].as_str()) { return Err(0); }
        i = i + 1;
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<i64> = Vec::new();
    i = 0;
    while i < n {
        if seen.insert(ids[i].as_str()) { out.push(i as i64); }
        i = i + 1;
    }
    return Ok(out);
}

pub fn answer_lengths_ok(key: i64, value: i64) -> bool {
    return key >= 0 && key <= 2000 && value >= 0 && value <= 4000;
}

pub fn answers_ok(key_lens: &[i64], value_lens: &[i64]) -> bool {
    let n = key_lens.len();
    if n != value_lens.len() || n > 4 { return false; }
    let mut i: usize = 0;
    while i < n {
        if !answer_lengths_ok(key_lens[i], value_lens[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn content_ok(is_object: bool, keys: i64, json_len: i64) -> bool {
    return is_object && keys >= 0 && keys <= 50 && json_len >= 0 && json_len <= 262144;
}

fn attachments_ok(t: i64, ids: &[String]) -> bool {
    return t == 0 || (t == 1 && attachment_ids_ok(ids));
}

pub fn session_verdict(session: &str) -> i64 {
    if id_ok(session) { return 1; }
    return 0;
}

pub fn session_pair_verdict(session: &str, id: &str) -> i64 {
    if id_ok(session) && id_ok(id) { return 1; }
    return 0;
}

pub fn repeat_turn_verdict(session: &str, turn: &str, request: &str) -> i64 {
    if id_ok(session) && id_ok(turn) && id_ok(request) { return 1; }
    return 0;
}

pub fn compact_verdict(session: &str, request: &str, rev_p: bool, rev_i: bool, rev: i64) -> i64 {
    if id_ok(session) && id_ok(request) && revision_ok(rev_p, rev_i, rev) { return 1; }
    return 0;
}

pub fn request_receipt_verdict(session: &str, request: &str, hash_t: i64, hash: &str) -> i64 {
    if id_ok(session) && id_ok(request) && (hash_t == 0 || (hash_t == 1 && hex64_any_case(hash))) { return 1; }
    return 0;
}

pub fn prepare_send_verdict(session: &str, request: &str, rev_p: bool, rev_i: bool, rev: i64,
                            att_t: i64, ids: &[String], text_t: bool, text: &str) -> i64 {
    if !id_ok(session) || !id_ok(request) || !revision_ok(rev_p, rev_i, rev) || !attachments_ok(att_t, ids) { return 0; }
    if text_fits(text, text_t, ids.len() as i64) { return 1; }
    return 0;
}

pub fn send_verdict(session: &str, request: &str, mode: i64, plan_t: i64, plan: &str, rev_p: bool, rev_i: bool, rev: i64,
                    prepared_t: i64, prepared: &str, att_t: i64, ids: &[String], budget: i64, omit: i64,
                    text_t: bool, text: &str) -> i64 {
    if !id_ok(session) || !id_ok(request) || mode < 0 || mode > 3 || !opt_id_ok(plan_t, plan)
        || !revision_ok(rev_p, rev_i, rev) || !opt_id_ok(prepared_t, prepared) || !attachments_ok(att_t, ids)
        || budget < 0 || budget > 5 || omit < 0 || omit > 1 { return 0; }
    if prepared_t != 0 && prepared != request { return 0; }
    if text_fits(text, text_t, ids.len() as i64) { return 1; }
    return 0;
}

pub fn respond_approval_verdict(session: &str, turn: &str, attempt: &str, approval: &str,
                                decision: i64, scope: i64, content_t: i64, keys: i64, json_len: i64,
                                answers_t: i64, key_lens: &[i64], value_lens: &[i64],
                                remember: i64, allow_for: i64, handoff: i64, raise: i64,
                                by_t: i64, by: &str, device_t: i64, device: &str, from: i64) -> i64 {
    if !id_ok(session) || !id_ok(turn) || !id_ok(attempt) || !id_ok(approval)
        || decision < 1 || decision > 3 || scope < 0 || scope > 3
        || !(content_t == 0 || content_ok(content_t == 1, keys, json_len))
        || !(answers_t == 0 || (answers_t == 1 && answers_ok(key_lens, value_lens)))
        || remember < 0 || remember > 1 || allow_for < 0 || allow_for > 1
        || handoff < 0 || handoff > 1 || raise < 0 || raise > 1
        || !(by_t == 0 || (by_t == 1 && utf16_fits(by, by_max())))
        || !opt_id_ok(device_t, device) || from < 0 || from > 2 { return 0; }
    if raise != 0 && (decision != 1 || allow_for != 0 || scope != 0 || remember != 0
        || handoff != 0 || answers_t != 0 || content_t != 0) { return 0; }
    return 1;
}

pub fn continue_with_account_verdict(session: &str, turn: &str, account_t: i64, account: &str) -> i64 {
    if id_ok(session) && id_ok(turn) && account_ok(account_t, account) { return 1; }
    return 0;
}

pub fn restart_session_verdict(session: &str, request: &str, is_array: bool, documents: &[String], flags: &[i64],
                               after_t: i64, after: &str, ask_t: i64, ask: &str, send_next: i64) -> i64 {
    let n = documents.len();
    if is_array && n > restart_document_limit() as usize { return 2; }
    if !id_ok(session) || !id_ok(request) || !is_array || n != flags.len() { return 0; }
    let mut i: usize = 0;
    while i < n {
        if flags[i] != 2 || !utf16_fits(documents[i].as_str(), file_path_max()) { return 0; }
        i = i + 1;
    }
    if opt_id_ok(after_t, after) && opt_id_ok(ask_t, ask) && send_next >= 0 && send_next <= 2 { return 1; }
    return 0;
}

pub fn terminal_signal_verdict(session: &str, signal: i64) -> i64 {
    if id_ok(session) && signal >= 1 && signal <= 3 { return 1; }
    return 0;
}

pub fn send_cancel_verdict(session: &str, turn: &str, steer_t: i64, steer: &str) -> i64 {
    if id_ok(session) && id_ok(turn) && opt_id_ok(steer_t, steer) { return 1; }
    return 0;
}

pub fn settings_topic_start_verdict(session: &str, request: &str, topic: &str, text_t: bool, text: &str) -> i64 {
    if !id_ok(session) || !id_ok(request) || !topic_ok(topic) || !text_t || str_len(text) == 0
        || !utf16_fits(text, text_max()) { return 0; }
    if has_non_ws(text) { return 1; }
    return 0;
}
