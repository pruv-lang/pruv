// LMAP-XG turnhead hand Rust: the same types, fns and loops as root.pruv.
// Copied read-only from bench/l3/phonesteer/hand/phonesteer.rs and bench/l3/phonemore/hand/phonemore.rs.
#![allow(dead_code)]
use std::fmt::Write;

#[derive(Clone, Copy)]
pub enum AttMode { Reference, Copy }
#[derive(Clone, Copy)]
pub enum SceneKind { Start, Change, Interval, End }
pub struct Scene { pub clip_id: String, pub ms: i64, pub kind: SceneKind, pub duration_ms: i64 }
pub struct Attachment {
    pub id: String, pub name: String, pub path: String, pub size: i64, pub mode: AttMode, pub created_at: String,
    pub scene: Option<Scene>, pub duration_ms: Option<i64>,
}
// A WireText arg value: the host tags `typeof` and writes a number as JS `String(n)` (GAPFIX16-S4: no f64 payload enum).
pub enum ArgVal { Str(String), Num(String), Other }
pub struct WireArg { pub name: String, pub value: ArgVal }
// `args` is `Option<Vec<WireArg>>` in Rust; an Option<Vec<_>> field in an entry record is refused (GAPFIX11-D1).
pub struct WireText { pub key: String, pub has_args: bool, pub args: Vec<WireArg> }
#[derive(Clone, Copy)]
pub enum SStatus { Sending, Accepted, Delivered, Unknown }
// `delivery?` / `attachments?`: absent and empty write the same, so both are plain `Vec`s. `cancelled?: true` is a bool.
pub struct Steer {
    pub id: String, pub text: String, pub created_at: String, pub status: SStatus, pub delivery: Vec<String>,
    pub attachments: Vec<Attachment>, pub cancelled: bool,
}
#[derive(Clone, Copy)]
pub enum AKind { Note, Reasoning, Plan, Command, FileChange, Tool, WebSearch, Image, Agent, Notice }
#[derive(Clone, Copy)]
pub enum ActStatus { Running, Completed, Failed, Declined }
#[derive(Clone, Copy)]
pub enum Action { Read, Search, List }
pub struct DiffStat { pub added: usize, pub removed: usize }
// One `detailItemsI18n` entry after the host's typeof reads (entries without a string `raw` are not passed).
pub struct DetailItem { pub raw: String, pub text: Option<WireText>, pub label: Option<String> }
// `detailItemsI18n?`: absent and empty write the same, so `items` is a plain `Vec`.
pub struct Activity {
    pub id: String, pub kind: AKind, pub status: ActStatus, pub title: String, pub started_at: String,
    pub action: Option<Action>, pub detail: Option<String>, pub truncated: Option<bool>, pub exit_code: Option<i64>,
    pub duration_ms: Option<i64>, pub diff_stat: Option<DiffStat>, pub completed_at: Option<String>,
    pub search_exempt: Option<bool>, pub title_cut: Option<bool>, pub progress_only: Option<bool>,
    pub image_path: Option<String>, pub shell_delegation: Option<String>, pub session_id: Option<String>,
    pub title_i18n: Option<WireText>, pub detail_i18n: Option<WireText>, pub items: Vec<DetailItem>,
}
#[derive(Clone, Copy)]
pub enum AState { Starting, Running, Completed, Failed, Interrupted, Closed, Unconfirmed }
pub struct Agent {
    pub id: String, pub state: AState, pub started_at: String,
    pub parent_thread_id: Option<String>, pub call_id: Option<String>, pub path: Option<String>, pub task: Option<String>,
    pub requested_model: Option<String>, pub requested_effort: Option<String>, pub model: Option<String>,
    pub configured_model: Option<String>, pub configured_effort: Option<String>, pub error: Option<String>, pub completed_at: Option<String>,
    pub has_result: Option<bool>, pub result_present: bool, pub result_truncated: bool,
}
#[derive(Clone, Copy)]
pub enum Missing { NotFound, Temporary, SelfRef, OverLimit, NoRoom }
pub struct ChatRef { pub id: String, pub title: String, pub read_at: String, pub excerpt: Option<String>, pub chars: Option<usize>, pub trimmed: bool, pub missing: Option<Missing> }

