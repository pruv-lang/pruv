//! LMAP-WJ hand Rust: Lair f049c81ab src/remote/phone-shapes.ts delegationOf (448-466), delegationExtrasOf (387-421), cut (37),
//! firstLine (39-42), RUN_STATUS (160-162), pickSet (313-317), TARGET_KEYS (319), writeOf (365-384) with writeFileOf /
//! putScrubbed / writeOpOf (323-342), put (44-46), putI18n (49-52), scrubWireArgs (1187-1189) and src/shared/i18n/wire.ts
//! isWireText (39-46). Same types, fns and loops as root.pruv. `delegation_of` writes the `JSON.stringify` text of the Lair
//! `Json` object in one pass into one reserved `String` (keys in insertion order).
//! Copied read-only: `space_at`, `space_before`, `units`, the `scrub` byte scan, `cut`, `first_line` and their private fns
//! from bench/l3/phonetext / phonequeue (LMAP-TN, LMAP-VZ), `RunStatus`, `push_status_label`, `spush`, `push_first`; the
//! writer and the write-delegation shapers from bench/l3/delegwrite (LMAP-WD); `hex_digit` / `push_escaped` from jsonkeep.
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

pub enum RunStatus { Running, Completed, Failed, Interrupted, Unknown, Timeout, Stopped, Other(String) }

// A Delegation status the union does not list (the open `RUN_STATUS[item.status] ?? item.status` case) is `Other(raw)`;
// the host passes `Other` only for a text that is none of the seven names (RunStatus is the phonequeue enum).
#[derive(Clone, Copy)]
pub enum Mode { Research, Generate, Command, Write, Check }
#[derive(Clone, Copy)]
pub enum Proc { Alive, Gone, Unchecked }
// `exitCode !== undefined`: absent is skipped, null (a signal end or unknown) is written `null`, a number is written.
pub enum ExitCode { Absent, Signal, Code(i64) }
// `Usage`: `cachedInputTokens: number | null` is always written (null for None); `cacheWriteTokens?` only when present.
pub struct Usage { pub input_tokens: i64, pub cached_input_tokens: Option<i64>, pub output_tokens: i64, pub cache_write_tokens: Option<i64> }
pub struct StartAccount { pub id: Option<String>, pub name: Option<String> }
// `credit?: true` / `allBlocked?: true`: false is absent. The host lists the fields in the interface order of start-choice.ts.
pub struct StartChoice {
  pub engine: String, pub to_engine: Option<String>, pub to_model: Option<String>, pub from_account: Option<StartAccount>,
  pub to_account: Option<StartAccount>, pub reason: String, pub credit: bool, pub scope: Option<String>, pub all_blocked: bool, pub reset_at: Option<String>,
}
pub struct Target { pub engine: Option<String>, pub model: Option<String>, pub effort: Option<String>, pub account: Option<String> }
pub struct Requested { pub role: Option<String>, pub mode: Option<String>, pub folder: Option<String>, pub timeout_minutes: Option<i64>, pub target: Option<Target> }
pub struct Direct {
  pub request_id: Option<String>, pub client_request_id: Option<String>, pub task: Option<String>, pub at: Option<String>, pub approval: Option<String>,
  pub role: Option<String>, pub mode: Option<String>, pub folder: Option<String>, pub timeout_minutes: Option<i64>, pub target: Option<Target>,
  pub continue_of: Option<String>,
}
pub struct Handoff { pub from: String, pub to: String, pub reason: String, pub cause: Option<String>, pub id: Option<String>, pub at: Option<String> }
pub struct MainApply { pub attempt: i64, pub at: String, pub state: String, pub detail: Option<String>, pub by: Option<String> }
pub struct Account { pub id: String, pub name: String }
pub struct Pending { pub id: String, pub command: String, pub cwd: String, pub reason: String, pub at: String }
pub struct Activity {
  pub total: i64, pub read: i64, pub search: i64, pub list: i64, pub command: i64, pub web: i64, pub edit: i64, pub other: i64, pub failed: i64, pub unconfirmed: i64,
  pub capped: Option<bool>,
}
// `item.resolved` is `resolved_by` + `has_filled` + `filled` (`Option<Vec<_>>` and an Option<record> holding a Vec are refused: GAPFIX11-D1, LMAPPLAN116-G1).
// `item.write` is the separate `has_write` / `write` entry params (j1g refused a Write field, j1h accepted the param).
// `costUsd` arrives as the host's `String(n)` (no f64 on rs/llvm: LG-26); `finite` decides null.
pub struct Delegation {
  pub id: String, pub turn_id: String, pub engine: Option<String>, pub model: Option<String>, pub mode: Mode, pub directory: String, pub status: RunStatus,
  pub created_at: String, pub usage: Option<Usage>, pub completed_at: Option<String>, pub has_result: Option<bool>, pub result_truncated: Option<bool>,
  pub error: Option<String>, pub error_i18n: Option<WireText>, pub cost_usd_text: Option<String>, pub delivered_turn_id: Option<String>,
  pub outcome: Option<String>, pub unknown_reason: Option<String>, pub unknown_reason_i18n: Option<WireText>, pub unknown_process: Option<Proc>,
  pub unknown_released_at: Option<String>, pub task: String, pub command: Option<String>, pub description: Option<String>,
  pub timeout_minutes: Option<i64>, pub role: Option<String>, pub policy_source: Option<String>, pub effort: Option<String>,
  pub fallback: Option<String>, pub origin: Option<String>, pub retry_of: Option<String>, pub attempt: Option<i64>, pub exit_code: ExitCode,
  pub fallback_i18n: Option<WireText>, pub start_choice: Option<StartChoice>, pub account: Option<Account>, pub requested: Option<Requested>,
  pub direct: Option<Direct>, pub resolved_by: Option<String>, pub has_filled: bool, pub filled: Vec<String>, pub pending_approval: Option<Pending>,
  pub main_apply: Option<MainApply>, pub deadline_at: Option<String>, pub corrected_at: Option<String>,
  pub correction_delivered_turn_id: Option<String>, pub handoffs: Vec<Handoff>, pub delivery_wait: bool, pub delivery_canceled: bool,
  pub followup_of: Option<String>, pub followup_count: Option<i64>, pub followup_allowed: bool, pub activity_summary: Option<Activity>,
}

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

