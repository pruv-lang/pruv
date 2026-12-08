// LMAP-UL hand Rust: Lair src/backend/codex-home.ts (e462eb0f9) pure parts. Same functions, same order, same loops as
// root.pruv. Bytes are u8, positions usize.

// ---------------------------------------------------------------- copied helpers
fn is_hex_lower(c: u8) -> bool { (c >= 48 && c <= 57) || (c >= 97 && c <= 102) }

// /^acc_[a-f\d]{16}$/.test(value)
fn valid_account_id(v: &str) -> bool {
    let b = v.as_bytes();
    if b.len() != 20 { return false; }
    if b[0] != 97 || b[1] != 99 || b[2] != 99 || b[3] != 95 { return false; }
    let mut k = 4;
    while k < 20 {
        if !is_hex_lower(b[k]) { return false; }
        k += 1;
    }
    true
}

fn is_upper(b: u8) -> bool { b >= 65 && b <= 90 }

fn lower(b: u8) -> u8 { if is_upper(b) { b + 32 } else { b } }

fn lower_is(a: u8, b: u8) -> bool { (is_upper(a) && b == a + 32) || (!is_upper(a) && b == a) }

// lit (lower case) at t[i..] under the ASCII lower case of t
fn eq_ci(t: &[u8], i: usize, lit: &[u8]) -> bool {
    let m = lit.len();
    if i + m > t.len() { return false; }
    let mut k = 0;
    while k < m {
        if lower(t[i + k]) != lit[k] { return false; }
        k += 1;
    }
    true
}

fn eq_at(t: &[u8], i: usize, lit: &[u8]) -> bool {
    let m = lit.len();
    if i + m > t.len() { return false; }
    let mut k = 0;
    while k < m {
        if t[i + k] != lit[k] { return false; }
        k += 1;
    }
    true
}

// a line terminator the regex `.` does not match (\n, \r, U+2028, U+2029) in t[from..]
fn line_end_in(t: &[u8], from: usize) -> bool {
    let n = t.len();
    let mut k = from;
    while k < n {
        let c = t[k];
        if c == 10 || c == 13 { return true; }
        if c == 226 && k + 2 < n && t[k + 1] == 128 && (t[k + 2] == 168 || t[k + 2] == 169) { return true; }
        k += 1;
    }
    false
}

// byte length of the JS white space / line terminator char starting at k, 0 if none
fn space_at(t: &[u8], k: usize) -> usize {
    let c = t[k];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if c == 0xC2 && k + 1 < t.len() && t[k + 1] == 0xA0 { return 2; }
    if k + 2 < t.len() {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 0xE1 && d == 0x9A && e == 0x80)
            || (c == 0xE2 && d == 0x80 && ((0x80..=0x8A).contains(&e) || e == 0xA8 || e == 0xA9 || e == 0xAF))
            || (c == 0xE2 && d == 0x81 && e == 0x9F)
            || (c == 0xE3 && d == 0x80 && e == 0x80)
            || (c == 0xEF && d == 0xBB && e == 0xBF)
        {
            return 3;
        }
    }
    0
}

// UTF-16 units of the char whose UTF-8 lead byte is b
fn lead_units(b: u8) -> usize { if b >= 0xF0 { 2 } else { 1 } }

fn is_cont(b: u8) -> bool { b >= 0x80 && b < 0xC0 }

// end of the longest char prefix of t within `max` UTF-16 units (`slice(0, max)`, a split pair dropped: KD-2)
fn head_end(t: &[u8], end: usize, max: usize) -> usize {
    let mut i = 0;
    let mut u = 0;
    while i < end {
        let w = lead_units(t[i]);
        if u + w > max { break; }
        u += w;
        i += 1;
        while i < end && is_cont(t[i]) { i += 1; }
    }
    i
}

// UTF-16 units of t[..n] (n on a char boundary)
fn units_of(t: &[u8], n: usize) -> usize {
    let mut u = 0;
    let mut i = 0;
    while i < n {
        if !is_cont(t[i]) { u += lead_units(t[i]); }
        i += 1;
    }
    u
}

