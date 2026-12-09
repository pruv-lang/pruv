//! LMAP-WK hand Rust: Lair f049c81ab src/remote/phone-shapes.ts memorySourceOf (1358-1364), memoryItemOf (1366-1378),
//! ownedByHidden (1381-1383), memoryOwnerOf (1386-1388), memorySessionIdsOf (1391-1393), memorySessionIds (1396-1404),
//! memoryResultOf (1407-1461), put (44-46), putI18n (49-52) and src/shared/i18n/wire.ts isWireText (39-46). Same types, fns and
//! loops as root.pruv: one entry per result kind, each writing the `JSON.stringify` text of the Lair `Json` object in one pass.
//! Copied read-only from bench/l3/phonequeue (LMAP-VZ) and jsonkeep (LMAP-VP). Bytes are u8, positions usize.
use std::collections::HashSet;
use std::fmt::Write;

// A WireText arg value: the host tags `typeof` and writes a number as JS `String(n)` (GAPFIX-16: no f64 payload enum).
pub enum ArgVal { Str(String), Num(String), Other }

pub struct WireArg { pub name: String, pub value: ArgVal }

// `args` is `Option<Vec<WireArg>>` in Rust; an Option<Vec<_>> field in an entry record is refused (GAPFIX11-D1).
pub struct WireText { pub key: String, pub has_args: bool, pub args: Vec<WireArg> }

