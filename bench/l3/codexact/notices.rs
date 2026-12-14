#[path = "hand/codexact.rs"]
mod root;
use std::fmt::Write;
#[derive(PartialEq, Clone, Copy)]
pub enum Method {
    Plan,
    Retry,
    Rerouted,
    Close,
}
pub struct Step {
    pub status: String,
    pub text: String,
}
pub struct Event {
    pub method: Method,
    pub now: i64,
    pub steps: Vec<Step>,
    pub explanation: String,
    pub retry: bool,
    pub message: String,
    pub old_model: String,
    pub new_model: String,
    pub reason: String,
}
pub struct Arg {
    pub name: String,
    pub value: String,
    pub number: Option<i64>,
}
pub struct Row {
    pub id: String,
    pub kind: String,
    pub start: i64,
    pub end: i64,
    pub title: String,
    pub key: String,
    pub args: Vec<Arg>,
    pub detail: String,
    pub truncated: bool,
    pub dropped: bool,
}
fn title(s: &str) -> String {
    root::title(s)
}
fn arg_text(args: &mut Vec<Arg>, name: &str, value: String) {
    args.push(Arg {
        name: name.into(),
        value,
        number: None,
    });
}
fn number(args: &mut Vec<Arg>, name: &str, n: i64) {
    args.push(Arg {
        name: name.into(),
        value: String::new(),
        number: Some(n),
    });
}
fn plan(row: &mut Row, e: &Event) {
    row.kind = "plan".into();
    row.id = "plan".into();
    let explanation = trim(&e.explanation);
    let mut body = explanation.to_owned();
    let mut done = 0;
    let total = e.steps.len() as i64;
    for (i, step) in e.steps.iter().enumerate() {
        if i > 0 {
            body.push('\n');
        } else if !body.is_empty() {
            body.push_str("\n\n");
        }
        if step.status == "completed" {
            done += 1;
            body.push_str("[x] ");
        } else if step.status == "inProgress" {
            body.push_str("[>] ");
        } else {
            body.push_str("[ ] ");
        }
        body.push_str(&step.text);
    }
    let mut shown = String::new();
    write!(shown, "{}단계 중 {}단계 완료", total, done).unwrap();
    number(&mut row.args, "done", done);
    number(&mut row.args, "total", total);
    if !explanation.is_empty() {
        let first = title(explanation);
        shown.push_str(" · ");
        shown.push_str(&first);
        arg_text(&mut row.args, "explanation", first);
        row.key = "wireWork.activity.stepsDoneExplained".into();
    } else {
        row.key = "wireWork.activity.stepsDone".into();
    }
    row.title = title(&shown);
    let end = root::head_len(&body);
    row.truncated = end < body.len();
    body.truncate(end);
    row.detail = body;
}
fn retry(row: &mut Row, e: &Event) {
    let message = trim(&e.message);
    let mut shown = String::from("Codex가 다시 시도하고 있어.");
    arg_text(&mut row.args, "engine", "Codex".into());
    if !message.is_empty() {
        shown.push(' ');
        shown.push_str(message);
        arg_text(&mut row.args, "reason", title(message));
        row.key = "wireWork.activity.retryingReason".into();
    } else {
        row.key = "wireWork.activity.retrying".into();
    }
    row.title = title(&shown);
}
fn rerouted(row: &mut Row, e: &Event) {
    let reason = title(&e.reason);
    let mut shown = String::from("모델이 ");
    let mut key = String::from("wireWork.activity.rerouted");
    if !e.old_model.is_empty() {
        shown.push_str(&e.old_model);
        arg_text(&mut row.args, "from", title(&e.old_model));
    } else {
        shown.push_str("알 수 없는 모델");
        key.push_str("Unknown");
    }
    shown.push_str("에서 ");
    shown.push_str(&e.new_model);
    shown.push_str("(으)로 바뀌었어.");
    arg_text(&mut row.args, "to", title(&e.new_model));
    if !e.reason.is_empty() {
        shown.push_str(" 이유: ");
        shown.push_str(&e.reason);
    }
    if !reason.is_empty() {
        key.push_str("Reason");
        arg_text(&mut row.args, "reason", reason);
    }
    row.key = key;
    row.title = title(&shown);
}
pub fn notices(events: &[Event]) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut notices = 0i64;
    let mut start = 0;
    let mut visible = 0i64;
    for e in events {
        if e.method == Method::Close {
            break;
        }
        if e.method == Method::Retry && !e.retry
            || e.method == Method::Rerouted && e.new_model.is_empty()
        {
            continue;
        }
        let mut row = Row {
            id: String::new(),
            kind: String::new(),
            start: e.now,
            end: e.now,
            title: String::new(),
            key: String::new(),
            args: Vec::new(),
            detail: String::new(),
            truncated: false,
            dropped: false,
        };
        if e.method == Method::Plan {
            if start == 0 {
                if visible >= 200 {
                    start = -1;
                    row.dropped = true;
                } else {
                    visible += 1;
                    start = e.now;
                }
            } else if start == -1 {
                continue;
            }
            row.start = start;
            if !row.dropped {
                plan(&mut row, e);
            }
        } else {
            notices += 1;
            if visible >= 200 {
                row.dropped = true;
            } else {
                visible += 1;
                row.kind = "notice".into();
                row.id = String::from("notice:");
                write!(row.id, "{}", notices).unwrap();
                if e.method == Method::Retry {
                    retry(&mut row, e);
                } else {
                    rerouted(&mut row, e);
                }
            }
        }
        rows.push(row);
    }
    rows
}
fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace()))
}
