use std::collections::HashSet;

struct Span { start: usize, end: usize }

fn space_width(text: &str, i: usize) -> usize {
    let b = text.as_bytes();
    let a = b[i];
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle = b[i + 1];
        let c = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    return 0;
}

fn space_before(text: &str, lo: usize, hi: usize) -> usize {
    if space_width(text, hi - 1) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3) == 3 { return 3; }
    return 0;
}

fn trim_start(text: &str, lo: usize, hi: usize) -> usize {
    let mut start = lo;
    while start < hi {
        let width = space_width(text, start);
        if width == 0 || width > hi - start { break; }
        start = start + width;
    }
    return start;
}

fn trim_end(text: &str, lo: usize, hi: usize) -> usize {
    let mut end = hi;
    while end > lo {
        let width = space_before(text, lo, end);
        if width == 0 { break; }
        end = end - width;
    }
    return end;
}

fn trim_span(text: &str, lo: usize, hi: usize) -> Span {
    let start = trim_start(text, lo, hi);
    let end = trim_end(text, start, hi);
    return Span { start, end };
}

fn has_text(text: &str) -> bool {
    let span = trim_span(text, 0, text.len());
    return span.start < span.end;
}

fn list(text: &str, authors: bool) -> Vec<i64> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut seen = HashSet::<&str>::new();
    let mut lo: usize = 0;
    let mut hi: usize = 0;
    let mut done: i64 = 0;
    while done == 0 {
        if hi == b.len() || b[hi] == 44 {
            let span = trim_span(text, lo, hi);
            if span.start < span.end {
                let fresh = seen.insert(&text[span.start..span.end]);
                if fresh {
                    let mut start = span.start;
                    if authors && b[start] == 64 { start = start + 1; }
                    out.push(start as i64);
                    out.push(span.end as i64);
                }
            }
            if hi == b.len() {
                done = 1;
            } else {
                hi = hi + 1;
                lo = hi;
            }
        } else {
            hi = hi + 1;
        }
    }
    return out;
}

pub fn split_list(text: &str) -> Vec<i64> { return list(text, false); }
pub fn author_list(text: &str) -> Vec<i64> { return list(text, true); }

fn decimal(b: &[u8], span: &Span, limit: usize) -> i64 {
    let mut i = span.start;
    let mut n: usize = 0;
    while i < span.end {
        let byte = b[i];
        if byte < 48 || byte > 57 { return 0; }
        n = n * 10 + usize::from(byte - 48);
        if n > limit { return 0; }
        i = i + 1;
    }
    return n as i64;
}

fn line_error(b: &[u8], span: &Span, strict: bool) -> bool {
    let mut i = span.start;
    while i < span.end {
        let byte = b[i];
        if byte == 10 || byte == 13 { return true; }
        if strict {
            if (byte < 32 && byte != 9) || byte == 127 { return true; }
            if byte == 194 && span.end - i >= 2 && 128 <= b[i + 1] && b[i + 1] <= 159 { return true; }
            if byte == 226 && span.end - i >= 3 && b[i + 1] == 128
                && (b[i + 2] == 168 || b[i + 2] == 169) { return true; }
        }
        i = i + 1;
    }
    return false;
}

fn exceeds(b: &[u8], span: &Span, limit: i64, utf16: bool) -> bool {
    let mut i = span.start;
    let mut count: i64 = 0;
    while i < span.end {
        let byte = b[i];
        if byte < 128 || byte >= 192 {
            count = count + 1;
            if utf16 && byte >= 240 { count = count + 1; }
            if count > limit { return true; }
        }
        i = i + 1;
    }
    return false;
}

pub fn timed_check(kind: i64, date: &str, time: &str, minute: i64) -> i64 {
    if kind == 0 {
        if date.len() == 0 || time.len() == 0 { return 3; }
    } else if kind == 1 {
        if minute < 0 || minute > 59 { return 4; }
    } else if time.len() == 0 {
        return 5;
    }
    return 0;
}

pub struct TaskResult { pub code: i64, pub every_seconds: i64, pub timeout_seconds: i64 }

fn task_error(code: i64) -> TaskResult {
    return TaskResult { code: code, every_seconds: 0, timeout_seconds: 0 };
}

