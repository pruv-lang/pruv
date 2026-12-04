// LMAP-EY hand Rust (written first; the Pruv port in ../root.pruv copies this shape). Lair 5ee126a9
// src/desktop/targets/ai-computer-route.ts, the decision half:
//   NAMES_MAX / clip (28-29)                        -> names_max, clip_name, unit_size
//   computerListForAi (35)                          -> is_here
//   computerPageForAi (46)                          -> page_extra, page_window
//   resolve (69)                                    -> resolve_pick, is_ws, fold, fold_eq
//   call (88): phase check, participant filter, catch mapping
//                                                   -> phase_code, error_code, not_sent, unknown_code, failure_code,
//                                                      sender_keep
// The host keeps the transport call and its promise, the computer list read, the error objects, i18n and message text.
// Host prep: computer absent (undefined / null) 0, a string 1, anything else 2; offset 1 when it is a safe integer
// number (the value as i64), else 0; no connection is phase 0, a non-string error code is 8, no error is 0.
#![allow(dead_code)]

pub fn names_max() -> i64 { 500 }

// UTF-16 units of the char a byte starts: 2 for a 4-byte lead, 1 for any other lead, 0 for a continuation byte.
fn unit_size(c: u8) -> i64 {
    if c >= 0xF0 {
        2
    } else if c >= 0x80 && c < 0xC0 {
        0
    } else {
        1
    }
}

// clip: more than 500 UTF-16 units -> the chars that fit in 499 units + '…'. A pair across unit 499 is dropped whole.
pub fn clip_name(name: &str) -> String {
    let b = name.as_bytes();
    let n = b.len();
    let mut units: i64 = 0;
    let mut cut = n;
    let mut k = 0;
    while k < n && units <= names_max() {
        let size = unit_size(b[k]);
        if size != 0 && cut == n && units + size > names_max() - 1 {
            cut = k;
        }
        units += size;
        k += 1;
    }
    if units <= names_max() {
        return name.to_string();
    }
    let mut out = String::with_capacity(cut + 3);
    out.push_str(&name[..cut]);
    out.push('\u{2026}');
    out
}

// computerListForAi `here`: the row of this computer.
pub fn is_here(id: &str) -> bool {
    id == "local"
}

// computerPageForAi: support extras for a row that is not here and has a support answer.
pub fn page_extra(here: bool, has_support: bool) -> bool {
    !here && has_support
}

// computerPageForAi `from`: a safe integer offset above 0, at most the row count; else 0.
pub fn page_window(offset_kind: i64, offset: i64, total: i64) -> i64 {
    let from = if offset_kind == 1 && offset > 0 { offset } else { 0 };
    if from < total { from } else { total }
}

// ASCII whitespace of `trim()`: TAB LF VT FF CR SPACE.
fn is_ws(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

// ASCII lower case of a byte.
fn fold(c: u8) -> u8 {
    if c >= 65 && c <= 90 { c + 32 } else { c }
}

// q[a..b] lowered equals s lowered.
fn fold_eq(q: &[u8], a: usize, b: usize, s: &[u8]) -> bool {
    if s.len() != b - a {
        return false;
    }
    let mut k = 0;
    while k < s.len() {
        if fold(q[a + k]) != fold(s[k]) {
            return false;
        }
        k += 1;
    }
    true
}

// resolve: -1 this computer, -2 invalid, -3 ambiguous, -4 not found, else the index of the one match.
// kind: 0 absent, 1 a string (query), 2 another value.
pub fn resolve_pick(kind: i64, query: &str, ids: &Vec<String>, names: &Vec<String>) -> i64 {
    if kind == 0 {
        return -1;
    }
    if kind != 1 {
        return -2;
    }
    let q = query.as_bytes();
    let mut a = 0;
    while a < q.len() && is_ws(q[a]) {
        a += 1;
    }
    let mut b = q.len();
    while b > a && is_ws(q[b - 1]) {
        b -= 1;
    }
    if a == b || fold_eq(q, a, b, b"local") {
        return -1;
    }
    let n = ids.len();
    let mut found: i64 = -4;
    let mut i = 0;
    while i < n {
        if !is_here(&ids[i]) && (fold_eq(q, a, b, ids[i].as_bytes()) || fold_eq(q, a, b, names[i].as_bytes())) {
            if found >= 0 {
                return -3;
            }
            found = i as i64;
        }
        i += 1;
    }
    found
}

// state.phase: 1 connected, 2 version-mismatch, 3 revoked, 4 other (no connection is 0, host).
pub fn phase_code(phase: &str) -> i64 {
    if phase == "connected" {
        1
    } else if phase == "version-mismatch" {
        2
    } else if phase == "revoked" {
        3
    } else {
        4
    }
}

// A string error code: 1 disconnected, 2 not-received, 3 version-mismatch, 4 unknown, 5 timeout, 6 rejected, 7 other
// (no error 0, a code that is not a string 8: host).
pub fn error_code(code: &str) -> i64 {
    if code == "disconnected" {
        1
    } else if code == "not-received" {
        2
    } else if code == "version-mismatch" {
        3
    } else if code == "unknown" {
        4
    } else if code == "timeout" {
        5
    } else if code == "rejected" {
        6
    } else {
        7
    }
}

// NOT_SENT_CODES
fn not_sent(c: i64) -> bool {
    c == 1 || c == 2
}

// UNKNOWN_CODES
fn unknown_code(c: i64) -> bool {
    c == 4 || c == 5
}

// call: 0 go on / sent, 1 computer-disconnected, 2 computer-version-mismatch, 3 remote-denied, 4 unconfirmed,
// 5 rejected (the host strips the code), 6 rethrow the error as is.
pub fn failure_code(phase: i64, code: i64, mutate: bool) -> i64 {
    if phase != 1 {
        if phase == 2 {
            return 2;
        }
        if phase == 3 {
            return 3;
        }
        return 1;
    }
    if code == 0 {
        return 0;
    }
    if not_sent(code) {
        return 1;
    }
    if code == 3 {
        return 2;
    }
    if mutate && unknown_code(code) {
        return 4;
    }
    if code == 6 {
        return 5;
    }
    6
}

// The participant filter: the indices of the first argument's own keys that are sent (all of them unless a
// participant connection sends; then every key but AI_SENDER_FIELD).
pub fn sender_keep(keys: &Vec<String>, participant: bool) -> Vec<i64> {
    let n = keys.len();
    let mut out: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < n {
        if !participant || keys[i] != "aiSender" {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}