#[derive(Clone, Copy)]
pub enum TStatus { Running, WaitingApproval, Stopping, Completed, Failed, Interrupted, Unknown }
#[derive(Clone, Copy)]
pub enum Failure { UsageLimit, ContextWindow, RetryLater, Auth, Policy, Sandbox, Other }
#[derive(Clone, Copy)]
pub enum Dispatch { Pending, Sent }
#[derive(Clone, Copy)]
pub enum CKind { Added, Deleted, Renamed, Modified }
#[derive(Clone, Copy)]
pub enum RSource { Changed, Mentioned }
#[derive(Clone, Copy)]
pub enum SReason { Limit, ModelLimit, NoModel }
pub struct Usage { pub input_tokens: usize, pub cached_input_tokens: Option<usize>, pub output_tokens: usize, pub cache_write_tokens: Option<usize> }
pub struct Merged { pub id: String, pub text: String, pub created_at: String }
pub struct CSum { pub path: String, pub kind: CKind, pub added: usize, pub removed: usize }
pub struct RFile { pub path: String, pub source: RSource }
pub struct SAcct { pub id: Option<String>, pub name: Option<String> }
pub struct StartChoice {
    pub engine: String, pub to_engine: Option<String>, pub to_model: Option<String>, pub from_account: Option<SAcct>, pub to_account: Option<SAcct>,
    pub reason: SReason, pub credit: bool, pub scope: Option<String>, pub all_blocked: bool, pub reset_at: Option<String>,
}
pub struct SteerIn { pub steer: Steer, pub display: String }
pub struct Head {
    pub id: String, pub prompt: String, pub prompt_display: String, pub created_at: String, pub reply: String, pub progress: String,
    pub progress_i18n: Option<WireText>, pub status: TStatus, pub usage: Option<Usage>, pub error: Option<String>,
    pub attachments: Vec<Attachment>, pub merged: Vec<Merged>, pub steers: Vec<SteerIn>, pub activity: Vec<Activity>,
    pub activity_dropped: Option<usize>, pub completed_at: Option<String>, pub failure: Option<Failure>, pub changes_dropped: Option<usize>,
    pub cost_usd: Option<String>, pub dispatch: Option<Dispatch>, pub interruption: bool, pub unknown_resolved_at: Option<String>, pub persistence_error: Option<String>,
    pub has_changes: bool, pub changes: Vec<CSum>, pub has_result_files: bool, pub result_files: Vec<RFile>, pub has_suggestions: bool, pub suggestions: Vec<String>,
    pub has_report: bool, pub has_verified: bool, pub verified: Vec<String>, pub has_unverified: bool, pub unverified: Vec<String>, pub has_remaining: bool, pub remaining: Vec<String>,
    pub native_agents: Vec<Agent>, pub continuation: Option<String>, pub start_choice: Option<StartChoice>, pub chat_refs: Vec<ChatRef>,
}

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
fn first_line(text: &str, max: usize) -> String {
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

// ---------------------------------------------------------------- JSON writer (copied from phonequeue, LMAP-VZ)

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
fn put(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); text_val(out, t); }
}

fn put_uint(out: &mut String, key: &str, v: Option<usize>) {
    if let Some(n) = v { lit(out, key); uint_val(out, n); }
}

fn put_bool(out: &mut String, key: &str, v: Option<bool>) {
    if let Some(b) = v { lit(out, key); lit(out, if b { "true" } else { "false" }); }
}

// A scrubbed JSON string value; a text past the domain of `scrub` (1e6 bytes) writes "" (out of the judged range).
const SCRUB_CAP: usize = 1_000_000;

