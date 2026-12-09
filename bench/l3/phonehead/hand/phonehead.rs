//! LMAP-XC hand Rust: Lair dc75b4738 src/remote/phone-shapes.ts `viewOf` (476-562), the empty rule of `delegationsOf` (469-474) and `draftOf`
//! (596-598). `view_of` writes the `JSON.stringify` text of the Lair `Json` object in one pass into one `String`. Copied pieces are marked by folder.

use std::fmt::Write;

// ---- copied from bench/l3/phonerow ----

#[derive(Clone, Copy)]
pub enum Status { Idle, Running, WaitingApproval, Stopping, Completed, Failed, Interrupted, Unknown }

#[derive(Clone, Copy)]
pub enum MarkKind { Same, New }

#[derive(Clone, Copy)]
pub enum PreviewKind { Reply, Approval, Question, Sub, Tool, Progress, Working, Failed, Stopping, Interrupted, Unknown, Prompt }

#[derive(Clone, Copy)]
pub enum Approval { Ask, Workspace, Full }

#[derive(Clone, Copy)]
pub enum TermState { Working, Waiting, Asking, Ended }

pub enum Origin { NotWorktree, Unregistered, Project(String) }

pub enum Listed { NoNames, Missing, Known(String) }

// A RWireText arg value: the host tags `typeof` and writes a number as JS `String(n)`.
pub enum RArgVal { Str(String), Num(String) }

pub struct RWireArg { pub name: String, pub value: RArgVal }

pub struct RWireText { pub key: String, pub has_args: bool, pub args: Vec<RWireArg> }

pub struct Mark { pub id: String, pub name: String, pub kind: MarkKind, pub next_at: Option<String>, pub paused: bool }

pub struct RunAs { pub person_id: String, pub name: String }

pub struct Terminal { pub state: Option<TermState>, pub started: Option<bool>, pub done_at: Option<String> }

pub struct Rev { pub epoch: String, pub n: usize }

pub struct Row {
    pub id: String, pub title: String, pub pinned: bool, pub project_path: String, pub model: String, pub updated_at: String, pub status: Status,
    pub unread: bool, pub queued: usize, pub held: usize, pub compacting: bool, pub summarizing: bool, pub asking: bool, pub delegating: usize,
    pub preview: String, pub folder_id: Option<String>, pub tag_id: Option<String>, pub parent_id: Option<String>, pub open_question: bool,
    pub browser_wait: bool, pub comment_count: usize, pub sync_foreign: Option<String>, pub delegating_commands: usize, pub chat_folder_path: Option<String>,
    pub marks: Vec<Mark>, pub run_as: Option<RunAs>, pub branch_root: Option<String>, pub origin: Origin, pub origin_name: Option<String>,
    pub project_id: Option<String>, pub project: Listed, pub engine: Option<String>, pub account: Option<String>, pub created_at: Option<String>,
    pub working_since: Option<String>, pub preview_kind: Option<PreviewKind>, pub preview_i18n: Option<RWireText>, pub approval: Option<Approval>,
    pub effort: Option<String>, pub locked_reason: Option<String>, pub locked_reason_i18n: Option<RWireText>, pub terminal: Option<Terminal>,
}

/// UTF-8 width of the char whose lead byte is c, clipped to the bytes that remain.
fn width(c: u8, room: usize) -> usize {
    let w = if c >= 240 { 4 } else if c >= 224 { 3 } else if c >= 192 { 2 } else { 1 };
    w.min(room)
}

/// JS `.length`: UTF-16 units of a UTF-8 text.
fn units(t: &str) -> usize {
    t.chars().map(char::len_utf16).sum()
}

/// text.length > max ? `${text.slice(0, max - 1)}…` : text. A cut inside a surrogate pair gives U+FFFD (KD-TN1).
fn cut(text: &str, max: usize) -> String {
    if units(text) <= max { return text.to_string(); }
    let b = text.as_bytes();
    let end = max - 1;
    let (mut used, mut off, mut split) = (0, 0, false);
    while off < b.len() {
        if used == end { break; }
        let w = width(b[off], b.len() - off);
        if w == 4 {
            if used + 1 == end { split = true; break; }
            used += 2;
        } else { used += 1; }
        off += w;
    }
    let mut out = text[..off].to_string();
    if split { out.push('\u{FFFD}'); }
    out.push('…');
    out
}

// Output bound: a push that would pass 2^39 bytes is dropped (out of the judged range; root.pruv proves its pushes this way).
const CAP: usize = 1 << 39;

fn hex_digit(v: u8) -> char { char::from(b"0123456789abcdef"[usize::from(v)]) }

/// Appends the body of `JSON.stringify(text)`: runs copied whole, `"` `\` and controls escaped.
fn push_escaped(out: &mut String, text: &str) {
    let mut run = 0;
    for (k, &c) in text.as_bytes().iter().enumerate() {
        if c >= 0x20 && c != b'"' && c != b'\\' { continue; }
        out.push_str(&text[run..k]);
        match c {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x08 => out.push_str("\\b"),
            0x09 => out.push_str("\\t"),
            0x0a => out.push_str("\\n"),
            0x0c => out.push_str("\\f"),
            0x0d => out.push_str("\\r"),
            _ => { out.push_str("\\u00"); out.push(hex_digit(c >> 4)); out.push(hex_digit(c & 15)); }
        }
        run = k + 1;
    }
    out.push_str(&text[run..]);
}

fn lit(out: &mut String, s: &str) {
    if out.len() + s.len() <= CAP { out.push_str(s); }
}

// A JSON string value: quotes and the JSON.stringify body.
fn text_val(out: &mut String, v: &str) {
    if out.len() + 6 * v.len() + 8 <= CAP {
        out.push('"');
        push_escaped(out, v);
        out.push('"');
    }
}

// Decimal digits of a count through a 20-byte stack buffer.
fn uint_val(out: &mut String, n: usize) {
    if out.len() + 20 > CAP { return; }
    let mut buf = [0u8; 20];
    let mut k = buf.len();
    let mut v = n;
    loop {
        k -= 1;
        buf[k] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 { break; }
    }
    out.push_str(std::str::from_utf8(&buf[k..]).unwrap());
}

// put: the key only when the value is there (undefined / null are None).
// put: the key only when the value is there (undefined / null are None).
fn put(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); text_val(out, t); }
}

// A JSON boolean value.
fn bool_val(out: &mut String, b: bool) {
    lit(out, if b { "true" } else { "false" });
}

// The key and a text value, or the key and `null`.
fn put_or_null(out: &mut String, key: &str, v: &Option<String>) {
    lit(out, key);
    match v { Some(t) => text_val(out, t), None => lit(out, "null") }
}

// putI18n(target, outKey, source, field): `key` is `,"<outKey>I18n":`.
fn put_row_i18n(out: &mut String, key: &str, v: &Option<RWireText>) {
    let Some(w) = v else { return; };
    lit(out, key);
    lit(out, "{\"key\":");
    text_val(out, &w.key);
    if w.has_args {
        lit(out, ",\"args\":{");
        for (i, a) in w.args.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            text_val(out, &a.name);
            lit(out, ":");
            match &a.value {
                RArgVal::Str(t) => text_val(out, t),
                RArgVal::Num(t) => lit(out, t),
            }
        }
        lit(out, "}");
    }
    lit(out, "}");
}

// ROW_STATUS (64-67) and statusText (177-180): a waiting-approval row that is `asking` says it waits for a question.
fn push_row_status(out: &mut String, s: Status, asking: bool) {
    match s {
        Status::Idle => lit(out, "쉬는 중"),
        Status::Running => lit(out, "답하는 중"),
        Status::WaitingApproval => lit(out, if asking { "질문 기다리는 중" } else { "승인 기다리는 중" }),
        Status::Stopping => lit(out, "멈추는 중"),
        Status::Completed => lit(out, "끝남"),
        Status::Failed => lit(out, "실패"),
        Status::Interrupted => lit(out, "중단됨"),
        Status::Unknown => lit(out, "결과 불명"),
    }
}

fn push_status_name(out: &mut String, s: Status) {
    lit(out, match s {
        Status::Idle => "idle", Status::Running => "running", Status::WaitingApproval => "waiting-approval", Status::Stopping => "stopping",
        Status::Completed => "completed", Status::Failed => "failed", Status::Interrupted => "interrupted", Status::Unknown => "unknown",
    });
}

fn push_mark_kind(out: &mut String, k: MarkKind) {
    lit(out, match k { MarkKind::Same => "same", MarkKind::New => "new" });
}

fn push_preview_kind(out: &mut String, k: PreviewKind) {
    lit(out, match k {
        PreviewKind::Reply => "reply", PreviewKind::Approval => "approval", PreviewKind::Question => "question", PreviewKind::Sub => "sub",
        PreviewKind::Tool => "tool", PreviewKind::Progress => "progress", PreviewKind::Working => "working", PreviewKind::Failed => "failed",
        PreviewKind::Stopping => "stopping", PreviewKind::Interrupted => "interrupted", PreviewKind::Unknown => "unknown", PreviewKind::Prompt => "prompt",
    });
}

fn push_approval(out: &mut String, a: Approval) {
    lit(out, match a { Approval::Ask => "ask", Approval::Workspace => "workspace", Approval::Full => "full" });
}

fn push_term_state(out: &mut String, s: TermState) {
    lit(out, match s { TermState::Working => "working", TermState::Waiting => "waiting", TermState::Asking => "asking", TermState::Ended => "ended" });
}

// cut(`${title} · ${statusText}`, 200); a title past the domain of `cut` (1e6 bytes) gives "" (out of the judged range).
fn summary_text(title: &str, s: Status, asking: bool) -> String {
    if title.len() > 999000 { return String::new(); }
    let mut line = title.to_string();
    lit(&mut line, " · ");
    push_row_status(&mut line, s, asking);
    cut(&line, 200)
}

// scheduleMarks (a ScheduleMark per member: nextAt when not undefined, paused when truthy).
fn push_marks(out: &mut String, marks: &[Mark]) {
    lit(out, ",\"scheduleMarks\":[");
    for (i, m) in marks.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        lit(out, "{\"id\":");
        text_val(out, &m.id);
        lit(out, ",\"name\":");
        text_val(out, &m.name);
        lit(out, ",\"kind\":\"");
        push_mark_kind(out, m.kind);
        lit(out, "\"");
        put(out, ",\"nextAt\":", &m.next_at);
        if m.paused { lit(out, ",\"paused\":true"); }
        lit(out, "}");
    }
    lit(out, "]");
}

