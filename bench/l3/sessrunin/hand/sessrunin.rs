use std::collections::HashSet;

// Hand Rust for root.pruv, same functions in the same order.
// Shape verdicts of Lair's session-run input readers (src/backend/inputs/session-run.ts at dc75b4738).
// Byte predicates and the UTF-16 width walk follow bench/l3/viewinput; whitespace bytes follow acctname.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RequestMode { Research, Plan, Execute }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decision { Accept, Decline, Cancel }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scope { Once, Project, ProjectAll }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BudgetSize { One, Two, Four, Eight, Unlimited }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Signal { Input, Done, Asking }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ByFrom { Local, Device }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RestartRead { Accept, Reject, TooMany }

#[derive(Clone, Debug, PartialEq)]
pub enum TextField { Absent, Text(String), Other }

#[derive(Clone, Debug, PartialEq)]
pub enum IdField { Absent, Id(String), Other }

#[derive(Clone, Debug, PartialEq)]
pub enum AccountField { Null, Id(String), Other }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RevisionField { Absent, Wrong, Value(u64) }

#[derive(Clone, Debug, PartialEq)]
pub enum BudgetField { Absent, Number(i64), Text(String), Other }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flag { Absent, Set, Wrong }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BoolField { Absent, Value(bool), Wrong }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ListShape { Absent, Wrong, Items }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnswersShape { Absent, Wrong, Items }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ContentField { Absent, Wrong, Object(usize, usize) }

#[derive(Clone, Debug)]
pub struct Document { pub path: String, pub absolute: bool }

#[derive(Clone, Debug)]
pub struct AnswerLen { pub key: usize, pub value: usize }

pub fn digit(c: u8) -> bool
{ return c >= 48 && c <= 57; }

pub fn lower_hex(c: u8) -> bool
{ return digit(c) || (c >= 97 && c <= 102); }

pub fn any_hex(c: u8) -> bool
{ return lower_hex(c) || (c >= 65 && c <= 70); }

pub fn id_byte(i: usize, c: u8) -> bool
{
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return any_hex(c);
}

pub fn lower_alpha(c: u8) -> bool
{ return c >= 97 && c <= 122; }

pub fn topic_byte(c: u8) -> bool
{ return lower_alpha(c) || digit(c) || c == 45; }

