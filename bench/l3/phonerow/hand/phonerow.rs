//! LMAP-WY hand Rust: Lair dc75b4738 src/remote/phone-shapes.ts rowOf (182-242) with `cut` (37), `put` (44-46), `putI18n` (49-52), ROW_STATUS (64-67) and
//! `statusText` (177-180). Same types, fns and loops as root.pruv. `row_of` writes the `JSON.stringify` text of the Lair `Json` object in one pass into one
//! `String` (keys in insertion order). Copied read-only: `width`, `units`, `cut` from bench/l3/phonetext (LMAP-TN) as bench/l3/browserappr has them, the
//! writer (`hex_digit` .. `put`) from bench/l3/updview (LMAP-WP) / delegview, `put_i18n` / `WireText` from bench/l3/delegview (the host runs `isWireText`
//! and passes `Option<WireText>`, so the scrub branch and the type checks are not here).
//! Host (not ported): the `names` map lookups (`origin_name`, `Listed`), `isWireText`, the `Json` object, building `RemoteRow`.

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
// A WireText arg value: the host tags `typeof` and writes a number as JS `String(n)`.
pub enum ArgVal { Str(String), Num(String) }
pub struct WireArg { pub name: String, pub value: ArgVal }
pub struct WireText { pub key: String, pub has_args: bool, pub args: Vec<WireArg> }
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
    pub working_since: Option<String>, pub preview_kind: Option<PreviewKind>, pub preview_i18n: Option<WireText>, pub approval: Option<Approval>,
    pub effort: Option<String>, pub locked_reason: Option<String>, pub locked_reason_i18n: Option<WireText>, pub terminal: Option<Terminal>,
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

// Output bound: a push that would pass 2^39 bytes is dropped (out of the judged range; root.pruv proves its pushes this way).
const CAP: usize = 1 << 39;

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
fn put_i18n(out: &mut String, key: &str, v: &Option<WireText>) {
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
                ArgVal::Str(t) => text_val(out, t),
                ArgVal::Num(t) => lit(out, t),
            }
        }
        lit(out, "}");
    }
    lit(out, "}");
}

// ROW_STATUS (64-67) and statusText (177-180): a waiting-approval row that is `asking` says it waits for a question.
fn push_status(out: &mut String, s: Status, asking: bool) {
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
    push_status(&mut line, s, asking);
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

// terminal: the members written through put (a false `started` is written).
fn push_terminal(out: &mut String, t: &Terminal) {
    lit(out, ",\"terminal\":{");
    let mut n = 0;
    if let Some(s) = t.state {
        lit(out, "\"state\":\"");
        push_term_state(out, s);
        lit(out, "\"");
        n += 1;
    }
    if let Some(b) = t.started {
        if n > 0 { lit(out, ","); }
        lit(out, "\"started\":");
        bool_val(out, b);
        n += 1;
    }
    if let Some(d) = &t.done_at {
        if n > 0 { lit(out, ","); }
        lit(out, "\"doneAt\":");
        text_val(out, d);
    }
    lit(out, "}");
}

/// One list row (6.2): the `JSON.stringify` text of the Lair `rowOf` object.
pub fn row_of(row: &Row, rev: &Rev, cleared: bool) -> String {
    let mut o = String::with_capacity(1024);
    lit(&mut o, "{\"id\":");
    text_val(&mut o, &row.id);
    lit(&mut o, ",\"title\":");
    text_val(&mut o, &row.title);
    lit(&mut o, ",\"pinned\":");
    bool_val(&mut o, row.pinned);
    lit(&mut o, ",\"projectPath\":");
    text_val(&mut o, &row.project_path);
    lit(&mut o, ",\"model\":");
    text_val(&mut o, &row.model);
    lit(&mut o, ",\"updatedAt\":");
    text_val(&mut o, &row.updated_at);
    lit(&mut o, ",\"status\":\"");
    push_status_name(&mut o, row.status);
    lit(&mut o, "\",\"unread\":");
    bool_val(&mut o, row.unread);
    lit(&mut o, ",\"queued\":");
    uint_val(&mut o, row.queued);
    lit(&mut o, ",\"held\":");
    uint_val(&mut o, row.held);
    lit(&mut o, ",\"compacting\":");
    bool_val(&mut o, row.compacting);
    lit(&mut o, ",\"summarizing\":");
    bool_val(&mut o, row.summarizing);
    lit(&mut o, ",\"asking\":");
    bool_val(&mut o, row.asking);
    lit(&mut o, ",\"delegating\":");
    uint_val(&mut o, row.delegating);
    lit(&mut o, ",\"preview\":");
    text_val(&mut o, &row.preview);
    lit(&mut o, ",\"rev\":{\"epoch\":");
    text_val(&mut o, &rev.epoch);
    lit(&mut o, ",\"n\":");
    uint_val(&mut o, rev.n);
    lit(&mut o, "},\"summary\":");
    let summary = summary_text(&row.title, row.status, row.asking);
    text_val(&mut o, &summary);
    put(&mut o, ",\"folderId\":", &row.folder_id);
    put_or_null(&mut o, ",\"tagId\":", &row.tag_id);
    put_or_null(&mut o, ",\"parentId\":", &row.parent_id);
    lit(&mut o, ",\"openQuestion\":");
    bool_val(&mut o, row.open_question);
    lit(&mut o, ",\"browserWait\":");
    bool_val(&mut o, row.browser_wait);
    lit(&mut o, ",\"commentCount\":");
    uint_val(&mut o, row.comment_count);
    put_or_null(&mut o, ",\"syncForeign\":", &row.sync_foreign);
    lit(&mut o, ",\"delegatingCommands\":");
    uint_val(&mut o, row.delegating_commands);
    put_or_null(&mut o, ",\"chatFolderPath\":", &row.chat_folder_path);
    push_marks(&mut o, &row.marks);
    lit(&mut o, ",\"runAs\":");
    match &row.run_as {
        Some(r) => {
            lit(&mut o, "{\"personId\":");
            text_val(&mut o, &r.person_id);
            lit(&mut o, ",\"name\":");
            text_val(&mut o, &r.name);
            lit(&mut o, "}");
        }
        None => lit(&mut o, "null"),
    }
    put_or_null(&mut o, ",\"branchRootId\":", &row.branch_root);
    push_worktree(&mut o, &row.origin, &row.origin_name);
    push_project(&mut o, &row.project_id, &row.project, cleared);
    put(&mut o, ",\"engine\":", &row.engine);
    put(&mut o, ",\"account\":", &row.account);
    put(&mut o, ",\"createdAt\":", &row.created_at);
    put(&mut o, ",\"workingSince\":", &row.working_since);
    if let Some(k) = row.preview_kind {
        lit(&mut o, ",\"previewKind\":\"");
        push_preview_kind(&mut o, k);
        lit(&mut o, "\"");
    }
    put_i18n(&mut o, ",\"previewI18n\":", &row.preview_i18n);
    if let Some(a) = row.approval {
        lit(&mut o, ",\"approval\":\"");
        push_approval(&mut o, a);
        lit(&mut o, "\"");
    }
    put_or_null(&mut o, ",\"effort\":", &row.effort);
    put(&mut o, ",\"lockedReason\":", &row.locked_reason);
    if row.locked_reason.is_some() { put_i18n(&mut o, ",\"lockedReasonI18n\":", &row.locked_reason_i18n); }
    if let Some(t) = &row.terminal { push_terminal(&mut o, t); }
    lit(&mut o, "}");
    o
}