fn put_uint(out: &mut String, key: &str, v: Option<usize>) {
    if let Some(n) = v { lit(out, key); uint_val(out, n); }
}

fn put_int(out: &mut String, key: &str, v: Option<i64>) {
    if let Some(n) = v { lit(out, key); int_val(out, n); }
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

// Summary builder: a push that would pass 1e6 bytes (the domain of `cut`) is dropped (out of the judged range).
const SUMMARY_CAP: usize = 1_000_000;

fn spush(s: &mut String, t: &str) {
    if s.len() + t.len() <= SUMMARY_CAP { s.push_str(t); }
}

// firstLine(t, max) pushed to a summary; a `t` past the domain of `first_line` (1e6 bytes) pushes nothing.
fn push_first(s: &mut String, t: &str, max: usize) {
    if t.len() <= SUMMARY_CAP { spush(s, &first_line(t, max)); }
}

// RUN_STATUS[status] ?? status.
fn push_status_label(s: &mut String, st: &RunStatus) {
    spush(s, match st {
        RunStatus::Running => "도는 중", RunStatus::Completed => "끝남", RunStatus::Failed => "실패",
        RunStatus::Interrupted => "중단됨", RunStatus::Unknown => "결과 불명", RunStatus::Timeout => "시간 초과",
        RunStatus::Stopped => "멈춤", RunStatus::Other(raw) => raw,
    });
}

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

// ---------------------------------------------------------------- pickSet / number / name writers (delegationOf)

// A decimal number text the host wrote with JS `String(n)`; JSON.stringify writes a non-finite number as null.
fn put_num(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v {
        lit(out, key);
        if finite(t) { lit(out, t); } else { lit(out, "null"); }
    }
}

// The opener of a pickSet object member: `{` for the first present key, `,` after it.
fn pre(out: &mut String, first: bool) {
    if first { lit(out, "{"); } else { lit(out, ","); }
}

fn pick_str(out: &mut String, first: bool, key: &str, v: &Option<String>) {
    if let Some(t) = v {
        pre(out, first);
        lit(out, key);
        text_val(out, t);
    }
}

fn pick_int(out: &mut String, first: bool, key: &str, v: Option<i64>) {
    if let Some(n) = v {
        pre(out, first);
        lit(out, key);
        int_val(out, n);
    }
}

// The closer of a pickSet object: `{}` when no key was present.
fn pick_end(out: &mut String, first: bool) {
    if first { lit(out, "{}"); } else { lit(out, "}"); }
}

fn push_mode(out: &mut String, m: Mode) {
    lit(out, match m { Mode::Research => "research", Mode::Generate => "generate", Mode::Command => "command", Mode::Write => "write", Mode::Check => "check" });
}

fn push_proc(out: &mut String, p: Proc) {
    lit(out, match p { Proc::Alive => "alive", Proc::Gone => "gone", Proc::Unchecked => "unchecked" });
}

// `put(out, 'unknownProcess', ...)` only for the three listed texts: the type is the closed enum, so Some always writes.
fn put_proc(out: &mut String, key: &str, v: Option<Proc>) {
    if let Some(p) = v {
        lit(out, key);
        push_proc(out, p);
        lit(out, "\"");
    }
}

// pickSet(target, TARGET_KEYS).
fn push_target(out: &mut String, t: &Target) {
    let mut first = true;
    pick_str(out, first, "\"engine\":", &t.engine);
    first = first && t.engine.is_none();
    pick_str(out, first, "\"model\":", &t.model);
    first = first && t.model.is_none();
    pick_str(out, first, "\"effort\":", &t.effort);
    first = first && t.effort.is_none();
    pick_str(out, first, "\"account\":", &t.account);
    first = first && t.account.is_none();
    pick_end(out, first);
}

// `value` truthiness of an optional text: present and not empty.
fn has_text(v: &Option<String>) -> bool {
    if let Some(t) = v { return !t.is_empty(); }
    false
}

// requested = pickSet(item.requested, ['role', 'mode', 'folder', 'timeoutMinutes']); requested.target = pickSet(target, TARGET_KEYS).
fn push_requested(out: &mut String, r: &Requested) {
    let mut first = true;
    pick_str(out, first, "\"role\":", &r.role);
    first = first && r.role.is_none();
    pick_str(out, first, "\"mode\":", &r.mode);
    first = first && r.mode.is_none();
    pick_str(out, first, "\"folder\":", &r.folder);
    first = first && r.folder.is_none();
    pick_int(out, first, "\"timeoutMinutes\":", r.timeout_minutes);
    first = first && r.timeout_minutes.is_none();
    if let Some(t) = &r.target {
        pre(out, first);
        first = false;
        lit(out, "\"target\":");
        push_target(out, t);
    }
    pick_end(out, first);
}

// direct = pickSet(item.direct, [requestId, clientRequestId, task, at, approval, role, mode, folder, timeoutMinutes]); direct.target = ...
fn push_direct(out: &mut String, d: &Direct) {
    let mut first = true;
    pick_str(out, first, "\"requestId\":", &d.request_id);
    first = first && d.request_id.is_none();
    pick_str(out, first, "\"clientRequestId\":", &d.client_request_id);
    first = first && d.client_request_id.is_none();
    pick_str(out, first, "\"task\":", &d.task);
    first = first && d.task.is_none();
    pick_str(out, first, "\"at\":", &d.at);
    first = first && d.at.is_none();
    pick_str(out, first, "\"approval\":", &d.approval);
    first = first && d.approval.is_none();
    pick_str(out, first, "\"role\":", &d.role);
    first = first && d.role.is_none();
    pick_str(out, first, "\"mode\":", &d.mode);
    first = first && d.mode.is_none();
    pick_str(out, first, "\"folder\":", &d.folder);
    first = first && d.folder.is_none();
    pick_int(out, first, "\"timeoutMinutes\":", d.timeout_minutes);
    first = first && d.timeout_minutes.is_none();
    if let Some(t) = &d.target {
        pre(out, first);
        first = false;
        lit(out, "\"target\":");
        push_target(out, t);
    }
    pick_end(out, first);
}

// A StartChoice account: `{ id?, name? }` as JSON.stringify writes it.
fn push_start_account(out: &mut String, a: &StartAccount) {
    let mut first = true;
    pick_str(out, first, "\"id\":", &a.id);
    first = first && a.id.is_none();
    pick_str(out, first, "\"name\":", &a.name);
    first = first && a.name.is_none();
    pick_end(out, first);
}

// put(out, 'startChoice', item.startChoice): the whole object, keys in the interface order, undefined keys dropped.
fn push_start_choice(out: &mut String, c: &StartChoice) {
    lit(out, "{\"engine\":");
    text_val(out, &c.engine);
    put(out, ",\"toEngine\":", &c.to_engine);
    put(out, ",\"toModel\":", &c.to_model);
    if let Some(a) = &c.from_account {
        lit(out, ",\"fromAccount\":");
        push_start_account(out, a);
    }
    if let Some(a) = &c.to_account {
        lit(out, ",\"toAccount\":");
        push_start_account(out, a);
    }
    lit(out, ",\"reason\":");
    text_val(out, &c.reason);
    if c.credit { lit(out, ",\"credit\":true"); }
    put(out, ",\"scope\":", &c.scope);
    if c.all_blocked { lit(out, ",\"allBlocked\":true"); }
    put(out, ",\"resetAt\":", &c.reset_at);
    lit(out, "}");
}

// usage: `item.usage ?? null`.
fn push_usage(out: &mut String, u: &Option<Usage>) {
    let Some(x) = u else { lit(out, "null"); return };
    lit(out, "{\"inputTokens\":");
    int_val(out, x.input_tokens);
    lit(out, ",\"cachedInputTokens\":");
    match x.cached_input_tokens { Some(n) => int_val(out, n), None => lit(out, "null") }
    lit(out, ",\"outputTokens\":");
    int_val(out, x.output_tokens);
    put_int(out, ",\"cacheWriteTokens\":", x.cache_write_tokens);
    lit(out, "}");
}

fn push_handoff(out: &mut String, h: &Handoff) {
    lit(out, "{\"from\":");
    text_val(out, &h.from);
    lit(out, ",\"to\":");
    text_val(out, &h.to);
    lit(out, ",\"reason\":");
    text_val(out, &h.reason);
    put(out, ",\"cause\":", &h.cause);
    put(out, ",\"id\":", &h.id);
    put(out, ",\"at\":", &h.at);
    lit(out, "}");
}

// pickSet(item.activitySummary, [total, read, search, list, command, web, edit, other, failed, unconfirmed, capped]).
fn push_activity(out: &mut String, a: &Activity) {
    lit(out, "{\"total\":");
    int_val(out, a.total);
    lit(out, ",\"read\":");
    int_val(out, a.read);
    lit(out, ",\"search\":");
    int_val(out, a.search);
    lit(out, ",\"list\":");
    int_val(out, a.list);
    lit(out, ",\"command\":");
    int_val(out, a.command);
    lit(out, ",\"web\":");
    int_val(out, a.web);
    lit(out, ",\"edit\":");
    int_val(out, a.edit);
    lit(out, ",\"other\":");
    int_val(out, a.other);
    lit(out, ",\"failed\":");
    int_val(out, a.failed);
    lit(out, ",\"unconfirmed\":");
    int_val(out, a.unconfirmed);
    put_bool(out, ",\"capped\":", a.capped);
    lit(out, "}");
}

// The `summary` template of delegationOf before its cut.
fn delegation_summary(item: &Delegation) -> String {
    let mut s = String::new();
    spush(&mut s, "위임(");
    spush(&mut s, match item.mode { Mode::Command => "명령", Mode::Research => "조사", Mode::Check => "조사", Mode::Generate => "생성", Mode::Write => "생성" });
    spush(&mut s, ") · ");
    push_status_label(&mut s, &item.status);
    if let Some(e) = &item.error {
        if !e.is_empty() {
            spush(&mut s, " · ");
            push_first(&mut s, e, 80);
        }
    }
    s
}

// writeOf(item.write) pushed into the delegation text.
fn push_write(out: &mut String, write: &Write) {
    lit(out, "{\"attempts\":[");
    for (i, a) in write.attempts.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_attempt(out, a);
    }
    lit(out, "]");
    if write.has_ops {
        lit(out, ",\"ops\":[");
        for (i, op) in write.ops.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            push_op(out, op);
        }
        lit(out, "]");
    }
    push_wresult(out, &write.outcome, write.outcome_by);
    lit(out, "}");
}

