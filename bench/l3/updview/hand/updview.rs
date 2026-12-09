//! LMAP-WP hand Rust: Lair dc75b4738 src/remote/phone-shapes.ts updateViewOf (1766-1791) and the projections inside settingsMetaOf
//! (1723-1764: the engineLogins pick, the sync view, the about.update replace), put (44-46), putI18n (49-52), scrubWireArgs
//! (1187-1189), scrub (1191-1213) and src/shared/i18n/wire.ts isWireText (39-46). Same types, fns and loops as root.pruv.
//! Each entry writes the `JSON.stringify` text of the Lair `Json` object in one pass into one `String` (keys in insertion order).
//! Copied read-only from bench/l3/delegview (LMAP-WJ): `space_at`, `space_before`, `width`, `units`, the `scrub` byte scan and its
//! private fns, the writer (`hex_digit`, `push_escaped`, `lit`, `text_val`, `uint_val`, `int_val`, `put`, `scrubbed_val`, `put_scrubbed`),
//! `is_wire_text`, `push_arg`, `put_i18n`. Bytes are u8, positions and counts usize.

pub enum ArgVal { Str(String), Num(String), Other }

pub struct WireArg { pub name: String, pub value: ArgVal }

// `args` is `Option<Vec<WireArg>>` in Rust; an Option<Vec<_>> field in an entry record is refused (GAPFIX11-D1).
pub struct WireText { pub key: String, pub has_args: bool, pub args: Vec<WireArg> }

pub enum Phase { Off, Idle, Checking, Available, Downloading, Verifying, Ready, Applying, Error }
pub enum Failed { Check, Download }
pub enum Startup { Observing, Confirmed }
pub enum Waiting { Install, Other }
pub enum LinkReason { Deb, Sandbox }
pub enum NoteKind { Notice, New, Improved, Fixed }
pub struct Note { pub kind: NoteKind, pub ko: String, pub en: String }
pub struct Current { pub build: String, pub release: Option<i64> }
pub struct Progress { pub received: usize, pub total: usize }
pub enum ROutcome { Updated, RolledBack, Held, Unknown }
pub struct LastResult { pub job_id: String, pub outcome: ROutcome, pub from_build: String, pub to_build: String, pub at: String, pub reason: Option<String> }
pub struct Changes { pub version: String, pub items: Vec<Note> }
pub struct Available {
    pub release: i64, pub build: String, pub version: String, pub published_at: String, pub notes: String, pub size: usize, pub store_changes: bool,
    pub changes: Option<Changes>, pub link_reason: Option<LinkReason>,
}
pub struct Update {
    pub phase: Phase, pub auto_check: bool, pub can_apply: bool, pub current: Current, pub disabled_reason: Option<String>,
    pub disabled_reason_i18n: Option<WireText>, pub last_checked_at: Option<String>, pub last_error: Option<String>, pub failed: Option<Failed>,
    pub startup_update: Option<Startup>, pub waiting: Option<Waiting>, pub available: Option<Available>, pub progress: Option<Progress>,
    pub last_result: Option<LastResult>,
}

pub enum SState { Off, On, Paused, NeedsRejoin, Locked }
pub enum DKind { Desktop, Server }
// `none` in Lair; `None` is a reserved variant name in Pruv.
pub enum KeyStorage { Secure, File, NoStore }
pub struct Items { pub records: bool, pub attachments: bool, pub settings: bool }
pub struct Device { pub id: String, pub name: String, pub kind: DKind, pub written_at: Option<String>, pub self_: bool, pub excluded: bool }
pub struct Sync {
    pub state: SState, pub folder: Option<String>, pub vault_id: Option<String>, pub device_id: Option<String>, pub device_name: Option<String>,
    pub items: Items, pub last_push_at: Option<String>, pub last_pull_at: Option<String>, pub pending: usize, pub missing_blobs: usize,
    pub running: bool, pub error: Option<String>, pub error_i18n: Option<WireText>, pub failures: usize, pub devices: Vec<Device>,
    pub key_storage: KeyStorage, pub vault_too_new: bool,
}
pub struct Login { pub engine: String, pub name: Option<String>, pub removed: bool, pub credit_use: bool }
// The host passes the logins in `Object.entries` order; `about_has_update` is `'update' in about`.
pub struct Meta { pub logins: Vec<Login>, pub sync: Option<Sync>, pub about_has_update: bool, pub update: Option<Update> }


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


fn put_bool(out: &mut String, key: &str, b: bool) {
    lit(out, key);
    lit(out, if b { "true" } else { "false" });
}

// An enum member written as its Lair name.
fn name_val(out: &mut String, name: &str) {
    lit(out, "\"");
    lit(out, name);
    lit(out, "\"");
}

