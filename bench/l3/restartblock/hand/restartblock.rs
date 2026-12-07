// LMAP-TL hand Rust: Lair 0e7fe6e4b src/backend/restart-blockers.ts (which delegations block a fresh start, notice lines,
// fresh notices, queue settle) and src/backend/run-stop.ts (stop verdict, orphan recovery gate, draft merge, withdraw
// limits). The host keeps texts, restores, saves and clones; delegationUndelivered / deliveryPending are copied from
// bench/l3/dqpreds unchanged (status as its code, DStatus order = its D_* codes).
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq)]
pub enum DStatus { Running, Completed, Failed, Timeout, Stopped, Interrupted, Unknown }
#[derive(Clone, Copy, PartialEq)]
pub enum DMode { Research, Generate, Check, Write, Command }
#[derive(Clone, Copy, PartialEq)]
pub enum Proc { Alive, Gone, Unchecked }
#[derive(Clone, Copy, PartialEq)]
pub enum QState { Pending, Waiting, Held }
pub struct WriteRec { pub outcome: bool, pub any_unknown: bool }
pub struct Deleg {
    pub id: String, pub direct: bool, pub status: DStatus, pub mode: DMode, pub write: Option<WriteRec>,
    pub process: Option<Proc>, pub released: bool, pub delivered_turn: Option<String>, pub canceled: bool,
    pub corrected: bool, pub correction_delivered: bool, pub restart_notice: bool, pub app_exit: bool, pub has_result: bool,
}
pub struct Queued { pub state: QState, pub stuck: bool, pub delivery: Vec<String> }
pub struct SteerRow { pub delivered: bool, pub live: bool, pub delivery: Vec<String> }
pub struct Blockers { pub running: Vec<usize>, pub waiting: Vec<usize>, pub notices: Vec<usize>, pub parked: Vec<usize> }

fn status_code(status: DStatus) -> i64 {
    match status {
        DStatus::Running => 0, DStatus::Completed => 1, DStatus::Failed => 2, DStatus::Timeout => 3,
        DStatus::Stopped => 4, DStatus::Interrupted => 5, DStatus::Unknown => 6,
    }
}

// ---------------------------------------------------------------- copied from bench/l3/dqpreds (LMAP-CY)
const D_RUNNING: i64 = 0;
const D_INTERRUPTED: i64 = 5;

pub fn delivery_pending(canceled: bool, delivered: bool, corrected: bool, correction_delivered: bool) -> bool {
    if canceled {
        return false;
    }
    !delivered || (corrected && !correction_delivered)
}

pub fn delegation_undelivered(status: i64, restart_notice: bool, canceled: bool, delivered: bool, corrected: bool,
                              correction_delivered: bool, in_flight: bool) -> bool {
    status != D_RUNNING && (status != D_INTERRUPTED || restart_notice)
        && delivery_pending(canceled, delivered, corrected, correction_delivered) && !in_flight
}

// ---------------------------------------------------------------- restart-blockers.ts
fn delivered_of(d: &Deleg) -> bool {
    match &d.delivered_turn { Some(t) => !t.is_empty(), None => false }
}

pub fn write_settled(d: &Deleg) -> bool {
    d.mode == DMode::Write && match &d.write { Some(w) => w.outcome || w.any_unknown, None => false }
}

fn auto_queued(q: &Queued) -> bool {
    q.state == QState::Pending || (q.state == QState::Waiting && !q.stuck)
}

fn undelivered(d: &Deleg, in_flight: bool) -> bool {
    delegation_undelivered(status_code(d.status), d.restart_notice, d.canceled, delivered_of(d), d.corrected,
                           d.correction_delivered, in_flight)
}

