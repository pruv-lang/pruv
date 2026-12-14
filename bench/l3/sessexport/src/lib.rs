extern crate self as adapter;
mod display;
mod hand;
#[allow(non_upper_case_globals)]
mod optimized {
    include!(env!("PRUV_GENERATED"));
}
use serde::Deserialize;
use std::{borrow::Cow, collections::HashMap};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Session {
    id: String,
    title: String,
    project_path: String,
    no_folder: bool,
    created_at: String,
    updated_at: String,
    engine: String,
    ids: Vec<String>,
    now: String,
    en: bool,
    pending: i64,
    memories: Vec<String>,
    delegations: Vec<Delegation>,
    compactions: Vec<Compaction>,
    #[serde(skip)]
    by_turn: HashMap<String, Vec<Delegation>>,
    #[serde(skip)]
    after: HashMap<String, Vec<Compaction>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Delegation {
    turn_id: String,
    #[serde(default)]
    engine: String,
    #[serde(default)]
    model: String,
    mode: String,
    status: String,
    task: String,
    full_task: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Compaction {
    after_turn_id: Option<String>,
    created_at: String,
    trigger: String,
    status: String,
}

pub fn session(json: &str) -> Option<Session> {
    let mut s: Session = serde_json::from_str(json).ok()?;
    for mut d in std::mem::take(&mut s.delegations) {
        s.by_turn
            .entry(std::mem::take(&mut d.turn_id))
            .or_default()
            .push(d);
    }
    for mut c in std::mem::take(&mut s.compactions) {
        if let Some(id) = c.after_turn_id.take() {
            s.after.entry(id).or_default().push(c);
        }
    }
    Some(s)
}
pub fn release_session(_: Session) {}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Turn<'a> {
    #[serde(borrow)]
    id: Cow<'a, str>,
    #[serde(borrow, default)]
    created_at: Cow<'a, str>,
    #[serde(borrow, default)]
    completed_at: Cow<'a, str>,
    #[serde(borrow)]
    status: Cow<'a, str>,
    #[serde(borrow)]
    prompt: Cow<'a, str>,
    #[serde(borrow)]
    reply: Cow<'a, str>,
    #[serde(borrow, default)]
    error: Cow<'a, str>,
    #[serde(default)]
    execution: Execution,
    handoff: Option<Handoff>,
    delivery: Option<Delivery>,
    #[serde(default)]
    attachments: Vec<Attachment>,
    #[serde(default)]
    steers: Vec<Steer>,
    #[serde(default)]
    approvals: Vec<Approval>,
    #[serde(default)]
    report: Report,
    #[serde(default)]
    changes: Vec<Change>,
    #[serde(default)]
    changes_dropped: i64,
    #[serde(default)]
    result_files: Vec<File>,
    usage: Option<Usage>,
}
#[derive(Default, Deserialize)]
struct Execution {
    engine: Option<String>,
    #[serde(default)]
    model: String,
}
#[derive(Deserialize)]
struct Handoff {
    from: Vec<String>,
    chars: i64,
}
#[derive(Deserialize)]
struct Delivery {
    #[serde(rename = "delegationIds")]
    ids: Vec<serde::de::IgnoredAny>,
}
#[derive(Deserialize)]
struct Attachment {
    name: String,
    path: String,
    #[serde(default)]
    mode: String,
}
#[derive(Deserialize)]
struct Steer {
    text: String,
    #[serde(rename = "createdAt")]
    created: String,
}
#[derive(Deserialize)]
struct Detail {
    approvals: Option<Vec<Approval>>,
}
#[derive(Deserialize)]
struct Approval {
    kind: String,
    status: String,
    #[serde(default)]
    command: String,
    #[serde(default)]
    questions: Vec<Question>,
    #[serde(default)]
    answers: HashMap<String, String>,
}
#[derive(Deserialize)]
struct Question {
    question: String,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Report {
    verified: Vec<String>,
    unverified: Vec<String>,
    remaining: Vec<String>,
}
#[derive(Deserialize)]
struct Change {
    path: String,
    kind: String,
    added: i64,
    removed: i64,
}
#[derive(Deserialize)]
struct File {
    path: String,
    #[serde(default)]
    source: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Usage {
    input_tokens: i64,
    output_tokens: i64,
}

pub fn decode<'a>(row: &'a pruv_sqlite::Row) -> Option<Turn<'a>> {
    let mut t: Turn = serde_json::from_str(pruv_sqlite::text(row, 2)?).ok()?;
    let detail: Detail = serde_json::from_str(pruv_sqlite::text(row, 3)?).ok()?;
    if let Some(list) = detail.approvals {
        t.approvals = list
    }
    Some(t)
}
pub fn release_turn(_: Turn) {}

pub fn local_parts(seconds: i64) -> (i64, i64, i64, i64, i64) {
    use chrono::{Datelike, Local, TimeZone, Timelike};
    let d = Local.timestamp_opt(seconds, 0).single().unwrap();
    (
        d.year() as i64,
        d.month() as i64,
        d.day() as i64,
        d.hour() as i64,
        d.minute() as i64,
    )
}

// Embedded JSON gap. These are the same Value and borrowed entry views as
// in the hand decoder. The caller validates every rendered field.
pub type Entries = serde_json::Value;
pub fn entries(s: &str) -> Option<Entries> {
    serde_json::from_str(s).ok()
}
pub fn release_entries(_: Entries) {}
fn items(v: &Entries) -> &[Entries] {
    v.as_array()
        .map(Vec::as_slice)
        .unwrap_or(std::slice::from_ref(v))
}
pub fn entry_count(v: &Entries) -> i64 {
    items(v).len() as i64
}
pub fn entry_has_id(v: &Entries, i: i64) -> bool {
    items(v)[i as usize].get("questionItemId").is_some()
}
pub fn entry_string<'a>(v: &'a Entries, i: i64, k: &str) -> Option<&'a str> {
    items(v)[i as usize].get(k)?.as_str()
}