fn push_phase(out: &mut String, v: &Phase) {
    name_val(out, match v {
        Phase::Off => "off", Phase::Idle => "idle", Phase::Checking => "checking", Phase::Available => "available", Phase::Downloading => "downloading",
        Phase::Verifying => "verifying", Phase::Ready => "ready", Phase::Applying => "applying", Phase::Error => "error",
    });
}
fn push_failed(out: &mut String, v: &Failed) { name_val(out, match v { Failed::Check => "check", Failed::Download => "download" }); }
fn push_startup(out: &mut String, v: &Startup) { name_val(out, match v { Startup::Observing => "observing", Startup::Confirmed => "confirmed" }); }
fn push_waiting(out: &mut String, v: &Waiting) { name_val(out, match v { Waiting::Install => "install", Waiting::Other => "other" }); }
fn push_link_reason(out: &mut String, v: &LinkReason) { name_val(out, match v { LinkReason::Deb => "deb", LinkReason::Sandbox => "sandbox" }); }
fn push_note_kind(out: &mut String, v: &NoteKind) {
    name_val(out, match v { NoteKind::Notice => "notice", NoteKind::New => "new", NoteKind::Improved => "improved", NoteKind::Fixed => "fixed" });
}
fn push_outcome(out: &mut String, v: &ROutcome) {
    name_val(out, match v { ROutcome::Updated => "updated", ROutcome::RolledBack => "rolled-back", ROutcome::Held => "held", ROutcome::Unknown => "unknown" });
}
fn push_sstate(out: &mut String, v: &SState) {
    name_val(out, match v { SState::Off => "off", SState::On => "on", SState::Paused => "paused", SState::NeedsRejoin => "needs-rejoin", SState::Locked => "locked" });
}
fn push_dkind(out: &mut String, v: &DKind) { name_val(out, match v { DKind::Desktop => "desktop", DKind::Server => "server" }); }
fn push_key_storage(out: &mut String, v: &KeyStorage) {
    name_val(out, match v { KeyStorage::Secure => "secure", KeyStorage::File => "file", KeyStorage::NoStore => "none" });
}

// `put(view, key, value)` for an enum member.
fn put_enum<T>(out: &mut String, key: &str, v: &Option<T>, one: fn(&mut String, &T)) {
    if let Some(t) = v { lit(out, key); one(out, t); }
}

fn push_notes(out: &mut String, items: &[Note]) {
    lit(out, "[");
    for (i, n) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        lit(out, "{\"kind\":");
        push_note_kind(out, &n.kind);
        lit(out, ",\"ko\":");
        text_val(out, &n.ko);
        lit(out, ",\"en\":");
        text_val(out, &n.en);
        lit(out, "}");
    }
    lit(out, "]");
}

fn push_available(out: &mut String, a: &Available) {
    lit(out, ",\"available\":{\"release\":");
    int_val(out, a.release);
    lit(out, ",\"build\":");
    text_val(out, &a.build);
    lit(out, ",\"version\":");
    text_val(out, &a.version);
    lit(out, ",\"publishedAt\":");
    text_val(out, &a.published_at);
    lit(out, ",\"notes\":");
    text_val(out, &a.notes);
    lit(out, ",\"size\":");
    uint_val(out, a.size);
    put_bool(out, ",\"storeChanges\":", a.store_changes);
    if let Some(c) = &a.changes {
        lit(out, ",\"changes\":{\"version\":");
        text_val(out, &c.version);
        lit(out, ",\"items\":");
        push_notes(out, &c.items);
        lit(out, "}");
    }
    put_enum(out, ",\"linkReason\":", &a.link_reason, push_link_reason);
    lit(out, "}");
}

fn push_last_result(out: &mut String, r: &LastResult) {
    lit(out, ",\"lastResult\":{\"jobId\":");
    text_val(out, &r.job_id);
    lit(out, ",\"outcome\":");
    push_outcome(out, &r.outcome);
    lit(out, ",\"fromBuild\":");
    text_val(out, &r.from_build);
    lit(out, ",\"toBuild\":");
    text_val(out, &r.to_build);
    lit(out, ",\"at\":");
    text_val(out, &r.at);
    put_scrubbed(out, ",\"reason\":", &r.reason);
    lit(out, "}");
}

// The body of updateViewOf after its `{`: every member, no closing brace.
fn push_update(out: &mut String, u: &Update) {
    lit(out, "{\"phase\":");
    push_phase(out, &u.phase);
    put_bool(out, ",\"autoCheck\":", u.auto_check);
    put_bool(out, ",\"canApply\":", u.can_apply);
    lit(out, ",\"current\":{\"build\":");
    text_val(out, &u.current.build);
    lit(out, ",\"release\":");
    match u.current.release { Some(n) => int_val(out, n), None => lit(out, "null") }
    lit(out, "}");
    put_scrubbed(out, ",\"disabledReason\":", &u.disabled_reason);
    if u.disabled_reason.is_some() { put_i18n(out, ",\"disabledReasonI18n\":", &u.disabled_reason_i18n, true); }
    put(out, ",\"lastCheckedAt\":", &u.last_checked_at);
    put_scrubbed(out, ",\"lastError\":", &u.last_error);
    put_enum(out, ",\"failed\":", &u.failed, push_failed);
    put_enum(out, ",\"startupUpdate\":", &u.startup_update, push_startup);
    put_enum(out, ",\"waiting\":", &u.waiting, push_waiting);
    if let Some(a) = &u.available { push_available(out, a); }
    if let Some(p) = &u.progress {
        lit(out, ",\"progress\":{\"received\":");
        uint_val(out, p.received);
        lit(out, ",\"total\":");
        uint_val(out, p.total);
        lit(out, "}");
    }
    if let Some(r) = &u.last_result { push_last_result(out, r); }
    lit(out, "}");
}

