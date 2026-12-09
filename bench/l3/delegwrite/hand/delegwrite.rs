//! LMAP-WD hand Rust: Lair 3a86c2288 src/remote/phone-shapes.ts put (44-46), putI18n (49-52), pickSet (313-317),
//! writeFileOf (323-328), putScrubbed (331-334), writeOpOf (337-342), delegationPreviewOf (345-353),
//! delegationChangeOf (356-362), writeOf (365-384), scrubWireArgs (1187-1189) and src/shared/i18n/wire.ts isWireText
//! (39-46). Same types, fns and loops as root.pruv. Each shaper writes the `JSON.stringify` text of the Lair `Json`
//! object in one pass into one reserved `String` (keys in insertion order).
//! Copied read-only: `space_at`, `space_before`, `units` and the `scrub` byte scan from bench/l3/phonetext (LMAP-TN);
//! `hex_digit` / `push_escaped` from bench/l3/jsonkeep (LMAP-VP); the writer (`lit`, `text_val`, `put`, `put_bool`,
//! `finite`, `is_wire_text`, `push_arg`, `put_i18n`) from bench/l3/phonequeue (LMAP-VZ), with the scrub-args branch added.
//! Bytes are u8, positions and counts usize.

// A WireText arg value: the host tags `typeof` and writes a number as JS `String(n)` (GAPFIX16-S4: no f64 payload enum).
pub enum ArgVal { Str(String), Num(String), Other }
pub struct WireArg { pub name: String, pub value: ArgVal }
// `args` is `Option<Vec<WireArg>>` in Rust; an Option<Vec<_>> field in an entry record is refused (GAPFIX11-D1).
pub struct WireText { pub key: String, pub has_args: bool, pub args: Vec<WireArg> }
#[derive(Clone, Copy)]
pub enum FileKind { Added, Modified, Deleted, Unknown }
pub struct WriteFile {
    pub path: String, pub kind: FileKind, pub added: Option<usize>, pub removed: Option<usize>, pub binary: Option<bool>,
    pub reason: Option<String>, pub reason_i18n: Option<WireText>,
}
#[derive(Clone, Copy)]
pub enum OpKind { Apply, Undo }
#[derive(Clone, Copy)]
pub enum By { Main, User }
#[derive(Clone, Copy)]
pub enum Stage { Preparing, Writing, Done, Partial, Failed, Interrupted }
#[derive(Clone, Copy)]
pub enum FileAction { Write, Delete }
#[derive(Clone, Copy)]
pub enum FileResult { Pending, Written, Deleted, Skipped, Failed }
// `merged?: true` in Lair: false is absent.
pub struct OpFile { pub path: String, pub action: FileAction, pub result: FileResult, pub merged: bool, pub reason: Option<String> }
pub struct Op {
    pub id: String, pub kind: OpKind, pub attempt_id: String, pub stage: Stage, pub started_at: String, pub by: Option<By>,
    pub undo_of: Option<String>, pub completed_at: Option<String>, pub files: Vec<OpFile>, pub error: Option<String>,
}
#[derive(Clone, Copy)]
pub enum PState { Apply, Same, Conflict }
pub struct PItem { pub path: String, pub action: FileAction, pub state: PState, pub reason: Option<String>, pub reason_i18n: Option<WireText> }
pub struct Preview {
    pub error: Option<String>, pub version: String, pub items: Vec<PItem>, pub write: usize, pub remove: usize, pub same: usize,
    pub conflicts: usize, pub blocked: Option<String>, pub blocked_i18n: Option<WireText>,
}
#[derive(Clone, Copy)]
pub enum Outcome { Applied, Partial, Failed, Stale, Blocked, Undone, Discarded, Nothing, Scheduled }
pub struct Change { pub outcome: Outcome, pub message: String, pub message_i18n: Option<WireText>, pub op: Option<Op> }
#[derive(Clone, Copy)]
pub enum AStatus { Running, Completed, Failed, Timeout, Stopped, Interrupted, Unknown, Preparing }
// `resultUnknown?: true` is a bool (false is absent); `ignoredNew` / `files` are `Option<Vec<_>>` in Rust (GAPFIX11-D1).
pub struct Attempt {
    pub id: String, pub index: usize, pub engine: String, pub model: String, pub status: AStatus, pub started_at: String,
    pub completed_at: Option<String>, pub result_unknown: bool, pub reply: Option<String>, pub partial_reply: Option<String>,
    pub error: Option<String>, pub has_ignored_new: bool, pub ignored_new: Vec<String>, pub files_error: Option<String>,
    pub files_error_i18n: Option<WireText>, pub blocked: Option<String>, pub blocked_i18n: Option<WireText>, pub has_place: bool,
    pub has_files: bool, pub files: Vec<WriteFile>,
}
// `Applied` would carry `by: Option<By>`; an enum-typed payload field is refused at the entry (LMAPWD-G1), so `by`
// sits next to the outcome as `outcome_by`. `ops` is `Option<Vec<Op>>` in Rust (GAPFIX11-D1).
pub enum WOutcome { Applied { at: String, attempt_id: String, op_id: String }, Discarded { at: String } }
pub struct Write { pub attempts: Vec<Attempt>, pub has_ops: bool, pub ops: Vec<Op>, pub outcome: Option<WOutcome>, pub outcome_by: Option<By> }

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

