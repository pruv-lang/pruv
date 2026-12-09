// LMAP-XH hand Rust: the display text of one request, Lair dc75b4738 src/logic/narration.ts 127-239
// (narrationOn, FOLD_LINES / FOLD_CHARS, the asking titles, foldsAsProgress, asksUser, turnDisplay, displayText).
// Same shape as root.pruv. `narrationOn` is the `narration` field (the host reads turn.rules?.app?.narration).
// `trim()` is ASCII 9..13 and 32 (KD-1). narration.rs / replyblocks.rs are copies (see README).
#![allow(dead_code)]

mod narration;
mod replyblocks;

use std::collections::HashSet;

const MAX_TEXT: usize = 1073741824;
const FOLD_LINES: usize = 4;
const FOLD_CHARS: i64 = 400;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TStatus { Running, WaitingApproval, Stopping, Completed, Failed, Interrupted, Unknown }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AKind { Note, Reasoning, Plan, Command, FileChange, Tool, WebSearch, Image, Agent, Notice }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PKind { Question, Elicitation, OtherKind }
pub struct Act { pub id: String, pub kind: AKind, pub title: String, pub detail: Option<String>, pub truncated: bool, pub progress_only: bool, pub note_id: Option<String>, pub asks_user: Option<bool> }
pub struct Appr { pub item_id: String, pub kind: PKind }
pub struct Turn { pub narration: bool, pub reply: Option<String>, pub status: TStatus, pub activity: Vec<Act>, pub approvals: Vec<Appr> }
pub struct Note { pub id: String, pub text: String, pub truncated: bool }
pub struct Display { pub body: String, pub notes: Vec<Note>, pub live: Option<String>, pub last: Option<String>, pub reply_progress: Vec<String> }

