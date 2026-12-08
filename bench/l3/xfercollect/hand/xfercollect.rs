// LMAP-TX hand Rust: the decision half of Lair 5144fa1c7 src/backend/transfer/sessions.ts, front part
// (collectSessions' pick order / carried content / attachment verdicts, localOf, unreceived, previewSessions' picks and
// project target) and transfer/pane-sets.ts, front part (collectPaneSets' session picks, previewPaneSets' set rows).
// The host keeps the store / deps closures and Maps, every Turn / Delegation / attachment object, createHash (the derived
// ids), existsSync / join, JSON.stringify byte lengths, structuredClone of layouts and the thrown errors; it passes
// materialised rows and indices (README.md "Entries"). safe_id is bench/l3/xferpkg's function, copied unchanged with
// id_byte. Bytes are walked as u8 / usize in the new code, never widened to i64 (LMAPHE-S1).
#![allow(dead_code)]
use std::collections::{HashMap, HashSet};

// ------------------------------------------------------------------ ID (schema.ts l12), bench/l3/xferpkg copy
/// one char of `[a-zA-Z0-9_-]`
fn id_byte(b: i64) -> bool {
    return (b >= 97 && b <= 122) || (b >= 65 && b <= 90) || (b >= 48 && b <= 57) || b == 95 || b == 45;
}

/// `ID.test(id)` with ID = /^[a-zA-Z0-9_-]{1,200}$/
pub fn safe_id(id: &str) -> bool {
    let t = id.as_bytes();
    let n = t.len() as i64;
    if n < 1 || n > 200 {
        return false;
    }
    let mut i: i64 = 0;
    while i < n {
        if !id_byte(t[i as usize] as i64) {
            return false;
        }
        i = i + 1;
    }
    return true;
}