// `x.trim()` is empty
fn is_blank(t: &str) -> bool {
    let b = t.as_bytes();
    let mut k = 0;
    while k < b.len() {
        let w = space_at(b, k);
        if w == 0 { return false; }
        k += w;
    }
    true
}

// `!value` for a string | undefined: undefined and '' are falsy
fn truthy(e: Option<&str>) -> bool { matches!(e, Some(s) if !s.is_empty()) }

// join(a, b): one '/' between, none when a is empty or ends in '/' (POSIX; KD-3)
fn join_dir(a: &str, b: &str) -> String {
    let mut out = String::with_capacity(a.len() + b.len() + 1);
    out.push_str(a);
    if !a.is_empty() && !a.ends_with('/') { out.push('/'); }
    out.push_str(b);
    out
}

// ---------------------------------------------------------------- types
pub enum FolderErr { InvalidId, Mismatch }
pub struct AuthShape { pub parsed: bool, pub root_object: bool, pub tokens_object: bool, pub refresh_is_string: bool, pub id_token: Option<String> }
pub struct CloseResult { pub child_done: bool, pub tree_gone: bool, pub not_started: bool, pub has_i18n: bool, pub cleanup_error: Option<String> }
pub enum WireKind { StartFailed, CleanupFailed, Unknown, Given }
pub struct WireOut { pub kind: WireKind, pub reason: String, pub reason_en: String }
pub struct EnvVar { pub name: String, pub value: String }
#[derive(Clone, Copy, PartialEq)]
pub enum HintKind { Unverifiable, Leftover }
pub struct Failure { pub account: String, pub message: String, pub has_reason: bool, pub hint: Option<HintKind>, pub pid: i64 }
pub struct HintOut { pub kind: HintKind, pub pid: i64 }
pub enum BlockedKind { NoFailure, Unknown, Failed }
pub enum PartKind { Reason, Unknown, Unverifiable, Leftover }
pub struct Part { pub kind: PartKind, pub index: usize, pub pid: i64 }
pub enum Note { Skip, DefaultMessage, Given }

// ---------------------------------------------------------------- env, folders, auth file
// CODEX_ACCOUNT_STRIPPED_ENV compared with the key's ASCII lower case (STRIPPED_KEYS, KD-1)
fn stripped(name: &str) -> bool {
    let n = name.as_bytes();
    let l = n.len();
    (l == 13 && eq_ci(n, 0, b"codex_api_key")) || (l == 18 && eq_ci(n, 0, b"codex_access_token"))
        || (l == 25 && eq_ci(n, 0, b"openai_federation_rule_id")) || (l == 26 && eq_ci(n, 0, b"openai_identity_token_file"))
        || (l == 32 && eq_ci(n, 0, b"openai_workload_identity_context")) || (l == 14 && eq_ci(n, 0, b"openai_api_key"))
        || (l == 10 && eq_ci(n, 0, b"codex_home"))
}

// /^LAIR_(SESSION_ID|PARENT_SESSION_ID|DELEG_.*)$/ or /^CODEX_(THREAD_ID|SESSION_ID)$/
fn session_marker(name: &str) -> bool {
    name == "LAIR_SESSION_ID" || name == "LAIR_PARENT_SESSION_ID" || (eq_at(name.as_bytes(), 0, b"LAIR_DELEG_") && !line_end_in(name.as_bytes(), 11))
        || name == "CODEX_THREAD_ID" || name == "CODEX_SESSION_ID"
}

fn kept_var(e: &EnvVar) -> bool { !session_marker(&e.name) && !stripped(&e.name) }

fn own(s: &str) -> String { s.to_string() }

pub fn account_env(env: &[EnvVar], home: &str) -> Vec<EnvVar> {
    let mut out: Vec<EnvVar> = Vec::with_capacity(env.len() + 1);
    let mut i = 0;
    while i < env.len() {
        if kept_var(&env[i]) {
            out.push(EnvVar { name: own(&env[i].name), value: own(&env[i].value) });
        }
        i += 1;
    }
    out.push(EnvVar { name: own("CODEX_HOME"), value: own(home) });
    out
}

