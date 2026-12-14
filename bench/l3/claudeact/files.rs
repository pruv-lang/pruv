// File-tool observations with explicit clock and working directory. No provider keys are registered.
#[path = "hand/claudeact.rs"]
mod core;
#[path = "paths.rs"]
mod paths;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
#[derive(Clone, Copy, PartialEq)]
pub enum Method {
    Start,
    Use,
    Result,
    Changes,
    Close,
}
pub struct Header {
    pub number: Option<i64>,
    pub text: Option<String>,
}
pub struct Patch {
    pub old_start: Header,
    pub old_lines: Header,
    pub new_start: Header,
    pub new_lines: Header,
    pub lines: Vec<String>,
}
pub struct Part {
    pub text: Option<String>,
    pub ty: Option<String>,
}
pub struct Event {
    pub method: Method,
    pub now: i64,
    pub id: String,
    pub name: String,
    pub note: String,
    pub file: Option<String>,
    pub notebook: Option<String>,
    pub path: String,
    pub content: String,
    pub failed: bool,
    pub declined: bool,
    pub output: Option<String>,
    pub parts: Vec<Part>,
    pub has_result: bool,
    pub ty: String,
    pub original_null: bool,
    pub result_path: Option<String>,
    pub result_content: Option<String>,
    pub hunks: Vec<Patch>,
}
pub struct Wire {
    pub key: String,
    pub kind: String,
    pub kind_en: String,
}
pub struct Stat {
    pub added: i64,
    pub removed: i64,
}
pub struct Row {
    pub id: String,
    pub note: String,
    pub start: i64,
    pub end: Option<i64>,
    pub duration: i64,
    pub status: String,
    pub title: String,
    pub wire: Option<Wire>,
    pub detail: String,
    pub truncated: bool,
    pub stat: Option<Stat>,
}
#[derive(Clone)]
pub struct Summary {
    pub path: String,
    pub created: bool,
    pub added: i64,
    pub removed: i64,
}
pub struct Report {
    pub changes: Vec<Summary>,
    pub dropped: i64,
}
pub struct Frame {
    pub row: Option<Row>,
    pub dropped: bool,
    pub file: String,
    pub report: Option<Report>,
}
#[derive(Clone, Copy)]
struct Ticket {
    index: usize,
    start: i64,
    provisional: bool,
    settled: bool,
}
struct Diff {
    text: String,
    created: bool,
    added: i64,
    removed: i64,
}

