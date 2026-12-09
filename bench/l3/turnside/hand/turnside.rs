//! LMAP-WV hand Rust: Lair dc75b4738 src/remote/phone-shapes.ts settingsProposalItemOf (564-579), settingsProposalOf (581-585),
//! draftOf (596-598), rewindOf (969-977), delegationFileOf (1014-1019), turnContextOf (1021-1026), put (44-46) and scrub (1185-1213).
//! Same types, fns and loops as root.pruv. The JSON shapers write the `JSON.stringify` text of the Lair `Json` object in one pass into one
//! `String` (keys in insertion order); `rewind_of` answers a verdict enum the host writes, `turn_context_of` a typed record.
//! Copied read-only from bench/l3/updview (LMAP-WP, itself from delegview / phonetext): `space_at`, `space_before`, the `scrub` byte
//! scan and its private fns, the writer (`hex_digit`, `push_escaped`, `lit`, `text_val`, `uint_val`, `put`, `scrubbed_val`, `put_bool`).

/// SettingValue = string | boolean.
pub enum SVal { Text(String), Flag(bool) }
#[derive(Clone, Copy, PartialEq)]
pub enum Apply { Request, Open }
pub enum Risk { Normal, Caution }
pub enum IState { Pending, Applied, Failed, Declined, Reverted, Stale }
pub enum Needs { RecoveryOrder }
pub enum Problem { Changed, Rejected, Mismatch, Target, Unavailable }
/// The settings catalog entry the host looked up (None for an unknown id).
pub struct Def { pub apply: Apply, pub page: String, pub row: Option<String> }
pub struct Target { pub session_id: Option<String>, pub project_id: Option<String> }
pub struct Item {
    pub id: String, pub def: Option<Def>, pub target: Option<Target>, pub from: Option<SVal>, pub to: Option<SVal>, pub risk: Risk, pub reason: String,
    pub state: IState, pub actual: Option<SVal>, pub needs: Option<Needs>, pub problem: Option<Problem>, pub detail: Option<String>, pub at: Option<String>,
}
pub struct Proposal {
    pub id: String, pub turn_id: String, pub created_at: String, pub items: Vec<Item>, pub note: Option<String>, pub topic: Option<String>,
    pub reverted_at: Option<String>,
}
pub struct DraftIn { pub text: String, pub revision: usize }
pub enum BKind { Added, Deleted, Modified }
pub struct BaseFile { pub path: String, pub kind: BKind, pub before: String, pub after: String, pub viewable: bool, pub reason: Option<String> }
pub enum Lang { Ko, En }
pub struct RunAs { pub person_id: String, pub name: String }
pub struct Sess { pub project_path: String, pub worktree_id: Option<String>, pub instruction_en: bool, pub settings_assistant: bool, pub run_as: Option<RunAs> }
pub struct ApprovalSession { pub settings_assistant: bool, pub run_as: Option<RunAs> }
pub struct TurnContext { pub project_path: String, pub worktree_id: Option<String>, pub language: Lang, pub approval: ApprovalSession }
pub enum EMode { Execute, Other }
pub enum Why { NoBefore, Moved }
pub enum Rewind { Skip, Available, Unavailable, UnavailableWhy(Why) }
pub struct Slot { pub before: Option<String>, pub kept_entries: usize, pub before_missing: Option<String>, pub dir: String, pub worktree_id: Option<String> }
pub struct RewindIn {
    pub copied: bool, pub imported: bool, pub mode: Option<EMode>, pub has_execution: bool, pub checkpoint: Option<Slot>, pub ctx: Option<TurnContext>,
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

// A SettingValue: a JSON string or a boolean.
fn put_sval(out: &mut String, key: &str, v: &Option<SVal>) {
    match v {
        Some(SVal::Text(t)) => { lit(out, key); text_val(out, t); }
        Some(SVal::Flag(b)) => put_bool(out, key, *b),
        None => {}
    }
}

fn push_item(out: &mut String, it: &Item) {
    lit(out, "{\"id\":");
    text_val(out, &it.id);
    lit(out, ",\"risk\":");
    name_val(out, match it.risk { Risk::Normal => "normal", Risk::Caution => "caution" });
    lit(out, ",\"reason\":");
    text_val(out, &it.reason);
    lit(out, ",\"state\":");
    name_val(out, match it.state {
        IState::Pending => "pending", IState::Applied => "applied", IState::Failed => "failed", IState::Declined => "declined",
        IState::Reverted => "reverted", IState::Stale => "stale",
    });
    lit(out, ",\"apply\":");
    match &it.def {
        Some(d) => name_val(out, match d.apply { Apply::Request => "request", Apply::Open => "open" }),
        None => name_val(out, "open"),
    }
    if let Some(d) = &it.def {
        if d.apply == Apply::Open {
            lit(out, ",\"open\":{\"page\":");
            text_val(out, &d.page);
            if let Some(r) = &d.row {
                if !r.is_empty() {
                    lit(out, ",\"row\":");
                    text_val(out, r);
                }
            }
            lit(out, "}");
        }
    }
    if let Some(t) = &it.target {
        lit(out, ",\"target\":{");
        let mut first = true;
        if let Some(s) = &t.session_id {
            lit(out, "\"sessionId\":");
            text_val(out, s);
            first = false;
        }
        if let Some(p) = &t.project_id {
            if !first { lit(out, ","); }
            lit(out, "\"projectId\":");
            text_val(out, p);
        }
        lit(out, "}");
    }
    put_sval(out, ",\"from\":", &it.from);
    put_sval(out, ",\"to\":", &it.to);
    put_sval(out, ",\"actual\":", &it.actual);
    if let Some(Needs::RecoveryOrder) = &it.needs { lit(out, ",\"needs\":\"recovery-order\""); }
    if let Some(p) = &it.problem {
        lit(out, ",\"problem\":");
        name_val(out, match p {
            Problem::Changed => "changed", Problem::Rejected => "rejected", Problem::Mismatch => "mismatch", Problem::Target => "target",
            Problem::Unavailable => "unavailable",
        });
    }
    put(out, ",\"at\":", &it.at);
    if let Some(d) = &it.detail {
        if !d.is_empty() {
            lit(out, ",\"detail\":");
            scrubbed_val(out, d);
        }
    }
    lit(out, "}");
}

fn push_items(out: &mut String, items: &[Item]) {
    lit(out, "[");
    for (i, it) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_item(out, it);
    }
    lit(out, "]");
}