pub fn task_check(name: &str, project: &str, woken: bool, kind: i64, date: &str, time: &str,
                  minute: i64, every: &str, is_local: bool, timeout: &str,
                  command_state: i64, saved_script: bool, command: &str) -> TaskResult {
    if !has_text(name) { return task_error(1); }
    if project.len() == 0 { return task_error(2); }
    let mut every_seconds: i64 = 0;
    if !woken {
        if kind == 5 {
            let bytes = every.as_bytes();
            let span = trim_span(every, 0, bytes.len());
            every_seconds = decimal(bytes, &span, 86400);
            if every_seconds == 0 { return task_error(6); }
        } else {
            let code = timed_check(kind, date, time, minute);
            if code != 0 { return task_error(code); }
        }
    }
    let mut timeout_seconds: i64 = 0;
    if is_local {
        let bytes = timeout.as_bytes();
        let span = trim_span(timeout, 0, bytes.len());
        if span.start == span.end {
            timeout_seconds = 60;
        } else {
            timeout_seconds = decimal(bytes, &span, 3600);
            if timeout_seconds == 0 { return task_error(7); }
        }
    }
    if command_state == 1 {
        if saved_script { return task_error(9); }
        return task_error(8);
    }
    if command_state == 2 { return task_error(10); }
    let bytes = command.as_bytes();
    let span = trim_span(command, 0, bytes.len());
    if span.start == span.end { return task_error(11); }
    if line_error(bytes, &span, true) { return task_error(12); }
    if exceeds(bytes, &span, 2000, true) { return task_error(13); }
    return TaskResult { code: 0, every_seconds: every_seconds, timeout_seconds: timeout_seconds };
}

pub struct AiResult { pub code: i64, pub max_runs: i64, pub flags: i64 }

fn ai_error(code: i64) -> AiResult {
    return AiResult { code: code, max_runs: 0, flags: 0 };
}

pub fn ai_check(name: &str, prompt: &str, project: &str, kind: i64, is_git: bool,
                event: i64, labels: &str, date: &str, time: &str, minute: i64,
                pick_problem: bool, account_unset: bool, check_locked: bool,
                precheck_state: i64, precheck: &str, attach: bool, editing: bool,
                branch: &str, drafts: bool, stop_max: &str, stop_date: &str,
                stop_time: &str, saved_until_present: bool, saved_date: &str,
                saved_time: &str, stop_when: &str) -> AiResult {
    if !has_text(name) { return ai_error(1); }
    if !has_text(prompt) { return ai_error(14); }
    if project.len() == 0 { return ai_error(2); }
    let mut flags: i64 = 0;
    if kind == 5 {
        if !is_git { return ai_error(15); }
        let label_spans = split_list(labels);
        if event == 2 && label_spans.len() == 0 { return ai_error(16); }
        if event != 2 && has_text(branch) { flags = flags + 1; }
        if event == 0 && drafts { flags = flags + 2; }
    } else {
        let code = timed_check(kind, date, time, minute);
        if code != 0 { return ai_error(code); }
    }
    if pick_problem { return ai_error(17); }
    if account_unset { return ai_error(18); }
    if !check_locked && kind != 0 && kind != 5 {
        if precheck_state == 1 { return ai_error(19); }
        if precheck_state == 2 { return ai_error(20); }
        let bytes = precheck.as_bytes();
        let span = trim_span(precheck, 0, bytes.len());
        if line_error(bytes, &span, false) { return ai_error(21); }
        if exceeds(bytes, &span, 2000, true) { return ai_error(22); }
        if span.start < span.end {
            flags = flags + 4;
            if attach { flags = flags + 8; }
        } else if editing {
            flags = flags + 16;
        }
    }
    let mut max_runs: i64 = 0;
    if kind != 0 {
        let max_bytes = stop_max.as_bytes();
        let max_span = trim_span(stop_max, 0, max_bytes.len());
        if max_span.start < max_span.end {
            max_runs = decimal(max_bytes, &max_span, 999);
            if max_runs == 0 { return ai_error(23); }
        }
        if stop_date.len() != 0 || stop_time.len() != 0 {
            if stop_date.len() == 0 || stop_time.len() == 0 { return ai_error(24); }
            if saved_until_present && saved_date == stop_date && saved_time == stop_time {
                flags = flags + 32;
            } else {
                flags = flags + 64;
            }
        }
        let when_bytes = stop_when.as_bytes();
        let when_span = trim_span(stop_when, 0, when_bytes.len());
        if when_span.start < when_span.end {
            if exceeds(when_bytes, &when_span, 500, false) { return ai_error(25); }
            flags = flags + 128;
        }
    }
    return AiResult { code: 0, max_runs: max_runs, flags: flags };
}

pub fn chat_choice(chat: &str, missing_id: &str) -> i64 {
    if chat == "new" { return 0; }
    if chat == "none" { return 1; }
    if chat == "missing" && missing_id.len() != 0 { return 2; }
    let bytes = chat.as_bytes();
    if bytes.len() >= 2 && bytes[0] == 115 && bytes[1] == 58 { return 3; }
    return 4;
}
