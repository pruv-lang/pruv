// LMAP-TM hand Rust: Lair 0e7fe6e4b src/backend/attention.ts decision half. Which rows a chat shows, in which order, their
// row kinds and the sources of request / detail / i18n texts, the quiet auto results, notice title / detail keys and the
// 200-unit arg clip. The host keeps every text (wire / wireKo / Korean literals, firstLine, structuredClone, object
// spreads); firstLine answers arrive as emptiness flags, Date.parse as Option<i64> (None = NaN).
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
pub enum AKind { Result, Plan, Failed, Unknown, Held, Approval, Question, Delegation, Checks, Budget, BrowserWait, Schedule, Sync }
#[derive(Clone, Copy, PartialEq)]
pub enum Origin { Other, Delivery, Schedule }
// Absent: no string (or empty); At: Date.parse value; Bad: a string Date.parse could not read (NaN).
#[derive(Clone, Copy, PartialEq)]
pub enum Stamp { Absent, At(i64), Bad }
#[derive(Clone, Copy, PartialEq)]
pub enum TStatus { Completed, Unknown, Interrupted, Failed }
#[derive(Clone, Copy, PartialEq)]
pub enum EndedKind { Result, Unknown, Failed }
#[derive(Clone, Copy, PartialEq)]
pub enum AprKind { Command, FileChange, BrowserOrigin, BrowserHandoff, BrowserAction, AppAction, McpTool, Elicitation, Question }
#[derive(Clone, Copy, PartialEq)]
pub enum CStat { Completed, Failed, Other }
#[derive(Clone, Copy, PartialEq)]
pub enum Restart { Off, Manual, Auto }
#[derive(Clone, Copy, PartialEq)]
pub enum TitleKey { Result, Plan, Failed, Unknown, Held, Approval, Question, Delegation, Checks, Budget }
#[derive(Clone, Copy, PartialEq)]
pub enum DetailKey { Finished, Failed, Held, Approval, Question, Elicitation, McpApproval }
#[derive(Clone, Copy, PartialEq)]
pub enum RowKind {
    Checks, TerminalAsk, TerminalDone, Elicitation, Question, Approval, EndedResult, EndedUnknown, EndedFailed,
    DelegationApproval, DelegationApply, RestartFailed, Plan, Budget, Held, BrowserWait,
}
#[derive(Clone, Copy, PartialEq)]
pub enum ReqSrc { NoReq, Prompt, AttachmentName, Delivery, AttachmentsOnly, Task, DefaultTask, Deliverable, Terminal }
#[derive(Clone, Copy, PartialEq)]
pub enum DetailSrc {
    Checks, TerminalAsking, TerminalDone, Elicitation, Question, QuestionFallback, BrowserOrigin, BrowserHandoff,
    BrowserActionName, BrowserActionOrigin, BrowserActionEmpty, AppActionTitle, AppActionFallback, Command, FileChangeFallback,
    RunCommandFallback, EndedLine, NoReplyFallback, UnknownFallback, FailedFallback, DelegationApproval, ApplyWaiting,
    RestartFailed, PlanLine, PlanFallback, BudgetHalted, HeldReason, HeldDefault, BrowserWaitHandoff, BrowserWaitTakeover,
}
#[derive(Clone, Copy, PartialEq)]
pub enum I18nSrc {
    NoKey, ChecksFailed, ElicitationRow, ElicitationRowEmpty, QuestionFallback, BrowserAction, CommandI18n, BrowserOrigin,
    BrowserHandoff, AppAction, FileChange, RunCommand, NoReply, ErrorKeyClipped, ProgressUnknown, ProgressFailed,
    DelegationApprovalCommand, ApplyWaiting, RestartFailed, RestartFailedUnknown, PlanWaiting, BudgetHalted, HeldReason,
    HeldDefault, BrowserWait, BrowserWaitTakeover,
}