// worktree: absent -> null, null origin -> {"projectId":null}, id -> {"projectId", "projectName"?}.
fn push_worktree(out: &mut String, origin: &Origin, name: &Option<String>) {
    lit(out, ",\"worktree\":");
    match origin {
        Origin::NotWorktree => lit(out, "null"),
        Origin::Unregistered => lit(out, "{\"projectId\":null}"),
        Origin::Project(id) => {
            lit(out, "{\"projectId\":");
            text_val(out, id);
            put(out, ",\"projectName\":", name);
            lit(out, "}");
        }
    }
}

// projectId / projectName: a non-empty id that is listed (or when no list arrived yet) is written; otherwise `cleared` writes both as null.
fn push_project(out: &mut String, id: &Option<String>, listed: &Listed, cleared: bool) {
    if let Some(p) = id {
        if !p.is_empty() && !matches!(listed, Listed::Missing) {
            lit(out, ",\"projectId\":");
            text_val(out, p);
            if let Listed::Known(name) = listed { lit(out, ",\"projectName\":"); text_val(out, name); }
            return;
        }
    }
    if cleared { lit(out, ",\"projectId\":null,\"projectName\":null"); }
}

/// One list row (6.2): the `JSON.stringify` text of the Lair `rowOf` object.
fn push_row(o: &mut String, row: &Row, rev: &Rev, cleared: bool, created: &str) {
    lit(o, "\"id\":");
    text_val(o, &row.id);
    lit(o, ",\"title\":");
    text_val(o, &row.title);
    lit(o, ",\"pinned\":");
    bool_val(o, row.pinned);
    lit(o, ",\"projectPath\":");
    text_val(o, &row.project_path);
    lit(o, ",\"model\":");
    text_val(o, &row.model);
    lit(o, ",\"updatedAt\":");
    text_val(o, &row.updated_at);
    lit(o, ",\"status\":\"");
    push_status_name(o, row.status);
    lit(o, "\",\"unread\":");
    bool_val(o, row.unread);
    lit(o, ",\"queued\":");
    uint_val(o, row.queued);
    lit(o, ",\"held\":");
    uint_val(o, row.held);
    lit(o, ",\"compacting\":");
    bool_val(o, row.compacting);
    lit(o, ",\"summarizing\":");
    bool_val(o, row.summarizing);
    lit(o, ",\"asking\":");
    bool_val(o, row.asking);
    lit(o, ",\"delegating\":");
    uint_val(o, row.delegating);
    lit(o, ",\"preview\":");
    text_val(o, &row.preview);
    lit(o, ",\"rev\":{\"epoch\":");
    text_val(o, &rev.epoch);
    lit(o, ",\"n\":");
    uint_val(o, rev.n);
    lit(o, "},\"summary\":");
    let summary = summary_text(&row.title, row.status, row.asking);
    text_val(o, &summary);
    put(o, ",\"folderId\":", &row.folder_id);
    put_or_null(o, ",\"tagId\":", &row.tag_id);
    put_or_null(o, ",\"parentId\":", &row.parent_id);
    lit(o, ",\"openQuestion\":");
    bool_val(o, row.open_question);
    lit(o, ",\"browserWait\":");
    bool_val(o, row.browser_wait);
    lit(o, ",\"commentCount\":");
    uint_val(o, row.comment_count);
    put_or_null(o, ",\"syncForeign\":", &row.sync_foreign);
    lit(o, ",\"delegatingCommands\":");
    uint_val(o, row.delegating_commands);
    put_or_null(o, ",\"chatFolderPath\":", &row.chat_folder_path);
    push_marks(o, &row.marks);
    lit(o, ",\"runAs\":");
    match &row.run_as {
        Some(r) => {
            lit(o, "{\"personId\":");
            text_val(o, &r.person_id);
            lit(o, ",\"name\":");
            text_val(o, &r.name);
            lit(o, "}");
        }
        None => lit(o, "null"),
    }
    put_or_null(o, ",\"branchRootId\":", &row.branch_root);
    push_worktree(o, &row.origin, &row.origin_name);
    push_project(o, &row.project_id, &row.project, cleared);
    put(o, ",\"engine\":", &row.engine);
    put(o, ",\"account\":", &row.account);
    if row.created_at.is_some() {
        lit(o, ",\"createdAt\":");
        text_val(o, created);
    }
    put(o, ",\"workingSince\":", &row.working_since);
    if let Some(k) = row.preview_kind {
        lit(o, ",\"previewKind\":\"");
        push_preview_kind(o, k);
        lit(o, "\"");
    }
    put_row_i18n(o, ",\"previewI18n\":", &row.preview_i18n);
    if let Some(a) = row.approval {
        lit(o, ",\"approval\":\"");
        push_approval(o, a);
        lit(o, "\"");
    }
    put_or_null(o, ",\"effort\":", &row.effort);
    put(o, ",\"lockedReason\":", &row.locked_reason);
    if row.locked_reason.is_some() { put_row_i18n(o, ",\"lockedReasonI18n\":", &row.locked_reason_i18n); }
}

// ---- copied from bench/l3/phonequeue ----

#[derive(Clone, Copy)]
pub enum QState { Pending, Held, Waiting }

#[derive(Clone, Copy)]
pub enum AttMode { Reference, Copy }

#[derive(Clone, Copy)]
pub enum SceneKind { Start, Change, Interval, End }

pub struct Scene { pub clip_id: String, pub ms: i64, pub kind: SceneKind, pub duration_ms: i64 }

pub struct Attachment {
    pub id: String, pub name: String, pub path: String, pub size: i64, pub mode: AttMode, pub created_at: String,
    pub scene: Option<Scene>, pub duration_ms: Option<i64>,
}

// A WireText arg value: the host tags `typeof` and writes a number as JS `String(n)` (GAPFIX-16: no f64 payload enum).
pub enum ArgVal { Str(String), Num(String), Other }

pub struct WireArg { pub name: String, pub value: ArgVal }

// `args` is `Option<Vec<WireArg>>` in Rust; an Option<Vec<_>> field in an entry record is refused (GAPFIX11-D1).
pub struct WireText { pub key: String, pub has_args: bool, pub args: Vec<WireArg> }

pub struct WaitingFor {
    pub session_id: String, pub title: String, pub title_i18n: Option<WireText>, pub prep: bool, pub stuck: Option<String>,
    pub stuck_i18n: Option<WireText>, pub admin: Option<String>, pub engine_update: bool, pub children: bool,
}

// `delivery` is `Option<Vec<String>>` in Rust (GAPFIX11-D1): has_delivery + delivery.
pub struct Queued {
    pub id: String, pub text: String, pub created_at: String, pub state: QState, pub held_reason: Option<String>,
    pub held_reason_i18n: Option<WireText>, pub has_delivery: bool, pub delivery: Vec<String>, pub continuation: Option<String>,
    pub attachments: Vec<Attachment>, pub waiting_for: Option<WaitingFor>,
}

pub enum RunStatus { Running, Completed, Failed, Interrupted, Unknown, Timeout, Stopped, Other(String) }

#[derive(Clone, Copy)]
pub enum CKind { Summary }

#[derive(Clone, Copy)]
pub enum Trigger { Auto }

#[derive(Clone, Copy)]
pub enum CSource { Thread, Record }

#[derive(Clone, Copy)]
pub enum DocSource { Attachment, Result, Project }

pub struct Doc { pub name: String, pub path: String, pub source: DocSource, pub mode: Option<AttMode> }

pub struct Restart { pub documents: Vec<Doc>, pub auto: Option<bool>, pub reason: Option<String>, pub new_work: bool }

pub struct Compaction {
    pub id: String, pub engine: String, pub model: String, pub status: RunStatus, pub created_at: String,
    pub trigger: Option<Trigger>, pub kind: Option<CKind>, pub source: Option<CSource>, pub completed_at: Option<String>,
    pub pre_tokens: Option<i64>, pub post_tokens: Option<i64>, pub has_summary: Option<bool>, pub summary_chars: Option<i64>,
    pub error: Option<String>, pub error_i18n: Option<WireText>, pub after_turn_id: Option<String>, pub duration_ms: Option<i64>,
    pub restart: Option<Restart>,
}

pub struct Relocation {
    pub id: String, pub from: String, pub to: String, pub at: String, pub after_turn_id: Option<String>,
    pub delivered_turn_id: Option<String>,
}

#[derive(Clone, Copy)]
pub enum WaitKind { Folder, Prep, Admin, EngineUpdate, Children }

// ---------------------------------------------------------------- copied from phonetext (LMAP-TN)

/// Byte length of a JS white space / line terminator char starting at k, 0 if none.
fn space_at(t: &[u8], k: usize) -> usize {
    let n = t.len();
    let c = t[k];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if c == 194 && k + 1 < n && t[k + 1] == 160 { return 2; }
    if k + 2 < n {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        { return 3; }
    }
    0
}

/// Byte length of a JS white space / line terminator char ending at hi (lo < hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if hi - lo >= 2 && t[hi - 2] == 194 && c == 160 { return 2; }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226 && d == 128 && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        { return 3; }
    }
    0
}

/// JS `trim()`.
fn trimmed(t: &str) -> &str {
    let b = t.as_bytes();
    let mut lo = 0;
    while lo < b.len() {
        let w = space_at(b, lo);
        if w == 0 { break; }
        lo += w;
    }
    let mut hi = b.len();
    while hi > lo {
        let w = space_before(b, lo, hi);
        if w == 0 { break; }
        hi -= w;
    }
    &t[lo..hi]
}

fn has_bold(t: &str) -> bool {
    t.as_bytes().windows(2).any(|w| w == b"**")
}

