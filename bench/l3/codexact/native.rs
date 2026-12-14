// Child model hints affect the activity title only. This stream emits card updates and observations.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum State {
    Starting,
    Running,
    Completed,
    Failed,
    Interrupted,
    Closed,
    Unconfirmed,
}
pub struct Spawn {
    pub present: bool,
    pub parent_snake: Option<String>,
    pub parent_camel: String,
    pub path_snake: Option<String>,
    pub path_camel: Option<String>,
}
pub struct Message {
    pub ty: String,
    pub phase: String,
    pub text: String,
}
pub struct Turn {
    pub items: Vec<Message>,
}
pub struct Receiver {
    pub id: String,
    pub status: String,
    pub message: String,
}
pub struct Event {
    pub method: String,
    pub thread_id: String,
    pub id: String,
    pub ty: String,
    pub kind: String,
    pub tool: String,
    pub text: String,
    pub phase: String,
    pub status: String,
    pub done: bool,
    pub model: String,
    pub effort: String,
    pub path: String,
    pub to_model: String,
    pub parent: Option<String>,
    pub camel: Spawn,
    pub snake: Spawn,
    pub start: i64,
    pub end: i64,
    pub data: Vec<Turn>,
    pub receivers: Vec<String>,
    pub states: Vec<Receiver>,
}
#[derive(Clone)]
pub struct Agent {
    pub id: String,
    pub state: State,
    pub started: i64,
    pub completed: i64,
    pub task: String,
    pub requested_model: String,
    pub requested_effort: String,
    pub call_id: String,
    pub path: String,
    pub parent: String,
    pub configured_model: String,
    pub configured_effort: String,
    pub model: String,
    pub answer: String,
    pub cut: bool,
    pub error: String,
}
pub struct Notice {
    pub agent: Agent,
    pub first: bool,
    pub ended: bool,
}
struct Slot {
    agent: Agent,
    notified: bool,
}