pub struct QItem { pub kind: AKind, pub session: String, pub turn_found: bool, pub origin: Origin, pub schedule_id: String }
pub struct SchedSess { pub id: String, pub schedule_id: String, pub created_at: Option<i64> }
pub struct NoticeKeys { pub title: TitleKey, pub detail: DetailKey }
pub struct Approv {
    pub kind: AprKind, pub whole: bool, pub line: bool, pub i18n: bool, pub name: bool, pub origin: bool,
    pub title: bool, pub has_app: bool, pub plan: bool, pub human: bool, pub message: bool, pub question: bool,
}
pub struct Ended { pub status: TStatus, pub app_exit: bool, pub at: Option<i64>, pub line: bool, pub prompt: bool, pub attachment: bool, pub delivery: bool, pub error_i18n: bool }
pub struct Term { pub asking: bool, pub done: Stamp }
pub struct Del { pub pending: bool, pub task: bool, pub apply: usize, pub done: i64, pub done_ok: bool }
pub struct Comp {
    pub summary: bool, pub status: CStat, pub restart: Restart, pub after: String, pub has_after: bool, pub created: Option<i64>, pub completed: Option<i64>, pub completed_bad: bool,
    pub error_line: bool, pub error_i18n: bool,
}
pub struct Plan { pub pending: bool, pub line: bool }
pub struct HeldRow { pub held: bool, pub budget_id: String, pub has_budget: bool, pub line: bool, pub delivery: bool, pub reason: bool }
pub struct Wait { pub handoff: bool }
pub struct Row { pub kind: RowKind, pub index: usize, pub request: ReqSrc, pub detail: DetailSrc, pub i18n: I18nSrc, pub count: usize, pub whole: bool }
pub struct HeldPick { pub first: Option<usize>, pub count: usize }

// ---------------------------------------------------------------- quietAutoResults (20-51)
// Some(true): a delivery-only result (always dropped); Some(false): a schedule round (kept only when newest).
fn entry(item: &QItem) -> Option<bool> {
    if item.kind != AKind::Result || !item.turn_found { return None; }
    match item.origin {
        Origin::Delivery => Some(true),
        Origin::Schedule if !item.schedule_id.is_empty() => Some(false),
        _ => None,
    }
}

pub fn quiet_auto_results(items: &[QItem], sessions: &[SchedSess]) -> Vec<usize> {
    let mut any = false;
    let mut has_schedule = false;
    for item in items {
        match entry(item) {
            Some(true) => any = true,
            Some(false) => { any = true; has_schedule = true; }
            None => {}
        }
    }
    if !any { return (0..items.len()).collect(); }
    // the newest session per schedule id: a NaN time never wins and never loses its slot
    let mut newest: HashMap<&str, (usize, Option<i64>)> = HashMap::new();
    if has_schedule {
        for (i, s) in sessions.iter().enumerate() {
            let id = s.schedule_id.as_str();
            if id.is_empty() { continue; }
            match newest.get(id) {
                None => { newest.insert(id, (i, s.created_at)); }
                Some(&(_, best)) => {
                    if let (Some(at), Some(b)) = (s.created_at, best) {
                        if at > b { newest.insert(id, (i, s.created_at)); }
                    }
                }
            }
        }
    }
    let mut kept = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let keep = match entry(item) {
            None => true,
            Some(true) => false,
            Some(false) => {
                newest.get(item.schedule_id.as_str()).map_or(false, |&(at, _)| sessions[at].id == item.session)
            }
        };
        if keep { kept.push(i); }
    }
    kept
}

// ---------------------------------------------------------------- clippedKey (71-75)
// 200 UTF-16 units of the value, a split surrogate pair dropped; None when the value is not longer.
pub fn clip_arg(value: &str) -> Option<String> {
    let mut units = 0;
    for (at, c) in value.char_indices() {
        let width = c.len_utf16();
        if units + width > 200 { return Some(value[..at].to_string()); }
        units += width;
    }
    None
}

// ---------------------------------------------------------------- delegationRequest / endedDetailI18n (78-88)
pub fn delegation_request(has_task: bool) -> ReqSrc { if has_task { ReqSrc::Task } else { ReqSrc::DefaultTask } }

