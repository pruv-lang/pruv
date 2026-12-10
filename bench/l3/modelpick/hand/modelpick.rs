#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Codex,
    Claude,
    Grok,
    Agy,
    Opencode,
    Kiro,
    Qwen,
    Gemini,
    Copilot,
    Cursor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Opus,
    Sonnet,
    Haiku,
}

pub fn exact_index(ids: &[String], id: &str) -> Option<usize> {
    let mut i: usize = 0;
    while i < ids.len() {
        if ids[i] == id {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn digit(c: u8) -> bool {
    c.is_ascii_digit()
}

// id[7..7 + word.len()] == word
fn word_at(id: &str, word: &str) -> bool {
    let x = id.as_bytes();
    let y = word.as_bytes();
    x.len() >= 7 + y.len() && &x[7..7 + y.len()] == y
}

// word at 7, then `-\d+(?:-\d+)*` up to the end
fn word_then_version(id: &str, word: &str) -> bool {
    let b = id.as_bytes();
    let at = 7 + word.len();
    if b.len() <= at || b[at] != b'-' || !word_at(id, word) {
        return false;
    }
    let mut i = at + 1;
    let mut run: usize = 0;
    while i < b.len() {
        let c = b[i];
        if digit(c) {
            run += 1;
        } else if c == b'-' && run > 0 {
            run = 0;
        } else {
            return false;
        }
        i += 1;
    }
    run > 0
}

// `^claude-(opus|sonnet|haiku)-\d+(?:-\d+)*$`
pub fn family_of(id: &str) -> Option<Family> {
    if !id.as_bytes().starts_with(b"claude-") {
        return None;
    }
    if word_then_version(id, "opus") {
        return Some(Family::Opus);
    }
    if word_then_version(id, "sonnet") {
        return Some(Family::Sonnet);
    }
    if word_then_version(id, "haiku") {
        return Some(Family::Haiku);
    }
    None
}

fn family_name(family: Family) -> &'static str {
    match family {
        Family::Opus => "opus",
        Family::Sonnet => "sonnet",
        Family::Haiku => "haiku",
    }
}

pub fn listed_model(ids: &[String], id: &str) -> Option<usize> {
    if let Some(i) = exact_index(ids, id) {
        return Some(i);
    }
    if id == "claude-sonnet-5-5" {
        if let Some(i) = exact_index(ids, "sonnet") {
            return Some(i);
        }
    }
    match family_of(id) {
        Some(family) => exact_index(ids, family_name(family)),
        None => None,
    }
}

// `/\[1m\]$/i`
fn ends_1m(id: &str) -> bool {
    let b = id.as_bytes();
    let n = b.len();
    n >= 4 && b[n - 4] == b'[' && b[n - 3] == b'1' && (b[n - 2] == b'm' || b[n - 2] == b'M') && b[n - 1] == b']'
}

pub fn engine_listed_model(engine: Engine, ids: &[String], id: &str) -> Option<usize> {
    let found = listed_model(ids, id);
    if found.is_some() || engine != Engine::Claude || !ends_1m(id) {
        return found;
    }
    listed_model(ids, &id[..id.len() - 4])
}

/// Position of the row the picker copies under the stored id, if it needs one.
pub fn with_stored(ids: &[String], current: &Option<String>) -> Option<usize> {
    let current = current.as_deref()?;
    if current.is_empty() {
        return None;
    }
    match listed_model(ids, current) {
        Some(i) if ids[i] != current => Some(i),
        _ => None,
    }
}

/// True when the whole request is refused.
pub fn items_gate(is_array: bool, count: usize) -> bool {
    !is_array || count > 100
}

pub fn request_byte_ok(i: usize, b: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 {
        return b == b'-';
    }
    b.is_ascii_hexdigit()
}

pub fn request_id_ok(id: &str) -> bool {
    let b = id.as_bytes();
    if b.len() != 36 {
        return false;
    }
    let mut i: usize = 0;
    while i < 36 {
        if !request_byte_ok(i, b[i]) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn item_found(session_id_is_str: bool, request_id_is_str: bool, request_id: &str,
                  has_session: bool, temporary: bool, ids: &[String]) -> bool {
    if !session_id_is_str || !request_id_is_str || !request_id_ok(request_id) {
        return false;
    }
    if !has_session || temporary {
        return false;
    }
    exact_index(ids, request_id).is_some()
}
