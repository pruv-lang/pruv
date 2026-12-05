// The host extracts JSON fields. Text offsets are UTF-8 bytes.
fn byte(s: &str, i: i64) -> i64 { s.as_bytes()[i as usize] as i64 }
fn size(s: &str) -> i64 { s.len() as i64 }
fn view(s: &str, lo: i64, hi: i64) -> &str { &s[lo as usize..hi as usize] }
// BEGIN PORT
pub fn title_limit() -> i64 { return 300; }
pub fn detail_limit() -> i64 { return 2000; }
pub fn error_limit() -> i64 { return 200; }
pub fn image_limit() -> i64 { return 4096; }

fn space(c: i64) -> bool { return c == 32 || (9 <= c && c <= 13); }
fn unit(c: i64) -> i64 {
    if c >= 240 { return 2; }
    if c >= 192 || c < 128 { return 1; }
    return 0;
}
fn prefix_end(s: &str, lo: i64, hi: i64, cap: i64) -> i64 {
    let mut i: i64 = lo;
    let mut units: i64 = 0;
    while i < hi {
        let next: i64 = unit(byte(s, i));
        if units + next > cap { return i; }
        units = units + next;
        i = i + 1;
    }
    return i;
}
pub fn query_end(s: &str) -> i64 { return prefix_end(s, 0, size(s), title_limit()); }
pub fn head_len(s: &str) -> i64 { return prefix_end(s, 0, size(s), detail_limit()); }
pub fn tail_start(s: &str) -> i64 {
    let mut start: i64 = size(s);
    let mut i: i64 = start;
    let mut units: i64 = 0;
    while i > 0 {
        i = i - 1;
        let next: i64 = unit(byte(s, i));
        if units + next > detail_limit() { return start; }
        if next > 0 {
            units = units + next;
            start = i;
        }
    }
    return start;
}
pub fn first_line_end(s: &str, lo: i64, hi: i64) -> i64 {
    let mut i: i64 = lo;
    while i < hi && byte(s, i) != 10 {
        i = i + 1;
    }
    return i;
}
fn trim_start(s: &str, lo: i64, hi: i64) -> i64 {
    let mut i: i64 = lo;
    while i < hi && space(byte(s, i)) {
        i = i + 1;
    }
    return i;
}
fn trim_end(s: &str, lo: i64, hi: i64) -> i64 {
    let mut i: i64 = hi;
    while i > lo && space(byte(s, i - 1)) {
        i = i - 1;
    }
    return i;
}

