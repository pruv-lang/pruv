use crate::Limits;
use crate::{
    data::*,
    exports,
    json::{self, JsonDocument},
    window,
};
pub struct Listing {
    pub thread: String,
    pub title: String,
    pub updated: String,
    pub path: String,
    pub entry: String,
    pub origin: String,
    pub size: i64,
    pub messages: i64,
    pub open: bool,
}
pub struct Import {
    pub list_error: String,
    pub list: Vec<Listing>,
    pub read: Record,
}
fn listing(thread: &str, title: String, updated: String) -> Listing {
    Listing {
        thread: copy(thread),
        title,
        updated,
        path: String::new(),
        entry: String::new(),
        origin: String::new(),
        size: -1,
        messages: -1,
        open: false,
    }
}
fn reject(code: &str) -> Import {
    Import {
        list_error: String::new(),
        list: vec![],
        read: fail(code),
    }
}
fn codex_list(d: &JsonDocument) -> Vec<Listing> {
    let mut list = Vec::new();
    let root = field(d, 0, "list");
    let mut rows = field(d, root, "data");
    if kind(d, rows) != 5 {
        rows = field(d, root, "threads")
    }
    let mut at = first(d, rows);
    for _ in 0..50 {
        if at < 0 {
            break;
        }
        let id = get(d, at, "id");
        if valid(&id) {
            let mut name = get(d, at, "name");
            if name.trim().is_empty() {
                name = get(d, at, "preview")
            }
            let mut item = listing(&id, line(&name), iso(d, field(d, at, "updatedAt")));
            item.path = get(d, at, "path");
            let o = field(d, at, "originator");
            if kind(d, o) == 4 {
                item.origin = copy(if text(d, o).starts_with("lair") {
                    "lair"
                } else {
                    "other"
                })
            }
            list.push(item);
        }
        at = next(d, at);
    }
    list
}
fn open_export(b: &[u8], fallback: &str, lim: Limits) -> Record {
    if b.len() > 33554432 {
        let mut r = fail("");
        r.omitted = true;
        r.title = copy(fallback);
        return r;
    }
    let mut end = b.len();
    while end > 0 && matches!(b[end - 1], 9 | 10 | 13 | 32) {
        end -= 1
    }
    match json::parse_json(&b[..end]) {
        Some(d) => exports::opencode(&d, fallback, lim),
        None => fail("read-failed"),
    }
}
fn open_row(d: &JsonDocument, b: &[u8], folder: &str, thread: &str, now: i64, lim: Limits) -> Import {
    let dir = get(d, 0, "directory");
    let messages = num(d, field(d, 0, "messages"), 0);
    if !is(d, 0, "id", thread)
        || kind(d, field(d, 0, "parent_id")) > 0
        || kind(d, field(d, 0, "time_archived")) > 0
        || messages < 1
        || dir.is_empty()
        || !same_folder(&dir, folder)
    {
        return reject("not-found");
    }
    let time = field(d, 0, "time_updated");
    let mut ms = num(d, time, 0);
    if kind(d, time) == 4 {
        if let Ok(n) = text(d, time).trim().parse::<i64>() {
            ms = n
        }
    }
    let mut item = listing(
        thread,
        exports::clean(&get(d, 0, "title")),
        if ms > 0 { iso(d, time) } else { String::new() },
    );
    item.messages = messages;
    item.open = ms > 0 && ms > now - 120000;
    let read = open_export(b, &item.title, lim);
    let base = folder.trim_end_matches('/');
    let mut list = vec![];
    if dir == base || dir.strip_suffix('/') == Some(base) {
        list.push(item)
    }
    Import {
        list_error: String::new(),
        list,
        read,
    }
}
fn grok_item(
    d: &JsonDocument,
    folder: &str,
    thread: &str,
    path: &str,
    active: bool,
) -> Option<Listing> {
    let info = field(d, 0, "info");
    if !is(d, info, "id", thread) || !same_folder(&get(d, info, "cwd"), folder) {
        return None;
    }
    let mut name = get(d, 0, "generated_title");
    if name.trim().is_empty() {
        name = get(d, 0, "session_summary")
    }
    let mut item = listing(thread, line(&name), iso(d, field(d, 0, "updated_at")));
    item.open = active;
    item.path = copy(path);
    item.messages = num(d, field(d, 0, "num_chat_messages"), -1);
    Some(item)
}
fn grok(
    d: &JsonDocument,
    b: &[u8],
    folder: &str,
    thread: &str,
    path: &str,
    active: bool,
    lim: Limits,
) -> Import {
    let Some(item) = grok_item(d, folder, thread, path, active) else {
        return reject("not-found");
    };
    let read = window::read(
        b,
        "grok",
        copy(&item.title),
        copy(get(d, 0, "current_model_id").trim()),
        lim,
    );
    Import {
        list_error: String::new(),
        list: vec![item],
        read,
    }
}
fn file_item(
    qwen: bool,
    head: &window::Edge,
    b: &[u8],
    thread: &str,
    path: &str,
    mtime: i64,
    now: i64,
    active: bool,
    size: i64,
    head_cap: usize,
) -> Option<Listing> {
    if !qwen || !head.title.is_empty() || b.len() > head_cap {
        let tail = window::edge(b, qwen, true, head_cap);
        let mut item = listing(
            thread,
            if tail.title.is_empty() {
                copy(&head.title)
            } else {
                tail.title
            },
            if tail.at.is_empty() {
                millis(mtime)
            } else {
                tail.at
            },
        );
        item.path = copy(path);
        item.size = size;
        item.entry = head.entry.clone();
        item.open = active || qwen && mtime > now - 120000;
        return Some(item);
    }
    None
}
fn file(
    engine: &str,
    b: &[u8],
    folder: &str,
    thread: &str,
    path: &str,
    mtime: i64,
    now: i64,
    active: bool,
    size: i64,
    lim: Limits,
) -> Import {
    let qwen = engine == "qwen";
    let head = window::edge(b, qwen, false, lim.head as usize);
    if head.has_cwd && !same_folder(&head.cwd, folder) {
        return reject("not-found");
    }
    let mut list = vec![];
    if let Some(item) = file_item(qwen, &head, b, thread, path, mtime, now, active, size, lim.head as usize) {
        list.push(item);
    }
    let read = window::read(
        b,
        engine,
        if qwen { head.title } else { String::new() },
        String::new(),
        lim,
    );
    Import {
        list_error: String::new(),
        list,
        read,
    }
}
pub fn inspect(
    engine: &str,
    b: &[u8],
    meta: &[u8],
    activity: &[u8],
    live_pid: i64,
    folder: &str,
    thread: &str,
    path: &str,
    mtime: i64,
    now: i64,
    size: i64,
    lim: Limits,
) -> Import {
    if !valid(thread) {
        return reject("not-found");
    }
    let active = active_thread(engine, activity, live_pid, thread);
    match engine {
        "claude" | "qwen" => file(engine, b, folder, thread, path, mtime, now, active, size, lim),
        "codex" => match json::parse_json(b) {
            Some(d) => {
                let root = field(&d, 0, "list");
                let read = exports::codex(&d, folder, lim);
                if kind(&d, field(&d, root, "rpcError")) == 6 {
                    return Import {
                        list_error: copy("codex-unsupported"),
                        list: vec![],
                        read,
                    };
                }
                Import {
                    list_error: String::new(),
                    list: codex_list(&d),
                    read,
                }
            }
            None => reject("read-failed"),
        },
        "grok" if meta.len() > 65536 => reject("not-found"),
        _ => match json::parse_json(meta) {
            Some(d) if engine == "grok" => grok(&d, b, folder, thread, path, active, lim),
            Some(d) if engine == "opencode" => open_row(&d, b, folder, thread, now, lim),
            _ => reject("not-found"),
        },
    }
}
fn active_thread(engine: &str, activity: &[u8], live_pid: i64, thread: &str) -> bool {
    if activity.is_empty() || activity.len() > 65536 || engine == "claude" && activity.len() > 16384
    {
        return false;
    }
    let Some(d) = json::parse_json(activity) else {
        return false;
    };
    if engine == "claude" {
        return live_pid > 0
            && num(&d, field(&d, 0, "pid"), 0) == live_pid
            && is(&d, 0, "sessionId", thread);
    }
    if engine != "grok" {
        return false;
    }
    let mut i = first(&d, 0);
    while i >= 0 {
        let mut id = i;
        if kind(&d, id) != 4 {
            id = field(&d, i, "id")
        }
        if kind(&d, id) != 4 {
            id = field(&d, i, "sessionId")
        }
        if kind(&d, id) != 4 {
            id = field(&d, i, "session_id")
        }
        if text(&d, id) == thread {
            return true;
        }
        i = next(&d, i);
    }
    false
}
struct Candidate {
    row: i64,
    mtime: i64,
    thread: String,
    path: String,
}
fn newest(a: &Candidate, b: &Candidate) -> std::cmp::Ordering {
    b.mtime.cmp(&a.mtime)
}
fn updated_first(a: &Listing, b: &Listing) -> std::cmp::Ordering {
    if a.updated.is_empty() || b.updated.is_empty() {
        return std::cmp::Ordering::Equal;
    }
    b.updated.cmp(&a.updated)
}
pub fn directory(input: &[u8], folder: &str, now: i64, lim: Limits) -> Vec<Listing> {
    let Some(d) = json::parse_json(input) else {
        return vec![];
    };
    rows(&d, folder, now, lim)
}
fn rows(d: &JsonDocument, folder: &str, now: i64, lim: Limits) -> Vec<Listing> {
    let mut list = vec![];
    let engine = get(d, 0, "engine");
    let base = get(d, 0, "base");
    let is_grok = engine == "grok";
    let qwen = engine == "qwen";
    let mut files = vec![];
    let mut row = first(d, field(d, 0, "entries"));
    while row >= 0 {
        let name = get(d, row, "name");
        if is_grok || name.ends_with(".jsonl") {
            let thread = name[..if is_grok { name.len() } else { name.len() - 6 }].to_owned();
            if valid(&thread) {
                let path = base.clone() + "/" + &name;
                let mtime = num(d, field(d, row, "mtime"), 0);
                files.push(Candidate {
                    row,
                    mtime,
                    thread,
                    path,
                });
            }
        }
        row = next(d, row);
    }
    if !is_grok {
        files.sort_by(newest);
    }
    for (i, f) in files.iter().enumerate() {
        if !is_grok && (list.len() == 50 || (!qwen && i == 50)) {
            break;
        }
        let raw = get(d, f.row, "content");
        let b = raw.as_bytes();
        if is_grok {
            if b.len() > 65536 {
                continue;
            }
            if let Some(summary) = json::parse_json(b) {
                if let Some(item) = grok_item(&summary, folder, &f.thread, &f.path, false) {
                    list.push(item)
                }
            }
        } else {
            let head = window::edge(b, qwen, false, lim.head as usize);
            if head.has_cwd && !same_folder(&head.cwd, folder) {
                continue;
            }
            if let Some(item) = file_item(
                qwen,
                &head,
                b,
                &f.thread,
                &f.path,
                f.mtime,
                now,
                false,
                b.len() as i64,
                lim.head as usize,
            ) {
                list.push(item)
            }
        }
    }
    if is_grok {
        list.sort_by(updated_first)
    }
    list.truncate(50);
    list
}
