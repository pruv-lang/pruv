// A single allocation for all nodes. Direct children occupy a contiguous range.
// The decoder preserves Object.keys order and emits only the last value of a key.
pub enum Value {
    Null,
    Flag(bool),
    Number(f64),
    Text(String),
    Array(usize, usize),
    Object(usize, usize),
}
pub struct Node {
    pub key: String,
    pub value: Value,
}
#[derive(Clone)]
pub struct Answer {
    pub key: String,
    pub value: String,
}
#[derive(Clone)]
pub struct Question {
    pub question: String,
    pub header: String,
    pub options: Vec<QuestionOption>,
    pub multi_select: bool,
}
#[derive(Clone)]
pub struct QuestionOption {
    pub label: String,
    pub description: String,
}
struct Span {
    lo: usize,
    hi: usize,
}
fn span(doc: &[Node], i: usize, object: bool) -> Span {
    if i < doc.len() {
        match doc[i].value {
            Value::Object(lo, hi) if object && lo > 0 && lo <= hi && hi <= doc.len() => {
                return Span { lo, hi }
            }
            Value::Array(lo, hi) if !object && lo > 0 && lo <= hi && hi <= doc.len() => {
                return Span { lo, hi }
            }
            _ => {}
        }
    }
    Span { lo: 0, hi: 0 }
}
fn find(doc: &[Node], i: usize, key: &str) -> usize {
    let r = span(doc, i, true);
    for j in r.lo..r.hi {
        if doc[j].key == key {
            return j;
        }
    }
    doc.len()
}
fn nonblank(s: &str) -> bool {
    for c in s.chars() {
        if c != '\u{feff}' && (c == '\u{85}' || !c.is_whitespace()) {
            return true;
        }
    }
    false
}
fn short_text(doc: &[Node], i: usize, max: usize, filled: bool) -> bool {
    i < doc.len()
        && matches!(&doc[i].value, Value::Text(s) if (!filled || nonblank(s)) && s.encode_utf16().count() <= max)
}
pub fn valid_answers(qs: &[Question], doc: &[Node]) -> bool {
    let a = span(doc, 0, true);
    if a.lo == 0 || a.hi - a.lo != qs.len() {
        return false;
    }
    for q in qs {
        if !short_text(doc, find(doc, 0, &q.question), 4000, true) {
            return false;
        }
    }
    true
}
// Answer maps have at most four distinct keys. Undefined is the empty map.
pub fn same_answers(left: &Option<Vec<Answer>>, right: &Option<Vec<Answer>>) -> bool {
    let Some(a) = left else {
        if let Some(other) = right {
            return other.is_empty();
        }
        return true;
    };
    let Some(b) = right else { return a.is_empty() };
    if a.len() != b.len() {
        return false;
    }
    for x in a {
        let mut found = false;
        for y in b {
            if x.key == y.key {
                if x.value != y.value {
                    return false;
                }
                found = true;
                break;
            }
        }
        if !found {
            return false;
        }
    }
    true
}

pub const COMMAND_ALLOWS_MAX: i64 = 50;
pub const COMMAND_ALLOW_COMMAND_MAX: i64 = 4000;
pub const COMMAND_ALLOWS_PAGE: i64 = 20;

// `from?: AnsweredFrom`: absent, 'local', 'device'
pub const FROM_NONE: i64 = 0;
pub const FROM_LOCAL: i64 = 1;
pub const FROM_DEVICE: i64 = 2;

// `nextOffset` absent
pub const NO_NEXT: i64 = -1;

// Number.MAX_SAFE_INTEGER
pub const SAFE_MAX: i64 = 9007199254740991;

pub struct CommandAllow {
    pub id: String,
    pub engine: String,
    pub tool: String,
    pub command: String,
    pub cwd: String,
    pub at: String,
    pub from: i64,
}

// ---------------------------------------------------------------- sameCommandAllowKey
pub fn same_command_allow_key(a_engine: &str, a_tool: &str, a_command: &str, a_cwd: &str,
                              b_engine: &str, b_tool: &str, b_command: &str, b_cwd: &str) -> bool {
    a_engine == b_engine && a_tool == b_tool && a_command == b_command && a_cwd == b_cwd
}
// ---------------------------------------------------------------- findCommandAllow
// The index of the first item with the key, NO_NEXT (-1) for undefined.
pub fn find_command_allow(list: &[CommandAllow], engine: &str, tool: &str, command: &str, cwd: &str) -> i64 {
    let mut i = 0;
    while i < list.len() {
        let item = &list[i];
        if same_command_allow_key(&item.engine, &item.tool, &item.command, &item.cwd, engine, tool, command, cwd) {
            return i as i64;
        }
        i += 1;
    }
    -1
}

