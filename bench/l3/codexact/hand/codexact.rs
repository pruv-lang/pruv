#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActivityState { Starting, Running, Completed, Failed, Interrupted, Closed, Unconfirmed, Declined }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlanMark { Blank, Completed, InProgress }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CommandAction { Read, Search, List }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WebKind { Search, Open, Find }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WebStatus { Failed, Ok, Empty, Unknown }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum QuerySource { Action, Value, FirstQuery }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TruncatedPatch { Keep, Set, Delete }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MessageSource { Text, Draft }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReasoningSource { Final, Collected }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ShownSource { Fallback, Joined }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OutputSource { Aggregated, Collected }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BodyStatus { Running, Completed }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PartKind { Read, Search, ListFiles, Other, Absent }

pub struct Span {
    pub start: usize,
    pub end: usize,
    pub cut: bool,
}

pub struct AgentStep {
    pub state: ActivityState,
    pub reset: bool,
    pub completed_at: bool,
    pub drop_error: bool,
    pub ended: bool,
}

pub struct WebResultShape {
    pub title: bool,
    pub snippet: bool,
}

pub struct CommandPart {
    pub kind: PartKind,
    pub other: String,
    pub command: Option<String>,
    pub path: Option<String>,
}

pub struct ContentPart {
    pub text: Option<String>,
    pub kind: Option<String>,
}

fn span(start: usize, end: usize, cut: bool) -> Span {
    return Span { start, end, cut };
}

pub fn title_limit() -> usize { return 300; }

pub fn native_limit() -> usize { return 10; }

pub fn native_task_limit() -> usize { return 20000; }

pub fn native_result_limit() -> usize { return 200000; }

pub fn native_error_limit() -> usize { return 500; }

pub fn detail_limit() -> usize { return 2000; }

pub fn live_interval() -> usize { return 200; }

pub fn read_paths_max() -> usize { return 20; }

fn ended_state(state: ActivityState) -> bool {
    return state == ActivityState::Completed || state == ActivityState::Failed || state == ActivityState::Interrupted;
}

fn terminal_state(state: ActivityState) -> bool {
    return ended_state(state) || state == ActivityState::Closed;
}

pub fn native_terminal(state: Option<ActivityState>) -> bool {
    match state {
        Some(value) => { return terminal_state(value); }
        None => { return false; }
    }
}

fn units_at(s: &str, i: usize) -> usize {
    let byte: u8 = s.as_bytes()[i];
    if byte < 128 || (byte >= 192 && byte < 240) { return 1; }
    if byte >= 240 { return 2; }
    return 0;
}

fn units(s: &str) -> usize {
    let mut i: usize = 0;
    let mut count: usize = 0;
    while i < s.len() {
        count = count + units_at(s, i);
        i = i + 1;
    }
    return count;
}

fn prefix(s: &str, limit: usize) -> usize {
    let mut i: usize = 0;
    let mut count: usize = 0;
    while i < s.len() {
        let size: usize = units_at(s, i);
        if count + size > limit { return i; }
        count = count + size;
        i = i + 1;
    }
    return s.len();
}

pub fn head_len(s: &str) -> usize {
    return prefix(s, detail_limit());
}

pub fn tail_start(s: &str) -> usize {
    let mut i: usize = s.len();
    let mut boundary: usize = i;
    let mut count: usize = 0;
    while i > 0 {
        let size: usize = units_at(s, i - 1);
        if count + size > detail_limit() { return boundary; }
        if size > 0 { boundary = i - 1; }
        count = count + size;
        i = i - 1;
    }
    return 0;
}

pub fn web_cut(s: &str) -> usize {
    return prefix(s, title_limit());
}

