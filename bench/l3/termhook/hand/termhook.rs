use std::collections::HashSet;

fn ascii_space(b: u8) -> bool { (9..=13).contains(&b) || b == 32 }
fn event_separator(b: u8) -> bool { ascii_space(b) || b == b'-' || b == b'_' }

pub fn normalise_event_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut start = 0;
    for (i, b) in raw.bytes().enumerate() {
        if event_separator(b) || b.is_ascii_uppercase() {
            out.push_str(&raw[start..i]);
            if b.is_ascii_uppercase() { out.push(b.to_ascii_lowercase() as char); }
            start = i + 1;
        }
    }
    out.push_str(&raw[start..]);
    out
}

pub fn session_id_ok(s: &str) -> bool {
    if s.is_empty() || s.len() > 200 { return false; }
    for b in s.bytes() {
        if !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-') { return false; }
    }
    true
}

pub fn session_choice(session_id: &str, camel: &str, thread: &str) -> i64 {
    if !session_id.is_empty() { return if session_id_ok(session_id) { 1 } else { 0 }; }
    if !camel.is_empty() { return if session_id_ok(camel) { 2 } else { 0 }; }
    if session_id_ok(thread) { 3 } else { 0 }
}

pub fn prompt_choice(prompt: &str, last: &str) -> i64 {
    if !prompt.is_empty() { 1 } else if !last.is_empty() { 2 } else { 0 }
}

fn next_boundary(s: &str, i: usize) -> usize {
    let mut end = i + 1;
    while end < s.len() && (128..192).contains(&s.as_bytes()[end]) { end += 1; }
    end
}

fn js_space(s: &str) -> bool {
    (s.len() == 1 && ascii_space(s.as_bytes()[0])) ||
    matches!(s, "\u{a0}" | "\u{1680}" | "\u{2000}" | "\u{2001}" | "\u{2002}" |
        "\u{2003}" | "\u{2004}" | "\u{2005}" | "\u{2006}" | "\u{2007}" |
        "\u{2008}" | "\u{2009}" | "\u{200a}" | "\u{2028}" | "\u{2029}" |
        "\u{202f}" | "\u{205f}" | "\u{3000}" | "\u{feff}")
}

pub struct Span { pub start: usize, pub end: usize }

pub fn line_span(prompt: &str) -> Span {
    let mut start = 0;
    while start < prompt.len() {
        let next = next_boundary(prompt, start);
        if !js_space(&prompt[start..next]) { break; }
        start = next;
    }
    let mut end = start;
    let mut clip = start;
    let mut units = 0;
    let mut i = start;
    while i < prompt.len() && prompt.as_bytes()[i] != b'\n' {
        let next = next_boundary(prompt, i);
        units += if prompt.as_bytes()[i] >= 240 { 2 } else { 1 };
        if units <= 200 { clip = next; }
        if !js_space(&prompt[i..next]) { end = next; }
        i = next;
    }
    Span { start, end: end.min(clip) }
}

pub fn prompt_line(prompt: &str) -> String {
    let span = line_span(prompt);
    prompt[span.start..span.end].to_owned()
}

pub fn event_code(name: &str) -> i64 {
    match name {
        "sessionstart" => 1, "userpromptsubmit" => 2, "posttooluse" => 3,
        "permissionrequest" => 4, "notification" => 5, "stop" => 6,
        "stopfailure" => 7, "agentturncomplete" => 8, "sessionend" => 9, _ => 0,
    }
}

pub struct EventUpdate {
    pub changed: bool, pub set_cli: bool, pub started: i64, pub state: i64,
    pub state_at_set: bool, pub set_last: bool, pub done_set: bool, pub first_prompt: bool,
}

