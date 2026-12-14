// The host extracts JSON fields. Text offsets are UTF-8 bytes.
fn byte(s: &str, i: usize) -> u8 { s.as_bytes()[i] }
fn view(s: &str, lo: usize, hi: usize) -> &str { &s[lo..hi] }

/// `title_range`: the slice of the input, and whether an ellipsis follows it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TitleRange { pub start: usize, pub end: usize, pub ellipsis: bool }
/// `command_title`: the title, and whether the command was cut (a second line, or a first line over the limit).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CommandTitle { pub title: TitleRange, pub cut: bool }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WhySource { Reason, Next }
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Why { pub source: WhySource, pub start: usize, pub end: usize }
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Range { pub start: usize, pub end: usize }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToolClass { Generic, Shell, Read, Search, List, FileChange, Notebook, Web, Agent, Plan }
/// Which input (or result) field names the file.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileField { File, Notebook, Path, ResultPath }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ContentField { Result, Input }
/// A text item (empty is skipped), a type-only item (kept even when empty) or neither.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ItemKind { Absent, Text, Type }
pub struct ResultItem { pub kind: ItemKind, pub value: String }
/// One patch hunk with its four header fields already turned into text.
pub struct Hunk { pub old_start: String, pub old_lines: String, pub new_start: String, pub new_lines: String, pub lines: Vec<String> }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PartCode { Path, WriteLabel, Plus, EditLabel, AllMatches, Minus, Separator, EditNumber, NotebookLabel, CellId, Json, DefaultNotebook }
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Part { pub code: PartCode, pub index: usize }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WebStatus { Failed, Unknown, Empty, Ok }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PutAction { Ignore, Accept, DropRemember, DropOnly }
pub struct Todo { pub status: String, pub content: String }

// BEGIN PORT
pub fn title_limit() -> usize { return 300; }
pub fn detail_limit() -> usize { return 2000; }
pub fn error_limit() -> usize { return 200; }
pub fn image_limit() -> usize { return 4096; }

// ECMAScript whitespace, including BOM and excluding U+0085.
fn ws_at(head: &str, p: usize) -> usize {
    if p >= head.len() { return 0; }
    let b: u8 = byte(head, p);
    if (9 <= b && b <= 13) || b == 32 { return 1; }
    if b == 194 {
        if p + 1 < head.len() && byte(head, p + 1) == 160 { return 2; }
        return 0;
    }
    if b != 225 && b != 226 && b != 227 && b != 239 { return 0; }
    if head.len() - p < 3 { return 0; }
    let c: u8 = byte(head, p + 1);
    if b == 225 && c == 154 && byte(head, p + 2) == 128 { return 3; }
    if b == 226 {
        let d: u8 = byte(head, p + 2);
        if c == 128 && ((128 <= d && d <= 138) || d == 168 || d == 169 || d == 175) { return 3; }
        if c == 129 && d == 159 { return 3; }
    }
    if b == 227 && c == 128 && byte(head, p + 2) == 128 { return 3; }
    if b == 239 && c == 187 && byte(head, p + 2) == 191 { return 3; }
    return 0;
}

fn unit(c: u8) -> usize {
    if c >= 240 { return 2; }
    if c >= 192 || c < 128 { return 1; }
    return 0;
}
fn prefix_end(s: &str, lo: usize, hi: usize, cap: usize) -> usize {
    let mut i: usize = lo;
    let mut units: usize = 0;
    while i < hi {
        let next: usize = unit(byte(s, i));
        if units + next > cap { return i; }
        units = units + next;
        i = i + 1;
    }
    return i;
}
pub fn query_end(s: &str) -> usize { return prefix_end(s, 0, s.len(), title_limit()); }
pub fn head_len(s: &str) -> usize { return prefix_end(s, 0, s.len(), detail_limit()); }
pub fn tail_start(s: &str) -> usize {
    let mut start: usize = s.len();
    let mut i: usize = start;
    let mut units: usize = 0;
    while i > 0 {
        i = i - 1;
        let next: usize = unit(byte(s, i));
        if units + next > detail_limit() { return start; }
        if next > 0 {
            units = units + next;
            start = i;
        }
    }
    return start;
}
pub fn first_line_end(s: &str, lo: usize, hi: usize) -> usize {
    let mut i: usize = lo;
    while i < hi && byte(s, i) != 10 {
        i = i + 1;
    }
    return i;
}
fn trim_start(s: &str, lo: usize, hi: usize) -> usize {
    let mut i: usize = lo;
    while i < hi {
        let width: usize = ws_at(s, i);
        if width == 0 || width > hi - i { break; }
        i = i + width;
    }
    return i;
}
fn trim_end(s: &str, lo: usize, hi: usize) -> usize {
    let mut i: usize = hi;
    while i > lo {
        if ws_at(s, i - 1) == 1 { i = i - 1; }
        else if i - lo >= 2 && ws_at(s, i - 2) == 2 { i = i - 2; }
        else if i - lo >= 3 && ws_at(s, i - 3) == 3 { i = i - 3; }
        else { break; }
    }
    return i;
}

