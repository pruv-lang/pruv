use std::fmt::Write;

fn byte_units(byte: u8) -> usize {
    if byte >= 240 { 2 } else if byte < 128 || byte >= 192 { 1 } else { 0 }
}

fn append(mut out: String, text: &str) -> String {
    if out.len() + text.len() <= 1 << 40 {
        out.push_str(text);
    }
    out
}

fn line_end(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 10 && text.is_char_boundary(i) { return i; }
        i += 1;
    }
    i
}

fn clip_end(line: &str) -> usize {
    if line.len() <= 200 { return line.len(); }
    let bytes = line.as_bytes();
    let mut units = 0;
    let mut i = 0;
    while i < bytes.len() {
        units += byte_units(bytes[i]);
        if units > 200 && line.is_char_boundary(i) { return i; }
        i += 1;
    }
    i
}

fn first_line_into(mut out: String, text: &str) -> String {
    let line = &text[..line_end(text)];
    let end = clip_end(line);
    out = append(out, &line[..end]);
    if end < line.len() { out = append(out, "…"); }
    out
}

pub fn first_line(text: &str) -> String {
    first_line_into(String::new(), text)
}

pub fn list_code(is_array: bool, count: usize) -> i64 {
    if !is_array || count == 0 || count > 12 { 1 } else { 0 }
}

pub fn batch_tab_code(defined: bool, is_string: bool, tab: &str) -> i64 {
    if !defined { return 0; }
    if !is_string || tab.is_empty() { return 2; }
    if tab.len() <= 200 { return 0; }
    let bytes = tab.as_bytes();
    let mut i = 0;
    let mut units = 0;
    while i < bytes.len() {
        units += byte_units(bytes[i]);
        if units > 200 { return 2; }
        i += 1;
    }
    0
}

pub fn step_code(shape_ok: bool, tool: &str, known_run_free: bool, args_ok: bool, parse_ok: bool) -> i64 {
    if !shape_ok { return 3; }
    if tool == "browser_run" || tool == "browser_handoff" || tool == "browser_fill_login"
        || tool == "browser_fill_profile" || tool == "browser_evaluate" { return 4; }
    if !known_run_free { return 5; }
    if !args_ok { return 6; }
    if !parse_ok { return 7; }
    0
}

pub fn probe_tab(takes_tab: bool, step_has_tab: bool, batch_defined: bool, index: usize) -> i64 {
    if !takes_tab || step_has_tab { return 0; }
    if batch_defined { return 1; }
    if index > 0 { return 2; }
    0
}

pub fn run_tab(step_has_tab: bool, previous_defined: bool, batch_defined: bool) -> i64 {
    if step_has_tab { return 0; }
    if previous_defined { return 1; }
    if batch_defined { return 2; }
    3
}

pub fn outcome_continues(has_state: bool, outcome: i64) -> bool {
    has_state && (outcome == 1 || outcome == 2)
}

pub fn head_code(cancelled: bool, halted: bool) -> i64 {
    if cancelled { return 2; }
    if halted { return 1; }
    0
}

pub fn result_failed(ran: usize, cancelled: bool, halted: bool, last_error: bool) -> bool {
    ran == 0 || cancelled || halted || last_error
}

fn step_prefix(mut out: String, index: usize, tool: &str) -> String {
    out = append(out, "\n");
    if out.len() <= (1 << 40) - 20 {
        write!(out, "{}", index + 1).unwrap();
    }
    out = append(out, ". ");
    out = append(out, tool);
    append(out, ": ")
}

pub fn run_text(head: &str, tools: &[String], texts: &[String], event_counts: &[i64], events: &[String],
                not_run: &str, last_header: &str) -> String {
    let mut out = append(String::new(), head);
    let ran = texts.len();
    let mut event = 0;
    let mut i = 0;
    while i < ran {
        out = step_prefix(out, i, &tools[i]);
        out = first_line_into(out, &texts[i]);
        if i + 1 < ran {
            let mut j = 0;
            while j < event_counts[i] && event < events.len() {
                out = append(out, "\n   ");
                out = append(out, &events[event]);
                event += 1;
                j += 1;
            }
        }
        i += 1;
    }
    i = ran;
    while i < tools.len() {
        out = step_prefix(out, i, &tools[i]);
        out = append(out, not_run);
        i += 1;
    }
    if ran > 0 {
        out = append(out, "\n\n");
        out = append(out, last_header);
        out = append(out, "\n");
        out = append(out, &texts[ran - 1]);
    }
    out
}
