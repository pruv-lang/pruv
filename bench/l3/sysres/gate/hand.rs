use std::collections::{HashMap, HashSet};
// Synchronous transitions over sampled headroom and external session snapshots.
// A timer deadline represents the single scheduled callback. Worker tickets identify promises.
pub struct Item {
    pub request: Request,
    pub via: String,
    pub waiting: bool,
    pub memory: bool,
    pub batch: String,
}
pub struct Session {
    pub parent: bool,
    pub id: String,
    pub queue: Vec<Item>,
}
pub struct Worker {
    pub ticket: i64,
    pub id: String,
    pub setup: String,
}
pub struct Gate {
    pub queued: Vec<String>,
    pub preparing: Vec<String>,
    pub workers: Vec<Worker>,
    pub starts: Vec<i64>,
    pub pressure: Pressure,
    pub wake_sample: Headroom,
    pub wake_at: Option<i64>,
    pub timer: Option<i64>,
    pub closed: bool,
}
pub enum Event {
    Restore,
    Sync(String),
    Admit(String, Item, Vec<Item>, bool),
    FinishPreparation(String),
    Started(String),
    Setup(String, Vec<String>, String, i64),
    SetupDone(String),
    Delegate(String, i64, bool),
    Abort(i64),
    Tick,
    CanWake(String, Item),
    Waiting,
    CancelWorkers,
    Dispose,
}
pub struct Done {
    pub ticket: i64,
    pub ok: bool,
}
pub struct Outcome {
    pub accepted: Option<bool>,
    pub pending: bool,
    pub finished: Vec<Done>,
    pub wake: bool,
    pub ids: Vec<String>,
    pub pressure: Pressure,
    pub count: i64,
    pub timer: Option<i64>,
    pub closed: bool,
}

