// Collaboration activity rows only. Native agent cards use the separate native lane.
use std::collections::HashMap;
#[path = "hand/codexact.rs"]
mod core;
pub use self::core::ActivityState;

#[derive(Clone, Copy, PartialEq)]
pub enum Method {
    Call,
    Sub,
    Child,
    Close,
}
pub struct Event {
    pub method: Method,
    pub id: String,
    pub done: bool,
    pub status: String,
    pub now: i64,
    pub start: Option<i64>,
    pub end: Option<i64>,
    pub tool: String,
    pub prompt: String,
    pub model: String,
    pub effort: String,
    pub receivers: Vec<String>,
    pub thread: String,
    pub path: String,
    pub kind: String,
}
pub struct Arg {
    pub key: String,
    pub value: String,
}
pub struct Wire {
    pub key: String,
    pub args: Vec<Arg>,
}
pub struct Row {
    pub dropped: bool,
    pub id: String,
    pub start: i64,
    pub end: Option<i64>,
    pub status: Option<ActivityState>,
    pub title: String,
    pub title_wire: Wire,
    pub detail: String,
    pub truncated: bool,
    pub detail_wire: Wire,
}

fn at(value: Option<i64>, now: i64) -> i64 {
    value
        .filter(|&x| x > 0 && x < 8_640_000_000_000_000)
        .unwrap_or(now)
}
#[derive(Default)]
struct State {
    models: HashMap<String, String>,
    starts: HashMap<String, i64>,
    visible: HashMap<String, i64>,
    dropped: HashMap<String, bool>,
}
fn child(state: &mut State, thread: &str, model: &str) {
    if !core::item_accept(thread) {
        return;
    }
    let known = state.models.contains_key(thread);
    if !known && state.models.len() >= 200 {
        return;
    }
    if !model.is_empty() || !known {
        state.models.insert(thread.to_owned(), model.to_owned());
    }
}
fn action(tag: &str, sub: bool, english: bool) -> &str {
    let pair = if sub {
        match tag {
            "started" => ("시작", "started"),
            "interacted" => ("메시지", "message"),
            "interrupted" => ("중단", "interrupted"),
            "completed" => ("끝", "ended"),
            _ => return tag,
        }
    } else {
        match tag {
            "spawnAgent" => ("띄움", "spawned"),
            "sendInput" | "sendMessage" => ("메시지", "message"),
            "wait" => ("기다림", "waiting"),
            "closeAgent" => ("닫음", "closed"),
            "resumeAgent" => ("다시 시작", "resumed"),
            "interruptAgent" => ("중단", "interrupted"),
            "followupTask" => ("후속 작업", "follow-up"),
            "listAgents" => ("목록", "list"),
            _ => return tag,
        }
    };
    if english {
        pair.1
    } else {
        pair.0
    }
}
fn wire(key: &str) -> Wire {
    Wire {
        key: key.to_owned(),
        args: Vec::new(),
    }
}
fn arg(w: &mut Wire, key: &str, value: &str) {
    w.args.push(Arg {
        key: key.to_owned(),
        value: value.to_owned(),
    });
}
fn names(key: &str, tag: &str, sub: bool) -> Wire {
    let mut w = wire(key);
    arg(&mut w, "action", action(tag, sub, false));
    arg(&mut w, "actionEn", action(tag, sub, true));
    w
}
fn append(s: &mut String, piece: &str) {
    s.push_str(piece);
}
fn call(row: &mut Row, e: &Event) {
    let first = core::title(&e.prompt);
    row.title = "하위 에이전트 ".to_owned();
    append(&mut row.title, action(&e.tool, false, false));
    if !first.is_empty() {
        append(&mut row.title, " · ");
        append(&mut row.title, &first);
        row.title_wire = names("wireWork.activity.subAgentPrompt", &e.tool, false);
        arg(&mut row.title_wire, "prompt", &first);
    } else {
        row.title_wire = names("wireWork.activity.subAgent", &e.tool, false);
    }
    let model = !e.model.is_empty();
    let effort = !e.effort.is_empty();
    if e.prompt.is_empty() && (model || effort) {
        let key = if model && effort {
            "wireWork.activity.modelEffort"
        } else if model {
            "wireWork.activity.modelOnly"
        } else {
            "wireWork.activity.effortOnly"
        };
        row.detail_wire = wire(key);
        if model {
            arg(&mut row.detail_wire, "model", &e.model);
        }
        if effort {
            arg(&mut row.detail_wire, "effort", &e.effort);
        }
    }
    let mut body = e.prompt.clone();
    if !body.is_empty() && (model || effort) {
        append(&mut body, "\n\n");
    }
    if model {
        append(&mut body, "모델 ");
        append(&mut body, &e.model);
    }
    if model && effort {
        append(&mut body, " · ");
    }
    if effort {
        append(&mut body, "추론 ");
        append(&mut body, &e.effort);
    }
    let n = core::head_len(&body);
    row.truncated = n < body.len();
    body.truncate(n);
    row.detail = body;
}
fn sub(row: &mut Row, e: &Event, model: &str) {
    let mut title = "하위 에이전트 ".to_owned();
    append(&mut title, action(&e.kind, true, false));
    append(&mut title, " · ");
    append(&mut title, &e.path);
    if !model.is_empty() {
        append(&mut title, " · ");
        append(&mut title, model);
    }
    row.title = core::title(&title);
    if e.path.is_empty() {
        row.title_wire = names("wireWork.activity.subAgent", &e.kind, true);
    } else {
        let key = if model.is_empty() {
            "wireWork.activity.subAgentPath"
        } else {
            "wireWork.activity.subAgentPathModel"
        };
        row.title_wire = names(key, &e.kind, true);
        let path = core::title(&e.path);
        arg(&mut row.title_wire, "agentPath", &path);
        if !model.is_empty() {
            arg(&mut row.title_wire, "model", model);
        }
    }
    row.status = Some(if e.kind == "interrupted" {
        ActivityState::Failed
    } else if e.done {
        ActivityState::Completed
    } else {
        ActivityState::Running
    });
}
fn blank() -> Row {
    Row {
        dropped: true,
        id: String::new(),
        start: 0,
        end: None,
        status: None,
        title: String::new(),
        title_wire: wire(""),
        detail: String::new(),
        truncated: false,
        detail_wire: wire(""),
    }
}
pub fn collab(events: &[Event]) -> Vec<Row> {
    let mut state = State::default();
    let mut out = Vec::new();
    for e in events {
        if e.method == Method::Close {
            break;
        }
        if e.method == Method::Child {
            child(&mut state, &e.thread, &e.model);
            continue;
        }
        if !core::item_accept(&e.id) {
            continue;
        }
        if !e.done && state.starts.len() < 10000 && !state.starts.contains_key(&e.id) {
            state.starts.insert(e.id.clone(), at(e.start, e.now));
        }
        let mut id = e.id.clone();
        if e.method == Method::Sub {
            child(&mut state, &e.thread, "");
            append(&mut id, ":");
            append(&mut id, &e.kind);
        } else {
            for receiver in &e.receivers {
                child(&mut state, receiver, &e.model);
            }
        }
        let start = if let Some(&prior) = state.visible.get(&id) {
            prior
        } else {
            if state.dropped.contains_key(&id) {
                continue;
            }
            if state.visible.len() >= 200 {
                if state.dropped.len() < 10000 {
                    state.dropped.insert(id, true);
                }
                out.push(blank());
                continue;
            }
            let ms = state
                .starts
                .get(&id)
                .copied()
                .unwrap_or_else(|| at(e.start.or(e.end), e.now));
            state.visible.insert(id.clone(), ms);
            ms
        };
        let mut row = blank();
        row.dropped = false;
        row.id = id;
        row.start = start;
        row.end = e.done.then(|| at(e.end, e.now));
        if e.method == Method::Sub {
            sub(
                &mut row,
                e,
                state
                    .models
                    .get(&e.thread)
                    .map(String::as_str)
                    .unwrap_or(""),
            );
        } else {
            row.status = core::status(&e.status, e.done);
            call(&mut row, e);
        }
        out.push(row);
    }
    out
}