/// Copy of t without every non-overlapping `**` (left to right).
fn unbold(t: &str) -> String {
    let b = t.as_bytes();
    let mut out = String::new();
    let (mut run, mut i) = (0, 0);
    while i < b.len() {
        if i + 1 < b.len() && b[i] == b'*' && b[i + 1] == b'*' {
            out.push_str(&t[run..i]);
            i += 2;
            run = i;
        } else { i += 1; }
    }
    out.push_str(&t[run..]);
    out
}

/// Byte count of the markdown prefix `#{1,6}\s+`, `[-*>]\s+` or `\d+\.\s+` of a trimmed line, 0 if none.
fn md_prefix(t: &[u8]) -> usize {
    let n = t.len();
    if n == 0 { return 0; }
    let c = t[0];
    let mut k = 0;
    if c == b'#' {
        while k < n && k < 7 && t[k] == b'#' { k += 1; }
        if k > 6 { return 0; }
    } else if c == b'-' || c == b'*' || c == b'>' {
        k = 1;
    } else if c.is_ascii_digit() {
        while k < n && t[k].is_ascii_digit() { k += 1; }
        if k >= n || t[k] != b'.' { return 0; }
        k += 1;
    } else { return 0; }
    if k >= n { return 0; }
    if space_at(t, k) == 0 { return 0; }
    while k < n {
        let w = space_at(t, k);
        if w == 0 { break; }
        k += w;
    }
    k
}

fn stripped(line: &str) -> &str {
    &line[md_prefix(line.as_bytes())..]
}

/// firstLine: the first non-blank line without its markdown mark and `**`, cut to max units.
pub fn first_line(text: &str, max: usize) -> String {
    for raw in text.split('\n') {
        let line = trimmed(raw);
        if !line.is_empty() {
            let body = stripped(line);
            if has_bold(body) { return cut(trimmed(&unbold(body)), max); }
            return cut(trimmed(body), max);
        }
    }
    String::new()
}

/// waitKindOf: prep, children, engine update, admin, then the folder wait.
pub fn wait_kind(prep: bool, children: bool, engine_update: bool, admin: bool) -> WaitKind {
    if prep { WaitKind::Prep }
    else if children { WaitKind::Children }
    else if engine_update { WaitKind::EngineUpdate }
    else if admin { WaitKind::Admin }
    else { WaitKind::Folder }
}

// ---------------------------------------------------------------- copied from jsonkeep (LMAP-VP)

// Decimal digits through a 20-byte stack buffer.
fn int_val(out: &mut String, n: i64) {
    if out.len() + 20 > CAP { return; }
    let mut buf = [0u8; 20];
    let mut k = buf.len();
    let mut v = n.unsigned_abs();
    loop {
        k -= 1;
        buf[k] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 { break; }
    }
    if n < 0 { out.push('-'); }
    out.push_str(std::str::from_utf8(&buf[k..]).unwrap());
}

fn put_int(out: &mut String, key: &str, v: Option<i64>) {
    if let Some(n) = v { lit(out, key); int_val(out, n); }
}

fn put_bool(out: &mut String, key: &str, v: Option<bool>) {
    if let Some(b) = v { lit(out, key); lit(out, if b { "true" } else { "false" }); }
}

// Summary builder: a push that would pass 1e6 bytes (the domain of `cut`) is dropped (out of the judged range).
const SUMMARY_CAP: usize = 1_000_000;

fn spush(s: &mut String, t: &str) {
    if s.len() + t.len() <= SUMMARY_CAP { s.push_str(t); }
}

// firstLine(t, max) pushed to a summary; a `t` past the domain of `first_line` (1e6 bytes) pushes nothing.
fn push_first(s: &mut String, t: &str, max: usize) {
    if t.len() <= SUMMARY_CAP { spush(s, &first_line(t, max)); }
}

// ---------------------------------------------------------------- isWireText / putI18n

// Number.isFinite on the host's `String(n)` text.
fn finite(t: &str) -> bool {
    t != "NaN" && t != "Infinity" && t != "-Infinity"
}

// isWireText after the host's typeof reads: a non-empty key of at most 200 UTF-16 units, every arg a string or a finite number.
fn is_wire_text(w: &WireText) -> bool {
    if w.key.is_empty() || units(&w.key) > 200 { return false; }
    if !w.has_args { return true; }
    w.args.iter().all(|a| match &a.value {
        ArgVal::Str(_) => true,
        ArgVal::Num(t) => finite(t),
        ArgVal::Other => false,
    })
}

fn push_arg(out: &mut String, a: &WireArg) {
    text_val(out, &a.name);
    lit(out, ":");
    match &a.value {
        ArgVal::Str(t) => text_val(out, t),
        ArgVal::Num(t) => lit(out, t),
        ArgVal::Other => {}
    }
}

// putI18n(target, outKey, source, field) without scrubbing: `key` is `,"<outKey>I18n":`.
fn put_i18n(out: &mut String, key: &str, v: &Option<WireText>) {
    let Some(w) = v else { return };
    if !is_wire_text(w) { return; }
    lit(out, key);
    lit(out, "{\"key\":");
    text_val(out, &w.key);
    if w.has_args {
        lit(out, ",\"args\":{");
        for (i, a) in w.args.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            push_arg(out, a);
        }
        lit(out, "}");
    }
    lit(out, "}");
}

// ---------------------------------------------------------------- attachmentOf

fn push_mode(out: &mut String, m: AttMode) {
    lit(out, match m { AttMode::Reference => "reference", AttMode::Copy => "copy" });
}

fn push_scene_kind(out: &mut String, k: SceneKind) {
    lit(out, match k {
        SceneKind::Start => "start", SceneKind::Change => "change", SceneKind::Interval => "interval", SceneKind::End => "end",
    });
}

fn push_scene(out: &mut String, v: &Option<Scene>) {
    let Some(sc) = v else { return };
    lit(out, ",\"scene\":{\"clipId\":");
    text_val(out, &sc.clip_id);
    lit(out, ",\"ms\":");
    int_val(out, sc.ms);
    lit(out, ",\"kind\":\"");
    push_scene_kind(out, sc.kind);
    lit(out, "\",\"durationMs\":");
    int_val(out, sc.duration_ms);
    lit(out, "}");
}

fn push_attachment(out: &mut String, a: &Attachment) {
    lit(out, "{\"id\":");
    text_val(out, &a.id);
    lit(out, ",\"name\":");
    text_val(out, &a.name);
    lit(out, ",\"path\":");
    text_val(out, &a.path);
    lit(out, ",\"size\":");
    int_val(out, a.size);
    lit(out, ",\"mode\":\"");
    push_mode(out, a.mode);
    lit(out, "\",\"createdAt\":");
    text_val(out, &a.created_at);
    push_scene(out, &a.scene);
    put_int(out, ",\"durationMs\":", a.duration_ms);
    lit(out, "}");
}

// ---------------------------------------------------------------- queueOf

// TASK_WAIT_WORD and the other words of waitKindOf.
fn push_wait_word(s: &mut String, k: WaitKind) {
    spush(s, match k {
        WaitKind::Prep => "준비 대기",
        WaitKind::Children | WaitKind::EngineUpdate | WaitKind::Admin => "작업 대기",
        WaitKind::Folder => "폴더 대기",
    });
}

fn push_kind_name(out: &mut String, k: WaitKind) {
    lit(out, match k {
        WaitKind::Folder => "folder", WaitKind::Prep => "prep", WaitKind::Admin => "admin",
        WaitKind::EngineUpdate => "engine-update", WaitKind::Children => "children",
    });
}

fn push_qstate(out: &mut String, st: QState) {
    lit(out, match st { QState::Pending => "pending", QState::Held => "held", QState::Waiting => "waiting" });
}

// waitKindOf(waitingFor).kind; `admin` counts when it is a non-empty text.
fn kind_of(w: &WaitingFor) -> WaitKind {
    let admin = matches!(&w.admin, Some(a) if !a.is_empty());
    wait_kind(w.prep, w.children, w.engine_update, admin)
}

// firstLine(stuck || title, 60).
fn push_wait_line(s: &mut String, stuck: &Option<String>, title: &str) {
    match stuck {
        Some(t) if !t.is_empty() => push_first(s, t, 60),
        _ => push_first(s, title, 60),
    }
}

// (wait?.word ?? '폴더 대기') + (waitingFor ? ': ' + firstLine(stuck || title, 60) : '').
fn push_wait_text(s: &mut String, v: &Option<WaitingFor>) {
    let Some(w) = v else { return spush(s, "폴더 대기") };
    push_wait_word(s, kind_of(w));
    spush(s, ": ");
    push_wait_line(s, &w.stuck, &w.title);
}

// The `summary` template of queueOf before its cut.
fn queue_summary(item: &Queued) -> String {
    let mut s = String::new();
    let delivery = item.has_delivery && !item.delivery.is_empty();
    if delivery {
        spush(&mut s, "위임 결과 전달 ");
        if s.len() + 20 <= SUMMARY_CAP { let _ = write!(s, "{}", item.delivery.len()); }
        spush(&mut s, "개");
    } else {
        spush(&mut s, "대기 요청: ");
        let before = s.len();
        push_first(&mut s, &item.text, 150);
        if s.len() == before { spush(&mut s, "(글 없음)"); }
    }
    match item.state {
        QState::Held => {
            spush(&mut s, " · 멈춤");
            if let Some(h) = &item.held_reason {
                if !h.is_empty() {
                    spush(&mut s, ": ");
                    push_first(&mut s, h, 60);
                }
            }
        }
        QState::Waiting => {
            if !delivery {
                spush(&mut s, " · ");
                push_wait_text(&mut s, &item.waiting_for);
            }
        }
        QState::Pending => {}
    }
    s
}

// waitingFor.id: admin || sessionId when that is not empty.
fn push_wait_id(out: &mut String, w: &WaitingFor) {
    let id = match &w.admin { Some(a) if !a.is_empty() => a, _ => &w.session_id };
    if !id.is_empty() {
        lit(out, ",\"id\":");
        text_val(out, id);
    }
}