// ECMAScript whitespace from bench/l3/pkgs/text/text.pruv.
fn ws_at(head: &str, p: usize) -> usize {
    if p >= head.len() { return 0; }
    let b: u8 = head.as_bytes()[p];
    if (9 <= b && b <= 13) || b == 32 { return 1; }
    if b == 194 {
        if p + 1 < head.len() && head.as_bytes()[p + 1] == 160 { return 2; }
        return 0;
    }
    if b != 225 && b != 226 && b != 227 && b != 239 { return 0; }
    if head.len() - p < 3 { return 0; }
    let c: u8 = head.as_bytes()[p + 1];
    if b == 225 && c == 154 && head.as_bytes()[p + 2] == 128 { return 3; }
    if b == 226 {
        let d: u8 = head.as_bytes()[p + 2];
        if c == 128 && ((128 <= d && d <= 138) || d == 168 || d == 169 || d == 175) { return 3; }
        if c == 129 && d == 159 { return 3; }
    }
    if b == 227 && c == 128 && head.as_bytes()[p + 2] == 128 { return 3; }
    if b == 239 && c == 187 && head.as_bytes()[p + 2] == 191 { return 3; }
    return 0;
}

fn trim(s: &str, start: usize, end: usize) -> Span {
    let mut first: usize = start;
    while first < end {
        let width: usize = ws_at(s, first);
        if width == 0 || width > end - first { break; }
        first = first + width;
    }
    let mut last: usize = first;
    let mut i: usize = first;
    while i < end {
        let width: usize = ws_at(s, i);
        if width == 0 || width > end - i {
            i = i + 1;
            last = i;
        } else {
            i = i + width;
        }
    }
    return span(first, last, false);
}

fn line_end(s: &str, start: usize) -> usize {
    let mut end: usize = start;
    while end < s.len() && s.as_bytes()[end] != 10 {
        end = end + 1;
    }
    return end;
}

fn first_line(s: &str, start: usize) -> Span {
    let mut i: usize = start;
    while i < s.len() {
        let end: usize = line_end(s, i);
        let line: Span = trim(s, i, end);
        if line.start < line.end { return line; }
        if end == s.len() { return span(end, end, false); }
        i = end + 1;
    }
    return span(i, i, false);
}

fn bold(s: &str, start: usize, end: usize) -> bool {
    if end - start < 5 { return false; }
    if s.as_bytes()[start] != 42 || s.as_bytes()[start + 1] != 42
        || s.as_bytes()[end - 2] != 42 || s.as_bytes()[end - 1] != 42 {
        return false;
    }
    let mut i: usize = start + 2;
    while i < end - 2 {
        if s.as_bytes()[i] == 13 { return false; }
        if end - i >= 3 && s.as_bytes()[i] == 226 && s.as_bytes()[i + 1] == 128
            && (s.as_bytes()[i + 2] == 168 || s.as_bytes()[i + 2] == 169) {
            return false;
        }
        i = i + 1;
    }
    return true;
}

pub fn title_cut_range(s: &str) -> Span {
    let line: Span = first_line(s, 0);
    let mut start: usize = line.start;
    let mut end: usize = line.end;
    if start < end && s.as_bytes()[start] == 35 {
        while start < end && s.as_bytes()[start] == 35 {
            start = start + 1;
        }
        while start < end {
            let width: usize = ws_at(s, start);
            if width == 0 || width > end - start { break; }
            start = start + width;
        }
    }
    if bold(s, start, end) {
        start = start + 2;
        end = end - 2;
    }
    if !s.is_char_boundary(start) || !s.is_char_boundary(end) {
        return span(0, 0, false);
    }
    let count: usize = prefix(&s[start..end], title_limit());
    return span(start, start + count, count < end - start);
}

pub fn title(s: &str) -> String {
    let range: Span = title_cut_range(s);
    let mut out: String = String::new();
    if s.is_char_boundary(range.start) && s.is_char_boundary(range.end) {
        out.push_str(&s[range.start..range.end]);
    }
    if range.cut { out.push_str("…"); }
    return out;
}

fn multiple_lines(s: &str, end: usize) -> bool {
    let next: usize = line_end(s, end);
    if next == s.len() { return false; }
    let second: Span = first_line(s, next + 1);
    return second.start < second.end;
}

