// LMAP-BK / LMAP-AAW hand Rust: the engine failure classifiers of Lair dc75b4738 (src/backend/grok-acp.ts clip / lines /
// plainTitle / failureOf / causeOf / activityKind, src/backend/agy-engine.ts MODEL / NOT_SIGNED_IN / LOST_CONVERSATION /
// failureOf / causeOf / parseVersion / older / parseModels / agyModelsVerdict, src/backend/claude-cli.ts failureKind /
// failureCause). The result types are FailureKind and FailureCause (src/shared/turn-parts.ts), Activity and EngineModel.
// Written first; root.pruv has the same types and fns in the same order. The regexes are byte loops: /i without u folds
// ASCII only, \b \w \d are ASCII, `.` and `[^\n]` count UTF-16 units. trim() and \s are ASCII (KD-1).
#![allow(dead_code)]

const MAX_TEXT: usize = 1 << 30;
const SAFE_INT: u64 = 9007199254740991;

// ---------------------------------------------------------------- types
// FailureKind / FailureCause, in turn-parts.ts order
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FailureKind { UsageLimit, ContextWindow, RetryLater, Auth, Policy, Sandbox, Other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FailureCause { Overloaded, LocalInput }
// Activity's kind, in session-run.ts order, and its action
#[derive(Clone, Copy)]
pub enum ActivityKind { Note, Reasoning, Plan, Command, FileChange, Tool, WebSearch, Image, Agent, Notice }
#[derive(Clone, Copy)]
pub enum ToolAction { Read, Search, List }
pub struct Activity { pub kind: ActivityKind, pub action: Option<ToolAction> }
// clip's `{ value, truncated }`
pub struct Clip { pub value: String, pub truncated: bool }
// parseVersion's three numbers
pub struct Version { pub major: u64, pub minor: u64, pub patch: u64 }
pub struct EngineModel { pub id: String, pub label: String }
// agyModelsVerdict's union
pub enum ModelsVerdict { LoginRequired, Unknown, Ready(Vec<EngineModel>) }

// ---------------------------------------------------------------- byte classes and searches
pub fn is_space(b: u8) -> bool { b == 32 || (9..=13).contains(&b) }
pub fn is_word(b: u8) -> bool { b.is_ascii_alphanumeric() || b == b'_' }
pub fn is_digit(b: u8) -> bool { b.is_ascii_digit() }
fn lower(b: u8) -> u8 { if b.is_ascii_uppercase() { b + 32 } else { b } }

// byte b matches the lower-case pattern byte c, ASCII case-free
fn eq_ci(b: u8, c: u8) -> bool { b == c || (b.is_ascii_uppercase() && b + 32 == c) }

// the lower-case ASCII word w occurs at i, ASCII case-free
fn at_ci(t: &[u8], i: usize, w: &[u8]) -> bool {
    if i > t.len() || w.len() > t.len() - i { return false; }
    let mut k = 0;
    while k < w.len() && eq_ci(t[i + k], w[k]) { k += 1; }
    k == w.len()
}

// the word w occurs at i, case kept
fn at_eq(t: &[u8], i: usize, w: &[u8]) -> bool {
    if i > t.len() || w.len() > t.len() - i { return false; }
    let mut k = 0;
    while k < w.len() && t[i + k] == w[k] { k += 1; }
    k == w.len()
}

// /w/i.test(t)
fn has_ci(t: &[u8], w: &[u8]) -> bool {
    let mut i = 0;
    while i + w.len() <= t.len() {
        if at_ci(t, i, w) { return true; }
        i += 1;
    }
    false
}

// /\bw\b/i.test(t) for a word w that starts and ends with a word byte
fn word_ci(t: &[u8], w: &[u8]) -> bool {
    let mut i = 0;
    while i + w.len() <= t.len() {
        if (i == 0 || !is_word(t[i - 1])) && at_ci(t, i, w) && (i + w.len() == t.len() || !is_word(t[i + w.len()])) {
            return true;
        }
        i += 1;
    }
    false
}

// UTF-8 width and UTF-16 units of the char whose lead byte is b
fn width(b: u8) -> usize { if b < 0x80 { 1 } else if b < 0xE0 { 2 } else if b < 0xF0 { 3 } else { 4 } }
fn units(b: u8) -> usize { if b >= 0xF0 { 2 } else { 1 } }

// `.` (no s, no u) at i: one UTF-16 unit that is not \n \r U+2028 U+2029; an astral char is two units, so `.` takes its
// high half and the next literal cannot match the low half. Returns the width of the char it takes, None for none.
fn dot_at(t: &[u8], i: usize) -> Option<usize> {
    if i >= t.len() { return None; }
    let b = t[i];
    if b == 10 || b == 13 || b >= 0xF0 { return None; }
    if b == 0xE2 && i + 2 < t.len() && t[i + 1] == 0x80 && (t[i + 2] == 0xA8 || t[i + 2] == 0xA9) { return None; }
    Some(width(b))
}

// /a.?b/i.test(t)
fn gap_ci(t: &[u8], a: &[u8], b: &[u8]) -> bool {
    let mut i = 0;
    while i + a.len() <= t.len() {
        if at_ci(t, i, a) {
            let j = i + a.len();
            if at_ci(t, j, b) { return true; }
            match dot_at(t, j) {
                Some(w) => { if at_ci(t, j + w, b) { return true; } }
                None => {}
            }
        }
        i += 1;
    }
    false
}

// /unauthori[sz]ed/i.test(t)
fn unauthorized(t: &[u8]) -> bool {
    let mut i = 0;
    while i + 11 <= t.len() {
        if at_ci(t, i, b"unauthori") && (lower(t[i + 9]) == b's' || lower(t[i + 9]) == b'z') && at_ci(t, i + 10, b"ed") {
            return true;
        }
        i += 1;
    }
    false
}

// `out` or ` out` at i
fn out_after(t: &[u8], i: usize) -> bool {
    at_ci(t, i, b"out") || (i < t.len() && t[i] == 32 && at_ci(t, i + 1, b"out"))
}

// /timed? ?out/i.test(t)
fn timed_out(t: &[u8]) -> bool {
    let mut i = 0;
    while i + 7 <= t.len() {
        if at_ci(t, i, b"time") && (out_after(t, i + 4) || (lower(t[i + 4]) == b'd' && out_after(t, i + 5))) {
            return true;
        }
        i += 1;
    }
    false
}

// /\b5\d\d\b/.test(t) (bounded) or /5\d\d/ (not bounded)
fn code_5xx(t: &[u8], bounded: bool) -> bool {
    let mut i = 0;
    while i + 3 <= t.len() {
        if t[i] == b'5' && is_digit(t[i + 1]) && is_digit(t[i + 2])
            && (!bounded || ((i == 0 || !is_word(t[i - 1])) && (i + 3 == t.len() || !is_word(t[i + 3])))) {
            return true;
        }
        i += 1;
    }
    false
}

// /api error: 5\d\d/i.test(t)
fn api_5xx(t: &[u8]) -> bool {
    let mut i = 0;
    while i + 14 <= t.len() {
        if at_ci(t, i, b"api error: 5") && is_digit(t[i + 12]) && is_digit(t[i + 13]) { return true; }
        i += 1;
    }
    false
}

// ASCII trim bounds of t[start..end] (KD-1)
fn trim_lo(t: &[u8], start: usize, end: usize) -> usize {
    let mut i = start;
    while i < end && is_space(t[i]) { i += 1; }
    i
}
fn trim_hi(t: &[u8], lo: usize, end: usize) -> usize {
    let mut i = end;
    while i > lo && is_space(t[i - 1]) { i -= 1; }
    i
}

// ---------------------------------------------------------------- grok-acp.ts
// clip (l65): the byte cut of value.slice(0, limit), a pair across the cut dropped whole (KD-2)
fn clip_cut(value: &str, limit: usize) -> usize {
    let t = value.as_bytes();
    let (mut at, mut u) = (0usize, 0usize);
    while at < t.len() {
        let (w, n) = (width(t[at]), units(t[at]));
        if u + n > limit || at + w > t.len() { break; }
        u += n;
        at += w;
    }
    at
}

// value.length (UTF-16 units)
fn utf16_len(value: &str) -> usize {
    let mut n = 0usize;
    for &b in value.as_bytes() {
        if b >= 0xF0 { n += 2; } else if b < 0x80 || b >= 0xC0 { n += 1; }
    }
    n
}

pub fn clip(value: &str, limit: usize) -> Clip {
    if utf16_len(value) <= limit { return Clip { value: value.to_string(), truncated: false }; }
    let cut = clip_cut(value, limit);
    let mut out = String::with_capacity(cut + 3);
    out.push_str(&value[..cut]);
    out.push('…');
    Clip { value: out, truncated: true }
}

// lines (l71)
pub fn lines(value: &str) -> usize {
    let t = value.as_bytes();
    if t.is_empty() { return 0; }
    let mut n = 1usize;
    for &b in t { if b == b'\n' { n += 1; } }
    if t[t.len() - 1] == b'\n' { n -= 1; }
    n
}

// plainTitle (l74): where /\s+—\s+hook '[^']*' asks:.*$/s starts (leftmost), t.len() for no match
fn hook_cut(t: &[u8]) -> usize {
    let mut p = 1;
    while p + 3 <= t.len() {
        if t[p] == 0xE2 && t[p + 1] == 0x80 && t[p + 2] == 0x94 && is_space(t[p - 1]) {
            let mut k = p + 3;
            while k < t.len() && is_space(t[k]) { k += 1; }
            if k > p + 3 && at_eq(t, k, b"hook '") {
                let mut r = k + 6;
                while r < t.len() && t[r] != b'\'' { r += 1; }
                if at_eq(t, r, b"' asks:") {
                    let mut s = p - 1;
                    while s > 0 && is_space(t[s - 1]) { s -= 1; }
                    return s;
                }
            }
        }
        p += 1;
    }
    t.len()
}

// `value?.replace(..).trim() || undefined`
pub fn plain_title(value: &Option<String>) -> Option<String> {
    match value {
        None => None,
        Some(v) => {
            let t = v.as_bytes();
            let cut = hook_cut(t);
            let lo = trim_lo(t, 0, cut);
            let hi = trim_hi(t, lo, cut);
            if hi <= lo { return None; }
            Some(v[lo..hi].to_string())
        }
    }
}

// context (window|length)|too long|maximum context|token limit (grok and agy)
fn context_words(t: &[u8]) -> bool {
    has_ci(t, b"context window") || has_ci(t, b"context length") || has_ci(t, b"too long")
        || has_ci(t, b"maximum context") || has_ci(t, b"token limit")
}

// rate.?limit|usage limit|quota|credits|\b429\b|too many requests|limit reached (grok and agy)
fn usage_words(t: &[u8]) -> bool {
    gap_ci(t, b"rate", b"limit") || has_ci(t, b"usage limit") || has_ci(t, b"quota") || has_ci(t, b"credits")
        || word_ci(t, b"429") || has_ci(t, b"too many requests") || has_ci(t, b"limit reached")
}

// overloaded|capacity|temporar|try again|\b5\d\d\b|timed? ?out|unavailable (grok and agy)
fn retry_words(t: &[u8]) -> bool {
    has_ci(t, b"overloaded") || has_ci(t, b"capacity") || has_ci(t, b"temporar") || has_ci(t, b"try again")
        || code_5xx(t, true) || timed_out(t) || has_ci(t, b"unavailable")
}

// /overloaded|\b529\b|capacity/i
fn overloaded_words(t: &[u8]) -> bool {
    has_ci(t, b"overloaded") || word_ci(t, b"529") || has_ci(t, b"capacity")
}

// failureOf (l88)
pub fn grok_failure_of(reason: &str) -> FailureKind {
    let t = reason.as_bytes();
    if has_ci(t, b"not authenticated") || has_ci(t, b"not signed in") || unauthorized(t) || word_ci(t, b"401")
        || has_ci(t, b"login required") || has_ci(t, b"log in required") || has_ci(t, b"sign in") {
        return FailureKind::Auth;
    }
    if usage_words(t) { return FailureKind::UsageLimit; }
    if context_words(t) { return FailureKind::ContextWindow; }
    if retry_words(t) { return FailureKind::RetryLater; }
    FailureKind::Other
}

// causeOf (l96)
pub fn grok_cause_of(reason: &str) -> Option<FailureCause> {
    if grok_failure_of(reason) == FailureKind::RetryLater && overloaded_words(reason.as_bytes()) {
        Some(FailureCause::Overloaded)
    } else {
        None
    }
}

// t.startsWith(w)
fn starts(t: &str, w: &str) -> bool {
    let (t, w) = (t.as_bytes(), w.as_bytes());
    if w.len() > t.len() { return false; }
    let mut k = 0;
    while k < w.len() && t[k] == w[k] { k += 1; }
    k == w.len()
}

// name === w
fn is_text(value: &Option<String>, w: &str) -> bool {
    match value {
        None => false,
        Some(v) => v == w,
    }
}

// name.startsWith(w)
fn text_starts(value: &Option<String>, w: &str) -> bool {
    match value {
        None => false,
        Some(v) => starts(v, w),
    }
}

// activityKind (l124)
pub fn activity_kind(name: &Option<String>, acp_kind: &Option<String>, web: bool) -> Activity {
    if web { return Activity { kind: ActivityKind::WebSearch, action: None }; }
    if is_text(name, "run_terminal_command") || is_text(acp_kind, "execute") {
        return Activity { kind: ActivityKind::Command, action: None };
    }
    if is_text(name, "write") || is_text(name, "search_replace") || is_text(acp_kind, "edit") || is_text(acp_kind, "delete")
        || is_text(acp_kind, "move") {
        return Activity { kind: ActivityKind::FileChange, action: None };
    }
    if is_text(name, "read_file") || is_text(acp_kind, "read") {
        return Activity { kind: ActivityKind::Tool, action: Some(ToolAction::Read) };
    }
    if is_text(name, "grep") || is_text(acp_kind, "search") {
        return Activity { kind: ActivityKind::Tool, action: Some(ToolAction::Search) };
    }
    if is_text(name, "list_dir") { return Activity { kind: ActivityKind::Tool, action: Some(ToolAction::List) }; }
    if is_text(name, "spawn_subagent") { return Activity { kind: ActivityKind::Agent, action: None }; }
    if is_text(name, "todo_write") { return Activity { kind: ActivityKind::Plan, action: None }; }
    if text_starts(name, "image_") || is_text(name, "reference_to_video") {
        return Activity { kind: ActivityKind::Image, action: None };
    }
    if is_text(acp_kind, "think") { return Activity { kind: ActivityKind::Reasoning, action: None }; }
    Activity { kind: ActivityKind::Tool, action: None }
}

// ---------------------------------------------------------------- agy-engine.ts
// MODEL (l25): /^[a-z\d][a-z\d._:/[\]-]{0,127}$/i
pub fn model_ok(id: &str) -> bool {
    let t = id.as_bytes();
    if t.is_empty() || t.len() > 128 || !(is_word(t[0]) && t[0] != b'_') { return false; }
    let mut i = 1;
    while i < t.len() {
        let b = t[i];
        if !((is_word(b) && b != b'_') || b == b'.' || b == b'_' || b == b':' || b == b'/' || b == b'[' || b == b']' || b == b'-') {
            return false;
        }
        i += 1;
    }
    true
}

// NOT_SIGNED_IN (l27): /please (log|sign) in|not signed in|not authenticated/i
pub fn not_signed_in(t: &str) -> bool {
    let t = t.as_bytes();
    has_ci(t, b"please log in") || has_ci(t, b"please sign in") || has_ci(t, b"not signed in")
        || has_ci(t, b"not authenticated")
}

// the LOST_CONVERSATION keywords at i (`does not exist` only after `conversation`)
fn lost_word(t: &[u8], i: usize, after: bool) -> bool {
    at_ci(t, i, b"not found") || (after && at_ci(t, i, b"does not exist")) || at_ci(t, i, b"unknown")
        || at_ci(t, i, b"no such") || at_ci(t, i, b"invalid")
}

// from j, at most `max` UTF-16 units of [^\n], then `conversation` (want_conv) or a keyword
fn lost_within(t: &[u8], mut j: usize, max: usize, want_conv: bool) -> bool {
    let mut u = 0;
    while j <= t.len() {
        if want_conv {
            if at_ci(t, j, b"conversation") { return true; }
        } else if lost_word(t, j, true) {
            return true;
        }
        if j >= t.len() || t[j] == b'\n' { return false; }
        u += units(t[j]);
        if u > max { return false; }
        j += width(t[j]);
    }
    false
}

// the length of a keyword of the second alternative at i
fn keyword_len(t: &[u8], i: usize) -> Option<usize> {
    if at_ci(t, i, b"not found") { return Some(9); }
    if at_ci(t, i, b"no such") || at_ci(t, i, b"unknown") || at_ci(t, i, b"invalid") { return Some(7); }
    None
}

// LOST_CONVERSATION (l29): /conversation[^\n]{0,80}(not found|does not exist|unknown|no such|invalid)|
// (not found|no such|unknown|invalid)[^\n]{0,40}conversation/i
pub fn lost_conversation(t: &str) -> bool {
    let t = t.as_bytes();
    let mut i = 0;
    while i < t.len() {
        if at_ci(t, i, b"conversation") && lost_within(t, i + 12, 80, false) { return true; }
        match keyword_len(t, i) {
            Some(k) => { if lost_within(t, i + k, 40, true) { return true; } }
            None => {}
        }
        i += 1;
    }
    false
}

// failureOf (l34)
pub fn agy_failure_of(reason: &str) -> FailureKind {
    let t = reason.as_bytes();
    if not_signed_in(reason) || unauthorized(t) || word_ci(t, b"401") || has_ci(t, b"permission denied") {
        return FailureKind::Auth;
    }
    if usage_words(t) || gap_ci(t, b"resource", b"exhausted") { return FailureKind::UsageLimit; }
    if context_words(t) { return FailureKind::ContextWindow; }
    if retry_words(t) || has_ci(t, b"network") || has_ci(t, b"econn") || has_ci(t, b"enotfound") {
        return FailureKind::RetryLater;
    }
    FailureKind::Other
}

// causeOf (l41)
pub fn agy_cause_of(reason: &str) -> Option<FailureCause> {
    if agy_failure_of(reason) == FailureKind::RetryLater && overloaded_words(reason.as_bytes()) {
        Some(FailureCause::Overloaded)
    } else {
        None
    }
}

fn digits_end(t: &[u8], i: usize) -> usize {
    let mut j = i;
    while j < t.len() && is_digit(t[j]) { j += 1; }
    j
}

fn digits_value(t: &[u8], a: usize, b: usize) -> u64 {
    let mut v = 0u64;
    for &d in &t[a..b] {
        v = v * 10 + (d - b'0') as u64;
        if v > SAFE_INT { return SAFE_INT; }
    }
    v
}

// parseVersion (l55): the first /(\d+)\.(\d+)\.(\d+)/ match; a part above 2^53 - 1 saturates there (KD-3)
pub fn parse_version(output: &str) -> Option<Version> {
    let t = output.as_bytes();
    let mut i = 0;
    while i < t.len() {
        if is_digit(t[i]) && (i == 0 || !is_digit(t[i - 1])) {
            let a = digits_end(t, i);
            if a < t.len() && t[a] == b'.' {
                let b = digits_end(t, a + 1);
                if b > a + 1 && b < t.len() && t[b] == b'.' {
                    let c = digits_end(t, b + 1);
                    if c > b + 1 {
                        return Some(Version { major: digits_value(t, i, a), minor: digits_value(t, a + 1, b),
                                              patch: digits_value(t, b + 1, c) });
                    }
                }
            }
        }
        i += 1;
    }
    None
}

// older (l59)
pub fn older(version: &[u64], minimum: &[u64]) -> bool {
    let mut index = 0;
    while index < minimum.len() {
        let v = if index < version.len() { version[index] } else { 0 };
        if v != minimum[index] { return v < minimum[index]; }
        index += 1;
    }
    false
}

// parseModels (l66): the first of equal ids wins (Vec + linear find, LMAPBB-G1)
fn listed(models: &[EngineModel], id: &str) -> bool {
    let mut i = 0;
    while i < models.len() {
        if models[i].id == id { return true; }
        i += 1;
    }
    false
}

pub fn parse_models(output: &str) -> Vec<EngineModel> {
    let t = output.as_bytes();
    let mut models: Vec<EngineModel> = Vec::new();
    let mut a = 0;
    while a <= t.len() {
        let mut e = a;
        while e < t.len() && t[e] != b'\n' { e += 1; }
        let mut b = e;
        if b > a && t[b - 1] == b'\r' { b -= 1; }
        let mut tab = a;
        while tab < b && t[tab] != b'\t' { tab += 1; }
        let lo = trim_lo(t, a, tab);
        let hi = trim_hi(t, lo, tab);
        let id = &output[lo..hi];
        if model_ok(id) && !listed(&models, id) {
            let (mut nlo, mut nhi) = (b, b);
            if tab < b {
                nlo = trim_lo(t, tab + 1, b);
                nhi = trim_hi(t, nlo, b);
            }
            let label = if nhi > nlo { output[nlo..nhi].to_string() } else { id.to_string() };
            models.push(EngineModel { id: id.to_string(), label });
        }
        a = e + 1;
    }
    models
}

// agyModelsVerdict (l78): `${stdout}\n${stderr}` holds NOT_SIGNED_IN iff one part does (no word holds \n)
pub fn agy_models_verdict(code: Option<i64>, stdout: &str, stderr: &str) -> ModelsVerdict {
    if not_signed_in(stdout) || not_signed_in(stderr) { return ModelsVerdict::LoginRequired; }
    match code {
        None => ModelsVerdict::Unknown,
        Some(c) => {
            if c != 0 { return ModelsVerdict::Unknown; }
            let models = parse_models(stdout);
            if models.is_empty() { return ModelsVerdict::Unknown; }
            ModelsVerdict::Ready(models)
        }
    }
}

// ---------------------------------------------------------------- claude-cli.ts
// /hit your (?:\w+ )?limit/i.test(t)
fn hit_your_limit(t: &[u8]) -> bool {
    let mut i = 0;
    while i + 14 <= t.len() {
        if at_ci(t, i, b"hit your ") {
            let j = i + 9;
            if at_ci(t, j, b"limit") { return true; }
            let mut k = j;
            while k < t.len() && is_word(t[k]) { k += 1; }
            if k > j && k < t.len() && t[k] == b' ' && at_ci(t, k + 1, b"limit") { return true; }
        }
        i += 1;
    }
    false
}

// failureKind (l194)
pub fn claude_failure_kind(kind: &Option<String>, message: &str, limited: bool) -> FailureKind {
    let t = message.as_bytes();
    if limited || is_text(kind, "rate_limit") || is_text(kind, "billing_error") { return FailureKind::UsageLimit; }
    if is_text(kind, "authentication_failed") { return FailureKind::Auth; }
    if is_text(kind, "server_error") || is_text(kind, "overloaded") { return FailureKind::RetryLater; }
    if has_ci(t, b"prompt is too long") || has_ci(t, b"context window") || has_ci(t, b"context length")
        || has_ci(t, b"too many tokens") {
        return FailureKind::ContextWindow;
    }
    if has_ci(t, b"usage limit") || hit_your_limit(t) || has_ci(t, b"limit reached") || has_ci(t, b"out of extra usage")
        || has_ci(t, b"out of credits") {
        return FailureKind::UsageLimit;
    }
    if has_ci(t, b"not logged in") || has_ci(t, b"please run /login") || has_ci(t, b"invalid api key")
        || has_ci(t, b"authentication") || has_ci(t, b"oauth token") || has_ci(t, b"api error: 401")
        || has_ci(t, b"401 unauthorized") {
        return FailureKind::Auth;
    }
    if has_ci(t, b"overloaded") || api_5xx(t) || has_ci(t, b"internal server error") || has_ci(t, b"connection error")
        || timed_out(t) {
        return FailureKind::RetryLater;
    }
    FailureKind::Other
}

// failureCause (l206)
pub fn claude_failure_cause(kind: &Option<String>, message: &str) -> Option<FailureCause> {
    let t = message.as_bytes();
    if is_text(kind, "overloaded") || has_ci(t, b"overloaded") || word_ci(t, b"529") {
        Some(FailureCause::Overloaded)
    } else {
        None
    }
}
