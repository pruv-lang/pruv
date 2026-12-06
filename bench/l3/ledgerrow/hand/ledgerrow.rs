use std::collections::HashMap;

pub fn kind_sql_null() -> i64 { 0 }
pub fn kind_parse_failure() -> i64 { 1 }
pub fn kind_object() -> i64 { 2 }
pub fn kind_array() -> i64 { 3 }
pub fn kind_json_null() -> i64 { 4 }
pub fn kind_scalar() -> i64 { 5 }

pub fn detail_kind(code: i64) -> i64 {
    if code == kind_object() { 1 } else { 0 }
}

pub fn undo_present(code: i64) -> bool {
    code >= kind_object()
}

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

pub fn run_fields(
    folders: i64, imported: i64, already: i64, needs_action: i64,
    failed: i64, planned: i64, undone: i64, undoable: i64, has_ended: bool,
) -> RunFields {
    RunFields {
        folders,
        counts: Counts { imported, already, needs_action, failed, planned, undone, undoable },
        has_ended,
    }
}

pub fn item_fields(has_target: bool, has_outcome: bool, has_code: bool, undo_code: i64) -> i64 {
    (if has_target { 1 } else { 0 }) + (if has_outcome { 2 } else { 0 })
        + (if has_code { 4 } else { 0 }) + (if undo_present(undo_code) { 8 } else { 0 })
}

pub fn chunk_plan(n: i64) -> Vec<i64> {
    let mut out = Vec::with_capacity((2 * ((n + 499) / 500)) as usize);
    let mut from = 0;
    while from < n {
        let next = from + 500;
        let end = if next < n { next } else { n };
        out.push(from);
        out.push(end);
        from += 500;
    }
    out
}

pub fn origin_fields(
    origin_is_object: bool, tool_is_string: bool, tool_nonempty: bool,
    app_is_string: bool, app_nonempty: bool, display_is_string: bool, display_nonempty: bool,
) -> i64 {
    if !origin_is_object { return 0; }
    (if tool_is_string && tool_nonempty { 1 } else { 0 })
        + (if app_is_string && app_nonempty { 2 } else { 0 })
        + (if display_is_string && display_nonempty { 4 } else { 0 })
}

pub fn latest_per_ref(ids: &[i64]) -> Vec<i64> {
    let mut slots = HashMap::new();
    let mut out = Vec::new();
    let mut i = 0_i64;
    while i < ids.len() as i64 {
        let id = ids[i as usize];
        match slots.get(&id).copied() {
            Some(slot) => { let _old = std::mem::replace(&mut out[slot as usize], i); }
            None => {
                let slot = out.len() as i64;
                slots.insert(id, slot);
                out.push(i);
            }
        }
        i += 1;
    }
    out
}
