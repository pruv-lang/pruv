// LMAP-EY hand Rust (written first; the Pruv port in ../root.pruv copies this shape), re-pinned and re-shaped by
// LMAP-AAG. Lair dc75b4738 src/desktop/targets/ai-computer-route.ts, the decision half:
//   NAMES_MAX / clip (28-29)                        -> names_max, clip_name, unit_size
//   computerListForAi (35)                          -> is_here
//   computerPageForAi (46)                          -> page_extra, page_start
//   resolve (69)                                    -> resolve_pick, is_ws, fold, fold_eq
//   call (88): phase check, participant filter, catch mapping
//                                                   -> phase_of, thrown_of, not_sent, unknown_code, failure,
//                                                      sender_keep
// The host keeps the transport call and its promise, the computer list read, the error objects, i18n and message text.
// Host prep: computer undefined / null is Absent, a string Text, anything else Other; offset is Some when it is a safe
// integer number; no connection is phase None; no throw is None, a thrown code that is not a string is NotText.
#![allow(dead_code)]

pub struct Row {
    pub id: String,
    pub name: String,
}
pub enum Computer { Absent, Text(String), Other }
pub enum Pick { Here, Invalid, Ambiguous, NotFound, Row(usize) }
#[derive(Clone, Copy)]
pub enum Phase { Connected, VersionMismatch, Revoked, Other }
#[derive(Clone, Copy)]
pub enum Thrown { Disconnected, NotReceived, VersionMismatch, Unknown, Timeout, Rejected, OtherText, NotText }
#[derive(Clone, Copy)]
pub enum Failure { Go, ComputerDisconnected, ComputerVersionMismatch, RemoteDenied, Unconfirmed, Rejected, Rethrow }

fn names_max() -> usize { 500 }

// UTF-16 units of the char a byte starts: 2 for a 4-byte lead, 1 for any other lead, 0 for a continuation byte.
fn unit_size(c: u8) -> usize {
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
    let mut units: usize = 0;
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
        return String::from(name);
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
pub fn page_start(offset: Option<i64>, total: usize) -> usize {
    let mut from: usize = 0;
    if let Some(v) = offset {
        if v > 0 {
            from = v as usize;
        }
    }
    if from < total {
        return from;
    }
    total
}

// ASCII whitespace of `trim()`: TAB LF VT FF CR SPACE.
fn is_ws(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

// ASCII lower case of a byte.
fn fold(c: u8) -> u8 {
    if c >= 65 && c <= 90 { c + 32 } else { c }
}

// q lowered equals s lowered.
fn fold_eq(q: &[u8], s: &[u8]) -> bool {
    if s.len() != q.len() {
        return false;
    }
    let mut k = 0;
    while k < s.len() {
        if fold(q[k]) != fold(s[k]) {
            return false;
        }
        k += 1;
    }
    true
}

// resolve: this computer, an invalid argument, 2+ matches, no match, or the row of the one match.
pub fn resolve_pick(computer: &Computer, rows: &Vec<Row>) -> Pick {
    match computer {
        Computer::Absent => Pick::Here,
        Computer::Other => Pick::Invalid,
        Computer::Text(query) => {
            let q = query.as_bytes();
            let mut a = 0;
            while a < q.len() && is_ws(q[a]) {
                a += 1;
            }
            let mut b = q.len();
            while b > a && is_ws(q[b - 1]) {
                b -= 1;
            }
            let t = &q[a..b];
            if a == b || fold_eq(t, b"local") {
                return Pick::Here;
            }
            let mut found: Option<usize> = None;
            let mut i = 0;
            while i < rows.len() {
                let r = &rows[i];
                if !is_here(&r.id) && (fold_eq(t, r.id.as_bytes()) || fold_eq(t, r.name.as_bytes())) {
                    if found.is_some() {
                        return Pick::Ambiguous;
                    }
                    found = Some(i);
                }
                i += 1;
            }
            match found {
                Some(index) => Pick::Row(index),
                None => Pick::NotFound,
            }
        }
    }
}

// state.phase of a connection (no connection is None, host).
pub fn phase_of(phase: &str) -> Phase {
    if phase == "connected" {
        Phase::Connected
    } else if phase == "version-mismatch" {
        Phase::VersionMismatch
    } else if phase == "revoked" {
        Phase::Revoked
    } else {
        Phase::Other
    }
}

// A thrown string error code (no throw is None, a code that is not a string NotText: host).
pub fn thrown_of(code: &str) -> Thrown {
    if code == "disconnected" {
        Thrown::Disconnected
    } else if code == "not-received" {
        Thrown::NotReceived
    } else if code == "version-mismatch" {
        Thrown::VersionMismatch
    } else if code == "unknown" {
        Thrown::Unknown
    } else if code == "timeout" {
        Thrown::Timeout
    } else if code == "rejected" {
        Thrown::Rejected
    } else {
        Thrown::OtherText
    }
}

// NOT_SENT_CODES
fn not_sent(t: Thrown) -> bool {
    matches!(t, Thrown::Disconnected | Thrown::NotReceived)
}

// UNKNOWN_CODES
fn unknown_code(t: Thrown) -> bool {
    matches!(t, Thrown::Unknown | Thrown::Timeout)
}

// call: the phase check, then the catch mapping. Go = go on / sent; Rejected: the host strips the code; Rethrow: the
// host rethrows the error as is.
pub fn failure(phase: Option<Phase>, thrown: Option<Thrown>, mutate: bool) -> Failure {
    match phase {
        Some(Phase::Connected) => {}
        Some(Phase::VersionMismatch) => return Failure::ComputerVersionMismatch,
        Some(Phase::Revoked) => return Failure::RemoteDenied,
        Some(Phase::Other) | None => return Failure::ComputerDisconnected,
    }
    match thrown {
        None => Failure::Go,
        Some(t) => {
            if not_sent(t) {
                return Failure::ComputerDisconnected;
            }
            if matches!(t, Thrown::VersionMismatch) {
                return Failure::ComputerVersionMismatch;
            }
            if mutate && unknown_code(t) {
                return Failure::Unconfirmed;
            }
            if matches!(t, Thrown::Rejected) {
                return Failure::Rejected;
            }
            Failure::Rethrow
        }
    }
}

// The participant filter: the indices of the first argument's own keys that are sent (all of them unless a
// participant connection sends; then every key but AI_SENDER_FIELD).
pub fn sender_keep(keys: &Vec<String>, participant: bool) -> Vec<usize> {
    let n = keys.len();
    let mut out: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < n {
        if !participant || keys[i] != "aiSender" {
            out.push(i);
        }
        i += 1;
    }
    out
}