// delegationExtrasOf: the contract 2 members, in the Lair insertion order, in four parts (a smaller proof each).
// executor .. fallbackI18n
fn extras_a(out: &mut String, item: &Delegation) {
    match item.mode {
        Mode::Command => lit(out, ",\"executor\":{\"kind\":\"shell\"}"),
        _ => lit(out, ",\"executor\":{\"kind\":\"worker\"}"),
    }
    put(out, ",\"unknownReleasedAt\":", &item.unknown_released_at);
    lit(out, ",\"task\":");
    text_val(out, &item.task);
    put(out, ",\"command\":", &item.command);
    put(out, ",\"description\":", &item.description);
    put_int(out, ",\"timeoutMinutes\":", item.timeout_minutes);
    put(out, ",\"role\":", &item.role);
    put(out, ",\"policySource\":", &item.policy_source);
    put(out, ",\"effort\":", &item.effort);
    put(out, ",\"fallback\":", &item.fallback);
    put(out, ",\"origin\":", &item.origin);
    put(out, ",\"retryOf\":", &item.retry_of);
    put_int(out, ",\"attempt\":", item.attempt);
    match item.exit_code {
        ExitCode::Absent => {}
        ExitCode::Signal => lit(out, ",\"exitCode\":null"),
        ExitCode::Code(n) => {
            lit(out, ",\"exitCode\":");
            int_val(out, n);
        }
    }
    if has_text(&item.fallback) { put_i18n(out, ",\"fallbackI18n\":", &item.fallback_i18n, false); }
}

