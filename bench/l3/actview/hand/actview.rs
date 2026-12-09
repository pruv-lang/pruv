//! LMAP-WT hand Rust: Lair dc75b4738 src/remote/phone-shapes.ts `putAnsweredBy` (671-676), `APP_ACTION_DETAILS_MAX` /
//! `APP_ACTION_PREVIEW_LINE_MAX` (682-683), `appActionOf` (684-757, with its inner `fit`), the constants it reads (`PLAN_STEPS_MAX` 78,
//! `PLAN_STEP_LINE_MAX` 79, `PLAN_PREVIEW_STEP_MAX` 94, `PLAN_KEEP_STEP` 107), `put` (44-46), `putI18n` (49-52, never scrubbing here),
//! src/shared/i18n/wire.ts `isWireText` (39-46) and src/logic/answered-source.ts `answeredSource` (13-18). Same types, fns and loops as root.pruv.
//! Each entry writes the `JSON.stringify` text of the Lair `Json` object in one pass into one `String` (keys in insertion order).
//! Copied read-only: the writer, `finite`, `is_wire_text`, `push_arg`, `put_i18n` from bench/l3/updview (WP, the same code as delegview);
//! `width`, `units`, `cut` from bench/l3/phonetext. Bytes are u8, positions and counts usize.

pub enum ArgVal { Str(String), Num(String), Other }

pub struct WireArg { pub name: String, pub value: ArgVal }

// `args` is `Option<Vec<WireArg>>` in Rust; an Option<Vec<_>> field in an entry record is refused (GAPFIX11-D1).
pub struct WireText { pub key: String, pub has_args: bool, pub args: Vec<WireArg> }

pub enum SStatus { Pending, Running, Done, Failed, Skipped, NotRun }
pub enum PState { Waiting, Running, Stopped, Finished, Rejected }
// `fromI18n` / `toI18n` / `undoI18n` / `detailsI18n` are host JSON texts written in place (a JSON round trip of plain data).
pub struct Change { pub from: String, pub to: String, pub from_i18n_json: Option<String>, pub to_i18n_json: Option<String> }
pub struct Step {
    pub action: String, pub title: String, pub target: Option<String>, pub preview: Vec<String>, pub irreversible: Option<bool>,
    pub problem: Option<String>, pub problem_i18n: Option<WireText>, pub status: SStatus, pub result: Option<String>,
    pub result_i18n: Option<WireText>,
}
pub struct Plan { pub id: String, pub title: String, pub steps: Vec<Step>, pub state: PState, pub stop_requested: Option<bool>, pub summary: Option<String> }
// Hand Rust keeps `targets: Option<Vec<String>>` and `path: Vec<String>`; Pruv wraps them in one-field records (GAPFIX11-D1, PLAN-121).
pub struct Chain { pub count: usize, pub limit: usize, pub extend: usize, pub path: Vec<String>, pub next: Option<String> }
pub struct AppAction {
    pub action: String, pub title: String, pub targets: Option<Vec<String>>, pub change: Option<Change>, pub undo: Option<String>,
    pub undo_i18n_json: Option<String>, pub irreversible: Option<bool>, pub external: Option<bool>, pub details: Option<String>,
    pub details_i18n_json: Option<String>, pub plan: Option<Plan>, pub chain: Option<Chain>,
}

// answeredSource: `answeredFrom` is local / device, or absent on an old record.
pub enum AFrom { Local, Device }
pub struct Answered { pub from: Option<AFrom>, pub by: Option<String>, pub device: Option<String> }

/// JS `.length`: UTF-16 units of a UTF-8 text.
fn units(t: &str) -> usize {
    t.chars().map(char::len_utf16).sum()
}

/// UTF-8 width of the char whose lead byte is c, clipped to the bytes that remain.
fn width(c: u8, room: usize) -> usize {
    let w = if c >= 240 { 4 } else if c >= 224 { 3 } else if c >= 192 { 2 } else { 1 };
    w.min(room)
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
fn put(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); text_val(out, t); }
}

// put of a host JSON text (a value `put` copies as-is): the text is written in place.
fn put_raw(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); lit(out, t); }
}

