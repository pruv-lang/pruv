use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome { Done, Navigated, Dialog, Blocked, Timeout, NeedsOrigin, Refused, Stale, User, Cancelled, NeedsApproval }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PageAccess { Blocked, Challenge, Login, RateLimited, Unknown }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepVerdict { Next, Halt, AccessStop }

// A `tabId` argument: left out, not a string, or a string.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArgKind { Absent, NotString, Text }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BatchTabError { NotText, TooLong }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepError { Shape, Blocked, Unknown, ArgsShape, Args }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProbeTab { Batch, Pending }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TabSource { Own, Previous, Batch }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Head { Done, Stopped, Cancelled }

// One step of the result: the tool name, and for a step that ran its reply text and event lines.
#[derive(Clone, Debug)]
pub struct StepLine {
    pub tool: String,
    pub text: String,
    pub events: Vec<String>,
}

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

pub fn list_ok(is_array: bool, count: usize) -> bool {
    is_array && 1 <= count && count <= 12
}

pub fn batch_tab_error(kind: ArgKind, tab: &str) -> Option<BatchTabError> {
    if kind == ArgKind::Absent { return None; }
    if kind == ArgKind::NotString || tab.is_empty() { return Some(BatchTabError::NotText); }
    if tab.len() <= 200 { return None; }
    let bytes = tab.as_bytes();
    let mut i = 0;
    let mut units = 0;
    while i < bytes.len() {
        units += byte_units(bytes[i]);
        if units > 200 { return Some(BatchTabError::TooLong); }
        i += 1;
    }
    None
}

pub fn step_error(shape_ok: bool, tool: &str, known_run_free: bool, args_ok: bool, parse_ok: bool) -> Option<StepError> {
    if !shape_ok { return Some(StepError::Shape); }
    if tool == "browser_run" || tool == "browser_handoff" || tool == "browser_fill_login"
        || tool == "browser_fill_profile" || tool == "browser_evaluate" { return Some(StepError::Blocked); }
    if !known_run_free { return Some(StepError::Unknown); }
    if !args_ok { return Some(StepError::ArgsShape); }
    if !parse_ok { return Some(StepError::Args); }
    None
}

pub fn probe_tab(takes_tab: bool, step_has_tab: bool, batch_defined: bool, index: usize) -> Option<ProbeTab> {
    if !takes_tab || step_has_tab { return None; }
    if batch_defined { return Some(ProbeTab::Batch); }
    if index > 0 { return Some(ProbeTab::Pending); }
    None
}

pub fn run_tab(step_has_tab: bool, previous_defined: bool, batch_defined: bool) -> Option<TabSource> {
    if step_has_tab { return Some(TabSource::Own); }
    if previous_defined { return Some(TabSource::Previous); }
    if batch_defined { return Some(TabSource::Batch); }
    None
}

fn stops(access: PageAccess) -> bool {
    match access {
        PageAccess::Blocked => true,
        PageAccess::Challenge => true,
        PageAccess::Login => true,
        PageAccess::RateLimited => true,
        PageAccess::Unknown => false,
    }
}

pub fn step_verdict(outcome: Option<Outcome>, access: Option<PageAccess>, is_last: bool) -> StepVerdict {
    match outcome {
        None => StepVerdict::Halt,
        Some(o) => {
            if o != Outcome::Done && o != Outcome::Navigated { return StepVerdict::Halt; }
            match access {
                None => StepVerdict::Next,
                Some(a) => {
                    if stops(a) && !is_last { return StepVerdict::AccessStop; }
                    StepVerdict::Next
                }
            }
        }
    }
}

pub fn head_of(cancelled: bool, halted: bool) -> Head {
    if cancelled { return Head::Cancelled; }
    if halted { return Head::Stopped; }
    Head::Done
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

fn add_event(mut out: String, event: &str) -> String {
    out = append(out, "\n   ");
    append(out, event)
}

pub fn run_text(head: &str, steps: &[StepLine], ran: usize, not_run: &str, last_header: &str) -> String {
    let mut out = append(String::new(), head);
    let mut i = 0;
    while i < ran {
        let step = &steps[i];
        out = step_prefix(out, i, &step.tool);
        out = first_line_into(out, &step.text);
        if i + 1 < ran {
            let mut j = 0;
            while j < step.events.len() {
                out = add_event(out, &step.events[j]);
                j += 1;
            }
        }
        i += 1;
    }
    i = ran;
    while i < steps.len() {
        out = step_prefix(out, i, &steps[i].tool);
        out = append(out, not_run);
        i += 1;
    }
    if ran > 0 {
        out = append(out, "\n\n");
        out = append(out, last_header);
        out = append(out, "\n");
        out = append(out, &steps[ran - 1].text);
    }
    out
}
