//! LMAP-XD hand Rust: Lair dc75b4738 src/remote/phone-shapes.ts turnOf lines 1073-1172. Same types, fns and loops as root.pruv.
//! Copied read-only: scrub / JSON writer / evidence from bench/l3/evidview/hand, the app action line from bench/l3/cardver/hand,
//! rewind_of from bench/l3/turnside/hand. Bytes are u8, positions and counts usize.

// A WireText arg value: the host tags `typeof` and writes a number as JS `String(n)` (GAPFIX16-S4: no f64 payload enum).
pub enum ArgVal { Str(String), Num(String), Other }

pub struct WireArg { pub name: String, pub value: ArgVal }

// `args` is `Option<Vec<WireArg>>` in Rust; an Option<Vec<_>> field in an entry record is refused (GAPFIX11-D1).
pub struct WireText { pub key: String, pub has_args: bool, pub args: Vec<WireArg> }

// One slot of a `fooI18n` list after the host's typeof reads: `null`, an object read as a WireText (Pruv runs isWireText), or anything else.
// A Vec of a payload enum (`Slot { Null, Text(WireText), Bad }`) is refused as a record field (LMAPPLAN117-G2).
pub enum SlotKind { Null, Text, Bad }
pub struct Slot { pub kind: SlotKind, pub text: Option<WireText> }

pub enum DocKind { Pdf, Docx, Xlsx, Csv, Text, Image, Unknown, Unsupported }
pub enum Origin { Request, Project }
pub enum SrcMode { Full, Search }

// DocLocView; docLocOf writes the kind's keys in the order page, from, to, sheet, range, row1, row2, col1, col2.
pub enum Loc { Page(usize), Block(usize, usize), Cells(String, String, usize, usize, usize, usize), Lines(usize, usize), Image }

pub struct Source {
    pub n: usize, pub name: String, pub kind: DocKind, pub origin: Origin,
    pub attachment_id: Option<String>, pub project_id: Option<String>, pub source_id: Option<String>,
    pub mode: SrcMode, pub included: usize, pub total: usize,
    pub omitted: Vec<String>, pub has_omitted_i18n: bool, pub omitted_i18n: Vec<Slot>,
    pub notes: Vec<String>, pub has_notes_i18n: bool, pub notes_i18n: Vec<Slot>,
}
pub struct Cite { pub s: usize, pub c: usize, pub loc: Loc, pub turn_id: Option<String> }
pub struct Skipped { pub name: String, pub origin: Origin, pub reason: String, pub reason_i18n: Option<WireText> }
pub struct Evidence {
    pub sources: Vec<Source>, pub cited: Vec<Cite>, pub unknown: Vec<String>,
    pub cited_dropped: Option<usize>, pub items_dropped: Option<usize>, pub sources_dropped: Option<usize>, pub skipped: Vec<Skipped>,
}

pub enum Control { Enforced, SearchOnly, Unforced }
pub enum SearchStatus { Fine, Empty, Failed, Unknown }
pub struct Search { pub i: usize, pub q: String, pub status: SearchStatus, pub error: Option<String> }
pub struct WSource { pub n: usize, pub url: String, pub host: String, pub title: Option<String>, pub out_of_scope: bool }
pub enum CiteState { Opened, Listed, OpenFailed, OpenUnknown, SameHost, Trimmed, Unknown }
pub struct Ref { pub n: usize, pub turn_id: Option<String> }
pub struct WCite { pub url: String, pub state: CiteState, pub cite_ref: Option<Ref>, pub out_of_scope: bool }
pub struct Dropped { pub searches: Option<usize>, pub sources: Option<usize>, pub cited: Option<usize> }
// `policy: { off?, sites?, control }` is flattened into Web: a direct record holding a Vec<String> beside Vec<record> siblings is refused (LMAPPLAN117-G1).
pub struct Web {
    pub off: bool, pub has_sites: bool, pub sites: Vec<String>, pub control: Control,
    pub searches: Vec<Search>, pub sources: Vec<WSource>, pub cited: Vec<WCite>, pub dropped: Option<Dropped>,
}

#[derive(Clone, Copy)]
pub enum Effect { Read, View, Change }
#[derive(Clone, Copy)]
pub enum AOutcome { Done, Accepted, Blocked, Conflict, Partial, Failed, Unknown }
pub struct Display { pub effect: Option<Effect>, pub outcome: Option<AOutcome>, pub detail: Option<String>, pub detail_i18n: Option<WireText> }
pub struct Rec { pub id: String, pub action: String, pub summary: String, pub at: String, pub ok: bool, pub auto: bool, pub display: Option<Display> }

