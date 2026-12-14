#[path = "../isotime/hand/isotime.rs"]
mod isotime;
use std::cmp::Ordering;

// Only the fields read by this projection. Branch and translated messages
// are opaque stored JSON, forwarded intact without opening their payload.
#[derive(Clone)]
pub struct Turn {
    pub status: Option<String>,
    pub created_at: String,
    pub async_questions: Vec<String>,
}
#[derive(Clone)]
pub struct Queued {
    pub state: String,
}
#[derive(Clone)]
pub struct Compaction {
    pub status: String,
    pub kind: Option<String>,
    pub created_at: String,
}
#[derive(Clone)]
pub struct Delegation {
    pub status: String,
    pub mode: String,
    pub created_at: String,
}
#[derive(Clone)]
pub struct Attention {
    pub kind: String,
    pub at: String,
    pub sync: Option<String>,
}
#[derive(Clone)]
pub struct Schedule {
    pub schedule_id: String,
    pub name: String,
}
#[derive(Clone)]
pub struct Person {
    pub person_id: String,
    pub name: String,
}
#[derive(Clone)]
pub struct Terminal {
    pub state: Option<String>,
    pub started: Option<bool>,
    pub done_at: Option<String>,
}
#[derive(Clone)]
pub struct Folder {
    pub made: bool,
    pub path: Option<String>,
}
#[derive(Clone)]
pub struct SyncData {
    pub conflict_of: Option<String>,
    pub conflict_title: Option<String>,
}
#[derive(Clone)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub temporary: bool,
    pub settings_assistant: Option<String>,
    pub pinned: Option<bool>,
    pub folder_id: Option<String>,
    pub project_id: Option<String>,
    pub tag_id: Option<String>,
    pub no_folder: bool,
    pub project_path: String,
    pub engine: Option<String>,
    pub model: String,
    pub created_at: String,
    pub updated_at: String,
    pub turns: Vec<Turn>,
    pub queue: Vec<Queued>,
    pub compactions: Vec<Compaction>,
    pub delegations: Vec<Delegation>,
    pub chat_folder: Option<Folder>,
    pub worktree_id: Option<String>,
    pub branch: Option<String>,
    pub parent_id: Option<String>,
    pub auto_compact_tokens: Option<i64>,
    pub sync: Option<SyncData>,
    pub scheduled: Option<Schedule>,
    pub approval_override: Option<String>,
    pub run_as: Option<Person>,
    pub imported_source: Option<String>,
    pub terminal: Option<Terminal>,
}
#[derive(Clone)]
pub struct SummaryParts {
    pub comment_count: i64,
    pub sync_foreign: Option<String>,
    pub approval: String,
    pub locked_reason: Option<String>,
    pub locked_i18n: Option<String>,
    pub ending: bool,
    pub source_root: Option<String>,
    pub parent_live: bool,
    pub running: bool,
    pub effective_auto_compact: Option<i64>,
}
#[derive(Clone)]
pub struct Entry {
    pub session: Session,
    pub attention: Vec<Attention>,
    pub parts: SummaryParts,
    pub can_delete: bool,
}
#[derive(Clone)]
pub struct Outcome {
    pub at: String,
    pub answer_only: bool,
}
#[derive(Clone)]
pub struct Scheduled {
    pub schedule_id: String,
    pub name: String,
    pub only_scheduled: Option<bool>,
}
#[derive(Clone)]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub temporary: Option<bool>,
    pub settings_assistant: Option<bool>,
    pub ending: Option<bool>,
    pub pinned: bool,
    pub folder_id: Option<String>,
    pub project_id: Option<String>,
    pub tag_id: Option<String>,
    pub no_folder: Option<bool>,
    pub project_path: String,
    pub engine: String,
    pub model: String,
    pub created_at: String,
    pub updated_at: String,
    pub approval: String,
    pub locked_reason: Option<String>,
    pub locked_i18n: Option<String>,
    pub chat_folder_path: Option<String>,
    pub worktree_id: Option<String>,
    pub source_root: Option<String>,
    pub marks: Marks,
    pub branch: Option<String>,
    pub parent_id: Option<String>,
    pub auto_compact_tokens: Option<i64>,
    pub effective_auto_compact_tokens: Option<i64>,
    pub open_question: Option<bool>,
    pub sync_foreign: Option<String>,
    pub sync_conflict: Option<bool>,
    pub conflict_title: Option<String>,
    pub scheduled: Option<Scheduled>,
    pub approval_override: Option<String>,
    pub run_as: Option<Person>,
    pub comment_count: Option<i64>,
    pub queued: Option<usize>,
    pub held: Option<usize>,
    pub activity: Activity,
    pub from_lair: Option<bool>,
    pub terminal: Option<Terminal>,
}

