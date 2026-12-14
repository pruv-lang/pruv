// Reference command lane, with deterministic clock events instead of OS timers.
use std::collections::HashMap;
mod core {
    include!("hand/codexact.rs");
    pub(super) fn whitespace(s: &str, p: usize) -> usize {
        ws_at(s, p)
    }
    pub(super) fn strip(s: &str) -> &str {
        let mut lo = 0;
        let mut hi = s.len();
        while lo < hi && whitespace(s, lo) > 0 {
            lo += 1;
            while !s.is_char_boundary(lo) {
                lo += 1;
            }
        }
        while hi > lo {
            let mut j = hi - 1;
            while !s.is_char_boundary(j) {
                j -= 1;
            }
            if whitespace(s, j) != hi - j {
                break;
            }
            hi = j;
        }
        &s[lo..hi]
    }
}
#[path = "../shellcheck/hand/shelldeleg.rs"]
mod shellcheck;
pub use self::core::{ActivityState, CommandAction, CommandPart, PartKind};

#[derive(Clone, Copy, PartialEq)]
pub enum Method {
    Start,
    Complete,
    Output,
    Tick,
    Close,
}
pub struct Event {
    pub method: Method,
    pub id: String,
    pub command: String,
    pub parts: Vec<CommandPart>,
    pub status: String,
    pub aggregate: Option<String>,
    pub delta: String,
    pub now: i64,
    pub started: Option<i64>,
    pub completed: Option<i64>,
    pub duration: Option<f64>,
    pub exit: Option<f64>,
}
#[derive(Clone)]
pub struct Row {
    pub dropped: bool,
    pub id: String,
    pub started: i64,
    pub completed: Option<i64>,
    pub duration: Option<f64>,
    pub exit: Option<i64>,
    pub status: Option<ActivityState>,
    pub action: Option<CommandAction>,
    pub title: String,
    pub title_cut: bool,
    pub paths: Vec<String>,
    pub search_exempt: bool,
    pub delegation: Option<String>,
    pub detail: String,
    pub truncated: bool,
}
struct Slot {
    row: Row,
    sent: i64,
    pending: bool,
    order: i64,
    collected: bool,
}

fn skip_space(s: &str, mut i: usize) -> usize {
    while i < s.len() {
        let k = core::whitespace(s, i);
        if k == 0 {
            break;
        }
        i += k;
    }
    i
}
fn word_end(s: &str, mut i: usize) -> usize {
    while i < s.len() && core::whitespace(s, i) == 0 {
        i += 1;
    }
    i
}
fn unquote(s: &str) -> &str {
    let b = s.as_bytes();
    if b.len() >= 2 && matches!(b[0], 34 | 39) && b[0] == b[b.len() - 1] {
        &s[1..b.len() - 1]
    } else {
        s
    }
}
fn basename(token: &str) -> String {
    let s = unquote(token);
    let mut i = s.len();
    while i > 0 && !matches!(s.as_bytes()[i - 1], 47 | 92) {
        i -= 1;
    }
    let mut end = s.len();
    if end - i >= 4 && s.as_bytes()[end - 4..].eq_ignore_ascii_case(b".exe") {
        end -= 4;
    }
    s[i..end].to_lowercase()
}
fn shell_body(s: &str, end: usize) -> Option<usize> {
    let name = basename(&s[..end]);
    if !matches!(name.as_str(), "sh" | "bash" | "zsh") {
        return None;
    }
    let b = s.as_bytes();
    let mut p = end;
    while p < b.len() {
        let flag = skip_space(s, p);
        if flag == p || flag >= b.len() || b[flag] != 45 {
            break;
        }
        p = flag + 1;
        while p < b.len() && b[p].is_ascii_alphabetic() {
            p += 1;
        }
        if p == flag + 1 || p == b.len() || core::whitespace(s, p) == 0 {
            break;
        }
        if b[p - 1] == 99 {
            return Some(skip_space(s, p));
        }
    }
    None
}
fn unwrap_shell(s: &str) -> &str {
    let b = s.as_bytes();
    if !b.is_empty() && matches!(b[0], 34 | 39) {
        let mut i = 1;
        while i < b.len() && b[i] != b[0] {
            i += 1;
        }
        if i > 1 && i < b.len() {
            if let Some(p) = shell_body(s, i + 1) {
                return unquote(&s[p..]);
            }
        }
    }
    if let Some(p) = shell_body(s, word_end(s, 0)) {
        return unquote(&s[p..]);
    }
    s
}
fn plain_search(command: &str) -> bool {
    let s = unwrap_shell(core::strip(command));
    let b = s.as_bytes();
    for i in 0..b.len() {
        if matches!(b[i], 124 | 59 | 38 | 60 | 62 | 96 | 10 | 13)
            || (b[i] == 36 && i + 1 < b.len() && matches!(b[i + 1], 40 | 123))
        {
            return false;
        }
    }
    let start = skip_space(s, 0);
    let end = word_end(s, start);
    let name = basename(&s[start..end]);
    if name == "git" {
        let k = skip_space(s, end);
        return &s[k..word_end(s, k)] == "grep";
    }
    matches!(
        name.as_str(),
        "grep" | "egrep" | "fgrep" | "rg" | "ag" | "findstr"
    )
}

