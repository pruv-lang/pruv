use crate::data::*;
use crate::Limits;
use crate::json::JsonDocument;
use std::collections::HashMap;

struct Task {
    id: String,
    text: String,
    status: String,
}

struct Change {
    id: String,
    subject: String,
    has_subject: bool,
    status: String,
    has_status: bool,
    deleted: bool,
}

enum Action {
    Write(Vec<Task>),
    Create(String),
    Update(Change),
}

struct Waiting {
    action: Action,
}

pub struct Tracker {
    waiting: HashMap<String, Waiting>,
    tasks: Vec<Task>,
    broken: bool,
    at: String,
}

fn space_len(s: &str, i: usize) -> usize {
    let b = s.as_bytes();
    if i >= b.len() {
        return 0;
    }
    let c = b[i];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 194 && i + 1 < b.len() && b[i + 1] == 160 {
        return 2;
    }
    if b.len() - i < 3 {
        return 0;
    }
    let x = b[i + 1];
    let y = b[i + 2];
    if c == 226 {
        if x == 128 && ((y >= 128 && y <= 138) || y == 168 || y == 169 || y == 175) {
            return 3;
        }
        if x == 129 && y == 159 {
            return 3;
        }
    }
    if (c == 225 && x == 154 && y == 128)
        || (c == 227 && x == 128 && y == 128)
        || (c == 239 && x == 187 && y == 191)
    {
        return 3;
    }
    0
}

fn skip_space(s: &str, start: usize) -> usize {
    let mut i = start;
    while i < s.len() {
        let w = space_len(s, i);
        if w == 0 {
            return i;
        }
        i += w;
    }
    i
}

fn trim(s: &str) -> &str {
    let lo = skip_space(s, 0);
    let mut hi = s.len();
    while hi > lo {
        let mut w = 1;
        while w <= 3 && w <= hi - lo {
            if space_len(s, hi - w) == w {
                break;
            }
            w += 1;
        }
        if w > 3 || w > hi - lo {
            break;
        }
        hi -= w;
    }
    &s[lo..hi]
}

fn same(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a.as_bytes()[i] != b.as_bytes()[i] {
            return false;
        }
        i += 1;
    }
    true
}

fn status_of(d: &JsonDocument<'_>, id: i64) -> String {
    if is(d, id, "status", "pending")
        || is(d, id, "status", "in_progress")
        || is(d, id, "status", "completed")
    {
        return get(d, id, "status");
    }
    String::new()
}

fn add_item(plan: &mut Plan, raw: &str, status: &str, lim: Limits) {
    let value = trim(raw);
    if value.is_empty() {
        return;
    }
    if plan.items.len() as i64 >= lim.items {
        plan.more += 1;
        return;
    }
    plan.items.push(Item {
        text: short(value, lim.text),
        status: copy(status),
    });
}

fn fit(tasks: &Vec<Task>, at: &str, lim: Limits) -> Plan {
    let mut plan = empty_plan();
    let mut i = 0;
    while i < tasks.len() {
        add_item(&mut plan, &tasks[i].text, &tasks[i].status, lim);
        i += 1;
    }
    if !plan.items.is_empty() {
        plan.at = copy(at);
    }
    plan
}

fn read_todos(d: &JsonDocument<'_>, todos: i64) -> Vec<Task> {
    let mut tasks = Vec::new();
    if kind(d, todos) != 5 {
        return tasks;
    }
    let mut i = first(d, todos);
    while i >= 0 {
        if kind(d, i) == 6 {
            let content = field(d, i, "content");
            if kind(d, content) == 4 {
                tasks.push(Task {
                    id: String::new(),
                    text: text(d, content),
                    status: status_of(d, i),
                });
            }
        }
        i = next(d, i);
    }
    tasks
}

fn codex_line(s: &str) -> &str {
    let value = trim(s);
    let b = value.as_bytes();
    if b.is_empty() {
        return value;
    }
    let mut i = 0;
    if b[0] == 45 || b[0] == 42 {
        i = 1;
    } else {
        while i < b.len() && b[i] >= 48 && b[i] <= 57 {
            i += 1;
        }
        if i == 0 || i == b.len() || b[i] != 46 {
            return value;
        }
        i += 1;
    }
    if space_len(value, i) == 0 {
        return value;
    }
    &value[skip_space(value, i)..]
}

pub fn codex_plan(text: &str, at: &str, lim: Limits) -> Plan {
    let mut plan = empty_plan();
    let b = text.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] == 10 {
            add_item(&mut plan, codex_line(&text[start..i]), "", lim);
            start = i + 1;
        }
        i += 1;
    }
    add_item(&mut plan, codex_line(&text[start..]), "", lim);
    if !plan.items.is_empty() {
        plan.at = copy(at);
    }
    plan
}

fn part_todos(d: &JsonDocument<'_>, part: i64, qwen: bool) -> i64 {
    if kind(d, part) != 6 {
        return -1;
    }
    if qwen {
        let call = field(d, part, "functionCall");
        if kind(d, call) != 6 || !is(d, call, "name", "todo_write") {
            return -1;
        }
        let args = field(d, call, "args");
        if kind(d, args) != 6 {
            return -1;
        }
        return field(d, args, "todos");
    }
    if !is(d, part, "type", "tool") || !is(d, part, "tool", "todowrite") {
        return -1;
    }
    let state = field(d, part, "state");
    if kind(d, state) != 6 || is(d, state, "status", "error") {
        return -1;
    }
    let input = field(d, state, "input");
    if kind(d, input) != 6 {
        return -1;
    }
    field(d, input, "todos")
}

