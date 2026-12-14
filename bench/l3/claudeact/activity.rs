#[path = "../codexact/hand/codexact.rs"]
mod codexact;
#[path = "hand/claudeact.rs"]
mod root;
use std::collections::HashMap;
use std::fmt::Write;
#[derive(Clone, Copy, PartialEq)]
pub enum Method {
    Thinking,
    Note,
    Notice,
    Start,
    Use,
    Result,
    Close,
}
pub struct Hit {
    pub url: String,
    pub title: String,
}
pub struct Group {
    pub content: Vec<Hit>,
}
pub struct Arg {
    pub name: String,
    pub text: String,
    pub number: Option<i64>,
}
pub struct Wire {
    pub key: String,
    pub args: Vec<Arg>,
}
pub struct Content {
    pub text: Option<String>,
    pub kind: Option<String>,
}
pub struct Event {
    pub method: Method,
    pub id: String,
    pub now: i64,
    pub done: bool,
    pub body: String,
    pub wire: Wire,
    pub name: String,
    pub note: String,
    pub query: String,
    pub url: String,
    pub failed: bool,
    pub declined: bool,
    pub content: Vec<Content>,
    pub detail: bool,
    pub results: bool,
    pub groups: Vec<Group>,
    pub code: Option<i64>,
    pub label: String,
    pub final_url: String,
}
pub struct Web {
    pub id: String,
    pub action: String,
    pub query: String,
    pub url: String,
    pub final_url: String,
    pub hits: Vec<Hit>,
    pub status: String,
    pub code: Option<i64>,
    pub error: String,
}
pub struct Activity {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub start: i64,
    pub end: i64,
    pub duration: Option<i64>,
    pub note: String,
    pub title: String,
    pub wire: Wire,
    pub detail: String,
    pub truncated: bool,
    pub asks: Option<bool>,
}
pub struct Frame {
    pub web: Option<Web>,
    pub activity: Option<Activity>,
    pub dropped: bool,
}
struct Slot {
    start: i64,
    note: String,
    provisional: bool,
    settled: bool,
    tool: i64,
    visible: bool,
    dropped: bool,
}
fn whitespace(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}
fn prefix(s: &str, limit: usize) -> &str {
    let mut n = 0;
    for (i, c) in s.char_indices() {
        n += c.len_utf16();
        if n > limit {
            return &s[..i];
        }
    }
    s
}
fn result_text(e: &Event) -> String {
    if e.content.is_empty() {
        return e.body.clone();
    }
    let mut s = String::new();
    for part in &e.content {
        if let Some(text) = &part.text {
            if !text.is_empty() {
                if !s.is_empty() {
                    s.push('\n');
                }
                s.push_str(text);
            }
        } else if let Some(kind) = &part.kind {
            if !s.is_empty() {
                s.push('\n');
            }
            s.push('[');
            s.push_str(kind);
            s.push(']');
        }
    }
    s
}
fn error_text(raw: &str) -> String {
    let mut start = 0;
    if raw.starts_with("Error:") {
        start = 6;
        for (i, c) in raw.char_indices().skip(6) {
            if !whitespace(c) {
                break;
            }
            start = i + c.len_utf8();
        }
    }
    prefix(&raw[start..], 200).to_owned()
}
fn web(tool: &Event, e: &Event) -> Option<Web> {
    let search = tool.name == "WebSearch";
    if !search && tool.url.is_empty() {
        return None;
    }
    let mut w = Web {
        id: e.id.clone(),
        action: String::new(),
        query: String::new(),
        url: String::new(),
        final_url: String::new(),
        hits: Vec::new(),
        status: "unknown".into(),
        code: None,
        error: String::new(),
    };
    if search {
        w.action = "search".into();
        w.query = prefix(&tool.query, 300).to_owned();
    } else {
        w.action = "open".into();
        w.url = tool.url.clone();
    }
    if e.failed {
        w.status = "failed".into();
        let raw = result_text(e);
        w.error = error_text(&raw);
        if w.error.is_empty() {
            w.error = "도구 오류".into();
        }
    } else if search {
        if e.results {
            for group in &e.groups {
                for hit in &group.content {
                    if !hit.url.is_empty() {
                        w.hits.push(Hit {
                            url: hit.url.clone(),
                            title: hit.title.clone(),
                        });
                    }
                }
            }
            w.status = if w.hits.is_empty() { "empty" } else { "ok" }.into();
        }
    } else if e.detail {
        if e.final_url != tool.url {
            w.final_url = e.final_url.clone();
        }
        w.code = e.code;
        if let Some(code) = e.code {
            if code >= 400 {
                w.status = "failed".into();
                w.error = root::web_code_error(&code.to_string(), &e.label);
            } else {
                w.status = "ok".into();
            }
        }
    }
    Some(w)
}
fn blank(id: String, start: i64) -> Activity {
    Activity {
        id,
        kind: String::new(),
        status: "running".into(),
        start,
        end: 0,
        duration: None,
        note: String::new(),
        title: String::new(),
        wire: Wire {
            key: String::new(),
            args: Vec::new(),
        },
        detail: String::new(),
        truncated: false,
        asks: None,
    }
}
fn describe(a: &mut Activity, tool: &Event, provisional: bool) {
    a.kind = "web-search".into();
    a.asks = Some(false);
    if provisional {
        a.title = "웹 검색 준비 중".into();
        a.wire.key = "wireWork.activity.preparing".into();
        a.wire.args.push(Arg {
            name: "kind".into(),
            text: "웹 검색".into(),
            number: None,
        });
        a.wire.args.push(Arg {
            name: "kindEn".into(),
            text: "Web search".into(),
            number: None,
        });
    } else if tool.name == "WebSearch" {
        a.title = codexact::title(&tool.query);
    } else {
        a.title = codexact::title(&tool.url);
    }
}
fn apply(events: &[Event], i: i64, s: &mut Slot, id: String) -> Option<Frame> {
    let e = &events[i as usize];
    let mut a = blank(id, s.start);
    let mut event = None;
    match e.method {
        Method::Thinking => {
            if e.done && !s.visible {
                return None;
            }
            a.kind = "reasoning".into();
            a.title = "생각 정리".into();
            a.wire.key = "wireWork.activity.thinking".into();
            if e.done {
                a.status = "completed".into();
                a.end = e.now;
            }
        }
        Method::Note => {
            let text = e.body.trim_matches(whitespace);
            if text.is_empty() {
                return None;
            }
            a.kind = "note".into();
            a.status = "completed".into();
            a.end = e.now;
            a.title = codexact::title(text);
            let n = root::head_len(text);
            a.detail = text[..n].to_owned();
            a.truncated = n < text.len();
        }
        Method::Notice => {
            a.start = e.now;
            a.kind = "notice".into();
            a.status = "completed".into();
            a.end = e.now;
            a.title = codexact::title(&e.body);
            a.wire.key = e.wire.key.clone();
            for arg in &e.wire.args {
                a.wire.args.push(Arg {
                    name: arg.name.clone(),
                    text: arg.text.clone(),
                    number: arg.number,
                });
            }
        }
        Method::Start | Method::Use => {
            if s.tool >= 0 && (e.method == Method::Start || !s.provisional) {
                return None;
            }
            s.tool = i;
            s.provisional = e.method == Method::Start;
            if !e.note.is_empty() {
                s.note = e.note.clone();
            }
            describe(&mut a, e, s.provisional);
        }
        Method::Result => {
            if s.tool < 0 || s.settled {
                return None;
            }
            s.settled = true;
            let tool = &events[s.tool as usize];
            describe(&mut a, tool, false);
            event = web(tool, e);
            a.end = e.now;
            a.duration = Some((e.now - s.start).max(0));
            a.status = if e.declined {
                "declined"
            } else if e.failed {
                "failed"
            } else {
                "completed"
            }
            .into();
        }
        Method::Close => return None,
    }
    a.note = s.note.clone();
    Some(Frame {
        web: event,
        activity: Some(a),
        dropped: false,
    })
}
pub fn activity_stream(events: &[Event]) -> Vec<Frame> {
    let mut out = Vec::new();
    let mut slots = Vec::new();
    let mut index = HashMap::<String, i64>::new();
    let mut notices = 0i64;
    let mut size = 0i64;
    let mut dropped = 0i64;
    for (i, e) in events.iter().enumerate() {
        if e.method == Method::Close {
            break;
        }
        if (e.method == Method::Start || e.method == Method::Use)
            && (!codexact::item_accept(&e.id) || (e.name != "WebSearch" && e.name != "WebFetch"))
        {
            continue;
        }
        let id = if e.method == Method::Notice {
            notices += 1;
            let mut id = String::from("notice:");
            write!(id, "{}", notices).unwrap();
            id
        } else {
            e.id.clone()
        };
        let k = match index.get(&id) {
            Some(&k) => k,
            None => {
                if e.method == Method::Result
                    || e.method == Method::Thinking && e.done
                    || e.method == Method::Note && e.body.trim_matches(whitespace).is_empty()
                {
                    continue;
                }
                let k = slots.len() as i64;
                index.insert(id.clone(), k);
                slots.push(Slot {
                    start: e.now,
                    note: String::new(),
                    tool: -1,
                    settled: false,
                    provisional: false,
                    visible: false,
                    dropped: false,
                });
                k
            }
        };
        let s = &mut slots[k as usize];
        if let Some(mut frame) = apply(events, i as i64, s, id) {
            if !s.visible {
                if size >= 200 {
                    frame.activity = None;
                    if !s.dropped {
                        frame.dropped = true;
                        if dropped < 10000 {
                            s.dropped = true;
                            dropped += 1;
                        }
                    }
                } else {
                    s.visible = true;
                    size += 1;
                }
            }
            if frame.activity.is_some() || frame.web.is_some() || frame.dropped {
                out.push(frame);
            }
        }
    }
    out
}