// The keys a waiting item with a waitingFor adds.
fn push_wait(out: &mut String, v: &Option<WaitingFor>) {
    let Some(w) = v else { return };
    let kind = kind_of(w);
    lit(out, ",\"waitKind\":\"");
    push_kind_name(out, kind);
    lit(out, "\",\"waitingFor\":{\"kind\":\"");
    push_kind_name(out, kind);
    lit(out, "\"");
    push_wait_id(out, w);
    lit(out, "},\"waitTitle\":");
    text_val(out, &w.title);
    put_i18n(out, ",\"waitTitleI18n\":", &w.title_i18n);
    put(out, ",\"waitStuck\":", &w.stuck);
    put_i18n(out, ",\"waitStuckI18n\":", &w.stuck_i18n);
}

fn push_queue(out: &mut String, item: &Queued) {
    lit(out, "{\"id\":");
    text_val(out, &item.id);
    lit(out, ",\"text\":");
    text_val(out, &item.text);
    lit(out, ",\"createdAt\":");
    text_val(out, &item.created_at);
    lit(out, ",\"state\":\"");
    push_qstate(out, item.state);
    lit(out, "\",\"summary\":");
    let summary = cut(&queue_summary(item), 200);
    text_val(out, &summary);
    if !item.attachments.is_empty() {
        lit(out, ",\"attachments\":[");
        for (i, a) in item.attachments.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            push_attachment(out, a);
        }
        lit(out, "]");
    }
    put(out, ",\"heldReason\":", &item.held_reason);
    put_i18n(out, ",\"heldReasonI18n\":", &item.held_reason_i18n);
    if item.has_delivery {
        lit(out, ",\"delivery\":[");
        for (i, d) in item.delivery.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            text_val(out, d);
        }
        lit(out, "]");
    }
    put(out, ",\"continuation\":", &item.continuation);
    if let QState::Waiting = item.state { push_wait(out, &item.waiting_for); }
    lit(out, "}");
}

// ---------------------------------------------------------------- compactionOf

fn push_run_status(out: &mut String, st: &RunStatus) {
    match st {
        RunStatus::Running => lit(out, "\"running\""),
        RunStatus::Completed => lit(out, "\"completed\""),
        RunStatus::Failed => lit(out, "\"failed\""),
        RunStatus::Interrupted => lit(out, "\"interrupted\""),
        RunStatus::Unknown => lit(out, "\"unknown\""),
        RunStatus::Timeout => lit(out, "\"timeout\""),
        RunStatus::Stopped => lit(out, "\"stopped\""),
        RunStatus::Other(raw) => text_val(out, raw),
    }
}

// RUN_STATUS[status] ?? status.
fn push_status_label(s: &mut String, st: &RunStatus) {
    spush(s, match st {
        RunStatus::Running => "도는 중", RunStatus::Completed => "끝남", RunStatus::Failed => "실패",
        RunStatus::Interrupted => "중단됨", RunStatus::Unknown => "결과 불명", RunStatus::Timeout => "시간 초과",
        RunStatus::Stopped => "멈춤", RunStatus::Other(raw) => raw,
    });
}

fn push_doc_source(out: &mut String, src: DocSource) {
    lit(out, match src { DocSource::Attachment => "attachment", DocSource::Result => "result", DocSource::Project => "project" });
}

// restart ? '여기서 새로 시작' : kind === 'summary' ? '넘길 요약' : 'context 압축'.
fn push_what(s: &mut String, r: &Option<Restart>, k: Option<CKind>) {
    if r.is_some() { spush(s, "여기서 새로 시작"); }
    else if k.is_some() { spush(s, "넘길 요약"); }
    else { spush(s, "context 압축"); }
}

// The `summary` template of compactionOf before its cut.
fn compaction_summary(item: &Compaction) -> String {
    let mut s = String::new();
    push_what(&mut s, &item.restart, item.kind);
    spush(&mut s, " · ");
    push_status_label(&mut s, &item.status);
    if let Some(e) = &item.error {
        if !e.is_empty() {
            spush(&mut s, " · ");
            push_first(&mut s, e, 80);
        }
    }
    s
}

fn push_doc(out: &mut String, d: &Doc) {
    lit(out, "{\"name\":");
    text_val(out, &d.name);
    lit(out, ",\"path\":");
    text_val(out, &d.path);
    lit(out, ",\"source\":\"");
    push_doc_source(out, d.source);
    lit(out, "\"");
    if let Some(m) = d.mode {
        lit(out, ",\"mode\":\"");
        push_mode(out, m);
        lit(out, "\"");
    }
    lit(out, "}");
}

fn push_restart(out: &mut String, v: &Option<Restart>) {
    let Some(r) = v else { return };
    lit(out, ",\"restart\":{\"documents\":[");
    for (i, d) in r.documents.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_doc(out, d);
    }
    lit(out, "]");
    put_bool(out, ",\"auto\":", r.auto);
    put(out, ",\"reason\":", &r.reason);
    if r.new_work { lit(out, ",\"newWork\":true"); }
    lit(out, "}");
}

fn push_compaction(out: &mut String, item: &Compaction) {
    lit(out, "{\"id\":");
    text_val(out, &item.id);
    lit(out, ",\"engine\":");
    text_val(out, &item.engine);
    lit(out, ",\"model\":");
    text_val(out, &item.model);
    lit(out, ",\"status\":");
    push_run_status(out, &item.status);
    lit(out, ",\"createdAt\":");
    text_val(out, &item.created_at);
    lit(out, ",\"summary\":");
    let summary = cut(&compaction_summary(item), 200);
    text_val(out, &summary);
    if item.trigger.is_some() { lit(out, ",\"trigger\":\"auto\""); }
    if item.kind.is_some() { lit(out, ",\"kind\":\"summary\""); }
    match item.source {
        Some(CSource::Thread) => lit(out, ",\"source\":\"thread\""),
        Some(CSource::Record) => lit(out, ",\"source\":\"record\""),
        None => {}
    }
    put(out, ",\"completedAt\":", &item.completed_at);
    put_int(out, ",\"preTokens\":", item.pre_tokens);
    put_int(out, ",\"postTokens\":", item.post_tokens);
    put_bool(out, ",\"hasSummary\":", item.has_summary);
    put_int(out, ",\"summaryChars\":", item.summary_chars);
    put(out, ",\"error\":", &item.error);
    put(out, ",\"afterTurnId\":", &item.after_turn_id);
    put_int(out, ",\"durationMs\":", item.duration_ms);
    put_i18n(out, ",\"errorI18n\":", &item.error_i18n);
    push_restart(out, &item.restart);
    lit(out, "}");
}

// ---------------------------------------------------------------- relocationOf

fn push_relocation(out: &mut String, item: &Relocation) {
    lit(out, "{\"id\":");
    text_val(out, &item.id);
    lit(out, ",\"from\":");
    text_val(out, &item.from);
    lit(out, ",\"to\":");
    text_val(out, &item.to);
    lit(out, ",\"at\":");
    text_val(out, &item.at);
    put(out, ",\"afterTurnId\":", &item.after_turn_id);
    put(out, ",\"deliveredTurnId\":", &item.delivered_turn_id);
    lit(out, "}");
}

// ---- copied from bench/l3/phonemore ----

pub struct Sync { pub owner: String, pub owner_name: String, pub origin_project_path: Option<String> }

pub struct Canceled { pub id: String, pub at: String, pub title: String, pub files: usize, pub fresh_thread: bool, pub steer: bool }

#[derive(Clone, Copy)]
pub enum BState { Open, Halted, Closed }

#[derive(Clone, Copy)]
pub enum Counter { Time, Delegations, Commands, Reviews, Checks }

pub struct Limits { pub time_minutes: usize, pub delegations: usize, pub commands: usize, pub reviews: usize, pub checks: usize }

pub struct Used { pub active_ms: usize, pub delegations: usize, pub commands: usize, pub reviews: usize, pub checks: usize, pub tools: usize, pub failures: usize, pub retries: usize }

pub struct Halt { pub reason: Counter, pub at: String }

pub struct Auto { pub count: usize, pub stopped: bool }

pub struct Budget {
    pub id: String, pub opened_at: String, pub state: BState, pub limits: Limits, pub used: Used, pub unlimited: bool,
    pub active_since: Option<String>, pub halt: Option<Halt>, pub auto_continue: Option<Auto>,
}

#[derive(Clone, Copy)]
pub enum PartKind { Time, Delegations, Commands, Reviews, Checks, Tools, Failures, Retries }

// syncViewOf (136-143): the host keeps `if (!sync) return undefined` and passes `foreign = syncForeign !== undefined`.
fn push_sync(o: &mut String, sync: &Sync, foreign: bool) {
    lit(o, "{\"foreign\":");
    bool_val(o, foreign);
    lit(o, ",\"owner\":");
    text_val(o, &sync.owner);
    lit(o, ",\"ownerName\":");
    text_val(o, &sync.owner_name);
    put(o, ",\"originProjectPath\":", &sync.origin_project_path);
    lit(o, "}");
}

// lastCanceledOf (146-151)
fn push_canceled(o: &mut String, item: &Canceled) {
    lit(o, "{\"id\":");
    text_val(o, &item.id);
    lit(o, ",\"at\":");
    text_val(o, &item.at);
    lit(o, ",\"title\":");
    text_val(o, &item.title);
    lit(o, ",\"files\":");
    uint_val(o, item.files);
    if item.fresh_thread { lit(o, ",\"freshThread\":true"); }
    if item.steer { lit(o, ",\"steer\":true"); }
    lit(o, "}");
}

// ---- budget-display.ts budgetShownMinutes (19-23) over the ISO parser of bench/l3/isotime (README KD-1: `Date.parse` -> `iso_parse`)
const DAY_MS: i64 = 86_400_000;

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn digits(b: &[u8], at: usize, n: usize) -> Option<i64> {
    let mut v = 0;
    for &c in &b[at..at + n] {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as i64;
    }
    Some(v)
}