pub fn restart_blockers(delegs: &[Deleg], queue: &[Queued], steers: &[SteerRow]) -> Blockers {
    let mut running = Vec::new();
    let mut raw = Vec::new();
    let mut notices = Vec::new();
    let mut parked = Vec::new();
    let mut auto: HashSet<&str> = HashSet::new();
    let mut listed: HashSet<&str> = HashSet::new();
    for q in queue {
        for id in &q.delivery {
            listed.insert(id);
            if auto_queued(q) { auto.insert(id); }
        }
    }
    let mut in_flight: HashSet<&str> = HashSet::new();
    let mut unconfirmed: HashSet<&str> = HashSet::new();
    for s in steers {
        if s.delivered { continue; }
        for id in &s.delivery {
            unconfirmed.insert(id);
            if s.live { in_flight.insert(id); }
        }
    }
    let mut first: HashMap<&str, usize> = HashMap::new();
    for (i, d) in delegs.iter().enumerate() {
        first.entry(d.id.as_str()).or_insert(i);
        if d.direct { continue; }
        if d.status == DStatus::Running { running.push(i); continue; }
        if d.status == DStatus::Unknown && d.mode != DMode::Write {
            if d.process != Some(Proc::Gone) && !d.released { running.push(i); }
            else if !delivered_of(d) { notices.push(i); }
            continue;
        }
        let flying = in_flight.contains(d.id.as_str());
        if d.mode == DMode::Write {
            if write_settled(d) || delivered_of(d) { continue; }
            if d.status == DStatus::Interrupted || undelivered(d, flying) || flying || unconfirmed.contains(d.id.as_str()) {
                raw.push(i);
            }
            continue;
        }
        if !delivery_pending(d.canceled, delivered_of(d), d.corrected, d.correction_delivered) { continue; }
        let on_auto = auto.contains(d.id.as_str()) || flying;
        if d.status == DStatus::Interrupted {
            if d.restart_notice && d.app_exit && !d.has_result { notices.push(i); }
            else if on_auto { raw.push(i); }
            else if listed.contains(d.id.as_str()) || unconfirmed.contains(d.id.as_str()) { parked.push(i); }
            else { notices.push(i); }
            continue;
        }
        if on_auto { raw.push(i); }
        else if undelivered(d, flying) { parked.push(i); }
    }
    let mut settled: HashSet<&str> = HashSet::new();
    for &i in notices.iter().chain(parked.iter()) { settled.insert(delegs[i].id.as_str()); }
    for q in queue {
        for id in &q.delivery {
            let Some(&at) = first.get(id.as_str()) else { continue };
            let entry = &delegs[at];
            if entry.direct || settled.contains(id.as_str()) || write_settled(entry)
                || !undelivered(entry, in_flight.contains(id.as_str())) { continue; }
            if entry.mode == DMode::Write || auto_queued(q) {
                raw.push(at);
            }
        }
    }
    // Lair's `waiting` Map: a re-set id keeps its first slot and takes the later delegation
    let mut slots: HashMap<&str, usize> = HashMap::new();
    let mut waiting: Vec<usize> = Vec::new();
    for &at in &raw {
        match slots.get(delegs[at].id.as_str()) {
            Some(&slot) => waiting[slot] = at,
            None => { slots.insert(delegs[at].id.as_str(), waiting.len()); waiting.push(at); }
        }
    }
    Blockers { running, waiting, notices, parked }
}

#[derive(Clone, Copy, PartialEq)]
pub enum NoticeKind { Unknown, Interrupted, Parked }
pub struct NoticeLine { pub kind: NoticeKind, pub at: usize, pub partial: bool }
pub struct NoticeRow { pub unknown: bool, pub partial: bool }

pub fn notice_lines(notices: &[NoticeRow], parked: usize) -> Vec<NoticeLine> {
    let mut out = Vec::with_capacity(notices.len() + parked);
    for (at, n) in notices.iter().enumerate() {
        out.push(NoticeLine { kind: if n.unknown { NoticeKind::Unknown } else { NoticeKind::Interrupted }, at, partial: n.partial });
    }
    for at in 0..parked { out.push(NoticeLine { kind: NoticeKind::Parked, at, partial: false }); }
    out
}

fn has_text(hay: &str, needle: &str) -> bool {
    let (h, n) = (hay.as_bytes(), needle.as_bytes());
    if n.len() > h.len() { return false; }
    let mut i = 0;
    while i + n.len() <= h.len() {
        let mut j = 0;
        while j < n.len() && h[i + j] == n[j] { j += 1; }
        if j == n.len() { return true; }
        i += 1;
    }
    false
}

pub struct Fresh { pub notices: Vec<usize>, pub parked: Vec<usize> }

pub fn fresh_notices(notice_ids: &[String], parked_ids: &[String], known: &[String], next: &str) -> Fresh {
    let known: HashSet<&str> = known.iter().map(String::as_str).collect();
    let mut notices = Vec::new();
    for (i, id) in notice_ids.iter().enumerate() {
        if !known.contains(id.as_str()) { notices.push(i); }
    }
    let mut parked = Vec::new();
    for (i, id) in parked_ids.iter().enumerate() {
        if !has_text(next, id) { parked.push(i); }
    }
    Fresh { notices, parked }
}