/// updateViewOf(update): the phone shape of the app update status.
pub fn update_view_of(u: &Update) -> String {
    let mut o = String::with_capacity(512 + 2 * u.current.build.len());
    push_update(&mut o, u);
    o
}

fn push_device(out: &mut String, d: &Device) {
    lit(out, "{\"id\":");
    text_val(out, &d.id);
    lit(out, ",\"name\":");
    text_val(out, &d.name);
    lit(out, ",\"kind\":");
    push_dkind(out, &d.kind);
    put(out, ",\"writtenAt\":", &d.written_at);
    put_bool(out, ",\"self\":", d.self_);
    put_bool(out, ",\"excluded\":", d.excluded);
    lit(out, "}");
}

// The sync view of settingsMetaOf (1742-1752), after its `"sync":` key.
fn push_sync(out: &mut String, s: &Sync) {
    lit(out, "{\"state\":");
    push_sstate(out, &s.state);
    lit(out, ",\"items\":{\"records\":");
    lit(out, if s.items.records { "true" } else { "false" });
    put_bool(out, ",\"attachments\":", s.items.attachments);
    put_bool(out, ",\"settings\":", s.items.settings);
    lit(out, "},\"pending\":");
    uint_val(out, s.pending);
    lit(out, ",\"missingBlobs\":");
    uint_val(out, s.missing_blobs);
    put_bool(out, ",\"running\":", s.running);
    lit(out, ",\"failures\":");
    uint_val(out, s.failures);
    lit(out, ",\"devices\":[");
    for (i, d) in s.devices.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_device(out, d);
    }
    lit(out, "],\"keyStorage\":");
    push_key_storage(out, &s.key_storage);
    put(out, ",\"folder\":", &s.folder);
    put(out, ",\"vaultId\":", &s.vault_id);
    put(out, ",\"deviceId\":", &s.device_id);
    put(out, ",\"deviceName\":", &s.device_name);
    put(out, ",\"lastPushAt\":", &s.last_push_at);
    put(out, ",\"lastPullAt\":", &s.last_pull_at);
    put_scrubbed(out, ",\"error\":", &s.error);
    if s.error.is_some() { put_i18n(out, ",\"errorI18n\":", &s.error_i18n, true); }
    if s.vault_too_new { lit(out, ",\"vaultTooNew\":true"); }
    lit(out, "}");
}

// `picked` of one login: name scrubbed when a string, removed / creditUse only when true.
fn login_picked(l: &Login) -> bool { l.name.is_some() || l.removed || l.credit_use }

fn push_login(out: &mut String, l: &Login) {
    lit(out, "{");
    let mut first = true;
    if let Some(t) = &l.name {
        lit(out, "\"name\":");
        scrubbed_val(out, t);
        first = false;
    }
    if l.removed {
        if !first { lit(out, ","); }
        lit(out, "\"removed\":true");
        first = false;
    }
    if l.credit_use {
        if !first { lit(out, ","); }
        lit(out, "\"creditUse\":true");
    }
    lit(out, "}");
}

// The engineLogins pick (1730-1740): the member is written only when some login picked something.
fn push_logins(out: &mut String, logins: &[Login]) {
    let mut first = true;
    for l in logins {
        if !login_picked(l) { continue; }
        lit(out, if first { "{" } else { "," });
        first = false;
        text_val(out, &l.engine);
        lit(out, ":");
        push_login(out, l);
    }
    lit(out, "}");
}

/// settingsMetaOf's three projections as one JSON object: `engineLogins` / `sync` / `update` present when Lair keeps them.
pub fn settings_meta_parts(m: &Meta) -> String {
    let mut o = String::with_capacity(512 + 64 * m.logins.len());
    lit(&mut o, "{");
    let mut first = true;
    if m.logins.iter().any(login_picked) {
        lit(&mut o, "\"engineLogins\":");
        push_logins(&mut o, &m.logins);
        first = false;
    }
    if let Some(s) = &m.sync {
        if !first { lit(&mut o, ","); }
        lit(&mut o, "\"sync\":");
        push_sync(&mut o, s);
        first = false;
    }
    if m.about_has_update {
        if let Some(u) = &m.update {
            if !first { lit(&mut o, ","); }
            lit(&mut o, "\"update\":");
            push_update(&mut o, u);
        }
    }
    lit(&mut o, "}");
    o
}