// startChoice .. pendingApproval
fn extras_b(out: &mut String, item: &Delegation) {
    if let Some(c) = &item.start_choice {
        lit(out, ",\"startChoice\":");
        push_start_choice(out, c);
    }
    if let Some(a) = &item.account {
        lit(out, ",\"account\":{\"id\":");
        text_val(out, &a.id);
        lit(out, ",\"name\":");
        text_val(out, &a.name);
        lit(out, "}");
    }
    if let Some(r) = &item.requested {
        lit(out, ",\"requested\":");
        push_requested(out, r);
    }
    if let Some(d) = &item.direct {
        lit(out, ",\"direct\":");
        push_direct(out, d);
    }
    if let Some(by) = &item.resolved_by {
        lit(out, ",\"resolved\":{\"by\":");
        text_val(out, by);
        if item.has_filled {
            lit(out, ",\"filled\":[");
            for (i, f) in item.filled.iter().enumerate() {
                if i > 0 { lit(out, ","); }
                text_val(out, f);
            }
            lit(out, "]");
        }
        lit(out, "}");
    }
    if let Some(p) = &item.pending_approval {
        lit(out, ",\"pendingApproval\":{\"id\":");
        text_val(out, &p.id);
        lit(out, ",\"command\":");
        text_val(out, &p.command);
        lit(out, ",\"cwd\":");
        text_val(out, &p.cwd);
        lit(out, ",\"reason\":");
        text_val(out, &p.reason);
        lit(out, ",\"at\":");
        text_val(out, &p.at);
        lit(out, "}");
    }
}

