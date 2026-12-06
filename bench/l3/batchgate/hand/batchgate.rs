// LMAP-NW hand Rust: Lair ec8f9b03 src/backend/delegation/delivery-batch.ts, the pure decision parts, written as a Rust
// programmer would. Records are per-field i64 flags / codes, delivery ids are flat flag arrays with cumulative `ends`
// (item i owns ids ends[i-1]..ends[i]); ids are compared by the host. The host keeps the Session / Turn / Delegation
// objects, timers, callbacks and log lines. Constants are private (LMAPAL-G2: nothing returns a bare constant, LMAPIW-P1).

const CLAUDE_SENT_LIMIT: i64 = 32;
const CODEX_STEER_BYTES: i64 = 2 * 1024 * 1024;
const BATCH_WAIT_MS: i64 = 90_000;
// above any Date.parse value (the TS min over no marked delegation is Infinity)
const FAR_MS: i64 = 10_000_000_000_000_000;
// engine codes: absent / codex 0, claude 1, anything else 2
const CLAUDE: i64 = 1;
const CODEX: i64 = 0;
// delegation status codes (reportframe): running 0, completed 1, failed 2, timeout 3, ...
const FAILED: i64 = 2;
const TIMEOUT: i64 = 3;
// queue item state: pending 0, held 1
const PENDING: i64 = 0;
// steer status: sending 0, accepted 1, delivered 2, unknown 3
const SENDING: i64 = 0;
const DELIVERED: i64 = 2;
const UNKNOWN: i64 = 3;
// turn state for the batch checks: -1 no such turn, 0 running (RUNNING set), 1 not running

// steerDeliveries l40-56: the stop reason before composeDelivery, 0 when it goes on (1 no session, 2 closing, 3 storage
// blocked, 4 preparing, 5 no steer target, 6 controller aborted, 7 budget halted, 8 no qualifying item, 9 Claude limit)
pub fn steer_pre(has_session: i64, closing: i64, storage_blocked: i64, preparing: i64, has_target: i64, aborted: i64,
                 budget_halted: i64, item_count: i64, engine: i64, steers_len: i64) -> i64 {
    if has_session == 0 { return 1; }
    if closing != 0 { return 2; }
    if storage_blocked != 0 { return 3; }
    if preparing != 0 { return 4; }
    if has_target == 0 { return 5; }
    if aborted != 0 { return 6; }
    if budget_halted != 0 { return 7; }
    if item_count == 0 { return 8; }
    if engine == CLAUDE && steers_len + 1 >= CLAUDE_SENT_LIMIT { return 9; }
    0
}

// steerDeliveries l60-62 after composeDelivery: 0 send, 10 nothing included, 11 Codex text over 2 MiB
pub fn steer_post(engine: i64, included_count: i64, text_bytes: i64) -> i64 {
    if included_count == 0 { return 10; }
    if engine == CODEX && text_bytes > CODEX_STEER_BYTES { return 11; }
    0
}

// steerDeliveries l47-52: 1 per queue item that qualifies (pending, has a delivery list, no text, no attachments, no
// child result among its ids, every id on the running request's budget). id_child / id_ok are the host's per-id callee answers.
pub fn qualifying_items(states: &[i64], has_delivery: &[i64], has_text: &[i64], has_attachments: &[i64], ends: &[i64],
                        id_child: &[i64], id_ok: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(states.len());
    let mut prev = 0usize;
    for i in 0..states.len() {
        let end = (ends[i].max(0) as usize).min(id_ok.len()).max(prev);
        let mut ok = states[i] == PENDING && has_delivery[i] != 0 && has_text[i] == 0 && has_attachments[i] == 0;
        let mut j = prev;
        while ok && j < end {
            if id_child[j] != 0 || id_ok[j] == 0 { ok = false; }
            j += 1;
        }
        out.push(ok as i64);
        prev = end;
    }
    out
}

// steerDeliveries l68-72: per queue item `action, flag per id` (action 0 untouched, 1 rewritten with the flagged ids,
// 2 dropped). A selected item keeps an id that is neither included nor already delivered.
pub fn queue_rewrite(selected: &[i64], ends: &[i64], included: &[i64], undelivered: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(selected.len() + included.len());
    let mut prev = 0usize;
    for i in 0..selected.len() {
        let end = (ends[i].max(0) as usize).min(included.len()).max(prev);
        let at = out.len();
        out.push(0);
        let mut left = 0i64;
        for j in prev..end {
            let keep = selected[i] == 0 || (included[j] == 0 && undelivered[j] != 0);
            left += keep as i64;
            out.push(keep as i64);
        }
        out[at] = if selected[i] == 0 { 0 } else if left > 0 { 1 } else { 2 };
        prev = end;
    }
    out
}

// acceptSteeredDelivery l127-130: same layout; an item without a delivery list stays, one with a list keeps the ids the
// steer did not carry and is dropped when none are left (an empty list is dropped too).
pub fn accept_rewrite(has_delivery: &[i64], ends: &[i64], in_steer: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(has_delivery.len() + in_steer.len());
    let mut prev = 0usize;
    for i in 0..has_delivery.len() {
        let end = (ends[i].max(0) as usize).min(in_steer.len()).max(prev);
        let at = out.len();
        out.push(0);
        let mut left = 0i64;
        for j in prev..end {
            let keep = in_steer[j] == 0;
            left += keep as i64;
            out.push(keep as i64);
        }
        out[at] = if has_delivery[i] == 0 { 0 } else if left > 0 { 1 } else { 2 };
        prev = end;
    }
    out
}