// The host's common-memory records (src/shared/common-memory-types.ts). Text enums (scope, how, action, state, code) stay
// `String` (the shaper only compares `scope` with "session"); `expiresAt?: string | null` is `Option<String>` (put skips null).
pub struct Source { pub session_id: String, pub turn_id: Option<String> }
pub struct Mem {
  pub id: String, pub scope: String, pub project_id: Option<String>, pub session_id: Option<String>, pub text: String, pub rev: i64,
  pub created_at: String, pub updated_at: String, pub how: String, pub source: Option<Source>, pub expires_at: Option<String>, pub expired: Option<bool>,
}
pub struct ProjInfo { pub id: String, pub name: String, pub registered: bool }
// `usage.projects` is a JS object: the host passes its entries in key order (no sorting here; integer-like ids reorder in JS: KD).
pub struct ProjUse { pub id: String, pub bytes: i64 }
pub struct SessUse { pub id: String, pub usage: i64 }
pub struct ListR {
  pub memories: Vec<Mem>, pub projects: Vec<ProjInfo>, pub usage_global: i64, pub usage_projects: Vec<ProjUse>, pub limit_item: i64, pub limit_scope: i64,
  pub auto_save: bool, pub current_project_id: Option<String>, pub session: Option<SessUse>,
}
pub struct LogEntry {
  pub seq: i64, pub memory_id: String, pub rev: i64, pub action: String, pub how: String, pub scope: String, pub project_id: Option<String>,
  pub session_id: Option<String>, pub text: Option<String>, pub expires_at: Option<String>, pub source: Option<Source>, pub at: String,
}
// `deleted?: true`: false is absent.
pub struct Rev {
  pub id: String, pub rev: i64, pub scope: Option<String>, pub session_id: Option<String>, pub text: Option<String>, pub expires_at: Option<String>, pub deleted: bool,
}
// `removed?: true`: false is absent; `expired?: true` and `undoable?: boolean` are written as stored.
pub struct Cand {
  pub turn_id: String, pub key: String, pub state: String, pub memory_id: Option<String>, pub rev: Option<i64>, pub how: Option<String>,
  pub undoable: Option<bool>, pub blocked: Option<String>, pub auto_skipped: Option<String>, pub shown_text: Option<String>, pub edited: Option<String>,
  pub removed: bool, pub expired: Option<bool>, pub owner_session_id: Option<String>,
}
pub struct Changed { pub memory: Option<Mem>, pub removed_id: Option<String> }
// `ok: false` result: `error` is always there, `errorI18n` only when it is a WireText (the host split as phonequeue).
pub struct FailR {
  pub code: String, pub error: String, pub error_i18n: Option<WireText>, pub current: Option<Mem>, pub usage: Option<i64>, pub sensitive: Option<String>,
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

// The hidden ids as a set of borrowed `str`, built once per call.
fn id_set(ids: &[String]) -> HashSet<&str> {
    let mut set: HashSet<&str> = HashSet::new();
    for s in ids { set.insert(s.as_str()); }
    set
}

// hidden.has(sessionId) for a present session id.
fn is_hidden(hidden: &HashSet<&str>, sid: &Option<String>) -> bool {
    match sid { Some(s) => hidden.contains(s.as_str()), None => false }
}

// scope === 'session'
fn is_session(scope: &str) -> bool {
    scope.as_bytes() == b"session"
}

// ownedByHidden(scope, sessionId, hidden)
fn owned_by_hidden(scope: &str, sid: &Option<String>, hidden: &HashSet<&str>) -> bool {
    is_session(scope) && is_hidden(hidden, sid)
}

// ownedByHidden with `scope?: string` (an absent scope is never 'session').
fn owned_opt(scope: &Option<String>, sid: &Option<String>, hidden: &HashSet<&str>) -> bool {
    match scope { Some(s) => owned_by_hidden(s, sid, hidden), None => false }
}

// put(out, 'sessionId', memoryOwnerOf(sessionId, hidden)): a hidden owner is left out.
fn put_owner(out: &mut String, key: &str, sid: &Option<String>, hidden: &HashSet<&str>) {
    if let Some(s) = sid {
        if !hidden.contains(s.as_str()) { lit(out, key); text_val(out, s); }
    }
}

// put(out, 'source', memorySourceOf(source, hidden)): absent, `{}` (hidden conversation) or {sessionId, turnId?}.
fn put_source(out: &mut String, key: &str, src: &Option<Source>, hidden: &HashSet<&str>) {
    if let Some(s) = src {
        lit(out, key);
        if hidden.contains(s.session_id.as_str()) {
            lit(out, "{}");
        } else {
            lit(out, "{\"sessionId\":");
            text_val(out, &s.session_id);
            put(out, ",\"turnId\":", &s.turn_id);
            lit(out, "}");
        }
    }
}

// memoryItemOf
fn push_mem(out: &mut String, m: &Mem, hidden: &HashSet<&str>) {
    let owned = owned_by_hidden(&m.scope, &m.session_id, hidden);
    lit(out, "{\"id\":");
    text_val(out, &m.id);
    lit(out, ",\"scope\":");
    text_val(out, &m.scope);
    lit(out, ",\"text\":");
    if owned { lit(out, "\"\""); } else { text_val(out, &m.text); }
    lit(out, ",\"rev\":");
    int_val(out, m.rev);
    lit(out, ",\"createdAt\":");
    text_val(out, &m.created_at);
    lit(out, ",\"updatedAt\":");
    text_val(out, &m.updated_at);
    lit(out, ",\"how\":");
    text_val(out, &m.how);
    if owned { lit(out, ",\"hidden\":true"); }
    put(out, ",\"projectId\":", &m.project_id);
    put_owner(out, ",\"sessionId\":", &m.session_id, hidden);
    put_source(out, ",\"source\":", &m.source, hidden);
    put(out, ",\"expiresAt\":", &m.expires_at);
    put_bool(out, ",\"expired\":", m.expired);
    lit(out, "}");
}

fn push_mems(out: &mut String, items: &[Mem], hidden: &HashSet<&str>) {
    lit(out, "[");
    for (i, m) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_mem(out, m, hidden);
    }
    lit(out, "]");
}

fn push_projects(out: &mut String, items: &[ProjInfo]) {
    lit(out, "[");
    for (i, p) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        lit(out, "{\"id\":");
        text_val(out, &p.id);
        lit(out, ",\"name\":");
        text_val(out, &p.name);
        lit(out, ",\"registered\":");
        lit(out, if p.registered { "true" } else { "false" });
        lit(out, "}");
    }
    lit(out, "]");
}

// `usage.projects` as an object, entries in the host's key order.
fn push_proj_usage(out: &mut String, items: &[ProjUse]) {
    lit(out, "{");
    for (i, p) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        text_val(out, &p.id);
        lit(out, ":");
        int_val(out, p.bytes);
    }
    lit(out, "}");
}

