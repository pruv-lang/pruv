// Hand Rust for the pure judgement ladders of Lair src/desktop/targets/window-switch.ts (54e1878a).
// The scan walks event codes by usize. Electron objects, timers, the jobs Map and the notices stay on the host.

pub struct RunVerdict {
    pub outcome: i64,
    pub notice: i64,
    pub discard: bool,
    pub unlock: bool,
    pub announced: bool,
}

// known (l62): text and ('local' or a registered host). The host asks the registry only for a non-local text.
pub fn known_verdict(is_text: bool, is_local: bool, host_registered: bool) -> i64 {
    if is_text && (is_local || host_registered) {
        return 1;
    }
    0
}

// switchTargetOutcome precheck (l166-180): 0 refuse unknown target, 1 refuse no window / front page, 2 ignored,
// 3 same, 4 same with the failed notice (an older job existed), 5 start. The host cancels the older job for 3..5.
pub fn switch_precheck(known: bool, has_window: bool, has_front: bool, from_is_window: bool, same_page: bool,
                       older_exists: bool, older_preparing: bool, same_target: bool) -> i64 {
    if !known {
        return 0;
    }
    if !has_window || !has_front {
        return 1;
    }
    if !from_is_window && !same_page {
        return 2;
    }
    if older_exists && older_preparing {
        return 2;
    }
    if same_target {
        if older_exists {
            return 4;
        }
        return 3;
    }
    5
}

// run (l105-158). Each alive_* is the value of alive() at that point. paint: 0 painted, 1 timeout / load failure, 2 cancelled.
// outcome 0 switched, 1 superseded, 2 cancelled, 3 refuse (the host throws). notice: 0 none, 1 the connect error text,
// 2 loadFailed, 3 loadTimeout, 4 cancelled. The host runs discard, then unlock, then the notice.
pub fn run_verdict(remote: bool, connect_ok: bool, alive_a: bool, stage_ok: bool, alive_b: bool, paint: i64, alive_c: bool,
                   ready: bool, alive_d: bool, alive_e: bool) -> RunVerdict {
    if remote {
        if !connect_ok {
            return RunVerdict { outcome: 3, notice: if alive_a { 1 } else { 0 }, discard: false, unlock: false, announced: false };
        }
        if !alive_a {
            return RunVerdict { outcome: 1, notice: 0, discard: false, unlock: false, announced: false };
        }
    }
    if !stage_ok {
        return RunVerdict { outcome: 3, notice: if alive_b { 2 } else { 0 }, discard: false, unlock: false, announced: false };
    }
    if !alive_b {
        return RunVerdict { outcome: 1, notice: 0, discard: true, unlock: false, announced: false };
    }
    if paint == 2 || !alive_c {
        return RunVerdict { outcome: 1, notice: 0, discard: true, unlock: false, announced: false };
    }
    if paint != 0 {
        return RunVerdict { outcome: 3, notice: 3, discard: true, unlock: false, announced: false };
    }
    if !ready || !alive_d {
        let notice = if !ready && alive_d { 4 } else { 0 };
        let outcome = if ready { 1 } else { 2 };
        return RunVerdict { outcome, notice, discard: true, unlock: true, announced: false };
    }
    if !alive_e {
        return RunVerdict { outcome: 1, notice: 0, discard: true, unlock: true, announced: true };
    }
    RunVerdict { outcome: 0, notice: 0, discard: false, unlock: true, announced: true }
}

// switchTargetOutcome catch (l184-188): a thrown run (outcome 3) of a cancelled job is 'superseded' (1); every other outcome passes through.
pub fn settle(outcome: i64, job_cancelled: bool) -> i64 {
    if outcome == 3 && job_cancelled {
        return 1;
    }
    outcome
}

// One event of waitWindowPaint (l225-243): 0 painted, 1 window closed, 2 render-process-gone, 3 did-fail-load main frame,
// 4 did-fail-load with no isMainFrame, 5 did-fail-load sub frame (ignored), 6 contents destroyed, 7 timeout.
// Result: 0 painted, 1 closed, 2 load-failed, 3 timeout, -1 no decision.
fn event_verdict(code: i64) -> i64 {
    match code {
        0 => 0,
        1 | 6 => 1,
        2 | 3 | 4 => 2,
        7 => 3,
        _ => -1,
    }
}

// First event wins (l230-232): the first deciding event of the list; later events are ignored.
pub fn paint_first(events: &[i64]) -> i64 {
    let n = events.len();
    let mut i = 0;
    while i < n {
        let v = event_verdict(events[i]);
        if v >= 0 {
            return v;
        }
        i += 1;
    }
    -1
}

// The wait of waitWindowPaint (l228): Math.max(0, Math.min(waitMs, loadLimitMs)).
pub fn wait_clamp(wait_ms: i64, limit_ms: i64) -> i64 {
    let m = if limit_ms < wait_ms { limit_ms } else { wait_ms };
    if m < 0 {
        return 0;
    }
    m
}

// openTargetWindowReported (l252-254): 0 unavailable, 1 opened, 2 painted, 3 closed, 4 load-failed, 5 timeout.
// The host passes wait_ms 0 for an undefined waitMs (same verdict).
pub fn reported_state(has_spawned: bool, wait_ms: i64, paint_code: i64) -> i64 {
    if !has_spawned {
        return 0;
    }
    if wait_ms <= 0 {
        return 1;
    }
    2 + paint_code
}
