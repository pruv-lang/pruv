// Claude tool lifecycle. The typed fields and ordered display arguments are both
// decoded at the fixture boundary. The activity logic decides which fields to use.
#[path = "../browdisp/hand/browdisp.rs"]
mod browdisp;
#[path = "../codexact/tools.rs"]
mod display;
#[path = "hand/claudeact.rs"]
mod root;
use display::add;
pub use display::{Argument, ContentPart, Field, Input, Label, Member, Object, Value};
pub use root::Todo;
use std::collections::HashMap;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq)]
pub enum Method {
    Start,
    Use,
    Result,
    Close,
}
pub struct Question {
    pub question: String,
}
pub struct Fields {
    pub prompt: String,
    pub description: Option<String>,
    pub subject: Option<String>,
    pub task_id: String,
    pub status: String,
    pub mode: String,
    pub command: String,
    pub task: String,
    pub reason: String,
    pub next: String,
    pub questions: Vec<Question>,
    pub todos: Vec<Todo>,
}
pub struct ToolCall {
    pub method: Method,
    pub id: String,
    pub name: String,
    pub note: String,
    pub fields: Fields,
    pub input: Input,
    pub body: Option<String>,
    pub parts: Vec<ContentPart>,
    pub error: bool,
    pub declined: bool,
    pub now: i64,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Tool,
    Plan,
    Agent,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Status {
    Running,
    Completed,
    Failed,
    Declined,
}
pub enum TitleWire {
    Plain(String),
    Text(String, String),
    Counts(String, i64, i64),
    Preparing(String, String, String),
    Action(display::TitleWire),
}
pub struct Row {
    pub id: String,
    pub note: String,
    pub kind: Kind,
    pub asks: bool,
    pub status: Status,
    pub started: i64,
    pub completed: Option<i64>,
    pub duration: Option<i64>,
    pub title: String,
    pub wire: Option<TitleWire>,
    pub detail: String,
    pub translated: Option<display::DetailWire>,
    pub truncated: bool,
}
fn title(s: &str) -> String {
    let span = root::title_range(s);
    let mut t = s[span.start..span.end].to_owned();
    if span.ellipsis {
        add(&mut t, "…");
    }
    t
}
fn clip(out: &mut String) -> bool {
    let end = root::head_len(out);
    if end == out.len() {
        return false;
    }
    out.truncate(end);
    true
}
fn head(row: &mut Row, body: &str) {
    let n = root::head_len(body);
    row.detail = body[..n].to_owned();
    row.truncated = n < body.len();
}
fn text_title(row: &mut Row, key: &str, prefix: &str, s: &str) {
    let mut value = prefix.to_owned();
    add(&mut value, s);
    row.title = title(&value);
    row.wire = Some(TitleWire::Text(key.into(), title(s)));
}
fn preparing(row: &mut Row, ko: &str, en: &str) {
    row.title = ko.to_owned();
    add(&mut row.title, " 준비 중");
    row.wire = Some(TitleWire::Preparing(
        "wireWork.activity.preparing".into(),
        ko.into(),
        en.into(),
    ));
}
fn action(row: &mut Row, wire: display::TitleWire) {
    row.title = "앱 동작 실행".to_owned();
    add(&mut row.title, &wire.suffix_ko);
    row.wire = Some(TitleWire::Action(wire));
}
fn provisional(row: &mut Row, name: &str, labels: &[Label]) {
    if display::app_title(name) {
        action(row, display::suffix(labels, ""));
    } else if name == "AskUserQuestion" {
        preparing(row, "질문", "Question");
    } else if name == "mcp__lair_app__restart_and_continue" {
        preparing(row, "새로 시작 예약", "Fresh start");
    } else if name == "ExitPlanMode" {
        preparing(row, "계획 넘김", "Plan handoff");
    } else if name == "TodoWrite" {
        preparing(row, "할 일", "Task");
    } else if row.kind == Kind::Agent {
        preparing(row, "위임", "Delegation");
    } else if row.kind == Kind::Plan {
        preparing(row, "계획", "Plan");
    } else {
        preparing(row, "도구", "Tool");
    }
}
fn todo(row: &mut Row, todos: &Vec<Todo>) {
    let mut done = 0;
    for item in todos {
        if item.status == "completed" {
            done += 1;
        }
    }
    let total = todos.len() as i64;
    write!(&mut row.title, "{total}단계 중 {done}단계 완료").unwrap();
    row.wire = Some(TitleWire::Counts(
        "wireWork.activity.stepsDone".into(),
        done,
        total,
    ));
    row.detail = root::todo_detail(todos);
    row.truncated = clip(&mut row.detail);
}
fn line(s: &str) -> &str {
    &s[..root::first_line_end(s, 0, s.len())]
}
fn command_label(row: &mut Row, s: &str) {
    text_title(
        row,
        "wireWork.activity.delegatedCommand",
        "위임 맡김 · 명령 · ",
        display::trim(line(display::trim(s))),
    );
}
fn describe(row: &mut Row, name: &str, f: &Fields) {
    match name {
        "Task" | "Agent" => {
            row.title = title(f.description.as_deref().unwrap_or(&f.prompt));
            head(row, &f.prompt);
        }
        "TodoWrite" => todo(row, &f.todos),
        "ExitPlanMode" => {
            row.title = "계획을 앱에 넘겼어".into();
            row.wire = Some(TitleWire::Plain("wireWork.activity.planHandedOff".into()));
        }
        "TaskCreate" => text_title(
            row,
            "wireWork.activity.taskAdd",
            "할 일 추가 · ",
            f.subject
                .as_deref()
                .or(f.description.as_deref())
                .unwrap_or(""),
        ),
        "TaskUpdate" => {
            let mut change = f.task_id.clone();
            if !f.status.is_empty() {
                add(&mut change, " → ");
                add(&mut change, &f.status);
            }
            text_title(
                row,
                "wireWork.activity.taskUpdate",
                "할 일 갱신 · ",
                &change,
            );
        }
        "AskUserQuestion" => text_title(
            row,
            "wireWork.activity.question",
            "질문 · ",
            f.questions
                .first()
                .map(|x| x.question.as_str())
                .unwrap_or(""),
        ),
        "mcp__lair_app__delegate" => {
            if f.mode == "command" {
                let desc = display::trim(f.description.as_deref().unwrap_or(""));
                command_label(row, if desc.is_empty() { &f.command } else { desc });
            } else {
                text_title(
                    row,
                    "wireWork.activity.delegated",
                    "위임 맡김 · ",
                    line(&f.task),
                );
                head(row, &f.task);
            }
        }
        "mcp__lair_app__restart_and_continue" => {
            let why = display::trim(&f.reason);
            text_title(
                row,
                "wireWork.activity.restartScheduled",
                "새로 시작 예약 · ",
                if why.is_empty() {
                    line(display::trim(&f.next))
                } else {
                    why
                },
            );
            head(row, &f.next);
        }
        _ => {}
    }
}

fn mcp_title(name: &str) -> String {
    if name.starts_with("mcp__") && !name.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
        for i in 6..name.len().saturating_sub(2) {
            if name.as_bytes()[i] == 95 && name.as_bytes()[i + 1] == 95 {
                let mut s = name[5..i].to_owned();
                add(&mut s, ".");
                add(&mut s, &name[i + 2..]);
                return title(&s);
            }
        }
    }
    title(name)
}
// A split surrogate consumed the final UTF-16 slot even if UTF-8 kept one fewer unit.
fn join(out: &mut String, s: &str, tool: &str, browser: bool, en: bool, already_cut: bool) -> bool {
    if already_cut {
        return !s.is_empty() || (browser && tool == "browser_evaluate");
    }
    if !out.is_empty() && (!s.is_empty() || (browser && tool == "browser_evaluate")) {
        add(out, "\n\n");
    }
    if browser {
        display::result_text(out, s, tool, en);
    } else {
        add(out, s);
    }
    clip(out)
}
fn generic(row: &mut Row, name: &str, input: &Input, labels: &[Label], body: &str) {
    if display::app_title(name) {
        action(row, display::app_wire(input, labels));
    } else {
        row.title = mcp_title(name);
    }
    let short = &name[browdisp::short_name(name)..];
    let browser =
        display::allowed(short, "tabId") || short == "browser_list" || short == "browser_open";
    let prefixed = name.starts_with("mcp__lair_app__browser_");
    let mut en = String::new();
    if browser {
        display::arguments(&mut row.detail, input, short, true, false);
        display::arguments(&mut en, input, short, true, true);
    } else {
        display::arguments(&mut row.detail, input, name, false, false);
    }
    row.truncated = clip(&mut row.detail);
    let mut en_cut = clip(&mut en);
    if row.status != Status::Running {
        row.truncated = join(&mut row.detail, body, short, prefixed, false, row.truncated);
        if browser && prefixed && !en_cut {
            en_cut = join(&mut en, body, short, true, true, false);
        }
    }
    if browser && browdisp::detail_i18n(&row.detail, &en) {
        row.truncated |= en_cut;
        row.translated = Some(display::DetailWire {
            key: "wireWork.browserDetail".into(),
            ko: row.detail.clone(),
            en,
        });
    }
}
fn body(row: &mut Row, source: &ToolCall, labels: &[Label], output: &str) {
    let name = &source.name;
    let empty = source.method == Method::Start;
    if row.kind == Kind::Tool && !row.asks {
        if empty || !matches!(source.input, Input::Args(_)) {
            generic(row, name, &Input::Args(Vec::new()), labels, output);
        } else {
            generic(row, name, &source.input, labels, output);
        }
        return;
    }
    if empty {
        let fields = Fields {
            prompt: String::new(),
            description: None,
            subject: None,
            task_id: String::new(),
            status: String::new(),
            mode: String::new(),
            command: String::new(),
            task: String::new(),
            reason: String::new(),
            next: String::new(),
            questions: Vec::new(),
            todos: Vec::new(),
        };
        describe(row, name, &fields);
    } else {
        describe(row, name, &source.fields);
    }
    if row.status != Status::Running
        && row.kind != Kind::Plan
        && !(name == "mcp__lair_app__delegate" && row.status == Status::Completed)
    {
        row.truncated = join(&mut row.detail, output, name, false, false, row.truncated);
    }
}
struct Use {
    source: i64,
    note: i64,
    started: i64,
    provisional: bool,
    settled: bool,
}
fn activity(source: &ToolCall, ev: &ToolCall, note: &str, started: i64, labels: &[Label]) -> Row {
    let name = &source.name;
    let kind = match root::tool_class(name) {
        root::ToolClass::Agent => Kind::Agent,
        root::ToolClass::Plan => Kind::Plan,
        _ => Kind::Tool,
    };
    let mut row = Row {
        id: ev.id.clone(),
        note: note.into(),
        kind,
        asks: root::asks_user(name),
        status: Status::Running,
        started,
        completed: None,
        duration: None,
        title: String::new(),
        wire: None,
        detail: String::new(),
        translated: None,
        truncated: false,
    };
    if ev.method == Method::Start {
        provisional(&mut row, name, labels);
    } else if ev.method == Method::Result {
        row.completed = Some(ev.now);
        row.duration = Some((ev.now - started).max(0));
        row.status = if ev.declined {
            Status::Declined
        } else if ev.error && name != "ExitPlanMode" {
            Status::Failed
        } else {
            Status::Completed
        };
        if let Some(raw) = &ev.body {
            body(&mut row, source, labels, raw);
        } else {
            body(&mut row, source, labels, &display::content_text(&ev.parts));
        }
    } else {
        body(&mut row, source, labels, "");
    }
    row
}
// Indices refer to borrowed stream entries so updates retain only the relevant
// events, without copying their input records or contents into the lookup table.
pub fn tools_stream(events: &[ToolCall], labels: &[Label]) -> Vec<Row> {
    let mut uses: HashMap<String, Use> = HashMap::new();
    let mut rows = Vec::new();
    for (i, ev) in events.iter().enumerate() {
        if ev.method == Method::Close {
            break;
        }
        if ev.id.is_empty()
            || ev.id.encode_utf16().count() > 200
            || (ev.method != Method::Result && ev.name.is_empty())
        {
            continue;
        }
        let mut source = i as i64;
        let mut note = i as i64;
        let mut started = ev.now;
        let mut accepted = false;
        if let Some(state) = uses.get_mut(&ev.id) {
            if !state.settled
                && (ev.method == Method::Result || (ev.method == Method::Use && state.provisional))
            {
                accepted = true;
                if ev.method == Method::Result {
                    state.settled = true;
                    source = state.source;
                } else {
                    state.source = source;
                    state.provisional = false;
                    if !ev.note.is_empty() {
                        state.note = note;
                    }
                }
                note = state.note;
                started = state.started;
            }
        } else {
            if ev.method == Method::Result || uses.len() >= 200 {
                continue;
            }
            accepted = true;
            uses.insert(
                ev.id.clone(),
                Use {
                    source,
                    note,
                    started,
                    provisional: ev.method == Method::Start,
                    settled: false,
                },
            );
        }
        if !accepted {
            continue;
        }
        rows.push(activity(
            &events[source as usize],
            ev,
            &events[note as usize].note,
            started,
            labels,
        ));
    }
    rows
}
