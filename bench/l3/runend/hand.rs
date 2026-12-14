use std::collections::{HashMap, HashSet};
#[derive(Clone)]
pub struct Arg {
    pub name: String,
    pub value: String,
    pub numeric: bool,
}
#[derive(Clone)]
pub struct Wire {
    pub key: String,
    pub args: Vec<Arg>,
}
#[derive(Clone)]
pub struct Hold {
    pub text: String,
    pub wire: Wire,
}
#[derive(Clone)]
pub struct Language {
    pub keys: Vec<String>,
    pub escaped: Vec<String>,
}
#[derive(Clone)]
pub struct Wait {
    pub batch: String,
    pub memory: bool,
    pub prep: bool,
    pub update: bool,
    pub admin: String,
    pub children: bool,
}
#[derive(Clone)]
pub struct Sender {
    pub via: String,
    pub device: String,
    pub ai: bool,
    pub title: Option<String>,
    pub session: String,
    pub turn_id: String,
    pub chain: Option<String>,
    pub count: Option<usize>,
    pub scheduled: bool,
    pub payload: String,
}
#[derive(Clone)]
pub struct Budget {
    pub session: String,
    pub id: String,
}
#[derive(Clone)]
pub struct FileRef {
    pub id: String,
    pub payload: String,
}
#[derive(Clone)]
pub struct Receipt {
    pub host: String,
    pub id: String,
}
#[derive(Clone)]
pub struct Queued {
    pub id: String,
    pub text: String,
    pub created: String,
    pub state: String,
    pub delivery: bool,
    pub files: Vec<FileRef>,
    pub sender: Option<Sender>,
    pub written: bool,
    pub budget: Option<Budget>,
    pub wait: Wait,
    pub continuation: String,
    pub folder: bool,
    pub execution: Option<String>,
    pub topic: Option<String>,
    pub source: Option<String>,
    pub approval: Option<String>,
    pub omit: bool,
    pub auto: Option<String>,
    pub choice: Option<String>,
    pub mode: Option<String>,
    pub plan: Option<String>,
    pub revise: Option<String>,
    pub held_for: Option<String>,
    pub reason: Option<String>,
    pub reason_wire: Option<Wire>,
}
#[derive(Clone)]
pub struct Steer {
    pub deliveries: usize,
    pub status: String,
    pub via: String,
}
#[derive(Clone)]
pub struct Turn {
    pub id: String,
    pub status: String,
    pub completed: String,
    pub plan: Option<String>,
    pub origin: Option<String>,
    pub previous: Option<String>,
    pub steers: Vec<Steer>,
    pub via: String,
    pub delivery: bool,
    pub prompt: String,
    pub files: usize,
    pub recovery_end: Option<String>,
    pub progress: String,
    pub progress_wire: Option<Wire>,
    pub error: Option<String>,
    pub error_wire: Option<Wire>,
    pub failure: Option<String>,
    pub cause: Option<String>,
    pub reply: String,
    pub report: Option<String>,
}
#[derive(Clone)]
pub struct Recovery {
    pub turn_id: String,
    pub origin: String,
}
#[derive(Clone)]
pub struct Session {
    pub turns: Vec<Turn>,
    pub queue: Vec<Queued>,
    pub recovery: Option<Recovery>,
}
#[derive(Clone)]
pub struct Parsed {
    pub body: String,
    pub blocks: Blocks,
}
#[derive(Clone)]
pub struct Blocks {
    pub report: Option<String>,
    pub suggestions: Vec<String>,
    pub memory: Vec<String>,
}
#[derive(Clone)]
pub struct Activity {
    pub kind: String,
    pub detail: Option<String>,
    pub title: String,
    pub parsed: Blocks,
}
#[derive(Clone)]
pub struct View {
    pub notes: Vec<String>,
    pub body: String,
    pub last: String,
}
#[derive(Clone)]
pub struct Reasons {
    pub ko: String,
    pub en: String,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    EngineFailure,
    ExecutionUnknownError,
    WireError,
    Abort,
    Other,
}
#[derive(Clone)]
pub struct Failure {
    pub kind: Kind,
    pub message: String,
    pub failure: Option<String>,
    pub cause: Option<String>,
    pub wire: Option<Wire>,
}
#[derive(Clone)]
pub struct Notice {
    pub kind: String,
    pub id: String,
    pub pending: bool,
    pub automatic: bool,
    pub body: String,
    pub wire: Option<Wire>,
}
#[derive(Clone)]
pub struct Spec {
    pub id: String,
    pub source: Option<String>,
    pub text: String,
    pub files: Vec<FileRef>,
    pub batch: Vec<usize>,
    pub receipts: Vec<Receipt>,
    pub sender: Option<Sender>,
    pub approval: Option<String>,
    pub written: bool,
    pub omit: bool,
    pub auto: Option<String>,
    pub execution: Option<String>,
    pub topic: Option<String>,
    pub choice: Option<String>,
    pub mode: Option<String>,
    pub approve: Option<String>,
    pub revise: Option<String>,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Origin {
    Ai,
    Delivery,
    Schedule,
}
#[derive(Clone)]
pub struct Changes {
    pub held: bool,
    pub before_cancel: Session,
    pub cancelled: bool,
    pub after_cancel: Session,
    pub released: Session,
}
#[derive(Clone)]
pub struct Progress {
    pub text: String,
    pub msg: Option<Wire>,
}
#[derive(Clone)]
pub struct Selection {
    pub spec: Option<Spec>,
}
#[derive(Clone)]
pub struct Refs {
    pub items: Vec<Receipt>,
}
#[derive(Clone)]
pub struct Attention {
    pub origin: Option<Origin>,
    pub notice: Option<Notice>,
}
// JS whitespace and Markdown prefixes shared with browserappr.
fn space_at(t: &[u8], k: usize) -> usize {
    let n = t.len();
    let c = t[k];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if c == 194 && k + 1 < n && t[k + 1] == 160 {
        return 2;
    }
    if k + 2 < n {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226
                && d == 128
                && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

/// Byte length of a JS white space / line terminator char ending at hi (lo < hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if hi - lo >= 2 && t[hi - 2] == 194 && c == 160 {
        return 2;
    }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226
                && d == 128
                && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        {
            return 3;
        }
    }
    0
}

