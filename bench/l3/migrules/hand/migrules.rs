#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CandKind { Tool, Link, Copy, Move, UserMove, UserCopy }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine { Claude, Codex, Unset }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleTool { Cursor, Windsurf, Devin, Gemini, Copilot, Aider, Cline, Roo, Unset }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section { Bridge, Cond, Tool, User }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { Create, Append, LinkCreate, LinkAppend, ReplaceLink, Strip, Unset }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionText { Create, Append, AppendPlain, LinkCreate, LinkAppend, ReplaceLink, Strip, Unset }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applied { Created, Inserted, Updated, Removed, Same, Drift, Skipped, Unset }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunText { Running, Count, Ready }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleCode { TooLarge, NotUtf8, Unreadable, Sensitive, TargetBroken, TargetOutside, TargetOtherTool, TargetUnwritable, TargetTooLarge, Marker, CommonTooLarge, Off, RuleStale, CommonNotApplied, WriteFailed, Conflict }

pub struct Cand {
    pub key: String,
    pub kind: CandKind,
    pub group: String,
    pub source_engine: Engine,
    pub tool: RuleTool,
    pub display: String,
}

pub struct Target {
    pub engine: Engine,
    pub path: String,
    pub consented: bool,
}

pub struct AppliedLine {
    pub action: Applied,
    pub with_reason: bool,
}

pub struct Choice {
    pub run: RunText,
    pub count: u32,
    pub run_disabled: bool,
    pub candidates_disabled: bool,
    pub claude_checked: bool,
    pub claude_disabled: bool,
    pub claude_forced: bool,
    pub codex_checked: bool,
    pub codex_disabled: bool,
    pub codex_forced: bool,
    pub first_write: Vec<String>,
}

pub fn action_text(action: Action, has_lines: bool) -> ActionText {
    match action {
        Action::Append if !has_lines => ActionText::AppendPlain,
        Action::Create => ActionText::Create,
        Action::Append => ActionText::Append,
        Action::LinkCreate => ActionText::LinkCreate,
        Action::LinkAppend => ActionText::LinkAppend,
        Action::ReplaceLink => ActionText::ReplaceLink,
        Action::Strip => ActionText::Strip,
        Action::Unset => ActionText::Unset,
    }
}

pub fn applied_line(action: Applied) -> AppliedLine {
    AppliedLine { action, with_reason: action == Applied::Drift || action == Applied::Skipped }
}

pub fn section_of(kind: CandKind, always: bool) -> Section {
    if matches!(kind, CandKind::Link | CandKind::Copy | CandKind::Move) {
        return Section::Bridge;
    }
    if !always && matches!(kind, CandKind::Tool | CandKind::UserCopy) {
        return Section::Cond;
    }
    if kind == CandKind::Tool { Section::Tool } else { Section::User }
}

pub fn is_user(kind: CandKind) -> bool {
    kind == CandKind::UserMove || kind == CandKind::UserCopy
}

pub fn title_of(tool: RuleTool, display: &str) -> String {
    let prefix = match tool {
        RuleTool::Cursor => "Cursor",
        RuleTool::Windsurf => "Windsurf",
        RuleTool::Devin => "Devin",
        RuleTool::Gemini => "Gemini CLI",
        RuleTool::Copilot => "GitHub Copilot",
        RuleTool::Aider => "Aider",
        RuleTool::Cline => "Cline",
        RuleTool::Roo => "Roo Code",
        RuleTool::Unset => return display.to_owned(),
    };
    let mut title = prefix.to_owned();
    title.push_str(" · ");
    if display.len() as u64 > (1_u64 << 40) - title.len() as u64 {
        return display.to_owned();
    }
    title.push_str(display);
    title
}