fn at(ms: i64, now: i64) -> i64 {
    if ms > 0 && ms < 8640000000000000 {
        ms
    } else {
        now
    }
}
fn valid(id: &str) -> bool {
    !id.is_empty() && id.len() <= 800 && id.encode_utf16().count() <= 200
}
fn terminal(s: State) -> bool {
    matches!(s, State::Completed | State::Failed | State::Interrupted)
}
fn mapped(s: &str) -> Option<State> {
    match s {
        "pendingInit" => Some(State::Starting),
        "running" => Some(State::Running),
        "completed" => Some(State::Completed),
        "errored" => Some(State::Failed),
        "interrupted" => Some(State::Interrupted),
        "shutdown" => Some(State::Closed),
        _ => None,
    }
}
fn trim(s: &str) -> &str {
    let (mut lo, mut hi) = (0, 0);
    for (i, c) in s.char_indices() {
        if c != '\u{feff}' && (c == '\u{85}' || !c.is_whitespace()) {
            if hi == 0 {
                lo = i;
            }
            hi = i + c.len_utf8();
        }
    }
    &s[lo..hi]
}
fn prefix(s: &str, limit: usize) -> &str {
    let mut count = 0;
    for (i, c) in s.char_indices() {
        count += c.len_utf16();
        if count > limit {
            return &s[..i];
        }
    }
    s
}
fn lookup(slots: &[Slot], id: &str) -> usize {
    for (i, slot) in slots.iter().enumerate() {
        if slot.agent.id == id {
            return i;
        }
    }
    slots.len()
}
fn fresh(id: &str, start: i64) -> Slot {
    Slot {
        agent: Agent {
            id: id.into(),
            state: State::Starting,
            started: start,
            completed: 0,
            task: String::new(),
            requested_model: String::new(),
            requested_effort: String::new(),
            call_id: String::new(),
            path: String::new(),
            parent: String::new(),
            configured_model: String::new(),
            configured_effort: String::new(),
            model: String::new(),
            answer: String::new(),
            cut: false,
            error: String::new(),
        },
        notified: false,
    }
}
fn assign(dst: &mut String, value: &str) -> bool {
    if value.is_empty() || value == dst {
        return false;
    }
    *dst = value.to_owned();
    true
}
fn answer(a: &mut Agent, body: &str) -> bool {
    let kept = prefix(body, 200000);
    let cut = kept.len() < body.len();
    let changed = assign(&mut a.answer, kept) || cut != a.cut;
    a.cut = cut;
    changed
}
fn transition(slot: &mut Slot, s: State, force: bool, end: i64) -> bool {
    let a = &mut slot.agent;
    let prev = a.state;
    let mut changed = false;
    if force {
        if terminal(prev) || prev == State::Closed || prev == State::Unconfirmed {
            a.completed = 0;
            a.error = String::new();
            a.answer = String::new();
            a.cut = false;
            slot.notified = false;
        }
    } else if s == State::Closed || terminal(s) {
        if s == State::Closed && terminal(prev) {
            return false;
        }
        changed = a.completed != end;
        a.completed = end;
        if s == State::Completed && !a.error.is_empty() {
            a.error = String::new();
            changed = true;
        }
    } else if terminal(prev)
        || prev == State::Closed
        || prev == State::Unconfirmed
        || (s == State::Starting && prev == State::Running)
    {
        return false;
    }
    a.state = s;
    changed || s != prev
}
fn parent(e: &Event) -> &str {
    if e.method == "childRead" {
        if let Some(p) = &e.parent {
            return p;
        }
    }
    let spawn = if e.camel.present { &e.camel } else { &e.snake };
    spawn.parent_snake.as_deref().unwrap_or(&spawn.parent_camel)
}
fn path(e: &Event) -> &str {
    let spawn = if e.camel.present { &e.camel } else { &e.snake };
    spawn
        .path_snake
        .as_deref()
        .or(spawn.path_camel.as_deref())
        .unwrap_or(&e.path)
}
fn collab(slot: &mut Slot, e: &Event, end: i64) -> bool {
    let a = &mut slot.agent;
    let mut changed = false;
    if e.tool == "spawnAgent" {
        changed |= assign(&mut a.task, prefix(&e.text, 20000));
        changed |= assign(&mut a.requested_model, &e.model);
        changed |= assign(&mut a.requested_effort, &e.effort);
        changed |= assign(&mut a.call_id, &e.id);
    }
    for r in &e.states {
        if r.id != a.id {
            continue;
        }
        if let Some(state) = mapped(&r.status) {
            let body = trim(&r.message);
            if state == State::Completed && !body.is_empty() {
                if a.answer.is_empty() {
                    changed |= answer(a, body);
                }
                slot.notified = true;
            }
            if state == State::Failed || state == State::Interrupted {
                changed |= assign(&mut a.error, prefix(body, 500));
            }
            changed |= transition(slot, state, false, end);
        }
        break;
    }
    changed
}
fn patch(slot: &mut Slot, e: &Event, now: i64) -> bool {
    let a = &mut slot.agent;
    let mut changed = false;
    match e.method.as_str() {
        "item" => {
            let end = at(e.end, now);
            if e.ty == "collabAgentToolCall" {
                return collab(slot, e, end);
            }
            changed |= assign(&mut a.path, &e.path);
            if e.kind == "started" && a.call_id.is_empty() {
                a.call_id = e.id.clone();
                a.call_id.push_str(":started");
                changed = true;
            }
            let state = match e.kind.as_str() {
                "started" => State::Starting,
                "completed" => State::Completed,
                "interrupted" => State::Interrupted,
                _ => return changed,
            };
            changed |= transition(slot, state, false, end);
        }
        "childThread" | "childRead" => {
            changed |= assign(&mut a.parent, parent(e));
            if e.method == "childThread" {
                changed |= assign(&mut a.path, path(e));
            }
            changed |= assign(&mut a.configured_model, &e.model);
            changed |= assign(&mut a.configured_effort, &e.effort);
        }
        "childTurn" => {
            if !e.done {
                return transition(slot, State::Running, true, now);
            }
            let state = match e.status.as_str() {
                "completed" => State::Completed,
                "failed" => State::Failed,
                _ => State::Interrupted,
            };
            if state != State::Completed {
                changed |= assign(&mut a.error, prefix(trim(&e.text), 500));
            }
            changed |= transition(slot, state, false, now);
        }
        "childMessage" => {
            slot.notified = true;
            changed = answer(a, trim(&e.text));
        }
        "childRerouted" => changed = assign(&mut a.model, &e.to_model),
        "childLastTurn" => {
            if slot.notified || e.data.is_empty() {
                return false;
            }
            for m in e.data[0].items.iter().rev() {
                if m.ty == "agentMessage" && m.phase != "commentary" {
                    let body = trim(&m.text);
                    if !body.is_empty() {
                        return answer(a, body);
                    }
                }
            }
        }
        _ => {}
    }
    changed
}
fn apply(slots: &mut Vec<Slot>, out: &mut Vec<Notice>, e: &Event, id: &str, root: &str, now: i64) {
    if !valid(id) {
        return;
    }
    let i = lookup(slots, id);
    let first = i == slots.len();
    if first && i >= 10 {
        return;
    }
    match e.method.as_str() {
        "item" => {
            if e.ty == "subAgentActivity"
                && (id == root || e.path == "/root" || (e.kind != "started" && first))
            {
                return;
            }
        }
        "childThread" | "childRead" => {
            let p = parent(e);
            if e.method == "childRead" {
                if first || e.id != id {
                    return;
                }
            } else if id == root {
                return;
            }
            if (first || e.method == "childRead")
                && (p.is_empty() || (p != root && lookup(slots, p) == slots.len()))
            {
                return;
            }
        }
        "childTurn" => {
            if e.done && !matches!(e.status.as_str(), "failed" | "completed" | "interrupted") {
                return;
            }
        }
        "childMessage" => {
            if e.phase == "commentary" || trim(&e.text).is_empty() {
                return;
            }
        }
        "childRerouted" => {
            if e.to_model.is_empty() {
                return;
            }
        }
        "childLastTurn" => {
            if first {
                return;
            }
        }
        _ => return,
    }
    if first {
        slots.push(fresh(id, at(e.start, now)));
    }
    if let Some(slot) = slots.get_mut(i) {
        let prev = slot.agent.state;
        if patch(slot, e, now) || first {
            out.push(Notice {
                agent: slot.agent.clone(),
                first,
                ended: prev != slot.agent.state && terminal(slot.agent.state),
            });
        }
    }
}
pub fn native_stream(events: &[Event], root: &str, now: i64) -> Vec<Notice> {
    let mut slots = Vec::<Slot>::new();
    let mut out = Vec::new();
    for e in events {
        if e.method == "close" {
            for slot in &mut slots {
                if matches!(slot.agent.state, State::Starting | State::Running) {
                    slot.agent.state = State::Unconfirmed;
                    out.push(Notice {
                        agent: slot.agent.clone(),
                        first: false,
                        ended: false,
                    });
                }
            }
            break;
        } else if e.method == "item" {
            if !valid(&e.id) {
                continue;
            }
            if e.ty == "collabAgentToolCall" {
                for id in &e.receivers {
                    apply(&mut slots, &mut out, e, id, root, now);
                }
            } else if e.ty == "subAgentActivity" {
                apply(&mut slots, &mut out, e, &e.thread_id, root, now);
            }
        } else if e.method == "childThread" {
            apply(&mut slots, &mut out, e, &e.id, root, now);
        } else {
            apply(&mut slots, &mut out, e, &e.thread_id, root, now);
        }
    }
    out
}