pub fn ended_detail(kind: EndedKind, line: bool, error_i18n: bool) -> (DetailSrc, I18nSrc) {
    match kind {
        EndedKind::Result => if line { (DetailSrc::EndedLine, I18nSrc::NoKey) } else { (DetailSrc::NoReplyFallback, I18nSrc::NoReply) },
        _ if line => (DetailSrc::EndedLine, if error_i18n { I18nSrc::ErrorKeyClipped } else { I18nSrc::NoKey }),
        EndedKind::Unknown => (DetailSrc::UnknownFallback, I18nSrc::ProgressUnknown),
        EndedKind::Failed => (DetailSrc::FailedFallback, I18nSrc::ProgressFailed),
    }
}

// ---------------------------------------------------------------- NOTICE_TITLE_KEYS / NOTICE_DETAIL_KEYS / noticeTextI18n (91-118)
pub fn notice_keys(kind: AKind, plan_pending: bool, body_key: Option<&str>) -> Option<NoticeKeys> {
    let title = if plan_pending { TitleKey::Plan } else {
        match kind {
            AKind::Result => TitleKey::Result, AKind::Plan => TitleKey::Plan, AKind::Failed => TitleKey::Failed,
            AKind::Unknown => TitleKey::Unknown, AKind::Held => TitleKey::Held, AKind::Approval => TitleKey::Approval,
            AKind::Question => TitleKey::Question, AKind::Delegation => TitleKey::Delegation, AKind::Checks => TitleKey::Checks,
            AKind::Budget => TitleKey::Budget, _ => return None,
        }
    };
    let detail = match body_key? {
        "wireWork.attention.finishedNotice" => DetailKey::Finished,
        "wireWork.attention.failedNotice" => DetailKey::Failed,
        "wireWork.attention.heldNotice" => DetailKey::Held,
        "wireWork.attention.approvalNotice" => DetailKey::Approval,
        "wireWork.attention.questionNotice" => DetailKey::Question,
        "wireWork.attention.elicitationNotice" => DetailKey::Elicitation,
        "wireWork.attention.mcpApproval" => DetailKey::McpApproval,
        _ => return None,
    };
    Some(NoticeKeys { title, detail })
}

// ---------------------------------------------------------------- attentionOf (124-284), decision half
// Lair's `!session.seenAt || Date.parse(at) > Date.parse(session.seenAt)`; a NaN on either side is false.
pub fn after_seen(at: Option<i64>, seen: Stamp) -> bool {
    match seen {
        Stamp::Absent => true,
        Stamp::At(s) => at.map_or(false, |a| a > s),
        Stamp::Bad => false,
    }
}

// Lair's apply rows skip with `seenAt && Date.parse(doneAt) <= Date.parse(seenAt)`: a NaN on either side does not skip.
fn apply_seen(at: Option<i64>, seen: Stamp) -> bool {
    match seen {
        Stamp::At(s) => at.map_or(false, |a| a <= s),
        _ => false,
    }
}

pub fn ended_kind(status: TStatus, app_exit: bool, at: Option<i64>, seen: Stamp) -> Option<EndedKind> {
    if status == TStatus::Interrupted && !app_exit { return None; }
    if !after_seen(at, seen) { return None; }
    Some(match status {
        TStatus::Completed => EndedKind::Result,
        TStatus::Unknown => EndedKind::Unknown,
        _ => EndedKind::Failed,
    })
}

fn stamp_ms(s: Stamp) -> Option<i64> { if let Stamp::At(v) = s { Some(v) } else { None } }

// the 2000 / 1000 UTF-16 unit check of a whole approval card (168)
pub fn approval_whole(command: &str, reason: &str) -> bool {
    fn within(text: &str, max: usize) -> bool {
        let mut n = 0;
        for c in text.chars() {
            n += c.len_utf16();
            if n > max { return false; }
        }
        true
    }
    within(command, 2000) && within(reason, 1000)
}