// titleCut separately uses the raw first line.
pub fn title_range(s: &str) -> TitleRange {
    let mut lo: usize = trim_start(s, 0, s.len());
    let line: usize = first_line_end(s, lo, s.len());
    let mut hi: usize = trim_end(s, lo, line);
    let first: usize = lo;
    while lo < hi && byte(s, lo) == 35 {
        lo = lo + 1;
    }
    if lo > first { lo = trim_start(s, lo, hi); }
    if hi - lo >= 5 && byte(s, lo) == 42 && byte(s, lo + 1) == 42
        && byte(s, hi - 2) == 42 && byte(s, hi - 1) == 42 {
        let mut j: usize = lo + 2;
        while j < hi - 2 {
            let c: u8 = byte(s, j);
            if c == 13 || (c == 226 && j + 2 < hi && byte(s, j + 1) == 128
                && (byte(s, j + 2) == 168 || byte(s, j + 2) == 169)) {
                break;
            }
            j = j + 1;
        }
        if j == hi - 2 {
            lo = lo + 2;
            hi = hi - 2;
        }
    }
    let end: usize = prefix_end(s, lo, hi, title_limit());
    return TitleRange { start: lo, end: end, ellipsis: end < hi };
}
pub fn command_title(s: &str) -> CommandTitle {
    let title: TitleRange = title_range(s);
    let lo: usize = trim_start(s, 0, s.len());
    let line: usize = first_line_end(s, lo, s.len());
    let hi: usize = trim_end(s, lo, line);
    let cut: bool = prefix_end(s, lo, hi, title_limit()) < hi || trim_start(s, line, s.len()) < s.len();
    return CommandTitle { title: title, cut: cut };
}
pub fn why_range(reason: &str, next: &str) -> Why {
    let lo: usize = trim_start(reason, 0, reason.len());
    if lo < reason.len() {
        return Why { source: WhySource::Reason, start: lo, end: trim_end(reason, lo, reason.len()) };
    }
    let start: usize = trim_start(next, 0, next.len());
    let end: usize = trim_end(next, start, next.len());
    return Why { source: WhySource::Next, start: start, end: first_line_end(next, start, end) };
}

pub fn tool_class(name: &str) -> ToolClass {
    if name == "Bash" || name == "PowerShell" { return ToolClass::Shell; }
    if name == "Read" { return ToolClass::Read; }
    if name == "Grep" { return ToolClass::Search; }
    if name == "Glob" || name == "LS" { return ToolClass::List; }
    if name == "Write" || name == "Edit" || name == "MultiEdit" { return ToolClass::FileChange; }
    if name == "NotebookEdit" { return ToolClass::Notebook; }
    if name == "WebSearch" || name == "WebFetch" { return ToolClass::Web; }
    if name == "Task" || name == "Agent" || name == "mcp__lair_app__delegate" { return ToolClass::Agent; }
    if name == "TodoWrite" || name == "ExitPlanMode" || name == "TaskCreate" || name == "TaskUpdate" { return ToolClass::Plan; }
    return ToolClass::Generic;
}
pub fn asks_user(name: &str) -> bool {
    return name == "AskUserQuestion" || name == "ExitPlanMode" || name == "mcp__lair_app__restart_and_continue";
}
pub fn plan_file(name: &str, in_plan_folder: bool, has_path: bool) -> bool {
    return in_plan_folder && has_path && (name == "Write" || name == "Edit" || name == "MultiEdit");
}
pub fn file_field(file: bool, notebook: bool, path: bool) -> Option<FileField> {
    if file { return Some(FileField::File); }
    if notebook { return Some(FileField::Notebook); }
    if path { return Some(FileField::Path); }
    return None;
}
fn suffix(s: &str, ext: &str) -> bool {
    if s.len() < ext.len() { return false; }
    let start: usize = s.len() - ext.len();
    let mut i: usize = 0;
    while i < ext.len() {
        let mut c: u8 = byte(s, start + i);
        if 65 <= c && c <= 90 { c = c + 32; }
        if c != byte(ext, i) { return false; }
        i = i + 1;
    }
    return true;
}
pub fn is_image_path(s: &str) -> bool {
    let mut i: usize = 0;
    let mut units: usize = 0;
    while i < s.len() {
        let c: u8 = byte(s, i);
        if c == 0 { return false; }
        units = units + unit(c);
        i = i + 1;
    }
    if units > image_limit() { return false; }
    return suffix(s, ".png") || suffix(s, ".jpg") || suffix(s, ".jpeg")
        || suffix(s, ".gif") || suffix(s, ".webp") || suffix(s, ".bmp");
}

