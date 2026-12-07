#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind { Project, Thread, Mcp, RuleFile, CommonRule, Memory }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemState { Planned, Done }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome { Imported, Already, NeedsAction, Failed, Skipped }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoMark { Undone, Skipped }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card { Imported, Already, Need, Fail, UndoList }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState { Running, Done, Failed, Cancelled, Undone }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunKind { Work, Mcp, Rules, Memory }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoReason { Gone, Running, ThreadRequests, ThreadDraft, ThreadAttachments, ThreadChanged, ThreadLinked, ProjectExisted, ProjectChats, ProjectSources, ProjectFolders, ProjectRules, ProjectChanged, ProjectLinked, McpApplied, McpCalled, McpChanged, RuleChanged, CommonChanged, MemoryChanged, Unknown }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeedReason { RuleCode, MemoryCode, EngineMissing, FolderBroad, FolderOutside, ProjectLimit, NoWorkspace, CodexUnsupported, McpSecretFailed, Unknown }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailReason { RuleCode, MemoryCode, FolderMissing, FolderRefused, NotFound, ReadFailed, Timeout, GrokExists, GrokLoadFailed, Busy, OpenFailed, Interrupted, Cancelled, McpNotFound, McpLimit, McpOverlap, McpInvalid, McpRefused, McpSecretFailed, Unknown }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused { Gone, Running, Busy, Nothing, Unknown }

#[derive(Debug, PartialEq, Eq)]
pub enum Target { Text(String), CommonMarker, MemoryFallback }

pub struct TargetFacts {
    pub kind: ItemKind,
    pub folder: String,
    pub title: String,
    pub display: String,
    pub origin: Option<String>,
}

#[derive(Clone, Copy)]
pub struct RunItem {
    pub seq: u32,
    pub kind: ItemKind,
    pub state: ItemState,
    pub outcome: Option<Outcome>,
    pub omitted_before: bool,
    pub undo: Option<UndoMark>,
    pub copy_left: bool,
}

#[derive(Clone, Copy)]
pub struct RunFacts {
    pub state: RunState,
    pub kind: RunKind,
    pub undone: u32,
    pub undoable: u32,
    pub folders: u32,
}

pub struct Placed { pub card: Card, pub index: u32 }

pub enum Heading {
    Undone,
    UndonePartial { undone: u32, undoable: u32 },
    Cancelled,
    Failed,
    Mcp,
    Rules,
    Memory,
    Partial { moved: u32, folders: u32 },
    Done { folders: u32 },
}

pub struct ResultPlan {
    pub cards: Vec<Placed>,
    pub undo_list: Vec<Placed>,
    pub omitted: u32,
    pub has_undo: bool,
    pub undone: u32,
    pub skipped: u32,
    pub heading: Heading,
    pub show_undo_button: bool,
}

pub fn base_name(folder: &str) -> String {
    let bytes = folder.as_bytes();
    let mut end = bytes.len();
    while end > 0 && separator(bytes[end - 1]) {
        end -= 1;
    }
    if end == 0 {
        return folder.to_owned();
    }
    let mut start = end - 1;
    while start > 0 && !separator(bytes[start - 1]) {
        start -= 1;
    }
    folder[start..end].to_owned()
}

fn separator(byte: u8) -> bool {
    byte == b'/' || byte == b'\\'
}

fn is_rule_item(kind: ItemKind) -> bool {
    kind == ItemKind::RuleFile || kind == ItemKind::CommonRule
}

fn is_memory_item(kind: ItemKind) -> bool {
    kind == ItemKind::Memory
}

pub fn target_of(facts: TargetFacts) -> Target {
    if is_memory_item(facts.kind) {
        if let Some(origin) = facts.origin {
            return Target::Text(origin);
        }
        if !facts.title.is_empty() {
            return Target::Text(facts.title);
        }
        return Target::MemoryFallback;
    }
    if is_rule_item(facts.kind) {
        if !facts.display.is_empty() {
            return Target::Text(facts.display);
        }
        if !facts.title.is_empty() {
            return Target::Text(facts.title);
        }
        if facts.kind == ItemKind::CommonRule {
            return Target::CommonMarker;
        }
    }
    if facts.kind != ItemKind::Project && !facts.title.is_empty() {
        return Target::Text(facts.title);
    }
    Target::Text(base_name(&facts.folder))
}

pub fn card_of(state: ItemState, outcome: Option<Outcome>) -> Option<Card> {
    if state != ItemState::Done {
        return None;
    }
    match outcome {
        Some(Outcome::Imported) => Some(Card::Imported),
        Some(Outcome::Already) => Some(Card::Already),
        Some(Outcome::NeedsAction) => Some(Card::Need),
        Some(Outcome::Failed) => Some(Card::Fail),
        Some(Outcome::Skipped) => Some(Card::Fail),
        None => None,
    }
}

pub fn undo_reason(code: &str) -> UndoReason {
    match code {
        "gone" => UndoReason::Gone,
        "running" => UndoReason::Running,
        "thread-requests" => UndoReason::ThreadRequests,
        "thread-draft" => UndoReason::ThreadDraft,
        "thread-attachments" => UndoReason::ThreadAttachments,
        "thread-changed" => UndoReason::ThreadChanged,
        "thread-linked" => UndoReason::ThreadLinked,
        "project-existed" => UndoReason::ProjectExisted,
        "project-chats" => UndoReason::ProjectChats,
        "project-sources" => UndoReason::ProjectSources,
        "project-folders" => UndoReason::ProjectFolders,
        "project-rules" => UndoReason::ProjectRules,
        "project-changed" => UndoReason::ProjectChanged,
        "project-linked" => UndoReason::ProjectLinked,
        "mcp-applied" => UndoReason::McpApplied,
        "mcp-called" => UndoReason::McpCalled,
        "mcp-changed" => UndoReason::McpChanged,
        "rule-changed" => UndoReason::RuleChanged,
        "common-changed" => UndoReason::CommonChanged,
        "memory-changed" => UndoReason::MemoryChanged,
        _ => UndoReason::Unknown,
    }
}