// Output [start, end, ellipsis]. titleCut separately uses the raw first line.
pub fn title_range(s: &str) -> Vec<i64> {
    let mut lo: i64 = trim_start(s, 0, size(s));
    let mut hi: i64 = first_line_end(s, lo, size(s));
    hi = trim_end(s, lo, hi);
    let first: i64 = lo;
    while lo < hi && byte(s, lo) == 35 {
        lo = lo + 1;
    }
    if lo > first { lo = trim_start(s, lo, hi); }
    if hi - lo >= 5 && byte(s, lo) == 42 && byte(s, lo + 1) == 42
        && byte(s, hi - 2) == 42 && byte(s, hi - 1) == 42 {
        let mut j: i64 = lo + 2;
        while j < hi - 2 {
            let c: i64 = byte(s, j);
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
    let end: i64 = prefix_end(s, lo, hi, title_limit());
    let mut out: Vec<i64> = Vec::new();
    out.push(lo);
    out.push(end);
    if end < hi { out.push(1); } else { out.push(0); }
    return out;
}
pub fn title_cut(s: &str) -> bool {
    let lo: i64 = trim_start(s, 0, size(s));
    let line: i64 = first_line_end(s, lo, size(s));
    let hi: i64 = trim_end(s, lo, line);
    return prefix_end(s, lo, hi, title_limit()) < hi || trim_start(s, line, size(s)) < size(s);
}
// [source, start, end], where source 1 means reason and 0 means next.
pub fn why_range(reason: &str, next: &str) -> Vec<i64> {
    let lo: i64 = trim_start(reason, 0, size(reason));
    let mut out: Vec<i64> = Vec::new();
    if lo < size(reason) {
        out.push(1);
        out.push(lo);
        out.push(trim_end(reason, lo, size(reason)));
    } else {
        let start: i64 = trim_start(next, 0, size(next));
        let end: i64 = trim_end(next, start, size(next));
        out.push(0);
        out.push(start);
        out.push(first_line_end(next, start, end));
    }
    return out;
}

// Generic, shell, read, search, list, file change, notebook, web, agent, plan.
pub fn tool_class(name: &str) -> i64 {
    if name == "Bash" || name == "PowerShell" { return 1; }
    if name == "Read" { return 2; }
    if name == "Grep" { return 3; }
    if name == "Glob" || name == "LS" { return 4; }
    if name == "Write" || name == "Edit" || name == "MultiEdit" { return 5; }
    if name == "NotebookEdit" { return 6; }
    if name == "WebSearch" || name == "WebFetch" { return 7; }
    if name == "Task" || name == "Agent" || name == "mcp__lair_app__delegate" { return 8; }
    if name == "TodoWrite" || name == "ExitPlanMode" || name == "TaskCreate" || name == "TaskUpdate" { return 9; }
    return 0;
}
pub fn asks_user(name: &str) -> bool {
    return name == "AskUserQuestion" || name == "ExitPlanMode" || name == "mcp__lair_app__restart_and_continue";
}
pub fn plan_file(name: &str, in_plan_folder: bool, has_path: bool) -> bool {
    return in_plan_folder && has_path && (name == "Write" || name == "Edit" || name == "MultiEdit");
}
pub fn file_field(file: bool, notebook: bool, path: bool) -> i64 {
    if file { return 1; }
    if notebook { return 2; }
    if path { return 3; }
    return 0;
}
fn suffix(s: &str, ext: &str) -> bool {
    if size(s) < size(ext) { return false; }
    let start: i64 = size(s) - size(ext);
    let mut i: i64 = 0;
    while i < size(ext) {
        let mut c: i64 = byte(s, start + i);
        if 65 <= c && c <= 90 { c = c + 32; }
        if c != byte(ext, i) { return false; }
        i = i + 1;
    }
    return true;
}
pub fn is_image_path(s: &str) -> bool {
    let mut i: i64 = 0;
    let mut units: i64 = 0;
    while i < size(s) {
        let c: i64 = byte(s, i);
        if c == 0 { return false; }
        units = units + unit(c);
        i = i + 1;
    }
    if units > image_limit() { return false; }
    return suffix(s, ".png") || suffix(s, ".jpg") || suffix(s, ".jpeg")
        || suffix(s, ".gif") || suffix(s, ".webp") || suffix(s, ".bmp");
}

// Item kinds: 0 absent, 1 text (empty is skipped), 2 type (including empty).
pub fn result_text(kinds: &[i64], values: &Vec<String>) -> String {
    let mut out: String = String::new();
    let mut i: i64 = 0;
    while i < kinds.len() as i64 {
        let value: &str = &values[i as usize];
        let kind: i64 = kinds[i as usize];
        if kind == 2 || (kind == 1 && size(value) > 0) {
            if size(&out) > 0 { out.push_str("\n"); }
            if kind == 2 { out.push_str("["); }
            out.push_str(value);
            if kind == 2 { out.push_str("]"); }
        }
        i = i + 1;
    }
    return out;
}
pub fn is_created(explicit_create: bool, write: bool, has_result: bool, original_null: bool) -> bool {
    return explicit_create || (write && has_result && original_null);
}
pub fn change_field(result_path: bool, file: bool, notebook: bool, path: bool) -> i64 {
    if result_path { return 4; }
    return file_field(file, notebook, path);
}
pub fn created_content_field(result_content: bool, input_content: bool) -> i64 {
    if result_content { return 1; }
    if input_content { return 2; }
    return 0;
}
pub fn created_end(s: &str) -> i64 {
    let n: i64 = size(s);
    if n > 0 && byte(s, n - 1) == 10 { return n - 1; }
    return n;
}
pub fn created_line_count(s: &str) -> i64 {
    if size(s) == 0 { return 0; }
    let hi: i64 = created_end(s);
    let mut i: i64 = 0;
    let mut count: i64 = 1;
    while i < hi {
        if byte(s, i) == 10 { count = count + 1; }
        i = i + 1;
    }
    return count;
}
fn prefixed(s: &str, hi: i64, mark: &str) -> String {
    let mut out: String = String::new();
    let mut lo: i64 = 0;
    let mut i: i64 = 0;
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
    if size(s) == 0 { return String::new(); }
    return prefixed(s, created_end(s), "+");
}
pub fn prefix_lines(s: &str, minus: bool) -> String {
    if minus { return prefixed(s, size(s), "-"); }
    return prefixed(s, size(s), "+");
}
fn patch_count(lines: &Vec<String>, sign: i64) -> i64 {
    let mut i: i64 = 0;
    let mut count: i64 = 0;
    while i < lines.len() as i64 {
        let line: &str = &lines[i as usize];
        if size(line) > 0 && byte(line, 0) == sign { count = count + 1; }
        i = i + 1;
    }
    return count;
}
pub fn patch_added(lines: &Vec<String>) -> i64 { return patch_count(lines, 43); }
pub fn patch_removed(lines: &Vec<String>) -> i64 { return patch_count(lines, 45); }

fn append(mut out: String, value: &str) -> String { out.push_str(value); return out; }

// Four normalized header fields per hunk. Each end is exclusive in lines.
pub fn patch_diff(headers: &Vec<String>, lines: &Vec<String>, ends: &[i64]) -> String {
    let mut out: String = String::new();
    let mut h: i64 = 0;
    let mut i: i64 = 0;
    while h < ends.len() as i64 {
        if h > 0 { out.push_str("\n"); }
        let offset: i64 = h * 4;
        out.push_str("@@ -");
        out = append(out, &headers[offset as usize]);
        out.push_str(",");
        out = append(out, &headers[(offset + 1) as usize]);
        out.push_str(" +");
        out = append(out, &headers[(offset + 2) as usize]);
        out.push_str(",");
        out = append(out, &headers[(offset + 3) as usize]);
        out.push_str(" @@");
        let end: i64 = ends[h as usize];
        while i < end {
            out.push_str("\n");
            out = append(out, &lines[i as usize]);
            i = i + 1;
        }
        h = h + 1;
    }
    return out;
}

// Flat pairs: path, write label, plus text, edit label, all matches, minus text,
// separator, edit number, notebook label, cell id, JSON, default notebook label (0..11).
fn part(items: Vec<i64>, code: i64, index: i64) -> Vec<i64> {
    let mut out: Vec<i64> = items;
    out.push(code);
    out.push(index);
    return out;
}
pub fn proposed_parts(tool: &str, replace: &[i64], mode: bool, cell: bool) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    out = part(out, 0, 0);
    if tool == "Write" {
        out = part(out, 1, 0);
        return part(out, 2, 0);
    }
    if tool == "Edit" {
        out = part(out, 3, 0);
        if replace.len() as i64 > 0 && replace[0 as usize] == 1 { out = part(out, 4, 0); }
        out = part(out, 5, 0);
        return part(out, 2, 0);
    }
    if tool == "MultiEdit" {
        let mut i: i64 = 0;
        while i < replace.len() as i64 {
            if i > 0 { out = part(out, 6, i); }
            out = part(out, 7, i);
            if replace[i as usize] == 1 { out = part(out, 4, i); }
            out = part(out, 5, i);
            out = part(out, 2, i);
            i = i + 1;
        }
        return out;
    }
    if tool == "NotebookEdit" {
        if mode { out = part(out, 8, 0); }
        else { out = part(out, 11, 0); }
        if cell { out = part(out, 9, 0); }
        return part(out, 2, 0);
    }
    return part(out, 10, 0);
}

// Status: 0 no event, 1 failed, 2 unknown, 3 empty, 4 ok.
pub fn web_status(search: bool, failed: bool, has_url: bool, has_results: bool, nonempty: bool, has_code: bool, code_is_error: bool) -> i64 {
    if !search && !has_url { return 0; }
    if failed { return 1; }
    if search {
        if !has_results { return 2; }
        if !nonempty { return 3; }
    } else {
        if !has_code { return 2; }
        if code_is_error { return 1; }
    }
    return 4;
}
pub fn keep_final_url(failed: bool, url: &str, final_url: &str) -> bool {
    return !failed && size(url) > 0 && size(final_url) > 0 && url != final_url;
}
pub fn keep_web_code(failed: bool, has_url: bool, has_code: bool) -> bool {
    return !failed && has_url && has_code;
}
// Empty range signals the caller to use the localized fallback.
pub fn web_error_range(s: &str) -> Vec<i64> {
    let mut lo: i64 = 0;
    if size(s) >= 6 && byte(s, 0) == 69 && byte(s, 1) == 114 && byte(s, 2) == 114
        && byte(s, 3) == 111 && byte(s, 4) == 114 && byte(s, 5) == 58 {
        lo = trim_start(s, 6, size(s));
    }
    let mut out: Vec<i64> = Vec::new();
    out.push(lo);
    out.push(prefix_end(s, lo, size(s), error_limit()));
    return out;
}
pub fn web_code_error(code: &str, label: &str) -> String {
    let mut out: String = String::new();
    out.push_str(code);
    if size(label) > 0 {
        out.push_str(" ");
        let cap: i64 = error_limit() - size(&out);
        let end: i64 = prefix_end(label, 0, size(label), cap);
        out.push_str(view(label, 0, end));
    }
    return out;
}

// 0 ignore, 1 accept, 2 emit drop and remember, 3 emit drop only.
pub fn put_code(closed: bool, known: bool, dropped: bool, size: i64, dropped_size: i64) -> i64 {
    if closed { return 0; }
    if known { return 1; }
    if dropped { return 0; }
    if size < 200 { return 1; }
    if dropped_size < 10000 { return 2; }
    return 3;
}
pub fn keep_prior(prior: bool, current: bool) -> bool {
    return prior && !current;
}
pub fn todo_done(statuses: &Vec<String>) -> i64 {
    let mut i: i64 = 0;
    let mut done: i64 = 0;
    while i < statuses.len() as i64 {
        let status: &str = &statuses[i as usize];
        if size(status) == 9 && byte(status, 0) == 99 && byte(status, 1) == 111 && byte(status, 2) == 109 && byte(status, 3) == 112 && byte(status, 4) == 108 && byte(status, 5) == 101 && byte(status, 6) == 116 && byte(status, 7) == 101 && byte(status, 8) == 100 { done = done + 1; }
        i = i + 1;
    }
    return done;
}
pub fn todo_detail(statuses: &Vec<String>, contents: &Vec<String>) -> String {
    let mut out: String = String::new();
    let mut i: i64 = 0;
    while i < statuses.len() as i64 {
        if i > 0 { out.push_str("\n"); }
        let status: &str = &statuses[i as usize];
        if status == "completed" { out.push_str("[x] "); }
        else if status == "in_progress" { out.push_str("[>] "); }
        else { out.push_str("[ ] "); }
        out = append(out, &contents[i as usize]);
        i = i + 1;
    }
    return out;
}
