fn space_len(b: &[u8], k: usize) -> usize {
    let n = b.len();
    let c = b[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 194 && k + 1 < n && b[k + 1] == 160 {
        return 2;
    }
    if k + 2 >= n {
        return 0;
    }
    let (c1, c2) = (b[k + 1], b[k + 2]);
    if c == 225 && c1 == 154 && c2 == 128 {
        return 3;
    }
    if c == 226 && c1 == 128 && (c2 <= 138 || c2 == 168 || c2 == 169 || c2 == 175) && c2 >= 128 {
        return 3;
    }
    if c == 226 && c1 == 129 && c2 == 159 {
        return 3;
    }
    if c == 227 && c1 == 128 && c2 == 128 {
        return 3;
    }
    if c == 239 && c1 == 187 && c2 == 191 {
        return 3;
    }
    0
}


pub fn failure_code(kind: &str) -> i64 {
    if kind == "usage-limit" { return 1; }
    if kind == "context-window" { return 2; }
    if kind == "retry-later" { return 3; }
    if kind == "auth" { return 4; }
    if kind == "policy" { return 5; }
    if kind == "sandbox" { return 6; }
    7
}

pub fn auth_place_code(has_accounts: bool) -> i64 {
    if has_accounts { return 1; }
    0
}

fn plan_prefix(b: &[u8], start: usize) -> bool {
    b.len() - start >= 4 && b[start] == 91 && (b[start + 1] == 32 || b[start + 1] == 62)
        && b[start + 2] == 93
}

pub fn plan_line_open(line: &str) -> bool {
    let b = line.as_bytes();
    plan_prefix(b, 0) && space_len(b, 3) > 0
}

struct Range { first: usize, last: usize }

// Scan the line after its marker for the first and last non-whitespace bytes.
fn trim_range(b: &[u8], start: usize, end: usize) -> Range {
    let mut first = end;
    let mut last = end;
    let mut i = start;
    while i < end {
        let width = space_len(b, i);
        if width == 0 || width > end - i {
            if first == end { first = i; }
            last = i + 1;
            i += 1;
        } else {
            i += width;
        }
    }
    Range { first, last }
}

fn line_range(b: &[u8], start: usize, end: usize) -> Range {
    if end - start >= 4 && plan_prefix(b, start) {
        let width = space_len(b, start + 3);
        if width > 0 && width <= end - (start + 3) {
            return trim_range(b, start + 3 + width, end);
        }
    }
    Range { first: end, last: end }
}

pub fn unfinished_ranges(detail: &str) -> Vec<i64> {
    let b = detail.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut end = 0;
    while end <= b.len() {
        if end == b.len() || b[end] == 10 {
            let range = line_range(b, start, end);
            if range.first < range.last {
                out.push(range.first as i64);
                out.push(range.last as i64);
            }
            if end == b.len() { return out; }
            start = end + 1;
        }
        end += 1;
    }
    out
}

pub fn command_class(declined: bool, has_action: bool) -> i64 {
    if declined { return 0; }
    if has_action { return 2; }
    1
}

pub struct CommandCounts {
    pub total: i64,
    pub ran: i64,
    pub looked: i64,
    pub declined: i64,
}

pub fn command_counts(is_command: &[bool], declined: &[bool], has_action: &[bool]) -> CommandCounts {
    assert_eq!(is_command.len(), declined.len());
    assert_eq!(is_command.len(), has_action.len());
    let (mut total, mut ran, mut looked, mut refused) = (0, 0, 0, 0);
    let mut i = 0;
    while i < is_command.len() {
        if is_command[i] {
            total += 1;
            let class = command_class(declined[i], has_action[i]);
            if class == 0 { refused += 1; }
            else if class == 1 { ran += 1; }
            else { looked += 1; }
        }
        i += 1;
    }
    CommandCounts { total, ran, looked, declined: refused }
}

pub fn changed_source(has_checkpoint: bool, n_changes: i64) -> i64 {
    if has_checkpoint { return 0; }
    if n_changes > 0 { return 1; }
    2
}

pub fn file_counted(source: i64, has_added: bool, has_removed: bool) -> bool {
    source == 1 || (source == 0 && has_added && has_removed)
}

pub fn outside_indices(base: &[String], result_paths: &[String], is_changed: &[bool]) -> Vec<i64> {
    assert_eq!(result_paths.len(), is_changed.len());
    let mut have = std::collections::HashSet::<&str>::new();
    let mut i = 0;
    while i < base.len() {
        have.insert(base[i].as_str());
        i += 1;
    }
    let mut out = Vec::new();
    i = 0;
    while i < result_paths.len() {
        if is_changed[i] && !have.contains(result_paths[i].as_str()) {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

fn path_separator(byte: u8) -> bool {
    byte == 47 || byte == 92
}

pub fn relative_start(path: &str, root: &str) -> i64 {
    let p = path.as_bytes();
    let r = root.as_bytes();
    let mut n = r.len();
    while n > 0 && path_separator(r[n - 1]) { n -= 1; }
    if n >= p.len() || !path_separator(p[n]) { return 0; }
    let mut i = 0;
    while i < n {
        if p[i] != r[i] { return 0; }
        i += 1;
    }
    (n + 1) as i64
}

pub fn exit_code_label(has: bool, code: i64) -> i64 {
    if !has { return 0; }
    if code == 2 { return 1; }
    if code == 126 { return 2; }
    if code == 127 { return 3; }
    if code == 130 { return 4; }
    if code == 137 { return 5; }
    if code == 143 { return 6; }
    7
}

pub fn plan_is_long(text: &str) -> bool {
    let b = text.as_bytes();
    let (mut i, mut units, mut lines) = (0, 0, 0);
    while i < b.len() {
        let c = b[i];
        if c < 128 || c >= 192 { units += 1; }
        if c >= 240 { units += 1; }
        if c == 10 { lines += 1; }
        if units > 700 || lines >= 14 { return true; }
        i += 1;
    }
    false
}