pub enum EngineId { Codex, Claude, Grok, Agy, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
// `Open` is the TS value 'none'.
pub enum Sandbox { ReadOnly, Open, WorkspaceWrite, FullAccess }
pub enum Approval { Ask, Workspace, Full }
pub enum ReqMode { Research, Plan, Execute }
pub struct Account { pub id: String, pub name: String }
// `effort?: string | null`
pub enum Effort { Absent, Null, Text(String) }
pub struct Context { pub tokens: usize, pub max: usize }
pub enum HMode { Full, Delta }
pub struct HSummary { pub compaction_id: String, pub engine: String, pub covers: usize, pub chars: usize, pub kind_summary: bool, pub skipped: Option<usize> }
pub struct HRestart { pub compaction_id: String, pub engine: String, pub turns: usize, pub documents: usize, pub chars: usize }
pub struct HImported { pub compaction_id: String, pub engine: String, pub chars: usize }
pub struct Reloc { pub from: String, pub to: String }
pub struct Question { pub title: String, pub has_options: bool, pub options: Vec<String> }
pub struct AsyncQ { pub id: String, pub at: String, pub text: Option<String>, pub questions: Vec<Question> }
pub enum DocSource { Attachment, Result, Project }
pub enum AttMode { Reference, Copy }
pub struct Doc { pub name: String, pub path: String, pub source: DocSource, pub mode: Option<AttMode> }
pub enum AskState { Pending, Started, Done, Skipped, Failed, Interrupted, Cancelled }
pub struct Ask { pub id: String, pub next: String, pub reason: Option<String>, pub documents: Vec<Doc>, pub asked_at: String, pub state: AskState, pub state_reason: Option<String> }
pub enum PlanStatus { Pending, Approved, Dismissed, Superseded }
pub enum PlanSource { ExitPlan, Answer }
pub struct Copied { pub session_id: String, pub turn_id: String }
pub enum ImportEngine { Claude, Codex, Grok, Opencode, Qwen }
pub struct Imported { pub engine: ImportEngine, pub tools: Option<usize>, pub clipped: bool }
pub enum Via { Local, Remote, Ai }
pub struct Sent { pub via: Via, pub device_name: Option<String>, pub session_id: String, pub session_title: Option<String>, pub chain_count: Option<usize> }
pub enum FKind { Added, Deleted, Modified }
pub enum FSource { Both, Observed, Engine }
pub struct CFile { pub path: String, pub kind: FKind, pub added: Option<usize>, pub removed: Option<usize>, pub source: FSource, pub uncertain: bool }
pub enum XKind { Both, Unsure, Command, Terminal, Temporary }
pub struct Cross { pub session_id: String, pub turn_id: Option<String>, pub title: String, pub kind: XKind, pub temporary: bool, pub has_paths: bool, pub paths: Vec<String>, pub more: Option<usize> }
pub enum LangCode { Ko, En, Ja, Zh }
pub enum LangReason { Setting, Screen, Written, Previous }
pub struct Lang { pub code: LangCode, pub name: String, pub reason: LangReason, pub changed_from: Option<LangCode> }
pub enum MState { Sent, Withdrawn, Off }
pub enum MReason { Temporary, SessionOff, Empty }
pub enum Scope { Global, Project, Session }
pub struct MemCand { pub key: String, pub text: String, pub scope: Scope, pub project_id: Option<String>, pub sensitive: Option<String>, pub expires_at: Option<String> }
pub enum RKind { User, Project, Local, Managed, Memory, Other }
pub struct RuleFile { pub path: String, pub kind: RKind, pub label: Option<String>, pub tokens: Option<usize> }
pub struct TurnContext { pub project_path: String, pub worktree_id: Option<String> }
pub enum Why { NoBefore, Moved }
pub enum Rewind { Skip, Available, Unavailable, UnavailableWhy(Why) }
// Records holding a Vec are flattened as `has_*` + fields (GAPFIX11-D1 open half); `cp_*` is the checkpoint slot rewindOf reads.
pub struct Tail {
  pub has_execution: bool, pub ex_engine: EngineId, pub ex_model: String, pub ex_project_path: String, pub ex_sandbox: Sandbox, pub ex_account: Option<Account>,
  pub ex_login_name: Option<String>, pub ex_approval: Option<Approval>, pub ex_effort: Effort, pub ex_mode: Option<ReqMode>,
  pub has_engine_models: bool, pub engine_models: Vec<String>, pub context: Option<Context>,
  pub has_handoff: bool, pub h_mode: HMode, pub h_from: Vec<String>, pub h_turns: usize, pub h_omitted: usize, pub h_clipped: Option<bool>, pub h_decisions: usize,
  pub h_attachments: usize, pub h_chars: usize, pub h_recovered: Option<bool>, pub h_summary: Option<HSummary>, pub h_restart: Option<HRestart>,
  pub h_imported_skipped: Option<usize>, pub h_imported_summary: Option<HImported>,
  pub relocated: Option<Reloc>, pub has_delivery: bool, pub d_ids: Vec<String>, pub d_chars: usize, pub d_child_ids: Vec<String>,
  pub app_actions: Vec<Rec>, pub async_questions: Vec<AsyncQ>, pub restart_ask: Option<Ask>,
  pub has_plan: bool, pub p_text: String, pub p_hash: String, pub p_status: PlanStatus, pub p_source: PlanSource, pub p_created_at: String, pub p_execution_turn_id: Option<String>,
  pub plan_of: Option<String>, pub revise_of: Option<String>, pub copied_from: Option<Copied>, pub imported: Option<Imported>, pub sent_from: Option<Sent>,
  pub has_checkpoint: bool, pub has_files: bool, pub files: Vec<CFile>, pub files_dropped: Option<usize>, pub files_partial: bool, pub cross: Vec<Cross>,
  pub cp_before: Option<String>, pub cp_kept_entries: usize, pub cp_before_missing: Option<String>, pub cp_dir: String, pub cp_worktree_id: Option<String>,
  pub answer_language: Option<Lang>, pub has_evidence: bool,
  pub has_memory: bool, pub m_state: MState, pub m_reason: Option<MReason>, pub m_count: Option<usize>, pub memory_candidates: Vec<MemCand>, pub memory_auto: bool,
  pub has_rules: bool, pub r_version: String, pub r_chars: usize, pub r_has_files: bool, pub r_files: Vec<RuleFile>, pub r_memory_dir: Option<String>
}

// ---- copied: scrub, JSON writer, evidence (bench/l3/evidview) ----
const CAP: usize = 1 << 39;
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

// A scrubbed JSON string value; a text past the domain of `scrub` (1e6 bytes) writes "" (out of the judged range).
const SCRUB_CAP: usize = 1_000_000;

fn scrubbed_val(out: &mut String, t: &str) {
    if t.len() <= SCRUB_CAP { text_val(out, &scrub(t)); } else { lit(out, "\"\""); }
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
fn push_wire(out: &mut String, w: &WireText, scrub_args: bool) {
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

fn put_i18n(out: &mut String, key: &str, v: &Option<WireText>, scrub_args: bool) {
    let Some(w) = v else { return };
    if !is_wire_text(w) { return; }
    lit(out, key);
    push_wire(out, w, scrub_args);
}

// putI18nList: the list is carried only when it has the raw length, every slot is null or a WireText, and some slot is not null.
// 0 null, 1 a WireText that passes isWireText, 2 refused (a Bad slot, a Text slot without text, or a failed isWireText).
fn slot_code(s: &Slot) -> i64 {
    match s.kind {
        SlotKind::Null => 0,
        SlotKind::Bad => 2,
        SlotKind::Text => match &s.text { Some(w) => { if !is_wire_text(w) { return 2; } 1 } None => 2 },
    }
}

fn slots_ok(has: bool, slots: &[Slot], raw: &[String]) -> bool {
    if !has || slots.len() != raw.len() { return false; }
    let mut some = false;
    for s in slots {
        let c = slot_code(s);
        if c == 2 { return false; }
        if c == 1 { some = true; }
    }
    some
}

fn push_slot(out: &mut String, s: &Slot) {
    match s.kind {
        SlotKind::Text => { if let Some(w) = &s.text { push_wire(out, w, true); } }
        SlotKind::Null => lit(out, "null"),
        SlotKind::Bad => lit(out, "null"),
    }
}

// `key` is `,"<outKey>I18n":`.
fn put_i18n_list(out: &mut String, key: &str, has: bool, slots: &[Slot], raw: &[String]) {
    if !slots_ok(has, slots, raw) { return; }
    lit(out, key);
    lit(out, "[");
    for (i, s) in slots.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_slot(out, s);
    }
    lit(out, "]");
}

fn bool_val(out: &mut String, b: bool) { lit(out, if b { "true" } else { "false" }); }

fn push_kind(out: &mut String, k: &DocKind) {
    lit(out, match k {
        DocKind::Pdf => "\"pdf\"", DocKind::Docx => "\"docx\"", DocKind::Xlsx => "\"xlsx\"", DocKind::Csv => "\"csv\"", DocKind::Text => "\"text\"",
        DocKind::Image => "\"image\"", DocKind::Unknown => "\"unknown\"", DocKind::Unsupported => "\"unsupported\"",
    });
}

fn push_origin(out: &mut String, o: &Origin) { lit(out, match o { Origin::Request => "\"request\"", Origin::Project => "\"project\"" }); }

fn push_mode(out: &mut String, m: &SrcMode) { lit(out, match m { SrcMode::Full => "\"full\"", SrcMode::Search => "\"search\"" }); }

fn push_control(out: &mut String, c: &Control) { lit(out, match c { Control::Enforced => "\"enforced\"", Control::SearchOnly => "\"search-only\"", Control::Unforced => "\"none\"" }); }

fn push_status(out: &mut String, s: &SearchStatus) {
    lit(out, match s { SearchStatus::Fine => "\"ok\"", SearchStatus::Empty => "\"empty\"", SearchStatus::Failed => "\"failed\"", SearchStatus::Unknown => "\"unknown\"" });
}

fn push_state(out: &mut String, s: &CiteState) {
    lit(out, match s {
        CiteState::Opened => "\"opened\"", CiteState::Listed => "\"listed\"", CiteState::OpenFailed => "\"open-failed\"", CiteState::OpenUnknown => "\"open-unknown\"",
        CiteState::SameHost => "\"same-host\"", CiteState::Trimmed => "\"trimmed\"", CiteState::Unknown => "\"unknown\"",
    });
}



// docLocOf
fn push_loc(out: &mut String, loc: &Loc) {
    match loc {
        Loc::Page(page) => { lit(out, "{\"kind\":\"page\",\"page\":"); uint_val(out, *page); }
        Loc::Block(from, to) => { lit(out, "{\"kind\":\"block\",\"from\":"); uint_val(out, *from); lit(out, ",\"to\":"); uint_val(out, *to); }
        Loc::Cells(sheet, range, row1, row2, col1, col2) => {
            lit(out, "{\"kind\":\"cells\",\"sheet\":"); text_val(out, sheet);
            lit(out, ",\"range\":"); text_val(out, range);
            lit(out, ",\"row1\":"); uint_val(out, *row1);
            lit(out, ",\"row2\":"); uint_val(out, *row2);
            lit(out, ",\"col1\":"); uint_val(out, *col1);
            lit(out, ",\"col2\":"); uint_val(out, *col2);
        }
        Loc::Lines(from, to) => { lit(out, "{\"kind\":\"lines\",\"from\":"); uint_val(out, *from); lit(out, ",\"to\":"); uint_val(out, *to); }
        Loc::Image => { lit(out, "{\"kind\":\"image\""); }
    }
    lit(out, "}");
}

// `[...list.map(scrub)]` plus the i18n list, for one source list (omitted / notes).
fn push_scrubbed_list(out: &mut String, key: &str, i18n_key: &str, list: &[String], has: bool, slots: &[Slot]) {
    if list.is_empty() { return; }
    lit(out, key);
    lit(out, "[");
    for (i, t) in list.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        scrubbed_val(out, t);
    }
    lit(out, "]");
    put_i18n_list(out, i18n_key, has, slots, list);
}

fn push_source(out: &mut String, s: &Source) {
    lit(out, "{\"n\":"); uint_val(out, s.n);
    lit(out, ",\"name\":"); text_val(out, &s.name);
    lit(out, ",\"kind\":"); push_kind(out, &s.kind);
    lit(out, ",\"origin\":"); push_origin(out, &s.origin);
    put(out, ",\"attachmentId\":", &s.attachment_id);
    put(out, ",\"projectId\":", &s.project_id);
    put(out, ",\"sourceId\":", &s.source_id);
    lit(out, ",\"mode\":"); push_mode(out, &s.mode);
    lit(out, ",\"included\":"); uint_val(out, s.included);
    lit(out, ",\"total\":"); uint_val(out, s.total);
    push_scrubbed_list(out, ",\"omitted\":", ",\"omittedI18n\":", &s.omitted, s.has_omitted_i18n, &s.omitted_i18n);
    push_scrubbed_list(out, ",\"notes\":", ",\"notesI18n\":", &s.notes, s.has_notes_i18n, &s.notes_i18n);
    lit(out, "}");
}

fn push_cite(out: &mut String, c: &Cite) {
    lit(out, "{\"s\":"); uint_val(out, c.s);
    lit(out, ",\"c\":"); uint_val(out, c.c);
    lit(out, ",\"loc\":"); push_loc(out, &c.loc);
    put(out, ",\"turnId\":", &c.turn_id);
    lit(out, "}");
}

fn push_skip(out: &mut String, k: &Skipped) {
    lit(out, "{\"name\":"); text_val(out, &k.name);
    lit(out, ",\"origin\":"); push_origin(out, &k.origin);
    lit(out, ",\"reason\":"); scrubbed_val(out, &k.reason);
    put_i18n(out, ",\"reasonI18n\":", &k.reason_i18n, true);
    lit(out, "}");
}

fn push_skipped(out: &mut String, items: &[Skipped]) {
    lit(out, "[");
    for (i, k) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_skip(out, k);
    }
    lit(out, "]");
}