// write .. handoffs
fn extras_c(out: &mut String, item: &Delegation, has_write: bool, write: &Write) {
    if has_write {
        lit(out, ",\"write\":");
        push_write(out, write);
    }
    if let Some(m) = &item.main_apply {
        lit(out, ",\"mainApply\":{\"attempt\":");
        int_val(out, m.attempt);
        lit(out, ",\"at\":");
        text_val(out, &m.at);
        lit(out, ",\"state\":");
        text_val(out, &m.state);
        put(out, ",\"detail\":", &m.detail);
        put(out, ",\"by\":", &m.by);
        lit(out, "}");
    }
    put(out, ",\"deadlineAt\":", &item.deadline_at);
    put(out, ",\"correctedAt\":", &item.corrected_at);
    put(out, ",\"correctionDeliveredTurnId\":", &item.correction_delivered_turn_id);
    if !item.handoffs.is_empty() {
        lit(out, ",\"handoffs\":[");
        for (i, h) in item.handoffs.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            push_handoff(out, h);
        }
        lit(out, "]");
    }
}

// deliveryWait .. activitySummary
fn extras_d(out: &mut String, item: &Delegation) {
    if item.delivery_wait { lit(out, ",\"deliveryWait\":true"); }
    if item.delivery_canceled { lit(out, ",\"deliveryCanceled\":true"); }
    put(out, ",\"followupOf\":", &item.followup_of);
    put_int(out, ",\"followupCount\":", item.followup_count);
    if let Some(d) = &item.direct { put(out, ",\"continueOf\":", &d.continue_of); }
    if item.followup_allowed { lit(out, ",\"followupAllowed\":true"); }
    if let Some(a) = &item.activity_summary {
        lit(out, ",\"activitySummary\":");
        push_activity(out, a);
    }
}

