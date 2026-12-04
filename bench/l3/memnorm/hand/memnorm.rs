// LMAP-EJ hand Rust (written first; the Pruv port in ../root.pruv copies this shape). Lair 654d6c67
// src/backend/common-memory-store.ts, the decision half:
//   ID_TEXT (29), VERSION (30), SCOPES (31)         -> id_text_ok, version_ok, scope_code
//   normalizeTurnMemory (430)                       -> turn_memory_code, memory_item_ok, pick_items
//   normalizeMemoryCandidates (446)                 -> pick_candidates, key_ok, candidate_code, sensitive_ok
//   normalizeTurnMemoryFields (474)                 -> memory_fields_code
//   overLimit (164), toDecision (63), undoCandidate (409), noteCandidateExpiry (110)
//                                                   -> over_limit_code, decision_code, undo_code, expiry_slot, iso_less
// normalizeMemoryText (shared/common-memory.ts) is copied unchanged from bench/l3/memtext. The host walks the `unknown`
// records: a field that is not a string is passed as "", a number field as i64 + an ok flag (typeof number and
// Number.isSafeInteger), parseExpiry as an expiry code (0 absent, 1 parsed, 2 present but unreadable).
#![allow(dead_code)]
use std::collections::HashSet;

pub fn item_limit() -> i64 { 500 }
pub fn scope_limit() -> i64 { 2000 }
pub fn items_cap() -> i64 { 4000 }
pub fn candidates_cap() -> i64 { 3 }