fn push_search(out: &mut String, s: &Search) {
    lit(out, "{\"i\":"); uint_val(out, s.i);
    lit(out, ",\"q\":"); text_val(out, &s.q);
    lit(out, ",\"status\":"); push_status(out, &s.status);
    if let Some(e) = &s.error {
        if !e.is_empty() { lit(out, ",\"error\":"); scrubbed_val(out, e); }
    }
    lit(out, "}");
}

fn push_searches(out: &mut String, items: &[Search]) {
    for (i, s) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_search(out, s);
    }
}

fn push_wsource(out: &mut String, s: &WSource) {
    lit(out, "{\"n\":"); uint_val(out, s.n);
    lit(out, ",\"url\":"); text_val(out, &s.url);
    lit(out, ",\"host\":"); text_val(out, &s.host);
    put(out, ",\"title\":", &s.title);
    if s.out_of_scope { lit(out, ",\"outOfScope\":true"); }
    lit(out, "}");
}

fn push_wsources(out: &mut String, items: &[WSource]) {
    for (i, s) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_wsource(out, s);
    }
}

fn push_wcite(out: &mut String, c: &WCite) {
    lit(out, "{\"url\":"); text_val(out, &c.url);
    lit(out, ",\"state\":"); push_state(out, &c.state);
    if let Some(r) = &c.cite_ref {
        lit(out, ",\"ref\":{\"n\":"); uint_val(out, r.n);
        put(out, ",\"turnId\":", &r.turn_id);
        lit(out, "}");
    }
    if c.out_of_scope { lit(out, ",\"outOfScope\":true"); }
    lit(out, "}");
}