pub fn settle_ids(noticed: &[String], current: &[String]) -> Vec<usize> {
    let current: HashSet<&str> = current.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for (i, id) in noticed.iter().enumerate() {
        if current.contains(id.as_str()) { out.push(i); }
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
pub enum QAct { Keep, Rest, Strip, Drop }
pub struct QIn { pub delivery: Vec<String>, pub has_text: bool, pub attachments: usize }
pub struct QOut { pub act: QAct, pub rest: Vec<String> }

pub fn settle_queue(queue: &[QIn], ids: &[String]) -> Vec<QOut> {
    let ids: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut out = Vec::with_capacity(queue.len());
    for q in queue {
        let mut rest = Vec::new();
        let mut hit = false;
        for id in &q.delivery {
            if ids.contains(id.as_str()) { hit = true; } else { rest.push(id.clone()); }
        }
        if !hit { out.push(QOut { act: QAct::Keep, rest: Vec::new() }); }
        else if !rest.is_empty() { out.push(QOut { act: QAct::Rest, rest }); }
        else if q.has_text || q.attachments > 0 { out.push(QOut { act: QAct::Strip, rest }); }
        else { out.push(QOut { act: QAct::Drop, rest }); }
    }
    out
}

// ---------------------------------------------------------------- run-stop.ts
#[derive(Clone, Copy, PartialEq)]
pub enum OrphanPlan { Skip, Command, Worker }
pub struct OrphanAfter { pub end_run: bool, pub notice: bool }

pub fn orphan_plan(found: bool, status: DStatus, mode: DMode) -> OrphanPlan {
    if !found || status != DStatus::Running || mode == DMode::Write { return OrphanPlan::Skip; }
    if mode == DMode::Command { OrphanPlan::Command } else { OrphanPlan::Worker }
}

pub fn orphan_after(status: DStatus, open_run: bool) -> OrphanAfter {
    let ended = status == DStatus::Unknown || status == DStatus::Interrupted;
    OrphanAfter { end_run: open_run && ended, notice: ended }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Here { Absent, Same, Other }
#[derive(Clone, Copy, PartialEq)]
pub enum Stop { Abort, TryRecover, CancelApproval, Gone }

pub fn stop_verdict(run: Here, approval: Here) -> Stop {
    if run == Here::Same { return Stop::Abort; }
    if run == Here::Absent && approval == Here::Absent { return Stop::TryRecover; }
    if approval == Here::Same { Stop::CancelApproval } else { Stop::Gone }
}

pub fn cancel_preparing(has_mark: bool, cancelled: bool) -> bool {
    has_mark && !cancelled
}

pub fn pending_indices(pending: &[bool]) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, &p) in pending.iter().enumerate() {
        if p { out.push(i); }
    }
    out
}

fn draft_text_max() -> usize { 50000 }
fn attachments_per_request() -> usize { 16 }

fn units(text: &str) -> usize {
    let mut n = 0;
    for c in text.chars() { n += c.len_utf16(); }
    n
}

pub fn merge_into_draft(prompts: &[String], attachments: usize, pending: usize, draft: &str) -> Option<String> {
    let mut body = String::new();
    let mut length = 0;
    for p in prompts {
        if p.is_empty() { continue; }
        if length > 0 { body.push_str("\n\n"); length += 2; }
        body.push_str(p);
        length += units(p);
    }
    let draft_len = units(draft);
    if !body.is_empty() && !draft.is_empty() { length += 2; }
    length += draft_len;
    if length > draft_text_max() || pending + attachments > attachments_per_request() { return None; }
    if !body.is_empty() && !draft.is_empty() { body.push_str("\n\n"); body.push_str(draft); return Some(body); }
    if body.is_empty() { Some(draft.to_owned()) } else { Some(body) }
}

pub fn withdraw_fits(prompt: &str, draft: &str, pending: usize, attachments: usize) -> bool {
    let merged = if draft.is_empty() { units(prompt) } else { units(prompt) + 2 + units(draft) };
    merged <= draft_text_max() && pending + attachments <= attachments_per_request()
}

pub struct Reloc { pub delivered_turn: Option<String> }

pub fn relocations_to_clear(relocs: &[Reloc], turn_id: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, r) in relocs.iter().enumerate() {
        if r.delivered_turn.as_deref() == Some(turn_id) { out.push(i); }
    }
    out
}