fn push_extras(out: &mut String, item: &Delegation, has_write: bool, write: &Write) {
    extras_a(out, item);
    extras_b(out, item);
    extras_c(out, item, has_write, write);
    extras_d(out, item);
}

// delegationOf(item, contract): contract 1 lowers command / check / write to research and leaves the contract 2 members out.
pub fn delegation_of(item: &Delegation, has_write: bool, write: &Write, contract: i64) -> String {
    let mut o = String::with_capacity(1024 + item.id.len() + item.turn_id.len() + item.directory.len() + item.task.len() + item.created_at.len() + 320 * write.attempts.len() + 256 * write.ops.len());
    lit(&mut o, "{\"id\":");
    text_val(&mut o, &item.id);
    lit(&mut o, ",\"turnId\":");
    text_val(&mut o, &item.turn_id);
    lit(&mut o, ",\"engine\":");
    match &item.engine { Some(e) => text_val(&mut o, e), None => lit(&mut o, "\"claude\"") }
    lit(&mut o, ",\"model\":");
    match &item.model { Some(m) => text_val(&mut o, m), None => lit(&mut o, "\"shell\"") }
    let lowered = contract < 2 && matches!(item.mode, Mode::Command | Mode::Check | Mode::Write);
    lit(&mut o, ",\"mode\":\"");
    if lowered { lit(&mut o, "research"); } else { push_mode(&mut o, item.mode); }
    lit(&mut o, "\",\"directory\":");
    text_val(&mut o, &item.directory);
    lit(&mut o, ",\"status\":");
    push_run_status(&mut o, &item.status);
    lit(&mut o, ",\"createdAt\":");
    text_val(&mut o, &item.created_at);
    lit(&mut o, ",\"usage\":");
    push_usage(&mut o, &item.usage);
    lit(&mut o, ",\"summary\":");
    let full = delegation_summary(item);
    let summary = cut(&full, 200);
    text_val(&mut o, &summary);
    put(&mut o, ",\"completedAt\":", &item.completed_at);
    put_bool(&mut o, ",\"hasResult\":", item.has_result);
    put_bool(&mut o, ",\"resultTruncated\":", item.result_truncated);
    put(&mut o, ",\"error\":", &item.error);
    put_num(&mut o, ",\"costUsd\":", &item.cost_usd_text);
    put(&mut o, ",\"deliveredTurnId\":", &item.delivered_turn_id);
    put(&mut o, ",\"outcome\":", &item.outcome);
    if has_text(&item.error) { put_i18n(&mut o, ",\"errorI18n\":", &item.error_i18n, false); }
    if has_text(&item.unknown_reason) {
        put(&mut o, ",\"unknownReason\":", &item.unknown_reason);
        put_i18n(&mut o, ",\"unknownReasonI18n\":", &item.unknown_reason_i18n, false);
    }
    put_proc(&mut o, ",\"unknownProcess\":\"", item.unknown_process);
    if contract >= 2 { push_extras(&mut o, item, has_write, write); }
    lit(&mut o, "}");
    o
}
