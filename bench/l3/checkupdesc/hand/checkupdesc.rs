#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Problem { Fine, Unreadable, Sensitive }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileProblem { Fine, Broken, TooLarge }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict { Used, Only, Shadowed, Unknown, Unread }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope { Project, User }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DescKind { Broken, TooLarge, Default, Shadowed, Unknown, Unread, User, InFolder, Above, Project }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine { Claude, Codex, Grok, Opencode, Qwen }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    ClaudeUser, ClaudeProject, CodexUser, CursorUser, CursorProject, WindsurfUser, DevinUser, DevinProject,
    GeminiUser, GeminiProject, CopilotUser, CopilotProject, VscodeUser, VscodeProject, ClineUser, RooUser,
    RooProject, ClaudeDesktop, OpencodeUser, OpencodeProject, QwenUser, QwenProject, KiroUser, KiroProject,
    AgyUser, AgyProject,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OtherDesc { Quiet, ProblemUnreadable, ProblemSensitive, Own, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OtherTag { Unknown, Imported, Info }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExtKind { Skill, Command, Agent, Hook }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExtForm { Plain, Count, CountMore }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExtVerdict { Used, Only, Off, Unknown, Unread }
/// What a file engine row says about the file: reads, default, shadowed, unknown, unread.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileState { Reads, Default, Shadowed, Unknown, Unread }
/// What an extension row says about the location: reads, off, unknown, unread.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExtState { Reads, Off, Unknown, Unread }
/// Why an extension engine row says what it says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why { Trust, AppHome, Legacy, Settings, Parent, AppOff }
/// One description sentence of an extension row; the engines it names are in `Part::engines`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PartKind {
    Unreadable, Sensitive, HookNoMove, HookRuns, HookOff, SkillDefaultAccount, Why(Why), ExtraAccounts, SkillRegister,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FileDesc { pub kind: DescKind, pub extra: bool, pub link: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OtherRow {
    pub all: bool, pub more: u32, pub desc: OtherDesc, pub imported_part: bool, pub remote: bool, pub button: bool,
    pub tag: OtherTag, pub kind_count: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ExtText { pub name: ExtKind, pub form: ExtForm, pub n: u32 }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Part { pub kind: PartKind, pub engines: Vec<usize> }

/// Text built past this many bytes stops growing (the host's words are a few bytes).
const CAP: usize = 1 << 30;

pub fn join_text(parts: &[String]) -> String {
    let mut size = 0usize;
    let mut first = true;
    for part in parts {
        let sep = if first { 0 } else { 1 };
        if !part.is_empty() && size + sep + part.len() <= CAP {
            size += sep + part.len();
            first = false;
        }
    }
    let mut out = String::with_capacity(size);
    first = true;
    for part in parts {
        let sep = if first { 0 } else { 1 };
        if !part.is_empty() && out.len() + sep + part.len() <= CAP {
            if !first { out.push(' '); }
            out.push_str(part);
            first = false;
        }
    }
    out
}

pub fn file_desc(problem: FileProblem, verdict: Verdict, scope: Scope, in_folder: bool, above: bool, link: bool,
                 states: &[FileState], extra: &[bool]) -> FileDesc {
    let mut defaulted = false;
    let mut extra_reads = false;
    let mut i = 0usize;
    while i < states.len() {
        if states[i] == FileState::Default { defaulted = true; }
        if (states[i] == FileState::Reads || states[i] == FileState::Default) && extra[i] { extra_reads = true; }
        i += 1;
    }
    let linked = link && problem != FileProblem::Broken;
    let make = |kind, extra| FileDesc { kind, extra, link: linked };
    if problem == FileProblem::Broken { return FileDesc { kind: DescKind::Broken, extra: false, link: false }; }
    if problem == FileProblem::TooLarge { return make(DescKind::TooLarge, false); }
    if defaulted { return make(DescKind::Default, false); }
    if verdict == Verdict::Shadowed { return make(DescKind::Shadowed, false); }
    if verdict == Verdict::Unknown { return make(DescKind::Unknown, false); }
    if verdict == Verdict::Unread { return make(DescKind::Unread, false); }
    if scope == Scope::User { return make(DescKind::User, extra_reads); }
    if in_folder { return make(DescKind::InFolder, false); }
    if above { return make(DescKind::Above, false); }
    make(DescKind::Project, false)
}

pub fn engine_first(engine: Engine, kind: Source) -> bool {
    if engine == Engine::Claude { return kind == Source::ClaudeUser || kind == Source::ClaudeProject; }
    if engine == Engine::Codex { return kind == Source::CodexUser; }
    false
}

pub fn file_first(want: Source, want_path: &str, kind: Source, path: &str) -> bool {
    kind == want && path == want_path
}

pub fn other_row(problem: Problem, source: Source, count: u32, imported: u32, names_len: u32, locked: bool) -> OtherRow {
    let failed = problem != Problem::Fine;
    let all = !failed && count > 0 && imported >= count;
    let mut more = 0u32;
    if !failed && count > names_len { more = count - names_len; }
    let own = source == Source::OpencodeUser || source == Source::OpencodeProject;
    let mut desc = OtherDesc::Quiet;
    if problem == Problem::Unreadable { desc = OtherDesc::ProblemUnreadable; }
    else if problem == Problem::Sensitive { desc = OtherDesc::ProblemSensitive; }
    else if !all && own { desc = OtherDesc::Own; }
    else if !all { desc = OtherDesc::Other; }
    let mut tag = OtherTag::Info;
    if failed { tag = OtherTag::Unknown; }
    else if all { tag = OtherTag::Imported; }
    OtherRow {
        all, more, desc, imported_part: !failed && imported > 0, remote: !failed && locked && !all,
        button: !locked && !failed && !all, tag, kind_count: !failed,
    }
}

pub fn ext_kind(kind: ExtKind, problem: Problem, count_more: bool, count: u32) -> ExtText {
    if problem != Problem::Fine { return ExtText { name: kind, form: ExtForm::Plain, n: 0 }; }
    if count_more { return ExtText { name: kind, form: ExtForm::CountMore, n: count }; }
    ExtText { name: kind, form: ExtForm::Count, n: count }
}

pub fn ext_more(kind: ExtKind, count: u32, names_len: u32) -> u32 {
    if kind != ExtKind::Hook && count > names_len { return count - names_len; }
    0
}

pub fn ext_names(names: &[String], more_text: &str) -> String {
    if names.is_empty() { return String::new(); }
    let mut size = 0usize;
    let mut any = false;
    for name in names {
        let sep = if any { 2 } else { 0 };
        if size + sep + name.len() <= CAP { size += sep + name.len(); any = true; }
    }
    let mut out = String::with_capacity(size + more_text.len() + 1);
    any = false;
    for name in names {
        let sep = if any { 2 } else { 0 };
        if out.len() + sep + name.len() <= CAP {
            if any { out.push_str(", "); }
            out.push_str(name);
            any = true;
        }
    }
    if !more_text.is_empty() {
        if !out.is_empty() { out.push(' '); }
        out.push_str(more_text);
    }
    out
}

const WHYS: [Why; 6] = [Why::Trust, Why::AppHome, Why::Legacy, Why::Settings, Why::Parent, Why::AppOff];

pub fn ext_desc(kind: ExtKind, scope: Scope, problem: Problem, verdict: ExtVerdict, states: &[ExtState],
                why: &[Option<Why>], extra: bool, register: bool) -> Vec<Part> {
    let flag = |kind| Part { kind, engines: Vec::new() };
    let readers: Vec<usize> = (0..states.len()).filter(|&i| states[i] == ExtState::Reads).collect();
    let mut out: Vec<Part> = Vec::with_capacity(12);
    if problem == Problem::Unreadable { out.push(flag(PartKind::Unreadable)); }
    if problem == Problem::Sensitive { out.push(flag(PartKind::Sensitive)); }
    if kind == ExtKind::Hook {
        out.push(flag(PartKind::HookNoMove));
        if !readers.is_empty() { out.push(Part { kind: PartKind::HookRuns, engines: readers }); }
        if verdict == ExtVerdict::Off { out.push(flag(PartKind::HookOff)); }
    } else if kind == ExtKind::Skill && scope == Scope::User && !readers.is_empty() {
        out.push(flag(PartKind::SkillDefaultAccount));
    }
    for w in WHYS {
        let named: Vec<usize> = (0..why.len()).filter(|&i| why[i] == Some(w)).collect();
        if !named.is_empty() { out.push(Part { kind: PartKind::Why(w), engines: named }); }
    }
    if extra { out.push(flag(PartKind::ExtraAccounts)); }
    if register { out.push(flag(PartKind::SkillRegister)); }
    out
}