/// JS `trim()`.
fn trimmed(t: &str) -> &str {
    let b = t.as_bytes();
    let mut lo = 0;
    while lo < b.len() {
        let w = space_at(b, lo);
        if w == 0 {
            break;
        }
        lo += w;
    }
    let mut hi = b.len();
    while hi > lo {
        let w = space_before(b, lo, hi);
        if w == 0 {
            break;
        }
        hi -= w;
    }
    &t[lo..hi]
}

/// Byte count of the markdown prefix `#{1,6}\s+`, `[-*>]\s+` or `\d+\.\s+` of a trimmed line, 0 if none.
fn md_prefix(t: &[u8]) -> usize {
    let n = t.len();
    if n == 0 {
        return 0;
    }
    let c = t[0];
    let mut k = 0;
    if c == b'#' {
        while k < n && k < 7 && t[k] == b'#' {
            k += 1;
        }
        if k > 6 {
            return 0;
        }
    } else if c == b'-' || c == b'*' || c == b'>' {
        k = 1;
    } else if c.is_ascii_digit() {
        while k < n && t[k].is_ascii_digit() {
            k += 1;
        }
        if k >= n || t[k] != b'.' {
            return 0;
        }
        k += 1;
    } else {
        return 0;
    }
    if k >= n {
        return 0;
    }
    if space_at(t, k) == 0 {
        return 0;
    }
    while k < n {
        let w = space_at(t, k);
        if w == 0 {
            break;
        }
        k += w;
    }
    k
}

