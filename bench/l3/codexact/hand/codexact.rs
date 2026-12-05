pub struct Span {
    pub start: i64,
    pub end: i64,
    pub cut: bool,
}

fn span(start: i64, end: i64, cut: bool) -> Span {
    return Span { start, end, cut };
}

pub fn title_limit() -> i64 { return 300; }

pub fn native_limit() -> i64 { return 10; }

pub fn native_task_limit() -> i64 { return 20000; }

pub fn native_result_limit() -> i64 { return 200000; }

pub fn native_error_limit() -> i64 { return 500; }

pub fn detail_limit() -> i64 { return 2000; }

pub fn live_interval() -> i64 { return 200; }

pub fn native_terminal(state: i64) -> bool {
    return 3 <= state && state <= 6;
}

fn units_at(s: &str, i: i64) -> i64 {
    let byte: i64 = s.as_bytes()[i as usize] as i64;
    if byte < 128 || (byte >= 192 && byte < 240) { return 1; }
    if byte >= 240 { return 2; }
    return 0;
}

fn units(s: &str) -> i64 {
    let mut i: i64 = 0;
    let mut count: i64 = 0;
    while i < s.len() as i64 {
        count = count + units_at(s, i);
        i = i + 1;
    }
    return count;
}

fn prefix(s: &str, limit: i64) -> i64 {
    let mut i: i64 = 0;
    let mut count: i64 = 0;
    while i < s.len() as i64 {
        let size: i64 = units_at(s, i);
        if count + size > limit { return i; }
        count = count + size;
        i = i + 1;
    }
    return s.len() as i64;
}

pub fn head_len(s: &str) -> i64 {
    return prefix(s, detail_limit());
}

pub fn tail_start(s: &str) -> i64 {
    let mut i: i64 = s.len() as i64;
    let mut boundary: i64 = i;
    let mut count: i64 = 0;
    while i > 0 {
        let size: i64 = units_at(s, i - 1);
        if count + size > detail_limit() { return boundary; }
        if size > 0 { boundary = i - 1; }
        count = count + size;
        i = i - 1;
    }
    return 0;
}

pub fn web_cut(s: &str) -> i64 {
    return prefix(s, title_limit());
}

// ECMAScript whitespace from bench/l3/pkgs/text/text.pruv.
fn ws_at(head: &str, p: i64) -> i64
{
    if p >= head.len() as i64 { return 0; }
    let b: i64 = head.as_bytes()[(p) as usize] as i64;
    if (9 <= b && b <= 13) || b == 32 { return 1; }
    if b == 194 {
        if p + 1 < head.len() as i64 && head.as_bytes()[(p + 1) as usize] as i64 == 160 { return 2; }
        return 0;
    }
    if b != 225 && b != 226 && b != 227 && b != 239 { return 0; }
    if head.len() as i64 - p < 3 { return 0; }
    let c: i64 = head.as_bytes()[(p + 1) as usize] as i64;
    if b == 225 && c == 154 && head.as_bytes()[(p + 2) as usize] as i64 == 128 { return 3; }
    if b == 226 {
        let d: i64 = head.as_bytes()[(p + 2) as usize] as i64;
        if c == 128 && ((128 <= d && d <= 138) || d == 168 || d == 169 || d == 175) { return 3; }
        if c == 129 && d == 159 { return 3; }
    }
    if b == 227 && c == 128 && head.as_bytes()[(p + 2) as usize] as i64 == 128 { return 3; }
    if b == 239 && c == 187 && head.as_bytes()[(p + 2) as usize] as i64 == 191 { return 3; }
    return 0;
}

fn trim(s: &str, start: i64, end: i64) -> Span {
    let mut first: i64 = start;
    while first < end {
        let width: i64 = ws_at(s, first);
        if width == 0 || width > end - first { break; }
        first = first + width;
    }
    let mut last: i64 = first;
    let mut i: i64 = first;
    while i < end {
        let width: i64 = ws_at(s, i);
        if width == 0 || width > end - i {
            i = i + 1;
            last = i;
        } else {
            i = i + width;
        }
    }
    return span(first, last, false);
}