/// JS `.length`: UTF-16 units of a UTF-8 text.
fn units(t: &str) -> usize {
    t.chars().map(char::len_utf16).sum()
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

// putScrubbed: a text value goes through `scrub` (the field type is Option<String>).
fn put_scrubbed(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); scrubbed_val(out, t); }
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

// ---------------------------------------------------------------- name writers

fn push_file_kind(out: &mut String, k: FileKind) {
    lit(out, match k { FileKind::Added => "added", FileKind::Modified => "modified", FileKind::Deleted => "deleted", FileKind::Unknown => "unknown" });
}

fn push_op_kind(out: &mut String, k: OpKind) {
    lit(out, match k { OpKind::Apply => "apply", OpKind::Undo => "undo" });
}

fn push_by(out: &mut String, b: By) {
    lit(out, match b { By::Main => "main", By::User => "user" });
}

fn push_stage(out: &mut String, s: Stage) {
    lit(out, match s {
        Stage::Preparing => "preparing", Stage::Writing => "writing", Stage::Done => "done", Stage::Partial => "partial",
        Stage::Failed => "failed", Stage::Interrupted => "interrupted",
    });
}

fn push_action(out: &mut String, a: FileAction) {
    lit(out, match a { FileAction::Write => "write", FileAction::Delete => "delete" });
}

fn push_result(out: &mut String, r: FileResult) {
    lit(out, match r {
        FileResult::Pending => "pending", FileResult::Written => "written", FileResult::Deleted => "deleted",
        FileResult::Skipped => "skipped", FileResult::Failed => "failed",
    });
}

fn push_pstate(out: &mut String, s: PState) {
    lit(out, match s { PState::Apply => "apply", PState::Same => "same", PState::Conflict => "conflict" });
}

fn push_outcome(out: &mut String, o: Outcome) {
    lit(out, match o {
        Outcome::Applied => "applied", Outcome::Partial => "partial", Outcome::Failed => "failed", Outcome::Stale => "stale",
        Outcome::Blocked => "blocked", Outcome::Undone => "undone", Outcome::Discarded => "discarded", Outcome::Nothing => "nothing",
        Outcome::Scheduled => "scheduled",
    });
}

fn push_status(out: &mut String, s: AStatus) {
    lit(out, match s {
        AStatus::Running => "running", AStatus::Completed => "completed", AStatus::Failed => "failed", AStatus::Timeout => "timeout",
        AStatus::Stopped => "stopped", AStatus::Interrupted => "interrupted", AStatus::Unknown => "unknown", AStatus::Preparing => "preparing",
    });
}

// pickSet(x, ['by']): the key only when there is a `by`.
fn put_by(out: &mut String, key: &str, v: Option<By>) {
    if let Some(b) = v {
        lit(out, key);
        push_by(out, b);
        lit(out, "\"");
    }
}

// ---------------------------------------------------------------- writeFileOf