fn push_wcites(out: &mut String, items: &[WCite]) {
    for (i, c) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_wcite(out, c);
    }
}

// webEvidenceOf
fn push_web(out: &mut String, web: &Web) {
    lit(out, "{\"policy\":{\"control\":"); push_control(out, &web.control);
    if web.off { lit(out, ",\"off\":true"); }
    if web.has_sites {
        lit(out, ",\"sites\":[");
        for (i, t) in web.sites.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            text_val(out, t);
        }
        lit(out, "]");
    }
    lit(out, "},\"searches\":[");
    push_searches(out, &web.searches);
    lit(out, "],\"sources\":[");
    push_wsources(out, &web.sources);
    lit(out, "],\"cited\":[");
    push_wcites(out, &web.cited);
    lit(out, "]");
    if let Some(d) = &web.dropped {
        lit(out, ",\"dropped\":{");
        let mut first = true;
        if let Some(n) = d.searches { lit(out, "\"searches\":"); uint_val(out, n); first = false; }
        if let Some(n) = d.sources { if !first { lit(out, ","); } lit(out, "\"sources\":"); uint_val(out, n); first = false; }
        if let Some(n) = d.cited { if !first { lit(out, ","); } lit(out, "\"cited\":"); uint_val(out, n); }
        lit(out, "}");
    }
    lit(out, "}");
}

fn push_sources(out: &mut String, items: &[Source]) {
    for (i, s) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_source(out, s);
    }
}

fn push_cites(out: &mut String, items: &[Cite]) {
    for (i, c) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_cite(out, c);
    }
}

fn push_unknown(out: &mut String, items: &[String]) {
    for (i, t) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        text_val(out, t);
    }
}

// evidenceOf (evidview `evidence_of`, appending to `out` instead of returning a new String).
fn push_evidence(o: &mut String, ev: &Evidence, has_web: bool, web: &Web) {
    lit(o, "{\"sources\":[");
    push_sources(o, &ev.sources);
    lit(o, "],\"cited\":[");
    push_cites(o, &ev.cited);
    lit(o, "],\"unknown\":[");
    push_unknown(o, &ev.unknown);
    lit(o, "]");
    put_uint(o, ",\"citedDropped\":", ev.cited_dropped);
    put_uint(o, ",\"itemsDropped\":", ev.items_dropped);
    put_uint(o, ",\"sourcesDropped\":", ev.sources_dropped);
    if !ev.skipped.is_empty() {
        lit(o, ",\"skipped\":");
        push_skipped(o, &ev.skipped);
    }
    if has_web {
        lit(o, ",\"web\":");
        push_web(o, web);
    }
    lit(o, "}");
}

// ---- copied: app action line (bench/l3/cardver) ----
// A boolean member.
fn put_bool(out: &mut String, key: &str, b: bool) {
    lit(out, key);
    lit(out, if b { "true" } else { "false" });
}

// An array of strings: `[` `"a","b"` `]`.
fn push_strings(out: &mut String, items: &[String]) {
    lit(out, "[");
    for (i, t) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        text_val(out, t);
    }
    lit(out, "]");
}

fn push_effect(out: &mut String, v: Effect) {
    lit(out, match v {
        Effect::Read => "\"read\"",
        Effect::View => "\"view\"",
        Effect::Change => "\"change\"",
    });
}

fn push_aoutcome(out: &mut String, v: AOutcome) {
    lit(out, match v {
        AOutcome::Done => "\"done\"",
        AOutcome::Accepted => "\"accepted\"",
        AOutcome::Blocked => "\"blocked\"",
        AOutcome::Conflict => "\"conflict\"",
        AOutcome::Partial => "\"partial\"",
        AOutcome::Failed => "\"failed\"",
        AOutcome::Unknown => "\"unknown\"",
    });
}

// ---- appActionLineOf ----
// Whether the display object has a member: pickSet of effect / outcome / detail, then a valid detailI18n.
fn display_present(d: &Display) -> bool {
    d.effect.is_some() || d.outcome.is_some() || d.detail.is_some() || d.detail_i18n.as_ref().is_some_and(is_wire_text)
}

