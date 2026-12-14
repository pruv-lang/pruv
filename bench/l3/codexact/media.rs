// Each accepted item may emit an activity (or a drop) followed by a separate web or image event.
#[path = "hand/codexact.rs"]
mod core;
pub use self::core::{ActivityState, WebKind, WebStatus};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq)]
pub enum Method {
    Start,
    Complete,
    Close,
}
#[derive(Clone)]
pub struct Hit {
    pub url: String,
    pub title: String,
    pub snippet: String,
}
pub struct Change {
    pub path: String,
    pub moved: String,
    pub kind: String,
    pub diff: String,
}
pub struct Event {
    pub method: Method,
    pub id: String,
    pub ty: String,
    pub status: String,
    pub started: Option<i64>,
    pub completed: Option<i64>,
    pub query: String,
    pub action: String,
    pub action_query: String,
    pub queries: Vec<String>,
    pub url: String,
    pub pattern: String,
    pub results: Vec<Hit>,
    pub path: String,
    pub revised: Option<String>,
    pub old_prompt: String,
    pub saved: Option<String>,
    pub old_saved: String,
    pub changes: Vec<Change>,
}
pub struct Wire {
    pub key: String,
    pub prompt: String,
}
pub struct Stat {
    pub added: usize,
    pub removed: usize,
}
pub struct Activity {
    pub id: String,
    pub started: i64,
    pub completed: Option<i64>,
    pub status: Option<ActivityState>,
    pub kind: String,
    pub title: String,
    pub wire: Option<Wire>,
    pub image_path: String,
    pub detail: String,
    pub truncated: bool,
    pub stat: Option<Stat>,
}
pub struct Web {
    pub id: String,
    pub action: WebKind,
    pub query: String,
    pub url: String,
    pub results: Vec<Hit>,
    pub status: WebStatus,
}
pub struct Image {
    pub id: String,
    pub path: String,
    pub prompt: String,
}
pub struct Frame {
    pub activity: Option<Activity>,
    pub dropped: bool,
    pub web: Option<Web>,
    pub image: Option<Image>,
}