// ---------------------------------------------------------------- addCommandAllow
// `a < b` on `at`, by bytes (KD-1: the TS compares UTF-16 units).
fn at_less(a: &str, b: &str) -> bool {
    let x = a.as_bytes();
    let y = b.as_bytes();
    let mut k = 0;
    while k < x.len() && k < y.len() {
        if x[k] != y[k] {
            return x[k] < y[k];
        }
        k += 1;
    }
    x.len() < y.len()
}

// One field of `{ ...item }`: one allocation.
fn own(s: &str) -> String {
    s.to_string()
}

// `{ ...item }`, with `at` / `from` replaced for the item that has the key of `next`.
fn copy_allow(a: &CommandAllow, at: &str, from: i64) -> CommandAllow {
    CommandAllow { id: own(&a.id), engine: own(&a.engine), tool: own(&a.tool), command: own(&a.command),
                   cwd: own(&a.cwd), at: own(at), from }
}

// `next` comes as its fields. The copy loop writes the found item's new `at` / `from` (`same.at = next.at`, `from`
// set or deleted); the first item with the key is the one `find` returns.
pub fn add_command_allow(list: &[CommandAllow], id: &str, engine: &str, tool: &str, command: &str, cwd: &str,
                         at: &str, from: i64) -> Vec<CommandAllow> {
    let same = find_command_allow(list, engine, tool, command, cwd);
    let mut items: Vec<CommandAllow> = Vec::new();
    let mut k = 0;
    while k < list.len() {
        let item = &list[k];
        if k as i64 == same {
            items.push(copy_allow(item, at, from));
        } else {
            items.push(copy_allow(item, &item.at, item.from));
        }
        k += 1;
    }
    if same < 0 {
        items.push(CommandAllow { id: own(id), engine: own(engine), tool: own(tool), command: own(command),
                                  cwd: own(cwd), at: own(at), from });
    }
    while items.len() as i64 > COMMAND_ALLOWS_MAX {
        let mut oldest = 0;
        let mut i = 1;
        while i < items.len() {
            if at_less(&items[i].at, &items[oldest].at) {
                oldest = i;
            }
            i += 1;
        }
        items.drain(oldest..oldest + 1);
    }
    items
}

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
fn set_progress(t: &mut Turn, text: String, msg: Option<Wire>) {
    t.progress = text;
    t.progress_wire = msg
}