// memoryResultOf, kind 'list'
pub fn memory_list_of(list: &ListR, hidden: &[String]) -> String {
    let set = id_set(hidden);
    let mut o = String::with_capacity(256 + 512 * list.memories.len() + 128 * list.projects.len() + 64 * list.usage_projects.len());
    lit(&mut o, "{\"ok\":true,\"kind\":\"list\",\"memories\":");
    push_mems(&mut o, &list.memories, &set);
    lit(&mut o, ",\"projects\":");
    push_projects(&mut o, &list.projects);
    lit(&mut o, ",\"usage\":{\"global\":");
    int_val(&mut o, list.usage_global);
    lit(&mut o, ",\"projects\":");
    push_proj_usage(&mut o, &list.usage_projects);
    lit(&mut o, "},\"limits\":{\"item\":");
    int_val(&mut o, list.limit_item);
    lit(&mut o, ",\"scope\":");
    int_val(&mut o, list.limit_scope);
    lit(&mut o, "},\"autoSave\":");
    lit(&mut o, if list.auto_save { "true" } else { "false" });
    put(&mut o, ",\"currentProjectId\":", &list.current_project_id);
    if let Some(s) = &list.session {
        lit(&mut o, ",\"session\":{\"id\":");
        text_val(&mut o, &s.id);
        lit(&mut o, ",\"usage\":");
        int_val(&mut o, s.usage);
        lit(&mut o, "}");
    }
    lit(&mut o, "}");
    o
}

// one 'list-log' entry
fn push_log_entry(out: &mut String, e: &LogEntry, hidden: &HashSet<&str>) {
    lit(out, "{\"seq\":");
    int_val(out, e.seq);
    lit(out, ",\"memoryId\":");
    text_val(out, &e.memory_id);
    lit(out, ",\"rev\":");
    int_val(out, e.rev);
    lit(out, ",\"action\":");
    text_val(out, &e.action);
    lit(out, ",\"how\":");
    text_val(out, &e.how);
    lit(out, ",\"scope\":");
    text_val(out, &e.scope);
    lit(out, ",\"at\":");
    text_val(out, &e.at);
    put(out, ",\"projectId\":", &e.project_id);
    put_owner(out, ",\"sessionId\":", &e.session_id, hidden);
    put(out, ",\"text\":", &e.text);
    put(out, ",\"expiresAt\":", &e.expires_at);
    put_source(out, ",\"source\":", &e.source, hidden);
    lit(out, "}");
}

// memoryResultOf, kind 'list-log' (entries owned by a hidden conversation are dropped)
pub fn memory_log_of(entries: &[LogEntry], hidden: &[String]) -> String {
    let set = id_set(hidden);
    let mut o = String::with_capacity(128 + 384 * entries.len());
    lit(&mut o, "{\"ok\":true,\"kind\":\"list-log\",\"entries\":[");
    let mut wrote = false;
    for e in entries {
        if !owned_by_hidden(&e.scope, &e.session_id, &set) {
            if wrote { lit(&mut o, ","); }
            wrote = true;
            push_log_entry(&mut o, e, &set);
        }
    }
    lit(&mut o, "]}");
    o
}

// one 'read-revisions' item
fn push_rev(out: &mut String, r: &Rev, hidden: &HashSet<&str>) {
    lit(out, "{\"id\":");
    text_val(out, &r.id);
    lit(out, ",\"rev\":");
    int_val(out, r.rev);
    put(out, ",\"scope\":", &r.scope);
    if !owned_opt(&r.scope, &r.session_id, hidden) {
        put(out, ",\"text\":", &r.text);
        put(out, ",\"expiresAt\":", &r.expires_at);
    }
    if r.deleted { lit(out, ",\"deleted\":true"); }
    lit(out, "}");
}

// memoryResultOf, kind 'read-revisions'
pub fn memory_revisions_of(items: &[Rev], hidden: &[String]) -> String {
    let set = id_set(hidden);
    let mut o = String::with_capacity(128 + 256 * items.len());
    lit(&mut o, "{\"ok\":true,\"kind\":\"read-revisions\",\"items\":[");
    for (i, r) in items.iter().enumerate() {
        if i > 0 { lit(&mut o, ","); }
        push_rev(&mut o, r, &set);
    }
    lit(&mut o, "]}");
    o
}

// one 'list-candidates' item
fn push_cand(out: &mut String, c: &Cand, hidden: &HashSet<&str>) {
    lit(out, "{\"turnId\":");
    text_val(out, &c.turn_id);
    lit(out, ",\"key\":");
    text_val(out, &c.key);
    lit(out, ",\"state\":");
    text_val(out, &c.state);
    // A saved memory that a hidden conversation owns hides memoryId, rev, shownText and undoable.
    let owned = is_hidden(hidden, &c.owner_session_id);
    if !owned { put(out, ",\"memoryId\":", &c.memory_id); }
    if !owned { put_int(out, ",\"rev\":", c.rev); }
    put(out, ",\"how\":", &c.how);
    if !owned { put_bool(out, ",\"undoable\":", c.undoable); }
    put(out, ",\"blocked\":", &c.blocked);
    put(out, ",\"autoSkipped\":", &c.auto_skipped);
    if !owned { put(out, ",\"shownText\":", &c.shown_text); }
    put(out, ",\"edited\":", &c.edited);
    if c.removed { lit(out, ",\"removed\":true"); }
    put_bool(out, ",\"expired\":", c.expired);
    lit(out, "}");
}

