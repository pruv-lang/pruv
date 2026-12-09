//! LMAP-XB hand Rust: Lair dc75b4738 src/remote/phone-chat-more.ts `put` (20-22), `respondFields` (78-85), `sendRequestId` (91-93), `nativeAgentsOf` (100-110),
//! `autoApprovalOf` (116-121), `chatRefsOf` (124-133), `syncViewOf` (136-143), `lastCanceledOf` (146-151), `budgetViewOf` (157-169). Each fn writes the
//! `JSON.stringify` text of the Lair `Json` value in one pass into one `String` (keys in insertion order). Copied read-only: the budget parts
//! (`budget_shown_minutes`, the part rows of `budget_parts`) from bench/l3/budgetvoice (src/logic/budget-display.ts 19-23, 30-50) with the kinds as an enum and the
//! ISO parser from bench/l3/isotime (hand copy below); the JSON writer from bench/l3/phonerow.
//! Host (not ported): every async fn, `NO_MORE`, `syncViewOf`'s `if (!sync)`, `budgetViewOf`'s closed state as a host branch (here `None`), the `base: Json` of
//! `autoApprovalOf` (the host passes the six fields it reads), the choice of the text in `sendRequestId` (the host picks the text from `use_wait_id`).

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
pub struct Sync { pub owner: String, pub owner_name: String, pub origin_project_path: Option<String> }
pub struct Canceled { pub id: String, pub at: String, pub title: String, pub files: usize, pub fresh_thread: bool, pub steer: bool }
#[derive(Clone, Copy)]
pub enum BState { Open, Halted, Closed }
#[derive(Clone, Copy)]
pub enum Counter { Time, Delegations, Commands, Reviews, Checks }
pub struct Limits { pub time_minutes: usize, pub delegations: usize, pub commands: usize, pub reviews: usize, pub checks: usize }
pub struct Used { pub active_ms: usize, pub delegations: usize, pub commands: usize, pub reviews: usize, pub checks: usize, pub tools: usize, pub failures: usize, pub retries: usize }
pub struct Halt { pub reason: Counter, pub at: String }
pub struct Auto { pub count: usize, pub stopped: bool }
pub struct Budget {
    pub id: String, pub opened_at: String, pub state: BState, pub limits: Limits, pub used: Used, pub unlimited: bool,
    pub active_since: Option<String>, pub halt: Option<Halt>, pub auto_continue: Option<Auto>,
}
pub struct Base { pub id: String, pub kind: String, pub cwd: String, pub created_at: String, pub summary: String, pub command: Option<String> }
pub struct More { pub elicitation: bool, pub browser: bool }
pub struct Respond { pub raise_to_full: bool, pub scope: Option<String>, pub handoff_agent: bool }
#[derive(Clone, Copy)]
pub enum PartKind { Time, Delegations, Commands, Reviews, Checks, Tools, Failures, Retries }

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

// put (phone-chat-more.ts 20-22): the key only when the value is there (undefined / null are None); `false`, `0` and `''` are written.
fn put(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); text_val(out, t); }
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

pub fn native_agents_of(agents: &Vec<Agent>) -> String {
    let mut o = String::with_capacity(1024);
    lit(&mut o, "[");
    for (i, a) in agents.iter().enumerate() {
        if i > 0 { lit(&mut o, ","); }
        push_agent(&mut o, a);
    }
    lit(&mut o, "]");
    o
}