fn iso_parse(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let n = b.len();
    if ![10, 20, 24, 25, 29].contains(&n) || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, d) = (digits(b, 0, 4)?, digits(b, 5, 2)?, digits(b, 8, 2)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = days_from_civil(y, m, d) * DAY_MS;
    if n == 10 {
        return Some(day);
    }
    if b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (h, mi, s) = (digits(b, 11, 2)?, digits(b, 14, 2)?, digits(b, 17, 2)?);
    if h > 24 || mi > 59 || s > 59 {
        return None;
    }
    let mut zone = 19;
    let mut f = 0;
    if n == 24 || n == 29 {
        if b[19] != b'.' {
            return None;
        }
        f = digits(b, 20, 3)?;
        zone = 23;
    }
    if h == 24 && (mi | s | f) != 0 {
        return None;
    }
    let off = if n == 20 || n == 24 {
        if b[zone] != b'Z' {
            return None;
        }
        0
    } else {
        let sign = match b[zone] { b'+' => 1, b'-' => -1, _ => return None };
        if b[zone + 3] != b':' {
            return None;
        }
        let (oh, om) = (digits(b, zone + 1, 2)?, digits(b, zone + 4, 2)?);
        if oh > 23 || om > 59 {
            return None;
        }
        sign * (oh * 3_600_000 + om * 60_000)
    };
    Some(day + h * 3_600_000 + mi * 60_000 + s * 1000 + f - off)
}

fn budget_shown_minutes(active_ms: usize, active_since: &Option<String>, now: i64) -> usize {
    let running = active_since.as_deref().and_then(iso_parse).map_or(0, |at| (now - at).max(0));
    ((active_ms as i64 + running) / 60_000) as usize
}

fn push_part_kind(out: &mut String, k: PartKind) {
    lit(out, match k {
        PartKind::Time => "time", PartKind::Delegations => "delegations", PartKind::Commands => "commands", PartKind::Reviews => "reviews",
        PartKind::Checks => "checks", PartKind::Tools => "tools", PartKind::Failures => "failures", PartKind::Retries => "retries",
    });
}

// One `{kind, used[, limit]}` part (`limit` only when not undefined).
fn push_part(o: &mut String, first: bool, kind: PartKind, used: usize, limit: Option<usize>) {
    if !first { lit(o, ","); }
    lit(o, "{\"kind\":\"");
    push_part_kind(o, kind);
    lit(o, "\",\"used\":");
    uint_val(o, used);
    if let Some(n) = limit { lit(o, ",\"limit\":"); uint_val(o, n); }
    lit(o, "}");
}

fn limit_of(unlimited: bool, n: usize) -> Option<usize> {
    if unlimited { return None; }
    Some(n)
}

fn push_counter(out: &mut String, c: Counter) {
    lit(out, match c {
        Counter::Time => "time", Counter::Delegations => "delegations", Counter::Commands => "commands", Counter::Reviews => "reviews", Counter::Checks => "checks",
    });
}

fn push_bstate(out: &mut String, s: BState) {
    lit(out, match s { BState::Open => "open", BState::Halted => "halted", BState::Closed => "closed" });
}

// budgetDisplayParts(budget, full = halted, now).parts as the `parts` array: budget-display.ts 30-50.
fn push_parts(o: &mut String, b: &Budget, full: bool, now: i64) {
    lit(o, ",\"parts\":[");
    push_part(o, true, PartKind::Time, budget_shown_minutes(b.used.active_ms, &b.active_since, now), limit_of(b.unlimited, b.limits.time_minutes));
    push_part(o, false, PartKind::Delegations, b.used.delegations, limit_of(b.unlimited, b.limits.delegations));
    push_part(o, false, PartKind::Commands, b.used.commands, limit_of(b.unlimited, b.limits.commands));
    push_part(o, false, PartKind::Reviews, b.used.reviews, limit_of(b.unlimited, b.limits.reviews));
    push_part(o, false, PartKind::Checks, b.used.checks, limit_of(b.unlimited, b.limits.checks));
    if full { push_part(o, false, PartKind::Tools, b.used.tools, None); }
    if b.used.failures > 0 { push_part(o, false, PartKind::Failures, b.used.failures, None); }
    if full && b.used.retries > 0 { push_part(o, false, PartKind::Retries, b.used.retries, None); }
    lit(o, "]");
}

// budgetViewOf (157-169): a closed budget is `None` (the TS returns undefined).
fn push_budget(o: &mut String, b: &Budget, now: i64) {
    lit(o, "{\"id\":");
    text_val(o, &b.id);
    lit(o, ",\"openedAt\":");
    text_val(o, &b.opened_at);
    lit(o, ",\"state\":\"");
    push_bstate(o, b.state);
    lit(o, "\",\"limits\":{\"timeMinutes\":");
    uint_val(o, b.limits.time_minutes);
    lit(o, ",\"delegations\":");
    uint_val(o, b.limits.delegations);
    lit(o, ",\"commands\":");
    uint_val(o, b.limits.commands);
    lit(o, ",\"reviews\":");
    uint_val(o, b.limits.reviews);
    lit(o, ",\"checks\":");
    uint_val(o, b.limits.checks);
    lit(o, "},\"used\":{\"activeMs\":");
    uint_val(o, b.used.active_ms);
    lit(o, ",\"delegations\":");
    uint_val(o, b.used.delegations);
    lit(o, ",\"commands\":");
    uint_val(o, b.used.commands);
    lit(o, ",\"reviews\":");
    uint_val(o, b.used.reviews);
    lit(o, ",\"checks\":");
    uint_val(o, b.used.checks);
    lit(o, ",\"tools\":");
    uint_val(o, b.used.tools);
    lit(o, ",\"failures\":");
    uint_val(o, b.used.failures);
    lit(o, ",\"retries\":");
    uint_val(o, b.used.retries);
    lit(o, "}");
    if b.unlimited { lit(o, ",\"unlimited\":true"); }
    put(o, ",\"activeSince\":", &b.active_since);
    if let Some(h) = &b.halt {
        lit(o, ",\"halt\":{\"reason\":\"");
        push_counter(o, h.reason);
        lit(o, "\",\"at\":");
        text_val(o, &h.at);
        lit(o, "}");
    }
    if let Some(a) = &b.auto_continue {
        lit(o, ",\"autoContinue\":{\"count\":");
        uint_val(o, a.count);
        if a.stopped { lit(o, ",\"stopped\":true"); }
        lit(o, "}");
    }
    push_parts(o, b, matches!(b.state, BState::Halted), now);
    lit(o, "}");
}

// ---- copied from bench/l3/phonesteer ----

#[derive(Clone, Copy)]
pub enum RKind { Rewind, Undo, Apply }

#[derive(Clone, Copy)]
pub enum RStage { Planned, Writing, Done, Failed, Interrupted }

#[derive(Clone, Copy)]
pub enum Resolved { Undone, Redone }

pub struct RestoreMark {
    pub id: String, pub kind: RKind, pub target_turn_id: Option<String>, pub stage: RStage, pub wrote: usize,
    pub trashed: usize, pub skipped: usize, pub unknown: Option<usize>, pub at: String, pub resolved: Option<Resolved>,
}

// `missing?: true` / `worktree?: true`: false is absent.
pub struct FolderStatus { pub missing: bool, pub branch: Option<String>, pub commit: Option<String>, pub worktree: bool }

// ---------------------------------------------------------------- copied from phonetext (LMAP-TN)

fn put_uint(out: &mut String, key: &str, v: Option<usize>) {
    if let Some(n) = v { lit(out, key); uint_val(out, n); }
}

fn push_rkind(out: &mut String, k: RKind) {
    lit(out, match k { RKind::Rewind => "rewind", RKind::Undo => "undo", RKind::Apply => "apply" });
}

fn push_rstage(out: &mut String, s: RStage) {
    lit(out, match s {
        RStage::Planned => "planned", RStage::Writing => "writing", RStage::Done => "done", RStage::Failed => "failed",
        RStage::Interrupted => "interrupted",
    });
}

fn push_resolved(out: &mut String, r: Resolved) {
    lit(out, match r { Resolved::Undone => "undone", Resolved::Redone => "redone" });
}

// ---------------------------------------------------------------- steerOf

fn push_restore(out: &mut String, mark: &RestoreMark) {
    lit(out, "{\"opId\":");
    text_val(out, &mark.id);
    lit(out, ",\"kind\":\"");
    push_rkind(out, mark.kind);
    lit(out, "\",\"stage\":\"");
    push_rstage(out, mark.stage);
    lit(out, "\",\"wrote\":");
    uint_val(out, mark.wrote);
    lit(out, ",\"trashed\":");
    uint_val(out, mark.trashed);
    lit(out, ",\"skipped\":");
    uint_val(out, mark.skipped);
    lit(out, ",\"at\":");
    text_val(out, &mark.at);
    put(out, ",\"turnId\":", &mark.target_turn_id);
    put_uint(out, ",\"unknown\":", mark.unknown);
    if let Some(r) = mark.resolved {
        lit(out, ",\"resolved\":\"");
        push_resolved(out, r);
        lit(out, "\"");
    }
    lit(out, "}");
}

// ---------------------------------------------------------------- folderStatusOf

fn push_folder(out: &mut String, st: &FolderStatus) {
    lit(out, "{");
    let start = out.len();
    if st.missing { lit(out, "\"missing\":true"); }
    put_next(out, "\"branch\":", &st.branch, start);
    put_next(out, "\"commit\":", &st.commit, start);
    if st.worktree {
        if out.len() > start { lit(out, ","); }
        lit(out, "\"worktree\":true");
    }
    lit(out, "}");
}

// ---- copied from bench/l3/turnside ----

/// SettingValue = string | boolean.
pub enum SVal { Text(String), Flag(bool) }

#[derive(Clone, Copy, PartialEq)]
pub enum Apply { Request, Open }

pub enum Risk { Normal, Caution }

pub enum IState { Pending, Applied, Failed, Declined, Reverted, Stale }

pub enum Needs { RecoveryOrder }

pub enum Problem { Changed, Rejected, Mismatch, Target, Unavailable }

/// The settings catalog entry the host looked up (None for an unknown id).
pub struct Def { pub apply: Apply, pub page: String, pub row: Option<String> }

pub struct Target { pub session_id: Option<String>, pub project_id: Option<String> }

pub struct Item {
    pub id: String, pub def: Option<Def>, pub target: Option<Target>, pub from: Option<SVal>, pub to: Option<SVal>, pub risk: Risk, pub reason: String,
    pub state: IState, pub actual: Option<SVal>, pub needs: Option<Needs>, pub problem: Option<Problem>, pub detail: Option<String>, pub at: Option<String>,
}

pub struct Proposal {
    pub id: String, pub turn_id: String, pub created_at: String, pub items: Vec<Item>, pub note: Option<String>, pub topic: Option<String>,
    pub reverted_at: Option<String>,
}