// holdUnconfirmedSteers l145-148 per steer: 0 skip (no delivery list or delivered), 1 record the unknown attempt and
// hold, 2 hold only (the write handling already marked it unknown)
pub fn hold_steers(status: &[i64], has_delivery: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(status.len());
    for i in 0..status.len() {
        out.push(if has_delivery[i] == 0 || status[i] == DELIVERED { 0 } else if status[i] != UNKNOWN { 1 } else { 2 });
    }
    out
}

// releaseSteers l172-173: 1 per step whose steer is found and still 'sending' (status -1 = no such steer)
pub fn release_pick(status: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(status.len());
    for i in 0..status.len() { out.push((status[i] == SENDING) as i64); }
    out
}

// releaseSteers l174, l178, l183-184: 1 per steer that no step id names, then the kept count (0 = delete the list)
pub fn steers_keep(is_step: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(is_step.len() + 1);
    let mut kept = 0i64;
    for i in 0..is_step.len() {
        let keep = is_step[i] == 0;
        kept += keep as i64;
        out.push(keep as i64);
    }
    out.push(kept);
    out
}

// waitingOf l216: 1 per delegation marked for the batch, finished, not canceled, of the asked turn (turn_ok 1 when any)
pub fn waiting_of(wait: &[i64], canceled: &[i64], running: &[i64], turn_ok: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(wait.len());
    for i in 0..wait.len() {
        out.push((wait[i] != 0 && canceled[i] == 0 && running[i] == 0 && turn_ok[i] != 0) as i64);
    }
    out
}

// queueReady l275-285: 0 no marked delegation (release the timer), 1 wait (turn still running, nothing failed),
// 2 arm the timer, 3 release the timer and queue with 'rule'. live_running = 1 per delegation of the turn that is running and not canceled.
pub fn ready_verdict(marked_status: &[i64], turn_state: i64, live_running: &[i64]) -> i64 {
    if marked_status.is_empty() { return 0; }
    let mut early = false;
    for &s in marked_status { if s == FAILED || s == TIMEOUT { early = true; } }
    if turn_state == 0 && !early { return 1; }
    if !early {
        for &r in live_running { if r != 0 { return 2; } }
    }
    3
}

// queue l294-296: 0 not ended, 1 ended, 2 ended and waiting (failed and the recovery names it). how: rule 0, pending 1
pub fn queue_ended(how: i64, has_last: i64, last_running: i64, last_completed: i64, last_failed: i64, recovery_matches: i64) -> i64 {
    if how != 0 || has_last == 0 || last_running != 0 || last_completed != 0 { return 0; }
    if last_failed != 0 && recovery_matches != 0 { 2 } else { 1 }
}

// queue l298-302: held + 2 * source (0 none, 1 budget hold, 2 ended hold) + 8 * (pass the recovery origin);
// budget_index is the first item the budget holds (-1 none)
pub fn queue_hold(ended: i64, budget_index: i64) -> i64 {
    let source = if budget_index >= 0 { 1 } else if ended != 0 { 2 } else { 0 };
    let origin = (budget_index < 0 && ended == 2) as i64;
    (source != 0) as i64 + 2 * source + 8 * origin
}

// queue l304-305: 1 when a held item was really added
pub fn announce_fresh(held: i64, before: i64, after: i64) -> i64 {
    (held != 0 && after > before) as i64
}

// runEnded l240-244: 0 the turn completed (queueReady), 1 release the session timers (nothing marked), 2 release and queue 'pending'
pub fn run_end_path(turn_completed: i64, marked_count: i64) -> i64 {
    if turn_completed != 0 { 0 } else if marked_count > 0 { 2 } else { 1 }
}

// arm l335-337: delay in ms. turn_ms 0 when the turn has no usable completedAt; marked_ms 0 (NaN or absent) means now
pub fn timer_delay(turn_ms: i64, marked_ms: &[i64], now_ms: i64) -> i64 {
    let mut first = FAR_MS;
    for &m in marked_ms {
        let at = if m == 0 { now_ms } else { m };
        if at < first { first = at; }
    }
    (turn_ms.max(first) + BATCH_WAIT_MS - now_ms).max(0)
}

// expire l347-352: 0 queue with 'rule' and send, 1 no session or closing, 2 nothing marked, 3 the turn is running again
pub fn expire_verdict(has_session: i64, closing: i64, marked_count: i64, turn_state: i64) -> i64 {
    if has_session == 0 || closing != 0 { return 1; }
    if marked_count == 0 { return 2; }
    if turn_state == 0 { return 3; }
    0
}

// afterQueued l330: 1 when the steer and drain calls follow (send and the state is pending)
pub fn drain_after(held: i64, send: i64) -> i64 {
    (send != 0 && held == 0) as i64
}