// An item over 100000 bytes is left out.
pub fn result_text(items: &Vec<ResultItem>) -> String {
    let mut out: String = String::new();
    let mut i: usize = 0;
    while i < items.len() {
        let item: &ResultItem = &items[i];
        if item.value.len() <= 100000 && (item.kind == ItemKind::Type || (item.kind == ItemKind::Text && item.value.len() > 0)) {
            if out.len() > 0 { out.push_str("\n"); }
            if item.kind == ItemKind::Type { out.push_str("["); }
            out.push_str(&item.value);
            if item.kind == ItemKind::Type { out.push_str("]"); }
        }
        i = i + 1;
    }
    return out;
}
pub fn is_created(explicit_create: bool, write: bool, has_result: bool, original_null: bool) -> bool {
    return explicit_create || (write && has_result && original_null);
}
pub fn change_field(result_path: bool, file: bool, notebook: bool, path: bool) -> Option<FileField> {
    if result_path { return Some(FileField::ResultPath); }
    return file_field(file, notebook, path);
}
pub fn created_content_field(result_content: bool, input_content: bool) -> Option<ContentField> {
    if result_content { return Some(ContentField::Result); }
    if input_content { return Some(ContentField::Input); }
    return None;
}
pub fn created_end(s: &str) -> usize {
    let n: usize = s.len();
    if n > 0 && byte(s, n - 1) == 10 { return n - 1; }
    return n;
}
pub fn created_line_count(s: &str) -> usize {
    if s.len() == 0 { return 0; }
    let hi: usize = created_end(s);
    let mut i: usize = 0;
    let mut count: usize = 1;
    while i < hi {
        if byte(s, i) == 10 { count = count + 1; }
        i = i + 1;
    }
    return count;
}
fn prefixed(s: &str, hi: usize, mark: &str) -> String {
    let mut out: String = String::new();
    let mut lo: usize = 0;
    let mut i: usize = 0;
    while i < hi {
        if byte(s, i) == 10 {
            out.push_str(mark);
            out.push_str(view(s, lo, i + 1));
            lo = i + 1;
        }
        i = i + 1;
    }
    out.push_str(mark);
    out.push_str(view(s, lo, hi));
    return out;
}
pub fn created_text_diff(s: &str) -> String {
    if s.len() == 0 { return String::new(); }
    return prefixed(s, created_end(s), "+");
}
pub fn prefix_lines(s: &str, minus: bool) -> String {
    if minus { return prefixed(s, s.len(), "-"); }
    return prefixed(s, s.len(), "+");
}
fn patch_count(lines: &Vec<String>, sign: u8) -> usize {
    let mut i: usize = 0;
    let mut count: usize = 0;
    while i < lines.len() {
        let line: &str = &lines[i];
        if line.len() > 0 && byte(line, 0) == sign { count = count + 1; }
        i = i + 1;
    }
    return count;
}
pub fn patch_added(lines: &Vec<String>) -> usize { return patch_count(lines, 43); }
pub fn patch_removed(lines: &Vec<String>) -> usize { return patch_count(lines, 45); }

fn append(mut out: String, value: &str) -> String { out.push_str(value); return out; }

// A hunk with a header field over 100000 bytes or over 1000000 lines is left out, as is any line over
// 100000 bytes and any hunk once the text has passed 500000000000 bytes.
pub fn patch_diff(hunks: &Vec<Hunk>) -> String {
    let mut out: String = String::new();
    let mut h: usize = 0;
    while h < hunks.len() {
        let hunk: &Hunk = &hunks[h];
        if out.len() <= 500000000000 && hunk.lines.len() <= 1000000 && hunk.old_start.len() <= 100000
            && hunk.old_lines.len() <= 100000 && hunk.new_start.len() <= 100000 && hunk.new_lines.len() <= 100000 {
            if h > 0 { out.push_str("\n"); }
            out.push_str("@@ -");
            out = append(out, &hunk.old_start);
            out.push_str(",");
            out = append(out, &hunk.old_lines);
            out.push_str(" +");
            out = append(out, &hunk.new_start);
            out.push_str(",");
            out = append(out, &hunk.new_lines);
            out.push_str(" @@");
            let mut i: usize = 0;
            while i < hunk.lines.len() {
                let line: &str = &hunk.lines[i];
                if line.len() <= 100000 {
                    out.push_str("\n");
                    out = append(out, line);
                }
                i = i + 1;
            }
        }
        h = h + 1;
    }
    return out;
}