/// PATH_START lookbehind: start of text or one of white space, " ' ( : = [ , right before p.
fn behind_ok(t: &[u8], p: usize) -> bool {
    p == 0 || matches!(t[p - 1], b'"' | b'\'' | b'(' | b':' | b'=' | b'[' | b',') || space_before(t, 0, p) > 0
}

/// [A-Za-z][A-Za-z0-9+.-]*:// starting at p.
fn scheme_at(t: &[u8], p: usize) -> bool {
    if !t[p].is_ascii_alphabetic() { return false; }
    let mut j = p + 1;
    while j < t.len() && (t[j].is_ascii_alphanumeric() || matches!(t[j], b'+' | b'.' | b'-')) { j += 1; }
    j + 2 < t.len() && &t[j..j + 3] == b"://"
}

/// One of: scheme://, X:/ or X:\, two backslashes, ~/, or / followed by a non-space.
fn path_at(t: &[u8], p: usize) -> bool {
    let c = t[p];
    if c.is_ascii_alphabetic() {
        return scheme_at(t, p) || (p + 2 < t.len() && t[p + 1] == b':' && matches!(t[p + 2], b'/' | b'\\'));
    }
    match c {
        b'\\' => p + 1 < t.len() && t[p + 1] == b'\\',
        b'~' => p + 1 < t.len() && t[p + 1] == b'/',
        b'/' => p + 1 < t.len() && space_at(t, p + 1) == 0,
        _ => false,
    }
}

fn find_start(t: &str) -> Option<usize> {
    let b = t.as_bytes();
    (0..b.len()).find(|&p| behind_ok(b, p) && path_at(b, p))
}

/// Index of the closing char for a path that starts at p inside ( ) with nesting, or inside matching quotes.
fn close_end(t: &str, p: usize, q: u8) -> Option<usize> {
    let mut depth = 0usize;
    for (i, &c) in t.as_bytes().iter().enumerate().skip(p) {
        if q == b')' {
            if c == b'(' { depth += 1; }
            else if c == b')' {
                if depth == 0 { return Some(i); }
                depth -= 1;
            }
        } else if c == q { return Some(i); }
    }
    None
}

/// head = text before p with trailing white space and " ' ( : = [ , removed.
fn head_end(t: &[u8], p: usize) -> usize {
    let mut e = p;
    while e > 0 {
        let sb = space_before(t, 0, e);
        if sb > 0 { e -= sb; }
        else if matches!(t[e - 1], b'"' | b'\'' | b'(' | b':' | b'=' | b'[' | b',') { e -= 1; }
        else { return e; }
    }
    e
}

/// scrub: cut paths and addresses out of free text (at most 20 passes).
fn scrub(text: &str) -> String {
    let mut out = text.to_string();
    for _ in 0..20 {
        let Some(p) = find_start(&out) else { return out };
        let q = match p.checked_sub(1).map(|i| out.as_bytes()[i]) {
            Some(b'(') => Some(b')'),
            Some(b @ (b'"' | b'\'')) => Some(b),
            _ => None,
        };
        if let Some(end) = q.and_then(|q| close_end(&out, p, q)) {
            out = format!("{}경로는 그 컴퓨터에서 확인{}", &out[..p], &out[end..]);
            continue;
        }
        let h = head_end(out.as_bytes(), p);
        let sep = if h > 0 { " " } else { "" };
        return format!("{}{sep}(경로·주소는 그 컴퓨터에서 확인해 줘)", &out[..h]);
    }
    out
}

const SCRUB_CAP: usize = 1_000_000;

fn scrubbed_val(out: &mut String, t: &str) {
    if t.len() <= SCRUB_CAP { text_val(out, &scrub(t)); } else { lit(out, "\"\""); }
}

fn put_flag(out: &mut String, key: &str, b: bool) {
    lit(out, key);
    lit(out, if b { "true" } else { "false" });
}

// An enum member written as its Lair name.
fn name_val(out: &mut String, name: &str) {
    lit(out, "\"");
    lit(out, name);
    lit(out, "\"");
}

// A SettingValue: a JSON string or a boolean.
fn put_sval(out: &mut String, key: &str, v: &Option<SVal>) {
    match v {
        Some(SVal::Text(t)) => { lit(out, key); text_val(out, t); }
        Some(SVal::Flag(b)) => put_flag(out, key, *b),
        None => {}
    }
}

fn push_item(out: &mut String, it: &Item) {
    lit(out, "{\"id\":");
    text_val(out, &it.id);
    lit(out, ",\"risk\":");
    name_val(out, match it.risk { Risk::Normal => "normal", Risk::Caution => "caution" });
    lit(out, ",\"reason\":");
    text_val(out, &it.reason);
    lit(out, ",\"state\":");
    name_val(out, match it.state {
        IState::Pending => "pending", IState::Applied => "applied", IState::Failed => "failed", IState::Declined => "declined",
        IState::Reverted => "reverted", IState::Stale => "stale",
    });
    lit(out, ",\"apply\":");
    match &it.def {
        Some(d) => name_val(out, match d.apply { Apply::Request => "request", Apply::Open => "open" }),
        None => name_val(out, "open"),
    }
    if let Some(d) = &it.def {
        if d.apply == Apply::Open {
            lit(out, ",\"open\":{\"page\":");
            text_val(out, &d.page);
            if let Some(r) = &d.row {
                if !r.is_empty() {
                    lit(out, ",\"row\":");
                    text_val(out, r);
                }
            }
            lit(out, "}");
        }
    }
    if let Some(t) = &it.target {
        lit(out, ",\"target\":{");
        let mut first = true;
        if let Some(s) = &t.session_id {
            lit(out, "\"sessionId\":");
            text_val(out, s);
            first = false;
        }
        if let Some(p) = &t.project_id {
            if !first { lit(out, ","); }
            lit(out, "\"projectId\":");
            text_val(out, p);
        }
        lit(out, "}");
    }
    put_sval(out, ",\"from\":", &it.from);
    put_sval(out, ",\"to\":", &it.to);
    put_sval(out, ",\"actual\":", &it.actual);
    if let Some(Needs::RecoveryOrder) = &it.needs { lit(out, ",\"needs\":\"recovery-order\""); }
    if let Some(p) = &it.problem {
        lit(out, ",\"problem\":");
        name_val(out, match p {
            Problem::Changed => "changed", Problem::Rejected => "rejected", Problem::Mismatch => "mismatch", Problem::Target => "target",
            Problem::Unavailable => "unavailable",
        });
    }
    put(out, ",\"at\":", &it.at);
    if let Some(d) = &it.detail {
        if !d.is_empty() {
            lit(out, ",\"detail\":");
            scrubbed_val(out, d);
        }
    }
    lit(out, "}");
}

fn push_items(out: &mut String, items: &[Item]) {
    lit(out, "[");
    for (i, it) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_item(out, it);
    }
    lit(out, "]");
}

fn push_proposal(o: &mut String, p: &Proposal) {
    lit(o, "{\"id\":");
    text_val(o, &p.id);
    lit(o, ",\"turnId\":");
    text_val(o, &p.turn_id);
    lit(o, ",\"createdAt\":");
    text_val(o, &p.created_at);
    lit(o, ",\"items\":");
    push_items(o, &p.items);
    put(o, ",\"note\":", &p.note);
    put(o, ",\"topic\":", &p.topic);
    put(o, ",\"revertedAt\":", &p.reverted_at);
    lit(o, "}");
}

// ---- copied from bench/l3/cardver ----

// An array of strings: `[` `"a","b"` `]`.
fn push_strings(out: &mut String, items: &[String]) {
    lit(out, "[");
    for (i, t) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        text_val(out, t);
    }
    lit(out, "]");
}

#[derive(Clone, Copy)]
pub enum VStatus { Planned, Done, Skipped }

#[derive(Clone, Copy)]
pub enum CState { Working, Done, WaitingUser, Blocked }

pub struct Targets { pub confirmed: usize, pub candidate: usize, pub unknown: usize, pub note: Option<String> }

pub struct Verify { pub label: String, pub status: VStatus }

// ---- enum names ----
fn push_vstatus(out: &mut String, v: VStatus) {
    lit(out, match v {
        VStatus::Planned => "\"planned\"",
        VStatus::Done => "\"done\"",
        VStatus::Skipped => "\"skipped\"",
    });
}

fn push_cstate(out: &mut String, v: CState) {
    lit(out, match v {
        CState::Working => "\"working\"",
        CState::Done => "\"done\"",
        CState::WaitingUser => "\"waiting-user\"",
        CState::Blocked => "\"blocked\"",
    });
}

// ---- workCardOf ----
// pending: targets.unknown + the verify rows still planned (a count past 2^53 is out of the judged range and counts 0).
fn pending_of(targets: &Option<Targets>, verify: &[Verify]) -> usize {
    let mut n = 0;
    if let Some(t) = targets {
        if t.unknown <= 9007199254740991 { n = t.unknown; }
    }
    n + verify.iter().filter(|v| matches!(v.status, VStatus::Planned)).count()
}

// pickSet(card.targets, ['confirmed', 'candidate', 'unknown', 'note']).
fn push_targets(out: &mut String, t: &Targets) {
    lit(out, ",\"targets\":{\"confirmed\":");
    uint_val(out, t.confirmed);
    lit(out, ",\"candidate\":");
    uint_val(out, t.candidate);
    lit(out, ",\"unknown\":");
    uint_val(out, t.unknown);
    put(out, ",\"note\":", &t.note);
    lit(out, "}");
}

fn push_verify(out: &mut String, v: &[Verify]) {
    lit(out, ",\"verify\":[");
    for (i, x) in v.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        lit(out, "{\"label\":");
        text_val(out, &x.label);
        lit(out, ",\"status\":");
        push_vstatus(out, x.status);
        lit(out, "}");
    }
    lit(out, "]");
}