#[derive(Clone)]
pub struct Marks {
    pub unread: Option<bool>,
    pub asking: Option<bool>,
    pub outcome: Option<Outcome>,
}
#[derive(Clone)]
pub struct Activity {
    pub status: String,
    pub compacting: Option<bool>,
    pub summarizing: Option<bool>,
    pub since: Option<String>,
    pub delegating: Option<usize>,
    pub commands: Option<usize>,
}
fn flag(value: bool) -> Option<bool> {
    value.then_some(true)
}
fn count(n: usize) -> Option<usize> {
    (n != 0).then_some(n)
}
fn present(s: &Option<String>) -> bool {
    s.as_ref().is_some_and(|v| !v.is_empty())
}
fn pinned(s: &Session) -> bool {
    s.pinned.unwrap_or_default()
}
fn compare(a: &Entry, b: &Entry) -> Ordering {
    pinned(&b.session)
        .cmp(&pinned(&a.session))
        .then_with(|| b.session.updated_at.cmp(&a.session.updated_at))
}
fn has_open_question(s: &Session) -> bool {
    s.turns
        .last()
        .is_some_and(|last| !last.async_questions.is_empty())
}

pub fn attention_marks(e: &Entry) -> Marks {
    let mut asking = false;
    let mut conflict = false;
    let mut outcome: Option<usize> = None;
    let mut compared = false;
    let mut latest = None;
    for (i, item) in e.attention.iter().enumerate() {
        if item.kind == "question" {
            asking = true;
        }
        if item.kind == "sync" && item.sync.as_deref() == Some("conflict") {
            conflict = true;
        }
        if !matches!(item.kind.as_str(), "result" | "failed" | "unknown") {
            continue;
        }
        if let Some(j) = outcome {
            if !compared {
                latest = isotime::iso_parse(&e.attention[j].at);
                compared = true;
            }
            let Some(prev) = latest else {
                continue;
            };
            let Some(next) = isotime::iso_parse(&item.at) else {
                continue;
            };
            if next <= prev {
                continue;
            }
            latest = Some(next);
        }
        outcome = Some(i);
    }
    let unread_outcome = outcome.map(|j| {
        let item = &e.attention[j];
        Outcome {
            at: item.at.clone(),
            answer_only: item.kind == "result" && e.attention.len() == 1,
        }
    });

    Marks {
        unread: flag(conflict || unread_outcome.is_some()),
        outcome: unread_outcome,
        asking: flag(asking),
    }
}

fn activity(e: &Entry) -> Activity {
    let s = &e.session;
    let mut status = "idle";
    let mut since: Option<&str> = None;
    if let Some(last) = s.turns.last() {
        status = last.status.as_deref().unwrap_or("idle");
        if matches!(status, "running" | "stopping") {
            since = Some(&last.created_at);
        }
    }
    let mut compacting = false;
    let mut summarizing = false;
    for c in &s.compactions {
        if c.status != "running" {
            continue;
        }
        compacting = true;
        if c.kind.as_deref() == Some("summary") {
            summarizing = true;
        }
        if since.is_none_or(|at| c.created_at.as_str() < at) {
            since = Some(&c.created_at);
        }
    }
    let mut delegating = 0;
    let mut commands = 0;
    for d in &s.delegations {
        if d.status != "running" {
            continue;
        }
        delegating += 1;
        if d.mode == "command" {
            commands += 1;
        }
        if since.is_none_or(|at| d.created_at.as_str() < at) {
            since = Some(&d.created_at);
        }
    }
    Activity {
        status: status.to_owned(),
        compacting: flag(compacting),
        summarizing: flag(summarizing),
        since: since.map(str::to_owned),
        delegating: count(delegating),
        commands: count(commands),
    }
}