pub fn approval_detail(a: &Approv) -> (DetailSrc, I18nSrc) {
    let detail = match a.kind {
        AprKind::BrowserOrigin => DetailSrc::BrowserOrigin,
        AprKind::BrowserHandoff => DetailSrc::BrowserHandoff,
        AprKind::BrowserAction => if a.name { DetailSrc::BrowserActionName } else if a.origin { DetailSrc::BrowserActionOrigin } else { DetailSrc::BrowserActionEmpty },
        AprKind::AppAction => if a.title { DetailSrc::AppActionTitle } else { DetailSrc::AppActionFallback },
        _ => if a.line { DetailSrc::Command } else if a.kind == AprKind::FileChange { DetailSrc::FileChangeFallback } else { DetailSrc::RunCommandFallback },
    };
    let i18n = if a.kind == AprKind::BrowserAction { I18nSrc::BrowserAction }
        else if a.kind == AprKind::Command && a.i18n { I18nSrc::CommandI18n }
        else if a.kind == AprKind::BrowserOrigin { I18nSrc::BrowserOrigin }
        else if a.kind == AprKind::BrowserHandoff { I18nSrc::BrowserHandoff }
        else if a.kind == AprKind::AppAction && a.has_app && !a.plan && a.human { I18nSrc::AppAction }
        else if !a.line && a.kind != AprKind::AppAction { if a.kind == AprKind::FileChange { I18nSrc::FileChange } else { I18nSrc::RunCommand } }
        else { I18nSrc::NoKey };
    (detail, i18n)
}

// `completedAt ?? createdAt`: an unreadable completedAt string is NaN, it does not fall back to createdAt.
fn end_of(c: &Comp) -> Option<i64> {
    if c.completed_bad { None } else if c.completed.is_some() { c.completed } else { c.created }
}

pub fn failed_restart(comps: &[Comp], last: Option<&str>) -> Option<usize> {
    let last = last?;
    let end = |c: &Comp| end_of(c);
    for i in (0..comps.len()).rev() {
        let item = &comps[i];
        if !item.summary || item.status != CStat::Failed || item.restart != Restart::Auto || !item.has_after || item.after != last { continue; }
        let at = end(item);
        let superseded = comps.iter().any(|other| other.status == CStat::Completed && other.restart != Restart::Off
            && other.has_after && other.after == last
            && matches!((other.created, at), (Some(a), Some(b)) if a > b));
        if !superseded { return Some(i); }
    }
    None
}

pub fn held_pick(queue: &[HeldRow], halted_budget: Option<&str>) -> HeldPick {
    let mut first = None;
    let mut count = 0;
    for (i, item) in queue.iter().enumerate() {
        if !item.held { continue; }
        if let Some(id) = halted_budget {
            if item.has_budget && item.budget_id == id { continue; }
        }
        if first.is_none() { first = Some(i); }
        count += 1;
    }
    HeldPick { first, count }
}

fn row(kind: RowKind, index: usize, request: ReqSrc, detail: DetailSrc, i18n: I18nSrc) -> Row {
    Row { kind, index, request, detail, i18n, count: 0, whole: false }
}