pub fn need_reason(kind: ItemKind, code: &str, known_rule: bool, known_memory: bool) -> NeedReason {
    if is_rule_item(kind) && known_rule {
        return NeedReason::RuleCode;
    }
    if is_memory_item(kind) && known_memory {
        return NeedReason::MemoryCode;
    }
    match code {
        "engine-missing" => NeedReason::EngineMissing,
        "folder-broad" => NeedReason::FolderBroad,
        "folder-outside" => NeedReason::FolderOutside,
        "project-limit" => NeedReason::ProjectLimit,
        "no-workspace" => NeedReason::NoWorkspace,
        "codex-unsupported" => NeedReason::CodexUnsupported,
        "mcp-secret-failed" => NeedReason::McpSecretFailed,
        _ => NeedReason::Unknown,
    }
}

pub fn fail_reason(kind: ItemKind, code: &str, known_rule: bool, known_memory: bool) -> FailReason {
    if is_rule_item(kind) && known_rule {
        return FailReason::RuleCode;
    }
    if is_memory_item(kind) && known_memory {
        return FailReason::MemoryCode;
    }
    match code {
        "folder-missing" => FailReason::FolderMissing,
        "folder-refused" => FailReason::FolderRefused,
        "not-found" => FailReason::NotFound,
        "read-failed" => FailReason::ReadFailed,
        "timeout" => FailReason::Timeout,
        "grok-exists" => FailReason::GrokExists,
        "grok-load-failed" => FailReason::GrokLoadFailed,
        "busy" => FailReason::Busy,
        "open-failed" => FailReason::OpenFailed,
        "interrupted" => FailReason::Interrupted,
        "cancelled" => FailReason::Cancelled,
        "mcp-not-found" => FailReason::McpNotFound,
        "mcp-limit" => FailReason::McpLimit,
        "mcp-overlap" => FailReason::McpOverlap,
        "mcp-invalid" => FailReason::McpInvalid,
        "mcp-refused" => FailReason::McpRefused,
        "mcp-secret-failed" => FailReason::McpSecretFailed,
        _ => FailReason::Unknown,
    }
}

pub fn refused_reason(code: &str) -> Refused {
    match code {
        "gone" => Refused::Gone,
        "running" => Refused::Running,
        "busy" => Refused::Busy,
        "nothing" => Refused::Nothing,
        _ => Refused::Unknown,
    }
}

pub fn done_folders(items: &[RunItem]) -> u32 {
    let mut done = 0;
    for item in items {
        if item.kind == ItemKind::Project && item.state == ItemState::Done {
            done += 1;
        }
    }
    done
}

fn result_heading(run: RunFacts, moved: u32) -> Heading {
    if run.state == RunState::Undone {
        return Heading::Undone;
    }
    if run.undone > 0 && run.undoable > 0 {
        return Heading::UndonePartial { undone: run.undone, undoable: run.undoable };
    }
    if run.state == RunState::Cancelled {
        return Heading::Cancelled;
    }
    if run.state == RunState::Failed {
        return Heading::Failed;
    }
    if run.kind == RunKind::Mcp {
        return Heading::Mcp;
    }
    if run.kind == RunKind::Rules {
        return Heading::Rules;
    }
    if run.kind == RunKind::Memory {
        return Heading::Memory;
    }
    if moved < run.folders {
        return Heading::Partial { moved, folders: run.folders };
    }
    Heading::Done { folders: run.folders }
}

pub fn result_plan(items: &[RunItem], run: RunFacts) -> ResultPlan {
    let mut items = items.to_vec();
    items.sort_by_key(|item| item.seq);
    let mut cards = Vec::new();
    let mut undo_list = Vec::new();
    let mut omitted = 0;
    let mut moved = 0;
    let mut undone = 0;
    let mut skipped = 0;
    for (index, item) in items.iter().enumerate() {
        if let Some(card) = card_of(item.state, item.outcome) {
            cards.push(Placed { card, index: index as u32 });
        }
        if item.omitted_before {
            omitted += 1;
        }
        if item.kind == ItemKind::Project
            && (item.outcome == Some(Outcome::Imported) || item.outcome == Some(Outcome::Already))
        {
            moved += 1;
        }
        if item.undo == Some(UndoMark::Undone) {
            undone += 1;
        }
        if item.undo == Some(UndoMark::Skipped) {
            skipped += 1;
            undo_list.push(Placed { card: Card::UndoList, index: index as u32 });
        }
    }
    for (index, item) in items.iter().enumerate() {
        if item.copy_left {
            undo_list.push(Placed { card: Card::UndoList, index: index as u32 });
        }
    }
    ResultPlan {
        cards,
        undo_list,
        omitted,
        has_undo: undone > 0 || skipped > 0,
        undone,
        skipped,
        heading: result_heading(run, moved),
        show_undo_button: run.undoable > 0 && run.state != RunState::Running,
    }
}