pub fn rule_code(code: &str) -> Option<RuleCode> {
    Some(match code {
        "too-large" => RuleCode::TooLarge,
        "not-utf8" => RuleCode::NotUtf8,
        "unreadable" => RuleCode::Unreadable,
        "sensitive" => RuleCode::Sensitive,
        "target-broken" => RuleCode::TargetBroken,
        "target-outside" => RuleCode::TargetOutside,
        "target-other-tool" => RuleCode::TargetOtherTool,
        "target-unwritable" => RuleCode::TargetUnwritable,
        "target-too-large" => RuleCode::TargetTooLarge,
        "marker" => RuleCode::Marker,
        "common-too-large" => RuleCode::CommonTooLarge,
        "off" => RuleCode::Off,
        "rule-stale" => RuleCode::RuleStale,
        "common-not-applied" => RuleCode::CommonNotApplied,
        "write-failed" => RuleCode::WriteFailed,
        "conflict" => RuleCode::Conflict,
        _ => return None,
    })
}

fn candidate_index(cands: &[Cand], key: &str) -> usize {
    cands.iter().position(|cand| cand.key == key).unwrap_or(cands.len())
}

fn conflicts(cands: &[Cand], chosen: usize, group: &str, key: &str) -> bool {
    !group.is_empty() && cands.iter().enumerate().any(|(i, cand)| {
        i != chosen && cand.group == group && cand.key == key
    })
}

fn remove_key(cands: &[Cand], chosen: usize, old: &str, is_key: bool, on: bool, busy: bool) -> bool {
    if busy || chosen >= cands.len() { return false; }
    if !on { return is_key; }
    conflicts(cands, chosen, &cands[chosen].group, old)
}

pub fn toggle(cands: &[Cand], picked: &[String], key: &str, on: bool, busy: bool) -> Vec<String> {
    let chosen = candidate_index(cands, key);
    let mut out = Vec::with_capacity(picked.len() + 1);
    let mut kept_key = false;
    for old in picked {
        let is_key = old == key;
        if !remove_key(cands, chosen, old, is_key, on, busy) {
            out.push(old.clone());
            kept_key |= is_key;
        }
    }
    if !busy && chosen < cands.len() && on && !kept_key { out.push(key.to_owned()); }
    out
}

fn listed(picked: &[String], key: &str) -> bool {
    picked.iter().any(|old| old == key)
}

pub fn choice(cands: &[Cand], picked: &[String], extra_claude: bool, extra_codex: bool,
              targets: &[Target], busy: bool) -> Choice {
    let mut any_user = false;
    let mut claude_forced = false;
    let mut codex_forced = false;
    for cand in cands {
        if is_user(cand.kind) && listed(picked, &cand.key) {
            any_user = true;
            if cand.kind == CandKind::UserMove {
                claude_forced |= cand.source_engine == Engine::Claude;
                codex_forced |= cand.source_engine == Engine::Codex;
            }
        }
    }
    let claude_checked = claude_forced || extra_claude;
    let codex_checked = codex_forced || extra_codex;
    let mut first_write = Vec::new();
    if any_user {
        for target in targets {
            if !target.consented && ((claude_checked && target.engine == Engine::Claude)
                || (codex_checked && target.engine == Engine::Codex)) {
                first_write.push(target.path.clone());
            }
        }
    }
    let count = picked.len() as u32;
    let run = if busy { RunText::Running } else if count != 0 { RunText::Count } else { RunText::Ready };
    Choice {
        run, count, run_disabled: busy || count == 0, candidates_disabled: busy,
        claude_checked, claude_disabled: busy || claude_forced, claude_forced,
        codex_checked, codex_disabled: busy || codex_forced, codex_forced, first_write,
    }
}

pub fn name_of(cands: &[Cand], key: &str) -> String {
    let chosen = candidate_index(cands, key);
    if chosen < cands.len() {
        let cand = &cands[chosen];
        return title_of(cand.tool, &cand.display);
    }
    let bytes = key.as_bytes();
    let mut start = 0;
    while start < bytes.len() && bytes[start] != b':' { start += 1; }
    let mut end = bytes.len();
    while end > start && bytes[end - 1] != b':' { end -= 1; }
    if end - start <= 1 { return key.to_owned(); }
    key[start + 1..end - 1].to_owned()
}