fn at(ms: Option<i64>, now: i64) -> i64 {
    if let Some(v) = ms {
        if v > 0 && v < 8640000000000000 {
            return v;
        }
    }
    now
}
fn add(dst: &mut String, part: &str) {
    if dst.len() + part.len() <= 1099511627776 {
        dst.push_str(part);
    }
}
fn title(s: &str) -> String {
    if s.len() > 1099511627773 {
        return String::new();
    }
    core::title(s)
}
fn shown(e: &Event) -> String {
    if !e.query.is_empty() {
        return title(&e.query);
    }
    if !e.action_query.is_empty() {
        return title(&e.action_query);
    }
    let mut text = String::new();
    for (i, q) in e.queries.iter().enumerate() {
        if i > 0 {
            add(&mut text, ", ");
        }
        add(&mut text, q);
    }
    if text.is_empty() {
        if e.action == "open_page" {
            return title(&e.url);
        }
        if e.action == "find_in_page" {
            add(&mut text, &e.pattern);
            if !text.is_empty() && !e.url.is_empty() {
                add(&mut text, " · ");
            }
            add(&mut text, &e.url);
        }
    }
    title(&text)
}
fn query(s: &str) -> String {
    s[..core::web_cut(s)].to_owned()
}
fn web(e: &Event) -> Option<Web> {
    let k = core::web_kind(&e.action, !e.query.is_empty());
    if !core::web_has_event(k, &e.url) {
        return None;
    }
    let kind = k?;
    let mut results = Vec::new();
    for h in &e.results {
        if !h.url.is_empty() {
            results.push(h.clone());
        }
    }
    let status = core::web_status(e.status == "failed", results.len(), k);
    let mut q = String::new();
    let mut url = String::new();
    if kind == WebKind::Search {
        if !e.action_query.is_empty() {
            q = query(&e.action_query);
        } else if !e.query.is_empty() {
            q = query(&e.query);
        } else if !e.queries.is_empty() {
            q = query(&e.queries[0]);
        }
    } else {
        url = e.url.clone();
        if kind == WebKind::Find {
            q = query(&e.pattern);
        }
    }
    Some(Web {
        id: e.id.clone(),
        action: kind,
        query: q,
        url,
        results,
        status,
    })
}
fn prompt(e: &Event) -> &str {
    e.revised.as_deref().unwrap_or(&e.old_prompt)
}
fn saved(e: &Event) -> &str {
    e.saved.as_deref().unwrap_or(&e.old_saved)
}
fn trim_prompt(s: &str) -> String {
    let trimmed = s.trim_matches(|c: char| c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace()));
    let mut units = 0;
    for (i, c) in trimmed.char_indices() {
        units += c.len_utf16();
        if units > 500 {
            return trimmed[..i].to_owned();
        }
    }
    trimmed.to_owned()
}
fn generated(e: &Event, status: Option<ActivityState>) -> Option<Image> {
    if status != Some(ActivityState::Completed) || saved(e).is_empty() {
        return None;
    }
    Some(Image {
        id: e.id.clone(),
        path: saved(e).to_owned(),
        prompt: trim_prompt(prompt(e)),
    })
}
fn counts(diff: &str) -> Stat {
    let mut added = 0;
    let mut removed = 0;
    for line in diff.split('\n') {
        if line.starts_with('+') && !line.starts_with("+++") {
            added += 1;
        }
        if line.starts_with('-') && !line.starts_with("---") {
            removed += 1;
        }
    }
    Stat { added, removed }
}
fn files(a: &mut Activity, changes: &[Change]) {
    let mut names = Vec::new();
    let mut all = String::new();
    let mut diff = String::new();
    for c in changes {
        if !c.path.is_empty() || !c.moved.is_empty() {
            let mut name = c.path.clone();
            if !c.moved.is_empty() {
                add(&mut name, " → ");
                add(&mut name, &c.moved);
            }
            if !all.is_empty() {
                add(&mut all, ", ");
            }
            add(&mut all, &name);
            names.push(name);
        }
        if !c.diff.is_empty() {
            if !diff.is_empty() {
                add(&mut diff, "\n");
            }
            add(&mut diff, &c.diff);
        }
    }
    a.title = title(&all);
    let mut text = String::new();
    for (i, c) in changes.iter().enumerate() {
        if i > 0 {
            add(&mut text, "\n");
        }
        add(
            &mut text,
            match c.kind.as_str() {
                "add" => "추가 ",
                "delete" => "삭제 ",
                _ => "수정 ",
            },
        );
        if i < names.len() {
            add(&mut text, &names[i]);
        }
    }
    if !diff.is_empty() {
        a.stat = Some(counts(&diff));
        if !text.is_empty() {
            add(&mut text, "\n\n");
        }
        add(&mut text, &diff);
    }
    let end = core::head_len(&text);
    a.truncated = end < text.len();
    a.detail = text[..end].to_owned();
}
fn activity(
    e: &Event,
    started: i64,
    completed: Option<i64>,
    status: Option<ActivityState>,
) -> Activity {
    let mut a = Activity {
        id: e.id.clone(),
        started,
        completed,
        status,
        kind: String::new(),
        title: String::new(),
        wire: None,
        image_path: String::new(),
        detail: String::new(),
        truncated: false,
        stat: None,
    };
    match e.ty.as_str() {
        "webSearch" => {
            a.kind = "web-search".into();
            a.title = shown(e);
        }
        "imageView" => {
            a.kind = "image".into();
            a.title = title(&e.path);
            if !e.path.is_empty() && e.path.encode_utf16().count() <= 4096 && !e.path.contains('\0')
            {
                a.image_path = e.path.clone();
            }
        }
        "imageGeneration" => {
            a.kind = "image".into();
            a.title = "그림 만듦".into();
            let first = title(prompt(e));
            if !first.is_empty() {
                add(&mut a.title, " · ");
                add(&mut a.title, &first);
                a.wire = Some(Wire {
                    key: "wireWork.activity.imageGeneratedPrompt".into(),
                    prompt: first,
                });
            } else {
                a.wire = Some(Wire {
                    key: "wireWork.activity.imageGenerated".into(),
                    prompt: String::new(),
                });
            }
        }
        "fileChange" => {
            a.kind = "file-change".into();
            files(&mut a, &e.changes);
        }
        _ => {
            a.kind = "notice".into();
            if e.method == Method::Complete {
                a.title = "대화 문맥을 압축했어.".into();
                a.wire = Some(Wire {
                    key: "wireWork.activity.compacted".into(),
                    prompt: String::new(),
                });
            } else {
                a.title = "대화 문맥을 압축하고 있어.".into();
                a.wire = Some(Wire {
                    key: "wireWork.activity.compacting".into(),
                    prompt: String::new(),
                });
            }
        }
    }
    a
}
pub fn media_stream(events: &[Event], now: i64) -> Vec<Frame> {
    let mut out = Vec::new();
    let mut entries = HashMap::<String, i64>::new();
    let mut starts = HashMap::<String, i64>::new();
    let mut dropped = HashSet::<String>::new();
    let mut closed = false;
    for e in events {
        if e.method == Method::Close {
            closed = true;
            continue;
        }
        if !core::item_accept(&e.id) {
            continue;
        }
        let done = e.method == Method::Complete;
        if !done && starts.len() < 10000 && !starts.contains_key(&e.id) {
            starts.insert(e.id.clone(), at(e.started, now));
        }
        if !matches!(
            e.ty.as_str(),
            "fileChange" | "imageView" | "imageGeneration" | "contextCompaction" | "webSearch"
        ) {
            continue;
        }
        let status = core::status(&e.status, done);
        let mut f = Frame {
            activity: None,
            dropped: false,
            web: None,
            image: None,
        };
        if !closed {
            let previous = entries.get(&e.id).copied();
            if previous.is_none() && entries.len() >= 200 {
                if !dropped.contains(&e.id) {
                    if dropped.len() < 10000 {
                        dropped.insert(e.id.clone());
                    }
                    f.dropped = true;
                }
            } else {
                let started = previous
                    .or_else(|| starts.get(&e.id).copied())
                    .unwrap_or_else(|| at(e.started.or(e.completed), now));
                if previous.is_none() {
                    entries.insert(e.id.clone(), started);
                }
                f.activity = Some(activity(
                    e,
                    started,
                    done.then(|| at(e.completed, now)),
                    status,
                ));
            }
        }
        if done && e.ty == "webSearch" {
            f.web = web(e);
        }
        if done && e.ty == "imageGeneration" {
            f.image = generated(e, status);
        }
        if f.activity.is_some() || f.dropped || f.web.is_some() || f.image.is_some() {
            out.push(f);
        }
    }
    out
}