pub fn text_entry_needs_detail(s: &str) -> bool {
    let line: Span = first_line(s, 0);
    if multiple_lines(s, line.end) { return true; }
    let range: Span = title_cut_range(s);
    return range.cut || (range.end - range.start >= 3
        && s.as_bytes()[range.end - 3] == 226
        && s.as_bytes()[range.end - 2] == 128
        && s.as_bytes()[range.end - 1] == 166);
}

pub fn status(status: &str, done: bool) -> Option<ActivityState> {
    if status == "inProgress" { return Some(ActivityState::Running); }
    if status == "completed" { return Some(ActivityState::Completed); }
    if status == "failed" || status == "interrupted" { return Some(ActivityState::Failed); }
    if status == "declined" { return Some(ActivityState::Declined); }
    if done { return Some(ActivityState::Completed); }
    return Some(ActivityState::Running);
}

pub fn plan_mark(status: &str) -> PlanMark {
    if status == "completed" { return PlanMark::Completed; }
    if status == "inProgress" { return PlanMark::InProgress; }
    return PlanMark::Blank;
}

fn same_kind(a: &CommandPart, b: &CommandPart) -> bool {
    if a.kind != b.kind { return false; }
    if a.kind == PartKind::Other {
        let x: &str = &a.other;
        let y: &str = &b.other;
        return x == y;
    }
    return true;
}

pub fn command_action(parts: &Vec<CommandPart>) -> Option<CommandAction> {
    if parts.len() == 0 { return None; }
    let first: &CommandPart = &parts[0];
    let mut i: usize = 1;
    while i < parts.len() {
        let part: &CommandPart = &parts[i];
        if !same_kind(first, part) { return None; }
        i = i + 1;
    }
    match first.kind {
        PartKind::Read => { return Some(CommandAction::Read); }
        PartKind::Search => { return Some(CommandAction::Search); }
        PartKind::ListFiles => { return Some(CommandAction::List); }
        PartKind::Other => { return None; }
        PartKind::Absent => { return None; }
    }
}

fn path_seen(parts: &Vec<CommandPart>, kept: &Vec<usize>, path: &str) -> bool {
    let mut k: usize = 0;
    while k < kept.len() {
        let j: usize = kept[k];
        if j < parts.len() {
            let earlier: &CommandPart = &parts[j];
            match &earlier.path {
                Some(other) => { if other == path { return true; } }
                None => {}
            }
        }
        k = k + 1;
    }
    return false;
}

pub fn read_paths(parts: &Vec<CommandPart>) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    match command_action(parts) {
        Some(action) => { if action != CommandAction::Read { return out; } }
        None => { return out; }
    }
    let mut i: usize = 0;
    while i < parts.len() && out.len() < read_paths_max() {
        let part: &CommandPart = &parts[i];
        match &part.path {
            Some(path) => {
                if path.len() > 0 && !path_seen(parts, &out, path) { out.push(i); }
            }
            None => {}
        }
        i = i + 1;
    }
    return out;
}

pub fn web_kind(kind: &str, has_query: bool) -> Option<WebKind> {
    if kind == "openPage" || kind == "open_page" { return Some(WebKind::Open); }
    if kind == "findInPage" || kind == "find_in_page" { return Some(WebKind::Find); }
    if kind == "search" || (kind.len() == 0 && has_query) { return Some(WebKind::Search); }
    return None;
}

pub fn web_has_event(kind: Option<WebKind>, url: &str) -> bool {
    match kind {
        Some(value) => { return value == WebKind::Search || url.len() > 0; }
        None => { return false; }
    }
}

pub fn web_status(failed: bool, n_results: usize, kind: Option<WebKind>) -> WebStatus {
    if failed { return WebStatus::Failed; }
    if n_results > 0 { return WebStatus::Ok; }
    match kind {
        Some(value) => { if value == WebKind::Search { return WebStatus::Empty; } }
        None => {}
    }
    return WebStatus::Unknown;
}