fn stripped(line: &str) -> &str {
    &line[md_prefix(line.as_bytes())..]
}

#[path = "../keyredact/hand/keyredact.rs"]
mod keyredact;

fn cut(text: &str, mut left: usize) -> usize {
    for (i, c) in text.char_indices() {
        if c.len_utf16() > left {
            return i;
        }
        left -= c.len_utf16();
    }
    text.len()
}
fn first_line(out: &mut String, text: &str, l: &Language) {
    let masked = keyredact::redact_provider_keys(text, &l.keys, &l.escaped);
    for raw in masked.split('\n') {
        let line = trimmed(raw);
        if line.is_empty() {
            continue;
        }
        let clean = stripped(line).replace("**", "");
        let plain = trimmed(&clean);
        let end = cut(plain, 80);
        out.push_str(&plain[..end]);
        if end < plain.len() {
            out.push_str("…");
        }
        return;
    }
}

fn wire(key: &str) -> Wire {
    Wire {
        key: key.into(),
        args: vec![],
    }
}
fn arg(name: &str, value: &str) -> Arg {
    Arg {
        name: name.into(),
        value: value.into(),
        numeric: false,
    }
}
fn one_arg(key: &str, name: &str, value: &str) -> Wire {
    Wire {
        key: key.into(),
        args: vec![arg(name, value)],
    }
}
fn hold(text: &str, key: &str) -> Hold {
    Hold {
        text: text.into(),
        wire: wire(key),
    }
}
pub fn stopped_hold() -> Hold {
    hold("중지해서 멈춰 뒀어.", "wireWork.held.stopped")
}
const WAIT: &str = "자동으로 이어 가기를 기다리고 있어.";
const FAILED: &str = "앞 요청이 실패해 멈춰 뒀어.";
const RECOVERY: &str = "wireWork.held.recoveryWaiting";
const PREVIOUS: &str = "wireWork.held.previousFailed";
pub fn queue_hold_after(t: &Turn, waiting: bool) -> Hold {
    if waiting {
        return hold(WAIT, RECOVERY);
    }
    match t.status.as_str() {
        "interrupted" => stopped_hold(),
        "unknown" => hold(
            "앞 요청의 결과를 확인하지 못해 멈춰 뒀어.",
            "wireWork.held.previousUnknown",
        ),
        _ => hold(FAILED, PREVIOUS),
    }
}
pub fn queued_only_after_end(t: &Turn, s: &Session) -> bool {
    if t.status != "interrupted" || t.completed.is_empty() {
        return false;
    }
    let mut found = false;
    for q in &s.queue {
        if q.state == "pending" {
            if q.delivery || q.created <= t.completed {
                return false;
            }
            found = true;
        }
    }
    found
}
fn matches_hold(q: &Queued, key: &str, text: &str) -> bool {
    match &q.reason_wire {
        Some(w) => w.key == key,
        None => q.reason.as_deref() == Some(text),
    }
}
fn release_hold_text(s: &mut Session, origin: &str) {
    for q in &mut s.queue {
        if q.state == "held"
            && q.held_for.as_deref() == Some(origin)
            && matches_hold(q, RECOVERY, WAIT)
        {
            q.reason = Some(FAILED.into());
            q.reason_wire = Some(wire(PREVIOUS));
        }
    }
}
fn present(x: &Option<String>) -> bool {
    x.as_ref().is_some_and(|x| !x.is_empty())
}
fn hold_for_recovery(s: &mut Session, origin: &str) -> bool {
    let mut changed = false;
    for q in &mut s.queue {
        if q.delivery
            && q.state == "held"
            && !present(&q.held_for)
            && matches_hold(q, PREVIOUS, FAILED)
        {
            q.held_for = Some(origin.into());
            q.reason = Some(WAIT.into());
            q.reason_wire = Some(wire(RECOVERY));
            changed = true;
        }
    }
    changed
}
fn cancel_recovery_in(s: &mut Session, end: &str) -> bool {
    let Some(r) = s.recovery.take() else {
        return false;
    };
    if let Some(t) = s.turns.iter_mut().find(|t| t.id == r.turn_id) {
        t.recovery_end = Some(end.into())
    }
    release_hold_text(s, &r.origin);
    true
}
fn supersede_pending_plans(s: &mut Session, id: &str) {
    for t in &mut s.turns {
        if t.id != id && t.plan.as_deref() == Some("pending") {
            t.plan = Some("superseded".into())
        }
    }
}
fn same_sent_from(a: &Option<Sender>, b: &Option<Sender>) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return a.is_none() && b.is_none();
    };
    a.via == b.via
        && match a.via.as_str() {
            "remote" => a.device == b.device && a.ai == b.ai && a.title == b.title,
            "ai" => {
                a.session == b.session
                    && a.turn_id == b.turn_id
                    && a.chain == b.chain
                    && a.count == b.count
            }
            "local" => a.scheduled == b.scheduled,
            _ => true,
        }
}
fn same_budget_ref(a: &Option<Budget>, b: &Option<Budget>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.session == b.session && a.id == b.id,
        (None, None) => true,
        _ => false,
    }
}
pub fn take_queue_batch(s: &Session, user_first: bool, waiting: &str) -> Vec<usize> {
    let mut batch: Vec<usize> = vec![];
    let (mut units, mut files) = (0, 0);
    let mut origin: Option<usize> = None;
    for pass in 0..if user_first { 2 } else { 1 } {
        for (i, q) in s.queue.iter().enumerate() {
            if user_first && q.delivery != (pass == 1) {
                continue;
            }
            if !waiting.is_empty() {
                if q.state != "waiting" || q.wait.batch != waiting {
                    continue;
                }
            } else if q.state != "pending" {
                continue;
            }
            if !q.continuation.is_empty()
                || q.folder && waiting.is_empty()
                || q.execution.is_some()
                || present(&q.topic)
            {
                if batch.is_empty() {
                    batch.push(i)
                }
                return batch;
            }
            if !q.delivery {
                if let Some(k) = origin {
                    let first = &s.queue[k];
                    if !same_sent_from(&first.sender, &q.sender) || first.written != q.written {
                        return batch;
                    }
                } else {
                    origin = Some(i)
                }
            }
            if let Some(&h) = batch.first() {
                if !same_budget_ref(&s.queue[h].budget, &q.budget) {
                    return batch;
                }
            }
            let n = q.text.encode_utf16().count();
            let sep = if !batch.is_empty() && n > 0 { 2 } else { 0 };
            if !batch.is_empty() && (units + n + sep > 50000 || files + q.files.len() > 16) {
                return batch;
            }
            units += n + sep;
            files += q.files.len();
            batch.push(i);
        }
    }
    batch
}
fn queued_turn_spec(s: &Session, batch: Vec<usize>, receipts: Vec<Receipt>) -> Option<Spec> {
    let head = s.queue.get(*batch.first()?)?;
    let mut slots = HashMap::new();
    let mut files = Vec::new();
    let mut text = String::new();
    let mut origin = None;
    let mut all_ai = true;
    let mut choice = None;
    for &k in &batch {
        let item = s.queue.get(k)?;
        if !item.delivery {
            origin.get_or_insert(k);
            all_ai &= item.written;
        }
        if choice.is_none() {
            choice = item.choice.clone()
        }
        if !item.text.is_empty() {
            if !text.is_empty() {
                text.push_str("\n\n")
            }
            text.push_str(&item.text)
        }
        for f in &item.files {
            if let Some(&at) = slots.get(f.id.as_str()) {
                files[at] = f.clone()
            } else {
                slots.insert(f.id.as_str(), files.len());
                files.push(f.clone())
            }
        }
    }
    let user = origin.map(|k| &s.queue[k]);
    let sender = user.and_then(|u| u.sender.clone());
    let approval = sender
        .as_ref()
        .and_then(|_| user?.approval.clone())
        .filter(|a| !a.is_empty());
    let folder = |x: &Option<String>| {
        if head.folder && present(x) {
            x.clone()
        } else {
            None
        }
    };
    Some(Spec {
        id: user.unwrap_or(head).id.clone(),
        source: user.and_then(|u| u.source.clone()),
        text,
        files,
        batch,
        receipts,
        sender,
        approval,
        written: user.is_some() && all_ai,
        omit: head.omit,
        auto: head.auto.clone(),
        execution: head.execution.clone(),
        topic: head.topic.as_ref().filter(|s| !s.is_empty()).cloned(),
        choice,
        mode: folder(&head.mode),
        approve: folder(&head.plan),
        revise: folder(&head.revise),
    })
}