fn push_write_file(out: &mut String, f: &WriteFile) {
    lit(out, "{\"path\":");
    text_val(out, &f.path);
    lit(out, ",\"kind\":\"");
    push_file_kind(out, f.kind);
    lit(out, "\"");
    put_uint(out, ",\"added\":", f.added);
    put_uint(out, ",\"removed\":", f.removed);
    put_bool(out, ",\"binary\":", f.binary);
    put_scrubbed(out, ",\"reason\":", &f.reason);
    put_i18n(out, ",\"reasonI18n\":", &f.reason_i18n, true);
    lit(out, "}");
}

pub fn write_file_of(file: &WriteFile) -> String {
    let mut out = String::with_capacity(96 + file.path.len());
    push_write_file(&mut out, file);
    out
}

// ---------------------------------------------------------------- writeOpOf

fn push_op_file(out: &mut String, f: &OpFile) {
    lit(out, "{\"path\":");
    text_val(out, &f.path);
    lit(out, ",\"action\":\"");
    push_action(out, f.action);
    lit(out, "\",\"result\":\"");
    push_result(out, f.result);
    lit(out, "\"");
    if f.merged { lit(out, ",\"merged\":true"); }
    put_scrubbed(out, ",\"reason\":", &f.reason);
    lit(out, "}");
}

fn push_op(out: &mut String, op: &Op) {
    lit(out, "{\"id\":");
    text_val(out, &op.id);
    lit(out, ",\"kind\":\"");
    push_op_kind(out, op.kind);
    lit(out, "\",\"attemptId\":");
    text_val(out, &op.attempt_id);
    lit(out, ",\"stage\":\"");
    push_stage(out, op.stage);
    lit(out, "\",\"startedAt\":");
    text_val(out, &op.started_at);
    put_by(out, ",\"by\":\"", op.by);
    put(out, ",\"undoOf\":", &op.undo_of);
    put(out, ",\"completedAt\":", &op.completed_at);
    lit(out, ",\"files\":[");
    for (i, f) in op.files.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_op_file(out, f);
    }
    lit(out, "]");
    put_scrubbed(out, ",\"error\":", &op.error);
    lit(out, "}");
}

pub fn write_op_of(op: &Op) -> String {
    let mut out = String::with_capacity(160 + op.id.len() + 96 * op.files.len());
    push_op(&mut out, op);
    out
}

// ---------------------------------------------------------------- delegationPreviewOf

fn push_item(out: &mut String, item: &PItem) {
    lit(out, "{\"path\":");
    text_val(out, &item.path);
    lit(out, ",\"action\":\"");
    push_action(out, item.action);
    lit(out, "\",\"state\":\"");
    push_pstate(out, item.state);
    lit(out, "\"");
    put_scrubbed(out, ",\"reason\":", &item.reason);
    put_i18n(out, ",\"reasonI18n\":", &item.reason_i18n, true);
    lit(out, "}");
}

pub fn delegation_preview_of(preview: &Preview) -> String {
    let mut out = String::with_capacity(160 + preview.version.len() + 96 * preview.items.len());
    lit(&mut out, "{\"version\":");
    text_val(&mut out, &preview.version);
    lit(&mut out, ",\"items\":[");
    for (i, item) in preview.items.iter().enumerate() {
        if i > 0 { lit(&mut out, ","); }
        push_item(&mut out, item);
    }
    lit(&mut out, "],\"write\":");
    uint_val(&mut out, preview.write);
    lit(&mut out, ",\"remove\":");
    uint_val(&mut out, preview.remove);
    lit(&mut out, ",\"same\":");
    uint_val(&mut out, preview.same);
    lit(&mut out, ",\"conflicts\":");
    uint_val(&mut out, preview.conflicts);
    put_scrubbed(&mut out, ",\"error\":", &preview.error);
    put(&mut out, ",\"blocked\":", &preview.blocked);
    put_i18n(&mut out, ",\"blockedI18n\":", &preview.blocked_i18n, false);
    lit(&mut out, "}");
    out
}

// ---------------------------------------------------------------- delegationChangeOf

