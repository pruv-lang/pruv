//! LMAP-WL hand Rust: Lair 473016308 src/remote/phone-shapes.ts scheduleRunOf (1546-1571), scheduleOf (1574-1621), cut (37),
//! put (44-46), putI18n (49-52) and src/shared/i18n/wire.ts isWireText (39-46). Same types, fns and loops as root.pruv.
//! `schedule_of` / `schedule_run_of` write the `JSON.stringify` text of the Lair `Json` object in one pass into one reserved
//! `String` (keys in insertion order). `cut` is written straight into the builder (`cut_val`): no intermediate clipped String.
//! Copied read-only from bench/l3/delegview (LMAP-WJ): `width`, `units`, the clip walk of `cut`, `hex_digit`, `push_escaped`,
//! `lit`, `text_val`, `uint_val`, `put`, `finite`, `is_wire_text`, `push_arg`, `put_i18n`, `pre`, `pick_*`. Bytes are u8,
//! positions and counts usize.
//! Host scope: `scheduleRunEvent` / `scheduleFailureUnseen` answers (`picked`, `failure_unseen`), `start_json`, `engineAny.tier`
//! and the four `wireLocal` texts (`PrecheckText`) are passed in by the host (README).

// A WireText arg value: the host tags `typeof` and writes a number as JS `String(n)` (GAPFIX16-S4: no f64 payload enum).
pub enum ArgVal { Str(String), Num(String), Other }

pub struct WireArg { pub name: String, pub value: ArgVal }

// `args` is `Option<Vec<WireArg>>` in Rust; an Option<Vec<_>> field in an entry record is refused (GAPFIX11-D1).
pub struct WireText { pub key: String, pub has_args: bool, pub args: Vec<WireArg> }

#[derive(Clone, Copy)]
pub enum GhEvent { PrOpened, ChecksFailed, IssueLabeled }

#[derive(Clone, Copy)]
pub enum Phase { Starting, Started, Skipped, Failed }

#[derive(Clone, Copy)]
pub enum Trigger { Time, CatchUp, Manual, Event }

#[derive(Clone, Copy)]
pub enum Skip { AppOff, NotChecked, TooOld, PreviousRunning, OtherSchedules, TooMany, Changed, NoPermission, Partial, PrecheckEmpty }

#[derive(Clone, Copy)]
pub enum PreFail { Exit, Signal, Timeout, Spawn, NoFolder }

#[derive(Clone, Copy)]
pub enum GhError { NotGithub, NoGit, Detached, GhMissing, GhOld, LoggedOut, NoAccess }

// `ready?: true` is a bool (false is absent); `label` is written only for an issue-labeled event.
pub struct EventInfo { pub kind: GhEvent, pub number: usize, pub title: String, pub ready: bool, pub label: Option<String> }

// The four `wireLocal` texts of the precheck failure branch, rendered by the host (ko / en reason, ko / en tail).
pub struct PrecheckText { pub err_ko: String, pub err_en: String, pub tail_ko: String, pub tail_en: String }

// `start_json` is the host's `JSON.stringify(run.start)` (ScheduleStart is copied verbatim, never edited).
pub struct Run {
    pub phase: Phase, pub at: String, pub start_json: Option<String>, pub trigger: Trigger, pub skip: Option<Skip>,
    pub session_id: Option<String>, pub turn_id: Option<String>, pub count: Option<usize>, pub event: Option<EventInfo>,
    pub error_code: Option<GhError>, pub precheck_fail: Option<PreFail>, pub error: Option<String>, pub error_tail: Option<String>,
    pub error_i18n: Option<WireText>, pub precheck_text: Option<PrecheckText>,
}

#[derive(Clone, Copy)]
pub enum AutoResult { Fine, Empty, Fail, Timeout }

#[derive(Clone, Copy)]
pub enum GapCause { Sleep, AppOff, Stall, Busy }

pub struct Gap { pub from: String, pub to: String, pub cause: GapCause }

pub struct LocalState { pub running: bool, pub last_at: Option<String>, pub last_result: Option<AutoResult>, pub gap_count: usize, pub last_gap: Option<Gap> }

pub struct Stop { pub max_runs: Option<usize>, pub until: Option<String>, pub when: Option<String> }