// put of an optional bool: `false` is written too.
fn put_flag(out: &mut String, key: &str, v: Option<bool>) {
    if let Some(b) = v { lit(out, key); lit(out, if b { "true" } else { "false" }); }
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

// One arg (this item never scrubs).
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

// ---- the writer state: the text and Lair's captured `truncated` ----
// `clipped`: whether the last `put_fit` clipped its text (a `put_fit` of an absent text leaves it false).
struct Wr { out: String, truncated: bool, clipped: bool }

const DETAILS_MAX: usize = 2000;
const PREVIEW_LINE_MAX: usize = 200;
const STEPS_MAX: usize = 30;
const STEP_LINE_MAX: usize = 300;
const PREVIEW_STEP_MAX: usize = 600;
const TEXT_CAP: usize = 1_000_000;

// `text.length > max` (the clip test of `fit`).
fn over(text: &str, max: usize) -> bool {
    units(text) > max
}

// The (maybe clipped) text of `fit` as a JSON string; `clip` is `over(text, max)`. A text past the domain of `cut` (1e6 bytes) writes ""
// (out of the judged range).
fn fit_val(out: &mut String, text: &str, max: usize, clip: bool) {
    if !clip { text_val(out, text); }
    else if text.len() <= TEXT_CAP { text_val(out, &cut(text, max)); }
    else { lit(out, "\"\""); }
}

// `fit` of a member: the key, the text; the captured flag is set when it clipped, and `clipped` says whether this member clipped.
fn put_fit(w: &mut Wr, key: &str, v: &Option<String>, max: usize) {
    w.clipped = false;
    let Some(t) = v else { return };
    let clip = over(t, max);
    if clip { w.truncated = true; w.clipped = true; }
    lit(&mut w.out, key);
    fit_val(&mut w.out, t, max, clip);
}

fn push_status(out: &mut String, v: &SStatus) {
    lit(out, match v {
        SStatus::Pending => "\"pending\"", SStatus::Running => "\"running\"", SStatus::Done => "\"done\"",
        SStatus::Failed => "\"failed\"", SStatus::Skipped => "\"skipped\"", SStatus::NotRun => "\"not-run\"",
    });
}

fn push_pstate(out: &mut String, v: &PState) {
    lit(out, match v {
        PState::Waiting => "\"waiting\"", PState::Running => "\"running\"", PState::Stopped => "\"stopped\"",
        PState::Finished => "\"finished\"", PState::Rejected => "\"rejected\"",
    });
}

// PLAN_KEEP_STEP /^request\.(worktree-merge|add-project)$/: two exact compares.
fn keeps_step(action: &str) -> bool {
    action == "request.worktree-merge" || action == "request.add-project"
}

// The preview lines: an app-made step's lines always; the other steps' lines front to back while one step's room (600 units) lasts.
fn push_preview(w: &mut Wr, s: &Step) {
    let keep = keeps_step(&s.action);
    let mut room = PREVIEW_STEP_MAX;
    let mut any = false;
    for raw in &s.preview {
        let u = units(raw);
        let clip = u > PREVIEW_LINE_MAX;
        if clip { w.truncated = true; }
        let line_units = if clip { PREVIEW_LINE_MAX } else { u };
        if keep || line_units + 1 <= room {
            lit(&mut w.out, if any { "," } else { ",\"preview\":[" });
            any = true;
            fit_val(&mut w.out, raw, PREVIEW_LINE_MAX, clip);
            if !keep { room -= line_units + 1; }
        } else {
            w.truncated = true;
        }
    }
    if any { lit(&mut w.out, "]"); }
}

fn push_step(w: &mut Wr, s: &Step) {
    lit(&mut w.out, "{\"action\":");
    text_val(&mut w.out, &s.action);
    lit(&mut w.out, ",\"title\":");
    text_val(&mut w.out, &s.title);
    lit(&mut w.out, ",\"status\":");
    push_status(&mut w.out, &s.status);
    put(&mut w.out, ",\"target\":", &s.target);
    put_flag(&mut w.out, ",\"irreversible\":", s.irreversible);
    put_fit(w, ",\"problem\":", &s.problem, STEP_LINE_MAX);
    let problem_clip = w.clipped;
    put_fit(w, ",\"result\":", &s.result, STEP_LINE_MAX);
    let result_clip = w.clipped;
    // The transport keys go only with an unclipped text (also when the text is absent).
    if !problem_clip { put_i18n(&mut w.out, ",\"problemI18n\":", &s.problem_i18n); }
    if !result_clip { put_i18n(&mut w.out, ",\"resultI18n\":", &s.result_i18n); }
    if !s.preview.is_empty() { push_preview(w, s); }
    lit(&mut w.out, "}");
}

fn push_plan(w: &mut Wr, p: &Plan) {
    lit(&mut w.out, ",\"plan\":{\"id\":");
    text_val(&mut w.out, &p.id);
    lit(&mut w.out, ",\"title\":");
    text_val(&mut w.out, &p.title);
    lit(&mut w.out, ",\"steps\":[");
    let shown = p.steps.len().min(STEPS_MAX);
    if p.steps.len() > shown { w.truncated = true; }
    for i in 0..shown {
        if i > 0 { lit(&mut w.out, ","); }
        push_step(w, &p.steps[i]);
    }
    lit(&mut w.out, "],\"state\":");
    push_pstate(&mut w.out, &p.state);
    put_flag(&mut w.out, ",\"stopRequested\":", p.stop_requested);
    put_fit(w, ",\"summary\":", &p.summary, STEP_LINE_MAX);
    lit(&mut w.out, "}");
}

fn push_chain(w: &mut Wr, c: &Chain) {
    lit(&mut w.out, ",\"chain\":{\"count\":");
    uint_val(&mut w.out, c.count);
    lit(&mut w.out, ",\"limit\":");
    uint_val(&mut w.out, c.limit);
    lit(&mut w.out, ",\"extend\":");
    uint_val(&mut w.out, c.extend);
    lit(&mut w.out, ",\"path\":[");
    for (i, p) in c.path.iter().enumerate() {
        if i > 0 { lit(&mut w.out, ","); }
        text_val(&mut w.out, p);
    }
    lit(&mut w.out, "]");
    put_fit(w, ",\"next\":", &c.next, STEP_LINE_MAX);
    lit(&mut w.out, "}");
}

pub fn app_action_of(a: &AppAction) -> String {
    let mut w = Wr { out: String::with_capacity(512), truncated: false, clipped: false };
    lit(&mut w.out, "{\"action\":");
    text_val(&mut w.out, &a.action);
    lit(&mut w.out, ",\"title\":");
    text_val(&mut w.out, &a.title);
    if let Some(t) = &a.targets {
        lit(&mut w.out, ",\"targets\":[");
        for (i, s) in t.iter().enumerate() {
            if i > 0 { lit(&mut w.out, ","); }
            text_val(&mut w.out, s);
        }
        lit(&mut w.out, "]");
    }
    if let Some(c) = &a.change {
        lit(&mut w.out, ",\"change\":{\"from\":");
        text_val(&mut w.out, &c.from);
        lit(&mut w.out, ",\"to\":");
        text_val(&mut w.out, &c.to);
        put_raw(&mut w.out, ",\"fromI18n\":", &c.from_i18n_json);
        put_raw(&mut w.out, ",\"toI18n\":", &c.to_i18n_json);
        lit(&mut w.out, "}");
    }
    put(&mut w.out, ",\"undo\":", &a.undo);
    put_raw(&mut w.out, ",\"undoI18n\":", &a.undo_i18n_json);
    put_flag(&mut w.out, ",\"irreversible\":", a.irreversible);
    put_flag(&mut w.out, ",\"external\":", a.external);
    // details: the transport pieces go only with an unclipped text.
    if a.details.is_some() {
        put_fit(&mut w, ",\"details\":", &a.details, DETAILS_MAX);
        if !w.clipped { put_raw(&mut w.out, ",\"detailsI18n\":", &a.details_i18n_json); }
    }
    if let Some(p) = &a.plan { push_plan(&mut w, p); }
    if let Some(c) = &a.chain { push_chain(&mut w, c); }
    if w.truncated { lit(&mut w.out, ",\"truncated\":true"); }
    lit(&mut w.out, "}");
    w.out
}

// Writes `{"by":"device","deviceId":..,"name":..}`; an absent name is "".
fn push_device(out: &mut String, id: &str, by: &Option<String>) {
    lit(out, "{\"by\":\"device\",\"deviceId\":");
    text_val(out, id);
    lit(out, ",\"name\":");
    text_val(out, by.as_deref().unwrap_or(""));
    lit(out, "}");
}

enum Who { Nobody, Pc, Device }

// A text is "truthy" when it is present and not empty.
fn present(v: &Option<String>) -> bool {
    v.as_deref().is_some_and(|t| !t.is_empty())
}

// `answeredSource` + the choice of `putAnsweredBy`: a local answer is the PC; a device answer needs a device id; an old record (no source
// code) with a device id is a device, one with the saved text '호스트 창' and no device id is the PC, any other old record writes nothing.
fn who_of(from: &Option<AFrom>, by: &Option<String>, device: &Option<String>) -> Who {
    let has_device = present(device);
    match from {
        Some(AFrom::Local) => Who::Pc,
        Some(AFrom::Device) => if has_device { Who::Device } else { Who::Nobody },
        None => {
            if !present(by) && !has_device { return Who::Nobody; }
            if has_device { return Who::Device; }
            if by.as_deref() == Some("호스트 창") { Who::Pc } else { Who::Nobody }
        }
    }
}

// putAnsweredBy: the `answeredBy` member value text, None when nothing is written.
pub fn answered_by_of(a: &Answered) -> Option<String> {
    let who = who_of(&a.from, &a.by, &a.device);
    let mut out = String::new();
    match who {
        Who::Nobody => return None,
        Who::Pc => lit(&mut out, "{\"by\":\"pc\"}"),
        Who::Device => if let Some(d) = &a.device { push_device(&mut out, d, &a.by); },
    }
    Some(out)
}