fn is_ws(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

// `s.trim()`
fn trimmed(t: &str) -> &str {
    let b = t.as_bytes();
    let mut lo = 0;
    while lo < b.len() && is_ws(b[lo]) {
        lo += 1;
    }
    let mut hi = b.len();
    while hi > lo && is_ws(b[hi - 1]) {
        hi -= 1;
    }
    &t[lo..hi]
}

// the index of the next '\n' at or after `from`, else len(t)
fn line_end(t: &str, from: usize) -> usize {
    let b = t.as_bytes();
    let mut i = from;
    while i < b.len() && b[i] != b'\n' {
        i += 1;
    }
    i
}

// `text.split('\n').length > FOLD_LINES`
fn too_many_lines(t: &str) -> bool {
    let mut breaks = 0;
    for b in t.bytes() {
        if b == b'\n' {
            breaks += 1;
            if breaks >= FOLD_LINES {
                return true;
            }
        }
    }
    false
}

// `item.detail || item.title`
fn note_text(a: &Act) -> &str {
    match &a.detail {
        Some(d) if !d.is_empty() => d,
        _ => &a.title,
    }
}

// `splitProgress(text, false).progress`
fn progress_lines(text: &str) -> Vec<String> {
    if text.len() > MAX_TEXT {
        return Vec::new();
    }
    let items = narration::scan(text, false);
    narration::progress_of(text, &items)
}

// ASKING_TITLE: `^(?:질문 ·|새로 시작 예약 ·)(?: |$)|^(?:질문|새로 시작 예약) 준비 중$`
fn asking_prefix(title: &str, prefix: &str) -> bool {
    let t = title.as_bytes();
    t.starts_with(prefix.as_bytes()) && (t.len() == prefix.len() || t[prefix.len()] == b' ')
}

fn asking_title(title: &str) -> bool {
    asking_prefix(title, "질문 ·") || asking_prefix(title, "새로 시작 예약 ·") || title == "질문 준비 중" || title == "새로 시작 예약 준비 중"
}

fn plan_handoff(title: &str) -> bool {
    title == "계획을 앱에 넘겼어" || title == "계획 넘김 준비 중"
}

fn asks_user(t: &Turn, tool: &Act) -> bool {
    match tool.asks_user {
        Some(true) => return true,
        Some(false) => {}
        None => {
            if asking_title(&tool.title) || (tool.kind == AKind::Plan && plan_handoff(&tool.title)) {
                return true;
            }
        }
    }
    for p in &t.approvals {
        if p.item_id == tool.id && (p.kind == PKind::Question || p.kind == PKind::Elicitation) {
            return true;
        }
    }
    false
}

// a tool of the note's group: `item.noteId === note.id`
fn same_note(tool: &Act, id: &str) -> bool {
    match &tool.note_id {
        Some(n) => n == id,
        None => false,
    }
}

// `!item.noteId`
fn no_note(tool: &Act) -> bool {
    match &tool.note_id {
        Some(n) => n.is_empty(),
        None => true,
    }
}

fn is_tool(kind: AKind) -> bool {
    kind != AKind::Reasoning && kind != AKind::Notice
}

pub fn folds_as_progress(t: &Turn, at: usize) -> bool {
    if at >= t.activity.len() {
        return false;
    }
    let note = &t.activity[at];
    if note.kind != AKind::Note || note.progress_only || note.truncated {
        return false;
    }
    let text = trimmed(note_text(note));
    if text.is_empty() || text.len() > MAX_TEXT || replyblocks::units(text, 0, text.len() as i64) > FOLD_CHARS || too_many_lines(text) {
        return false;
    }
    if !progress_lines(text).is_empty() {
        return false;
    }
    let mut end = at + 1;
    let mut grouped = false;
    while end < t.activity.len() && t.activity[end].kind != AKind::Note {
        if is_tool(t.activity[end].kind) && same_note(&t.activity[end], &note.id) {
            grouped = true;
        }
        end += 1;
    }
    let mut following = false;
    let mut i = at + 1;
    while i < end {
        let tool = &t.activity[i];
        if is_tool(tool.kind) && (if grouped { same_note(tool, &note.id) } else { no_note(tool) }) {
            if asks_user(t, tool) {
                return false;
            }
            following = true;
        }
        i += 1;
    }
    following
}

// the first line that is not empty after `trim()`; `marked` drops a leading "› " first
fn first_line(text: &str, marked: bool) -> Option<String> {
    let mut a = 0;
    while a <= text.len() {
        let b = line_end(text, a);
        let mut line = &text[a..b];
        if marked {
            if let Some(rest) = line.strip_prefix("› ") {
                line = rest;
            }
        }
        let cut = trimmed(line);
        if !cut.is_empty() {
            return Some(String::from(cut));
        }
        a = b + 1;
    }
    None
}

// `recent(full)`: the latest progress text
fn recent(t: &Turn, folded: &HashSet<&str>, last_note: Option<usize>, progress: &[String], ends: bool, full: bool) -> Option<String> {
    if ends {
        if let Some(p) = progress.last() {
            return Some(p.clone());
        }
    }
    let at = last_note?;
    let note = &t.activity[at];
    let text = note_text(note);
    if folded.contains(note.id.as_str()) {
        let mut lines = progress_lines(text);
        if let Some(p) = lines.pop() {
            return Some(p);
        }
        if full {
            return Some(String::from(trimmed(text)));
        }
        return first_line(text, false);
    }
    if note.progress_only {
        return first_line(text, true);
    }
    progress_lines(text).pop()
}

fn non_empty(v: Option<String>) -> Option<String> {
    match v {
        Some(s) if !s.is_empty() => Some(s),
        _ => None,
    }
}

// the public note of one activity item, when it has one
fn push_note(mut notes: Vec<Note>, item: &Act, reply_raw: &str) -> Vec<Note> {
    let source = note_text(item);
    if source.len() > MAX_TEXT {
        return notes;
    }
    let shown = replyblocks::split_reply_body(source);
    if shown.len() > MAX_TEXT {
        return notes;
    }
    let items = narration::scan(&shown, false);
    let text = narration::body_of(&shown, &items);
    if trimmed(&text).is_empty() || (!item.truncated && trimmed(source) == reply_raw) {
        return notes;
    }
    notes.push(Note { id: item.id.clone(), text, truncated: item.truncated });
    notes
}

fn plain(body: String) -> Display {
    Display { body, notes: Vec::new(), live: None, last: None, reply_progress: Vec::new() }
}

pub fn turn_display(t: &Turn, growing: bool) -> Display {
    let raw: &str = match &t.reply {
        Some(r) => r,
        None => "",
    };
    if raw.len() > MAX_TEXT || t.activity.len() > MAX_TEXT {
        return plain(String::new());
    }
    let reply = replyblocks::visible_reply(raw, growing);
    if !t.narration {
        return plain(reply);
    }
    if reply.len() > MAX_TEXT {
        return plain(reply);
    }
    let items = narration::scan(&reply, growing);
    let body = narration::body_of(&reply, &items);
    let progress = narration::progress_of(&reply, &items);
    let ends = narration::ends_of(&reply, &items);
    let reply_raw = trimmed(raw);
    let mut folded: HashSet<&str> = HashSet::new();
    let mut last_note: Option<usize> = None;
    let mut i = 0;
    while i < t.activity.len() {
        if t.activity[i].kind == AKind::Note {
            last_note = Some(i);
            if folds_as_progress(t, i) {
                folded.insert(&t.activity[i].id);
            }
        }
        i += 1;
    }
    let mut notes: Vec<Note> = Vec::new();
    for item in &t.activity {
        if item.kind == AKind::Note && !item.progress_only && !folded.contains(item.id.as_str()) {
            notes = push_note(notes, item, reply_raw);
        }
    }
    let mut repeated = false;
    let mut reply_folded = false;
    if let Some(at) = last_note {
        let note = &t.activity[at];
        repeated = !note.truncated && trimmed(note_text(note)) == reply_raw;
        reply_folded = repeated && (growing || t.status != TStatus::Completed) && folded.contains(note.id.as_str());
    }
    let shown = if reply_folded { String::new() } else { body };
    let blank = trimmed(&shown).is_empty();
    let mut live: Option<String> = None;
    if growing && (ends || blank) {
        live = non_empty(recent(t, &folded, last_note, &progress, ends, true));
    }
    let mut last: Option<String> = None;
    if !growing && blank && notes.is_empty() {
        let found: Option<String> = match progress.last() {
            Some(p) if !reply_folded => Some(p.clone()),
            _ => recent(t, &folded, last_note, &progress, ends, false),
        };
        last = non_empty(found);
    }
    let reply_progress = if reply_folded || repeated { Vec::new() } else { progress };
    Display { body: shown, notes, live, last, reply_progress }
}

// one part of the joined text: skipped when it trims to nothing, else after a blank line
fn push_part(mut out: String, part: &str) -> String {
    if trimmed(part).is_empty() {
        return out;
    }
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(part);
    out
}

pub fn display_text(v: &Display) -> String {
    let mut total = v.body.len();
    for n in &v.notes {
        total += n.text.len() + 2;
    }
    let mut out = String::with_capacity(total);
    for n in &v.notes {
        out = push_part(out, &n.text);
    }
    out = push_part(out, &v.body);
    if out.is_empty() {
        if let Some(l) = &v.last {
            out.push_str(l);
        }
    }
    out
}