fn push_display(out: &mut String, d: &Display) {
    lit(out, ",\"display\":{");
    let mut first = true;
    if let Some(e) = d.effect {
        lit(out, "\"effect\":");
        push_effect(out, e);
        first = false;
    }
    if let Some(e) = d.outcome {
        if !first { lit(out, ","); }
        lit(out, "\"outcome\":");
        push_aoutcome(out, e);
        first = false;
    }
    if let Some(t) = &d.detail {
        if !first { lit(out, ","); }
        lit(out, "\"detail\":");
        text_val(out, t);
        first = false;
    }
    if first { put_i18n(out, "\"detailI18n\":", &d.detail_i18n, false); }
    else { put_i18n(out, ",\"detailI18n\":", &d.detail_i18n, false); }
    lit(out, "}");
}

// appActionLineOf (cardver `app_action_line_of`, appending to `out`): `display` only when it has a member.
fn push_app_action(o: &mut String, r: &Rec) {
    lit(o, "{\"id\":");
    text_val(o, &r.id);
    lit(o, ",\"action\":");
    text_val(o, &r.action);
    lit(o, ",\"summary\":");
    text_val(o, &r.summary);
    lit(o, ",\"at\":");
    text_val(o, &r.at);
    put_bool(o, ",\"ok\":", r.ok);
    put_bool(o, ",\"auto\":", r.auto);
    if let Some(d) = &r.display {
        if display_present(d) { push_display(o, d); }
    }
    lit(o, "}");
}

// ---- copied: rewindOf (bench/l3/turnside `rewind_of`, reading the borrowed Tail fields) ----
fn wt_eq(a: &Option<String>, b: &Option<String>) -> bool {
    match a {
        Some(x) => match b { Some(y) => x == y, None => x.is_empty() },
        None => match b { Some(y) => y.is_empty(), None => true },
    }
}

fn rewind_of(t: &Tail, ctx: &Option<TurnContext>) -> Rewind {
    let Some(c) = ctx else { return Rewind::Skip; };
    if t.copied_from.is_some() || t.imported.is_some() { return Rewind::Skip; }
    if !t.has_checkpoint { return Rewind::Unavailable; }
    let other = t.has_execution && matches!(t.ex_mode, Some(ReqMode::Plan) | Some(ReqMode::Research));
    if other || !t.has_execution { return Rewind::Unavailable; }
    let no_before = !matches!(&t.cp_before, Some(b) if !b.is_empty());
    if no_before && t.cp_kept_entries == 0 {
        if matches!(&t.cp_before_missing, Some(m) if !m.is_empty()) { return Rewind::UnavailableWhy(Why::NoBefore); }
        return Rewind::Unavailable;
    }
    if t.cp_dir != c.project_path || !wt_eq(&t.cp_worktree_id, &c.worktree_id) { return Rewind::UnavailableWhy(Why::Moved); }
    Rewind::Available
}

// ---- turnOf tail (lines 1073-1172): enum names ----
fn push_engine(out: &mut String, v: &EngineId) {
    lit(out, match v {
        EngineId::Codex => "\"codex\"", EngineId::Claude => "\"claude\"", EngineId::Grok => "\"grok\"", EngineId::Agy => "\"agy\"",
        EngineId::Opencode => "\"opencode\"", EngineId::Kiro => "\"kiro\"", EngineId::Qwen => "\"qwen\"", EngineId::Gemini => "\"gemini\"",
        EngineId::Copilot => "\"copilot\"", EngineId::Cursor => "\"cursor\"",
    });
}
fn push_sandbox(out: &mut String, v: &Sandbox) {
    lit(out, match v { Sandbox::ReadOnly => "\"read-only\"", Sandbox::Open => "\"none\"", Sandbox::WorkspaceWrite => "\"workspace-write\"", Sandbox::FullAccess => "\"full-access\"" });
}
fn push_approval(out: &mut String, v: &Approval) {
    lit(out, match v { Approval::Ask => "\"ask\"", Approval::Workspace => "\"workspace\"", Approval::Full => "\"full\"" });
}
fn push_req_mode(out: &mut String, v: &ReqMode) {
    lit(out, match v { ReqMode::Research => "\"research\"", ReqMode::Plan => "\"plan\"", ReqMode::Execute => "\"execute\"" });
}
fn push_hmode(out: &mut String, v: &HMode) { lit(out, match v { HMode::Full => "\"full\"", HMode::Delta => "\"delta\"" }); }
fn push_doc_source(out: &mut String, v: &DocSource) {
    lit(out, match v { DocSource::Attachment => "\"attachment\"", DocSource::Result => "\"result\"", DocSource::Project => "\"project\"" });
}
fn push_att_mode(out: &mut String, v: &AttMode) { lit(out, match v { AttMode::Reference => "\"reference\"", AttMode::Copy => "\"copy\"" }); }
fn push_ask_state(out: &mut String, v: &AskState) {
    lit(out, match v {
        AskState::Pending => "\"pending\"", AskState::Started => "\"started\"", AskState::Done => "\"done\"", AskState::Skipped => "\"skipped\"",
        AskState::Failed => "\"failed\"", AskState::Interrupted => "\"interrupted\"", AskState::Cancelled => "\"cancelled\"",
    });
}
fn push_plan_status(out: &mut String, v: &PlanStatus) {
    lit(out, match v { PlanStatus::Pending => "\"pending\"", PlanStatus::Approved => "\"approved\"", PlanStatus::Dismissed => "\"dismissed\"", PlanStatus::Superseded => "\"superseded\"" });
}
fn push_plan_source(out: &mut String, v: &PlanSource) { lit(out, match v { PlanSource::ExitPlan => "\"exit-plan\"", PlanSource::Answer => "\"answer\"" }); }
fn push_import_engine(out: &mut String, v: &ImportEngine) {
    lit(out, match v { ImportEngine::Claude => "\"claude\"", ImportEngine::Codex => "\"codex\"", ImportEngine::Grok => "\"grok\"", ImportEngine::Opencode => "\"opencode\"", ImportEngine::Qwen => "\"qwen\"" });
}
fn push_file_kind(out: &mut String, v: &FKind) { lit(out, match v { FKind::Added => "\"added\"", FKind::Deleted => "\"deleted\"", FKind::Modified => "\"modified\"" }); }
fn push_file_source(out: &mut String, v: &FSource) { lit(out, match v { FSource::Both => "\"both\"", FSource::Observed => "\"observed\"", FSource::Engine => "\"engine\"" }); }
fn push_cross_kind(out: &mut String, v: &XKind) {
    lit(out, match v { XKind::Both => "\"both\"", XKind::Unsure => "\"unsure\"", XKind::Command => "\"command\"", XKind::Terminal => "\"terminal\"", XKind::Temporary => "\"temporary\"" });
}
fn push_rule_kind(out: &mut String, v: &RKind) {
    lit(out, match v { RKind::User => "\"user\"", RKind::Project => "\"project\"", RKind::Local => "\"local\"", RKind::Managed => "\"managed\"", RKind::Memory => "\"memory\"", RKind::Other => "\"other\"" });
}
fn push_lang_code(out: &mut String, v: &LangCode) { lit(out, match v { LangCode::Ko => "\"ko\"", LangCode::En => "\"en\"", LangCode::Ja => "\"ja\"", LangCode::Zh => "\"zh\"" }); }
fn push_lang_reason(out: &mut String, v: &LangReason) {
    lit(out, match v { LangReason::Setting => "\"setting\"", LangReason::Screen => "\"screen\"", LangReason::Written => "\"written\"", LangReason::Previous => "\"previous\"" });
}
fn push_memory_state(out: &mut String, v: &MState) { lit(out, match v { MState::Sent => "\"sent\"", MState::Withdrawn => "\"withdrawn\"", MState::Off => "\"off\"" }); }
fn push_memory_reason(out: &mut String, v: &MReason) { lit(out, match v { MReason::Temporary => "\"temporary\"", MReason::SessionOff => "\"session-off\"", MReason::Empty => "\"empty\"" }); }
fn push_scope(out: &mut String, v: &Scope) { lit(out, match v { Scope::Global => "\"global\"", Scope::Project => "\"project\"", Scope::Session => "\"session\"" }); }

