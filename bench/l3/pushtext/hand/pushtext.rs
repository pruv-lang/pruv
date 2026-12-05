pub fn group_code(kind: &str) -> i64 {
    if kind == "approval" || kind == "question" || kind == "plan" || kind == "delegation" { return 0; }
    if kind == "result" || kind == "ended" { return 2; }
    return 1;
}

fn space(text: &str, i: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let x: u8 = b[i];
    if (9 <= x && x <= 13) || x == 32 { return 1; }
    if i + 1 >= b.len() { return 0; }
    let y: u8 = b[i + 1];
    if x == 194 && y == 160 { return 2; }
    if i + 2 >= b.len() { return 0; }
    let z: u8 = b[i + 2];
    if x == 225 && y == 154 && z == 128 { return 3; }
    if x == 226 && y == 128 && ((128 <= z && z <= 138) || z == 168 || z == 169 || z == 175) { return 3; }
    if x == 226 && y == 129 && z == 159 { return 3; }
    if x == 227 && y == 128 && z == 128 { return 3; }
    if x == 239 && y == 187 && z == 191 { return 3; }
    return 0;
}

fn skip_space(text: &str, start: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let mut i: usize = start;
    while i < b.len() {
        let width: usize = space(text, i);
        if width == 0 { break; }
        i = i + width;
    }
    return i;
}

fn cut_end(text: &str, limit: usize, utf16: bool) -> usize {
    let b: &[u8] = text.as_bytes();
    let mut i: usize = 0;
    let mut left: usize = limit;
    while i < b.len() {
        let x: u8 = b[i];
        let mut units: usize = 1;
        if utf16 && x >= 240 { units = 2; }
        if left < units { return i; }
        left = left - units;
        let mut width: usize = 1;
        if x >= 240 { width = 4; }
        else if x >= 224 { width = 3; }
        else if x >= 192 { width = 2; }
        i = i + width;
    }
    return i;
}

fn find(b: &[u8], start: usize, needle: u8) -> usize {
    let mut i: usize = start;
    while i < b.len() {
        if b[i] == needle { return i; }
        i = i + 1;
    }
    return i;
}

pub fn clip_chars(text: &str) -> String {
    let b: &[u8] = text.as_bytes();
    let start: usize = skip_space(text, 0);
    let mut end: usize = start;
    let mut i: usize = start;
    while i < b.len() {
        let width: usize = space(text, i);
        if width != 0 {
            i = i + width;
        } else {
            i = i + 1;
            end = i;
        }
    }
    let trimmed: &str = &text[start..end];
    let cut: usize = cut_end(trimmed, 80, false);
    return trimmed[0..cut].to_owned();
}

fn links(line: &str, mut out: String) -> String {
    let b: &[u8] = line.as_bytes();
    let n: usize = b.len();
    let mut i: usize = 0;
    let mut run: usize = 0;
    // Cache the next closing delimiters so failed openings never rescan a suffix.
    let mut bracket: usize = 0;
    let mut paren: usize = 0;
    out.truncate(0);
    while i < n {
        let mut open: usize = i;
        if b[i] == 33 && i + 1 < n && b[i + 1] == 91 { open = i + 1; }
        if b[open] == 91 {
            if bracket <= open { bracket = find(b, open + 1, 93); }
            if bracket + 1 < n && b[bracket + 1] == 40 {
                if paren <= bracket + 1 { paren = find(b, bracket + 2, 41); }
                if paren < n {
                    out.push_str(&line[run..i]);
                    out.push_str(&line[open + 1..bracket]);
                    i = paren + 1;
                    run = i;
                    continue;
                }
            }
        }
        i = i + 1;
    }
    out.push_str(&line[run..n]);
    return out;
}

fn digit(byte: u8) -> bool {
    return 48 <= byte && byte <= 57;
}