#[allow(clippy::too_many_arguments)]
pub fn attention_rows(
    term: Option<&Term>, checks: usize, seen: Stamp, last_id: Option<&str>, last_prompt: bool, last_running: bool,
    approval: Option<&Approv>, ended: Option<&Ended>, dels: &[Del], comps: &[Comp], plans: &[Plan], budget: Option<&str>, budget_deliverable: bool,
    queue: &[HeldRow], waits: &[Wait],
) -> Vec<Row> {
    let mut rows = Vec::new();
    for i in 0..checks { rows.push(row(RowKind::Checks, i, ReqSrc::NoReq, DetailSrc::Checks, I18nSrc::ChecksFailed)); }
    if let Some(t) = term {
        if t.asking { rows.push(row(RowKind::TerminalAsk, 0, ReqSrc::Terminal, DetailSrc::TerminalAsking, I18nSrc::NoKey)); }
        if t.done != Stamp::Absent && after_seen(stamp_ms(t.done), seen) {
            rows.push(row(RowKind::TerminalDone, 0, ReqSrc::Terminal, DetailSrc::TerminalDone, I18nSrc::NoKey));
        }
        return rows;
    }
    if let (Some(_), Some(a)) = (last_id, approval) {
        if a.kind == AprKind::Elicitation {
            let i18n = if a.message { I18nSrc::ElicitationRow } else { I18nSrc::ElicitationRowEmpty };
            rows.push(row(RowKind::Elicitation, 0, ReqSrc::Prompt, DetailSrc::Elicitation, i18n));
        } else if a.kind == AprKind::Question {
            let (detail, i18n) = if a.question { (DetailSrc::Question, I18nSrc::NoKey) } else { (DetailSrc::QuestionFallback, I18nSrc::QuestionFallback) };
            rows.push(row(RowKind::Question, 0, ReqSrc::Prompt, detail, i18n));
        } else {
            let (detail, i18n) = approval_detail(a);
            let mut r = row(RowKind::Approval, 0, ReqSrc::Prompt, detail, i18n);
            r.whole = a.whole;
            rows.push(r);
        }
    }
    if let Some(e) = ended {
        if let Some(kind) = ended_kind(e.status, e.app_exit, e.at, seen) {
            let (detail, i18n) = ended_detail(kind, e.line, e.error_i18n);
            let request = if e.prompt { ReqSrc::Prompt } else if e.attachment { ReqSrc::AttachmentName } else if e.delivery { ReqSrc::Delivery } else { ReqSrc::NoReq };
            let kind = match kind { EndedKind::Result => RowKind::EndedResult, EndedKind::Unknown => RowKind::EndedUnknown, EndedKind::Failed => RowKind::EndedFailed };
            rows.push(row(kind, 0, request, detail, i18n));
        }
    }
    for (i, d) in dels.iter().enumerate() {
        if d.pending {
            rows.push(row(RowKind::DelegationApproval, i, delegation_request(d.task), DetailSrc::DelegationApproval, I18nSrc::DelegationApprovalCommand));
        }
    }
    for (i, d) in dels.iter().enumerate() {
        if d.apply == 0 || apply_seen(if d.done_ok { Some(d.done) } else { None }, seen) { continue; }
        let mut r = row(RowKind::DelegationApply, i, delegation_request(d.task), DetailSrc::ApplyWaiting, I18nSrc::ApplyWaiting);
        r.count = d.apply;
        rows.push(r);
    }
    if let (Some(at), Some(last)) = (failed_restart(comps, last_id), last_id) {
        let _ = last;
        let c = &comps[at];
        if after_seen(end_of(c), seen) {
            let i18n = if c.error_i18n { I18nSrc::ErrorKeyClipped } else if c.error_line { I18nSrc::RestartFailed } else { I18nSrc::RestartFailedUnknown };
            rows.push(row(RowKind::RestartFailed, at, ReqSrc::Prompt, DetailSrc::RestartFailed, i18n));
        }
    }
    for (i, p) in plans.iter().enumerate() {
        if !p.pending { continue; }
        let (detail, i18n) = if p.line { (DetailSrc::PlanLine, I18nSrc::NoKey) } else { (DetailSrc::PlanFallback, I18nSrc::PlanWaiting) };
        rows.push(row(RowKind::Plan, i, ReqSrc::Prompt, detail, i18n));
    }
    if budget.is_some() {
        let request = if budget_deliverable { ReqSrc::Deliverable } else if last_prompt { ReqSrc::Prompt } else { ReqSrc::NoReq };
        rows.push(row(RowKind::Budget, 0, request, DetailSrc::BudgetHalted, I18nSrc::BudgetHalted));
    }
    let pick = held_pick(queue, budget);
    if let Some(at) = pick.first {
        let h = &queue[at];
        let request = if h.line { ReqSrc::Prompt } else if h.delivery { ReqSrc::Delivery } else { ReqSrc::AttachmentsOnly };
        let (detail, i18n) = if h.reason { (DetailSrc::HeldReason, I18nSrc::HeldReason) } else { (DetailSrc::HeldDefault, I18nSrc::HeldDefault) };
        let mut r = row(RowKind::Held, at, request, detail, i18n);
        r.count = pick.count;
        rows.push(r);
    }
    if last_id.is_some() && !last_running {
        for (i, w) in waits.iter().enumerate() {
            let (detail, i18n) = if w.handoff { (DetailSrc::BrowserWaitHandoff, I18nSrc::BrowserWait) } else { (DetailSrc::BrowserWaitTakeover, I18nSrc::BrowserWaitTakeover) };
            rows.push(row(RowKind::BrowserWait, i, ReqSrc::Prompt, detail, i18n));
        }
    }
    rows
}