// An option of a record is read through a parameter: a borrowed record's Option<record> field cannot be matched (LMAPVZ-G1).
fn push_change_op(out: &mut String, v: &Option<Op>) {
    let Some(op) = v else { return };
    lit(out, ",\"op\":");
    push_op(out, op);
}

pub fn delegation_change_of(result: &Change) -> String {
    let mut out = String::with_capacity(256 + result.message.len());
    lit(&mut out, "{\"outcome\":\"");
    push_outcome(&mut out, result.outcome);
    lit(&mut out, "\",\"message\":");
    scrubbed_val(&mut out, &result.message);
    put_i18n(&mut out, ",\"messageI18n\":", &result.message_i18n, true);
    push_change_op(&mut out, &result.op);
    lit(&mut out, "}");
    out
}

// ---------------------------------------------------------------- writeOf

fn push_attempt(out: &mut String, a: &Attempt) {
    lit(out, "{\"id\":");
    text_val(out, &a.id);
    lit(out, ",\"index\":");
    uint_val(out, a.index);
    lit(out, ",\"engine\":");
    text_val(out, &a.engine);
    lit(out, ",\"model\":");
    text_val(out, &a.model);
    lit(out, ",\"status\":\"");
    push_status(out, a.status);
    lit(out, "\",\"startedAt\":");
    text_val(out, &a.started_at);
    put(out, ",\"completedAt\":", &a.completed_at);
    if a.result_unknown { lit(out, ",\"resultUnknown\":true"); }
    put(out, ",\"reply\":", &a.reply);
    put(out, ",\"partialReply\":", &a.partial_reply);
    put(out, ",\"error\":", &a.error);
    if a.has_ignored_new {
        lit(out, ",\"ignoredNew\":[");
        for (i, p) in a.ignored_new.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            text_val(out, p);
        }
        lit(out, "]");
    }
    put_scrubbed(out, ",\"filesError\":", &a.files_error);
    put_scrubbed(out, ",\"blocked\":", &a.blocked);
    put_i18n(out, ",\"filesErrorI18n\":", &a.files_error_i18n, true);
    put_i18n(out, ",\"blockedI18n\":", &a.blocked_i18n, true);
    lit(out, if a.has_place { ",\"hasPlace\":true" } else { ",\"hasPlace\":false" });
    if a.has_files {
        lit(out, ",\"files\":[");
        for (i, f) in a.files.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            push_write_file(out, f);
        }
        lit(out, "]");
    }
    lit(out, "}");
}

// outcome.kind === 'applied' ? { kind, at, attemptId, opId, ...pickSet(outcome, ['by']) } : { kind, at }.
fn push_wresult(out: &mut String, v: &Option<WOutcome>, by: Option<By>) {
    let Some(o) = v else { return };
    match o {
        WOutcome::Applied { at, attempt_id, op_id } => {
            lit(out, ",\"outcome\":{\"kind\":\"applied\",\"at\":");
            text_val(out, at);
            lit(out, ",\"attemptId\":");
            text_val(out, attempt_id);
            lit(out, ",\"opId\":");
            text_val(out, op_id);
            put_by(out, ",\"by\":\"", by);
        }
        WOutcome::Discarded { at } => {
            lit(out, ",\"outcome\":{\"kind\":\"discarded\",\"at\":");
            text_val(out, at);
        }
    }
    lit(out, "}");
}

pub fn write_of(write: &Write) -> String {
    let mut out = String::with_capacity(64 + 320 * write.attempts.len() + 256 * write.ops.len());
    lit(&mut out, "{\"attempts\":[");
    for (i, a) in write.attempts.iter().enumerate() {
        if i > 0 { lit(&mut out, ","); }
        push_attempt(&mut out, a);
    }
    lit(&mut out, "]");
    if write.has_ops {
        lit(&mut out, ",\"ops\":[");
        for (i, op) in write.ops.iter().enumerate() {
            if i > 0 { lit(&mut out, ","); }
            push_op(&mut out, op);
        }
        lit(&mut out, "]");
    }
    push_wresult(&mut out, &write.outcome, write.outcome_by);
    lit(&mut out, "}");
    out
}