fn part(items: Vec<Part>, code: PartCode, index: usize) -> Vec<Part> {
    let mut out: Vec<Part> = items;
    out.push(Part { code: code, index: index });
    return out;
}
pub fn proposed_parts(tool: &str, replace: &Vec<bool>, mode: bool, cell: bool) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    out = part(out, PartCode::Path, 0);
    if tool == "Write" {
        out = part(out, PartCode::WriteLabel, 0);
        return part(out, PartCode::Plus, 0);
    }
    if tool == "Edit" {
        out = part(out, PartCode::EditLabel, 0);
        if replace.len() > 0 && replace[0] { out = part(out, PartCode::AllMatches, 0); }
        out = part(out, PartCode::Minus, 0);
        return part(out, PartCode::Plus, 0);
    }
    if tool == "MultiEdit" {
        let mut i: usize = 0;
        while i < replace.len() {
            if i > 0 { out = part(out, PartCode::Separator, i); }
            out = part(out, PartCode::EditNumber, i);
            if replace[i] { out = part(out, PartCode::AllMatches, i); }
            out = part(out, PartCode::Minus, i);
            out = part(out, PartCode::Plus, i);
            i = i + 1;
        }
        return out;
    }
    if tool == "NotebookEdit" {
        if mode { out = part(out, PartCode::NotebookLabel, 0); }
        else { out = part(out, PartCode::DefaultNotebook, 0); }
        if cell { out = part(out, PartCode::CellId, 0); }
        return part(out, PartCode::Plus, 0);
    }
    return part(out, PartCode::Json, 0);
}

// None means no event.
pub fn web_status(search: bool, failed: bool, has_url: bool, has_results: bool, nonempty: bool, has_code: bool, code_is_error: bool) -> Option<WebStatus> {
    if !search && !has_url { return None; }
    if failed { return Some(WebStatus::Failed); }
    if search {
        if !has_results { return Some(WebStatus::Unknown); }
        if !nonempty { return Some(WebStatus::Empty); }
    } else {
        if !has_code { return Some(WebStatus::Unknown); }
        if code_is_error { return Some(WebStatus::Failed); }
    }
    return Some(WebStatus::Ok);
}
pub fn keep_final_url(failed: bool, url: &str, final_url: &str) -> bool {
    return !failed && url.len() > 0 && final_url.len() > 0 && url != final_url;
}
pub fn keep_web_code(failed: bool, has_url: bool, has_code: bool) -> bool {
    return !failed && has_url && has_code;
}
// Empty range signals the caller to use the localized fallback.
pub fn web_error_range(s: &str) -> Range {
    let mut lo: usize = 0;
    if s.len() >= 6 && byte(s, 0) == 69 && byte(s, 1) == 114 && byte(s, 2) == 114
        && byte(s, 3) == 111 && byte(s, 4) == 114 && byte(s, 5) == 58 {
        lo = trim_start(s, 6, s.len());
    }
    return Range { start: lo, end: prefix_end(s, lo, s.len(), error_limit()) };
}
pub fn web_code_error(code: &str, label: &str) -> String {
    let mut out: String = String::new();
    out.push_str(code);
    if label.len() > 0 {
        out.push_str(" ");
        let cap: usize = error_limit() - out.len();
        let end: usize = prefix_end(label, 0, label.len(), cap);
        out.push_str(view(label, 0, end));
    }
    return out;
}

pub fn put_action(closed: bool, known: bool, dropped: bool, size: usize, dropped_size: usize) -> PutAction {
    if closed { return PutAction::Ignore; }
    if known { return PutAction::Accept; }
    if dropped { return PutAction::Ignore; }
    if size < 200 { return PutAction::Accept; }
    if dropped_size < 10000 { return PutAction::DropRemember; }
    return PutAction::DropOnly;
}
pub fn keep_prior(prior: bool, current: bool) -> bool {
    return prior && !current;
}
pub fn todo_done(statuses: &Vec<String>) -> usize {
    let mut i: usize = 0;
    let mut done: usize = 0;
    while i < statuses.len() {
        let status: &str = &statuses[i];
        if status.len() == 9 && byte(status, 0) == 99 && byte(status, 1) == 111 && byte(status, 2) == 109 && byte(status, 3) == 112 && byte(status, 4) == 108 && byte(status, 5) == 101 && byte(status, 6) == 116 && byte(status, 7) == 101 && byte(status, 8) == 100 { done = done + 1; }
        i = i + 1;
    }
    return done;
}
// A content over 100000 bytes is left out (its mark stays).
pub fn todo_detail(todos: &Vec<Todo>) -> String {
    let mut out: String = String::new();
    let mut i: usize = 0;
    while i < todos.len() {
        if i > 0 { out.push_str("\n"); }
        let todo: &Todo = &todos[i];
        if todo.status == "completed" { out.push_str("[x] "); }
        else if todo.status == "in_progress" { out.push_str("[>] "); }
        else { out.push_str("[ ] "); }
        if todo.content.len() <= 100000 { out = append(out, &todo.content); }
        i = i + 1;
    }
    return out;
}