pub fn auth_path(home: &str) -> String { join_dir(home, "auth.json") }

// home == join(data_dir, "engine-homes", "codex", id), the KD-3 concat: compared in place, nothing is built
fn is_folder(home: &str, data_dir: &str, id: &str) -> bool {
    let (h, d) = (home.as_bytes(), data_dir.as_bytes());
    let p = if !d.is_empty() && d[d.len() - 1] != b'/' { d.len() + 1 } else { d.len() };
    if h.len() != p + 19 + id.len() { return false; }
    if !home.is_char_boundary(d.len()) || &h[..d.len()] != d { return false; }
    if p > d.len() && h[d.len()] != b'/' { return false; }
    &h[p..p + 19] == b"engine-homes/codex/" && home.is_char_boundary(p + 19) && &h[p + 19..] == id.as_bytes()
}

// the check of codexAccountFolder; the folder itself is the given home when this is None
pub fn folder_problem(data_dir: &str, id: &str, home: &str) -> Option<FolderErr> {
    if !valid_account_id(id) { return Some(FolderErr::InvalidId); }
    if !is_folder(home, data_dir, id) { return Some(FolderErr::Mismatch); }
    None
}

// split('.') has three parts and none is empty
pub fn is_jwt_three_parts(v: &str) -> bool {
    let b = v.as_bytes();
    let mut first = 0;
    while first < b.len() && b[first] != b'.' { first += 1; }
    if first == 0 || first == b.len() { return false; }
    let mut second = first + 1;
    while second < b.len() && b[second] != b'.' { second += 1; }
    if second == first + 1 || second + 1 >= b.len() { return false; }
    let mut k = second + 1;
    while k < b.len() {
        if b[k] == b'.' { return false; }
        k += 1;
    }
    true
}

pub fn auth_damaged(a: &AuthShape) -> bool {
    if !a.parsed || !a.root_object || !a.tokens_object || !a.refresh_is_string { return true; }
    match &a.id_token {
        Some(t) => !is_jwt_three_parts(t),
        None => true,
    }
}

// mtimeMs + 1500 >= startedAtMs, mtimeMs floored by the host (startedAtMs is an integer, Date.now())
pub fn auth_fresh(ready: bool, mtime_ms: i64, started_ms: i64) -> bool {
    ready && mtime_ms + 1500 >= started_ms
}

// ---------------------------------------------------------------- close results and wire text
pub fn close_success(r: &CloseResult) -> bool {
    r.child_done && r.tree_gone && !truthy(r.cleanup_error.as_deref())
}

// the first 500 UTF-16 units of t
fn cap_reason(t: &str) -> String { t[..head_end(t.as_bytes(), t.len(), 500)].to_string() }

pub fn cleanup_result_wire(r: &CloseResult, i18n_ko: &str, i18n_en: &str) -> WireOut {
    if r.not_started {
        if r.has_i18n { return WireOut { kind: WireKind::Given, reason: String::new(), reason_en: String::new() }; }
        let reason = cap_reason(r.cleanup_error.as_deref().unwrap_or(""));
        return WireOut { kind: WireKind::StartFailed, reason_en: reason.clone(), reason };
    }
    if r.has_i18n {
        return WireOut { kind: WireKind::CleanupFailed, reason: cap_reason(i18n_ko), reason_en: cap_reason(i18n_en) };
    }
    match r.cleanup_error.as_deref() {
        Some(e) if !e.is_empty() => WireOut { kind: WireKind::CleanupFailed, reason: cap_reason(e), reason_en: cap_reason(e) },
        _ => WireOut { kind: WireKind::Unknown, reason: String::new(), reason_en: String::new() },
    }
}