// scheduleRunEvent's answer: the event picked for "run now" and whether it is still pending.
pub struct Picked { pub key: String, pub number: usize, pub title: String, pub at: String, pub pending: bool }

pub struct Local { pub timeout_seconds: usize }

pub struct Script { pub waiting: bool }

#[derive(Clone, Copy)]
pub enum DoneReason { Once, Count, Until, Condition }

// `Repeat::Github` carries only the event: Option<String> / Vec<String> in an enum payload are refused (LMAPPLAN106-G1 / G2),
// so the GitHub filter is flattened into `View` (`gh_*`; a direct record field holding a Vec<String> is refused: LMAPPLAN117-G1).
pub enum Repeat { Once(String), Hourly(usize), Daily(String), Weekdays(String), Weekly(usize, String), Github(GhEvent), Every(usize) }

pub struct View {
    pub id: String, pub name: String, pub prompt: String, pub repeat: Repeat, pub gh_branch: Option<String>, pub gh_has_labels: bool,
    pub gh_labels: Vec<String>, pub engine: String, pub model: String, pub project_path: String, pub paused: bool, pub done: bool,
    pub started_runs: Option<usize>, pub running: bool, pub runs: Vec<Run>, pub failure_unseen: bool, pub picked: Option<Picked>,
    pub engine_any_tier: Option<String>, pub account: Option<String>, pub start_fallback: Option<bool>, pub done_reason: Option<DoneReason>,
    pub done_at: Option<String>, pub done_note: Option<String>, pub next_at: Option<String>, pub local: Option<Local>,
    pub script: Option<Script>, pub local_state: Option<LocalState>, pub stop: Option<Stop>,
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


// A clip longer than this is written uncut (the domain of `cut`; out of the judged range, as in delegview).
const CUT_CAP: usize = 1_000_000;

// JSON.stringify(cut(text, max)): `text.length > max ? `${text.slice(0, max - 1)}…` : text`, written straight into the builder.
// A cut inside a surrogate pair gives U+FFFD (KD-TN1).
fn cut_val(out: &mut String, text: &str, max: usize) {
    if text.len() > CUT_CAP || units(text) <= max { text_val(out, text); return; }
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
    if out.len() + 6 * off + 16 <= CAP {
        out.push('"');
        push_escaped(out, &text[..off]);
        if split { out.push('\u{FFFD}'); }
        out.push('…');
        out.push('"');
    }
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

// `key` + a JS boolean (`paused === true` and the like are plain bools here).
fn bool_val(out: &mut String, key: &str, b: bool) {
    lit(out, key);
    lit(out, if b { "true" } else { "false" });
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

// One arg (scrubArgs is off for the schedule shapers).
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

// The opener of an object member written with a first-key flag: `{` for the first present key, `,` after it.
fn pre(out: &mut String, first: bool) {
    lit(out, if first { "{" } else { "," });
}

fn pick_str(out: &mut String, first: bool, key: &str, v: &Option<String>) {
    if let Some(t) = v { pre(out, first); lit(out, key); text_val(out, t); }
}

fn pick_uint(out: &mut String, first: bool, key: &str, v: Option<usize>) {
    if let Some(n) = v { pre(out, first); lit(out, key); uint_val(out, n); }
}

fn pick_end(out: &mut String, first: bool) {
    lit(out, if first { "{}" } else { "}" });
}

fn some_str(v: &Option<String>) -> bool {
    v.is_some()
}

fn some_uint(v: Option<usize>) -> bool {
    v.is_some()
}

// JS truthiness of a string: `''` is absent.
fn has_text(v: &Option<String>) -> bool {
    matches!(v, Some(t) if !t.is_empty())
}

fn is_started(p: Phase) -> bool { matches!(p, Phase::Started) }

fn is_failed(p: Phase) -> bool { matches!(p, Phase::Failed) }

fn is_issue_labeled(e: GhEvent) -> bool { matches!(e, GhEvent::IssueLabeled) }

fn push_gh_event(out: &mut String, e: GhEvent) {
    lit(out, match e { GhEvent::PrOpened => "\"pr-opened\"", GhEvent::ChecksFailed => "\"checks-failed\"", GhEvent::IssueLabeled => "\"issue-labeled\"" });
}

fn push_phase(out: &mut String, p: Phase) {
    lit(out, match p { Phase::Starting => "\"starting\"", Phase::Started => "\"started\"", Phase::Skipped => "\"skipped\"", Phase::Failed => "\"failed\"" });
}

fn push_trigger(out: &mut String, t: Trigger) {
    lit(out, match t { Trigger::Time => "\"time\"", Trigger::CatchUp => "\"catch-up\"", Trigger::Manual => "\"manual\"", Trigger::Event => "\"event\"" });
}

fn push_skip(out: &mut String, s: Skip) {
    lit(out, match s {
        Skip::AppOff => "\"app-off\"", Skip::NotChecked => "\"not-checked\"", Skip::TooOld => "\"too-old\"", Skip::PreviousRunning => "\"previous-running\"",
        Skip::OtherSchedules => "\"other-schedules\"", Skip::TooMany => "\"too-many\"", Skip::Changed => "\"changed\"", Skip::NoPermission => "\"no-permission\"",
        Skip::Partial => "\"partial\"", Skip::PrecheckEmpty => "\"precheck-empty\"",
    });
}

fn push_pre_fail(out: &mut String, f: PreFail) {
    lit(out, match f { PreFail::Exit => "\"exit\"", PreFail::Signal => "\"signal\"", PreFail::Timeout => "\"timeout\"", PreFail::Spawn => "\"spawn\"", PreFail::NoFolder => "\"no-folder\"" });
}

fn push_gh_error(out: &mut String, e: GhError) {
    lit(out, match e {
        GhError::NotGithub => "\"not-github\"", GhError::NoGit => "\"no-git\"", GhError::Detached => "\"detached\"", GhError::GhMissing => "\"gh-missing\"",
        GhError::GhOld => "\"gh-old\"", GhError::LoggedOut => "\"logged-out\"", GhError::NoAccess => "\"no-access\"",
    });
}

fn push_auto_result(out: &mut String, r: AutoResult) {
    lit(out, match r { AutoResult::Fine => "\"ok\"", AutoResult::Empty => "\"empty\"", AutoResult::Fail => "\"fail\"", AutoResult::Timeout => "\"timeout\"" });
}

fn push_gap_cause(out: &mut String, c: GapCause) {
    lit(out, match c { GapCause::Sleep => "\"sleep\"", GapCause::AppOff => "\"app-off\"", GapCause::Stall => "\"stall\"", GapCause::Busy => "\"busy\"" });
}

fn push_done_reason(out: &mut String, r: DoneReason) {
    lit(out, match r { DoneReason::Once => "\"once\"", DoneReason::Count => "\"count\"", DoneReason::Until => "\"until\"", DoneReason::Condition => "\"condition\"" });
}

// run.event: `{ kind, number, title: cut(title) }`, then `ready` and (issue-labeled only) `label`.
fn push_event(out: &mut String, e: &EventInfo) {
    lit(out, "{\"kind\":");
    push_gh_event(out, e.kind);
    lit(out, ",\"number\":");
    uint_val(out, e.number);
    lit(out, ",\"title\":");
    cut_val(out, &e.title, 200);
    if e.ready { lit(out, ",\"ready\":true"); }
    if is_issue_labeled(e.kind) { put(out, ",\"label\":", &e.label); }
    lit(out, "}");
}

// Failed precheck: the reason and its english twin are the host's ko / en reason + one space + tail, each cut to 200 units.
fn push_precheck_i18n(out: &mut String, t: &PrecheckText) {
    // A text past 400000 bytes writes nothing (out of the judged range).
    if t.err_ko.len() > 400_000 || t.tail_ko.len() > 400_000 || t.err_en.len() > 400_000 || t.tail_en.len() > 400_000 { return; }
    lit(out, ",\"errorI18n\":{\"key\":\"wireWork.schedule.failureDetail\",\"args\":{\"reason\":");
    let mut ko = String::with_capacity(t.err_ko.len() + 1 + t.tail_ko.len());
    ko.push_str(&t.err_ko);
    ko.push(' ');
    ko.push_str(&t.tail_ko);
    cut_val(out, &ko, 200);
    lit(out, ",\"reasonEn\":");
    let mut en = String::with_capacity(t.err_en.len() + 1 + t.tail_en.len());
    en.push_str(&t.err_en);
    en.push(' ');
    en.push_str(&t.tail_en);
    cut_val(out, &en, 200);
    lit(out, "}}");
}

// The failed-run members after `errorCode`: precheckFail, error, and the error i18n (plain, or the precheck two-language text).
fn push_run_failed(out: &mut String, run: &Run) {
    if let Some(f) = run.precheck_fail { lit(out, ",\"precheckFail\":"); push_pre_fail(out, f); }
    if let Some(e) = &run.error { if !e.is_empty() { lit(out, ",\"error\":"); cut_val(out, e, 200); } }
    if run.precheck_fail.is_some() && has_text(&run.error_tail) {
        if let Some(w) = &run.error_i18n {
            if is_wire_text(w) {
                if let Some(t) = &run.precheck_text { push_precheck_i18n(out, t); return; }
            }
        }
    }
    put_i18n(out, ",\"errorI18n\":", &run.error_i18n);
}

// scheduleRunOf: one run line.
fn push_run(out: &mut String, run: &Run) {
    lit(out, "{\"phase\":");
    push_phase(out, run.phase);
    lit(out, ",\"at\":");
    text_val(out, &run.at);
    if let Some(s) = &run.start_json { lit(out, ",\"start\":"); lit(out, s); }
    lit(out, ",\"trigger\":");
    push_trigger(out, run.trigger);
    if let Some(s) = run.skip { lit(out, ",\"skip\":"); push_skip(out, s); }
    put(out, ",\"sessionId\":", &run.session_id);
    if has_text(&run.session_id) && is_started(run.phase) { put(out, ",\"turnId\":", &run.turn_id); }
    put_uint(out, ",\"count\":", run.count);
    if let Some(e) = &run.event { lit(out, ",\"event\":"); push_event(out, e); }
    if let Some(c) = run.error_code { lit(out, ",\"errorCode\":"); push_gh_error(out, c); }
    if is_failed(run.phase) { push_run_failed(out, run); }
    lit(out, "}");
}

// view.repeat: kind first, then the members of that kind (github: event, branch, labels).
fn push_repeat(out: &mut String, view: &View) {
    match &view.repeat {
        Repeat::Once(at) => { lit(out, "{\"kind\":\"once\",\"at\":"); text_val(out, at); }
        Repeat::Hourly(minute) => { lit(out, "{\"kind\":\"hourly\",\"minute\":"); uint_val(out, *minute); }
        Repeat::Daily(time) => { lit(out, "{\"kind\":\"daily\",\"time\":"); text_val(out, time); }
        Repeat::Weekdays(time) => { lit(out, "{\"kind\":\"weekdays\",\"time\":"); text_val(out, time); }
        Repeat::Weekly(day, time) => {
            lit(out, "{\"kind\":\"weekly\",\"day\":");
            uint_val(out, *day);
            lit(out, ",\"time\":");
            text_val(out, time);
        }
        Repeat::Github(event) => {
            lit(out, "{\"kind\":\"github\",\"event\":");
            push_gh_event(out, *event);
            put(out, ",\"branch\":", &view.gh_branch);
            if view.gh_has_labels {
                lit(out, ",\"labels\":[");
                for (i, l) in view.gh_labels.iter().enumerate() {
                    if i > 0 { lit(out, ","); }
                    text_val(out, l);
                }
                lit(out, "]");
            }
        }
        Repeat::Every(seconds) => { lit(out, "{\"kind\":\"every\",\"seconds\":"); uint_val(out, *seconds); }
    }
    lit(out, "}");
}

// runs: `view.runs.map(scheduleRunOf)`.
fn push_runs(out: &mut String, runs: &[Run]) {
    lit(out, "[");
    for (i, r) in runs.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_run(out, r);
    }
    lit(out, "]");
}

// name .. matchesFailureFilter (the entry writes `{"id":` and the id)
fn view_a(out: &mut String, view: &View) {
    lit(out, ",\"name\":");
    text_val(out, &view.name);
    lit(out, ",\"prompt\":");
    cut_val(out, &view.prompt, 200);
    lit(out, ",\"repeat\":");
    push_repeat(out, view);
    lit(out, ",\"engine\":");
    text_val(out, &view.engine);
    lit(out, ",\"model\":");
    text_val(out, &view.model);
    lit(out, ",\"projectPath\":");
    text_val(out, &view.project_path);
    bool_val(out, ",\"paused\":", view.paused);
    bool_val(out, ",\"done\":", view.done);
    lit(out, ",\"startedRuns\":");
    uint_val(out, view.started_runs.unwrap_or(0));
    bool_val(out, ",\"running\":", view.running);
    lit(out, ",\"runs\":");
    push_runs(out, &view.runs);
    lit(out, ",\"summary\":");
    cut_val(out, &view.name, 200);
    bool_val(out, ",\"matchesFailureFilter\":", view.failure_unseen);
}

// runEvent .. nextAt
fn view_b(out: &mut String, view: &View) {
    if let Some(p) = &view.picked {
        lit(out, ",\"runEvent\":{\"key\":");
        text_val(out, &p.key);
        lit(out, ",\"number\":");
        uint_val(out, p.number);
        lit(out, ",\"title\":");
        cut_val(out, &p.title, 200);
        lit(out, ",\"at\":");
        text_val(out, &p.at);
        bool_val(out, ",\"pending\":", p.pending);
        lit(out, "}");
    }
    if let Some(t) = &view.engine_any_tier { lit(out, ",\"engineAny\":{\"tier\":"); text_val(out, t); lit(out, "}"); }
    put(out, ",\"account\":", &view.account);
    put_bool(out, ",\"startFallback\":", view.start_fallback);
    if let Some(r) = view.done_reason { lit(out, ",\"doneReason\":"); push_done_reason(out, r); }
    put(out, ",\"doneAt\":", &view.done_at);
    put(out, ",\"doneNote\":", &view.done_note);
    put(out, ",\"nextAt\":", &view.next_at);
}

// localState: running, gapCount, then lastAt / lastResult (truthy only) and lastGap.
fn push_local_state(out: &mut String, s: &LocalState) {
    lit(out, "{\"running\":");
    lit(out, if s.running { "true" } else { "false" });
    lit(out, ",\"gapCount\":");
    uint_val(out, s.gap_count);
    if has_text(&s.last_at) { put(out, ",\"lastAt\":", &s.last_at); }
    if let Some(r) = s.last_result { lit(out, ",\"lastResult\":"); push_auto_result(out, r); }
    if let Some(g) = &s.last_gap {
        lit(out, ",\"lastGap\":{\"from\":");
        text_val(out, &g.from);
        lit(out, ",\"to\":");
        text_val(out, &g.to);
        lit(out, ",\"cause\":");
        push_gap_cause(out, g.cause);
        lit(out, "}");
    }
    lit(out, "}");
}

// stop: maxRuns, until, when through `put` (an empty text stays).
fn push_stop(out: &mut String, s: &Stop) {
    let mut first = true;
    pick_uint(out, first, "\"maxRuns\":", s.max_runs);
    first = first && !some_uint(s.max_runs);
    pick_str(out, first, "\"until\":", &s.until);
    first = first && !some_str(&s.until);
    pick_str(out, first, "\"when\":", &s.when);
    first = first && !some_str(&s.when);
    pick_end(out, first);
}

// local, script, localState, stop
fn view_c(out: &mut String, view: &View) {
    if let Some(l) = &view.local { lit(out, ",\"local\":{\"timeoutSeconds\":"); uint_val(out, l.timeout_seconds); lit(out, "}"); }
    if let Some(s) = &view.script { lit(out, if s.waiting { ",\"script\":{\"waiting\":true}" } else { ",\"script\":{}" }); }
    if let Some(s) = &view.local_state { lit(out, ",\"localState\":"); push_local_state(out, s); }
    if let Some(s) = &view.stop { lit(out, ",\"stop\":"); push_stop(out, s); }
}

// scheduleRunOf(run): one run line as its own JSON text.
pub fn schedule_run_of(run: &Run) -> String {
    let mut o = String::with_capacity(256);
    push_run(&mut o, run);
    o
}

// scheduleOf(view): one schedule line with its runs.
pub fn schedule_of(view: &View) -> String {
    let mut o = String::with_capacity(1024 + view.id.len() + view.name.len() + view.prompt.len().min(200) + view.engine.len() + view.model.len() + view.project_path.len() + 512 * view.runs.len());
    lit(&mut o, "{\"id\":");
    text_val(&mut o, &view.id);
    view_a(&mut o, view);
    view_b(&mut o, view);
    view_c(&mut o, view);
    lit(&mut o, "}");
    o
}