fn line_end(s: &str, start: i64) -> i64 {
    let mut end: i64 = start;
    while end < s.len() as i64 && s.as_bytes()[end as usize] != 10 {
        end = end + 1;
    }
    return end;
}

fn first_line(s: &str, start: i64) -> Span {
    let mut i: i64 = start;
    while i < s.len() as i64 {
        let end: i64 = line_end(s, i);
        let line: Span = trim(s, i, end);
        if line.start < line.end { return line; }
        if end == s.len() as i64 { return span(end, end, false); }
        i = end + 1;
    }
    return span(i, i, false);
}

fn bold(s: &str, start: i64, end: i64) -> bool {
    if end - start < 5 { return false; }
    if s.as_bytes()[start as usize] != 42 || s.as_bytes()[(start + 1) as usize] != 42
        || s.as_bytes()[(end - 2) as usize] != 42 || s.as_bytes()[(end - 1) as usize] != 42 {
        return false;
    }
    let mut i: i64 = start + 2;
    while i < end - 2 {
        if s.as_bytes()[i as usize] == 13 { return false; }
        if end - i >= 3 && s.as_bytes()[i as usize] == 226 && s.as_bytes()[(i + 1) as usize] == 128
            && (s.as_bytes()[(i + 2) as usize] == 168 || s.as_bytes()[(i + 2) as usize] == 169) {
            return false;
        }
        i = i + 1;
    }
    return true;
}

pub fn title_cut_range(s: &str) -> Span {
    let line: Span = first_line(s, 0);
    let mut start: i64 = line.start;
    let mut end: i64 = line.end;
    if start < end && s.as_bytes()[start as usize] == 35 {
        while start < end && s.as_bytes()[start as usize] == 35 {
            start = start + 1;
        }
        while start < end {
            let width: i64 = ws_at(s, start);
            if width == 0 || width > end - start { break; }
            start = start + width;
        }
    }
    if bold(s, start, end) {
        start = start + 2;
        end = end - 2;
    }
    if !s.is_char_boundary(start as usize) || !s.is_char_boundary(end as usize) {
        return span(0, 0, false);
    }
    let count: i64 = prefix(&s[start as usize..end as usize], title_limit());
    return span(start, start + count, count < end - start);
}

pub fn title(s: &str) -> String {
    let range: Span = title_cut_range(s);
    let mut out: String = String::new();
    if s.is_char_boundary(range.start as usize) && s.is_char_boundary(range.end as usize) {
        out.push_str(&s[range.start as usize..range.end as usize]);
    }
    if range.cut { out.push_str("…"); }
    return out;
}

fn multiple_lines(s: &str, end: i64) -> bool {
    let next: i64 = line_end(s, end);
    if next == s.len() as i64 { return false; }
    let second: Span = first_line(s, next + 1);
    return second.start < second.end;
}

pub fn text_entry_needs_detail(s: &str) -> bool {
    let line: Span = first_line(s, 0);
    if multiple_lines(s, line.end) { return true; }
    let range: Span = title_cut_range(s);
    return range.cut || (range.end - range.start >= 3
        && s.as_bytes()[(range.end - 3) as usize] == 226
        && s.as_bytes()[(range.end - 2) as usize] == 128
        && s.as_bytes()[(range.end - 1) as usize] == 166);
}

pub fn status_code(status: &str, done: bool) -> i64 {
    if status == "inProgress" { return 2; }
    if status == "completed" { return 3; }
    if status == "failed" || status == "interrupted" { return 4; }
    if status == "declined" { return 8; }
    if done { return 3; }
    return 2;
}