fn add(s: &mut String, t: &str) {
    if s.len() + t.len() <= 1099511627776 {
        s.push_str(t);
    }
}
fn number(s: &mut String, n: &Header) {
    if let Some(v) = n.number {
        if s.len() <= 1099511627756 {
            write!(s, "{}", v).unwrap();
        }
    } else {
        add(s, n.text.as_deref().unwrap_or("?"));
    }
}
fn total(a: i64, b: i64) -> i64 {
    a.saturating_add(b)
}
fn patch(hunks: &[Patch]) -> Diff {
    let mut text = String::new();
    let mut added = 0;
    let mut removed = 0;
    for h in hunks {
        if !text.is_empty() {
            add(&mut text, "\n");
        }
        add(&mut text, "@@ -");
        number(&mut text, &h.old_start);
        add(&mut text, ",");
        number(&mut text, &h.old_lines);
        add(&mut text, " +");
        number(&mut text, &h.new_start);
        add(&mut text, ",");
        number(&mut text, &h.new_lines);
        add(&mut text, " @@");
        for line in &h.lines {
            add(&mut text, "\n");
            add(&mut text, line);
            if line.starts_with('+') {
                added = total(added, 1);
            } else if line.starts_with('-') {
                removed = total(removed, 1);
            }
        }
    }
    Diff {
        text,
        created: false,
        added,
        removed,
    }
}
fn file(e: &Event) -> &str {
    if e.method == Method::Start {
        return "";
    }
    e.file
        .as_deref()
        .or(e.notebook.as_deref())
        .unwrap_or(&e.path)
}
fn content<'a>(e: &'a Event, r: &'a Event) -> &'a str {
    if let Some(text) = &r.result_content {
        return text;
    }
    if e.method == Method::Start {
        return "";
    }
    &e.content
}
fn change(e: &Event, r: &Event) -> Diff {
    if core::is_created(
        r.ty == "create",
        e.name == "Write",
        r.has_result,
        r.original_null,
    ) {
        let text = content(e, r);
        if text.len() <= 549755813886 {
            return Diff {
                text: core::created_text_diff(text),
                created: true,
                added: core::created_line_count(text) as i64,
                removed: 0,
            };
        }
    }
    patch(&r.hunks)
}
fn output(r: &Event) -> String {
    if let Some(s) = &r.output {
        return s.clone();
    }
    let mut text = String::new();
    for p in &r.parts {
        if let Some(s) = &p.text {
            if !s.is_empty() {
                if !text.is_empty() {
                    add(&mut text, "\n");
                }
                add(&mut text, s);
            }
        } else if let Some(t) = &p.ty {
            if !text.is_empty() {
                add(&mut text, "\n");
            }
            add(&mut text, "[");
            add(&mut text, t);
            add(&mut text, "]");
        }
    }
    text
}
fn title(s: &str) -> String {
    let t = core::title_range(s);
    let mut text = s[t.start..t.end].to_owned();
    if t.ellipsis {
        add(&mut text, "…");
    }
    text
}
fn head(row: &mut Row, body: &str) {
    let end = core::head_len(body);
    row.truncated = end < body.len();
    row.detail = body[..end].to_owned();
}
fn wire(key: &str) -> Wire {
    Wire {
        key: key.into(),
        kind: String::new(),
        kind_en: String::new(),
    }
}
fn describe(e: &Event, r: &Event, started: i64, plan: bool) -> Row {
    let mut row = Row {
        id: r.id.clone(),
        note: r.note.clone(),
        start: started,
        end: None,
        duration: 0,
        status: "running".into(),
        title: String::new(),
        wire: None,
        detail: String::new(),
        truncated: false,
        stat: None,
    };
    let done = r.method == Method::Result;
    if done {
        row.end = Some(r.now);
        row.duration = r.now.saturating_sub(started).max(0);
        row.status = if r.declined {
            "declined"
        } else if r.failed {
            "failed"
        } else {
            "completed"
        }
        .into();
    }
    if r.method == Method::Start {
        row.title = "파일 변경 준비 중".into();
        row.wire = Some(Wire {
            key: "wireWork.activity.preparing".into(),
            kind: "파일 변경".into(),
            kind_en: "File change".into(),
        });
    } else if plan {
        if !done {
            row.title = "계획 파일을 쓰는 중".into();
            row.wire = Some(wire("wireWork.activity.planFileWriting"));
        } else if r.failed || r.declined {
            row.title = "계획 파일을 쓰지 못했어".into();
            row.wire = Some(wire("wireWork.activity.planFileFailed"));
        } else {
            row.title = "계획 파일을 썼어".into();
            row.wire = Some(wire("wireWork.activity.planFileWrote"));
        }
    } else {
        let name = file(e);
        row.title = if name.is_empty() {
            title(&e.name)
        } else {
            title(name)
        };
    }
    row
}
fn record(report: &mut Report, path: &str, d: &Diff) {
    for f in &mut report.changes {
        if f.path == path {
            f.added = total(f.added, d.added);
            f.removed = total(f.removed, d.removed);
            return;
        }
    }
    if report.changes.len() < 100 {
        report.changes.push(Summary {
            path: path.into(),
            created: d.created,
            added: d.added,
            removed: d.removed,
        });
    } else {
        report.dropped = total(report.dropped, 1);
    }
}
fn frame() -> Frame {
    Frame {
        row: None,
        dropped: false,
        file: String::new(),
        report: None,
    }
}
fn snapshot(report: &Report) -> Report {
    let mut changes = Vec::new();
    for f in &report.changes {
        changes.push(f.clone());
    }
    Report {
        changes,
        dropped: report.dropped,
    }
}
fn settle(f: &mut Frame, row: &mut Row, report: &mut Report, e: &Event, r: &Event, plan: bool) {
    if r.failed || r.declined {
        head(row, &output(r));
        return;
    }
    if plan {
        return;
    }
    let path = r.result_path.as_deref().unwrap_or_else(|| file(e));
    if path.is_empty() {
        head(row, &output(r));
        return;
    }
    let d = change(e, r);
    f.file = path.into();
    record(report, path, &d);
    if !d.text.is_empty() {
        row.stat = Some(Stat {
            added: d.added,
            removed: d.removed,
        });
    }
    head(row, &d.text);
}
pub fn files_stream(events: &[Event], folder: &str, cwd: &str, win: bool) -> Vec<Frame> {
    let mut out = Vec::new();
    let mut uses = HashMap::<String, Ticket>::new();
    let mut notes = HashMap::<String, String>::new();
    let mut dropped = HashSet::new();
    let mut report = Report {
        changes: Vec::new(),
        dropped: 0,
    };
    let mut closed = false;
    for (i, r) in events.iter().enumerate() {
        let mut f = frame();
        if r.method == Method::Close {
            closed = true;
            continue;
        }
        if r.method == Method::Changes {
            f.report = Some(snapshot(&report));
            out.push(f);
            continue;
        }
        if r.id.is_empty() || r.id.encode_utf16().count() > 200 {
            continue;
        }
        let known = uses.get(&r.id).copied();
        let mut use_at = i;
        let mut started = r.now;
        if r.method == Method::Result {
            let Some(mut ticket) = known else { continue };
            if ticket.settled {
                continue;
            }
            use_at = ticket.index;
            started = ticket.start;
            ticket.settled = true;
            uses.insert(r.id.clone(), ticket);
        } else {
            if r.name.is_empty() {
                continue;
            }
            if let Some(t) = known {
                if r.method == Method::Start || !t.provisional || t.settled {
                    continue;
                }
                started = t.start;
            }
            if known.is_some() || uses.len() < 10000 {
                uses.insert(
                    r.id.clone(),
                    Ticket {
                        index: i,
                        start: started,
                        provisional: r.method == Method::Start,
                        settled: false,
                    },
                );
            } else if r.method == Method::Start {
                continue;
            }
        }
        let e = &events[use_at];
        let name = file(e);
        let plan = !folder.is_empty()
            && e.name != "NotebookEdit"
            && !name.is_empty()
            && paths::in_folder(folder, name, cwd, win);
        let mut row = describe(e, r, started, plan);
        if r.method == Method::Result {
            settle(&mut f, &mut row, &mut report, e, r, plan);
        }
        let prior = notes.get(&r.id);
        match core::put_action(
            closed,
            prior.is_some(),
            dropped.contains(&r.id),
            notes.len(),
            dropped.len(),
        ) {
            core::PutAction::Accept => {
                if row.note.is_empty() {
                    if let Some(note) = prior {
                        row.note = note.clone();
                    }
                }
                notes.insert(r.id.clone(), row.note.clone());
                f.row = Some(row);
            }
            core::PutAction::DropRemember => {
                dropped.insert(r.id.clone());
                f.dropped = true;
            }
            core::PutAction::DropOnly => f.dropped = true,
            core::PutAction::Ignore => {}
        }
        if f.dropped || f.row.is_some() || !f.file.is_empty() {
            out.push(f);
        }
    }
    out
}
