// LMAP-VW hand Rust: Lair src/remote/phone-events.ts at ef6c8adb0: dedupeWatchIds (36-43), wantsText1 (134-136), textFor (139-145).
use std::collections::HashSet;

// The host's view of one watch-list element: `typeof id === 'string'` and the text ("" for a value that is not a string).
pub struct Raw { pub is_string: bool, pub text: String }
// The EventConn fields textFor reads (structured, contract, more.browser).
pub struct Conn { pub structured: bool, pub contract: i64, pub browser: bool }
pub struct Texts { pub text: String, pub text1: Option<String>, pub text_b: Option<String>, pub text_b1: Option<String> }
// Which stored text goes to this connection; the host reads the `&str` (K07 on the Pruv side; same shape here).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick { Text, Text1, TextB, TextB1 }

pub fn dedupe_watch_ids(list: &[Raw]) -> Option<Vec<String>> {
    let n: usize = list.len();
    let mut seen: HashSet<&str> = HashSet::with_capacity(n);
    let mut out: Vec<String> = Vec::with_capacity(n);
    for raw in list {
        if !raw.is_string || raw.text.is_empty() { return None; }
        if seen.insert(&raw.text) { out.push(raw.text.clone()); }
    }
    Some(out)
}

fn is_attention(kind: &str) -> bool {
    kind == "attention.changed"
}

fn wants_text1(conn: &Conn, kind: &str) -> bool {
    if is_attention(kind) { !conn.structured } else { conn.contract < 2 }
}

pub fn text_pick(conn: &Conn, kind: &str, item: &Texts) -> Pick {
    if is_attention(kind) && conn.browser {
        if conn.structured {
            if item.text_b.is_some() { return Pick::TextB; }
        } else if item.text_b1.is_some() {
            return Pick::TextB1;
        }
    }
    if wants_text1(conn, kind) && item.text1.is_some() { return Pick::Text1; }
    Pick::Text
}
