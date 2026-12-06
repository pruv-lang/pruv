pub fn safe_count(valid: bool, value: i64) -> i64 {
    if valid && (0..=9_007_199_254_740_991).contains(&value) { value } else { 0 }
}

pub fn activity_kind(tool: &str) -> i64 {
    match tool {
        "Read" => 1,
        "Grep" => 2,
        "Glob" => 3,
        "Bash" | "PowerShell" => 4,
        "WebSearch" | "WebFetch" => 5,
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => 6,
        _ => 0,
    }
}

fn run_start(s: &str, mut i: usize, separator: bool) -> usize {
    while i > 0 {
        let c = s.as_bytes()[i - 1];
        if (c == b'/' || c == b'\\') != separator {
            break;
        }
        i -= 1;
    }
    i
}

fn clip(s: &str, cap: usize, line: bool) -> (usize, usize) {
    let mut i = 0;
    let mut units = 0;
    while i < s.len() {
        let c = s.as_bytes()[i];
        if c < 128 || c >= 192 {
            let width = if c >= 240 { 2 } else { 1 };
            if (line && c == b'\n') || units + width > cap {
                break;
            }
            units += width;
        }
        i += 1;
    }
    (i, units)
}

pub fn tool_title(tool: &str, target: &str) -> String {
    let mut out = String::from(tool);
    if matches!(tool, "Read" | "Edit" | "Write") {
        let end = run_start(target, target.len(), true);
        let start = run_start(target, end, false);
        let previous_end = run_start(target, start, true);
        let previous = run_start(target, previous_end, false);
        if start < end {
            out.push(' ');
            if previous < previous_end {
                out.push_str(&target[previous..previous_end]);
                out.push('/');
            }
            out.push_str(&target[start..end]);
        }
    } else {
        let mut end = 0;
        if matches!(tool, "Grep" | "Glob") {
            end = clip(target, 60, false).0;
        } else if matches!(tool, "Bash" | "PowerShell") {
            end = clip(target, 120, true).0;
        }
        if end > 0 {
            out.push(' ');
            out.push_str(&target[..end]);
        }
    }
    out
}

pub fn same_or_ancestor(dir: &str, path: &str) -> bool {
    if dir == path || dir == "/" { return true; }
    if dir.len() >= path.len() || path.as_bytes()[dir.len()] != b'/' { return false; }
    let mut i = 0;
    while i < dir.len() {
        if dir.as_bytes()[i] != path.as_bytes()[i] { return false; }
        i += 1;
    }
    true
}

pub fn relative_to(dir: &str, path: &str) -> i64 {
    if dir == path || !same_or_ancestor(dir, path) { return 0; }
    let start = if dir == "/" { 1 } else { dir.len() + 1 };
    let b = path.as_bytes();
    if start >= b.len() || (start + 1 < b.len() && b[start] == b'.' && b[start + 1] == b'.')
        || !path.is_char_boundary(start) {
        return 0;
    }
    start as i64
}

pub fn activity_target(dir: &str, file: &str, pattern: &str, location: &str, fallback: &str) -> String {
    if !file.is_empty() {
        let path = &file[relative_to(dir, file) as usize..];
        return path[..clip(path, 500, false).0].into();
    }
    if pattern.is_empty() {
        return fallback[..clip(fallback, 500, false).0].into();
    }
    let (end, units) = clip(pattern, 500, false);
    let mut out = String::from(&pattern[..end]);
    if end == pattern.len() && units < 500 && !location.is_empty() {
        let path = &location[relative_to(dir, location) as usize..];
        out.push(' ');
        out.push_str(&path[..clip(path, 499 - units, false).0]);
    }
    out
}

#[inline(always)]
fn push_part(out: &mut String, w: &str) { out.push_str(w); }

pub fn result_text_join(direct: bool, value: &str, parts: &[String]) -> Option<String> {
    if direct { return Some(value.into()); }
    if parts.is_empty() { return None; }
    let mut out = String::new();
    let mut i = 0;
    while i < parts.len() {
        if i > 0 { out.push('\n'); }
        push_part(&mut out, &parts[i]);
        i += 1;
    }
    Some(out)
}

fn edit_tool(tool: &str) -> i64 {
    match tool {
        "Edit" => 1, "Write" => 2, "MultiEdit" => 3, "NotebookEdit" => 4, _ => 0,
    }
}

fn edit_key(code: i64, key: &str) -> bool {
    match code {
        1 => matches!(key, "file_path" | "old_string" | "new_string" | "replace_all"),
        2 => matches!(key, "file_path" | "content"),
        3 => matches!(key, "file_path" | "edits"),
        _ => matches!(key, "notebook_path" | "new_source" | "cell_id" | "cell_type" | "edit_mode" | "cell_number"),
    }
}

pub fn edit_paths_ok(tool: &str, keys: &[String], path: &str) -> i64 {
    let code = edit_tool(tool);
    if code == 0 { return 0; }
    let mut i = 0;
    while i < keys.len() {
        if !edit_key(code, &keys[i]) { return 1; }
        i += 1;
    }
    if path.is_empty() { 2 } else { 3 }
}

pub fn path_dirs(path: &str, win: bool) -> Vec<i64> {
    let separator = if win { b';' } else { b':' };
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < path.len() {
        if path.as_bytes()[i] == separator {
            if start < i {
                out.push(start as i64);
                out.push(i as i64);
            }
            start = i + 1;
        }
        i += 1;
    }
    if start < i {
        out.push(start as i64);
        out.push(i as i64);
    }
    out
}

pub fn sandbox_available(platform: i64, bwrap: bool, socat: bool) -> bool {
    platform == 1 || (platform == 2 && bwrap && socat)
}

pub fn worker_boundary(mode: i64, shell: bool, sandboxed: bool, channel: bool, web: bool, scoped: bool) -> i64 {
    if mode == 1 { return 8836; }
    if mode == 2 { return 32; }
    if mode == 3 { return 0; }
    let read_shell = if shell { 1 } else { 0 };
    let shell_means = if shell && sandboxed { 3 } else { 0 };
    let extra = if shell && channel { 2 } else { 0 };
    let web_means = if !web { 0 } else if scoped { 2 } else { 1 };
    read_shell * 4 + shell_means * (64 + 256 + 4096) + extra * 1024 + web_means * 16384
}

pub fn worker_prompt(mode: i64, before: &str, between: &str, after: &str, answer: &str, task: &str) -> String {
    let mut out = String::with_capacity(before.len() + between.len() + after.len() + answer.len() + task.len() + 2);
    out.push_str(before);
    if mode != 2 {
        out.push_str(task);
        out.push_str(between);
    }
    if !answer.is_empty() {
        out.push_str(answer);
        out.push_str("\n\n");
    }
    if mode == 2 {
        out.push_str(between);
        out.push_str(task);
    }
    out.push_str(after);
    out
}