// memoryResultOf, kind 'list-candidates'
pub fn memory_candidates_of(items: &[Cand], hidden: &[String]) -> String {
    let set = id_set(hidden);
    let mut o = String::with_capacity(128 + 256 * items.len());
    lit(&mut o, "{\"ok\":true,\"kind\":\"list-candidates\",\"items\":[");
    for (i, c) in items.iter().enumerate() {
        if i > 0 { lit(&mut o, ","); }
        push_cand(&mut o, c, &set);
    }
    lit(&mut o, "]}");
    o
}

// memoryResultOf, kind 'changed'
pub fn memory_changed_of(changed: &Changed, hidden: &[String]) -> String {
    let set = id_set(hidden);
    let mut o = String::with_capacity(1024);
    lit(&mut o, "{\"ok\":true,\"kind\":\"changed\"");
    if let Some(m) = &changed.memory {
        lit(&mut o, ",\"memory\":");
        push_mem(&mut o, m, &set);
    }
    put(&mut o, ",\"removedId\":", &changed.removed_id);
    lit(&mut o, "}");
    o
}

// memoryResultOf, the `ok: false` branch
pub fn memory_fail_of(fail: &FailR, hidden: &[String]) -> String {
    let set = id_set(hidden);
    let mut o = String::with_capacity(1024 + fail.error.len());
    lit(&mut o, "{\"ok\":false,\"code\":");
    text_val(&mut o, &fail.code);
    lit(&mut o, ",\"error\":");
    text_val(&mut o, &fail.error);
    put_i18n(&mut o, ",\"errorI18n\":", &fail.error_i18n);
    if let Some(m) = &fail.current {
        lit(&mut o, ",\"current\":");
        push_mem(&mut o, m, &set);
    }
    put_int(&mut o, ",\"usage\":", fail.usage);
    put(&mut o, ",\"sensitive\":", &fail.sensitive);
    lit(&mut o, "}");
    o
}

// memorySessionIdsOf: the source's conversation, then the owner conversation.
fn push_ids(out: &mut Vec<String>, src: &Option<Source>, sid: &Option<String>) {
    if let Some(s) = src { out.push(s.session_id.clone()); }
    if let Some(s) = sid { out.push(s.clone()); }
}

// memorySessionIds, kind 'list'
pub fn memory_session_ids_list(memories: &[Mem]) -> Vec<String> {
    let mut o: Vec<String> = Vec::new();
    for m in memories { push_ids(&mut o, &m.source, &m.session_id); }
    o
}

// memorySessionIds, kind 'list-log'
pub fn memory_session_ids_log(entries: &[LogEntry]) -> Vec<String> {
    let mut o: Vec<String> = Vec::new();
    for e in entries { push_ids(&mut o, &e.source, &e.session_id); }
    o
}

// memorySessionIds, kind 'read-revisions': the owner conversation only.
pub fn memory_session_ids_revisions(items: &[Rev]) -> Vec<String> {
    let mut o: Vec<String> = Vec::new();
    for r in items { if let Some(s) = &r.session_id { o.push(s.clone()); } }
    o
}

// memorySessionIds, kind 'list-candidates': the owner conversation only.
pub fn memory_session_ids_candidates(items: &[Cand]) -> Vec<String> {
    let mut o: Vec<String> = Vec::new();
    for c in items { if let Some(s) = &c.owner_session_id { o.push(s.clone()); } }
    o
}

// memorySessionIds, kind 'changed': the memory's conversations.
pub fn memory_session_ids_changed(changed: &Changed) -> Vec<String> {
    let mut o: Vec<String> = Vec::new();
    if let Some(m) = &changed.memory { push_ids(&mut o, &m.source, &m.session_id); }
    o
}

// memorySessionIds, `ok: false`: the conflicting memory's conversations.
pub fn memory_session_ids_fail(fail: &FailR) -> Vec<String> {
    let mut o: Vec<String> = Vec::new();
    if let Some(m) = &fail.current { push_ids(&mut o, &m.source, &m.session_id); }
    o
}