pub fn plan_mark_code(status: &str) -> i64 {
    if status == "completed" { return 1; }
    if status == "inProgress" { return 2; }
    return 0;
}

pub fn command_action(kinds: &[i64]) -> i64 {
    if kinds.len() as i64 == 0 { return 0; }
    let kind: i64 = kinds[0 as usize];
    if kind < 1 || kind > 3 { return 0; }
    let mut i: i64 = 1;
    while i < kinds.len() as i64 {
        if kinds[i as usize] != kind { return 0; }
        i = i + 1;
    }
    return kind;
}

pub fn web_kind(kind: &str, has_query: bool) -> i64 {
    if kind == "openPage" || kind == "open_page" { return 2; }
    if kind == "findInPage" || kind == "find_in_page" { return 3; }
    if kind == "search" || (kind.len() as i64 == 0 && has_query) { return 1; }
    return 0;
}

pub fn web_has_event(kind: i64, url: &str) -> bool {
    return kind == 1 || ((kind == 2 || kind == 3) && url.len() as i64 > 0);
}

pub fn web_status(failed: bool, n_results: i64, kind: i64) -> i64 {
    if failed { return 1; }
    if n_results > 0 { return 2; }
    if kind == 1 { return 3; }
    return 4;
}

pub fn web_query_source(action: &str, value: &str, first: &str) -> i64 {
    if action.len() as i64 > 0 { return 1; }
    if value.len() as i64 > 0 { return 2; }
    if first.len() as i64 > 0 { return 3; }
    return 0;
}

pub fn web_has_pattern(kind: i64, pattern: &str) -> bool {
    return kind == 3 && pattern.len() as i64 > 0;
}

pub fn web_result_mask(url: &str, title: &str, snippet: &str) -> i64 {
    if url.len() as i64 == 0 { return 0; }
    let mut mask: i64 = 1;
    if title.len() as i64 > 0 { mask = mask + 2; }
    if snippet.len() as i64 > 0 { mask = mask + 4; }
    return mask;
}

pub fn web_result_count(urls: &Vec<String>) -> i64 {
    let mut i: i64 = 0;
    let mut count: i64 = 0;
    while i < urls.len() as i64 {
        let url: &str = &urls[i as usize];
        if url.len() as i64 > 0 { count = count + 1; }
        i = i + 1;
    }
    return count;
}

pub fn item_accept(id: &str) -> bool {
    return id.len() as i64 > 0 && units(id) <= 200;
}

pub fn agent_accept(closed: bool, id: &str, has_current: bool, count: i64) -> bool {
    return !closed && item_accept(id) && (has_current || count < native_limit());
}

pub fn agent_next(has_current: bool, count: i64, base_state: i64, patch_state: i64, force: bool) -> i64 {
    if !has_current && count >= native_limit() { return -1; }
    let mut base: i64 = 1;
    if has_current { base = base_state; }
    let mut state: i64 = base;
    let mut flags: i64 = 0;
    let was_ended: bool = 3 <= base && base <= 5;
    if patch_state != 0 {
        if force && (patch_state == 1 || patch_state == 2) {
            if was_ended || base == 6 || base == 7 { flags = 8; }
            state = patch_state;
        } else if patch_state == 6 {
            if !was_ended {
                state = 6;
                flags = 16;
            }
        } else if native_terminal(patch_state) {
            state = patch_state;
            flags = 16;
            if state == 3 { flags = 48; }
        } else if !native_terminal(base) && base != 7 && !(patch_state == 1 && base == 2) {
            state = patch_state;
        }
    }
    if (!has_current || state != base) && 3 <= state && state <= 5 {
        flags = flags + 64;
    }
    return state + flags;
}

pub fn result_truncated_patch(present: bool, value: bool) -> i64 {
    if !present { return 0; }
    if value { return 1; }
    return 2;
}

pub fn commentary_phase(phase: &str) -> bool {
    return phase == "commentary";
}

