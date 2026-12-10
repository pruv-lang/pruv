// Hand Rust for Lair dc75b4738 src/backend/store-migrate.ts 81-113, 116, 123-144 (the migration-ledger row readers).
// Written first; root.pruv has the same types and fns in the same order.
#![allow(dead_code)]
use std::collections::HashMap;

// The host's outcome of reading a JSON column: SQL NULL, a parse failure, or the kind of the parsed value.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ParseKind {
    SqlNull,
    ParseFailure,
    Object,
    Array,
    JsonNull,
    Scalar,
}

// l81-87: the parsed value is kept as the detail only when it is a plain object.
pub fn detail_kept(kind: ParseKind) -> bool {
    match kind {
        ParseKind::Object => true,
        _ => false,
    }
}

// l89-92: undo is present for every value that parsed, JSON null included.
pub fn undo_present(kind: ParseKind) -> bool {
    match kind {
        ParseKind::SqlNull => false,
        ParseKind::ParseFailure => false,
        _ => true,
    }
}

// l94-101
pub struct Counts {
    pub imported: i64,
    pub already: i64,
    pub needs_action: i64,
    pub failed: i64,
    pub planned: i64,
    pub undone: i64,
    pub undoable: i64,
}

pub struct RunFields {
    pub folders: i64,
    pub counts: Counts,
    pub has_ended: bool,
}

pub fn run_fields(folders: i64, counts: Counts, has_ended: bool) -> RunFields {
    RunFields { folders, counts, has_ended }
}

// l103-113: which optional fields the item carries.
pub struct ItemFields {
    pub target: bool,
    pub outcome: bool,
    pub code: bool,
    pub undo: bool,
}

pub fn item_fields(has_target: bool, has_outcome: bool, has_code: bool, undo: ParseKind) -> ItemFields {
    ItemFields { target: has_target, outcome: has_outcome, code: has_code, undo: undo_present(undo) }
}

// l126-127: the id ranges bound to one query each.
pub struct Chunk {
    pub from: usize,
    pub end: usize,
}

pub fn chunk_plan(n: usize) -> Vec<Chunk> {
    let mut out = Vec::with_capacity((n + 499) / 500);
    let mut from: usize = 0;
    while from < n {
        let end = if n - from > 500 { from + 500 } else { n };
        out.push(Chunk { from, end });
        from += 500;
    }
    out
}

// l134-139: a source field is copied only when it is a non-empty string.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Text {
    NonEmpty,
    Empty,
    NotText,
}

pub struct Source {
    pub tool: Text,
    pub app: Text,
    pub display: Text,
}

pub struct Origin {
    pub tool: bool,
    pub app: bool,
    pub display: bool,
}

fn text_kept(text: Text) -> bool {
    match text {
        Text::NonEmpty => true,
        _ => false,
    }
}

// `None`: the origin is not a plain object.
pub fn origin_fields(source: Option<Source>) -> Origin {
    match source {
        None => Origin { tool: false, app: false, display: false },
        Some(s) => Origin { tool: text_kept(s.tool), app: text_kept(s.app), display: text_kept(s.display) },
    }
}

// l140: one row per target ref, in first-seen order; the last row of a ref wins.
pub fn latest_per_ref(ids: &[String]) -> Vec<usize> {
    let mut slots: HashMap<&str, usize> = HashMap::new();
    let mut out: Vec<usize> = Vec::new();
    let mut i: usize = 0;
    while i < ids.len() {
        match slots.get(ids[i].as_str()).copied() {
            Some(slot) => {
                let _old = std::mem::replace(&mut out[slot], i);
            }
            None => {
                let slot = out.len();
                slots.insert(ids[i].as_str(), slot);
                out.push(i);
            }
        }
        i += 1;
    }
    out
}