pub fn web_query_source(action: &str, value: &str, first: &str) -> Option<QuerySource> {
    if action.len() > 0 { return Some(QuerySource::Action); }
    if value.len() > 0 { return Some(QuerySource::Value); }
    if first.len() > 0 { return Some(QuerySource::FirstQuery); }
    return None;
}

pub fn web_has_pattern(kind: Option<WebKind>, pattern: &str) -> bool {
    match kind {
        Some(value) => { return value == WebKind::Find && pattern.len() > 0; }
        None => { return false; }
    }
}

pub fn web_result_shape(url: &str, title: &str, snippet: &str) -> Option<WebResultShape> {
    if url.len() == 0 { return None; }
    return Some(WebResultShape { title: title.len() > 0, snippet: snippet.len() > 0 });
}

pub fn web_result_count(urls: &Vec<String>) -> usize {
    let mut i: usize = 0;
    let mut count: usize = 0;
    while i < urls.len() {
        let url: &str = &urls[i];
        if url.len() > 0 { count = count + 1; }
        i = i + 1;
    }
    return count;
}

pub fn item_accept(id: &str) -> bool {
    return id.len() > 0 && units(id) <= 200;
}

pub fn agent_accept(closed: bool, id: &str, has_current: bool, count: usize) -> bool {
    return !closed && item_accept(id) && (has_current || count < native_limit());
}

pub fn agent_next(current: Option<ActivityState>, count: usize, patch: Option<ActivityState>, force: bool) -> Option<AgentStep> {
    let mut base: ActivityState = ActivityState::Starting;
    let mut fresh: bool = false;
    match current {
        Some(value) => { base = value; }
        None => {
            if count >= native_limit() { return None; }
            fresh = true;
        }
    }
    let mut state: ActivityState = base;
    let mut reset: bool = false;
    let mut completed_at: bool = false;
    let mut drop_error: bool = false;
    let was_ended: bool = ended_state(base);
    match patch {
        Some(next) => {
            if force && (next == ActivityState::Starting || next == ActivityState::Running) {
                reset = was_ended || base == ActivityState::Closed || base == ActivityState::Unconfirmed;
                state = next;
            } else if next == ActivityState::Closed {
                if !was_ended {
                    state = ActivityState::Closed;
                    completed_at = true;
                }
            } else if terminal_state(next) {
                state = next;
                completed_at = true;
                drop_error = next == ActivityState::Completed;
            } else if !terminal_state(base) && base != ActivityState::Unconfirmed
                && !(next == ActivityState::Starting && base == ActivityState::Running) {
                state = next;
            }
        }
        None => {}
    }
    let ended: bool = (fresh || state != base) && ended_state(state);
    return Some(AgentStep { state, reset, completed_at, drop_error, ended });
}

pub fn result_truncated_patch(present: bool, value: bool) -> TruncatedPatch {
    if !present { return TruncatedPatch::Keep; }
    if value { return TruncatedPatch::Set; }
    return TruncatedPatch::Delete;
}

pub fn commentary_phase(phase: &str) -> bool {
    return phase == "commentary";
}

pub fn message_source(done: bool, text: &str, draft: &str) -> MessageSource {
    if !done && units(draft) > units(text) { return MessageSource::Draft; }
    return MessageSource::Text;
}

pub fn message_body(text: &str, draft: &str, done: bool) -> String {
    if message_source(done, text, draft) == MessageSource::Draft { return trimmed(draft); }
    return trimmed(text);
}

fn trimmed(s: &str) -> String {
    let range: Span = trim(s, 0, s.len());
    let mut out: String = String::new();
    if s.is_char_boundary(range.start) && s.is_char_boundary(range.end) {
        out.push_str(&s[range.start..range.end]);
    }
    return out;
}