// workCardOf(card, halted, autoContinue): the JSON text of the work card the phone gets.
fn push_card(o: &mut String, v: &View) {
    lit(o, "{\"deliverable\":");
    text_val(o, &v.card_deliverable);
    lit(o, ",\"done\":");
    push_strings(o, &v.card_done);
    lit(o, ",\"updatedAt\":");
    text_val(o, &v.card_updated_at);
    lit(o, ",\"pending\":");
    uint_val(o, pending_of(&v.card_targets, &v.card_verify));
    if let Some(t) = &v.card_targets { push_targets(o, t); }
    if v.card_has_verify { push_verify(o, &v.card_verify); }
    if v.card_has_conflicts {
        lit(o, ",\"conflicts\":");
        push_strings(o, &v.card_conflicts);
    }
    if let Some(s) = v.card_state {
        lit(o, ",\"state\":");
        push_cstate(o, s);
    }
    if v.card_halted { lit(o, ",\"halted\":true"); }
    put(o, ",\"turnId\":", &v.card_by_turn);
    if let Some(a) = &v.card_auto {
        lit(o, ",\"autoContinue\":{\"count\":");
        uint_val(o, a.count);
        if a.stopped { lit(o, ",\"stopped\":true"); }
        lit(o, "}");
    }
    lit(o, "}");
}

// ---- copied from bench/l3/settopics ----

pub fn count() -> i64 { 6 }

pub fn review(topic: i64) -> bool { topic == 0 }

pub fn session_only(topic: i64) -> bool { topic == 5 }

pub fn topic_of_turn(turn_ids: &[String], topics: &[i64], turn_id: &str) -> i64 {
    let mut index = 0;
    while index < turn_ids.len() {
        if turn_ids[index] == turn_id {
            let mut end = index + 1;
            while end > 0 {
                let topic = topics[end - 1];
                if topic >= 0 { return topic; }
                end -= 1;
            }
            return -1;
        }
        index += 1;
    }
    -1
}

fn listed(topics: &[i64], topic: i64) -> bool {
    let mut i = 0;
    while i < topics.len() {
        if topics[i] == topic { return true; }
        i += 1;
    }
    false
}

// ---- copied from bench/l3/raiseverdict ----

// (kind === 'command' || kind === 'file-change') && executionApproval !== 'full' && !settingsAssistant && !runAs (l11-13)
pub fn raise_to_full_allowed(kind: &str, settings_assistant: bool, run_as: bool, execution_approval: &str) -> bool {
    (kind == "command" || kind == "file-change") && execution_approval != "full" && !settings_assistant && !run_as
}

// ---- constant used by the turnside copy above ----

const JS_TIME_MAX: i64 = 8_640_000_000_000_000;

// ---- viewOf (phone-shapes.ts 476-562) with delegationsOf's empty rule (469-474, the text comes from the host) and draftOf (596-598) ----
#[derive(Clone, Copy)]
pub enum RMode { Research, Plan, Execute }
#[derive(Clone, Copy)]
pub enum BranchKind { Rewind, Edit, Regenerate, Compare }
#[derive(Clone, Copy)]
pub enum TStatus { Running, WaitingApproval, Stopping, Completed, Failed, Interrupted, Unknown }
pub struct DraftIn { pub text: String, pub revision: usize }
pub struct Handoff { pub to: String, pub by: String, pub omitted: usize, pub covered: usize, pub source: CSource }
pub struct STerm {
    pub state: Option<TermState>, pub started: Option<bool>, pub state_at: Option<String>, pub last_prompt: Option<String>,
    pub done_at: Option<String>, pub launched_at: Option<String>,
}
pub struct Scope { pub delegations: usize, pub compactions: usize }
pub struct Branch { pub root_id: String, pub from_session_id: String, pub at_turn_id: String, pub kind: BranchKind, pub start_op: Option<String> }
pub struct Progress { pub id: String, pub tools: usize, pub last: Option<String>, pub at: String }
pub struct TurnLine { pub id: String, pub status: TStatus, pub attachments: usize, pub result_files: usize }
// assistant.topics
pub struct Stored { pub turn_id: String, pub show: bool }

// The same flat fields as the Pruv `View` (web, settings topics, work card).
pub struct View {
    pub row: Row, pub custom_title: Option<bool>, pub created_at: String, pub seen_at: Option<String>, pub lock_reason: Option<String>,
    pub relocatable: bool, pub steerable: bool, pub handoff: Option<Handoff>, pub draft: Option<DraftIn>, pub pending: Vec<Attachment>,
    pub excluded: Vec<Attachment>, pub approval_override: Option<Approval>, pub settings_assistant: bool, pub run_as: bool,
    pub speed: Option<String>, pub mcp_off: Vec<String>, pub sync: Option<Sync>, pub foreign: bool, pub last_canceled: Option<Canceled>,
    pub budget: Option<Budget>, pub now: i64, pub queue: Vec<Queued>, pub compactions: Vec<Compaction>,
    pub relocations: Vec<Relocation>, pub delegations_json: String, pub progress: Vec<Progress>, pub has_card: bool,
    pub card_halted: bool, pub card_auto: Option<Auto>, pub card_deliverable: String, pub card_done: Vec<String>,
    pub card_targets: Option<Targets>, pub card_has_verify: bool, pub card_verify: Vec<Verify>, pub card_has_conflicts: bool,
    pub card_conflicts: Vec<String>, pub card_state: Option<CState>, pub card_by_turn: Option<String>, pub card_updated_at: String,
    pub scope: Option<Scope>, pub terminal: Option<STerm>, pub usage_json: Option<String>, pub folder: Option<FolderStatus>,
    pub sources_off: bool, pub has_web: bool, pub web_off: bool, pub has_sites: bool, pub sites: Vec<String>, pub memory_off: bool,
    pub mode: Option<RMode>, pub restores: Vec<RestoreMark>, pub start_choice_json: Option<String>, pub branch: Option<Branch>,
    pub proposals: Vec<Proposal>, pub topic_turn_ids: Vec<String>, pub turn_topics: Vec<i64>, pub last_status: i64,
    pub from_session: bool, pub done_topics: Vec<i64>, pub stored: Option<Stored>, pub turns_json: Vec<String>,
    pub shown_ids: Vec<String>, pub session_turns: Vec<TurnLine>, pub older_ids: Vec<String>, pub older_files: bool,
}

fn push_attachments(o: &mut String, items: &[Attachment]) {
    lit(o, "[");
    for (i, a) in items.iter().enumerate() {
        if i > 0 { lit(o, ","); }
        push_attachment(o, a);
    }
    lit(o, "]");
}

fn push_handoff(o: &mut String, h: &Handoff) {
    lit(o, ",\"handoffPlan\":{\"to\":");
    text_val(o, &h.to);
    lit(o, ",\"by\":");
    text_val(o, &h.by);
    lit(o, ",\"omitted\":");
    uint_val(o, h.omitted);
    lit(o, ",\"covered\":");
    uint_val(o, h.covered);
    match h.source {
        CSource::Thread => lit(o, ",\"source\":\"thread\"}"),
        CSource::Record => lit(o, ",\"source\":\"record\"}"),
    }
}

// The head: row keys, session keys, draft, attachments, approval, speed and the take-over / cancel / budget views.
fn push_head(o: &mut String, v: &View, rev: &Rev) {
    push_row(o, &v.row, rev, false, &v.created_at);
    if let Some(b) = v.custom_title {
        lit(o, ",\"customTitle\":");
        bool_val(o, b);
    }
    if v.row.created_at.is_none() {
        lit(o, ",\"createdAt\":");
        text_val(o, &v.created_at);
    }
    put(o, ",\"seenAt\":", &v.seen_at);
    put(o, ",\"lockReason\":", &v.lock_reason);
    lit(o, ",\"relocatable\":");
    bool_val(o, v.relocatable);
    lit(o, ",\"steerable\":");
    bool_val(o, v.steerable);
    if let Some(h) = &v.handoff { push_handoff(o, h); }
    lit(o, ",\"draft\":{\"text\":");
    match &v.draft {
        Some(d) => {
            text_val(o, &d.text);
            lit(o, ",\"revision\":");
            uint_val(o, d.revision);
        }
        None => lit(o, "\"\",\"revision\":0"),
    }
    lit(o, "},\"pendingAttachments\":");
    push_attachments(o, &v.pending);
    if !v.excluded.is_empty() {
        lit(o, ",\"excludedScenes\":");
        push_attachments(o, &v.excluded);
    }
    match v.approval_override {
        Some(a) => {
            lit(o, ",\"approvalOverride\":\"");
            push_approval(o, a);
            lit(o, "\"");
        }
        None => lit(o, ",\"approvalOverride\":null"),
    }
    lit(o, ",\"approvalFixed\":");
    bool_val(o, !raise_to_full_allowed("command", v.settings_assistant, v.run_as, "ask"));
    put_or_null(o, ",\"speed\":", &v.speed);
    lit(o, ",\"mcpOff\":");
    push_strings(o, &v.mcp_off);
    if let Some(s) = &v.sync {
        lit(o, ",\"sync\":");
        push_sync(o, s, v.foreign);
    }
    if let Some(c) = &v.last_canceled {
        lit(o, ",\"lastCanceled\":");
        push_canceled(o, c);
    }
    if let Some(b) = &v.budget { push_budget_key(o, b, v.now); }
}

// budgetViewOf gives nothing for a closed budget; active_ms and now outside the judged range write nothing too.
fn push_budget_key(o: &mut String, b: &Budget, now: i64) {
    match b.state {
        BState::Closed => {}
        BState::Halted | BState::Open => {
            if b.used.active_ms <= 281474976710656 && -JS_TIME_MAX <= now && now <= JS_TIME_MAX {
                lit(o, ",\"budget\":");
                push_budget(o, b, now);
            }
        }
    }
}

// queue, compactions, relocations and the host's delegations text.
fn push_records(o: &mut String, v: &View) {
    lit(o, ",\"queue\":[");
    for (i, q) in v.queue.iter().enumerate() {
        if i > 0 { lit(o, ","); }
        push_queue(o, q);
    }
    lit(o, "],\"compactions\":[");
    for (i, c) in v.compactions.iter().enumerate() {
        if i > 0 { lit(o, ","); }
        push_compaction(o, c);
    }
    lit(o, "],\"relocations\":[");
    for (i, r) in v.relocations.iter().enumerate() {
        if i > 0 { lit(o, ","); }
        push_relocation(o, r);
    }
    lit(o, "],\"delegations\":");
    lit(o, &v.delegations_json);
}

