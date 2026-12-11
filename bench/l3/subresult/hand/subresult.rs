use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq)]
pub enum TStatus { Running, Completed, Failed, Stopped }
pub struct TurnRow {
    pub id: String, pub status: TStatus, pub no_parent_report: bool, pub completed_at: Option<String>,
}
pub struct Rooms { pub head: usize, pub tail: usize }
#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Done, Failed, Stopped, Unknown }
pub struct CRow { pub id: String, pub delivered: bool, pub dropped: bool }
#[derive(Clone, Copy)]
pub enum QState { Pending, Waiting, Held, Done }
pub struct QRow { pub id: String, pub state: QState, pub delivery: Vec<String> }
pub struct Wt {
    pub dir: String, pub source_root: String, pub prep_root: Option<String>, pub project_id: Option<String>,
}
pub struct Proj { pub id: String, pub path: String }
pub struct Place { pub project_id: Option<String>, pub folder_id: Option<String> }
pub struct PlaceReq {
    pub has_parent: bool, pub parent_found: bool, pub project_id: Option<String>,
    pub folder_id: Option<String>, pub worktree_iso: bool,
}
pub struct ParentRow {
    pub folder_id: Option<String>, pub folder_known: bool, pub project_id: Option<String>, pub project_path: String,
}

pub fn unreported_earlier(turns: &[TurnRow], reported_turn: &Option<String>, reported_at: &Option<String>) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = turns.len().saturating_sub(1);
    while i > 0 {
        i -= 1;
        let row = &turns[i];
        if row.status == TStatus::Completed && !row.no_parent_report && reported_turn.as_ref() != Some(&row.id) {
            if reported_at.as_deref().is_none_or(|at| at.is_empty() || row.completed_at.as_deref().unwrap_or("") > at) {
                out.push(i);
            }
        }
    }
    out
}

pub fn result_rooms(head_len: usize, tail_len: usize, limit: usize) -> Rooms {
    if tail_len == 0 { return Rooms { head: limit, tail: 0 }; }
    let room = limit - 2;
    let mut head = room / 2 + room % 2;
    if tail_len < room && room - tail_len > head { head = room - tail_len; }
    if head_len < head { head = head_len; }
    Rooms { head, tail: room - head }
}

fn units(part: &str) -> usize {
    let mut n = 0;
    for c in part.chars() { n += c.len_utf16(); }
    n
}

pub fn clip(part: &str, room: usize, cut: &str) -> String {
    let size = units(part);
    if size <= room { return part.to_owned(); }
    let mark = units(cut) + 1;
    let end = if room >= mark { room - mark } else { size.saturating_sub(mark - room) };
    let mut used = 0;
    let mut offset = 0;
    let mut split = false;
    for c in part.chars() {
        if used == end { break; }
        used += c.len_utf16();
        if used > end { split = true; break; }
        offset += c.len_utf8();
    }
    let mut out = part[..offset].to_owned();
    if split { out.push('�'); }
    out.push('\n');
    out.push_str(cut);
    out
}

pub fn changed_paths(kind: Kind, has_worktree: bool, turn_paths: &[String], earlier_paths: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    if !has_worktree { return out; }
    let mut seen = HashSet::new();
    if kind == Kind::Done {
        for path in turn_paths {
            if seen.insert(path.as_str()) { out.push(path.clone()); }
        }
    }
    for path in earlier_paths {
        if seen.insert(path.as_str()) { out.push(path.clone()); }
    }
    out
}

pub fn with_result(mut existing: Vec<usize>, added: usize) -> Vec<usize> {
    existing.push(added);
    existing
}

pub fn drop_results(results: &[CRow], removed_delivery: &[String]) -> Vec<bool> {
    let ids: HashSet<_> = removed_delivery.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for row in results { out.push(!row.delivered && !row.dropped && ids.contains(row.id.as_str())); }
    out
}

pub fn hold_for_chain(queue: &[QRow], items: &[String]) -> Vec<bool> {
    let ids: HashSet<_> = items.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for row in queue { out.push(ids.contains(row.id.as_str())); }
    out
}

fn within(dir: &str, path: &str) -> bool {
    if dir == "/" || path == dir { return true; }
    let n = dir.len();
    if n >= path.len() || path.as_bytes()[n] != b'/' { return false; }
    for (&a, &b) in dir.as_bytes().iter().zip(path.as_bytes()) {
        if a != b { return false; }
    }
    true
}

fn containing(path: &str, worktrees: &[Wt]) -> Option<usize> {
    let mut found = None;
    let mut width = 0;
    for (i, row) in worktrees.iter().enumerate() {
        if row.dir.len() > width && within(&row.dir, path) {
            found = Some(i);
            width = row.dir.len();
        }
    }
    found
}

fn copy_text(s: &str) -> String { s.to_owned() }