pub fn message_source(done: bool, text: &str, draft: &str) -> i64 {
    if !done && units(draft) > units(text) { return 2; }
    return 1;
}

pub fn message_body(text: &str, draft: &str, done: bool) -> String {
    if message_source(done, text, draft) == 2 { return trimmed(draft); }
    return trimmed(text);
}

fn trimmed(s: &str) -> String {
    let range: Span = trim(s, 0, s.len() as i64);
    let mut out: String = String::new();
    if s.is_char_boundary(range.start as usize) && s.is_char_boundary(range.end as usize) {
        out.push_str(&s[range.start as usize..range.end as usize]);
    }
    return out;
}

pub fn draft_replace(done: bool, body: &str, draft: &str, count: i64) -> bool {
    if done || body.len() as i64 == 0 || count >= 10000 { return false; }
    let range: Span = trim(draft, 0, draft.len() as i64);
    if !draft.is_char_boundary(range.start as usize) || !draft.is_char_boundary(range.end as usize) {
        return false;
    }
    return units(body) > units(&draft[range.start as usize..range.end as usize]);
}

pub fn reasoning_source(done: bool, final_count: i64) -> i64 {
    if done && final_count > 0 { return 1; }
    return 2;
}

pub fn reasoning_body(parts: &Vec<String>) -> String {
    let mut first: bool = true;
    let mut out: String = String::new();
    let mut i: i64 = 0;
    while i < parts.len() as i64 {
        let part: &str = &parts[i as usize];
        if part.len() as i64 > 0 {
            if !first { out.push_str("\n\n"); }
            out.push_str(part);
            first = false;
        }
        i = i + 1;
    }
    return trimmed(&out);
}

pub fn item_body_status(done: bool) -> i64 {
    if done { return 3; }
    return 2;
}

pub fn command_shown_source(has_commands: &[bool]) -> i64 {
    if has_commands.len() as i64 == 0 { return 0; }
    let mut i: i64 = 0;
    while i < has_commands.len() as i64 {
        if !has_commands[i as usize] { return 0; }
        i = i + 1;
    }
    return 1;
}

pub fn command_join(commands: &Vec<String>) -> String {
    let mut out: String = String::new();
    let mut i: i64 = 0;
    while i < commands.len() as i64 {
        if i > 0 { out.push_str(" && "); }
        let command: &str = &commands[i as usize];
        out.push_str(command);
        i = i + 1;
    }
    return out;
}

pub fn command_output_source(done: bool, has_aggregated: bool, has_collected: bool) -> i64 {
    if done && has_aggregated { return 1; }
    if has_collected { return 2; }
    return 0;
}

pub fn command_cut(shown: &str) -> bool {
    let line: Span = first_line(shown, 0);
    if multiple_lines(shown, line.end) { return true; }
    if !shown.is_char_boundary(line.start as usize) || !shown.is_char_boundary(line.end as usize) {
        return false;
    }
    return units(&shown[line.start as usize..line.end as usize]) > title_limit();
}

pub fn command_search_precondition(kinds: &[i64]) -> bool {
    return kinds.len() as i64 == 1 && kinds[0 as usize] == 2;
}

pub fn content_text(has_text: &[bool], texts: &Vec<String>, has_type: &[bool], types: &Vec<String>) -> String {
    let mut out: String = String::new();
    let mut first: bool = true;
    let mut i: i64 = 0;
    while i < texts.len() as i64 {
        let text: &str = &texts[i as usize];
        let kind: &str = &types[i as usize];
        if has_text[i as usize] && text.len() as i64 > 0 {
            if !first { out.push_str("\n"); }
            out.push_str(text);
            first = false;
        } else if !has_text[i as usize] && has_type[i as usize] {
            if !first { out.push_str("\n"); }
            out.push_str("[");
            out.push_str(kind);
            out.push_str("]");
            first = false;
        }
        i = i + 1;
    }
    return out;
}