fn human_steer(t: &Turn) -> bool {
    t.steers
        .iter()
        .any(|st| st.deliveries == 0 && st.status != "sending" && st.via != "ai")
}
fn classify(t: &Turn, head: &Turn, id: &str, running: &HashSet<&str>) -> Option<Origin> {
    if t.status != "completed"
        || t.plan.as_deref() == Some("pending")
        || human_steer(t)
        || human_steer(head)
    {
        return None;
    }
    if head.via == "ai" {
        return Some(Origin::Ai);
    }
    if head.delivery && head.files == 0 && trimmed(&head.prompt).is_empty() {
        return Some(Origin::Delivery);
    }
    running.contains(id).then_some(Origin::Schedule)
}
fn auto_origin(s: &Session, at: usize, running: &HashSet<&str>) -> Option<Origin> {
    let t = &s.turns[at];
    let mut seen = HashSet::new();
    seen.insert(t.id.as_str());
    let mut current = at;
    for _ in 0..s.turns.len() {
        let head = &s.turns[current];
        let id = head
            .origin
            .as_deref()
            .or(head.previous.as_deref())
            .unwrap_or("");
        if id.is_empty() || seen.contains(id) {
            return classify(t, head, &head.id, running);
        }
        seen.insert(id);
        let Some(i) = s.turns.iter().rposition(|t| t.id == id) else {
            return classify(t, head, id, running);
        };
        current = i;
    }
    None
}
fn refusal(text: &str, key: &str) -> Failure {
    Failure {
        kind: Kind::WireError,
        message: text.into(),
        failure: None,
        cause: None,
        wire: Some(wire(key)),
    }
}
pub fn waiting_send_refusal(w: &Wait) -> Failure {
    if w.memory {
        return refusal(
            "메모리 부족으로 대기 중입니다. 여유가 생기면 자동으로 시작합니다.",
            "wireWork.wait.memory",
        );
    }
    if w.prep {
        return refusal(
            "작업트리 준비가 끝나야 시작해. 지금 보낼 수 없어.",
            "wireRequests.runEnd.sendPrepWaiting",
        );
    }
    if w.update {
        return refusal(
            "엔진 업데이트가 끝나야 시작해. 지금 보낼 수 없어.",
            "wireRequests.runEnd.sendEngineUpdateWaiting",
        );
    }
    if !w.admin.is_empty() {
        let mut text = String::from("진행 중인 작업(");
        text.push_str(&w.admin);
        text.push_str(")이 끝나야 시작해. 지금 보낼 수 없어.");
        return Failure {
            kind: Kind::WireError,
            message: text,
            failure: None,
            cause: None,
            wire: Some(one_arg(
                "wireRequests.runEnd.sendAdminWaiting",
                "name",
                &w.admin,
            )),
        };
    }
    if w.children {
        return refusal("같은 부모의 하위 대화가 동시 상한만큼 돌고 있어 자리가 나야 시작해. 지금 보낼 수 없어.","wireWork.request.sendChildrenWaiting");
    }
    refusal(
        "같은 폴더를 쓰는 다른 대화가 끝나야 시작해. 지금 보낼 수 없어.",
        "wireRequests.runEnd.sendFolderWaiting",
    )
}
fn display_text(v: &View) -> String {
    let mut out = String::new();
    for part in v.notes.iter().chain([&v.body]) {
        if !trimmed(part).is_empty() {
            if !out.is_empty() {
                out.push_str("\n\n")
            }
            out.push_str(part)
        }
    }
    if out.is_empty() {
        out.push_str(&v.last)
    }
    out
}
fn failed_notice_i18n(t: &Turn, line: &str, reasons: &Reasons, l: &Language) -> Option<Wire> {
    if line.is_empty() {
        return Some(wire("wireWork.progress.failed"));
    }
    t.error_wire.as_ref()?;
    let mut ko = String::new();
    let mut en = String::new();
    first_line(&mut ko, &reasons.ko, l);
    first_line(&mut en, &reasons.en, l);
    let mut args = vec![];
    args.push(Arg {
        name: "reason".into(),
        value: ko,
        numeric: false,
    });
    args.push(Arg {
        name: "reasonEn".into(),
        value: en,
        numeric: false,
    });
    Some(Wire {
        key: "wireWork.attention.failedNotice".into(),
        args,
    })
}
fn turn_end_notice(
    s: &Session,
    at: usize,
    running: &HashSet<&str>,
    v: &View,
    reasons: &Reasons,
    l: &Language,
) -> Option<Notice> {
    let t = &s.turns[at];
    if t.status == "interrupted" {
        return None;
    }
    if t.status == "completed" {
        let automatic = auto_origin(s, at, running).is_some();
        let display = display_text(v);
        let mut line = String::new();
        first_line(&mut line, &display, l);
        let mut body = String::from("끝났어 · ");
        let msg = if !line.is_empty() {
            body.push_str(&line);
            one_arg("wireWork.attention.finishedNotice", "line", &line)
        } else {
            body.push_str("답 없이 끝났어.");
            wire("wireWork.attention.noReply")
        };
        return Some(Notice {
            kind: "result".into(),
            id: t.id.clone(),
            pending: t.plan.as_deref() == Some("pending"),
            automatic,
            body,
            wire: Some(msg),
        });
    }
    if t.status == "unknown" {
        return Some(Notice {
            kind: "unknown".into(),
            id: t.id.clone(),
            pending: false,
            automatic: false,
            body: "실행 결과를 확인하지 못했어.".into(),
            wire: Some(wire("wireWork.progress.unknown")),
        });
    }
    let mut line = String::new();
    if let Some(error) = &t.error {
        first_line(&mut line, error, l)
    }
    let mut body = String::from("실패했어 · ");
    body.push_str(if line.is_empty() {
        "실행에 실패했어."
    } else {
        &line
    });
    Some(Notice {
        kind: "failed".into(),
        id: t.id.clone(),
        pending: false,
        automatic: false,
        body,
        wire: failed_notice_i18n(t, &line, reasons, l),
    })
}
fn has_blocks(p: &Blocks) -> bool {
    p.report.is_some() || !p.suggestions.is_empty() || !p.memory.is_empty()
}
pub fn with_note_blocks(mut parsed: Parsed, activity: &[Activity]) -> Parsed {
    if !has_blocks(&parsed.blocks) {
        for a in activity.iter().rev() {
            let source = a.detail.as_ref().unwrap_or(&a.title);
            if a.kind == "note" && source.contains("LAIR_") && has_blocks(&a.parsed) {
                parsed.blocks = a.parsed.clone();
                break;
            }
        }
    }
    parsed
}
fn contains_ci(text: &str, pattern: &str) -> bool {
    text.as_bytes()
        .windows(pattern.len())
        .any(|w| w.eq_ignore_ascii_case(pattern.as_bytes()))
}
fn local_overflow(failure: &Option<String>, text: &str) -> bool {
    failure.as_deref() == Some("context-window")
        && !text.is_empty()
        && (contains_ci(text, "autocompact is thrashing")
            || !contains_ci(text, "output")
                && (contains_ci(text, "prompt is too long")
                    || contains_ci(text, "exceeds the context")
                    || contains_ci(text, "exceeds the available context")
                    || contains_ci(text, "too many tokens")
                    || contains_ci(text, "context length exceeded")
                    || contains_ci(text, "context window exceeded")))
}
fn set_progress(t: &mut Turn, text: String, msg: Option<Wire>) {
    t.progress = text;
    t.progress_wire = msg
}
fn masked_wire(o: &Option<Wire>, l: &Language) -> Option<Wire> {
    let w = o.as_ref()?;
    let mut args = vec![];
    for a in &w.args {
        let value = if a.numeric {
            a.value.clone()
        } else {
            keyredact::redact_provider_keys(&a.value, &l.keys, &l.escaped)
        };
        args.push(Arg {
            name: a.name.clone(),
            value,
            numeric: a.numeric,
        })
    }
    Some(Wire {
        key: w.key.clone(),
        args,
    })
}
fn settle_turn_failure(t: &mut Turn, e: &Failure, local: bool, parsed: &Parsed, l: &Language) {
    let (status, text, key) = match e.kind {
        Kind::ExecutionUnknownError => (
            "unknown",
            "실행 결과 확인 필요",
            "wireWork.progress.unknown",
        ),
        Kind::Abort => ("interrupted", "중단됨", "wireWork.progress.interrupted"),
        _ => ("failed", "실행 실패", "wireWork.progress.failed"),
    };
    t.status = status.into();
    set_progress(t, text.into(), Some(wire(key)));
    let masked = keyredact::redact_provider_keys(&e.message, &l.keys, &l.escaped);
    t.error_wire = masked_wire(&e.wire, l);
    if e.kind == Kind::EngineFailure {
        t.failure = e.failure.clone();
        if present(&e.cause) {
            t.cause = e.cause.clone()
        } else if local && local_overflow(&e.failure, &masked) {
            t.cause = Some("local-input".into())
        }
    }
    t.error = Some(masked);
    t.reply = parsed.body.clone();
    if parsed.blocks.report.is_some() {
        t.report = parsed.blocks.report.clone()
    }
}