// Cow gaps. Borrowed replies never outlive the decoded row.
pub fn mixed(s: &str, en: bool) -> String {
    display::mixed(s, en, optimized::paragraph)
}
pub type Display<'a> = Cow<'a, str>;
pub fn filtered<'a>(t: &'a Turn, streaming: bool) -> Display<'a> {
    display::reply::<true>(&t.reply, streaming)
}
pub fn displayed<'a>(body: &'a Display) -> &'a str {
    body
}
pub fn release_display(_: Display) {}

// String::retain gap. Keep the document in the same allocation.
fn finish_text(mut out: String) -> Vec<u8> {
    if out.contains("\n\n\n") {
        let mut run = 0usize;
        out.retain(|c| {
            run = if c == '\n' { run + 1 } else { 0 };
            run <= 2
        });
    }
    optimized::normalize_end(&mut out);
    out.into_bytes()
}

pub fn sid<'a>(s: &'a Session) -> &'a str {
    &s.id
}
pub fn title<'a>(s: &'a Session) -> &'a str {
    &s.title
}
pub fn folder<'a>(s: &'a Session) -> &'a str {
    &s.project_path
}
pub fn created<'a>(s: &'a Session) -> &'a str {
    &s.created_at
}
pub fn updated<'a>(s: &'a Session) -> &'a str {
    &s.updated_at
}
pub fn now<'a>(s: &'a Session) -> &'a str {
    &s.now
}
pub fn engine<'a>(s: &'a Session) -> &'a str {
    &s.engine
}
pub fn english(s: &Session) -> bool {
    s.en
}
pub fn no_folder(s: &Session) -> bool {
    s.no_folder
}
pub fn pending(s: &Session) -> i64 {
    s.pending
}
pub fn count(s: &Session) -> i64 {
    s.ids.len() as i64
}
pub fn expected<'a>(s: &'a Session, i: i64) -> &'a str {
    &s.ids[i as usize]
}
pub fn memory_count(s: &Session) -> i64 {
    s.memories.len() as i64
}
pub fn memory<'a>(s: &'a Session, i: i64) -> &'a str {
    &s.memories[i as usize]
}
pub fn key<'a>(t: &'a Turn) -> &'a str {
    &t.id
}
pub fn started<'a>(t: &'a Turn) -> &'a str {
    &t.created_at
}
pub fn ended<'a>(t: &'a Turn) -> &'a str {
    &t.completed_at
}
pub fn status<'a>(t: &'a Turn) -> &'a str {
    &t.status
}
pub fn prompt<'a>(t: &'a Turn) -> &'a str {
    &t.prompt
}
pub fn reply<'a>(t: &'a Turn) -> &'a str {
    &t.reply
}
pub fn error_text<'a>(t: &'a Turn) -> &'a str {
    &t.error
}
pub fn model<'a>(t: &'a Turn) -> &'a str {
    &t.execution.model
}
pub fn has_engine(t: &Turn) -> bool {
    t.execution.engine.is_some()
}
pub fn turn_engine<'a>(t: &'a Turn) -> &'a str {
    t.execution.engine.as_deref().unwrap_or("")
}
pub fn handoff_chars(t: &Turn) -> i64 {
    t.handoff.as_ref().map_or(-1, |h| h.chars)
}
pub fn from_count(t: &Turn) -> i64 {
    t.handoff.as_ref().map_or(0, |h| h.from.len() as i64)
}
pub fn source_engine<'a>(t: &'a Turn, i: i64) -> &'a str {
    &t.handoff.as_ref().unwrap().from[i as usize]
}
pub fn delivery_count(t: &Turn) -> i64 {
    t.delivery.as_ref().map_or(-1, |d| d.ids.len() as i64)
}
pub fn input_tokens(t: &Turn) -> i64 {
    t.usage.as_ref().map_or(-1, |u| u.input_tokens)
}
pub fn output_tokens(t: &Turn) -> i64 {
    t.usage.as_ref().map_or(-1, |u| u.output_tokens)
}
pub fn dropped(t: &Turn) -> i64 {
    t.changes_dropped
}
pub fn attachment_count(t: &Turn) -> i64 {
    t.attachments.len() as i64
}
pub fn attachment_name<'a>(t: &'a Turn, i: i64) -> &'a str {
    &t.attachments[i as usize].name
}
pub fn attachment_path<'a>(t: &'a Turn, i: i64) -> &'a str {
    &t.attachments[i as usize].path
}
pub fn attachment_mode<'a>(t: &'a Turn, i: i64) -> &'a str {
    &t.attachments[i as usize].mode
}
pub fn steer_count(t: &Turn) -> i64 {
    t.steers.len() as i64
}
pub fn steer_created<'a>(t: &'a Turn, i: i64) -> &'a str {
    &t.steers[i as usize].created
}
pub fn steer_text<'a>(t: &'a Turn, i: i64) -> &'a str {
    &t.steers[i as usize].text
}
pub fn approval_count(t: &Turn) -> i64 {
    t.approvals.len() as i64
}
pub fn approval_kind<'a>(t: &'a Turn, i: i64) -> &'a str {
    &t.approvals[i as usize].kind
}
pub fn approval_status<'a>(t: &'a Turn, i: i64) -> &'a str {
    &t.approvals[i as usize].status
}
pub fn approval_command<'a>(t: &'a Turn, i: i64) -> &'a str {
    &t.approvals[i as usize].command
}
pub fn change_count(t: &Turn) -> i64 {
    t.changes.len() as i64
}
pub fn change_path<'a>(t: &'a Turn, i: i64) -> &'a str {
    &t.changes[i as usize].path
}
pub fn change_kind<'a>(t: &'a Turn, i: i64) -> &'a str {
    &t.changes[i as usize].kind
}
pub fn change_added(t: &Turn, i: i64) -> i64 {
    t.changes[i as usize].added
}
pub fn change_removed(t: &Turn, i: i64) -> i64 {
    t.changes[i as usize].removed
}
pub fn file_count(t: &Turn) -> i64 {
    t.result_files.len() as i64
}
pub fn file_path<'a>(t: &'a Turn, i: i64) -> &'a str {
    &t.result_files[i as usize].path
}
pub fn file_source<'a>(t: &'a Turn, i: i64) -> &'a str {
    &t.result_files[i as usize].source
}
pub fn question_count(t: &Turn, i: i64) -> i64 {
    t.approvals[i as usize].questions.len() as i64
}
pub fn question<'a>(t: &'a Turn, i: i64, j: i64) -> &'a str {
    &t.approvals[i as usize].questions[j as usize].question
}
pub fn answered(t: &Turn, i: i64, j: i64) -> bool {
    t.approvals[i as usize]
        .answers
        .contains_key(question(t, i, j))
}
pub fn answer<'a>(t: &'a Turn, i: i64, j: i64) -> &'a str {
    &t.approvals[i as usize].answers[question(t, i, j)]
}
pub fn report_count(t: &Turn, i: i64) -> i64 {
    report_items(t, i).len() as i64
}
pub fn report_line<'a>(t: &'a Turn, i: i64, j: i64) -> &'a str {
    &report_items(t, i)[j as usize]
}
fn report_items<'a>(t: &'a Turn, i: i64) -> &'a [String] {
    match i {
        0 => &t.report.verified,
        1 => &t.report.unverified,
        _ => &t.report.remaining,
    }
}
pub fn delegation_count(s: &Session, i: i64) -> i64 {
    s.by_turn.get(expected(s, i)).map_or(0, |v| v.len() as i64)
}
pub fn delegation_engine<'a>(s: &'a Session, i: i64, j: i64) -> &'a str {
    &s.by_turn[expected(s, i)][j as usize].engine
}
pub fn delegation_model<'a>(s: &'a Session, i: i64, j: i64) -> &'a str {
    &s.by_turn[expected(s, i)][j as usize].model
}
pub fn delegation_mode<'a>(s: &'a Session, i: i64, j: i64) -> &'a str {
    &s.by_turn[expected(s, i)][j as usize].mode
}
pub fn delegation_status<'a>(s: &'a Session, i: i64, j: i64) -> &'a str {
    &s.by_turn[expected(s, i)][j as usize].status
}
pub fn delegation_task<'a>(s: &'a Session, i: i64, j: i64) -> &'a str {
    &s.by_turn[expected(s, i)][j as usize].task
}
pub fn full_task<'a>(s: &'a Session, i: i64, j: i64) -> Option<&'a str> {
    s.by_turn[expected(s, i)][j as usize].full_task.as_deref()
}
pub fn compaction_count(s: &Session, i: i64) -> i64 {
    s.after.get(expected(s, i)).map_or(0, |v| v.len() as i64)
}
pub fn compaction_created_at<'a>(s: &'a Session, i: i64, j: i64) -> &'a str {
    &s.after[expected(s, i)][j as usize].created_at
}
pub fn compaction_trigger<'a>(s: &'a Session, i: i64, j: i64) -> &'a str {
    &s.after[expected(s, i)][j as usize].trigger
}
pub fn compaction_status<'a>(s: &'a Session, i: i64, j: i64) -> &'a str {
    &s.after[expected(s, i)][j as usize].status
}

#[napi_derive::napi]
pub fn hand(path: String, json: String) -> napi::bindgen_prelude::Buffer {
    hand::parsed(&path, &json).unwrap_or_default().into()
}
#[napi_derive::napi]
pub fn parsed(path: String, json: String) -> napi::bindgen_prelude::Buffer {
    optimized::parsed(&path, &json)
        .map(finish_text)
        .unwrap_or_default()
        .into()
}