// cleanupFailedWire: parts.join(' ').slice(0, 500), cut while joining (a split pair dropped: KD-2)
pub fn failed_reason(parts: &[String]) -> String {
    let mut out = String::new();
    let mut u = 0;
    let mut i = 0;
    while i < parts.len() {
        let p = parts[i].as_bytes();
        if i > 0 {
            if u + 1 > 500 || out.len() + 1 > 4096 { break; }
            out.push(' ');
            u += 1;
        }
        let e = head_end(p, p.len(), 500 - u);
        if out.len() + e > 4096 { break; }
        let w = units_of(p, e);
        if w > 500 - u { break; }
        out.push_str(&parts[i][..e]);
        u += w;
        if e < p.len() { break; }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------- cleanup failures (rows in insertion order)
fn same_account(f: &Failure, account: &str) -> bool { f.account == account }

// the hint row of one failure, a leftover hint keeps its pid
fn hint_of(f: &Failure) -> Option<HintOut> {
    match f.hint {
        Some(k) => {
            if k == HintKind::Leftover { return Some(HintOut { kind: HintKind::Leftover, pid: f.pid }); }
            Some(HintOut { kind: HintKind::Unverifiable, pid: 0 })
        }
        None => None,
    }
}

fn hint_seen(out: &[HintOut], h: &HintOut) -> bool {
    let mut j = 0;
    while j < out.len() {
        if out[j].kind == h.kind && out[j].pid == h.pid { return true; }
        j += 1;
    }
    false
}

// no reason and no hint: the failure uses the default sentence
fn plain(f: &Failure) -> bool { !f.has_reason && f.hint.is_none() }

pub fn cleanup_failed(fails: &[Failure], account: &str) -> bool {
    let mut i = 0;
    while i < fails.len() {
        if same_account(&fails[i], account) { return true; }
        i += 1;
    }
    false
}

pub fn blocked_messages(fails: &[Failure], account: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < fails.len() {
        if same_account(&fails[i], account) { out.push(own(&fails[i].message)); }
        i += 1;
    }
    out
}

// cleanupHints: one per key ('unverifiable' / 'pid:N'), first seen order
pub fn blocked_hints(fails: &[Failure], account: &str) -> Vec<HintOut> {
    let mut out: Vec<HintOut> = Vec::new();
    let mut i = 0;
    while i < fails.len() {
        if same_account(&fails[i], account) {
            if let Some(h) = hint_of(&fails[i]) {
                if !hint_seen(&out, &h) { out.push(HintOut { kind: h.kind, pid: h.pid }); }
            }
        }
        i += 1;
    }
    out
}

pub fn blocked_kind(fails: &[Failure], account: &str) -> BlockedKind {
    let mut any = false;
    let mut all_plain = true;
    let mut i = 0;
    while i < fails.len() {
        if same_account(&fails[i], account) {
            any = true;
            if !plain(&fails[i]) { all_plain = false; }
        }
        i += 1;
    }
    if !any { return BlockedKind::NoFailure; }
    if all_plain { return BlockedKind::Unknown; }
    BlockedKind::Failed
}

pub fn blocked_parts(fails: &[Failure], account: &str) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    let mut i = 0;
    while i < fails.len() {
        if same_account(&fails[i], account) {
            let mut kind = PartKind::Unknown;
            if fails[i].has_reason { kind = PartKind::Reason; }
            out.push(Part { kind, index: i, pid: 0 });
        }
        i += 1;
    }
    let hints = blocked_hints(fails, account);
    let mut h = 0;
    while h < hints.len() {
        let mut kind = PartKind::Unverifiable;
        if hints[h].kind == HintKind::Leftover { kind = PartKind::Leftover; }
        out.push(Part { kind, index: 0, pid: hints[h].pid });
        h += 1;
    }
    out
}

// settleWork: whether a failure row is stored, and whether its message / reason come from the given error
pub fn note_failure(child_done: bool, tree_gone: bool, cleanup_error: Option<&str>) -> Note {
    if child_done && tree_gone && !truthy(cleanup_error) { return Note::Skip; }
    match cleanup_error {
        Some(e) if !is_blank(e) => Note::Given,
        _ => Note::DefaultMessage,
    }
}