pub fn apply_event(code: i64, session: &str, prompt: &str, permission: bool, now: &str,
    has_cli: bool, cli: &str, started: i64, state: i64, has_last: bool, last: &str,
    has_done: bool, done_at: &str) -> EventUpdate {
    let mut next_started = started;
    let mut next_state = state;
    let mut set_cli = false;
    let mut set_last = false;
    let mut done_set = false;
    let mut first_prompt = false;
    let mut last_changed = false;
    if code == 1 {
        set_cli = !session.is_empty() && (!has_cli || cli != session);
        if set_cli { next_started = 1; }
        next_state = 2;
    } else if code == 2 {
        next_started = 2;
        set_last = !prompt.is_empty();
        first_prompt = started != 2 && set_last;
        if set_last {
            let span = line_span(prompt);
            let line = &prompt[span.start..span.end];
            last_changed = if line.is_empty() { has_last } else { !has_last || last != line };
        }
        next_state = 1;
    } else if code == 3 {
        if state == 3 { next_state = 1; }
    } else if code == 4 || (code == 5 && permission) {
        next_state = 3;
    } else if (6..=8).contains(&code) {
        next_state = 2;
        done_set = true;
    } else if code == 9 {
        next_state = 4;
    }
    let state_at_set = next_state != state;
    let changed = set_cli || next_started != started || state_at_set || last_changed
        || (done_set && (!has_done || done_at != now));
    EventUpdate { changed, set_cli, started: next_started, state: next_state, state_at_set,
        set_last, done_set, first_prompt }
}

pub fn utf16_units(s: &str) -> usize {
    let mut units = 0;
    for b in s.bytes() {
        if b < 128 || b >= 192 { units += 1; }
        if b >= 240 { units += 1; }
    }
    units
}

pub fn filter_code(qt: i64, query: &str, st: i64, source: &str, kt: i64, kind: &str,
    hide: i64, unused: i64, restart: i64) -> i64 {
    if qt == 2 || (qt == 1 && utf16_units(query) > 200) { return 1; }
    if st == 2 || (st == 1 && !matches!(source, "" | "attachment" | "result" | "changed")) { return 2; }
    if kt == 2 || (kt == 1 && utf16_units(kind) > 20) { return 3; }
    if hide == 2 { return 4; }
    if unused == 2 { return 5; }
    if restart == 2 { return 6; }
    0
}

pub fn trimmed_query(query: &str) -> String {
    let mut lo = 0;
    let mut hi = query.len();
    while lo < hi && ascii_space(query.as_bytes()[lo]) { lo += 1; }
    while lo < hi && ascii_space(query.as_bytes()[hi - 1]) { hi -= 1; }
    query[lo..hi].to_owned()
}

pub fn since_kept(is_string: bool, since: &str) -> bool {
    is_string && !since.is_empty() && utf16_units(since) <= 200
}

fn push_lower(mut out: String, s: &str) -> String {
    let mut start = 0;
    for (i, b) in s.bytes().enumerate() {
        if b.is_ascii_uppercase() {
            out.push_str(&s[start..i]);
            out.push(b.to_ascii_lowercase() as char);
            start = i + 1;
        }
    }
    out.push_str(&s[start..]);
    out
}

pub fn copy_key(session: &str, attachment: &str) -> String {
    let mut out = push_lower(String::with_capacity(session.len() + attachment.len() + 1), session);
    out.push_str("/");
    push_lower(out, attachment)
}

fn id_byte_ok(b: u8, i: usize) -> bool {
    if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() }
}

pub fn id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    for (i, b) in s.bytes().enumerate() {
        if !id_byte_ok(b, i) { return false; }
    }
    true
}

pub fn unused_targets(sessions: &[String], attachments: &[String], names: &[String]) -> Vec<i64> {
    let mut out = Vec::new();
    if sessions.len() != attachments.len() || sessions.len() != names.len() {
        out.push(3);
        return out;
    }
    if names.is_empty() { out.push(1); return out; }
    if names.len() > 500 { out.push(2); return out; }
    out.push(0);
    let mut seen = HashSet::new();
    for i in 0..names.len() {
        let session = &sessions[i];
        let attachment = &attachments[i];
        let name = &names[i];
        if !id_ok(session) || !id_ok(attachment) || name.is_empty() || utf16_units(name) > 255 {
            return vec![3];
        }
        let key = copy_key(session, attachment);
        if seen.insert(key) { out.push(i as i64); }
    }
    out
}