// autoApprovalOf (116-121)
pub fn auto_approval_of(base: &Base, rowless: bool) -> String {
    let mut o = String::with_capacity(512);
    lit(&mut o, "{\"id\":");
    text_val(&mut o, &base.id);
    lit(&mut o, ",\"kind\":");
    text_val(&mut o, &base.kind);
    lit(&mut o, ",\"cwd\":");
    text_val(&mut o, &base.cwd);
    lit(&mut o, ",\"at\":");
    text_val(&mut o, &base.created_at);
    lit(&mut o, ",\"summary\":");
    text_val(&mut o, &base.summary);
    put(&mut o, ",\"command\":", &base.command);
    if rowless { lit(&mut o, ",\"rowless\":true"); }
    lit(&mut o, "}");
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

pub fn chat_refs_of(refs: &Vec<ChatRef>) -> String {
    let mut o = String::with_capacity(1024);
    lit(&mut o, "[");
    for (i, r) in refs.iter().enumerate() {
        if i > 0 { lit(&mut o, ","); }
        push_ref(&mut o, r);
    }
    lit(&mut o, "]");
    o
}

// syncViewOf (136-143): the host keeps `if (!sync) return undefined` and passes `foreign = syncForeign !== undefined`.
pub fn sync_view_of(sync: &Sync, foreign: bool) -> String {
    let mut o = String::with_capacity(256);
    lit(&mut o, "{\"foreign\":");
    bool_val(&mut o, foreign);
    lit(&mut o, ",\"owner\":");
    text_val(&mut o, &sync.owner);
    lit(&mut o, ",\"ownerName\":");
    text_val(&mut o, &sync.owner_name);
    put(&mut o, ",\"originProjectPath\":", &sync.origin_project_path);
    lit(&mut o, "}");
    o
}

// lastCanceledOf (146-151)
pub fn last_canceled_of(item: &Canceled) -> String {
    let mut o = String::with_capacity(256);
    lit(&mut o, "{\"id\":");
    text_val(&mut o, &item.id);
    lit(&mut o, ",\"at\":");
    text_val(&mut o, &item.at);
    lit(&mut o, ",\"title\":");
    text_val(&mut o, &item.title);
    lit(&mut o, ",\"files\":");
    uint_val(&mut o, item.files);
    if item.fresh_thread { lit(&mut o, ",\"freshThread\":true"); }
    if item.steer { lit(&mut o, ",\"steer\":true"); }
    lit(&mut o, "}");
    o
}

// ---- budget-display.ts budgetShownMinutes (19-23) over the ISO parser of bench/l3/isotime (README KD-1: `Date.parse` -> `iso_parse`)
const DAY_MS: i64 = 86_400_000;

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn digits(b: &[u8], at: usize, n: usize) -> Option<i64> {
    let mut v = 0;
    for &c in &b[at..at + n] {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as i64;
    }
    Some(v)
}

fn iso_parse(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let n = b.len();
    if ![10, 20, 24, 25, 29].contains(&n) || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, d) = (digits(b, 0, 4)?, digits(b, 5, 2)?, digits(b, 8, 2)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = days_from_civil(y, m, d) * DAY_MS;
    if n == 10 {
        return Some(day);
    }
    if b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (h, mi, s) = (digits(b, 11, 2)?, digits(b, 14, 2)?, digits(b, 17, 2)?);
    if h > 24 || mi > 59 || s > 59 {
        return None;
    }
    let mut zone = 19;
    let mut f = 0;
    if n == 24 || n == 29 {
        if b[19] != b'.' {
            return None;
        }
        f = digits(b, 20, 3)?;
        zone = 23;
    }
    if h == 24 && (mi | s | f) != 0 {
        return None;
    }
    let off = if n == 20 || n == 24 {
        if b[zone] != b'Z' {
            return None;
        }
        0
    } else {
        let sign = match b[zone] { b'+' => 1, b'-' => -1, _ => return None };
        if b[zone + 3] != b':' {
            return None;
        }
        let (oh, om) = (digits(b, zone + 1, 2)?, digits(b, zone + 4, 2)?);
        if oh > 23 || om > 59 {
            return None;
        }
        sign * (oh * 3_600_000 + om * 60_000)
    };
    Some(day + h * 3_600_000 + mi * 60_000 + s * 1000 + f - off)
}

fn budget_shown_minutes(active_ms: usize, active_since: &Option<String>, now: i64) -> usize {
    let running = active_since.as_deref().and_then(iso_parse).map_or(0, |at| (now - at).max(0));
    ((active_ms as i64 + running) / 60_000) as usize
}

fn push_part_kind(out: &mut String, k: PartKind) {
    lit(out, match k {
        PartKind::Time => "time", PartKind::Delegations => "delegations", PartKind::Commands => "commands", PartKind::Reviews => "reviews",
        PartKind::Checks => "checks", PartKind::Tools => "tools", PartKind::Failures => "failures", PartKind::Retries => "retries",
    });
}

// One `{kind, used[, limit]}` part (`limit` only when not undefined).
fn push_part(o: &mut String, first: bool, kind: PartKind, used: usize, limit: Option<usize>) {
    if !first { lit(o, ","); }
    lit(o, "{\"kind\":\"");
    push_part_kind(o, kind);
    lit(o, "\",\"used\":");
    uint_val(o, used);
    if let Some(n) = limit { lit(o, ",\"limit\":"); uint_val(o, n); }
    lit(o, "}");
}

fn limit_of(unlimited: bool, n: usize) -> Option<usize> {
    if unlimited { return None; }
    Some(n)
}

fn push_counter(out: &mut String, c: Counter) {
    lit(out, match c {
        Counter::Time => "time", Counter::Delegations => "delegations", Counter::Commands => "commands", Counter::Reviews => "reviews", Counter::Checks => "checks",
    });
}

fn push_state(out: &mut String, s: BState) {
    lit(out, match s { BState::Open => "open", BState::Halted => "halted", BState::Closed => "closed" });
}

// budgetDisplayParts(budget, full = halted, now).parts as the `parts` array: budget-display.ts 30-50.
fn push_parts(o: &mut String, b: &Budget, full: bool, now: i64) {
    lit(o, ",\"parts\":[");
    push_part(o, true, PartKind::Time, budget_shown_minutes(b.used.active_ms, &b.active_since, now), limit_of(b.unlimited, b.limits.time_minutes));
    push_part(o, false, PartKind::Delegations, b.used.delegations, limit_of(b.unlimited, b.limits.delegations));
    push_part(o, false, PartKind::Commands, b.used.commands, limit_of(b.unlimited, b.limits.commands));
    push_part(o, false, PartKind::Reviews, b.used.reviews, limit_of(b.unlimited, b.limits.reviews));
    push_part(o, false, PartKind::Checks, b.used.checks, limit_of(b.unlimited, b.limits.checks));
    if full { push_part(o, false, PartKind::Tools, b.used.tools, None); }
    if b.used.failures > 0 { push_part(o, false, PartKind::Failures, b.used.failures, None); }
    if full && b.used.retries > 0 { push_part(o, false, PartKind::Retries, b.used.retries, None); }
    lit(o, "]");
}

// budgetViewOf (157-169): a closed budget is `None` (the TS returns undefined).
pub fn budget_view_of(b: &Budget, now: i64) -> Option<String> {
    if let BState::Closed = b.state { return None; }
    let mut o = String::with_capacity(1024);
    lit(&mut o, "{\"id\":");
    text_val(&mut o, &b.id);
    lit(&mut o, ",\"openedAt\":");
    text_val(&mut o, &b.opened_at);
    lit(&mut o, ",\"state\":\"");
    push_state(&mut o, b.state);
    lit(&mut o, "\",\"limits\":{\"timeMinutes\":");
    uint_val(&mut o, b.limits.time_minutes);
    lit(&mut o, ",\"delegations\":");
    uint_val(&mut o, b.limits.delegations);
    lit(&mut o, ",\"commands\":");
    uint_val(&mut o, b.limits.commands);
    lit(&mut o, ",\"reviews\":");
    uint_val(&mut o, b.limits.reviews);
    lit(&mut o, ",\"checks\":");
    uint_val(&mut o, b.limits.checks);
    lit(&mut o, "},\"used\":{\"activeMs\":");
    uint_val(&mut o, b.used.active_ms);
    lit(&mut o, ",\"delegations\":");
    uint_val(&mut o, b.used.delegations);
    lit(&mut o, ",\"commands\":");
    uint_val(&mut o, b.used.commands);
    lit(&mut o, ",\"reviews\":");
    uint_val(&mut o, b.used.reviews);
    lit(&mut o, ",\"checks\":");
    uint_val(&mut o, b.used.checks);
    lit(&mut o, ",\"tools\":");
    uint_val(&mut o, b.used.tools);
    lit(&mut o, ",\"failures\":");
    uint_val(&mut o, b.used.failures);
    lit(&mut o, ",\"retries\":");
    uint_val(&mut o, b.used.retries);
    lit(&mut o, "}");
    if b.unlimited { lit(&mut o, ",\"unlimited\":true"); }
    put(&mut o, ",\"activeSince\":", &b.active_since);
    if let Some(h) = &b.halt {
        lit(&mut o, ",\"halt\":{\"reason\":\"");
        push_counter(&mut o, h.reason);
        lit(&mut o, "\",\"at\":");
        text_val(&mut o, &h.at);
        lit(&mut o, "}");
    }
    if let Some(a) = &b.auto_continue {
        lit(&mut o, ",\"autoContinue\":{\"count\":");
        uint_val(&mut o, a.count);
        if a.stopped { lit(&mut o, ",\"stopped\":true"); }
        lit(&mut o, "}");
    }
    push_parts(&mut o, b, matches!(b.state, BState::Halted), now);
    lit(&mut o, "}");
    Some(o)
}

// respondFields (78-85): four spreads in order; all absent -> `{}`.
pub fn respond_fields(args: &Respond, more: &More) -> String {
    let mut o = String::with_capacity(128);
    let mut n: usize = 0;
    lit(&mut o, "{");
    if args.raise_to_full { lit(&mut o, "\"raiseToFull\":true"); n += 1; }
    if more.browser {
        if let Some(s) = &args.scope {
            if !s.is_empty() {
                if n > 0 { lit(&mut o, ","); }
                lit(&mut o, "\"scope\":");
                text_val(&mut o, s);
                n += 1;
            }
        }
    }
    if more.browser && args.handoff_agent {
        if n > 0 { lit(&mut o, ","); }
        lit(&mut o, "\"handoff\":\"agent\"");
        n += 1;
    }
    if !more.elicitation {
        if n > 0 { lit(&mut o, ","); }
        lit(&mut o, "\"noElicitation\":true");
    }
    lit(&mut o, "}");
    o
}

// sendRequestId (91-93): `more.browser && waitId ? waitId : requestId`; `has_wait` is `waitId` truthy (a `''` waitId falls back), the host picks the text.
pub fn use_wait_id(has_wait: bool, more: &More) -> bool {
    more.browser && has_wait
}