// ---- turnOf tail: writers ----

// The key of a member of the top object; `,` before every member but the first (`out` starts as `{`).
fn member(out: &mut String, key: &str) {
    if out.len() > 1 { lit(out, ","); }
    lit(out, key);
}
// A key and a text value.
fn field(out: &mut String, key: &str, v: &str) {
    lit(out, key);
    text_val(out, v);
}
// A key and a count.
fn count_field(out: &mut String, key: &str, v: usize) {
    lit(out, key);
    uint_val(out, v);
}

// execution (1073-1081) with `mode` appended last (1111).
fn push_execution(o: &mut String, t: &Tail) {
    member(o, "\"execution\":{\"engine\":");
    push_engine(o, &t.ex_engine);
    field(o, ",\"model\":", &t.ex_model);
    field(o, ",\"projectPath\":", &t.ex_project_path);
    lit(o, ",\"sandbox\":");
    push_sandbox(o, &t.ex_sandbox);
    match &t.ex_account {
        Some(a) => {
            field(o, ",\"account\":{\"id\":", &a.id);
            field(o, ",\"name\":", &a.name);
            lit(o, "}");
        }
        None => {
            if let Some(n) = &t.ex_login_name {
                lit(o, ",\"engineLoginName\":");
                scrubbed_val(o, n);
            }
        }
    }
    if let Some(a) = &t.ex_approval {
        lit(o, ",\"approval\":");
        push_approval(o, a);
    }
    match &t.ex_effort {
        Effort::Absent => {}
        Effort::Null => lit(o, ",\"effort\":null"),
        Effort::Text(s) => field(o, ",\"effort\":", s),
    }
    if let Some(m) = &t.ex_mode {
        lit(o, ",\"mode\":");
        push_req_mode(o, m);
    }
    lit(o, "}");
}

// handoff (1085-1088): the stored object without `text`, in the declared key order (KD-1).
fn push_handoff(o: &mut String, t: &Tail) {
    member(o, "\"handoff\":{\"mode\":");
    push_hmode(o, &t.h_mode);
    lit(o, ",\"from\":");
    push_strings(o, &t.h_from);
    count_field(o, ",\"turns\":", t.h_turns);
    count_field(o, ",\"omitted\":", t.h_omitted);
    if let Some(b) = t.h_clipped { put_bool(o, ",\"clipped\":", b); }
    count_field(o, ",\"decisions\":", t.h_decisions);
    count_field(o, ",\"attachments\":", t.h_attachments);
    count_field(o, ",\"chars\":", t.h_chars);
    if let Some(b) = t.h_recovered { put_bool(o, ",\"recovered\":", b); }
    if let Some(s) = &t.h_summary {
        field(o, ",\"summary\":{\"compactionId\":", &s.compaction_id);
        field(o, ",\"engine\":", &s.engine);
        count_field(o, ",\"covers\":", s.covers);
        count_field(o, ",\"chars\":", s.chars);
        if s.kind_summary { lit(o, ",\"kind\":\"summary\""); }
        put_uint(o, ",\"skipped\":", s.skipped);
        lit(o, "}");
    }
    if let Some(r) = &t.h_restart {
        field(o, ",\"restart\":{\"compactionId\":", &r.compaction_id);
        field(o, ",\"engine\":", &r.engine);
        count_field(o, ",\"turns\":", r.turns);
        count_field(o, ",\"documents\":", r.documents);
        count_field(o, ",\"chars\":", r.chars);
        lit(o, "}");
    }
    put_uint(o, ",\"importedSkipped\":", t.h_imported_skipped);
    if let Some(s) = &t.h_imported_summary {
        field(o, ",\"importedSummary\":{\"compactionId\":", &s.compaction_id);
        field(o, ",\"engine\":", &s.engine);
        count_field(o, ",\"chars\":", s.chars);
        lit(o, "}");
    }
    lit(o, "}");
}