fn join_origin(current: &str, base: String, width: usize) -> String {
    let mut next = base;
    let mut start = width;
    if start < current.len() {
        if start == 1 && next != "/" && next.len() < 1000000 { next.push('/'); }
        if next == "/" && current.as_bytes()[start] == b'/' { start += 1; }
    }
    if start <= current.len() && current.is_char_boundary(start) && next.len() + current.len() <= 1000000 {
        next.push_str(&current[start..]);
    }
    next
}

pub fn origin_path(path: &str, worktrees: &[Wt]) -> String {
    let mut current = path.to_owned();
    for _ in 0..4 {
        let Some(i) = containing(&current, worktrees) else { break; };
        let row = &worktrees[i];
        let base = copy_text(row.prep_root.as_deref().unwrap_or(&row.source_root));
        current = join_origin(&current, base, row.dir.len());
    }
    current
}

fn project_index(projects: &[Proj], id: &str) -> Option<usize> {
    if id.is_empty() { return None; }
    projects.iter().position(|p| p.id == id)
}

pub fn inherited_place(
    req: &PlaceReq, parent: &ParentRow, path: &str, worktrees: &[Wt], projects: &[Proj],
    found_project: Option<usize>,
) -> Place {
    let mut place = Place { project_id: None, folder_id: None };
    if req.has_parent {
        if !req.parent_found { return place; }
        if req.folder_id.is_none() && parent.folder_known {
            place.folder_id = parent.folder_id.clone().filter(|id| !id.is_empty());
        }
        if req.project_id.is_some() { return place; }
        let parent_project = parent.project_id.as_deref().and_then(|id| project_index(projects, id)).map(|i| &projects[i]);
        let parent_origin = origin_path(&parent.project_path, worktrees);
        let origin = origin_path(path, worktrees);
        if parent_origin != origin {
            if let Some(found) = found_project.and_then(|i| projects.get(i)) {
                if parent_project.is_none_or(|p| within(&p.path, &found.path) && !within(&found.path, &p.path)) {
                    place.project_id = Some(found.id.clone());
                    return place;
                }
            }
        }
        place.project_id = parent_project.map(|p| p.id.clone());
        return place;
    }
    if req.project_id.is_some() { return place; }
    let record = containing(path, worktrees);
    if !req.worktree_iso && record.is_none() { return place; }
    if let Some(id) = record.and_then(|i| worktrees[i].project_id.as_ref()) {
        if project_index(projects, id).is_some() {
            place.project_id = Some(id.clone());
            return place;
        }
    }
    place.project_id = found_project.and_then(|i| projects.get(i)).map(|p| p.id.clone());
    place
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParentLink { Absent, Missing, Unavailable, User, Ai }

pub fn parent_link_for(requested: bool, found: bool, temporary: bool, parent_run_as: bool, run_as: bool, by_ai: bool) -> ParentLink {
    if !requested { return ParentLink::Absent; }
    if !found { return ParentLink::Missing; }
    if temporary || parent_run_as || run_as { return ParentLink::Unavailable; }
    if by_ai { return ParentLink::Ai; }
    ParentLink::User
}

pub struct Sections {
    pub user_asked: bool, pub held: usize, pub first_held: Option<usize>, pub body: Kind,
    pub shown: usize, pub more: usize, pub earlier: bool,
}

pub fn result_sections(user_asked: bool, queue: &[QRow], kind: Kind, changes: usize, earlier: bool) -> Sections {
    let mut held = 0;
    let mut first_held = None;
    for (i, row) in queue.iter().enumerate() {
        if matches!(row.state, QState::Held) {
            if held == 0 { first_held = Some(i); }
            held += 1;
        }
    }
    let shown = changes.min(50);
    Sections { user_asked, held, first_held, body: kind, shown, more: changes - shown, earlier }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Approval { Ask, Workspace, Full }
#[derive(PartialEq)]
pub enum SenderKind { Ai, Local, Other }
pub struct ChildSender { pub kind: SenderKind, pub session_id: String, pub turn_id: String }
pub struct OwnerSender { pub kind: SenderKind, pub scheduled: bool }
pub struct OwnerTurn { pub sender: Option<OwnerSender> }
pub struct DeliveryRow {
  pub id: String, pub open: bool, pub index: usize, pub chain_count: usize, pub approval: Approval,
  pub chain_id: String, pub child: Option<ChildSender>, pub owner: Option<OwnerTurn>,
}
pub struct SourceRow { pub has_source: bool, pub index: usize, pub ai: bool, pub chain_count: usize, pub approval: Approval }
pub struct Origin { pub index: Option<usize>, pub approval: Approval, pub chain_count: usize }
#[derive(Clone, Copy)]
pub struct ApprovalInputs {
  pub sender: Approval, pub session: Approval, pub given_ai: bool,
  pub given_recorded: Option<Approval>, pub restart_recorded: Option<Approval>,
}
pub struct Start { pub origin: Option<usize>, pub approval: Approval, pub hold: bool, pub approval_lookup: Option<usize> }

fn narrower(a: Approval, b: Approval) -> Approval {
    if a == Approval::Ask || b == Approval::Ask { return Approval::Ask; }
    if a == Approval::Workspace || b == Approval::Workspace { return Approval::Workspace; }
    Approval::Full
}

fn asked_by_human(row: &DeliveryRow, session_id: &str) -> bool {
        match &row.child {
                Some(child) => {
                        if child.kind != SenderKind::Ai || child.session_id != session_id || child.turn_id != row.chain_id {
                                return false;
                        }
                },
                None => { return false; },
        }
        match &row.owner {
                Some(owner) => {
                        match &owner.sender {
                                Some(sender) => {
                                        return sender.kind != SenderKind::Ai && !(sender.kind == SenderKind::Local && sender.scheduled);
                                },
                                None => { return true; },
                        }
                },
                None => { return false; },
        }
}

pub fn delivery_origin(results: &[DeliveryRow], batch_ids: &[String], session_id: &str) -> Origin {
        let mut out: Origin = Origin { index: None, approval: Approval::Full, chain_count: 0 };
        let mut seen: HashSet<&str> = HashSet::new();
        let mut i: usize = 0;
        while i < batch_ids.len()

        {
                let id: &str = batch_ids[i].as_str();
                if seen.insert(id) {
                        let mut j: usize = 0;
                        while j < results.len()

                        {
                                let row = &results[j];
                                if row.id == id {
                                        if row.open {
                                                let first: bool = match out.index { Some(_) => false, None => true };
                                                if !asked_by_human(row, session_id) {
                                                        out.approval = narrower(out.approval, row.approval);
                                                }
                                                if first || row.chain_count > out.chain_count {
                                                        out.index = Some(row.index);
                                                        out.chain_count = row.chain_count;
                                                }
                                        }
                                        break;
                                }
                                j += 1;
                        }
                }
                i += 1;
        }
        return out;
}

fn recovery_recorded(base: ApprovalInputs) -> Option<Approval> {
        if base.given_ai {
                match base.given_recorded {
                        Some(value) => { return Some(value); },
                        None => {},
                }
        }
        return base.restart_recorded;
}

pub fn delivery_start(
        given: Option<usize>, first: Option<usize>, unknown: bool, sources: &[SourceRow],
        base: ApprovalInputs, results: &[DeliveryRow], batch_ids: &[String], session_id: &str,
        already_held: bool, chain_limit: usize, consented: bool,
) -> Start {
        let result_origin: Origin = delivery_origin(results, batch_ids, session_id);
        let mut fallback: Option<usize> = None;
        let mut ai: bool = false;
        let mut top: usize = 0;
        let input_sender: Option<usize> = match given { Some(g) => Some(g), None => first };
        let mut approval_lookup: Option<usize> = input_sender;
        let mut approval: Approval = base.sender;
        match recovery_recorded(base) {
                Some(recorded) => {
                        approval_lookup = None;
                        approval = narrower(base.session, recorded);
                },
                None => {},
        }
        let mut i: usize = 0;
        while i < sources.len()

        {
                let row = &sources[i];
                let empty: bool = match fallback { Some(_) => false, None => true };
                if row.has_source && (empty || (row.ai && (!ai || row.chain_count > top))) {
                        fallback = Some(row.index);
                        ai = row.ai;
                        top = row.chain_count;
                }
                approval = narrower(approval, row.approval);
                i += 1;
        }
        let mut origin: Option<usize> = None;
        if !unknown {
                origin = match input_sender {
                        Some(source) => Some(source),
                        None => match result_origin.index { Some(r) => Some(r), None => fallback },
                };
        }
        approval = narrower(approval, result_origin.approval);
        let has_result: bool = match result_origin.index { Some(_) => true, None => false };
        let hold: bool = has_result && !already_held && result_origin.chain_count > chain_limit
                && approval != Approval::Full && !consented;
        return Start { origin: origin, approval: approval, hold: hold, approval_lookup: approval_lookup };
}

pub struct DelegationRow { pub id: String, pub turn_id: String, pub direct: bool, pub has_source: bool }
pub struct OwnerRow { pub id: String, pub has_source: bool }
pub struct Owners { pub owners: Vec<usize>, pub directs: Vec<usize>, pub unknown: bool }

pub fn delegation_owners(ids: &[String], delegations: &[DelegationRow], turns: &[OwnerRow]) -> Owners {
    let wanted: HashSet<_> = ids.iter().map(String::as_str).collect();
    let mut turn_ids = HashSet::new();
    let mut out = Owners { owners: Vec::new(), directs: Vec::new(), unknown: false };
    for (i, row) in delegations.iter().enumerate() {
        if wanted.contains(row.id.as_str()) {
            if !row.direct { turn_ids.insert(row.turn_id.clone()); }
            else if row.has_source { out.directs.push(i); }
            else { out.unknown = true; }
        }
    }
    let mut owned = HashSet::new();
    for (i, row) in turns.iter().enumerate() {
        if turn_ids.contains(row.id.as_str()) {
            out.owners.push(i);
            if row.has_source { owned.insert(row.id.clone()); }
        }
    }
    out.unknown |= owned.len() != turn_ids.len();
    out
}