// Judge only.
pub fn observe_changes(s: &Session, origin: &str, end: &str, id: &str) -> Changes {
    let mut copy = s.clone();
    let held = hold_for_recovery(&mut copy, origin);
    let before_cancel = copy.clone();
    let cancelled = cancel_recovery_in(&mut copy, end);
    supersede_pending_plans(&mut copy, id);
    let mut released = s.clone();
    release_hold_text(&mut released, origin);
    Changes {
        held,
        before_cancel,
        cancelled,
        after_cancel: copy,
        released,
    }
}
pub fn observe_failure(t: &Turn, e: &Failure, local: bool, parsed: &Parsed, l: &Language) -> Turn {
    let mut copy = t.clone();
    settle_turn_failure(&mut copy, e, local, parsed, l);
    copy
}
pub fn observe_progress(t: &Turn, p: Progress) -> Turn {
    let mut copy = t.clone();
    set_progress(&mut copy, p.text, p.msg);
    copy
}
pub fn observe_spec(s: &Session, user_first: bool, waiting: &str, input: Refs) -> Selection {
    Selection {
        spec: queued_turn_spec(s, take_queue_batch(s, user_first, waiting), input.items),
    }
}
pub fn observe_attention(
    s: &Session,
    at: usize,
    ids: &[String],
    v: &View,
    reasons: &Reasons,
    l: &Language,
) -> Attention {
    let mut running = HashSet::new();
    for id in ids {
        running.insert(id.as_str());
    }
    Attention {
        origin: auto_origin(s, at, &running),
        notice: turn_end_notice(s, at, &running, v, reasons, l),
    }
}