pub fn parts_plan(plan: &mut Plan, d: &JsonDocument<'_>, parts: i64, at: &str, qwen: bool, lim: Limits) {
    if kind(d, parts) != 5 {
        return;
    }
    let mut selected = -1;
    let mut i = first(d, parts);
    while i >= 0 {
        let todos = part_todos(d, i, qwen);
        if kind(d, todos) == 5 {
            selected = todos;
        }
        i = next(d, i);
    }
    if selected >= 0 {
        let tasks = read_todos(d, selected);
        *plan = fit(&tasks, at, lim);
    }
}

pub fn tracker() -> Tracker {
    Tracker {
        waiting: HashMap::new(),
        tasks: Vec::new(),
        broken: false,
        at: String::new(),
    }
}

fn task_index(t: &Tracker, id: &str) -> i64 {
    // Empty IDs denote TodoWrite entries, which have no task ID.
    if id.is_empty() {
        return -1;
    }
    let mut i = 0;
    while i < t.tasks.len() {
        if same(&t.tasks[i].id, id) {
            return i as i64;
        }
        i += 1;
    }
    -1
}

fn remember(t: &mut Tracker, id: String, call: Waiting) {
    t.waiting.insert(id, call);
}

fn tool_use(t: &mut Tracker, d: &JsonDocument<'_>, block: i64) {
    if kind(d, block) != 6 || !is(d, block, "type", "tool_use") {
        return;
    }
    let id = field(d, block, "id");
    if kind(d, id) != 4 {
        return;
    }
    let mut input = field(d, block, "input");
    if kind(d, input) != 6 {
        input = -1;
    }
    if is(d, block, "name", "TodoWrite") {
        let todos = field(d, input, "todos");
        remember(
            t,
            text(d, id),
            Waiting {
                action: Action::Write(read_todos(d, todos)),
            },
        );
    } else if is(d, block, "name", "TaskCreate") {
        let mut subject = get(d, input, "subject");
        if trim(&subject).is_empty() {
            subject = get(d, input, "description");
        }
        remember(
            t,
            text(d, id),
            Waiting {
                action: Action::Create(subject),
            },
        );
    } else if is(d, block, "name", "TaskUpdate") {
        let subject = field(d, input, "subject");
        let change = Change {
            id: get(d, input, "taskId"),
            subject: text(d, subject),
            has_subject: kind(d, subject) == 4,
            status: status_of(d, input),
            has_status: field(d, input, "status") >= 0,
            deleted: is(d, input, "status", "deleted"),
        };
        remember(
            t,
            text(d, id),
            Waiting {
                action: Action::Update(change),
            },
        );
    }
}

fn apply_change(t: &mut Tracker, change: Change) {
    let index = task_index(t, &change.id);
    if index < 0 {
        t.broken = true;
        return;
    }
    let k = index as usize;
    if change.deleted {
        t.tasks.drain(k..k + 1);
        return;
    }
    if let Some(task) = t.tasks.get_mut(k) {
        if change.has_status {
            task.status = change.status;
        }
        if change.has_subject {
            task.text = change.subject;
        }
    }
}

fn apply(t: &mut Tracker, action: Action, d: &JsonDocument<'_>) {
    match action {
        Action::Write(tasks) => {
            t.tasks = tasks;
            t.broken = false;
        }
        Action::Create(subject) => {
            let result = field(d, 0, "toolUseResult");
            let task = field(d, result, "task");
            let id = get(d, task, "id");
            if kind(d, result) != 6 || kind(d, task) != 6 || id.is_empty() {
                t.broken = true;
                return;
            }
            t.tasks.push(Task {
                id,
                text: subject,
                status: copy("pending"),
            });
        }
        Action::Update(change) => {
            apply_change(t, change);
        }
    }
}

fn tool_result(t: &mut Tracker, d: &JsonDocument<'_>, block: i64) {
    if kind(d, block) != 6 || !is(d, block, "type", "tool_result") {
        return;
    }
    let id = field(d, block, "tool_use_id");
    if kind(d, id) != 4 {
        return;
    }
    let key = text(d, id);
    if let Some(call) = t.waiting.remove(&key) {
        if flag(d, block, "is_error") {
            return;
        }
        apply(t, call.action, d);
        let at = iso(d, field(d, 0, "timestamp"));
        if !at.is_empty() {
            t.at = at;
        }
    }
}

pub fn track(t: &mut Tracker, d: &JsonDocument<'_>) {
    if flag(d, 0, "isSidechain") {
        return;
    }
    let message = field(d, 0, "message");
    if kind(d, message) != 6 {
        return;
    }
    let content = field(d, message, "content");
    if kind(d, content) != 5 {
        return;
    }
    let assistant = is(d, 0, "type", "assistant");
    if !assistant && !is(d, 0, "type", "user") {
        return;
    }
    let mut i = first(d, content);
    while i >= 0 {
        if assistant {
            tool_use(t, d, i);
        } else {
            tool_result(t, d, i);
        }
        i = next(d, i);
    }
}

pub fn last(t: Tracker, lim: Limits) -> Plan {
    if t.broken || t.tasks.is_empty() {
        return empty_plan();
    }
    fit(&t.tasks, &t.at, lim)
}
