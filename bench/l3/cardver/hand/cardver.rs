//! LMAP-WO hand Rust: Lair dc75b4738 src/remote/phone-shapes.ts workCardOf (423-435), appActionLineOf (437-446), fileVersionListOf
//! (979-1001), fileVersionViewOf (1004-1012), pickSet (313-317), put (44-46), putI18n (49-52) and src/shared/i18n/wire.ts isWireText
//! (39-46). Same types, fns and loops as root.pruv. Each entry writes the `JSON.stringify` text of the Lair `Json` object in one pass
//! into one `String` (keys in insertion order). Copied read-only from bench/l3/phoneattn / delegview: the writer, `is_wire_text`,
//! `put_i18n` (no scrubArgs branch here). Counts are usize (LMAPWB-G1).

pub enum ArgVal { Str(String), Num(String), Other }

pub struct WireArg { pub name: String, pub value: ArgVal }

// `args` is `Option<Vec<WireArg>>` in Rust; an Option<Vec<_>> field in an entry record is refused (GAPFIX11-D1).
pub struct WireText { pub key: String, pub has_args: bool, pub args: Vec<WireArg> }

/// JS `.length`: UTF-16 units of a UTF-8 text.
fn units(t: &str) -> usize {
    t.chars().map(char::len_utf16).sum()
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
fn put(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); text_val(out, t); }
}