pub fn draft_replace(done: bool, body: &str, split: bool, draft: &str, count: usize) -> bool {
    if done || body.len() == 0 || count >= 10000 { return false; }
    let range: Span = trim(draft, 0, draft.len());
    if !draft.is_char_boundary(range.start) || !draft.is_char_boundary(range.end) {
        return false;
    }
    // A split pair occupies one final unit in the raw draft and prevents right trimming.
    if split {
        let end: usize = draft.len();
        return units(body) > units(&draft[range.start..end]) + 1;
    }
    return units(body) > units(&draft[range.start..range.end]);
}

pub fn reasoning_source(done: bool, final_count: usize) -> ReasoningSource {
    if done && final_count > 0 { return ReasoningSource::Final; }
    return ReasoningSource::Collected;
}

pub fn reasoning_body(parts: &Vec<String>) -> String {
    let mut first: bool = true;
    let mut out: String = String::new();
    let mut i: usize = 0;
    while i < parts.len() {
        let part: &str = &parts[i];
        if part.len() > 0 {
            if !first { out.push_str("\n\n"); }
            out.push_str(part);
            first = false;
        }
        i = i + 1;
    }
    return trimmed(&out);
}

pub fn item_body_status(done: bool) -> BodyStatus {
    if done { return BodyStatus::Completed; }
    return BodyStatus::Running;
}

pub fn command_shown_source(parts: &Vec<CommandPart>) -> ShownSource {
    if parts.len() == 0 { return ShownSource::Fallback; }
    let mut i: usize = 0;
    while i < parts.len() {
        let part: &CommandPart = &parts[i];
        match &part.command {
            Some(_command) => {}
            None => { return ShownSource::Fallback; }
        }
        i = i + 1;
    }
    return ShownSource::Joined;
}

pub fn command_join(parts: &Vec<CommandPart>) -> String {
    let mut out: String = String::new();
    let mut i: usize = 0;
    while i < parts.len() {
        let part: &CommandPart = &parts[i];
        match &part.command {
            Some(command) => {
                // 2^38 each: far past any real text; keeps the joined String inside the proof domain.
                if out.len() <= 274877906944 && command.len() <= 274877906944 {
                    if i > 0 { out.push_str(" && "); }
                    out.push_str(command);
                }
            }
            None => {}
        }
        i = i + 1;
    }
    return out;
}

pub fn command_output_source(done: bool, has_aggregated: bool, has_collected: bool) -> Option<OutputSource> {
    if done && has_aggregated { return Some(OutputSource::Aggregated); }
    if has_collected { return Some(OutputSource::Collected); }
    return None;
}

pub fn command_cut(shown: &str) -> bool {
    let line: Span = first_line(shown, 0);
    if multiple_lines(shown, line.end) { return true; }
    if !shown.is_char_boundary(line.start) || !shown.is_char_boundary(line.end) {
        return false;
    }
    return units(&shown[line.start..line.end]) > title_limit();
}

pub fn command_search_precondition(parts: &Vec<CommandPart>) -> bool {
    if parts.len() != 1 { return false; }
    let only: &CommandPart = &parts[0];
    return only.kind == PartKind::Search;
}

pub fn content_text(parts: &Vec<ContentPart>) -> String {
    let mut out: String = String::new();
    let mut first: bool = true;
    let mut i: usize = 0;
    while i < parts.len() {
        let part: &ContentPart = &parts[i];
        match &part.text {
            Some(text) => {
                if text.len() > 0 && out.len() <= 274877906944 && text.len() <= 274877906944 {
                    if !first { out.push_str("\n"); }
                    out.push_str(text);
                    first = false;
                }
            }
            None => {
                match &part.kind {
                    Some(kind) => {
                        if out.len() <= 274877906944 && kind.len() <= 274877906944 {
                            if !first { out.push_str("\n"); }
                            out.push_str("[");
                            out.push_str(kind);
                            out.push_str("]");
                            first = false;
                        }
                    }
                    None => {}
                }
            }
        }
        i = i + 1;
    }
    return out;
}