// ------------------------------------------------------------------ copied from bench/l3/memtext (normalizeMemoryText)
/// ASCII whitespace of JS `\s` and `String.prototype.trim`: TAB LF VT FF CR SPACE.
pub fn is_ws(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

/// First index in a..b whose byte is not whitespace (b if none).
fn trim_start(s: &[u8], a: usize, b: usize) -> usize {
    let mut i = a;
    while i < b && is_ws(s[i]) {
        i += 1;
    }
    i
}

/// End of s[a..b] without trailing whitespace (a if all whitespace).
fn trim_end(s: &[u8], a: usize, b: usize) -> usize {
    let mut j = b;
    while j > a && is_ws(s[j - 1]) {
        j -= 1;
    }
    j
}

/// Width of the whitespace char at i (1 for ASCII, 3 for U+2028 / U+2029), 0 if not whitespace.
fn ws_width(s: &[u8], i: usize) -> usize {
    if is_ws(s[i]) {
        return 1;
    }
    if s[i] == 0xE2 && i + 2 < s.len() && s[i + 1] == 0x80 && (s[i + 2] == 0xA8 || s[i + 2] == 0xA9) {
        return 3;
    }
    0
}

/// CR, LF, or the lead byte of U+2028 / U+2029 (called only where ws_width > 0).
fn is_break(s: &[u8], i: usize) -> bool {
    s[i] == 13 || s[i] == 10 || s[i] == 0xE2
}

/// Width of the control char at i (1 for U+0000-U+001F and U+007F, 2 for U+0080-U+009F), 0 if not a control.
fn control_width(s: &[u8], i: usize) -> usize {
    if s[i] < 32 || s[i] == 127 {
        return 1;
    }
    if s[i] == 0xC2 && i + 1 < s.len() && s[i + 1] >= 0x80 && s[i + 1] <= 0x9F {
        return 2;
    }
    0
}

/// Pass 1, /\s*[\r\n  ]+\s*/g -> ' ': a whitespace run holding a line break becomes one space.
fn join_breaks(text: &str) -> String {
    let s = text.as_bytes();
    let n = s.len();
    let mut out = String::with_capacity(n);
    let mut start = 0;
    let mut i = 0;
    while i < n {
        if ws_width(s, i) == 0 {
            i += 1;
            continue;
        }
        let mut j = i;
        let mut brk = false;
        while j < n && ws_width(s, j) > 0 {
            if is_break(s, j) {
                brk = true;
            }
            j += ws_width(s, j);
        }
        if brk {
            out.push_str(&text[start..i]);
            out.push(' ');
            start = j;
        }
        i = j;
    }
    out.push_str(&text[start..n]);
    out
}

/// Pass 2, /[\u0000-\u001f\u007f-\u009f]/g -> '': controls removed.
fn drop_controls(text: &str) -> String {
    let s = text.as_bytes();
    let n = s.len();
    let mut out = String::with_capacity(n);
    let mut start = 0;
    let mut i = 0;
    while i < n {
        let w = control_width(s, i);
        if w > 0 {
            out.push_str(&text[start..i]);
            start = i + w;
            i += w;
        } else {
            i += 1;
        }
    }
    out.push_str(&text[start..n]);
    out
}

/// join_breaks, then drop_controls, then trim; empty -> None.
pub fn normalize_memory_text(text: &str) -> Option<String> {
    let joined = join_breaks(text);
    let clean = drop_controls(&joined);
    let c = clean.as_bytes();
    let lo = trim_start(c, 0, c.len());
    let hi = trim_end(c, lo, c.len());
    if lo == hi {
        return None;
    }
    let mut o = String::with_capacity(hi - lo);
    o.push_str(&clean[lo..hi]);
    Some(o)
}

// ------------------------------------------------------------------ fixed shapes
/// ID_TEXT /^[A-Za-z0-9_-]{1,80}$/.
pub fn id_byte(c: u8) -> bool {
    (c >= b'A' && c <= b'Z') || (c >= b'a' && c <= b'z') || (c >= b'0' && c <= b'9') || c == b'_' || c == b'-'
}

pub fn id_text_ok(id: &str) -> bool {
    let s = id.as_bytes();
    if s.len() < 1 || s.len() > 80 {
        return false;
    }
    let mut i = 0;
    while i < s.len() {
        if !id_byte(s[i]) {
            return false;
        }
        i += 1;
    }
    true
}

/// VERSION /^[a-f\d]{12}$/.
pub fn hex_byte(c: u8) -> bool {
    (c >= b'0' && c <= b'9') || (c >= b'a' && c <= b'f')
}

pub fn version_ok(v: &str) -> bool {
    let s = v.as_bytes();
    if s.len() != 12 {
        return false;
    }
    let mut i = 0;
    while i < 12 {
        if !hex_byte(s[i]) {
            return false;
        }
        i += 1;
    }
    true
}

/// SCOPES.includes: 1 global, 2 project, 3 session, 0 none. 2 also means the owner is projectId, 3 sessionId (ownerOf).
pub fn scope_code(s: &str) -> i64 {
    if s == "global" {
        return 1;
    }
    if s == "project" {
        return 2;
    }
    if s == "session" {
        return 3;
    }
    0
}

/// Candidate key /^m[1-9]\d?$/.
pub fn key_ok(k: &str) -> bool {
    let s = k.as_bytes();
    if s.len() < 2 || s.len() > 3 || s[0] != b'm' || s[1] < b'1' || s[1] > b'9' {
        return false;
    }
    s.len() == 2 || (s[2] >= b'0' && s[2] <= b'9')
}

// ------------------------------------------------------------------ normalizeTurnMemory
fn state_code(s: &str) -> i64 {
    if s == "sent" {
        return 1;
    }
    if s == "withdrawn" {
        return 2;
    }
    if s == "off" {
        return 3;
    }
    0
}

fn reason_code(s: &str) -> i64 {
    if s == "temporary" {
        return 1;
    }
    if s == "session-off" {
        return 2;
    }
    if s == "empty" {
        return 3;
    }
    0
}

/// 0: the record is dropped. Else state (1 sent, 2 withdrawn, 3 off) + 4 * reason (0 none, 1 temporary,
/// 2 session-off, 3 empty) + 16 if version is kept + 32 if chars is kept. Items are kept when the host saw an array.
pub fn turn_memory_code(state: &str, reason: &str, version: &str, chars: i64, chars_ok: bool) -> i64 {
    let st = state_code(state);
    if st == 0 {
        return 0;
    }
    let mut code = st + 4 * reason_code(reason);
    if version_ok(version) {
        code += 16;
    }
    if chars_ok && chars >= 0 {
        code += 32;
    }
    code
}

/// One `items` entry: id by ID_TEXT, rev a safe integer >= 1, scope in SCOPES.
pub fn memory_item_ok(id: &str, rev: i64, rev_ok: bool, scope: &str) -> bool {
    id_text_ok(id) && rev_ok && rev >= 1 && scope_code(scope) > 0
}

/// The kept `items` indices, in order, at most items_cap().
pub fn pick_items(ids: &Vec<String>, scopes: &Vec<String>, revs: &[i64], rev_oks: &[i64]) -> Vec<i64> {
    let n = revs.len();
    let mut out: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < n && (out.len() as i64) < items_cap() {
        if memory_item_ok(&ids[i], revs[i], rev_oks[i] == 1, &scopes[i]) {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

// ------------------------------------------------------------------ normalizeMemoryCandidates
/// memoryChars: code points of a UTF-8 text (bytes that are not continuation bytes).
fn code_points(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut k: i64 = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] < 128 || b[i] >= 192 {
            k += 1;
        }
        i += 1;
    }
    k
}

// An owned copy of a kept key for the seen set (LMAPDO-G1: the set holds owned Strings).
fn key_copy(k: &str) -> String {
    String::from(k)
}

/// The kept candidate indices, in order, at most candidates_cap(). expiry: 0 absent, 1 parsed, 2 unreadable.
/// The key is checked against the kept keys last (a dropped candidate does not take its key).
pub fn pick_candidates(keys: &Vec<String>, texts: &Vec<String>, scopes: &Vec<String>, expiry: &[i64], rules: &[i64]) -> Vec<i64> {
    let n = expiry.len();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < n && (out.len() as i64) < candidates_cap() {
        if key_ok(&keys[i]) && scope_code(&scopes[i]) > 0 && expiry[i] != 2 && texts[i].len() <= 549755813888 {
            let mut fits = false;
            match normalize_memory_text(&texts[i]) {
                None => {}
                Some(t) => {
                    fits = code_points(&t) <= item_limit();
                }
            }
            if fits {
                let k = key_copy(keys[i].as_str());
                if !seen.contains(&k) {
                    seen.insert(k);
                    out.push(i as i64);
                }
            }
        }
        i += 1;
    }
    out
}

/// A kept candidate: scope code (project when rule) + 4 if it stays a rule (rule and no expiry).
pub fn candidate_code(scope: &str, rule: bool, expiry: i64) -> i64 {
    let mut sc = 2;
    if !rule {
        sc = scope_code(scope);
    }
    if rule && expiry == 0 {
        return sc + 4;
    }
    sc
}

/// sensitive: a non-empty text of at most 80 UTF-16 units (a 4-byte UTF-8 char is 2 units).
pub fn sensitive_ok(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() == 0 {
        return false;
    }
    let mut units: i64 = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] >= 240 {
            units += 2;
        } else if b[i] < 128 || b[i] >= 192 {
            units += 1;
        }
        i += 1;
    }
    units <= 80
}