pub fn id_ok(s: &str) -> bool
{
    if s.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36
    {
        if !id_byte(i, s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

// UTF-16 code units that one UTF-8 byte stands for.
fn width(c: u8) -> usize
{
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

pub fn utf16_fits(s: &str, max: usize) -> bool
{
    let n: usize = s.len();
    if n <= max { return true; }
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n
    {
        let w: usize = width(s.as_bytes()[i]);
        if w > max - units { return false; }
        units = units + w;
        i = i + 1;
    }
    return true;
}

pub fn restart_document_limit() -> i64
{ return 120; }

pub fn text_max() -> i64
{ return 50000; }

pub fn file_path_max() -> i64
{ return 4096; }

pub fn by_max() -> i64
{ return 80; }

pub fn attachment_limit() -> i64
{ return 16; }

fn space_at(text: &str, k: usize, hi: usize) -> usize
{
    let bytes: &[u8] = text.as_bytes();
    let c: u8 = bytes[k];
    if c == 32 || (c >= 9 && c <= 13) { return 1; }
    if c == 194 && hi - k >= 2 && bytes[k + 1] == 160 { return 2; }
    if hi - k >= 3 {
        let d: u8 = bytes[k + 1];
        let e: u8 = bytes[k + 2];
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((e >= 128 && e <= 138) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        { return 3; }
    }
    return 0;
}

pub fn has_non_ws(text: &str) -> bool
{
    let hi: usize = text.len();
    let mut k: usize = 0;
    while k < hi
    {
        let step: usize = space_at(text, k, hi);
        if step == 0 { return true; }
        k = k + step;
    }
    return false;
}

pub fn text_fits(text: &Option<String>, attachments: usize) -> bool
{
    match text {
        None => { return false; }
        Some(value) => {
            return (has_non_ws(value) || attachments > 0) && utf16_fits(value, text_max() as usize);
        }
    }
}

pub fn revision_ok(revision: RevisionField) -> bool
{
    match revision {
        RevisionField::Absent => { return true; }
        RevisionField::Wrong => { return false; }
        RevisionField::Value(n) => { return n <= 9007199254740991; }
    }
}

pub fn hex64_any_case(s: &str) -> bool
{
    if s.len() != 64 { return false; }
    let mut i: usize = 0;
    while i < 64
    {
        if !any_hex(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn topic_ok(s: &str) -> bool
{
    let n: usize = s.len();
    if n < 1 || n > 40 || !lower_alpha(s.as_bytes()[0]) { return false; }
    let mut i: usize = 1;
    while i < n
    {
        if !topic_byte(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn account_id_ok(s: &str) -> bool
{
    if s.len() != 20 || s.as_bytes()[0] != 97 || s.as_bytes()[1] != 99 || s.as_bytes()[2] != 99 || s.as_bytes()[3] != 95 { return false; }
    let mut i: usize = 4;
    while i < 20
    {
        if !lower_hex(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn account_ok(account: &AccountField) -> bool
{
    match account {
        AccountField::Null => { return true; }
        AccountField::Id(value) => { return account_id_ok(value); }
        AccountField::Other => { return false; }
    }
}

pub fn opt_id_ok(field: &IdField) -> bool
{
    match field {
        IdField::Absent => { return true; }
        IdField::Id(value) => { return id_ok(value); }
        IdField::Other => { return false; }
    }
}

pub fn mode_of(s: &str) -> Option<RequestMode>
{
    if s == "research" { return Some(RequestMode::Research); }
    if s == "plan" { return Some(RequestMode::Plan); }
    if s == "execute" { return Some(RequestMode::Execute); }
    return None;
}

pub fn decision_of(s: &str) -> Option<Decision>
{
    if s == "accept" { return Some(Decision::Accept); }
    if s == "decline" { return Some(Decision::Decline); }
    if s == "cancel" { return Some(Decision::Cancel); }
    return None;
}

pub fn scope_of(s: &str) -> Option<Scope>
{
    if s == "once" { return Some(Scope::Once); }
    if s == "project" { return Some(Scope::Project); }
    if s == "project-all" { return Some(Scope::ProjectAll); }
    return None;
}

pub fn signal_of(s: &str) -> Option<Signal>
{
    if s == "input" { return Some(Signal::Input); }
    if s == "done" { return Some(Signal::Done); }
    if s == "asking" { return Some(Signal::Asking); }
    return None;
}

pub fn by_from_of(s: &str) -> Option<ByFrom>
{
    if s == "local" { return Some(ByFrom::Local); }
    if s == "device" { return Some(ByFrom::Device); }
    return None;
}

pub fn budget_of(n: i64) -> Option<BudgetSize>
{
    if n == 1 { return Some(BudgetSize::One); }
    if n == 2 { return Some(BudgetSize::Two); }
    if n == 4 { return Some(BudgetSize::Four); }
    if n == 8 { return Some(BudgetSize::Eight); }
    return None;
}

pub fn budget_text_of(s: &str) -> Option<BudgetSize>
{
    if s == "unlimited" { return Some(BudgetSize::Unlimited); }
    return None;
}

pub fn budget_ok(budget: &BudgetField) -> bool
{
    match budget {
        BudgetField::Absent => { return true; }
        BudgetField::Number(value) => {
            match budget_of(*value) {
                Some(_found) => { return true; }
                None => { return false; }
            }
        }
        BudgetField::Text(value) => {
            match budget_text_of(value) {
                Some(_found) => { return true; }
                None => { return false; }
            }
        }
        BudgetField::Other => { return false; }
    }
}

pub fn mode_ok(field: &TextField) -> bool
{
    match field {
        TextField::Absent => { return true; }
        TextField::Other => { return false; }
        TextField::Text(value) => {
            match mode_of(value) {
                Some(_found) => { return true; }
                None => { return false; }
            }
        }
    }
}

pub fn decision_ok(field: &TextField) -> bool
{
    match field {
        TextField::Absent => { return false; }
        TextField::Other => { return false; }
        TextField::Text(value) => {
            match decision_of(value) {
                Some(_found) => { return true; }
                None => { return false; }
            }
        }
    }
}

pub fn scope_ok(field: &TextField) -> bool
{
    match field {
        TextField::Absent => { return true; }
        TextField::Other => { return false; }
        TextField::Text(value) => {
            match scope_of(value) {
                Some(_found) => { return true; }
                None => { return false; }
            }
        }
    }
}

pub fn signal_ok(field: &TextField) -> bool
{
    match field {
        TextField::Absent => { return false; }
        TextField::Other => { return false; }
        TextField::Text(value) => {
            match signal_of(value) {
                Some(_found) => { return true; }
                None => { return false; }
            }
        }
    }
}

pub fn by_from_ok(field: &TextField) -> bool
{
    match field {
        TextField::Absent => { return true; }
        TextField::Other => { return false; }
        TextField::Text(value) => {
            match by_from_of(value) {
                Some(_found) => { return true; }
                None => { return false; }
            }
        }
    }
}

pub fn is_accept(field: &TextField) -> bool
{
    match field {
        TextField::Text(value) => {
            match decision_of(value) {
                Some(found) => {
                    match found {
                        Decision::Accept => { return true; }
                        _ => { return false; }
                    }
                }
                None => { return false; }
            }
        }
        _ => { return false; }
    }
}

pub fn flag_ok(flag: Flag) -> bool
{
    match flag {
        Flag::Wrong => { return false; }
        _ => { return true; }
    }
}

pub fn flag_set(flag: Flag) -> bool
{
    match flag {
        Flag::Set => { return true; }
        _ => { return false; }
    }
}

pub fn flag_present(flag: Flag) -> bool
{
    match flag {
        Flag::Absent => { return false; }
        _ => { return true; }
    }
}

pub fn text_present(field: &TextField) -> bool
{
    match field {
        TextField::Absent => { return false; }
        _ => { return true; }
    }
}

pub fn content_present(content: ContentField) -> bool
{
    match content {
        ContentField::Absent => { return false; }
        _ => { return true; }
    }
}

pub fn answers_present(shape: AnswersShape) -> bool
{
    match shape {
        AnswersShape::Absent => { return false; }
        _ => { return true; }
    }
}

pub fn is_items(shape: ListShape) -> bool
{
    match shape {
        ListShape::Items => { return true; }
        _ => { return false; }
    }
}

pub fn attachment_ids_ok(ids: &[String]) -> bool
{
    let n: usize = ids.len();
    if n > attachment_limit() as usize { return false; }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut i: usize = 0;
    while i < n
    {
        let id: &str = &ids[i];
        if !id_ok(id) { return false; }
        if !seen.insert(id) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn first_ids(ids: &[String]) -> Option<Vec<usize>>
{
    let n: usize = ids.len();
    if n < 1 || n > 100 { return None; }
    let mut i: usize = 0;
    while i < n
    {
        if !id_ok(&ids[i]) { return None; }
        i = i + 1;
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<usize> = Vec::new();
    i = 0;
    while i < n
    {
        if seen.insert(&ids[i]) { out.push(i); }
        i = i + 1;
    }
    return Some(out);
}

pub fn request_ids(session: &str, ids: &Option<Vec<String>>) -> Option<Vec<usize>>
{
    if !id_ok(session) { return None; }
    match ids {
        None => { return None; }
        Some(list) => { return first_ids(list); }
    }
}

pub fn answer_ok(answer: &AnswerLen) -> bool
{
    return answer.key <= 2000 && answer.value <= 4000;
}

pub fn answers_ok(answers: &[AnswerLen]) -> bool
{
    let n: usize = answers.len();
    if n > 4 { return false; }
    let mut i: usize = 0;
    while i < n
    {
        if !answer_ok(&answers[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn answers_field_ok(shape: AnswersShape, answers: &[AnswerLen]) -> bool
{
    match shape {
        AnswersShape::Absent => { return true; }
        AnswersShape::Wrong => { return false; }
        AnswersShape::Items => { return answers_ok(answers); }
    }
}

pub fn content_ok(content: ContentField) -> bool
{
    match content {
        ContentField::Absent => { return true; }
        ContentField::Wrong => { return false; }
        ContentField::Object(keys, json_len) => { return keys <= 50 && json_len <= 262144; }
    }
}

pub fn by_ok(by: &TextField) -> bool
{
    match by {
        TextField::Absent => { return true; }
        TextField::Text(value) => { return utf16_fits(value, by_max() as usize); }
        TextField::Other => { return false; }
    }
}

pub fn attachments_ok(shape: ListShape, ids: &[String]) -> bool
{
    match shape {
        ListShape::Absent => { return true; }
        ListShape::Wrong => { return false; }
        ListShape::Items => { return attachment_ids_ok(ids); }
    }
}

pub fn send_next_ok(send_next: BoolField) -> bool
{
    match send_next {
        BoolField::Wrong => { return false; }
        _ => { return true; }
    }
}

pub fn session_ok(session: &str) -> bool
{
    return id_ok(session);
}

pub fn session_pair_ok(session: &str, id: &str) -> bool
{
    return id_ok(session) && id_ok(id);
}

pub fn repeat_turn_ok(session: &str, turn: &str, request: &str) -> bool
{
    return id_ok(session) && id_ok(turn) && id_ok(request);
}

pub fn compact_ok(session: &str, request: &str, revision: RevisionField) -> bool
{
    return id_ok(session) && id_ok(request) && revision_ok(revision);
}

pub fn request_receipt_ok(session: &str, request: &str, hash: &TextField) -> bool
{
    if !id_ok(session) || !id_ok(request) { return false; }
    match hash {
        TextField::Absent => { return true; }
        TextField::Text(value) => { return hex64_any_case(value); }
        TextField::Other => { return false; }
    }
}

pub fn prepare_send_ok(session: &str, request: &str, revision: RevisionField, shape: ListShape, ids: &[String], text: &Option<String>) -> bool
{
    if !id_ok(session) || !id_ok(request) || !revision_ok(revision) || !attachments_ok(shape, ids) { return false; }
    return text_fits(text, ids.len());
}

pub fn send_ok(session: &str, request: &str, mode: &TextField, plan: &IdField, revision: RevisionField, prepared: &IdField, shape: ListShape, ids: &[String], budget: &BudgetField, omit: Flag, text: &Option<String>) -> bool
{
    if !id_ok(session) || !id_ok(request) || !mode_ok(mode) || !opt_id_ok(plan)
        || !revision_ok(revision) || !opt_id_ok(prepared) || !attachments_ok(shape, ids)
        || !budget_ok(budget) || !flag_ok(omit) { return false; }
    match prepared {
        IdField::Id(value) => {
            if value.as_str() != request { return false; }
        }
        _ => {}
    }
    return text_fits(text, ids.len());
}

pub fn respond_approval_ok(session: &str, turn: &str, attempt: &str, approval: &str, decision: &TextField, scope: &TextField, content: ContentField, shape: AnswersShape, answers: &[AnswerLen], remember: Flag, allow_for: Flag, handoff: Flag, raise: Flag, by: &TextField, device: &IdField, from: &TextField) -> bool
{
    if !id_ok(session) || !id_ok(turn) || !id_ok(attempt) || !id_ok(approval)
        || !decision_ok(decision) || !scope_ok(scope) || !content_ok(content) || !answers_field_ok(shape, answers)
        || !flag_ok(remember) || !flag_ok(allow_for) || !flag_ok(handoff) || !flag_ok(raise)
        || !by_ok(by) || !opt_id_ok(device) || !by_from_ok(from) { return false; }
    if flag_set(raise) && (!is_accept(decision) || flag_present(allow_for) || text_present(scope) || flag_present(remember)
        || flag_present(handoff) || answers_present(shape) || content_present(content)) { return false; }
    return true;
}

pub fn continue_with_account_ok(session: &str, turn: &str, account: &AccountField) -> bool
{
    return id_ok(session) && id_ok(turn) && account_ok(account);
}

pub fn restart_session(session: &str, request: &str, shape: ListShape, documents: &[Document], after: &IdField, ask: &IdField, send_next: BoolField) -> RestartRead
{
    let n: usize = documents.len();
    if is_items(shape) && n > restart_document_limit() as usize { return RestartRead::TooMany; }
    if !id_ok(session) || !id_ok(request) || !is_items(shape) { return RestartRead::Reject; }
    let mut i: usize = 0;
    while i < n
    {
        let document: &Document = &documents[i];
        if !document.absolute || !utf16_fits(&document.path, file_path_max() as usize) { return RestartRead::Reject; }
        i = i + 1;
    }
    if opt_id_ok(after) && opt_id_ok(ask) && send_next_ok(send_next) { return RestartRead::Accept; }
    return RestartRead::Reject;
}

pub fn terminal_signal_ok(session: &str, signal: &TextField) -> bool
{
    return id_ok(session) && signal_ok(signal);
}

pub fn send_cancel_ok(session: &str, turn: &str, steer: &IdField) -> bool
{
    return id_ok(session) && id_ok(turn) && opt_id_ok(steer);
}

pub fn settings_topic_start_ok(session: &str, request: &str, topic: &str, text: &Option<String>) -> bool
{
    if !id_ok(session) || !id_ok(request) || !topic_ok(topic) { return false; }
    match text {
        None => { return false; }
        Some(value) => {
            return value.len() > 0 && utf16_fits(value, text_max() as usize) && has_non_ws(value);
        }
    }
}