// execution .. delivery (1073-1093).
fn push_run(o: &mut String, t: &Tail) {
    if t.has_execution { push_execution(o, t); }
    if t.has_engine_models {
        member(o, "\"engineModels\":");
        push_strings(o, &t.engine_models);
    }
    if let Some(c) = &t.context {
        member(o, "\"context\":{\"tokens\":");
        uint_val(o, c.tokens);
        count_field(o, ",\"max\":", c.max);
        lit(o, "}");
    }
    if t.has_handoff { push_handoff(o, t); }
    if let Some(r) = &t.relocated {
        member(o, "\"relocated\":{\"from\":");
        text_val(o, &r.from);
        field(o, ",\"to\":", &r.to);
        lit(o, "}");
    }
    if t.has_delivery {
        member(o, "\"delivery\":{\"delegationIds\":");
        push_strings(o, &t.d_ids);
        count_field(o, ",\"chars\":", t.d_chars);
        if !t.d_child_ids.is_empty() {
            lit(o, ",\"childIds\":");
            push_strings(o, &t.d_child_ids);
        }
        lit(o, "}");
    }
}

fn push_question(o: &mut String, q: &Question) {
    field(o, "{\"title\":", &q.title);
    if q.has_options {
        lit(o, ",\"options\":");
        push_strings(o, &q.options);
    }
    lit(o, "}");
}

fn push_async(o: &mut String, a: &AsyncQ) {
    field(o, "{\"id\":", &a.id);
    field(o, ",\"at\":", &a.at);
    lit(o, ",\"questions\":[");
    for (i, q) in a.questions.iter().enumerate() {
        if i > 0 { lit(o, ","); }
        push_question(o, q);
    }
    lit(o, "]");
    put(o, ",\"text\":", &a.text);
    lit(o, "}");
}

fn push_doc(o: &mut String, d: &Doc) {
    field(o, "{\"name\":", &d.name);
    field(o, ",\"path\":", &d.path);
    lit(o, ",\"source\":");
    push_doc_source(o, &d.source);
    if let Some(m) = &d.mode {
        lit(o, ",\"mode\":");
        push_att_mode(o, m);
    }
    lit(o, "}");
}

fn push_ask(o: &mut String, a: &Ask) {
    member(o, "\"restartAsk\":{\"id\":");
    text_val(o, &a.id);
    field(o, ",\"next\":", &a.next);
    lit(o, ",\"documents\":[");
    for (i, d) in a.documents.iter().enumerate() {
        if i > 0 { lit(o, ","); }
        push_doc(o, d);
    }
    field(o, "],\"askedAt\":", &a.asked_at);
    lit(o, ",\"state\":");
    push_ask_state(o, &a.state);
    put(o, ",\"reason\":", &a.reason);
    put(o, ",\"stateReason\":", &a.state_reason);
    lit(o, "}");
}

// appActions, asyncQuestions, restartAsk (1094-1109).
fn push_asks(o: &mut String, t: &Tail) {
    if !t.app_actions.is_empty() {
        member(o, "\"appActions\":[");
        for (i, r) in t.app_actions.iter().enumerate() {
            if i > 0 { lit(o, ","); }
            push_app_action(o, r);
        }
        lit(o, "]");
    }
    if !t.async_questions.is_empty() {
        member(o, "\"asyncQuestions\":[");
        for (i, a) in t.async_questions.iter().enumerate() {
            if i > 0 { lit(o, ","); }
            push_async(o, a);
        }
        lit(o, "]");
    }
    if let Some(a) = &t.restart_ask { push_ask(o, a); }
}

fn push_sent(o: &mut String, s: &Sent) {
    member(o, "\"sentFrom\":{\"via\":");
    match s.via {
        Via::Local => lit(o, "\"local\""),
        Via::Remote => {
            lit(o, "\"remote\"");
            put(o, ",\"deviceName\":", &s.device_name);
        }
        Via::Ai => {
            field(o, "\"ai\",\"sessionId\":", &s.session_id);
            put(o, ",\"sessionTitle\":", &s.session_title);
            put_uint(o, ",\"chainCount\":", s.chain_count);
        }
    }
    lit(o, "}");
}

// plan .. sentFrom (1112-1131).
fn push_origins(o: &mut String, t: &Tail) {
    if t.has_plan {
        member(o, "\"plan\":{\"text\":");
        text_val(o, &t.p_text);
        field(o, ",\"hash\":", &t.p_hash);
        lit(o, ",\"status\":");
        push_plan_status(o, &t.p_status);
        lit(o, ",\"source\":");
        push_plan_source(o, &t.p_source);
        field(o, ",\"createdAt\":", &t.p_created_at);
        put(o, ",\"executionTurnId\":", &t.p_execution_turn_id);
        lit(o, "}");
    }
    if let Some(p) = &t.plan_of {
        member(o, "\"planOf\":");
        text_val(o, p);
    }
    if let Some(p) = &t.revise_of {
        member(o, "\"reviseOf\":");
        text_val(o, p);
    }
    if let Some(c) = &t.copied_from {
        member(o, "\"copiedFrom\":{\"sessionId\":");
        text_val(o, &c.session_id);
        field(o, ",\"turnId\":", &c.turn_id);
        lit(o, "}");
    }
    if let Some(m) = &t.imported {
        member(o, "\"imported\":{\"engine\":");
        push_import_engine(o, &m.engine);
        if let Some(n) = m.tools {
            if n > 0 { count_field(o, ",\"tools\":", n); }
        }
        if m.clipped { lit(o, ",\"clipped\":true"); }
        lit(o, "}");
    }
    if let Some(s) = &t.sent_from { push_sent(o, s); }
}

fn push_file(o: &mut String, f: &CFile) {
    field(o, "{\"path\":", &f.path);
    lit(o, ",\"kind\":");
    push_file_kind(o, &f.kind);
    lit(o, ",\"source\":");
    push_file_source(o, &f.source);
    put_uint(o, ",\"added\":", f.added);
    put_uint(o, ",\"removed\":", f.removed);
    if f.uncertain { lit(o, ",\"uncertain\":true"); }
    lit(o, "}");
}

// A temporary chat (by kind or by the mark) shows its kind only (1141-1143).
fn push_cross(o: &mut String, x: &Cross) {
    let hidden = x.temporary || matches!(x.kind, XKind::Temporary);
    if hidden {
        lit(o, "{\"kind\":");
        push_cross_kind(o, &x.kind);
        lit(o, "}");
        return;
    }
    field(o, "{\"sessionId\":", &x.session_id);
    field(o, ",\"title\":", &x.title);
    lit(o, ",\"kind\":");
    push_cross_kind(o, &x.kind);
    put(o, ",\"turnId\":", &x.turn_id);
    if x.has_paths {
        lit(o, ",\"paths\":");
        push_strings(o, &x.paths);
    }
    put_uint(o, ",\"more\":", x.more);
    lit(o, "}");
}