// ------------------------------------------------------------------ normalizeTurnMemoryFields
/// Per field 0 keep, 1 replace, 2 delete: memory + 3 * memoryAuto + 9 * memoryCandidates.
pub fn memory_fields_code(memory_present: bool, memory_kept: bool, auto_present: bool, auto_true: bool,
    cands_present: bool, cands_kept: bool) -> i64 {
    let mut code = 0;
    if memory_present {
        if memory_kept {
            code += 1;
        } else {
            code += 2;
        }
    }
    if auto_present && !auto_true {
        code += 6;
    }
    if cands_present {
        if cands_kept {
            code += 9;
        } else {
            code += 18;
        }
    }
    code
}

// ------------------------------------------------------------------ store class verdicts
/// overLimit: 1 item limit, 2 scope limit (only when counted), 0 fits.
pub fn over_limit_code(chars: i64, used: i64, counted: bool) -> i64 {
    if chars > item_limit() {
        return 1;
    }
    if counted && used + chars > scope_limit() {
        return 2;
    }
    0
}

/// toDecision: state saved 1 else 0, + 2 * how (1 auto, 2 rules, 0 candidate).
pub fn decision_code(state: &str, how: &str) -> i64 {
    let mut s = 0;
    if state == "saved" {
        s = 1;
    }
    let mut h = 0;
    if how == "auto" {
        h = 1;
    } else if how == "rules" {
        h = 2;
    }
    s + 2 * h
}

/// undoCandidate: 0 go on (remove), 1 no-decision, 2 not-undoable, 3 stale.
pub fn undo_code(has_decision: bool, saved: bool, auto: bool, has_memory_id: bool, has_current: bool, same_rev: bool) -> i64 {
    if !has_decision {
        return 1;
    }
    if !saved || !auto || !has_memory_id {
        return 2;
    }
    if !has_current {
        return 2;
    }
    if !same_rev {
        return 3;
    }
    0
}

/// a < b in byte order (UTF-16 order on the ISO texts the store keeps, which are ASCII).
pub fn iso_less(a: &str, b: &str) -> bool {
    let x = a.as_bytes();
    let y = b.as_bytes();
    let mut n = x.len();
    if y.len() < n {
        n = y.len();
    }
    let mut i = 0;
    while i < n {
        if x[i] != y[i] {
            return x[i] < y[i];
        }
        i += 1;
    }
    x.len() < y.len()
}

/// noteCandidateExpiry over the sorted ends: -1 when key is already there, else the insert index.
pub fn expiry_slot(ends: &Vec<String>, key: &str) -> i64 {
    let mut low: usize = 0;
    let mut high: usize = ends.len();
    while low < high {
        let mid = (low + high) / 2;
        if iso_less(&ends[mid], key) {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    if low < ends.len() && ends[low] == key {
        return -1;
    }
    low as i64
}
