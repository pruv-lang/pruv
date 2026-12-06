// LMAP-OS hand Rust: Lair ebf521df src/backend/engine-update-batch.ts, the pure verdicts of `run` / `start` / `cancel` /
// `view`, written as a Rust programmer would. Engines are indexes in ENGINE_IDS order, per-engine facts are flat i64 flag
// slices, item states and update-by kinds are i64 codes; the host keeps the Batch object, promises, UUIDs, callbacks and
// wire errors. Constants are private consts (nothing returns a bare constant: LMAPAL-G2 / LMAPIW-P1 do not apply).

// item state codes: queued 0, running 1, updated 2, latest 3, failed 4, cancelled 5, unverified 6
const QUEUED: i64 = 0;
const FAILED: i64 = 4;
const CANCELLED: i64 = 5;
const UNVERIFIED: i64 = 6;
// note code: none 0, else the state code of RESULT_STATES (updated 2 .. unverified 6), any other positive code 7
// update-by kinds: other / absent 0, guide 1, app 2

// run l46 / l48: 0 start the item, 1 cancelled (closing; no changed() call), 2 cancelled (engine off; changed() call)
pub fn item_gate(closing: bool, engine_on: bool) -> i64 {
    if closing { return 1; }
    if !engine_on { return 2; }
    0
}

// run l65: the final item state
pub fn item_final(failed: bool, code: i64) -> i64 {
    if failed { return FAILED; }
    if code >= 2 && code <= 6 { return code; }
    UNVERIFIED
}

// start l80-85: 0 go on, 1 an unfinished batch exists (no new one), 2 otherRunning, 3 nothing
pub fn start_verdict(active: bool, any_busy: bool, n_targets: i64) -> i64 {
    if active { return 1; }
    if any_busy { return 2; }
    if n_targets == 0 { return 3; }
    0
}

// start l84: engine indexes that are on AND (listed when the caller gave a list, else latest compare `newer`) AND
// updatable by the app
pub fn batch_targets(on: &[i64], app: &[i64], listed: &[i64], has_list: bool, newer: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(on.len());
    for i in 0..on.len() {
        let want = if has_list { listed[i] != 0 } else { newer[i] != 0 };
        if on[i] != 0 && app[i] != 0 && want {
            out.push(i as i64);
        }
    }
    out
}

// view l116-117: 0 skip, 1 guide list, 2 eligible
pub fn view_class(on: bool, by_code: i64, newer: bool, busy: bool) -> i64 {
    if !on { return 0; }
    if by_code == 1 { return 1; }
    if by_code == 2 && newer && !busy { return 2; }
    0
}

// cancel l97: queued items become cancelled, every other state stays
pub fn cancel_marks(states: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(states.len());
    for i in 0..states.len() {
        out.push(if states[i] == QUEUED { CANCELLED } else { states[i] });
    }
    out
}