// changedFiles, overlaps (1132-1151).
fn push_changes(o: &mut String, t: &Tail) {
    if !t.has_checkpoint { return; }
    if t.has_files {
        member(o, "\"changedFiles\":[");
        for (i, f) in t.files.iter().enumerate() {
            if i > 0 { lit(o, ","); }
            push_file(o, f);
        }
        lit(o, "]");
        if let Some(n) = t.files_dropped {
            member(o, "\"changedFilesDropped\":");
            uint_val(o, n);
        }
        if t.files_partial { member(o, "\"changedFilesPartial\":true"); }
    }
    if !t.cross.is_empty() {
        member(o, "\"overlaps\":[");
        for (i, x) in t.cross.iter().enumerate() {
            if i > 0 { lit(o, ","); }
            push_cross(o, x);
        }
        lit(o, "]");
    }
}

// rewindOf's answer as the `rewind` member; `Skip` (undefined) writes nothing.
fn push_rewind(o: &mut String, t: &Tail, ctx: &Option<TurnContext>) {
    match rewind_of(t, ctx) {
        Rewind::Skip => {}
        Rewind::Available => member(o, "\"rewind\":{\"available\":true}"),
        Rewind::Unavailable => member(o, "\"rewind\":{\"available\":false}"),
        Rewind::UnavailableWhy(why) => {
            member(o, "\"rewind\":{\"available\":false,\"reason\":\"");
            match why {
                Why::NoBefore => {
                    lit(o, "이 요청 앞의 파일 상태를 남기지 못해 되돌릴 수 없어. ");
                    if let Some(m) = &t.cp_before_missing { push_escaped(o, m); }
                }
                Why::Moved => lit(o, "대화가 다른 폴더로 옮겨져 이 요청 앞으로는 되돌릴 수 없어."),
            }
            lit(o, "\"}");
        }
    }
}

fn push_candidate(o: &mut String, c: &MemCand) {
    field(o, "{\"key\":", &c.key);
    field(o, ",\"text\":", &c.text);
    lit(o, ",\"scope\":");
    push_scope(o, &c.scope);
    put(o, ",\"projectId\":", &c.project_id);
    put(o, ",\"sensitive\":", &c.sensitive);
    put(o, ",\"expiresAt\":", &c.expires_at);
    lit(o, "}");
}

// memory, memoryCandidates, memoryAuto (1157-1166).
fn push_memory(o: &mut String, t: &Tail) {
    if t.has_memory {
        member(o, "\"memory\":{\"state\":");
        push_memory_state(o, &t.m_state);
        if let Some(r) = &t.m_reason {
            lit(o, ",\"reason\":");
            push_memory_reason(o, r);
        }
        put_uint(o, ",\"count\":", t.m_count);
        lit(o, "}");
    }
    if !t.memory_candidates.is_empty() {
        member(o, "\"memoryCandidates\":[");
        for (i, c) in t.memory_candidates.iter().enumerate() {
            if i > 0 { lit(o, ","); }
            push_candidate(o, c);
        }
        lit(o, "]");
    }
    if t.memory_auto { member(o, "\"memoryAuto\":true"); }
}

fn push_rule_file(o: &mut String, f: &RuleFile) {
    field(o, "{\"path\":", &f.path);
    lit(o, ",\"kind\":");
    push_rule_kind(o, &f.kind);
    put(o, ",\"label\":", &f.label);
    put_uint(o, ",\"tokens\":", f.tokens);
    lit(o, "}");
}

// rules (1167-1172).
fn push_rules(o: &mut String, t: &Tail) {
    if !t.has_rules { return; }
    member(o, "\"rules\":{\"app\":{\"version\":");
    text_val(o, &t.r_version);
    count_field(o, ",\"chars\":", t.r_chars);
    lit(o, "}");
    if t.r_has_files {
        lit(o, ",\"files\":[");
        for (i, f) in t.r_files.iter().enumerate() {
            if i > 0 { lit(o, ","); }
            push_rule_file(o, f);
        }
        lit(o, "]");
    }
    put(o, ",\"memoryDir\":", &t.r_memory_dir);
    lit(o, "}");
}

// turnOf lines 1073-1172: the JSON text of what they add to an empty `out`.
pub fn turn_tail_of(t: &Tail, ev: &Evidence, has_web: bool, web: &Web, ctx: &Option<TurnContext>) -> String {
    let mut size = 512 + 192 * t.app_actions.len() + 192 * t.async_questions.len() + 128 * t.files.len() + 192 * t.cross.len() + 160 * t.memory_candidates.len() + 96 * t.r_files.len();
    if t.has_plan && t.p_text.len() <= 1000000 { size += t.p_text.len(); }
    if t.has_evidence {
        size += 256 + 640 * ev.sources.len() + 160 * ev.cited.len() + 64 * ev.unknown.len() + 192 * ev.skipped.len();
        if has_web { size += 512 + 192 * web.searches.len() + 256 * web.sources.len() + 192 * web.cited.len(); }
    }
    let mut o = String::with_capacity(size);
    o.push_str("{");
    push_run(&mut o, t);
    push_asks(&mut o, t);
    push_origins(&mut o, t);
    push_changes(&mut o, t);
    push_rewind(&mut o, t, ctx);
    if let Some(l) = &t.answer_language {
        member(&mut o, "\"answerLanguage\":{\"code\":");
        push_lang_code(&mut o, &l.code);
        field(&mut o, ",\"name\":", &l.name);
        lit(&mut o, ",\"reason\":");
        push_lang_reason(&mut o, &l.reason);
        if let Some(c) = &l.changed_from {
            lit(&mut o, ",\"changedFrom\":");
            push_lang_code(&mut o, c);
        }
        lit(&mut o, "}");
    }
    if t.has_evidence {
        member(&mut o, "\"evidence\":");
        push_evidence(&mut o, ev, has_web, web);
    }
    push_memory(&mut o, t);
    push_rules(&mut o, t);
    o.push_str("}");
    o
}