fn seen_before(items: &[Progress], i: usize, id: &str) -> bool {
    for p in &items[..i] {
        if p.id == id { return true; }
    }
    false
}

fn last_same(items: &[Progress], i: usize, id: &str) -> usize {
    let mut found = i;
    for (j, p) in items.iter().enumerate().skip(i) {
        if p.id == id { found = j; }
    }
    found
}

fn push_progress_value(o: &mut String, p: &Progress) {
    lit(o, ":{\"tools\":");
    uint_val(o, p.tools);
    put(o, ",\"last\":", &p.last);
    lit(o, ",\"at\":");
    text_val(o, &p.at);
    lit(o, "}");
}

// delegationProgress: one key per id, at the place of its first row, with the value of its last row.
fn push_progress(o: &mut String, items: &[Progress]) {
    lit(o, ",\"delegationProgress\":{");
    for (i, p) in items.iter().enumerate() {
        if !seen_before(items, i, &p.id) {
            if i > 0 { lit(o, ","); }
            text_val(o, &p.id);
            let k = last_same(items, i, &p.id);
            push_progress_value(o, &items[k]);
        }
    }
    lit(o, "}");
}

// A member of an object that began at `start`: a comma unless it is the first one.
fn put_next(out: &mut String, key: &str, v: &Option<String>, start: usize) {
    if let Some(t) = v {
        if out.len() > start { lit(out, ","); }
        lit(out, key);
        text_val(out, t);
    }
}

fn push_sterm(o: &mut String, t: &STerm) {
    lit(o, ",\"terminal\":{");
    let start = o.len();
    if let Some(s) = t.state {
        lit(o, "\"state\":\"");
        push_term_state(o, s);
        lit(o, "\"");
    }
    if let Some(b) = t.started {
        if o.len() > start { lit(o, ","); }
        lit(o, "\"started\":");
        bool_val(o, b);
    }
    put_next(o, "\"stateAt\":", &t.state_at, start);
    put_next(o, "\"lastPrompt\":", &t.last_prompt, start);
    put_next(o, "\"doneAt\":", &t.done_at, start);
    put_next(o, "\"launchedAt\":", &t.launched_at, start);
    lit(o, "}");
}

fn push_web(o: &mut String, v: &View) {
    lit(o, ",\"web\":{");
    if v.web_off { lit(o, "\"off\":true"); }
    if v.has_sites {
        if v.web_off { lit(o, ","); }
        lit(o, "\"sites\":");
        push_strings(o, &v.sites);
    }
    lit(o, "}");
}

// delegationProgress, workCard, recordScope, terminal, usage, folderStatus and the document / web / memory settings.
fn push_state_keys(o: &mut String, v: &View, contract: usize) {
    if contract >= 2 && !v.progress.is_empty() { push_progress(o, &v.progress); }
    if v.has_card {
        lit(o, ",\"workCard\":");
        push_card(o, v);
    }
    if let Some(s) = &v.scope {
        lit(o, ",\"recordScope\":{\"delegations\":");
        uint_val(o, s.delegations);
        lit(o, ",\"compactions\":");
        uint_val(o, s.compactions);
        lit(o, "}");
    }
    if let Some(t) = &v.terminal { push_sterm(o, t); }
    if let Some(u) = &v.usage_json {
        lit(o, ",\"usage\":");
        lit(o, u);
    }
    if let Some(f) = &v.folder {
        lit(o, ",\"folderStatus\":");
        push_folder(o, f);
    }
    if v.sources_off { lit(o, ",\"sourcesOff\":true"); }
    if v.has_web { push_web(o, v); }
    if v.memory_off { lit(o, ",\"memoryOff\":true"); }
}

fn push_mode_key(o: &mut String, m: Option<RMode>) {
    match m {
        Some(k) => match k {
            RMode::Research => lit(o, ",\"mode\":\"research\""),
            RMode::Plan => lit(o, ",\"mode\":\"plan\""),
            RMode::Execute => lit(o, ",\"mode\":\"execute\""),
        },
        None => lit(o, ",\"mode\":\"execute\""),
    }
}

fn push_branch(o: &mut String, b: &Branch) {
    lit(o, ",\"branch\":{\"rootId\":");
    text_val(o, &b.root_id);
    lit(o, ",\"fromSessionId\":");
    text_val(o, &b.from_session_id);
    lit(o, ",\"atTurnId\":");
    text_val(o, &b.at_turn_id);
    match b.kind {
        BranchKind::Rewind => lit(o, ",\"kind\":\"rewind\""),
        BranchKind::Edit => lit(o, ",\"kind\":\"edit\""),
        BranchKind::Regenerate => lit(o, ",\"kind\":\"regenerate\""),
        BranchKind::Compare => lit(o, ",\"kind\":\"compare\""),
    }
    put(o, ",\"startOp\":", &b.start_op);
    lit(o, "}");
}

fn busy_of(v: &View) -> bool {
    for t in &v.session_turns {
        match t.status {
            TStatus::Running | TStatus::WaitingApproval | TStatus::Stopping => return true,
            TStatus::Completed | TStatus::Failed | TStatus::Interrupted | TStatus::Unknown => {}
        }
    }
    !v.queue.is_empty()
}

fn any_pending(items: &[Item]) -> bool {
    for it in items {
        if let IState::Pending = it.state { return true; }
    }
    false
}

// showEnd of settingsTopicsView; the proposals are read in place (settopics took them as columns).
fn show_end(v: &View, busy: bool) -> bool {
    if v.topic_turn_ids.is_empty() || busy || v.last_status != 0 { return false; }
    let last_id = v.topic_turn_ids[v.topic_turn_ids.len() - 1].as_str();
    if let Some(s) = &v.stored {
        if s.turn_id == last_id { return s.show; }
    }
    let mut found = false;
    for pr in &v.proposals {
        if pr.turn_id == last_id {
            found = true;
            if any_pending(&pr.items) { return false; }
        }
    }
    if found { return true; }
    review(topic_of_turn(&v.topic_turn_ids, &v.turn_topics, last_id))
}

fn push_topic_id(o: &mut String, code: i64) {
    if code == 0 { lit(o, "{\"id\":\"check\""); }
    else if code == 1 { lit(o, "{\"id\":\"approval\""); }
    else if code == 2 { lit(o, "{\"id\":\"engine\""); }
    else if code == 3 { lit(o, "{\"id\":\"delegation\""); }
    else if code == 4 { lit(o, "{\"id\":\"comfort\""); }
    else { lit(o, "{\"id\":\"session\""); }
}

// settingsTopics: { items: [{ id, done, current }], showEnd }. Turn columns that do not match write nothing.
fn push_topics(o: &mut String, v: &View) {
    if v.topic_turn_ids.len() != v.turn_topics.len() || v.topic_turn_ids.len() >= 1000000000 { return; }
    let busy = busy_of(v);
    let mut current = -1;
    if !v.topic_turn_ids.is_empty() && v.last_status == 1 {
        current = topic_of_turn(&v.topic_turn_ids, &v.turn_topics, &v.topic_turn_ids[v.topic_turn_ids.len() - 1]);
    }
    lit(o, ",\"settingsTopics\":{\"items\":[");
    let mut first = true;
    for code in 0..6 {
        let topic: i64 = code;
        if !session_only(topic) || v.from_session {
            if !first { lit(o, ","); }
            first = false;
            push_topic_id(o, topic);
            lit(o, ",\"done\":");
            bool_val(o, listed(&v.done_topics, topic));
            lit(o, ",\"current\":");
            bool_val(o, current == topic);
            lit(o, "}");
        }
    }
    lit(o, "],\"showEnd\":");
    bool_val(o, show_end(v, busy));
    lit(o, "}");
}

// mode, restores (the last 20), startChoice, branch, settingsProposals and settingsTopics.
fn push_tail(o: &mut String, v: &View) {
    push_mode_key(o, v.mode);
    if !v.restores.is_empty() {
        let from = v.restores.len().saturating_sub(20);
        lit(o, ",\"restores\":[");
        for (i, r) in v.restores[from..].iter().enumerate() {
            if i > 0 { lit(o, ","); }
            push_restore(o, r);
        }
        lit(o, "]");
    }
    if let Some(s) = &v.start_choice_json {
        lit(o, ",\"startChoice\":");
        lit(o, s);
    }
    if let Some(b) = &v.branch { push_branch(o, b); }
    if !v.proposals.is_empty() {
        lit(o, ",\"settingsProposals\":[");
        for (i, p) in v.proposals.iter().enumerate() {
            if i > 0 { lit(o, ","); }
            push_proposal(o, p);
        }
        lit(o, "]");
    }
    if v.settings_assistant { push_topics(o, v); }
}

// turns, then olderTurnIds (the older ids plus every read turn that is not shown) and olderHasFiles.
fn push_turns(o: &mut String, v: &View) {
    lit(o, ",\"turns\":[");
    for (i, t) in v.turns_json.iter().enumerate() {
        if i > 0 { lit(o, ","); }
        lit(o, t);
    }
    lit(o, "],\"olderTurnIds\":[");
    let mut shown: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for id in &v.shown_ids {
        shown.insert(id);
    }
    let mut first = true;
    for id in &v.older_ids {
        if !first { lit(o, ","); }
        first = false;
        text_val(o, id);
    }
    let mut files = v.older_files;
    for t in &v.session_turns {
        if !shown.contains(t.id.as_str()) {
            if !first { lit(o, ","); }
            first = false;
            text_val(o, &t.id);
            if t.attachments > 0 || t.result_files > 0 { files = true; }
        }
    }
    lit(o, "],\"olderHasFiles\":");
    bool_val(o, files);
}

// The head of an opened chat (6.3): the `JSON.stringify` text of the Lair `viewOf` object.
pub fn view_of(v: &View, rev: &Rev, contract: usize) -> String {
    let mut o = String::with_capacity(4096);
    lit(&mut o, "{");
    push_head(&mut o, v, rev);
    push_records(&mut o, v);
    push_state_keys(&mut o, v, contract);
    push_tail(&mut o, v);
    push_turns(&mut o, v);
    lit(&mut o, "}");
    o
}