fn scrubbed_val(out: &mut String, t: &str) {
    if t.len() <= SCRUB_CAP { text_val(out, &scrub(t)); } else { lit(out, "\"\""); }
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

fn put_int(out: &mut String, key: &str, v: Option<i64>) {
    if let Some(n) = v { lit(out, key); int_val(out, n); }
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

// ---------------------------------------------------------------- isWireText / putI18n / scrubWireArgs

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

// One arg; with `scrub_args` a string value goes through `scrub` (scrubWireArgs), a number stays.
fn push_arg(out: &mut String, a: &WireArg, scrub_args: bool) {
    text_val(out, &a.name);
    lit(out, ":");
    match &a.value {
        ArgVal::Str(t) => if scrub_args { scrubbed_val(out, t) } else { text_val(out, t) },
        ArgVal::Num(t) => lit(out, t),
        ArgVal::Other => {}
    }
}

// putI18n(target, outKey, source, field, scrubArgs): `key` is `,"<outKey>I18n":`.
fn put_i18n(out: &mut String, key: &str, v: &Option<WireText>, scrub_args: bool) {
    let Some(w) = v else { return };
    if !is_wire_text(w) { return; }
    lit(out, key);
    lit(out, "{\"key\":");
    text_val(out, &w.key);
    if w.has_args {
        lit(out, ",\"args\":{");
        for (i, a) in w.args.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            push_arg(out, a, scrub_args);
        }
        lit(out, "}");
    }
    lit(out, "}");
}

// ---------------------------------------------------------------- attachmentOf (copied from phonequeue, LMAP-VZ)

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

// ---------------------------------------------------------------- name writers

fn push_sstatus(out: &mut String, s: SStatus) {
    lit(out, match s {
        SStatus::Sending => "sending", SStatus::Accepted => "accepted", SStatus::Delivered => "delivered", SStatus::Unknown => "unknown",
    });
}

// STEER_DELIVERY_STATE.
fn push_state_word(s: &mut String, st: SStatus) {
    s.push_str(match st {
        SStatus::Sending => "이 요청에 보내는 중", SStatus::Accepted => "엔진이 받음", SStatus::Delivered => "이 요청에 들어감",
        SStatus::Unknown => "전달 여부 확인 못 함",
    });
}

fn push_kind(out: &mut String, k: AKind) {
    lit(out, match k {
        AKind::Note => "note", AKind::Reasoning => "reasoning", AKind::Plan => "plan", AKind::Command => "command",
        AKind::FileChange => "file-change", AKind::Tool => "tool", AKind::WebSearch => "web-search", AKind::Image => "image",
        AKind::Agent => "agent", AKind::Notice => "notice",
    });
}

// ACTIVITY_KIND (the `?? item.kind` fallback is unreachable for a typed kind).
fn push_kind_label(s: &mut String, k: AKind) {
    spush(s, match k {
        AKind::Note => "설명", AKind::Reasoning => "추론", AKind::Plan => "계획", AKind::Command => "명령",
        AKind::FileChange => "파일 변경", AKind::Tool => "도구", AKind::WebSearch => "웹 검색", AKind::Image => "이미지",
        AKind::Agent => "보조 에이전트", AKind::Notice => "알림",
    });
}

fn push_act_status(out: &mut String, s: ActStatus) {
    lit(out, match s {
        ActStatus::Running => "running", ActStatus::Completed => "completed", ActStatus::Failed => "failed", ActStatus::Declined => "declined",
    });
}

fn push_action(out: &mut String, a: Action) {
    lit(out, match a { Action::Read => "read", Action::Search => "search", Action::List => "list" });
}

fn steer_summary(display: &str, cancelled: bool) -> String {
    let mut s = String::new();
    spush(&mut s, if cancelled { "추가 지시(중단하며 취소됨): " } else { "추가 지시: " });
    push_first(&mut s, display, 150);
    s
}

fn steer_of(item: &Steer, display: &str) -> String {
    let mut out = String::with_capacity(160 + item.id.len() + item.text.len() + item.created_at.len());
    lit(&mut out, "{\"id\":");
    text_val(&mut out, &item.id);
    if !item.delivery.is_empty() {
        // `위임 결과 ${n}건 · ${state}`: the text and its summary (cut is the identity: ≤ 41 units).
        let mut text = String::new();
        text.push_str("위임 결과 ");
        let _ = write!(text, "{}", item.delivery.len());
        text.push_str("건 · ");
        push_state_word(&mut text, item.status);
        lit(&mut out, ",\"text\":");
        text_val(&mut out, &text);
        lit(&mut out, ",\"createdAt\":");
        text_val(&mut out, &item.created_at);
        lit(&mut out, ",\"status\":\"");
        push_sstatus(&mut out, item.status);
        lit(&mut out, "\",\"summary\":");
        text_val(&mut out, &text);
        lit(&mut out, ",\"delivery\":[");
        for (i, d) in item.delivery.iter().enumerate() {
            if i > 0 { lit(&mut out, ","); }
            text_val(&mut out, d);
        }
        lit(&mut out, "]");
    } else {
        lit(&mut out, ",\"text\":");
        text_val(&mut out, &item.text);
        lit(&mut out, ",\"createdAt\":");
        text_val(&mut out, &item.created_at);
        if item.cancelled {
            lit(&mut out, ",\"status\":\"cancelled\"");
        } else {
            lit(&mut out, ",\"status\":\"");
            push_sstatus(&mut out, item.status);
            lit(&mut out, "\"");
        }
        lit(&mut out, ",\"summary\":");
        text_val(&mut out, &steer_summary(display, item.cancelled));
    }
    if !item.attachments.is_empty() {
        lit(&mut out, ",\"attachments\":[");
        for (i, a) in item.attachments.iter().enumerate() {
            if i > 0 { lit(&mut out, ","); }
            push_attachment(&mut out, a);
        }
        lit(&mut out, "]");
    }
    lit(&mut out, "}");
    out
}

// ---------------------------------------------------------------- activityOf

fn put_action(out: &mut String, v: Option<Action>) {
    if let Some(a) = v {
        lit(out, ",\"action\":\"");
        push_action(out, a);
        lit(out, "\"");
    }
}

// An option of a record is read through a parameter: a borrowed record's Option<record> field cannot be matched (LMAPVZ-G1).
fn push_diff_stat(out: &mut String, v: &Option<DiffStat>) {
    let Some(d) = v else { return };
    lit(out, ",\"diffStat\":{\"added\":");
    uint_val(out, d.added);
    lit(out, ",\"removed\":");
    uint_val(out, d.removed);
    lit(out, "}");
}

// putDetailItems entry: raw through scrub, text through scrubWireArgs, label as is.
fn push_detail_item(out: &mut String, d: &DetailItem) {
    lit(out, "{\"raw\":");
    scrubbed_val(out, &d.raw);
    put_i18n(out, ",\"text\":", &d.text, true);
    put(out, ",\"label\":", &d.label);
    lit(out, "}");
}

// `${ACTIVITY_KIND[kind]}: ${firstLine(title, 180)}`; the outer cut(…, 200) is the identity (≤ 9 + 180 units).
fn activity_summary(item: &Activity) -> String {
    let mut s = String::new();
    push_kind_label(&mut s, item.kind);
    spush(&mut s, ": ");
    push_first(&mut s, &item.title, 180);
    s
}

fn activity_of(item: &Activity) -> String {
    let mut out = String::with_capacity(320 + item.id.len() + item.title.len() + item.started_at.len());
    lit(&mut out, "{\"id\":");
    text_val(&mut out, &item.id);
    lit(&mut out, ",\"kind\":\"");
    push_kind(&mut out, item.kind);
    lit(&mut out, "\",\"status\":\"");
    push_act_status(&mut out, item.status);
    lit(&mut out, "\",\"title\":");
    text_val(&mut out, &item.title);
    lit(&mut out, ",\"startedAt\":");
    text_val(&mut out, &item.started_at);
    lit(&mut out, ",\"summary\":");
    text_val(&mut out, &activity_summary(item));
    put_action(&mut out, item.action);
    put(&mut out, ",\"detail\":", &item.detail);
    put_bool(&mut out, ",\"truncated\":", item.truncated);
    put_int(&mut out, ",\"exitCode\":", item.exit_code);
    put_int(&mut out, ",\"durationMs\":", item.duration_ms);
    push_diff_stat(&mut out, &item.diff_stat);
    put(&mut out, ",\"completedAt\":", &item.completed_at);
    put_bool(&mut out, ",\"searchExempt\":", item.search_exempt);
    put_bool(&mut out, ",\"titleCut\":", item.title_cut);
    put_bool(&mut out, ",\"progressOnly\":", item.progress_only);
    put(&mut out, ",\"imagePath\":", &item.image_path);
    put(&mut out, ",\"shellDelegation\":", &item.shell_delegation);
    put(&mut out, ",\"sessionId\":", &item.session_id);
    put_i18n(&mut out, ",\"titleI18n\":", &item.title_i18n, false);
    put_i18n(&mut out, ",\"detailI18n\":", &item.detail_i18n, false);
    if !item.items.is_empty() {
        lit(&mut out, ",\"detailItemsI18n\":[");
        for (i, d) in item.items.iter().enumerate() {
            if i > 0 { lit(&mut out, ","); }
            push_detail_item(&mut out, d);
        }
        lit(&mut out, "]");
    }
    lit(&mut out, "}");
    out
}

// A JSON boolean value.
fn bool_val(out: &mut String, b: bool) {
    lit(out, if b { "true" } else { "false" });
}

fn push_astate(out: &mut String, s: AState) {
    lit(out, match s {
        AState::Starting => "starting", AState::Running => "running", AState::Completed => "completed", AState::Failed => "failed",
        AState::Interrupted => "interrupted", AState::Closed => "closed", AState::Unconfirmed => "unconfirmed",
    });
}

// nativeAgentsOf (100-110): one object per agent, keys in the TS write order.
fn push_agent(o: &mut String, a: &Agent) {
    lit(o, "{\"id\":");
    text_val(o, &a.id);
    lit(o, ",\"state\":\"");
    push_astate(o, a.state);
    lit(o, "\",\"startedAt\":");
    text_val(o, &a.started_at);
    put(o, ",\"parentThreadId\":", &a.parent_thread_id);
    put(o, ",\"callId\":", &a.call_id);
    put(o, ",\"path\":", &a.path);
    put(o, ",\"task\":", &a.task);
    put(o, ",\"requestedModel\":", &a.requested_model);
    put(o, ",\"requestedEffort\":", &a.requested_effort);
    put(o, ",\"model\":", &a.model);
    put(o, ",\"configuredModel\":", &a.configured_model);
    put(o, ",\"configuredEffort\":", &a.configured_effort);
    put(o, ",\"error\":", &a.error);
    put(o, ",\"completedAt\":", &a.completed_at);
    // `agent.hasResult ?? (agent.result ? true : undefined)`
    match a.has_result {
        Some(b) => { lit(o, ",\"hasResult\":"); bool_val(o, b); }
        None => { if a.result_present { lit(o, ",\"hasResult\":true"); } }
    }
    if a.result_truncated { lit(o, ",\"resultTruncated\":true"); }
    lit(o, "}");
}

fn native_agents_of(agents: &Vec<Agent>) -> String {
    let mut o = String::with_capacity(1024);
    lit(&mut o, "[");
    for (i, a) in agents.iter().enumerate() {
        if i > 0 { lit(&mut o, ","); }
        push_agent(&mut o, a);
    }
    lit(&mut o, "]");
    o
}


fn push_missing(out: &mut String, m: Missing) {
    lit(out, match m {
        Missing::NotFound => "not-found", Missing::Temporary => "temporary", Missing::SelfRef => "self",
        Missing::OverLimit => "over-limit", Missing::NoRoom => "no-room",
    });
}

// chatRefsOf (124-133)
fn push_ref(o: &mut String, r: &ChatRef) {
    lit(o, "{\"id\":");
    text_val(o, &r.id);
    lit(o, ",\"title\":");
    text_val(o, &r.title);
    lit(o, ",\"readAt\":");
    text_val(o, &r.read_at);
    put(o, ",\"excerpt\":", &r.excerpt);
    if let Some(n) = r.chars { lit(o, ",\"chars\":"); uint_val(o, n); }
    if r.trimmed { lit(o, ",\"trimmed\":true"); }
    if let Some(m) = r.missing { lit(o, ",\"missing\":\""); push_missing(o, m); lit(o, "\""); }
    lit(o, "}");
}

fn chat_refs_of(refs: &Vec<ChatRef>) -> String {
    let mut o = String::with_capacity(1024);
    lit(&mut o, "[");
    for (i, r) in refs.iter().enumerate() {
        if i > 0 { lit(&mut o, ","); }
        push_ref(&mut o, r);
    }
    lit(&mut o, "]");
    o
}


// ---------------------------------------------------------------- turnOf head (1032-1049)

fn push_tstatus(out: &mut String, s: TStatus) {
    lit(out, match s {
        TStatus::Running => "running", TStatus::WaitingApproval => "waiting-approval", TStatus::Stopping => "stopping",
        TStatus::Completed => "completed", TStatus::Failed => "failed", TStatus::Interrupted => "interrupted", TStatus::Unknown => "unknown",
    });
}

// ROW_STATUS (64-67): the Korean word of the summary line.
fn push_row_status(s: &mut String, st: TStatus) {
    spush(s, match st {
        TStatus::Running => "답하는 중", TStatus::WaitingApproval => "승인 기다리는 중", TStatus::Stopping => "멈추는 중",
        TStatus::Completed => "끝남", TStatus::Failed => "실패", TStatus::Interrupted => "중단됨", TStatus::Unknown => "결과 불명",
    });
}

fn is_failed(s: TStatus) -> bool { matches!(s, TStatus::Failed) }

fn turn_summary(h: &Head) -> String {
    let mut s = String::new();
    push_first(&mut s, &h.prompt_display, 80);
    if s.is_empty() { spush(&mut s, "요청"); }
    spush(&mut s, " · ");
    push_row_status(&mut s, h.status);
    if is_failed(h.status) {
        if let Some(e) = &h.error {
            if !e.is_empty() {
                spush(&mut s, " · ");
                push_first(&mut s, e, 80);
            }
        }
    }
    s
}

fn put_usage(o: &mut String, v: &Option<Usage>) {
    let Some(u) = v else { lit(o, "null"); return; };
    lit(o, "{\"inputTokens\":");
    uint_val(o, u.input_tokens);
    lit(o, ",\"cachedInputTokens\":");
    match u.cached_input_tokens {
        Some(n) => uint_val(o, n),
        None => lit(o, "null"),
    }
    lit(o, ",\"outputTokens\":");
    uint_val(o, u.output_tokens);
    put_uint(o, ",\"cacheWriteTokens\":", u.cache_write_tokens);
    lit(o, "}");
}

fn push_base(o: &mut String, h: &Head) {
    lit(o, "{\"id\":");
    text_val(o, &h.id);
    lit(o, ",\"prompt\":");
    text_val(o, &h.prompt);
    lit(o, ",\"createdAt\":");
    text_val(o, &h.created_at);
    lit(o, ",\"reply\":");
    text_val(o, &h.reply);
    lit(o, ",\"progress\":");
    text_val(o, &h.progress);
    lit(o, ",\"status\":\"");
    push_tstatus(o, h.status);
    lit(o, "\",\"usage\":");
    put_usage(o, &h.usage);
    lit(o, ",\"summary\":");
    let summary = turn_summary(h);
    text_val(o, &summary);
    put_i18n(o, ",\"progressI18n\":", &h.progress_i18n, false);
}

fn push_sent(o: &mut String, h: &Head) {
    if !h.attachments.is_empty() {
        lit(o, ",\"attachments\":[");
        for (i, a) in h.attachments.iter().enumerate() {
            if i > 0 { lit(o, ","); }
            push_attachment(o, a);
        }
        lit(o, "]");
    }
    if !h.merged.is_empty() {
        lit(o, ",\"merged\":[");
        for (i, m) in h.merged.iter().enumerate() {
            if i > 0 { lit(o, ","); }
            push_merged(o, m);
        }
        lit(o, "]");
    }
}

fn push_merged(o: &mut String, m: &Merged) {
    lit(o, "{\"id\":");
    text_val(o, &m.id);
    lit(o, ",\"text\":");
    text_val(o, &m.text);
    lit(o, ",\"createdAt\":");
    text_val(o, &m.created_at);
    lit(o, "}");
}

fn push_steer_in(o: &mut String, s: &SteerIn) {
    if s.steer.id.len() <= 1000000 && s.steer.text.len() <= 1000000 && s.steer.created_at.len() <= 1000000 {
        let t = steer_of(&s.steer, &s.display);
        lit(o, &t);
    }
}

fn push_activity_in(o: &mut String, a: &Activity) {
    if a.id.len() <= 1000000 && a.title.len() <= 1000000 && a.started_at.len() <= 1000000 {
        let t = activity_of(a);
        lit(o, &t);
    }
}

fn push_logs(o: &mut String, h: &Head) {
    if !h.steers.is_empty() {
        lit(o, ",\"steers\":[");
        for (i, s) in h.steers.iter().enumerate() {
            if i > 0 { lit(o, ","); }
            push_steer_in(o, s);
        }
        lit(o, "]");
    }
    if !h.activity.is_empty() {
        lit(o, ",\"activity\":[");
        for (i, a) in h.activity.iter().enumerate() {
            if i > 0 { lit(o, ","); }
            push_activity_in(o, a);
        }
        lit(o, "]");
    }
}

fn put_failure(o: &mut String, v: Option<Failure>) {
    let Some(f) = v else { return; };
    lit(o, match f {
        Failure::UsageLimit => ",\"failure\":\"usage-limit\"", Failure::ContextWindow => ",\"failure\":\"context-window\"",
        Failure::RetryLater => ",\"failure\":\"retry-later\"", Failure::Auth => ",\"failure\":\"auth\"",
        Failure::Policy => ",\"failure\":\"policy\"", Failure::Sandbox => ",\"failure\":\"sandbox\"", Failure::Other => ",\"failure\":\"other\"",
    });
}

fn put_dispatch(o: &mut String, v: Option<Dispatch>) {
    let Some(d) = v else { return; };
    lit(o, match d { Dispatch::Pending => ",\"dispatch\":\"pending\"", Dispatch::Sent => ",\"dispatch\":\"sent\"" });
}

fn push_puts(o: &mut String, h: &Head) {
    put_uint(o, ",\"activityDropped\":", h.activity_dropped);
    put(o, ",\"completedAt\":", &h.completed_at);
    put(o, ",\"error\":", &h.error);
    put_failure(o, h.failure);
    put_uint(o, ",\"changesDropped\":", h.changes_dropped);
    if let Some(c) = &h.cost_usd {
        lit(o, ",\"costUsd\":");
        lit(o, c);
    }
    put_dispatch(o, h.dispatch);
    if h.interruption { lit(o, ",\"interruption\":\"app-exit\""); }
    put(o, ",\"unknownResolvedAt\":", &h.unknown_resolved_at);
    put(o, ",\"persistenceError\":", &h.persistence_error);
}

fn push_change(o: &mut String, c: &CSum) {
    lit(o, "{\"path\":");
    text_val(o, &c.path);
    lit(o, match c.kind {
        CKind::Added => ",\"kind\":\"added\",\"added\":", CKind::Deleted => ",\"kind\":\"deleted\",\"added\":",
        CKind::Renamed => ",\"kind\":\"renamed\",\"added\":", CKind::Modified => ",\"kind\":\"modified\",\"added\":",
    });
    uint_val(o, c.added);
    lit(o, ",\"removed\":");
    uint_val(o, c.removed);
    lit(o, "}");
}

fn push_result_file(o: &mut String, f: &RFile) {
    lit(o, "{\"path\":");
    text_val(o, &f.path);
    lit(o, match f.source { RSource::Changed => ",\"source\":\"changed\"}", RSource::Mentioned => ",\"source\":\"mentioned\"}" });
}

fn push_files(o: &mut String, h: &Head) {
    if h.has_changes {
        lit(o, ",\"changes\":[");
        for (i, c) in h.changes.iter().enumerate() {
            if i > 0 { lit(o, ","); }
            push_change(o, c);
        }
        lit(o, "]");
    }
    if h.has_result_files {
        lit(o, ",\"resultFiles\":[");
        for (i, f) in h.result_files.iter().enumerate() {
            if i > 0 { lit(o, ","); }
            push_result_file(o, f);
        }
        lit(o, "]");
    }
}

fn push_texts(o: &mut String, v: &[String]) {
    lit(o, "[");
    for (i, t) in v.iter().enumerate() {
        if i > 0 { lit(o, ","); }
        text_val(o, t);
    }
    lit(o, "]");
}

fn push_notes(o: &mut String, h: &Head) {
    if h.has_suggestions {
        lit(o, ",\"suggestions\":");
        push_texts(o, &h.suggestions);
    }
    if h.has_report {
        lit(o, ",\"report\":{");
        let mut some = false;
        if h.has_verified {
            lit(o, "\"verified\":");
            push_texts(o, &h.verified);
            some = true;
        }
        if h.has_unverified {
            if some { lit(o, ","); }
            lit(o, "\"unverified\":");
            push_texts(o, &h.unverified);
            some = true;
        }
        if h.has_remaining {
            if some { lit(o, ","); }
            lit(o, "\"remaining\":");
            push_texts(o, &h.remaining);
        }
        lit(o, "}");
    }
}

pub fn turn_head_of(h: &Head) -> String {
    let mut cap = 512;
    if h.prompt.len() <= 1000000 && h.reply.len() <= 1000000 && h.progress.len() <= 1000000 {
        cap = 512 + h.prompt.len() + h.reply.len() + h.progress.len();
    }
    let mut o = String::with_capacity(cap);
    push_base(&mut o, h);
    push_sent(&mut o, h);
    push_logs(&mut o, h);
    push_puts(&mut o, h);
    push_files(&mut o, h);
    push_notes(&mut o, h);
    lit(&mut o, "}");
    o
}

// ---------------------------------------------------------------- turnOf 1069-1072

fn put_account(o: &mut String, key: &str, v: &Option<SAcct>) {
    let Some(a) = v else { return; };
    lit(o, key);
    lit(o, "{");
    let mut some = false;
    if let Some(id) = &a.id {
        lit(o, "\"id\":");
        text_val(o, id);
        some = true;
    }
    if let Some(name) = &a.name {
        if some { lit(o, ","); }
        lit(o, "\"name\":");
        text_val(o, name);
    }
    lit(o, "}");
}

fn push_start_choice(o: &mut String, c: &StartChoice) {
    lit(o, "{\"engine\":");
    text_val(o, &c.engine);
    put(o, ",\"toEngine\":", &c.to_engine);
    put(o, ",\"toModel\":", &c.to_model);
    put_account(o, ",\"fromAccount\":", &c.from_account);
    put_account(o, ",\"toAccount\":", &c.to_account);
    lit(o, match c.reason {
        SReason::Limit => ",\"reason\":\"limit\"", SReason::ModelLimit => ",\"reason\":\"model-limit\"", SReason::NoModel => ",\"reason\":\"no-model\"",
    });
    if c.credit { lit(o, ",\"credit\":true"); }
    put(o, ",\"scope\":", &c.scope);
    if c.all_blocked { lit(o, ",\"allBlocked\":true"); }
    put(o, ",\"resetAt\":", &c.reset_at);
    lit(o, "}");
}

pub fn turn_more_of(h: &Head) -> String {
    let mut o = String::with_capacity(256);
    lit(&mut o, "{");
    if !h.native_agents.is_empty() {
        lit(&mut o, "\"nativeAgents\":");
        let agents = native_agents_of(&h.native_agents);
        lit(&mut o, &agents);
    }
    if let Some(t) = &h.continuation {
        if o.len() > 1 { lit(&mut o, ","); }
        lit(&mut o, "\"continuation\":");
        text_val(&mut o, t);
    }
    if let Some(c) = &h.start_choice {
        if o.len() > 1 { lit(&mut o, ","); }
        lit(&mut o, "\"startChoice\":");
        push_start_choice(&mut o, c);
    }
    if !h.chat_refs.is_empty() {
        if o.len() > 1 { lit(&mut o, ","); }
        lit(&mut o, "\"chatRefs\":");
        let refs = chat_refs_of(&h.chat_refs);
        lit(&mut o, &refs);
    }
    lit(&mut o, "}");
    o
}