fn at(value: Option<i64>, now: i64) -> i64 {
    value
        .filter(|&n| n > 0 && n < 8_640_000_000_000_000)
        .unwrap_or(now)
}
fn paths(parts: &Vec<CommandPart>) -> Vec<String> {
    let mut out = Vec::new();
    for i in core::read_paths(parts) {
        if let Some(path) = &parts[i].path {
            out.push(path.clone());
        }
    }
    out
}
fn dropped() -> Row {
    Row {
        dropped: true,
        id: String::new(),
        started: 0,
        completed: None,
        duration: None,
        exit: None,
        status: None,
        action: None,
        title: String::new(),
        title_cut: false,
        paths: Vec::new(),
        search_exempt: false,
        delegation: None,
        detail: String::new(),
        truncated: false,
    }
}
fn item(e: &Event, started: i64, keys: &[String]) -> Row {
    let done = e.method == Method::Complete;
    let join = core::command_shown_source(&e.parts) == core::ShownSource::Joined;
    let mut joined = String::new();
    if join {
        joined = core::command_join(&e.parts);
    }
    let shown = if join { &joined } else { &e.command };
    if shown.len() > (1 << 30) {
        return dropped();
    }
    let duration = e
        .duration
        .filter(|d| d.is_finite() && *d >= 0.0)
        .map(f64::round);
    let exit = e
        .exit
        .filter(|v| v.fract() == 0.0 && v.abs() <= 9007199254740991.0)
        .map(|v| v as i64);
    let mut row = Row {
        dropped: false,
        id: e.id.clone(),
        started,
        completed: done.then(|| at(e.completed, e.now)),
        duration,
        exit,
        status: core::status(&e.status, done),
        action: core::command_action(&e.parts),
        title: core::title(shown),
        title_cut: core::command_cut(shown),
        paths: paths(&e.parts),
        search_exempt: core::command_search_precondition(&e.parts) && plain_search(&e.command),
        delegation: shellcheck::shell_delegation_mark(shown, false, keys),
        detail: String::new(),
        truncated: false,
    };
    if done {
        if let Some(s) = &e.aggregate {
            let i = core::tail_start(s);
            row.detail = s[i..].to_owned();
            row.truncated = i > 0;
        }
    }
    row
}
fn flush(slot: &mut Slot, now: i64, out: &mut Vec<Row>) {
    slot.pending = false;
    slot.sent = now;
    out.push(slot.row.clone());
}
fn ready(sent: i64, now: i64) -> bool {
    sent <= i64::MAX - 200 && now >= sent + 200
}
fn due(slots: &[Slot], now: i64) -> Option<usize> {
    let mut best = None;
    let mut sent = 0;
    let mut order = 0;
    for (i, slot) in slots.iter().enumerate() {
        if slot.pending
            && ready(slot.sent, now)
            && (best.is_none() || (slot.sent, slot.order) < (sent, order))
        {
            best = Some(i);
            sent = slot.sent;
            order = slot.order;
        }
    }
    best
}
fn update(slot: &mut Slot, e: &Event, order: i64, keys: &[String], out: &mut Vec<Row>) {
    if e.method == Method::Output {
        if e.delta.is_empty() || slot.row.status != Some(ActivityState::Running) {
            return;
        }
        // Only the last 2000 UTF-16 units can ever appear in a later snapshot.
        if !slot.collected {
            slot.row.detail = String::new();
            slot.row.truncated = false;
        }
        slot.collected = true;
        slot.row.detail.push_str(&e.delta);
        let start = core::tail_start(&slot.row.detail);
        if start > 0 {
            slot.row.detail = slot.row.detail[start..].to_owned();
            slot.row.truncated = true;
        }
        if !ready(slot.sent, e.now) {
            if !slot.pending {
                slot.pending = true;
                slot.order = order;
            }
            return;
        }
    } else {
        let done = e.method == Method::Complete;
        let mut row = item(e, slot.row.started, keys);
        if slot.collected && !(done && e.aggregate.is_some()) {
            row.detail = std::mem::take(&mut slot.row.detail);
            row.truncated = slot.row.truncated;
        }
        if done {
            slot.collected = false;
        }
        slot.row = row;
    }
    flush(slot, e.now, out);
}
pub fn commands(events: &[Event], keys: &[String]) -> Vec<Row> {
    let mut out = Vec::new();
    let mut slots = Vec::new();
    let mut index: HashMap<String, i64> = HashMap::new();
    for (order, e) in events.iter().enumerate() {
        if e.method == Method::Close {
            break;
        }
        if e.method == Method::Tick {
            for _ in 0..slots.len() {
                let Some(i) = due(&slots, e.now) else {
                    break;
                };
                flush(&mut slots[i], e.now, &mut out);
            }
            continue;
        }
        if !core::item_accept(&e.id) {
            continue;
        }
        if let Some(&i) = index.get(&e.id) {
            if i >= 0 {
                update(&mut slots[i as usize], e, order as i64, keys, &mut out);
            }
            continue;
        }
        if e.method == Method::Output {
            continue;
        }
        if slots.len() >= 200 {
            if index.len() < 10200 {
                index.insert(e.id.clone(), -1);
            }
            out.push(dropped());
            continue;
        }
        let start = if e.method == Method::Start {
            e.started
        } else {
            e.started.or(e.completed)
        };
        let row = item(e, at(start, e.now), keys);
        index.insert(e.id.clone(), slots.len() as i64);
        out.push(row.clone());
        slots.push(Slot {
            row,
            sent: e.now,
            pending: false,
            order: 0,
            collected: false,
        });
    }
    out
}
