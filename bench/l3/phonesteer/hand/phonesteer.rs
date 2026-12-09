//! LMAP-WE hand Rust: Lair 3a86c2288 src/remote/phone-shapes.ts put (44-46), putI18n (49-52), ACTIVITY_KIND (163-166),
//! attachmentOf (244-250), restoreMarkOf (588-594), folderStatusOf (600-608), STEER_DELIVERY_STATE (616-617), steerOf
//! (619-623), steerBaseOf (626-637), putDetailItems (640-652), activityOf (655-667), scrubWireArgs (1187-1189) and
//! src/shared/i18n/wire.ts isWireText (39-46). Same types, fns and loops as root.pruv. Each shaper writes the
//! `JSON.stringify` text of the Lair `Json` object in one pass into one reserved `String` (keys in insertion order).
//! Copied read-only: `cut`, `first_line` and their private fns from bench/l3/phonetext (LMAP-TN, via phonequeue);
//! the `scrub` byte scan from bench/l3/phonetext (via delegwrite); `hex_digit` / `push_escaped` from bench/l3/jsonkeep
//! (LMAP-VP); the writer, `spush` / `push_first` and `push_attachment` from bench/l3/phonequeue (LMAP-VZ); `uint_val`,
//! `scrubbed_val` and `put_i18n` with scrub args from bench/l3/delegwrite (LMAP-WD 9c3b7bf3).
//! Bytes are u8, positions and counts usize.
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

// `추가 지시: ${line}` (or the cancelled label); the outer cut(…, 200) is the identity (≤ 17 + 150 units).
fn steer_summary(display: &str, cancelled: bool) -> String {
    let mut s = String::new();
    spush(&mut s, if cancelled { "추가 지시(중단하며 취소됨): " } else { "추가 지시: " });
    push_first(&mut s, display, 150);
    s
}

pub fn steer_of(item: &Steer, display: &str) -> String {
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

pub fn activity_of(item: &Activity) -> String {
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

// ---------------------------------------------------------------- restoreMarkOf

pub fn restore_mark_of(mark: &RestoreMark) -> String {
    let mut out = String::with_capacity(192 + mark.id.len() + mark.at.len());
    lit(&mut out, "{\"opId\":");
    text_val(&mut out, &mark.id);
    lit(&mut out, ",\"kind\":\"");
    push_rkind(&mut out, mark.kind);
    lit(&mut out, "\",\"stage\":\"");
    push_rstage(&mut out, mark.stage);
    lit(&mut out, "\",\"wrote\":");
    uint_val(&mut out, mark.wrote);
    lit(&mut out, ",\"trashed\":");
    uint_val(&mut out, mark.trashed);
    lit(&mut out, ",\"skipped\":");
    uint_val(&mut out, mark.skipped);
    lit(&mut out, ",\"at\":");
    text_val(&mut out, &mark.at);
    put(&mut out, ",\"turnId\":", &mark.target_turn_id);
    put_uint(&mut out, ",\"unknown\":", mark.unknown);
    if let Some(r) = mark.resolved {
        lit(&mut out, ",\"resolved\":\"");
        push_resolved(&mut out, r);
        lit(&mut out, "\"");
    }
    lit(&mut out, "}");
    out
}

// ---------------------------------------------------------------- folderStatusOf

// A key after `{`: a comma first when a key is already there.
fn put_next(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v {
        if out.len() > 1 { lit(out, ","); }
        lit(out, key);
        text_val(out, t);
    }
}

pub fn folder_status_of(status: &Option<FolderStatus>) -> Option<String> {
    let Some(st) = status else { return None };
    let mut out = String::with_capacity(64);
    lit(&mut out, "{");
    if st.missing { lit(&mut out, "\"missing\":true"); }
    put_next(&mut out, "\"branch\":", &st.branch);
    put_next(&mut out, "\"commit\":", &st.commit);
    if st.worktree {
        if out.len() > 1 { lit(&mut out, ","); }
        lit(&mut out, "\"worktree\":true");
    }
    lit(&mut out, "}");
    Some(out)
}