fn folder_path(s: &Session) -> Option<String> {
    s.chat_folder.as_ref().and_then(|f| {
        f.path
            .as_ref()
            .filter(|path| f.made && !path.is_empty() && **path == s.project_path)
            .cloned()
    })
}
fn engine_name(s: &Session) -> String {
    s.engine.as_deref().unwrap_or("codex").to_owned()
}
fn schedule(s: &Session, can_delete: bool) -> Option<Scheduled> {
    s.scheduled.as_ref().map(|v| Scheduled {
        schedule_id: v.schedule_id.clone(),
        name: v.name.clone(),
        only_scheduled: flag(can_delete),
    })
}
fn run_as(s: &Session) -> Option<Person> {
    s.run_as.clone()
}
fn terminal_view(s: &Session) -> Option<Terminal> {
    s.terminal.clone()
}
fn when(show: bool, value: &Option<String>) -> Option<String> {
    if show {
        value.clone()
    } else {
        None
    }
}

fn session_summary(e: &Entry) -> Summary {
    let s = &e.session;
    let p = &e.parts;
    let mut queued = 0;
    for q in &s.queue {
        if q.state != "held" {
            queued += 1;
        }
    }
    let marks = attention_marks(e);
    let activity = activity(e);
    let worktree = present(&s.worktree_id);
    Summary {
        id: s.id.clone(),
        title: s.title.clone(),
        temporary: flag(s.temporary),
        settings_assistant: flag(s.settings_assistant.is_some()),
        ending: flag(s.temporary && p.ending),
        pinned: pinned(s),
        folder_id: s.folder_id.clone(),
        project_id: s.project_id.clone(),
        tag_id: s.tag_id.as_ref().filter(|v| !v.is_empty()).cloned(),
        no_folder: flag(s.no_folder),
        project_path: s.project_path.clone(),
        engine: engine_name(s),
        model: s.model.clone(),
        created_at: s.created_at.clone(),
        updated_at: s.updated_at.clone(),
        approval: p.approval.clone(),
        locked_reason: p.locked_reason.clone(),
        locked_i18n: p.locked_i18n.clone(),
        chat_folder_path: folder_path(s),
        worktree_id: when(worktree, &s.worktree_id),
        source_root: when(worktree, &p.source_root),
        marks,
        activity,
        branch: s.branch.clone(),
        parent_id: when(p.parent_live, &s.parent_id),
        auto_compact_tokens: s.auto_compact_tokens,
        effective_auto_compact_tokens: p.effective_auto_compact,
        open_question: flag(has_open_question(s) && !p.running),
        sync_foreign: p.sync_foreign.clone(),
        sync_conflict: flag(s.sync.as_ref().is_some_and(|v| present(&v.conflict_of))),
        conflict_title: s.sync.as_ref().and_then(|v| v.conflict_title.clone()),
        scheduled: schedule(s, e.can_delete),
        approval_override: s
            .approval_override
            .as_ref()
            .filter(|v| !v.is_empty())
            .cloned(),
        run_as: run_as(s),
        comment_count: (p.comment_count != 0).then_some(p.comment_count),
        queued: count(queued),
        held: count(s.queue.len() - queued),
        from_lair: flag(s.imported_source.as_deref() == Some("lair")),
        terminal: terminal_view(s),
    }
}

pub fn snapshot_rows(entries: &[Entry], hide: bool) -> Vec<Summary> {
    let mut order = Vec::new();
    for e in entries {
        if !hide || !e.session.temporary {
            order.push(e);
        }
    }
    order.sort_by(|a, b| compare(a, b));
    let mut rows = Vec::with_capacity(order.len());
    for e in order {
        rows.push(session_summary(e));
    }
    rows
}