#[derive(Clone)]
pub struct Ai {
    pub session: String,
    pub turn_id: String,
}
#[derive(Clone)]
pub struct Sender {
    pub via: String,
    pub device: String,
    pub ai: bool,
    pub scheduled: bool,
    pub session: String,
    pub turn_id: String,
    pub payload: String,
}
#[derive(Clone)]
pub struct Approval {
    pub id: String,
    pub attempt: String,
    pub kind: String,
    pub status: String,
    pub cwd: String,
    pub command: String,
    pub tool: Option<String>,
    pub plan: Option<String>,
    pub mcp: bool,
    pub remember: bool,
    pub questions: Vec<Question>,
    pub answers: Option<Vec<Answer>>,
    pub scope: Option<String>,
    pub allowed: bool,
    pub agent: bool,
    pub raised: Option<String>,
    pub resolved: Option<String>,
    pub by: Option<String>,
    pub device: Option<String>,
    pub source: i64,
    pub author: Option<Ai>,
    pub payload: String,
}
#[derive(Clone)]
pub struct Turn {
    pub id: String,
    pub attempt: String,
    pub status: String,
    pub execution: bool,
    pub engine: String,
    pub mode: Option<String>,
    pub approvals: Vec<Approval>,
    pub sender: Option<Sender>,
    pub progress: String,
    pub progress_wire: Option<Wire>,
    pub payload: String,
}
pub struct Session {
    pub id: String,
    pub path: String,
    pub settings: bool,
    pub policy: Option<String>,
    pub turns: Vec<Turn>,
    pub allows: Vec<CommandAllow>,
}
pub struct Request {
    pub session: String,
    pub turn_id: String,
    pub attempt: String,
    pub approval_id: String,
    pub decision: String,
    pub scope: Option<String>,
    pub allow: Option<String>,
    pub handoff: Option<String>,
    pub raise: bool,
    pub remember: bool,
    pub content: bool,
    pub by: Option<String>,
    pub device: Option<String>,
    pub source: Option<String>,
    pub author: Option<Ai>,
}
pub struct Deps {
    pub found: bool,
    pub current: bool,
    pub aborted: bool,
    pub waiting: bool,
    pub consent: bool,
    pub plan_stop: bool,
    pub claim: Option<Sender>,
    pub action_scope: String,
    pub fail_check: i64,
    pub check_error: Message,
    pub fail_save: bool,
    pub now: String,
    pub uuid: String,
    pub sender: Option<Sender>,
}
pub struct Labels {
    pub ko: String,
    pub en: String,
}
#[derive(Clone)]
pub struct Message {
    pub code: Option<String>,
    pub key: String,
    pub fallback: String,
    pub ko: String,
    pub en: String,
}
pub struct Edit {
    pub index: usize,
    pub turn: Turn,
    pub labels: Labels,
    pub full: bool,
    pub allows: Option<Vec<CommandAllow>>,
}
pub struct Call {
    pub name: String,
    pub arg: String,
}
pub struct Outcome {
    pub calls: Vec<Call>,
    pub error: Option<Message>,
    pub snapshot: Option<String>,
    pub adopted: bool,
    pub decision: Option<String>,
    pub edit: Option<Edit>,
    pub committed: bool,
    pub elicited_by: Option<Ai>,
}
fn message(key: &str, fallback: &str, ko: &str, en: &str) -> Message {
    Message {
        code: None,
        key: key.into(),
        fallback: fallback.into(),
        ko: ko.into(),
        en: en.into(),
    }
}
fn not_found() -> Message {
    message(
        "wireRequests.approval.notFound",
        "이 실행에 해당하는 승인 요청을 찾을 수 없어.",
        "이 실행에 해당하는 승인 요청을 찾을 수 없습니다.",
        "No approval request matches this run.",
    )
}
fn command_denied() -> Message {
    message(
        "wireWork.commandAllows.notAllowed",
        "이 승인은 이 대화에서 계속 허용으로 받을 수 없습니다.",
        "이 승인은 이 대화에서 계속 허용으로 받을 수 없습니다.",
        "This approval cannot be accepted as always allowed in this conversation.",
    )
}
fn handoff_denied() -> Message {
    message(
        "wireWork.handoffAgent.notAllowed",
        "AI 가 이어서 하기는 브라우저 넘겨받기를 수락할 때만 보낼 수 있습니다.",
        "AI 가 이어서 하기는 브라우저 넘겨받기를 수락할 때만 보낼 수 있습니다.",
        "Let AI continue can only be sent when accepting a browser handoff.",
    )
}
fn plan_not_stoppable() -> Message {
    message(
        "wireRequests.approval.planNotStoppable",
        "이미 끝났거나 멈출 수 없는 계획이야.",
        "이미 끝났거나 멈출 수 없는 계획입니다.",
        "This plan has already finished or cannot be stopped.",
    )
}
fn no_cancel_or_content() -> Message {
    message(
        "wireRequests.approval.noCancelOrContent",
        "이 승인에는 취소나 입력값을 보낼 수 없어.",
        "이 승인에는 취소나 입력값을 보낼 수 없습니다.",
        "This approval cannot take a cancel or input value.",
    )
}
fn other_choice() -> Message {
    message(
        "wireWork.commandAllows.otherChoice",
        "이미 다른 선택으로 처리됐습니다.",
        "이미 다른 선택으로 처리됐습니다.",
        "It was already handled with a different choice.",
    )
}
fn other_answer() -> Message {
    message(
        "wireRequests.approval.otherAnswer",
        "이미 다른 답으로 처리됐어.",
        "이미 다른 답으로 처리됐습니다.",
        "It was already handled with a different answer.",
    )
}
fn answer_all() -> Message {
    message(
        "wireRequests.approval.answerAll",
        "모든 질문에 답해 줘.",
        "모든 질문에 답해 주세요.",
        "Please answer every question.",
    )
}
fn not_question() -> Message {
    message(
        "wireRequests.approval.notQuestion",
        "답을 받는 질문이 아니야.",
        "답을 받는 질문이 아닙니다.",
        "This is not a question that takes answers.",
    )
}
fn handoff_choice_only() -> Message {
    message(
        "wireRequests.approval.handoffChoiceOnly",
        "브라우저 넘겨받기에는 다 했어·그만두기만 답할 수 있어.",
        "브라우저 넘겨받기에는 다 했어요·그만두기만 답할 수 있습니다.",
        "A browser handoff can only be answered with \"Done\" or \"Drop\".",
    )
}
fn already_handled() -> Message {
    message("wireRequests.approval.alreadyHandled", "이미 처리됐거나 끝난 실행의 승인이야. 현재 상태를 다시 확인해 줘.", "이미 처리됐거나 끝난 실행의 승인입니다. 현재 상태를 다시 확인해 주세요.", "This approval belongs to a run that is already handled or finished. Please check the current state again.")
}
fn raise_kind() -> Message {
    message("wireWork.sessionApproval.raiseKind", "명령이나 파일 변경 승인에서만 이 대화를 전체 허용으로 바꿀 수 있습니다.", "명령이나 파일 변경 승인에서만 이 대화를 전체 허용으로 바꿀 수 있습니다.", "This conversation can be changed to Allow all only from a command or file change approval.")
}
fn fixed() -> Message {
    message(
        "wireWork.sessionApproval.fixed",
        "이 대화는 승인 방식이 정해져 있어 바꿀 수 없습니다.",
        "이 대화는 승인 방식이 정해져 있어 바꿀 수 없습니다.",
        "This conversation has a fixed approval mode and cannot be changed.",
    )
}
fn no_consent() -> Message {
    message("wireWork.sessionApproval.noConsent", "전체 허용을 아직 승인하지 않았습니다. 설정의 승인 방식에서 전체 허용을 골라 한 번 승인해 주십시오.", "전체 허용을 아직 승인하지 않았습니다. 설정의 승인 방식에서 전체 허용을 골라 한 번 승인해 주십시오.", "Allow all has not been confirmed yet. Choose Allow all under Approval mode in Settings to confirm it once.")
}
fn handoff_agent(t: &mut Turn) -> Labels {
    progress(
        t,
        "wireWork.progress.handoffAgent",
        "브라우저 일을 AI 에게 맡겼고 결과를 기다리고 있습니다.",
    );
    Labels {
        ko: "브라우저 일을 AI 에게 맡겼고 결과를 기다리고 있습니다.".into(),
        en: "You handed the browser task to the AI. Waiting for the result.".into(),
    }
}
fn handoff_done(t: &mut Turn) -> Labels {
    progress(
        t,
        "wireWork.progress.handoffDone",
        "사용자가 브라우저 일을 끝냈다고 했고 결과를 기다리고 있어.",
    );
    Labels {
        ko: "사용자가 브라우저 일을 끝냈다고 했고 결과를 기다리고 있습니다.".into(),
        en: "You said the browser task is done. Waiting for the result.".into(),
    }
}
fn handoff_dropped(t: &mut Turn) -> Labels {
    progress(
        t,
        "wireWork.progress.handoffDropped",
        "넘겨받기를 그만뒀고 다음 응답을 기다리고 있어.",
    );
    Labels {
        ko: "넘겨받기를 그만뒀고 다음 응답을 기다리고 있습니다.".into(),
        en: "Handoff stopped. Waiting for the next response.".into(),
    }
}
fn question_answered(t: &mut Turn) -> Labels {
    progress(
        t,
        "wireWork.progress.questionAnswered",
        "질문에 답했고 다음 응답을 기다리고 있어.",
    );
    Labels {
        ko: "질문에 답했고 다음 응답을 기다리고 있습니다.".into(),
        en: "Question answered. Waiting for the next response.".into(),
    }
}
fn question_skipped(t: &mut Turn) -> Labels {
    progress(
        t,
        "wireWork.progress.questionSkipped",
        "질문에 답하지 않았고 다음 응답을 기다리고 있어.",
    );
    Labels {
        ko: "질문에 답하지 않았고 다음 응답을 기다리고 있습니다.".into(),
        en: "Question skipped. Waiting for the next response.".into(),
    }
}
fn allowed(t: &mut Turn) -> Labels {
    progress(
        t,
        "wireWork.progress.allowed",
        "이번 행동을 허용했고 실행 결과를 기다리고 있어.",
    );
    Labels {
        ko: "이번 행동을 허용했고 실행 결과를 기다리고 있습니다.".into(),
        en: "Action allowed. Waiting for the run result.".into(),
    }
}
fn declined(t: &mut Turn) -> Labels {
    progress(
        t,
        "wireWork.progress.declined",
        "행동을 거절했고 다음 응답을 기다리고 있어.",
    );
    Labels {
        ko: "행동을 거절했고 다음 응답을 기다리고 있습니다.".into(),
        en: "Action declined. Waiting for the next response.".into(),
    }
}
fn answer_save_failed() -> Message {
    message(
        "wireRequests.approval.answerSaveFailed",
        "질문의 답을 저장하지 못해 실행을 중단했어.",
        "질문의 답을 저장하지 못해 실행을 중단했습니다.",
        "The answer to the question could not be saved, so the run was stopped.",
    )
}
fn save_failed() -> Message {
    message(
        "wireRequests.approval.saveFailed",
        "승인 응답을 저장하지 못해 실행을 중단했어.",
        "승인 응답을 저장하지 못해 실행을 중단했습니다.",
        "The approval response could not be saved, so the run was stopped.",
    )
}
fn progress(t: &mut Turn, key: &str, text: &str) {
    set_progress(
        t,
        text.into(),
        Some(Wire {
            key: key.into(),
            args: vec![],
        }),
    )
}
fn is(s: &Option<String>, value: &str) -> bool {
    s.as_deref() == Some(value)
}
fn identifier(s: &str) -> bool {
    if s.len() != 36 {
        return false;
    }
    for (i, &b) in s.as_bytes().iter().enumerate() {
        if matches!(i, 8 | 13 | 18 | 23) {
            if b != 45 {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}
fn clipped(s: &str) -> String {
    let mut left = 80;
    for (i, c) in s.char_indices() {
        let w = c.len_utf16();
        if w > left {
            return s[..i].to_owned();
        }
        left -= w;
    }
    s.to_owned()
}
fn with_ai_answerer(r: &Request, from: &Option<Sender>) -> Option<Ai> {
    if let Some(f) = from {
        if f.via == "ai" {
            return Some(Ai {
                session: f.session.clone(),
                turn_id: f.turn_id.clone(),
            });
        }
    }
    r.author.clone()
}
fn stamp_answered(a: &mut Approval, r: &Request, author: Option<Ai>) {
    if let Some(name) = &r.by {
        let n = trimmed(name);
        if !n.is_empty() {
            a.by = Some(clipped(n))
        }
    }
    if let Some(device) = &r.device {
        if identifier(device) {
            a.device = Some(device.clone())
        }
    }
    if is(&r.source, "local") {
        a.source = FROM_LOCAL
    }
    if is(&r.source, "device") {
        a.source = FROM_DEVICE
    }
    if author.is_some() {
        a.author = author
    }
}
fn adoptable(f: &Sender, claim: &Option<Sender>) -> bool {
    if f.via != "local" && (f.via != "remote" || f.ai) {
        return false;
    }
    if let Some(c) = claim {
        if c.via != f.via {
            return false;
        }
        if f.via == "local" {
            return f.scheduled == c.scheduled;
        }
        return !c.ai && c.device == f.device;
    }
    true
}
fn adopt_answer_origin(t: &mut Turn, accepted: bool, d: &Deps) -> bool {
    if accepted && t.sender.is_none() {
        if let Some(f) = &d.sender {
            if adoptable(f, &d.claim) {
                t.sender = Some(f.clone());
                return true;
            }
        }
    }
    false
}
fn mark_origin_adopted(out: &mut Outcome) {
    out.adopted = true
}
pub fn copy_approval_turn(t: &Turn) -> Turn {
    t.clone()
}
fn answer_map(doc: &[Node]) -> Option<Vec<Answer>> {
    let area = span(doc, 0, true);
    if area.lo == 0 {
        return None;
    }
    let mut rows = Vec::with_capacity(area.hi - area.lo);
    for i in area.lo..area.hi {
        let row = &doc[i];
        if let Value::Text(v) = &row.value {
            rows.push(Answer {
                key: row.key.clone(),
                value: v.clone(),
            })
        } else {
            return None;
        }
    }
    Some(rows)
}
fn same_submitted(left: &Option<Vec<Answer>>, doc: &[Node]) -> bool {
    let right = answer_map(doc);
    if right.is_none() && !doc.is_empty() {
        match &doc[0].value {
            Value::Object(..) => return false,
            Value::Array(lo, hi) if lo != hi => return false,
            Value::Text(v) if !v.is_empty() => return false,
            _ => {}
        }
    }
    same_answers(left, &right)
}
fn call(out: &mut Outcome, name: &str, arg: &str) {
    out.calls.push(Call {
        name: name.into(),
        arg: arg.into(),
    })
}
fn fail(out: &mut Outcome, error: Message) {
    out.error = Some(error)
}
fn snapshot(out: &mut Outcome, id: &str) {
    call(out, "snapshot", id);
    out.snapshot = Some("snapshot".into())
}
fn answered(t: &mut Turn, handoff: bool, agent: bool, asking: bool, accept: bool) -> Labels {
    t.status = "running".into();
    for item in &t.approvals {
        if item.status == "pending" {
            t.status = "waiting-approval".into();
            break;
        }
    }
    if handoff {
        if !accept {
            handoff_dropped(t)
        } else if agent {
            handoff_agent(t)
        } else {
            handoff_done(t)
        }
    } else if asking {
        if accept {
            question_answered(t)
        } else {
            question_skipped(t)
        }
    } else if accept {
        allowed(t)
    } else {
        declined(t)
    }
}
fn stage(
    s: &Session,
    t: &Turn,
    index: usize,
    j: usize,
    r: &Request,
    doc: &[Node],
    d: &Deps,
    author: Option<Ai>,
    decision: &str,
    out: &mut Outcome,
) {
    let mut updated = copy_approval_turn(t);
    let mut allows = None;
    let mut promote = false;
    let accept = r.decision == "accept";
    let a = &t.approvals[j];
    let asking = a.kind == "question";
    let handoff = a.kind == "browser-handoff";
    let agent = is(&r.handoff, "agent");
    if let Some(u) = updated.approvals.get_mut(j) {
        u.status = decision.into();
        u.resolved = Some(d.now.clone());
        stamp_answered(u, r, author);
        if is(&r.allow, "session") {
            if t.engine.is_empty() || u.command.is_empty() {
                return fail(out, command_denied());
            }
            let Some(tool) = &a.tool else {
                return fail(out, command_denied());
            };
            u.allowed = true;
            allows = Some(add_command_allow(
                &s.allows, &d.uuid, &t.engine, tool, &u.command, &u.cwd, &d.now, u.source,
            ))
        }
        if r.raise && t.execution && !is(&t.mode, "full") {
            u.raised = Some(t.mode.clone().unwrap_or_else(|| "ask".into()));
            promote = true
        }
        if handoff && agent {
            u.agent = true
        }
        if asking && accept {
            u.answers = answer_map(doc)
        }
        call(out, "activeClaim", &s.id);
        if a.kind == "browser-origin" && accept {
            u.scope = Some(
                if is(&r.scope, "project") || is(&r.scope, "project-all") {
                    "project"
                } else {
                    "once"
                }
                .into(),
            )
        }
        if a.kind == "browser-action" && accept {
            call(out, "actionScope", r.scope.as_deref().unwrap_or(""));
            u.scope = Some(d.action_scope.clone())
        }
        if a.kind == "mcp-tool" && accept && r.remember && r.device.is_none() && u.mcp {
            u.remember = true
        }
    }
    if promote {
        updated.mode = Some("full".into())
    }
    let adopted = adopt_answer_origin(&mut updated, asking && accept, d);
    let labels = answered(&mut updated, handoff, agent, asking, accept);
    out.edit = Some(Edit {
        index,
        turn: updated,
        labels,
        full: r.raise || is(&s.policy, "full"),
        allows,
    });
    call(out, "save", &s.id);
    if d.fail_save {
        call(out, "storageFault", "fault");
        call(out, "stop", &s.id);
        return fail(
            out,
            if asking {
                answer_save_failed()
            } else {
                save_failed()
            },
        );
    }
    out.committed = true;
    call(out, "releaseApproval", &a.id);
    out.decision = Some(r.decision.clone());
    call(out, "changed", &s.id);
    snapshot(out, &s.id);
    if adopted {
        mark_origin_adopted(out)
    }
}
fn handle(
    s: &Session,
    t: &Turn,
    index: usize,
    j: usize,
    r: &Request,
    doc: &[Node],
    d: &Deps,
    author: Option<Ai>,
    out: &mut Outcome,
) {
    let a = &t.approvals[j];
    if a.attempt != r.attempt || t.attempt != r.attempt {
        return fail(out, not_found());
    }
    let allow = is(&r.allow, "session");
    let agent = is(&r.handoff, "agent");
    let handoff = a.kind == "browser-handoff";
    let accept = r.decision == "accept";
    if r.allow.is_some() && (!allow || a.kind != "command" || a.tool.is_none() || !accept) {
        return fail(out, command_denied());
    }
    if r.handoff.is_some() && (!agent || !handoff || !accept) {
        return fail(out, handoff_denied());
    }
    if a.kind == "elicitation" {
        call(out, "respondElicitation", &a.id);
        out.elicited_by = author;
        out.snapshot = Some("elicitation".into());
        return;
    }
    if a.kind == "app-action" && r.decision == "cancel" && is(&a.plan, "running") && !r.content {
        call(out, "requestPlanStop", &a.id);
        if !d.plan_stop {
            return fail(out, plan_not_stoppable());
        }
        return snapshot(out, &s.id);
    }
    if r.decision == "cancel" || r.content {
        return fail(out, no_cancel_or_content());
    }
    let decision = if accept { "accepted" } else { "declined" };
    let asking = a.kind == "question";
    if a.status == decision {
        if a.allowed != allow || (handoff && accept && a.agent != agent) {
            return fail(out, other_choice());
        }
        if asking && accept && !same_submitted(&a.answers, doc) {
            return fail(out, other_answer());
        }
        if r.raise && a.raised.is_none() && !(is(&s.policy, "full") && is(&t.mode, "full")) {
            return fail(out, other_choice());
        }
        return snapshot(out, &s.id);
    }
    if asking && accept && !valid_answers(&a.questions, doc) {
        return fail(out, answer_all());
    }
    if !asking && !doc.is_empty() {
        return fail(out, not_question());
    }
    if handoff && r.scope.is_some() {
        return fail(out, handoff_choice_only());
    }
    if a.status != "pending" {
        return fail(out, already_handled());
    }
    call(out, "isCurrent", &t.id);
    if !d.current {
        return fail(out, already_handled());
    }
    call(out, "activeAborted", &s.id);
    if d.aborted {
        return fail(out, already_handled());
    }
    call(out, "waiting", &a.id);
    if !d.waiting {
        return fail(out, already_handled());
    }
    if r.raise {
        if a.kind != "command" && a.kind != "file-change" {
            return fail(out, raise_kind());
        }
        if s.settings {
            return fail(out, fixed());
        }
        call(out, "approvalConsent", "");
        if !d.consent {
            return fail(out, no_consent());
        }
    }
    if accept && !asking && a.kind != "browser-origin" && !handoff && a.kind != "browser-action" {
        call(out, "checkedProject", &s.path);
        if d.fail_check == 1 {
            return fail(out, d.check_error.clone());
        }
        call(out, "checkedProject", &a.cwd);
        if d.fail_check == 2 {
            return fail(out, d.check_error.clone());
        }
    }
    stage(s, t, index, j, r, doc, d, author, decision, out)
}
pub fn respond(s: &Session, r: &Request, doc: &[Node], d: &Deps) -> Outcome {
    let mut out = Outcome {
        calls: vec![],
        error: None,
        snapshot: None,
        adopted: false,
        decision: None,
        edit: None,
        committed: false,
        elicited_by: None,
    };
    let author = with_ai_answerer(r, &d.sender);
    call(&mut out, "session", &r.session);
    if d.found {
        for (i, t) in s.turns.iter().enumerate() {
            if t.id != r.turn_id {
                continue;
            }
            call(&mut out, "fillTurn", &t.id);
            for (j, a) in t.approvals.iter().enumerate() {
                if a.id == r.approval_id {
                    handle(s, t, i, j, r, doc, d, author, &mut out);
                    return out;
                }
            }
            break;
        }
    }
    fail(&mut out, not_found());
    out
}