pub fn new_gate() -> Gate {
    Gate {
        queued: Vec::new(),
        preparing: Vec::new(),
        workers: Vec::new(),
        starts: Vec::new(),
        pressure: Pressure::Unknown,
        wake_sample: Headroom {
            pressure: Pressure::Unknown,
            kernel: Pressure::Unknown,
            limit: 0.0,
            maximum: 0.0,
        },
        wake_at: None,
        timer: None,
        closed: false,
    }
}
fn session(sessions: &[Session], by_id: &HashMap<&str, usize>, id: &str) -> Option<usize> {
    by_id.get(id).copied().filter(|&i| i < sessions.len())
}
fn member(names: &[String], id: &str) -> bool {
    for name in names {
        if name == id {
            return true;
        }
    }
    false
}
fn insert_id(names: &mut Vec<String>, id: &str) {
    if !member(names, id) {
        names.push(id.to_owned());
    }
}
fn forget(names: &mut Vec<String>, id: &str) -> bool {
    for i in 0..names.len() {
        if names[i] == id {
            names.remove(i);
            return true;
        }
    }
    false
}
fn is_waiting(sessions: &[Session], by_id: &HashMap<&str, usize>, id: &str) -> bool {
    if let Some(i) = session(sessions, by_id, id) {
        for entry in &sessions[i].queue {
            if entry.waiting && entry.memory {
                return true;
            }
        }
    }
    false
}
fn prune(g: &mut Gate, sessions: &[Session], by_id: &HashMap<&str, usize>) {
    let mut write = 0;
    for i in 0..g.queued.len() {
        if is_waiting(sessions, by_id, &g.queued[i]) {
            if write < i {
                g.queued.swap(write, i);
            }
            write += 1;
        }
    }
    g.queued.truncate(write);
    if g.queued.is_empty() && g.workers.is_empty() {
        g.timer = None;
    }
}
fn schedule(g: &mut Gate, now: i64) {
    if !g.closed && g.timer.is_none() && (!g.queued.is_empty() || !g.workers.is_empty()) {
        g.timer = Some(now + 4000);
    }
}
fn sync(g: &mut Gate, sessions: &[Session], by_id: &HashMap<&str, usize>, id: &str, now: i64) {
    if is_waiting(sessions, by_id, id) {
        insert_id(&mut g.queued, id);
        schedule(g, now);
    } else {
        if forget(&mut g.queued, id) && g.queued.is_empty() && g.workers.is_empty() {
            g.timer = None;
        }
    }
}
fn count(g: &mut Gate, now: i64) -> i64 {
    if !g.starts.is_empty() && g.starts[0] <= now - 12000 {
        let mut write = 0;
        for read in 0..g.starts.len() {
            let at = g.starts[read];
            if at > now - 12000 {
                g.starts[write] = at;
                write += 1;
            }
        }
        g.starts.truncate(write);
    }
    (g.starts.len() + g.preparing.len()) as i64
}
fn available(g: &mut Gate, h: Headroom, user: bool, now: i64) -> bool {
    g.pressure = h.pressure;
    let n = count(g, now);
    ready(h, user, n as f64, g.closed)
}
fn direct_item(item: &Item, parent: bool) -> bool {
    direct(&item.request, &item.via, parent)
}
fn direct_batch(items: &[Item], spec: &Item, parent: bool) -> bool {
    if items.is_empty() {
        return direct_item(spec, parent);
    }
    for item in items {
        if direct_item(item, parent) {
            return true;
        }
    }
    false
}
fn can_wake(g: &mut Gate, s: &Session, item: &Item, now: i64) -> bool {
    if let Some(at) = g.wake_at {
        if at > now - 1000 {
            let mut user = false;
            if item.batch.is_empty() {
                user = direct_item(item, s.parent);
            } else {
                for peer in &s.queue {
                    if peer.waiting && peer.batch == item.batch && direct_item(peer, s.parent) {
                        user = true;
                        break;
                    }
                }
            }
            return available(g, g.wake_sample, user, now);
        }
    }
    false
}
fn wake_needed(g: &mut Gate, sessions: &[Session], by_id: &HashMap<&str, usize>, now: i64) -> bool {
    for i in 0..g.queued.len() {
        if let Some(j) = session(sessions, by_id, &g.queued[i]) {
            let s = &sessions[j];
            for item in &s.queue {
                if item.waiting {
                    if item.memory && can_wake(g, s, item, now) {
                        return true;
                    }
                    break;
                }
            }
        }
    }
    false
}
fn reserve(g: &mut Gate, setup: &str, now: i64) {
    if !setup.is_empty() {
        insert_id(&mut g.preparing, setup);
    } else {
        g.starts.push(now);
    }
}
fn delegate(
    g: &mut Gate,
    sessions: &[Session],
    by_id: &HashMap<&str, usize>,
    id: &str,
    setup: &str,
    ticket: i64,
    aborted: bool,
    now: i64,
    h: Headroom,
) -> Option<bool> {
    if aborted || g.closed || (setup.is_empty() && session(sessions, by_id, id).is_none()) {
        return Some(false);
    }
    if available(g, h, false, now) {
        reserve(g, setup, now);
        return Some(true);
    }
    g.workers.push(Worker {
        ticket,
        id: id.to_owned(),
        setup: setup.to_owned(),
    });
    schedule(g, now);
    None
}
fn setup_owner<'a>(
    owners: &'a [String],
    sessions: &[Session],
    by_id: &HashMap<&str, usize>,
    key: &'a str,
) -> &'a str {
    for owner in owners {
        if session(sessions, by_id, owner).is_some() {
            return owner;
        }
    }
    key
}
fn finish_workers(
    g: &mut Gate,
    sessions: &[Session],
    by_id: &HashMap<&str, usize>,
    out: &mut Outcome,
    now: i64,
    h: Headroom,
    cancel: bool,
    abort: Option<i64>,
) {
    let mut i = 0;
    while i < g.workers.len() {
        let mut finish = cancel;
        let mut ok = false;
        if let Some(ticket) = abort {
            finish = g.workers[i].ticket == ticket;
        } else if !cancel {
            if g.workers[i].setup.is_empty() && session(sessions, by_id, &g.workers[i].id).is_none()
            {
                finish = true;
            } else if available(g, h, false, now) {
                ok = true;
                finish = true;
            }
        }
        if finish {
            let worker = g.workers.remove(i);
            if ok {
                reserve(g, &worker.setup, now);
            }
            out.finished.push(Done {
                ticket: worker.ticket,
                ok,
            });
        } else {
            i += 1;
        }
    }
}
pub fn advance(
    g: &mut Gate,
    sessions: &[Session],
    event: &Event,
    now: i64,
    h: Headroom,
) -> Outcome {
    let mut out = Outcome {
        accepted: None,
        pending: false,
        finished: Vec::new(),
        wake: false,
        ids: Vec::new(),
        pressure: Pressure::Unknown,
        count: 0,
        timer: None,
        closed: false,
    };
    let mut index = HashMap::new();
    for (i, s) in sessions.iter().enumerate() {
        index.insert(s.id.as_str(), i);
    }
    let by_id = &index;
    match event {
        Event::Restore => {
            let mut prior = HashSet::new();
            for id in &g.queued {
                prior.insert(id.as_str());
            }
            let mut active = g.queued.len();
            let mut pending = Vec::new();
            let mut timer = g.timer;
            for (row, s) in sessions.iter().enumerate() {
                let existed = prior.contains(s.id.as_str());
                if is_waiting(sessions, by_id, &s.id) {
                    if !existed {
                        active += 1;
                        pending.push(row);
                    }
                    if timer.is_none() && !g.closed {
                        timer = Some(now + 4000);
                    }
                } else if existed && active > 0 {
                    active -= 1;
                    if active == 0 && g.workers.is_empty() {
                        timer = None;
                    }
                }
            }
            g.timer = timer;
            for id in pending {
                g.queued.push(sessions[id].id.clone());
            }
        }
        Event::Sync(id) => sync(g, sessions, by_id, id, now),
        Event::Admit(id, spec, queue, recovery) => {
            let mut parent = false;
            if let Some(i) = session(sessions, by_id, id) {
                parent = sessions[i].parent;
            }
            let user = !*recovery && direct_batch(queue, spec, parent);
            let allowed = available(g, h, user, now);
            if allowed && !user {
                insert_id(&mut g.preparing, id);
            }
            out.accepted = Some(allowed);
        }
        Event::FinishPreparation(id) => {
            forget(&mut g.preparing, id);
            sync(g, sessions, by_id, id, now);
        }
        Event::Started(id) => {
            if id.is_empty() || member(&g.preparing, id) {
                reserve(g, "", now);
            }
        }
        Event::Setup(key, owners, owner, ticket) => {
            if !owner.is_empty() && forget(&mut g.preparing, owner) {
                insert_id(&mut g.preparing, key);
                out.accepted = Some(true);
            } else {
                let id = setup_owner(owners, sessions, by_id, key);
                out.accepted = delegate(g, sessions, by_id, id, key, *ticket, false, now, h);
                out.pending = out.accepted.is_none();
            }
        }
        Event::SetupDone(key) => {
            forget(&mut g.preparing, key);
        }
        Event::Delegate(id, ticket, aborted) => {
            out.accepted = delegate(g, sessions, by_id, id, "", *ticket, *aborted, now, h);
            out.pending = out.accepted.is_none();
        }
        Event::Abort(ticket) => {
            finish_workers(g, sessions, by_id, &mut out, now, h, false, Some(*ticket))
        }
        Event::Tick => {
            prune(g, sessions, by_id);
            if let Some(deadline) = g.timer {
                if now >= deadline && !g.closed {
                    g.timer = None;
                    finish_workers(g, sessions, by_id, &mut out, now, h, false, None);
                    g.pressure = h.pressure;
                    g.wake_sample = h;
                    g.wake_at = Some(now);
                    if h.pressure != Pressure::Critical {
                        out.wake = wake_needed(g, sessions, by_id, now);
                    }
                    schedule(g, now);
                }
            }
        }
        Event::CanWake(id, item) => {
            let mut allowed = false;
            if let Some(i) = session(sessions, by_id, id) {
                allowed = can_wake(g, &sessions[i], item, now);
            }
            out.accepted = Some(allowed);
        }
        Event::Waiting => {}
        Event::CancelWorkers => finish_workers(g, sessions, by_id, &mut out, now, h, true, None),
        Event::Dispose => {
            g.closed = true;
            g.timer = None;
            finish_workers(g, sessions, by_id, &mut out, now, h, true, None);
            g.queued.clear();
        }
    }
    prune(g, sessions, by_id);
    for id in &g.queued {
        out.ids.push(id.clone());
    }
    for worker in &g.workers {
        insert_id(&mut out.ids, &worker.id);
    }
    if !out.ids.is_empty() {
        out.pressure = g.pressure;
    }
    out.count = count(g, now);
    out.timer = g.timer;
    out.closed = g.closed;
    out
}

pub struct WireText {
    pub key: String,
}
pub struct MemoryWait {
    pub session_id: String,
    pub memory: bool,
    pub title: String,
    pub admin: String,
    pub title_i18n: WireText,
}
pub fn memory_wait(id: &str, translated: &str) -> MemoryWait {
    MemoryWait {
        session_id: id.to_owned(),
        memory: true,
        title: translated.to_owned(),
        admin: translated.to_owned(),
        title_i18n: WireText {
            key: "wireWork.wait.memory".to_owned(),
        },
    }
}
