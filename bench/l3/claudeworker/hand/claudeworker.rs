pub fn safe_count(valid: bool, value: i64) -> i64 {
    if valid && (0..=9_007_199_254_740_991).contains(&value) { value } else { 0 }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActivityKind {
    Other,
    Read,
    Search,
    List,
    Command,
    Web,
    Edit,
}

pub fn activity_kind(tool: &str) -> ActivityKind {
    match tool {
        "Read" => ActivityKind::Read,
        "Grep" => ActivityKind::Search,
        "Glob" => ActivityKind::List,
        "Bash" | "PowerShell" => ActivityKind::Command,
        "WebSearch" | "WebFetch" => ActivityKind::Web,
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => ActivityKind::Edit,
        _ => ActivityKind::Other,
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

struct Clip {
    end: usize,
    units: usize,
}

fn clip(s: &str, cap: usize, line: bool) -> Clip {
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
    Clip { end: i, units }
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
            end = clip(target, 60, false).end;
        } else if matches!(tool, "Bash" | "PowerShell") {
            end = clip(target, 120, true).end;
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

pub fn relative_to(dir: &str, path: &str) -> Option<usize> {
    if dir == path || !same_or_ancestor(dir, path) {
        return None;
    }
    let start = if dir == "/" { 1 } else { dir.len() + 1 };
    let relative = path.get(start..)?;
    if relative.is_empty() || relative.starts_with("..") {
        return None;
    }
    Some(start)
}

pub fn activity_target(dir: &str, file: &str, pattern: &str, location: &str, fallback: &str) -> Option<String> {
    if !file.is_empty() {
        let path = &file[relative_to(dir, file).unwrap_or(0)..];
        return Some(path[..clip(path, 500, false).end].into());
    }
    if pattern.is_empty() {
        return (!fallback.is_empty()).then(|| fallback[..clip(fallback, 500, false).end].into());
    }
    let cut = clip(pattern, 500, false);
    let mut out = String::from(&pattern[..cut.end]);
    if cut.end == pattern.len() && cut.units < 500 && !location.is_empty() {
        let path = &location[relative_to(dir, location).unwrap_or(0)..];
        out.push(' ');
        out.push_str(&path[..clip(path, 499 - cut.units, false).end]);
    }
    Some(out)
}

#[inline(always)]
fn push_part(out: &mut String, w: &str) {
    out.push_str(w);
}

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EditTool {
    Edit,
    Write,
    MultiEdit,
    NotebookEdit,
}

fn edit_tool(tool: &str) -> Option<EditTool> {
    match tool {
        "Edit" => Some(EditTool::Edit),
        "Write" => Some(EditTool::Write),
        "MultiEdit" => Some(EditTool::MultiEdit),
        "NotebookEdit" => Some(EditTool::NotebookEdit),
        _ => None,
    }
}

fn edit_key(tool: EditTool, key: &str) -> bool {
    match tool {
        EditTool::Edit => matches!(key, "file_path" | "old_string" | "new_string" | "replace_all"),
        EditTool::Write => matches!(key, "file_path" | "content"),
        EditTool::MultiEdit => matches!(key, "file_path" | "edits"),
        EditTool::NotebookEdit => matches!(key, "notebook_path" | "new_source" | "cell_id" | "cell_type" | "edit_mode" | "cell_number"),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EditPathStatus {
    UnknownTool,
    UnknownKey,
    InvalidPath,
    Allowed,
}

pub fn edit_paths_ok(tool: &str, keys: &[String], path: &str) -> EditPathStatus {
    let Some(edit) = edit_tool(tool) else {
        return EditPathStatus::UnknownTool;
    };
    for key in keys {
        if !edit_key(edit, key) {
            return EditPathStatus::UnknownKey;
        }
    }
    if path.is_empty() {
        EditPathStatus::InvalidPath
    } else {
        EditPathStatus::Allowed
    }
}

pub fn path_dirs(path: &str, win: bool) -> Vec<&str> {
    let separator = if win { ';' } else { ':' };
    path.split(separator).filter(|dir| !dir.is_empty()).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Platform {
    Other,
    Darwin,
    Linux,
}

pub fn sandbox_available(platform: Platform, bwrap: bool, socat: bool) -> bool {
    platform == Platform::Darwin || (platform == Platform::Linux && bwrap && socat)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Research,
    Check,
    Write,
    Generate,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Means {
    EngineRule,
    Denied,
    App,
    Os,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WorkerBoundary {
    pub read_files: Means,
    pub read_shell: Means,
    pub write_files: Means,
    pub write_shell: Means,
    pub shell: Means,
    pub extra_shell: Option<Means>,
    pub network_shell: Means,
    pub network_web: Means,
}

pub fn worker_boundary(mode: Mode, shell: bool, sandboxed: bool, channel: bool, web: bool, scoped: bool) -> WorkerBoundary {
    use Means::{App, EngineRule, Os};

    let baseline = WorkerBoundary {
        read_files: EngineRule,
        read_shell: EngineRule,
        write_files: EngineRule,
        write_shell: EngineRule,
        shell: EngineRule,
        extra_shell: None,
        network_shell: EngineRule,
        network_web: EngineRule,
    };
    match mode {
        Mode::Check => WorkerBoundary {
            read_shell: Means::Denied,
            write_shell: App,
            shell: App,
            network_shell: App,
            ..baseline
        },
        Mode::Write => WorkerBoundary {
            write_files: App,
            ..baseline
        },
        Mode::Generate => baseline,
        Mode::Research => {
            let shell_means = if shell && sandboxed { Os } else { EngineRule };
            let network_web = match (web, scoped) {
                (false, _) => EngineRule,
                (true, true) => App,
                (true, false) => Means::Denied,
            };
            WorkerBoundary {
                read_shell: if shell { Means::Denied } else { EngineRule },
                write_shell: shell_means,
                shell: shell_means,
                extra_shell: (shell && channel).then_some(App),
                network_shell: shell_means,
                network_web,
                ..baseline
            }
        }
    }
}

pub fn worker_prompt(mode: Mode, before: &str, between: &str, after: &str, answer: &str, task: &str) -> String {
    let mut out = String::with_capacity(before.len() + between.len() + after.len() + answer.len() + task.len() + 2);
    out.push_str(before);
    if mode != Mode::Write {
        out.push_str(task);
        out.push_str(between);
    }
    if !answer.is_empty() {
        out.push_str(answer);
        out.push_str("\n\n");
    }
    if mode == Mode::Write {
        out.push_str(between);
        out.push_str(task);
    }
    out.push_str(after);
    out
}
