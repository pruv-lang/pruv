use std::collections::HashMap;
#[path = "folderorder.rs"]
mod folderorder;
#[path = "schedmarks.rs"]
mod schedmarks;

#[derive(Clone, Debug)]
pub struct Id {
    pub text: Option<String>,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Input {
    Undefined,
    Null,
    Array,
    Other,
}
#[derive(Clone, Debug)]
pub struct Session {
    pub id: String,
    pub pinned: Option<bool>,
    pub updated_at: String,
    pub temporary: bool,
    pub hidden: bool,
    pub project_path: String,
    pub title: String,
    pub preview: String,
    pub comments: i64,
    pub open_comments: i64,
    pub foreign: bool,
    pub draft: Draft,
}
#[derive(Clone, Debug)]
pub struct Draft {
    pub text: String,
    pub revision: i64,
    pub temporary: Option<bool>,
}
#[derive(Clone, Debug)]
pub struct Status {
    pub path: String,
    pub missing: Option<bool>,
    pub branch: Option<String>,
    pub commit: Option<String>,
    pub worktree: Option<bool>,
}
#[derive(Clone, Debug)]
pub struct SessionFolder {
    pub id: String,
    pub name: String,
    pub path: Option<String>,
    pub auto: Option<bool>,
    pub created_at: String,
    pub order: Option<i64>,
}
#[derive(Clone, Debug)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: String,
    pub has_folders: bool,
    pub folders: Vec<String>,
    pub default_folder_id: Option<String>,
    pub created_at: String,
    pub group_id: Option<String>,
    pub role_policy: Option<String>,
    pub policy_state: Option<String>,
    pub policy_revision: Option<String>,
    pub auto_compact: Option<i64>,
}
#[derive(Clone, Debug)]
pub struct Tag {
    pub id: String,
    pub color: String,
    pub name: Option<String>,
}
#[derive(Clone, Debug)]
pub struct Schedule {
    pub id: String,
    pub name: String,
    pub local: bool,
    pub script: bool,
    pub done: bool,
    pub no_chat: bool,
    pub same: Option<String>,
    pub last: Option<String>,
    pub runs: Vec<String>,
    pub next_at: Option<String>,
    pub paused: bool,
}
#[derive(Clone, Debug)]
pub struct Deps {
    pub sessions: Vec<Session>,
    pub schedules: Vec<Schedule>,
    pub folders: Vec<SessionFolder>,
    pub projects: Vec<Project>,
    pub tags: Vec<Tag>,
    pub workspace: Option<String>,
    pub project_paths: Vec<String>,
    pub statuses: Vec<Status>,
    pub visible_state: String,
    pub hidden_state: String,
}
#[derive(Clone, Debug)]
pub struct Mark {
    pub id: String,
    pub name: String,
    pub same: bool,
    pub next_at: Option<String>,
    pub paused: bool,
}
#[derive(Clone, Debug)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub preview: String,
    pub comments: i64,
    pub marks: Vec<Mark>,
}
#[derive(Clone, Debug)]
pub struct WireError {
    pub code: String,
    pub text: String,
}
#[derive(Clone, Debug)]
pub struct Rows {
    pub rows: Vec<Row>,
    pub missing: Vec<String>,
    pub all: bool,
    pub folders: Vec<SessionFolder>,
    pub projects: Vec<Project>,
    pub tags: Vec<Tag>,
    pub statuses: Vec<Status>,
    pub paths: Vec<String>,
    pub error: Option<WireError>,
}
#[derive(Clone, Debug)]
pub struct Open {
    pub state: String,
    pub row: Option<Row>,
    pub draft: Option<Draft>,
    pub status: Option<Status>,
    pub paths: Vec<String>,
}

