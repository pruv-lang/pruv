// Typed command and read-only Claude events. The provider redaction set is empty.
#[path = "../codexact/hand/codexact.rs"]
mod codexact;
#[path = "hand/claudeact.rs"]
mod root;
#[path = "../shellcheck/hand/shelldeleg.rs"]
mod shellcheck;
pub use self::codexact::ContentPart;
use self::root::{PutAction, ToolClass};
use std::collections::HashMap;

#[derive(PartialEq, Clone, Copy)]
pub enum Method {
    Start,
    Use,
    Result,
    Close,
}
#[derive(PartialEq, Clone, Copy)]
pub enum Action {
    Read,
    Search,
    List,
}
#[derive(PartialEq, Clone, Copy)]
pub enum Status {
    Running,
    Completed,
    Declined,
    Failed,
}
pub struct Event {
    pub method: Method,
    pub id: String,
    pub now: i64,
    pub note: String,
    pub name: String,
    pub command: Option<String>,
    pub file: Option<String>,
    pub notebook: Option<String>,
    pub pattern: String,
    pub path: String,
    pub content: Option<String>,
    pub parts: Vec<ContentPart>,
    pub stdout: Option<String>,
    pub stderr: Option<String>,
    pub failed: bool,
    pub declined: bool,
}
#[derive(Clone)]
pub struct Row {
    pub dropped: bool,
    pub id: String,
    pub start: i64,
    pub end: Option<i64>,
    pub duration: Option<i64>,
    pub status: Status,
    pub note: String,
    pub action: Option<Action>,
    pub asks: bool,
    pub title: String,
    pub cut: Option<bool>,
    pub wire: String,
    pub label: String,
    pub english: String,
    pub delegation: Option<String>,
    pub image: String,
    pub read_path: String,
    pub detail: String,
    pub truncated: bool,
}
struct Slot {
    row: Row,
    provisional: bool,
    settled: bool,
    name: String,
}
fn blank() -> Row {
    Row {
        dropped: true,
        id: String::new(),
        start: 0,
        end: None,
        duration: None,
        status: Status::Running,
        note: String::new(),
        action: None,
        asks: false,
        title: String::new(),
        cut: None,
        wire: String::new(),
        label: String::new(),
        english: String::new(),
        delegation: None,
        image: String::new(),
        read_path: String::new(),
        detail: String::new(),
        truncated: false,
    }
}
fn join(a: &str, b: &str, sep: &str) -> String {
    let mut out = a.to_owned();
    if !a.is_empty() && !b.is_empty() {
        out.push_str(sep);
    }
    out.push_str(b);
    out
}
fn file(e: &Event) -> String {
    if let Some(path) = &e.file {
        return path.clone();
    }
    if let Some(path) = &e.notebook {
        return path.clone();
    }
    e.path.clone()
}
fn title(row: &mut Row, target: &str) {
    row.title = codexact::title(target);
    row.cut = Some(codexact::command_cut(target));
}
fn describe(e: &Event, keys: &[String]) -> Row {
    let mut row = blank();
    row.dropped = false;
    row.id = e.id.clone();
    row.start = e.now;
    row.note = e.note.clone();
    let tool = root::tool_class(&e.name);
    row.action = match tool {
        ToolClass::Read => Some(Action::Read),
        ToolClass::Search => Some(Action::Search),
        ToolClass::List => Some(Action::List),
        _ => None,
    };
    row.asks = root::asks_user(&e.name);
    if e.method == Method::Start {
        row.title = "명령 준비 중".to_owned();
        row.wire = "wireWork.activity.preparing".to_owned();
        row.label = "명령".to_owned();
        row.english = "Command".to_owned();
    } else if tool == ToolClass::Shell {
        if let Some(s) = &e.command {
            title(&mut row, s);
            if !s.is_empty() && s.len() <= 1073741824 {
                row.delegation = shellcheck::shell_delegation_mark(s, false, keys);
            }
        } else {
            title(&mut row, &e.name);
        }
    } else {
        let target = if tool == ToolClass::Read {
            file(e)
        } else {
            join(&e.pattern, &e.path, " · ")
        };
        title(&mut row, if target.is_empty() { &e.name } else { &target });
        if tool == ToolClass::Read && !target.is_empty() && target.encode_utf16().count() <= 4096 {
            if root::is_image_path(&target) {
                row.image = target.clone();
            }
            row.read_path = target;
        }
    }
    row
}
fn output(e: &Event) -> String {
    if let Some(a) = &e.stdout {
        return join(a, e.stderr.as_deref().unwrap_or(""), "\n");
    }
    if let Some(b) = &e.stderr {
        return b.clone();
    }
    if let Some(s) = &e.content {
        return s.clone();
    }
    codexact::content_text(&e.parts)
}
fn settle(slot: &mut Slot, e: &Event) {
    slot.settled = true;
    slot.row.status = if e.declined {
        Status::Declined
    } else if e.failed {
        Status::Failed
    } else {
        Status::Completed
    };
    slot.row.end = Some(e.now);
    slot.row.duration = Some((e.now - slot.row.start).max(0));
    if slot.provisional {
        slot.row.wire = String::new();
        slot.row.label = String::new();
        slot.row.english = String::new();
        title(&mut slot.row, &slot.name);
    }
    if slot.row.action.is_none() {
        let text = output(e);
        let start = codexact::tail_start(&text);
        slot.row.truncated = start > 0;
        slot.row.detail = if start == 0 {
            text
        } else {
            text[start..].to_owned()
        };
    }
}
pub fn commands(events: &[Event], keys: &[String]) -> Vec<Row> {
    let mut slots: HashMap<String, Slot> = HashMap::new();
    let mut dropped = HashMap::new();
    let mut out = Vec::new();
    for e in events {
        if e.method == Method::Close {
            break;
        }
        if !codexact::item_accept(&e.id) || e.now < 0 {
            continue;
        }
        if e.method != Method::Result && e.name.is_empty() {
            continue;
        }
        let mut known = false;
        if let Some(slot) = slots.get_mut(&e.id) {
            known = true;
            if !slot.settled
                && (e.method == Method::Result || (e.method == Method::Use && slot.provisional))
            {
                if e.method == Method::Result {
                    settle(slot, e);
                } else {
                    let mut row = describe(e, keys);
                    row.start = slot.row.start;
                    if row.note.is_empty() {
                        row.note = std::mem::take(&mut slot.row.note);
                    }
                    slot.provisional = false;
                    slot.row = row;
                }
                out.push(slot.row.clone());
            }
        }
        if known {
            continue;
        }
        if e.method == Method::Result
            || (e.method == Method::Start && slots.len() + dropped.len() >= 10000)
        {
            continue;
        }
        match root::put_action(
            false,
            false,
            dropped.contains_key(&e.id),
            slots.len(),
            dropped.len(),
        ) {
            PutAction::Ignore => continue,
            PutAction::DropOnly => out.push(blank()),
            PutAction::DropRemember => {
                dropped.insert(e.id.clone(), true);
                out.push(blank());
            }
            PutAction::Accept => {
                let row = describe(e, keys);
                out.push(row.clone());
                let provisional = e.method == Method::Start;
                let name = if provisional {
                    e.name.clone()
                } else {
                    String::new()
                };
                slots.insert(
                    e.id.clone(),
                    Slot {
                        row,
                        provisional,
                        settled: false,
                        name,
                    },
                );
            }
        }
    }
    out
}