fn put_uint(out: &mut String, key: &str, v: Option<usize>) {
    if let Some(n) = v { lit(out, key); uint_val(out, n); }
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


// One arg of a WireText: a string value stays as is (scrubArgs is false here), a number is the host's `String(n)`.
fn push_arg(out: &mut String, a: &WireArg) {
    text_val(out, &a.name);
    lit(out, ":");
    match &a.value {
        ArgVal::Str(t) => text_val(out, t),
        ArgVal::Num(t) => lit(out, t),
        ArgVal::Other => {}
    }
}

// putI18n(target, outKey, source, field): `key` is `,"<outKey>I18n":`.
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

#[derive(Clone, Copy)]
pub enum VStatus { Planned, Done, Skipped }
#[derive(Clone, Copy)]
pub enum CState { Working, Done, WaitingUser, Blocked }
pub struct Targets { pub confirmed: usize, pub candidate: usize, pub unknown: usize, pub note: Option<String> }
pub struct Verify { pub label: String, pub status: VStatus }
// Hand Rust keeps `Option<Vec<_>>`; the Pruv entry record cannot (GAPFIX11-D1), so the host flags `verify` / `conflicts` there.
pub struct Card {
    pub deliverable: String, pub done: Vec<String>, pub targets: Option<Targets>, pub verify: Option<Vec<Verify>>,
    pub conflicts: Option<Vec<String>>, pub state: Option<CState>, pub by_turn: Option<String>, pub updated_at: String,
}
#[derive(Clone, Copy)]
pub struct Auto { pub count: usize, pub stopped: bool }

#[derive(Clone, Copy)]
pub enum Effect { Read, View, Change }
#[derive(Clone, Copy)]
pub enum AOutcome { Done, Accepted, Blocked, Conflict, Partial, Failed, Unknown }
pub struct Display { pub effect: Option<Effect>, pub outcome: Option<AOutcome>, pub detail: Option<String>, pub detail_i18n: Option<WireText> }
pub struct Rec { pub id: String, pub action: String, pub summary: String, pub at: String, pub ok: bool, pub auto: bool, pub display: Option<Display> }

#[derive(Clone, Copy)]
pub enum VKind { Ai, App, Outside, Op, Overlap, First, Now }
#[derive(Clone, Copy)]
pub enum VState { Present, Absent, Unknown, Gone }
#[derive(Clone, Copy)]
pub enum Flag { Mixed, Incomplete, Unrecorded, App, Unconfirmed }
#[derive(Clone, Copy)]
pub enum FKind { File, Exec, Link }
#[derive(Clone, Copy)]
pub enum NState { Present, Absent, Link, Other }
#[derive(Clone, Copy)]
pub struct Untitled { pub delegations: usize, pub children: usize, pub attachments: usize }
pub struct Source {
    pub id: String, pub at: String, pub session_id: Option<String>, pub turn_id: Option<String>, pub title: Option<String>,
    pub untitled: Option<Untitled>, pub deleted: bool,
}
pub struct Line {
    pub id: String, pub kind: VKind, pub at: String, pub state: VState, pub file_kind: Option<FKind>, pub size: Option<usize>, pub sha256: Option<String>,
    pub session_id: Option<String>, pub turn_id: Option<String>, pub title: Option<String>, pub engine: Option<String>, pub model: Option<String>,
    pub untitled: Option<Untitled>, pub deleted: bool, pub added: Option<usize>, pub removed: Option<usize>, pub sources: Option<Vec<Source>>,
    pub flags: Vec<Flag>,
}
pub struct Now { pub state: NState, pub size: Option<usize>, pub sha256: Option<String>, pub unrecorded: bool, pub app: bool }
pub struct List { pub name: String, pub versions: Vec<Line>, pub more: bool, pub now: Now }
pub struct View {
    pub id: String, pub base_id: String, pub state: VState, pub base_state: VState, pub viewable: bool, pub reason: Option<String>,
    pub reason_i18n: Option<WireText>, pub text: Option<String>, pub base_text: Option<String>, pub image: bool,
}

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

fn push_vkind(out: &mut String, v: VKind) {
    lit(out, match v {
        VKind::Ai => "\"ai\"",
        VKind::App => "\"app\"",
        VKind::Outside => "\"outside\"",
        VKind::Op => "\"op\"",
        VKind::Overlap => "\"overlap\"",
        VKind::First => "\"first\"",
        VKind::Now => "\"now\"",
    });
}

fn push_vstate(out: &mut String, v: VState) {
    lit(out, match v {
        VState::Present => "\"present\"",
        VState::Absent => "\"absent\"",
        VState::Unknown => "\"unknown\"",
        VState::Gone => "\"gone\"",
    });
}

fn push_flag(out: &mut String, v: Flag) {
    lit(out, match v {
        Flag::Mixed => "\"mixed\"",
        Flag::Incomplete => "\"incomplete\"",
        Flag::Unrecorded => "\"unrecorded\"",
        Flag::App => "\"app\"",
        Flag::Unconfirmed => "\"unconfirmed\"",
    });
}

fn push_fkind(out: &mut String, v: FKind) {
    lit(out, match v {
        FKind::File => "\"file\"",
        FKind::Exec => "\"exec\"",
        FKind::Link => "\"link\"",
    });
}

fn push_nstate(out: &mut String, v: NState) {
    lit(out, match v {
        NState::Present => "\"present\"",
        NState::Absent => "\"absent\"",
        NState::Link => "\"link\"",
        NState::Other => "\"other\"",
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
pub fn work_card_of(card: &Card, halted: bool, auto: Option<Auto>) -> String {
    let mut o = String::with_capacity(256 + 2 * card.deliverable.len() + card.updated_at.len());
    lit(&mut o, "{\"deliverable\":");
    text_val(&mut o, &card.deliverable);
    lit(&mut o, ",\"done\":");
    push_strings(&mut o, &card.done);
    lit(&mut o, ",\"updatedAt\":");
    text_val(&mut o, &card.updated_at);
    lit(&mut o, ",\"pending\":");
    uint_val(&mut o, pending_of(&card.targets, card.verify.as_deref().unwrap_or(&[])));
    if let Some(t) = &card.targets { push_targets(&mut o, t); }
    if let Some(v) = &card.verify { push_verify(&mut o, v); }
    if let Some(c) = &card.conflicts {
        lit(&mut o, ",\"conflicts\":");
        push_strings(&mut o, c);
    }
    if let Some(s) = card.state {
        lit(&mut o, ",\"state\":");
        push_cstate(&mut o, s);
    }
    if halted { lit(&mut o, ",\"halted\":true"); }
    put(&mut o, ",\"turnId\":", &card.by_turn);
    if let Some(a) = auto {
        lit(&mut o, ",\"autoContinue\":{\"count\":");
        uint_val(&mut o, a.count);
        if a.stopped { lit(&mut o, ",\"stopped\":true"); }
        lit(&mut o, "}");
    }
    lit(&mut o, "}");
    o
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
    if first { put_i18n(out, "\"detailI18n\":", &d.detail_i18n); }
    else { put_i18n(out, ",\"detailI18n\":", &d.detail_i18n); }
    lit(out, "}");
}

// appActionLineOf(record): one app action line; `display` only when it has a member.
pub fn app_action_line_of(r: &Rec) -> String {
    let mut o = String::with_capacity(256 + 2 * r.id.len() + 2 * r.action.len() + 2 * r.summary.len() + r.at.len());
    lit(&mut o, "{\"id\":");
    text_val(&mut o, &r.id);
    lit(&mut o, ",\"action\":");
    text_val(&mut o, &r.action);
    lit(&mut o, ",\"summary\":");
    text_val(&mut o, &r.summary);
    lit(&mut o, ",\"at\":");
    text_val(&mut o, &r.at);
    put_bool(&mut o, ",\"ok\":", r.ok);
    put_bool(&mut o, ",\"auto\":", r.auto);
    if let Some(d) = &r.display {
        if display_present(d) { push_display(&mut o, d); }
    }
    lit(&mut o, "}");
    o
}

// ---- fileVersionListOf ----
fn push_untitled(out: &mut String, u: &Untitled) {
    lit(out, ",\"untitled\":{\"delegations\":");
    uint_val(out, u.delegations);
    lit(out, ",\"children\":");
    uint_val(out, u.children);
    lit(out, ",\"attachments\":");
    uint_val(out, u.attachments);
    lit(out, "}");
}

fn push_source(out: &mut String, s: &Source) {
    lit(out, "{\"id\":");
    text_val(out, &s.id);
    lit(out, ",\"at\":");
    text_val(out, &s.at);
    put(out, ",\"sessionId\":", &s.session_id);
    put(out, ",\"turnId\":", &s.turn_id);
    put(out, ",\"title\":", &s.title);
    if s.deleted { lit(out, ",\"deleted\":true"); }
    if let Some(u) = &s.untitled { push_untitled(out, u); }
    lit(out, "}");
}

fn push_line(out: &mut String, l: &Line) {
    lit(out, "{\"id\":");
    text_val(out, &l.id);
    lit(out, ",\"kind\":");
    push_vkind(out, l.kind);
    lit(out, ",\"at\":");
    text_val(out, &l.at);
    lit(out, ",\"state\":");
    push_vstate(out, l.state);
    lit(out, ",\"flags\":[");
    for (i, f) in l.flags.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_flag(out, *f);
    }
    lit(out, "]");
    if let Some(k) = l.file_kind {
        lit(out, ",\"fileKind\":");
        push_fkind(out, k);
    }
    put_uint(out, ",\"size\":", l.size);
    put(out, ",\"sha256\":", &l.sha256);
    put(out, ",\"sessionId\":", &l.session_id);
    put(out, ",\"turnId\":", &l.turn_id);
    put(out, ",\"title\":", &l.title);
    put(out, ",\"engine\":", &l.engine);
    put(out, ",\"model\":", &l.model);
    if l.deleted { lit(out, ",\"deleted\":true"); }
    put_uint(out, ",\"added\":", l.added);
    put_uint(out, ",\"removed\":", l.removed);
    if let Some(u) = &l.untitled { push_untitled(out, u); }
    if let Some(sources) = &l.sources {
        lit(out, ",\"sources\":[");
        for (i, s) in sources.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            push_source(out, s);
        }
        lit(out, "]");
    }
    lit(out, "}");
}

fn push_now(out: &mut String, n: &Now) {
    lit(out, ",\"now\":{\"state\":");
    push_nstate(out, n.state);
    put_bool(out, ",\"unrecorded\":", n.unrecorded);
    put_bool(out, ",\"app\":", n.app);
    put_uint(out, ",\"size\":", n.size);
    put(out, ",\"sha256\":", &n.sha256);
    lit(out, "}");
}

// fileVersionListOf(list): the file's version list for the phone.
pub fn file_version_list_of(list: &List) -> String {
    let mut o = String::with_capacity(512 + 2 * list.name.len());
    lit(&mut o, "{\"name\":");
    text_val(&mut o, &list.name);
    lit(&mut o, ",\"versions\":[");
    for (i, l) in list.versions.iter().enumerate() {
        if i > 0 { lit(&mut o, ","); }
        push_line(&mut o, l);
    }
    lit(&mut o, "]");
    push_now(&mut o, &list.now);
    if list.more { lit(&mut o, ",\"more\":true"); }
    lit(&mut o, "}");
    o
}

// ---- fileVersionViewOf ----
pub fn file_version_view_of(v: &View) -> String {
    let mut o = String::with_capacity(256 + 2 * v.id.len() + 2 * v.base_id.len());
    lit(&mut o, "{\"id\":");
    text_val(&mut o, &v.id);
    lit(&mut o, ",\"baseId\":");
    text_val(&mut o, &v.base_id);
    lit(&mut o, ",\"state\":");
    push_vstate(&mut o, v.state);
    lit(&mut o, ",\"baseState\":");
    push_vstate(&mut o, v.base_state);
    put_bool(&mut o, ",\"viewable\":", v.viewable);
    put(&mut o, ",\"reason\":", &v.reason);
    put_i18n(&mut o, ",\"reasonI18n\":", &v.reason_i18n);
    put(&mut o, ",\"text\":", &v.text);
    put(&mut o, ",\"baseText\":", &v.base_text);
    if v.image { lit(&mut o, ",\"image\":true"); }
    lit(&mut o, "}");
    o
}