fn marker_end(line: &str) -> usize {
    let b: &[u8] = line.as_bytes();
    let n: usize = b.len();
    let mut start: usize = skip_space(line, 0);
    let mut end: usize = 0;
    while start < n {
        let x: u8 = b[start];
        let mut i: usize = start;
        if x == 62 {
            while i < n && b[i] == 62 { i = i + 1; }
            i = skip_space(line, i);
        } else {
            if x == 35 {
                while i < n && b[i] == 35 { i = i + 1; }
                if i - start > 6 { break; }
            } else if x == 45 || x == 42 || x == 43 {
                i = i + 1;
            } else if digit(x) {
                while i < n && digit(b[i]) { i = i + 1; }
                if i == n || (b[i] != 46 && b[i] != 41) { break; }
                i = i + 1;
            } else {
                break;
            }
            let after: usize = skip_space(line, i);
            if after == i { break; }
            i = after;
        }
        end = i;
        start = i;
    }
    return end;
}

fn clean(line: &str, start: usize, mut out: String) -> String {
    let b: &[u8] = line.as_bytes();
    let n: usize = b.len();
    let mut i: usize = start;
    let mut run: usize = start;
    // Delay whitespace until a kept byte follows it, including across removed markup.
    let mut pending: bool = false;
    out.truncate(0);
    while i < n {
        let x: u8 = b[i];
        let mut width: usize = space(line, i);
        let whitespace: bool = width != 0;
        if x == 96 || x == 42 || x == 126 || x == 124 {
            width = 1;
        } else if x == 95 && i + 1 < n && b[i + 1] == 95 {
            let mut end: usize = i + 2;
            while end < n && b[end] == 95 { end = end + 1; }
            width = end - i;
        }
        if width != 0 {
            out.push_str(&line[run..i]);
            if whitespace && out.len() != 0 { pending = true; }
            i = i + width;
            run = i;
        } else {
            if pending {
                out.push_str(" ");
                pending = false;
            }
            i = i + 1;
        }
    }
    out.push_str(&line[run..n]);
    return out;
}

fn counts(line: &str) -> bool {
    let b: &[u8] = line.as_bytes();
    let mut i: usize = 0;
    while i < b.len() {
        let x: u8 = b[i];
        if digit(x) || (65 <= x && x <= 90) || (97 <= x && x <= 122) || x >= 128 { return true; }
        i = i + 1;
    }
    return false;
}

fn line_end(b: &[u8], start: usize, stop: usize) -> usize {
    if stop < b.len() && stop > start && b[stop - 1] == 13 { return stop - 1; }
    return stop;
}

pub fn reply_line(text: &str) -> String {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut start: usize = 0;
    let mut fenced: bool = false;
    let mut linked: String = String::new();
    let mut cleaned: String = String::new();
    while start < n {
        let stop: usize = find(b, start, 10);
        let end: usize = line_end(b, start, stop);
        let raw: &str = &text[start..end];
        let raw_bytes: &[u8] = raw.as_bytes();
        let prefix: usize = skip_space(raw, 0);
        if prefix + 2 < raw_bytes.len() &&
            ((raw_bytes[prefix] == 96 && raw_bytes[prefix + 1] == 96 && raw_bytes[prefix + 2] == 96) ||
             (raw_bytes[prefix] == 126 && raw_bytes[prefix + 1] == 126 && raw_bytes[prefix + 2] == 126)) {
            fenced = !fenced;
        } else if !fenced {
            linked = links(raw, linked);
            cleaned = clean(&linked, marker_end(&linked), cleaned);
            if counts(&cleaned) { return clip_chars(&cleaned); }
        }
        if stop == n { break; }
        start = stop + 1;
    }
    return String::new();
}

pub fn error_line(text: &str) -> String {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut start: usize = 0;
    while start < n {
        let stop: usize = find(b, start, 10);
        let end: usize = line_end(b, start, stop);
        let raw: &str = &text[start..end];
        if skip_space(raw, 0) < raw.len() { return clip_chars(raw); }
        if stop == n { break; }
        start = stop + 1;
    }
    return String::new();
}

fn suffix_text(suffix: i64) -> &'static str {
    if suffix == 1 { return "checks"; }
    return "done";
}

