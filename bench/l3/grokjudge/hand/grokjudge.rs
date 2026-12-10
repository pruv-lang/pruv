// Hand implementation of the LMAP-NH decision kernel (Lair dc75b4738).

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode { Research, Generate, Write, Check }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool { ReadFile, ListDir, Grep, WebSearch, WebFetch, Write, SearchReplace, RunTerminalCommand }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Guard { App, EngineRule, Open }

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Boundary { pub read_files: Guard, pub read_shell: Guard, pub write_files: Guard, pub write_shell: Guard, pub shell: Guard, pub network_shell: Guard, pub network_web: Guard }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind { Read, Search, List, Command, Web, Edit, Other }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TargetField { Command, FilePath, Path, Pattern, Url, Query }

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Target { pub field: TargetField, pub end: usize }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Raw { Missing, NonText, Text(bool) }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WriteField { FilePath, Path }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Verdict { Allow, TextOnly, Unavailable, TooLong, NeedPath, Outside, CheckRead, CheckWrite }

pub fn tool_of(tool: &str) -> Option<Tool> {
    if tool == "read_file" { return Some(Tool::ReadFile); }
    if tool == "list_dir" { return Some(Tool::ListDir); }
    if tool == "grep" { return Some(Tool::Grep); }
    if tool == "web_search" { return Some(Tool::WebSearch); }
    if tool == "web_fetch" { return Some(Tool::WebFetch); }
    if tool == "write" { return Some(Tool::Write); }
    if tool == "search_replace" { return Some(Tool::SearchReplace); }
    if tool == "run_terminal_command" { return Some(Tool::RunTerminalCommand); }
    return None;
}

pub fn max_command() -> usize {
    return 65536;
}

pub fn max_failures() -> usize {
    return 20;
}

pub fn max_failure_text() -> usize {
    return 300;
}

pub fn acp_target_max() -> usize {
    return 500;
}

pub fn boundary(mode: Mode, web: bool) -> Boundary {
    match mode {
        Mode::Research => {
            let mut page: Guard = Guard::EngineRule;
            if web { page = Guard::Open; }
            return Boundary { read_files: Guard::App, read_shell: Guard::EngineRule, write_files: Guard::EngineRule, write_shell: Guard::EngineRule, shell: Guard::EngineRule, network_shell: Guard::EngineRule, network_web: page };
        }
        Mode::Check => {
            return Boundary { read_files: Guard::App, read_shell: Guard::Open, write_files: Guard::EngineRule, write_shell: Guard::App, shell: Guard::App, network_shell: Guard::App, network_web: Guard::EngineRule };
        }
        Mode::Write => {
            return Boundary { read_files: Guard::App, read_shell: Guard::EngineRule, write_files: Guard::App, write_shell: Guard::EngineRule, shell: Guard::EngineRule, network_shell: Guard::EngineRule, network_web: Guard::EngineRule };
        }
        Mode::Generate => {
            return Boundary { read_files: Guard::App, read_shell: Guard::App, write_files: Guard::App, write_shell: Guard::App, shell: Guard::App, network_shell: Guard::App, network_web: Guard::App };
        }
    }
}

pub fn activity_kind(kind: &str) -> Kind {
    if kind == "read" { return Kind::Read; }
    if kind == "search" { return Kind::Search; }
    if kind == "execute" { return Kind::Command; }
    if kind == "fetch" { return Kind::Web; }
    if kind == "edit" { return Kind::Edit; }
    if kind == "delete" { return Kind::Edit; }
    if kind == "move" { return Kind::Edit; }
    return Kind::Other;
}

fn kept_end(text: &str) -> usize {
    let limit: usize = acp_target_max();
    let bytes: &[u8] = text.as_bytes();
    // Each code point uses at least as many UTF-8 bytes as UTF-16 units.
    if bytes.len() <= limit { return bytes.len(); }
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < bytes.len() {
        let byte: u8 = bytes[i];
        if byte < 128 || byte >= 192 {
            units += 1;
            if byte >= 240 { units += 1; }
            if units > limit { return i; }
        }
        i += 1;
    }
    return i;
}

pub fn acp_target(command: &str, file_path: &str, path: &str, pattern: &str, url: &str, query: &str) -> Option<Target> {
    if command.len() > 0 { return Some(Target { field: TargetField::Command, end: kept_end(command) }); }
    if file_path.len() > 0 { return Some(Target { field: TargetField::FilePath, end: kept_end(file_path) }); }
    if path.len() > 0 { return Some(Target { field: TargetField::Path, end: kept_end(path) }); }
    if pattern.len() > 0 { return Some(Target { field: TargetField::Pattern, end: kept_end(pattern) }); }
    if url.len() > 0 { return Some(Target { field: TargetField::Url, end: kept_end(url) }); }
    if query.len() > 0 { return Some(Target { field: TargetField::Query, end: kept_end(query) }); }
    return None;
}

pub fn unverifiable(path: &str) -> bool {
    let bytes: &[u8] = path.as_bytes();
    if bytes.len() > 0 && bytes[0] == 126 { return true; }
    let mut i: usize = 0;
    while i < bytes.len() {
        let byte: u8 = bytes[i];
        if byte == 36 || byte == 37 { return true; }
        i += 1;
    }
    return false;
}

pub fn write_field(file_path: Raw, path: Raw) -> Option<WriteField> {
    match file_path {
        Raw::Missing => {}
        _ => { return Some(WriteField::FilePath); }
    }
    match path {
        Raw::Missing => {}
        _ => { return Some(WriteField::Path); }
    }
    return None;
}

pub fn judge(mode: Mode, tool: Option<Tool>, shell_approval: bool, web_on: bool, truncated: bool, raw: Raw) -> Verdict {
    if mode == Mode::Generate { return Verdict::TextOnly; }
    match tool {
        None => { return Verdict::Unavailable; }
        Some(t) => {
            if mode == Mode::Write && (t == Tool::Write || t == Tool::SearchReplace) {
                if truncated { return Verdict::TooLong; }
                match raw {
                    Raw::Missing => { return Verdict::NeedPath; }
                    Raw::NonText => { return Verdict::Outside; }
                    Raw::Text(_) => { return Verdict::CheckWrite; }
                }
            }
            if shell_approval && t == Tool::RunTerminalCommand { return Verdict::Unavailable; }
            if t == Tool::WebSearch || t == Tool::WebFetch {
                if web_on { return Verdict::Allow; }
                return Verdict::Unavailable;
            }
            if t != Tool::ReadFile && t != Tool::ListDir && t != Tool::Grep { return Verdict::Unavailable; }
            if truncated { return Verdict::TooLong; }
            match raw {
                Raw::Missing => {
                    if t == Tool::Grep { return Verdict::Allow; }
                    return Verdict::NeedPath;
                }
                Raw::NonText => { return Verdict::Outside; }
                Raw::Text(bad) => {
                    if bad { return Verdict::Outside; }
                    return Verdict::CheckRead;
                }
            }
        }
    }
}
