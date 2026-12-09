//! LMAP-VZ hand Rust: Lair 9a9c5b848 src/remote/phone-shapes.ts put (44-46), putI18n (49-52), RUN_STATUS (160-162),
//! attachmentOf (244-250), TASK_WAIT_WORD (253), queueOf (265-287), compactionOf (289-303), relocationOf (305-310) and
//! src/shared/i18n/wire.ts isWireText (39-46). Same types, fns and loops as root.pruv. Each shaper writes the
//! `JSON.stringify` text of the Lair `Json` object in one pass (keys in insertion order).
//! Copied read-only: `cut`, `first_line`, `wait_kind` and their private fns from bench/l3/phonetext (LMAP-TN);
//! `hex_digit` / `push_escaped` from bench/l3/jsonkeep (LMAP-VP). Bytes are u8, positions usize.
use std::fmt::Write;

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

/// UTF-8 width of the char whose lead byte is c, clipped to the bytes that remain.
fn width(c: u8, room: usize) -> usize {
    let w = if c >= 240 { 4 } else if c >= 224 { 3 } else if c >= 192 { 2 } else { 1 };
    w.min(room)
}

/// JS `.length`: UTF-16 units of a UTF-8 text.
fn units(t: &str) -> usize {
    t.chars().map(char::len_utf16).sum()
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

// ---------------------------------------------------------------- limited

/// `Math.floor(b * 0.8)` for `b <= 2^40` (README "Integer budget").

// ---------------------------------------------------------------- JSON writer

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

// put: the key only when the value is there (undefined / null are None).
fn put(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); text_val(out, t); }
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

pub fn attachment_of(item: &Attachment) -> String {
    let mut out = String::with_capacity(160 + item.id.len() + item.name.len() + item.path.len() + item.created_at.len());
    push_attachment(&mut out, item);
    out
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

fn push_state(out: &mut String, st: QState) {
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

pub fn queue_of(item: &Queued) -> String {
    let mut out = String::with_capacity(320 + item.id.len() + item.text.len() + item.created_at.len());
    lit(&mut out, "{\"id\":");
    text_val(&mut out, &item.id);
    lit(&mut out, ",\"text\":");
    text_val(&mut out, &item.text);
    lit(&mut out, ",\"createdAt\":");
    text_val(&mut out, &item.created_at);
    lit(&mut out, ",\"state\":\"");
    push_state(&mut out, item.state);
    lit(&mut out, "\",\"summary\":");
    let summary = cut(&queue_summary(item), 200);
    text_val(&mut out, &summary);
    if !item.attachments.is_empty() {
        lit(&mut out, ",\"attachments\":[");
        for (i, a) in item.attachments.iter().enumerate() {
            if i > 0 { lit(&mut out, ","); }
            push_attachment(&mut out, a);
        }
        lit(&mut out, "]");
    }
    put(&mut out, ",\"heldReason\":", &item.held_reason);
    put_i18n(&mut out, ",\"heldReasonI18n\":", &item.held_reason_i18n);
    if item.has_delivery {
        lit(&mut out, ",\"delivery\":[");
        for (i, d) in item.delivery.iter().enumerate() {
            if i > 0 { lit(&mut out, ","); }
            text_val(&mut out, d);
        }
        lit(&mut out, "]");
    }
    put(&mut out, ",\"continuation\":", &item.continuation);
    if let QState::Waiting = item.state { push_wait(&mut out, &item.waiting_for); }
    lit(&mut out, "}");
    out
}

// ---------------------------------------------------------------- compactionOf

fn push_status(out: &mut String, st: &RunStatus) {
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

pub fn compaction_of(item: &Compaction) -> String {
    let mut out = String::with_capacity(320 + item.id.len() + item.engine.len() + item.model.len() + item.created_at.len());
    lit(&mut out, "{\"id\":");
    text_val(&mut out, &item.id);
    lit(&mut out, ",\"engine\":");
    text_val(&mut out, &item.engine);
    lit(&mut out, ",\"model\":");
    text_val(&mut out, &item.model);
    lit(&mut out, ",\"status\":");
    push_status(&mut out, &item.status);
    lit(&mut out, ",\"createdAt\":");
    text_val(&mut out, &item.created_at);
    lit(&mut out, ",\"summary\":");
    let summary = cut(&compaction_summary(item), 200);
    text_val(&mut out, &summary);
    if item.trigger.is_some() { lit(&mut out, ",\"trigger\":\"auto\""); }
    if item.kind.is_some() { lit(&mut out, ",\"kind\":\"summary\""); }
    match item.source {
        Some(CSource::Thread) => lit(&mut out, ",\"source\":\"thread\""),
        Some(CSource::Record) => lit(&mut out, ",\"source\":\"record\""),
        None => {}
    }
    put(&mut out, ",\"completedAt\":", &item.completed_at);
    put_int(&mut out, ",\"preTokens\":", item.pre_tokens);
    put_int(&mut out, ",\"postTokens\":", item.post_tokens);
    put_bool(&mut out, ",\"hasSummary\":", item.has_summary);
    put_int(&mut out, ",\"summaryChars\":", item.summary_chars);
    put(&mut out, ",\"error\":", &item.error);
    put(&mut out, ",\"afterTurnId\":", &item.after_turn_id);
    put_int(&mut out, ",\"durationMs\":", item.duration_ms);
    put_i18n(&mut out, ",\"errorI18n\":", &item.error_i18n);
    push_restart(&mut out, &item.restart);
    lit(&mut out, "}");
    out
}

// ---------------------------------------------------------------- relocationOf

pub fn relocation_of(item: &Relocation) -> String {
    let mut out = String::with_capacity(96 + item.id.len() + item.from.len() + item.to.len() + item.at.len());
    lit(&mut out, "{\"id\":");
    text_val(&mut out, &item.id);
    lit(&mut out, ",\"from\":");
    text_val(&mut out, &item.from);
    lit(&mut out, ",\"to\":");
    text_val(&mut out, &item.to);
    lit(&mut out, ",\"at\":");
    text_val(&mut out, &item.at);
    put(&mut out, ",\"afterTurnId\":", &item.after_turn_id);
    put(&mut out, ",\"deliveredTurnId\":", &item.delivered_turn_id);
    lit(&mut out, "}");
    out
}