fn key_fits(host_end: usize, session_id: &str, tail: &str) -> bool {
    return session_id.len() <= 64 - (7 + host_end + tail.len());
}

pub fn done_key_fits(host_id: &str, session_id: &str, suffix: i64) -> bool {
    let host_end: usize = cut_end(host_id, 8, true);
    let tail: &str = suffix_text(suffix);
    return key_fits(host_end, session_id, tail);
}

fn key_session<'a>(fits: bool, session_id: &'a str, digest: &'a str) -> &'a str {
    if fits { return session_id; }
    return &digest[0..16];
}

pub fn done_key(host_id: &str, session_id: &str, suffix: i64, digest: &str) -> String {
    let host_end: usize = cut_end(host_id, 8, true);
    let tail: &str = suffix_text(suffix);
    let session: &str = key_session(key_fits(host_end, session_id, tail), session_id, digest);
    let mut out: String = String::with_capacity(7 + host_end + session.len() + tail.len());
    out.push_str("lair:");
    out.push_str(&host_id[0..host_end]);
    out.push_str(":");
    out.push_str(session);
    out.push_str(":");
    out.push_str(tail);
    return out;
}

pub fn passes_prefs(kind: &str, approvals_off: bool, questions_off: bool, issues: bool, minor: bool,
                    result_mode: i64, participated: bool) -> bool {
    if kind == "approval" { return !approvals_off; }
    if kind == "question" { return !questions_off; }
    if kind == "checks" || kind == "failed" || kind == "unknown" || kind == "budget" { return issues; }
    if kind == "held" || kind == "ended" { return minor; }
    if kind == "result" { return result_mode == 0 || (result_mode == 1 && participated); }
    return true;
}

pub fn body_key_code(kind: &str, has_prefs: bool) -> i64 {
    if kind == "approval" { return 0; }
    if kind == "question" { return 1; }
    if kind == "failed" { return 2; }
    if kind == "unknown" { return 3; }
    if kind == "result" { return 4; }
    if kind == "held" { return 5; }
    if kind == "delegation" { return 6; }
    if kind == "ended" { return 7; }
    if kind == "plan" { return 8; }
    if kind == "budget" { return 9; }
    if kind == "checks" && has_prefs { return 10; }
    return 11;
}

pub fn push_plan(kind: &str, has_prefs: bool, content: i64, channels_one: bool,
                 has_session_id: bool, has_line: bool, has_event_id: bool, has_outcome: bool) -> Vec<i64> {
    let body: i64 = body_key_code(kind, has_prefs);
    if !has_prefs {
        let mut priority: i64 = 1;
        if kind == "approval" || kind == "question" { priority = 0; }
        return vec![priority, 0, 0, 1, 0, 0, 0, body, 0, 0, 1];
    }
    let group: i64 = group_code(kind);
    let mut channel: i64 = 0;
    if channels_one { channel = group + 1; }
    let mut line: i64 = 0;
    if content == 2 && has_line { line = 1; }
    let mut event: i64 = 0;
    if has_event_id { event = 1; }
    let mut outcome: i64 = 0;
    if kind == "checks" && has_outcome { outcome = 1; }
    if group == 2 {
        let mut tag: i64 = 0;
        if has_session_id { tag = 1; }
        return vec![2, channel, 1, 0, 1, tag, line, body, event, outcome, 0];
    }
    return vec![0, channel, 2, 1, 1, 0, line, body, event, outcome, 0];
}

pub fn push_title(title: &str, has_prefs: bool, include_title: bool, content: i64) -> String {
    if has_prefs {
        if content == 0 { return String::new(); }
        let end: usize = cut_end(title, 80, true);
        return clip_chars(&title[0..end]);
    }
    if !include_title { return String::new(); }
    let end: usize = cut_end(title, 80, true);
    return title[0..end].to_owned();
}

pub fn progress_fields(has_steps: bool, step: &str) -> i64 {
    let mut bits: i64 = 0;
    if has_steps { bits = 1; }
    if step.len() != 0 { bits = bits + 2; }
    return bits;
}