fn identifier(s: &str) -> bool {
    if s.len() != 36 {
        return false;
    }
    for (i, &b) in s.as_bytes().iter().enumerate() {
        if matches!(i, 8 | 13 | 18 | 23) {
            if b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}
fn valid(input: Input, ids: &[Id]) -> bool {
    if input == Input::Undefined || input == Input::Null {
        return true;
    }
    if input == Input::Other || ids.len() > 1000 {
        return false;
    }
    for id in ids {
        match &id.text {
            Some(s) if identifier(s) => (),
            _ => return false,
        }
    }
    true
}
fn lookup(by_id: &HashMap<&str, i64>, id: &str, n: i64) -> Option<i64> {
    by_id.get(id).copied().filter(|&i| i >= 0 && i < n)
}
fn present(o: Option<i64>) -> bool {
    o.is_some()
}
fn live_session(d: &Deps, by_id: &HashMap<&str, i64>, id: &str) -> Option<i64> {
    if id.is_empty() {
        return None;
    }
    lookup(by_id, id, d.sessions.len() as i64).filter(|&i| !d.sessions[i as usize].hidden)
}
fn same_id(s: &Schedule) -> &str {
    s.same.as_deref().unwrap_or("")
}
fn last_id(s: &Schedule) -> &str {
    s.last.as_deref().unwrap_or("")
}
struct Bucket {
    items: Vec<Mark>,
}
fn schedule_marks_of(d: &Deps, by_id: &HashMap<&str, i64>) -> HashMap<String, Bucket> {
    let mut marks = HashMap::<String, Bucket>::new();
    for s in &d.schedules {
        if s.local || s.script || s.done || s.no_chat {
            continue;
        }
        let same = same_id(s);
        let last = last_id(s);
        let a = live_session(d, by_id, same);
        let b = if !present(a) {
            live_session(d, by_id, last)
        } else {
            None
        };
        let mut flags = Vec::new();
        let mut run = None;
        if !present(a) && !present(b) {
            for key in &s.runs {
                run = live_session(d, by_id, key);
                flags.push(i64::from(present(run)));
                if present(run) {
                    break;
                }
            }
        }
        let choice = schedmarks::pick(
            !same.is_empty(),
            present(a),
            !last.is_empty(),
            present(b),
            &flags,
            s.done,
            s.no_chat,
        );
        let selected = match choice[0] {
            1 => a,
            2 => b,
            3 => run,
            _ => None,
        };
        let Some(pos) = selected else { continue };
        let id = d.sessions[pos as usize].id.as_str();
        let mark = Mark {
            id: s.id.clone(),
            name: s.name.clone(),
            same: schedmarks::mark_kind(!same.is_empty(), id == same) == 0,
            next_at: s.next_at.clone(),
            paused: s.paused,
        };
        match marks.get_mut(id) {
            Some(list) => list.items.push(mark),
            None => {
                marks.insert(id.to_owned(), Bucket { items: vec![mark] });
            }
        }
    }
    marks
}
fn row(s: &Session, marks: &HashMap<String, Bucket>, listed: bool) -> Row {
    let mut items = Vec::new();
    if let Some(list) = marks.get(&s.id) {
        items.extend_from_slice(&list.items)
    }
    Row {
        id: s.id.clone(),
        title: s.title.clone(),
        preview: s.preview.clone(),
        comments: if listed { s.comments } else { s.open_comments },
        marks: items,
    }
}
fn pinned(v: Option<bool>) -> bool {
    v.unwrap_or(false)
}
fn compare(a: &Session, b: &Session) -> i64 {
    pinned(b.pinned)
        .cmp(&pinned(a.pinned))
        .then_with(|| b.updated_at.cmp(&a.updated_at)) as i64
}
fn clone_folder(f: &SessionFolder) -> SessionFolder {
    f.clone()
}
fn clone_status(s: &Status) -> Status {
    s.clone()
}
fn clone_draft(d: &Draft) -> Draft {
    d.clone()
}
fn ordered_folders(folders: &[SessionFolder]) -> Vec<SessionFolder> {
    let mut keys = Vec::with_capacity(folders.len());
    for f in folders {
        keys.push(folderorder::Folder {
            id: f.id.clone(),
            created_at: f.created_at.clone(),
            order: f.order,
        });
    }
    let order = folderorder::sorted_folders(&keys);
    let mut out = Vec::with_capacity(order.len());
    for &i in &order {
        out.push(clone_folder(&folders[i]))
    }
    out
}
fn empty_rows(all: bool) -> Rows {
    Rows {
        rows: Vec::new(),
        missing: Vec::new(),
        all,
        folders: Vec::new(),
        projects: Vec::new(),
        tags: Vec::new(),
        statuses: Vec::new(),
        paths: Vec::new(),
        error: None,
    }
}
fn base_paths(d: &Deps, folders: &[SessionFolder]) -> Vec<String> {
    let mut paths = Vec::new();
    match &d.workspace {
        Some(path) => paths.push(path.clone()),
        None => paths.push(String::new()),
    }
    for p in &d.project_paths {
        paths.push(p.clone())
    }
    for f in folders {
        let Some(p) = f.path.as_deref() else { continue };
        if !p.is_empty() {
            paths.push(p.to_owned())
        }
    }
    paths
}

pub fn read_remote_rows(input: Input, ids: &[Id], d: &Deps) -> Rows {
    let all = input == Input::Undefined || input == Input::Null;
    let mut out = empty_rows(all);
    if !valid(input, ids) {
        out.error = Some(WireError {
            code: "wireRequests.comments.badRequest".into(),
            text: "잘못된 요청이야.".into(),
        });
        return out;
    }
    let mut by_id = HashMap::new();
    for (k, s) in d.sessions.iter().enumerate() {
        by_id.insert(s.id.as_str(), k as i64);
    }
    let mut chosen = Vec::new();
    if all {
        for s in &d.sessions {
            if !s.temporary {
                chosen.push(s)
            }
        }
        chosen.sort_by(|a, b| compare(a, b).cmp(&0));
    } else {
        for arg in ids {
            let Some(id) = arg.text.as_deref() else {
                continue;
            };
            if let Some(i) = lookup(&by_id, id, d.sessions.len() as i64) {
                let s = &d.sessions[i as usize];
                if !s.temporary {
                    chosen.push(s)
                }
                if !s.hidden {
                    continue;
                }
            }
            out.missing.push(id.to_owned());
        }
    }
    let marks = schedule_marks_of(d, &by_id);
    out.rows = Vec::with_capacity(chosen.len());
    for s in &chosen {
        out.rows.push(row(s, &marks, true))
    }
    if !all {
        return out;
    }
    out.folders = ordered_folders(&d.folders);
    out.projects.extend_from_slice(&d.projects);
    out.tags.extend_from_slice(&d.tags);
    out.paths = base_paths(d, &out.folders);
    for s in &chosen {
        out.paths.push(s.project_path.clone())
    }
    out.statuses.extend_from_slice(&d.statuses);
    out
}
pub fn read_remote_open(arg: &Id, is_temporary: bool, d: &Deps) -> Open {
    let mut out = Open {
        state: String::new(),
        row: None,
        draft: None,
        status: None,
        paths: Vec::new(),
    };
    if let Some(id) = &arg.text {
        if is_temporary {
            out.state = d.hidden_state.clone();
            return out;
        }
        let mut by_id = HashMap::new();
        for (k, s) in d.sessions.iter().enumerate() {
            by_id.insert(s.id.as_str(), k as i64);
        }
        if let Some(i) = lookup(&by_id, id, d.sessions.len() as i64) {
            let s = &d.sessions[i as usize];
            let marks = schedule_marks_of(d, &by_id);
            out.row = Some(row(s, &marks, false));
            out.draft = Some(clone_draft(&s.draft));
            if !s.foreign {
                out.paths.push(s.project_path.clone());
                for st in &d.statuses {
                    if st.path == s.project_path {
                        out.status = Some(clone_status(st));
                        break;
                    }
                }
            }
        }
    }
    out.state = d.visible_state.clone();
    out
}