pub fn settings_proposal_of(p: &Proposal) -> String {
    let mut o = String::with_capacity(256 + 512 * p.items.len());
    lit(&mut o, "{\"id\":");
    text_val(&mut o, &p.id);
    lit(&mut o, ",\"turnId\":");
    text_val(&mut o, &p.turn_id);
    lit(&mut o, ",\"createdAt\":");
    text_val(&mut o, &p.created_at);
    lit(&mut o, ",\"items\":");
    push_items(&mut o, &p.items);
    put(&mut o, ",\"note\":", &p.note);
    put(&mut o, ",\"topic\":", &p.topic);
    put(&mut o, ",\"revertedAt\":", &p.reverted_at);
    lit(&mut o, "}");
    o
}

pub fn draft_of(d: &Option<DraftIn>) -> String {
    let mut o = String::with_capacity(64);
    lit(&mut o, "{\"text\":");
    match d {
        Some(x) => {
            text_val(&mut o, &x.text);
            lit(&mut o, ",\"revision\":");
            uint_val(&mut o, x.revision);
        }
        None => lit(&mut o, "\"\",\"revision\":0"),
    }
    lit(&mut o, "}");
    o
}

pub fn turn_context_of(s: &Option<Sess>) -> Option<TurnContext> {
    let x = s.as_ref()?;
    Some(TurnContext {
        project_path: x.project_path.clone(),
        worktree_id: match &x.worktree_id { Some(w) if !w.is_empty() => Some(w.clone()), _ => None },
        language: if x.instruction_en { Lang::En } else { Lang::Ko },
        approval: ApprovalSession {
            settings_assistant: x.settings_assistant,
            run_as: x.run_as.as_ref().map(|r| RunAs { person_id: r.person_id.clone(), name: r.name.clone() }),
        },
    })
}

// A missing worktree id and "" are the same (`?? ''`).
// The context side is never "" (turn_context_of drops it).
fn wt_eq(a: &Option<String>, b: &Option<String>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x == y,
        (Some(x), None) => x.is_empty(),
        (None, Some(_)) => false,
        (None, None) => true,
    }
}

pub fn rewind_of(t: &RewindIn) -> Rewind {
    let Some(ctx) = &t.ctx else { return Rewind::Skip };
    if t.copied || t.imported { return Rewind::Skip; }
    let Some(slot) = &t.checkpoint else { return Rewind::Unavailable };
    if matches!(t.mode, Some(EMode::Other)) || !t.has_execution { return Rewind::Unavailable; }
    let no_before = match &slot.before { None => true, Some(b) => b.is_empty() };
    if no_before && slot.kept_entries == 0 {
        return match &slot.before_missing {
            Some(m) if !m.is_empty() => Rewind::UnavailableWhy(Why::NoBefore),
            _ => Rewind::Unavailable,
        };
    }
    if slot.dir != ctx.project_path || !wt_eq(&slot.worktree_id, &ctx.worktree_id) { return Rewind::UnavailableWhy(Why::Moved); }
    Rewind::Available
}

pub fn delegation_file_of(f: &BaseFile) -> String {
    let mut o = String::with_capacity(128 + f.path.len() + f.before.len() + f.after.len());
    lit(&mut o, "{\"path\":");
    text_val(&mut o, &f.path);
    lit(&mut o, ",\"kind\":");
    name_val(&mut o, match f.kind { BKind::Added => "added", BKind::Deleted => "deleted", BKind::Modified => "modified" });
    lit(&mut o, ",\"before\":");
    text_val(&mut o, &f.before);
    lit(&mut o, ",\"after\":");
    text_val(&mut o, &f.after);
    put_bool(&mut o, ",\"viewable\":", f.viewable);
    put(&mut o, ",\"reason\":", &f.reason);
    lit(&mut o, "}");
    o
}