// ------------------------------------------------------------------ collectSessions: pick order (l120-166)
/// One store session: the row index of its parent in the same list (`None` when it has no parent or the parent is not
/// in the store), and the temporary flag. The host resolves the parent id once.
pub struct SRow {
    pub parent: Option<usize>,
    pub temporary: bool,
}
/// One session of the bundle: its row, and the position of its parent when that parent is in the bundle before it.
pub struct Placed {
    pub row: usize,
    pub parent_at: Option<usize>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CollectBad {
    MissingSession,
}
pub struct Order {
    pub rows: Vec<Placed>,
    pub missing: Option<CollectBad>,
}

/// Children lists in compressed form: the children of row `p` are `list[start[p]..start[p + 1]]`, in `items` order.
struct Kids {
    start: Vec<usize>,
    list: Vec<usize>,
}

/// The non-temporary items that have a parent row, grouped by that parent (first-seen order inside a parent).
fn kids(sessions: &[SRow], items: &[usize]) -> Kids {
    let n = sessions.len();
    let mut start = vec![0usize; n + 1];
    for &q in items {
        if q < n && !sessions[q].temporary {
            if let Some(p) = sessions[q].parent {
                if p < n {
                    start[p + 1] += 1;
                }
            }
        }
    }
    let mut at = 0;
    while at < n {
        start[at + 1] += start[at];
        at += 1;
    }
    let mut next = start.clone();
    let mut list = vec![0usize; start[n]];
    for &q in items {
        if q < n && !sessions[q].temporary {
            if let Some(p) = sessions[q].parent {
                if p < n && next[p] < list.len() {
                    list[next[p]] = q;
                    next[p] += 1;
                }
            }
        }
    }
    Kids { start, list }
}

/// Depth-first, parent before children, in `kids` order, each row once: the order `visit` / `place` of Lair build with
/// recursion. A row is marked when it is taken off the stack, so a row reached twice is taken the first time (the order of
/// the recursive call); children go on the stack last first. One walk takes at most `n + 1` rows off the stack.
fn walk(down: &Kids, from: usize, seen: &mut Vec<bool>, order: &mut Vec<usize>) {
    let n = seen.len();
    let mut stack: Vec<usize> = Vec::new();
    stack.push(from);
    let mut steps = 0;
    while steps <= n + 1 {
        match stack.pop() {
            None => break,
            Some(x) => {
                if x < n && !seen[x] {
                    seen[x] = true;
                    order.push(x);
                    let mut j = down.start[x + 1];
                    while j > down.start[x] {
                        j -= 1;
                        stack.push(down.list[j]);
                    }
                }
            }
        }
        steps += 1;
    }
}

/// `collectSessions` order: the picked rows (selection order, then children depth-first when `with_children`), put
/// parent-first, with each row's parent position. A picked temporary row is the `transfer-missing-session` error.
pub fn collect_order(sessions: &[SRow], picked: &[usize], with_children: bool) -> Order {
    let n = sessions.len();
    let mut all_rows: Vec<usize> = Vec::new();
    if with_children {
        let mut r = 0;
        while r < n {
            all_rows.push(r);
            r += 1;
        }
    }
    let all = kids(sessions, &all_rows);
    let mut in_picked = vec![false; n];
    let mut order: Vec<usize> = Vec::new();
    for &r in picked {
        if r < n && !in_picked[r] {
            if sessions[r].temporary {
                return Order { rows: Vec::new(), missing: Some(CollectBad::MissingSession) };
            }
            walk(&all, r, &mut in_picked, &mut order);
        }
    }
    let down = kids(sessions, &order);
    let mut placed = vec![false; n];
    let mut ordered: Vec<usize> = Vec::new();
    for &q in &order {
        let root = match sessions[q].parent {
            None => true,
            Some(p) => !(p < n && in_picked[p]),
        };
        if root {
            walk(&down, q, &mut placed, &mut ordered);
        }
    }
    for &q in &order {
        walk(&down, q, &mut placed, &mut ordered);
    }
    let mut pos = vec![0usize; n];
    let mut at = 0;
    while at < ordered.len() {
        pos[ordered[at]] = at;
        at += 1;
    }
    let mut rows: Vec<Placed> = Vec::new();
    let mut index = 0;
    while index < ordered.len() {
        let row = ordered[index];
        let parent_at = match sessions[row].parent {
            Some(p) if p < n && in_picked[p] && pos[p] < index => Some(pos[p]),
            _ => None,
        };
        rows.push(Placed { row, parent_at });
        index += 1;
    }
    Order { rows, missing: None }
}

// ------------------------------------------------------------------ collectSessions: carried content (l167-180)
/// `Turn['status']`: the first four are FINISHED (l109).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TStatus {
    Completed,
    Failed,
    Interrupted,
    Unknown,
    Running,
    WaitingApproval,
    Stopping,
}
pub struct TurnS {
    pub id: String,
    pub status: TStatus,
}
pub struct DelS {
    pub turn_id: String,
    pub running: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Excluded {
    Running,
    Empty,
}
/// Kept turn rows, kept delegation rows (indices into the inputs) and why the session is excluded from the preview.
pub struct Kept {
    pub turns: Vec<usize>,
    pub delegations: Vec<usize>,
    pub excluded: Option<Excluded>,
}

fn finished(status: &TStatus) -> bool {
    match status {
        TStatus::Completed | TStatus::Failed | TStatus::Interrupted | TStatus::Unknown => true,
        TStatus::Running | TStatus::WaitingApproval | TStatus::Stopping => false,
    }
}

/// One session's carried turns and delegations: a busy session carries nothing and is `running`; finished turns only (none
/// is `empty`); delegations that are not running and belong to a kept turn.
pub fn session_content(busy: bool, turns: &[TurnS], delegations: &[DelS]) -> Kept {
    if busy {
        return Kept { turns: Vec::new(), delegations: Vec::new(), excluded: Some(Excluded::Running) };
    }
    let mut kept: Vec<usize> = Vec::new();
    let mut ids: HashSet<&str> = HashSet::new();
    let mut t = 0;
    while t < turns.len() {
        if finished(&turns[t].status) {
            kept.push(t);
            ids.insert(turns[t].id.as_str());
        }
        t += 1;
    }
    let excluded = if kept.is_empty() { Some(Excluded::Empty) } else { None };
    let mut dels: Vec<usize> = Vec::new();
    let mut d = 0;
    while d < delegations.len() {
        if !delegations[d].running && ids.contains(delegations[d].turn_id.as_str()) {
            dels.push(d);
        }
        d += 1;
    }
    Kept { turns: kept, delegations: dels, excluded }
}

/// What the host found for one kept delegation: a saved result, a partial result, a task.
pub struct DText {
    pub has_result: bool,
    pub has_partial: bool,
    pub has_task: bool,
}

/// The delegations that get a text row: any of the three present.
pub fn text_rows(texts: &[DText]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < texts.len() {
        if texts[i].has_result || texts[i].has_partial || texts[i].has_task {
            out.push(i);
        }
        i += 1;
    }
    out
}

// ------------------------------------------------------------------ collectSessions: attachment verdicts (l181-203)
/// One attachment of a kept turn, in turn then attachment order. `name_units` is `name.length` (UTF-16 units), `sent` is
/// `transferFileName(name)` and `sent_plain` is `plainFileName(sent)`, `on_disk` is `existsSync` of the copy.
pub struct Att {
    pub id: String,
    pub name: String,
    pub name_units: usize,
    pub sent: String,
    pub sent_plain: bool,
    pub copy: bool,
    pub on_disk: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AttKind {
    Skip,
    Reference,
    Carry,
}
pub struct AttOut {
    pub kind: AttKind,
    pub new_file: bool,
}

fn has_slash(text: &str) -> bool {
    let t = text.as_bytes();
    let mut i = 0;
    while i < t.len() {
        if t[i] == b'/' {
            return true;
        }
        i += 1;
    }
    false
}

/// A reference attachment stays a reference; a copy attachment is carried (its file listed once per blob name) when the
/// ids, the sent name, the name length and the file pass, else it drops to a reference.
pub fn attachments(session_id: &str, atts: &[Att]) -> Vec<AttOut> {
    let session_ok = safe_id(session_id);
    let mut name_of: HashMap<&str, &str> = HashMap::new();
    let mut files: HashSet<String> = HashSet::new();
    let mut out: Vec<AttOut> = Vec::new();
    let mut i = 0;
    while i < atts.len() {
        let a = &atts[i];
        if !a.copy {
            out.push(AttOut { kind: AttKind::Skip, new_file: false });
        } else {
            let renamed = match name_of.get(a.id.as_str()) {
                Some(&was) => was != a.sent.as_str(),
                None => false,
            };
            if !session_ok || !safe_id(&a.id) || !a.sent_plain || a.name_units > 255 || has_slash(&a.name) || renamed || a.sent.len() > 4096 {
                out.push(AttOut { kind: AttKind::Reference, new_file: false });
            } else {
                let mut blob = String::from(session_id);
                blob.push('/');
                blob.push_str(&a.id);
                blob.push('/');
                blob.push_str(&a.sent);
                if !files.contains(&blob) && !a.on_disk {
                    out.push(AttOut { kind: AttKind::Reference, new_file: false });
                } else {
                    let new_file = files.insert(blob);
                    name_of.insert(a.id.as_str(), a.sent.as_str());
                    out.push(AttOut { kind: AttKind::Carry, new_file });
                }
            }
        }
        i += 1;
    }
    out
}

// ------------------------------------------------------------------ localOf / unreceived / previewSessions (l210-247)
/// One origin of the source session: the received session still exists (`live`) and is `temporary`.
pub struct LocalRow {
    pub live: bool,
    pub temporary: bool,
}

/// `localOf`: the first origin whose session is live and not temporary.
pub fn local_of(rows: &[LocalRow]) -> Option<usize> {
    let mut i = 0;
    while i < rows.len() {
        if rows[i].live && !rows[i].temporary {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// `unreceived`: the source turns not received before and whose derived id is not already in the local session.
/// `derived[i]` is the host's derived id of `turn_ids[i]`.
pub fn unreceived(received: &[String], present: &[String], derived: &[String], turn_ids: &[String]) -> Vec<usize> {
    let mut got: HashSet<&str> = HashSet::new();
    let mut a = 0;
    while a < received.len() {
        got.insert(received[a].as_str());
        a += 1;
    }
    let mut here: HashSet<&str> = HashSet::new();
    let mut b = 0;
    while b < present.len() {
        here.insert(present[b].as_str());
        b += 1;
    }
    let mut out: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < turn_ids.len() && i < derived.len() {
        if !got.contains(turn_ids[i].as_str()) && !here.contains(derived[i].as_str()) {
            out.push(i);
        }
        i += 1;
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PState {
    New,
    Received,
    ReceivedChanged,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Create,
    Append,
    Copy,
    Skip,
}
/// The preview row's state, default choice and which of create / append / copy are offered (skip always is).
pub struct PickFlat {
    pub state: PState,
    pub default_choice: Choice,
    pub can_create: bool,
    pub can_append: bool,
    pub can_copy: bool,
}

/// `previewSessions` picks of one source session: `turns` carried turns, a live local session found (`local_found`),
/// its recorded update time equal to the source's (`same_updated`), `new_turns` unreceived turns.
pub fn preview_pick(turns: usize, local_found: bool, same_updated: bool, new_turns: usize) -> PickFlat {
    if turns == 0 {
        return PickFlat { state: PState::New, default_choice: Choice::Skip, can_create: false, can_append: false, can_copy: false };
    }
    if !local_found {
        return PickFlat { state: PState::New, default_choice: Choice::Create, can_create: true, can_append: false, can_copy: false };
    }
    let state = if same_updated { PState::Received } else { PState::ReceivedChanged };
    let default_choice = if new_turns > 0 { Choice::Append } else { Choice::Skip };
    PickFlat { state, default_choice, can_create: false, can_append: true, can_copy: true }
}

pub struct ProjN {
    pub name: String,
}

/// The project whose name equals the first session's project name (exact), else none.
pub fn project_target(source_project: Option<&str>, projects: &[ProjN]) -> Option<usize> {
    match source_project {
        None => None,
        Some(name) => {
            let mut i = 0;
            while i < projects.len() {
                if projects[i].name.as_str() == name {
                    return Some(i);
                }
                i += 1;
            }
            None
        }
    }
}

// ------------------------------------------------------------------ pane-sets.ts (l32-73)
/// One entry of a set's pane map as the host flattened it. `known` is the host's "the session exists and is not
/// temporary" for `session_id`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PaneKind {
    NotObject,
    Terminal,
    Plain,
}
pub struct Pane {
    pub kind: PaneKind,
    pub session_id: Option<String>,
    pub known: bool,
}

/// `collectPaneSets` session picks: the first pane of each distinct session id that passes `ID` and is known, over the
/// plain panes in order (not-object entries are skipped, terminal entries are blanked).
pub fn pane_sessions(panes: &[Pane]) -> Vec<usize> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < panes.len() {
        if let PaneKind::Plain = panes[i].kind {
            if let Some(id) = &panes[i].session_id {
                if safe_id(id) && panes[i].known && seen.insert(id.as_str()) {
                    out.push(i);
                }
            }
        }
        i += 1;
    }
    out
}

pub struct SetPanes {
    pub panes: Vec<Pane>,
}
pub struct SetItem {
    pub pane_count: usize,
    pub session_panes: usize,
    pub over_limit: bool,
}

fn pane_sets_max() -> usize {
    9
}

/// `previewPaneSets` set rows: the object panes, those whose session id is in the bundle, and whether the receiving side
/// already holds the maximum when this set comes (`current` sets there, room = max - current, one used per set).
pub fn set_items(current: usize, sets: &[SetPanes], carried: &[String]) -> Vec<SetItem> {
    let mut in_bundle: HashSet<&str> = HashSet::new();
    let mut c = 0;
    while c < carried.len() {
        in_bundle.insert(carried[c].as_str());
        c += 1;
    }
    let room = if current < pane_sets_max() { pane_sets_max() - current } else { 0 };
    let mut out: Vec<SetItem> = Vec::new();
    let mut s = 0;
    while s < sets.len() {
        let mut pane_count = 0;
        let mut session_panes = 0;
        let mut p = 0;
        while p < sets[s].panes.len() {
            let pane = &sets[s].panes[p];
            if !matches!(pane.kind, PaneKind::NotObject) {
                pane_count += 1;
                if let Some(id) = &pane.session_id {
                    if in_bundle.contains(id.as_str()) {
                        session_panes += 1;
                    }
                }
            }
            p += 1;
        }
        out.push(SetItem { pane_count, session_panes, over_limit: s >= room });
        s += 1;
    }
    out
}
