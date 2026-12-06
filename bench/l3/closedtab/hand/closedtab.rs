// LMAP-OT hand Rust: Lair ebf521df src/desktop/browser/closed-tabs.ts, the pure parts (closed-log order and eviction rule,
// reason codes, tab use verdicts), written as a Rust programmer would. The log itself (tab-id Strings, Map, Date.now) and the
// engineText texts stay on the host: the host finds the position of an id in its oldest-first log, applies the plan this
// returns and maps reason codes to texts (LMAPIW-P1: nothing returns constant text; LMAPIZ-P1 / LMAPLD-P1: no Vec<String>
// entry). Walks use no bytes here.

// CLOSED_LIMIT l10
const CLOSED_LIMIT: i64 = 200;

// closed.note l25-27: 0 append, 1 remove the old record at `pos` then append (same id becomes newest), 2 append then evict
// the oldest. `pos` is the id's position in the oldest-first log, -1 when absent; `len` is the log length before.
pub fn note_plan(pos: i64, len: i64) -> i64 {
    if pos >= 0 { return 1; }
    if len + 1 > CLOSED_LIMIT { return 2; }
    0
}

// closed.note l26: where the record's session comes from: 0 owner, 1 shared, 2 none
pub fn session_source(has_owner: bool, has_shared: bool) -> i64 {
    if has_owner { return 0; }
    if has_shared { return 1; }
    2
}

// unusableTabText l40-47: 0 generic text, 1 tidy, 2 room, 3 user, 4 agent. reason codes: tidy 1, room 2, user 3, agent 4, other 5
pub fn unusable_code(has_record: bool, same_session: bool, reason: i64) -> i64 {
    if has_record && same_session && reason >= 1 && reason <= 4 { return reason; }
    0
}

// tabUsable l51-52
pub fn tab_usable(closed: bool, same_project: bool, is_owner: bool, is_shared: bool) -> bool {
    !closed && same_project && (is_owner || is_shared)
}

// tabDenied l67-74: 0 allowed, 1 unusable (the host asks unusable_code), 2 outside address.
// op: other 0, close 1, handoff-start 2, handoff-end 3, navigate 4. current kind: other 0, web 1, file 2
pub fn tab_denied(usable: bool, op: i64, has_url: bool, kind: i64, call_allows: bool, in_folder: bool,
                  has_output: bool, in_output: bool) -> i64 {
    if !usable { return 1; }
    if (op >= 1 && op <= 3) || (op == 4 && has_url) { return 0; }
    if kind == 1 && !call_allows { return 2; }
    if kind == 2 && !in_folder && !(has_output && in_output) { return 2; }
    0
}
