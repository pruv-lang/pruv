// Lair ea9c703a, src/backend/automation/action-runner.ts (pure judgements only). Hand Rust shaped as the Pruv port.
// Bytes are u8, positions usize. The host keeps timers, the slot map, epochs, the settings cache, AbortController, deps,
// taskOpsExchange, guard, changed(), engine IO and every Date call (it passes millisecond numbers).
// Codes: event state 0 pending, 1 waiting, 2 closed. Script result 0 unchanged, 1 done, 2 judge, 3 human, 4 retry.
// Run cause 0 time, 1 resume, 2 boot, 3 manual. Run record result 0 ok, 1 fail, 2 timeout.

const RANGE: i64 = 1_000_000_000_000_000;
const COUNT: i64 = 1_000_000_000;

pub fn note_max() -> i64 { 500 }
pub fn retry_later_ms() -> i64 { 5_000 }
pub fn trace_steps() -> i64 { 30 }
pub fn manual_cause() -> i64 { 3 }

/// Line 190 / 238: `head.cause ?? 'time'`.
pub fn run_cause(has_cause: bool, cause: i64) -> i64 {
    assert!(cause >= 0 && cause <= 3);
    if has_cause { cause } else { 0 }
}

/// UTF-16 units one byte adds (copied unchanged from bench/l3/chainstop).
fn unit_width(b: u8) -> i64 {
    if b < 0x80 { 1 } else if b < 0xC0 { 0 } else if b < 0xF0 { 1 } else { 2 }
}

/// `text.slice(0, max_units)`: the UTF-8 byte offset where the cut falls (copied unchanged from bench/l3/chainstop).
pub fn cut_units(text: &str, max_units: i64) -> i64 {
    let s = text.as_bytes();
    let n = s.len();
    assert!(max_units >= 0 && max_units <= COUNT && n <= 100_000_000);
    let mut i: usize = 0;
    let mut units: i64 = 0;
    while i < n {
        let w = unit_width(s[i]);
        if units + w > max_units { return i as i64; }
        units += w;
        i += 1;
    }
    n as i64
}

/// Lines 288 and 38: `note.slice(0, NOTE_MAX)`.
pub fn note_cut(note: &str) -> i64 { cut_units(note, 500) }

// ---- pump (175-210) ----

/// Lines 177-179: 0 return, 1 mark the wake (slot.woken = slot.gen), 2 go on.
pub fn pump_gate(closed: bool, closing: bool, running: bool) -> i64 {
    if closed || closing { return 0; }
    if running { return 1; }
    2
}

/// Line 180: `!commit(id, slot) || slot.waiting`: true means return.
pub fn pump_hold(commit_ok: bool, waiting: bool) -> bool { !commit_ok || waiting }

/// Lines 181-183: a task without settings or without a task record is skipped.
pub fn pump_ready(has_settings: bool, has_task: bool) -> bool { has_settings && has_task }

/// Lines 186-209 after `openEvent`: 0 no head (clear the timer), 1 interrupted (close + failed run record),
/// 2 hold for a human, 3 arm at the due time, 4 blocked cwd: arm later, 5 launch, 6 manual rewrite then launch,
/// 7 manual rewrite then blocked: arm later. A claimed head wins over a waiting one.
pub fn pump_head(has_head: bool, claimed: bool, head_state: i64, manual: bool, has_next_at: bool, next_at_ms: i64, now_ms: i64, blocked: bool) -> i64 {
    assert!(head_state >= 0 && head_state <= 2);
    assert!(next_at_ms >= 0 && next_at_ms <= RANGE && now_ms >= 0 && now_ms <= RANGE);
    if !has_head { return 0; }
    if claimed { return 1; }
    if head_state == 1 { return 2; }
    let rewrite = manual && has_next_at;
    let due = if has_next_at && !rewrite { next_at_ms } else { 0 };
    if due > now_ms { return 3; }
    if blocked { return if rewrite { 7 } else { 4 }; }
    if rewrite { 6 } else { 5 }
}

// ---- arm (213-223) ----

/// -1 no timer is set (closed); else the delay `Math.max(0, at - Date.now())`.
pub fn arm_plan(closed: bool, at_ms: i64, now_ms: i64) -> i64 {
    assert!(at_ms >= 0 && at_ms <= RANGE && now_ms >= 0 && now_ms <= RANGE);
    if closed { return -1; }
    if at_ms > now_ms { at_ms - now_ms } else { 0 }
}

// ---- launch (226-284) ----

/// Lines 230-231: no settings or no task record: do not start.
pub fn launch_ready(has_settings: bool, has_task: bool) -> bool { has_settings && has_task }

/// Lines 248-250: 0 aborted retry outcome, 1 send the delivery first, 2 no delivery.
pub fn launch_head(aborted: bool, closing: bool, has_session: bool, has_deliver_fn: bool) -> i64 {
    if aborted || closing { return 0; }
    if has_session && has_deliver_fn { 1 } else { 2 }
}

/// Lines 250-254 (`delivered` is true when no delivery was asked for): 0 `deliver-failed` retry,
/// 1 aborted retry, 2 mark claimed then run, 3 run.
pub fn launch_tail(delivered: bool, aborted: bool, closing: bool, scheduled: bool) -> i64 {
    if !delivered { return 0; }
    if aborted || closing { return 1; }
    if scheduled { 2 } else { 3 }
}

/// Line 259: the outcome is used only when it exists, the runner is open, the generation is unchanged and it was not aborted.
pub fn launch_keep(has_outcome: bool, closed: bool, gen_now: i64, gen_start: i64, outcome_aborted: bool) -> bool {
    assert!(gen_now >= 0 && gen_now <= COUNT && gen_start >= 0 && gen_start <= COUNT);
    has_outcome && !closed && gen_now == gen_start && !outcome_aborted
}

/// Line 262: `timedOut ? 'timeout' : result === 'retry' ? 'fail' : 'ok'`: 0 ok, 1 fail, 2 timeout.
pub fn run_result(timed_out: bool, res: i64) -> i64 {
    assert!(res >= 0 && res <= 4);
    if timed_out { return 2; }
    if res == 4 { 1 } else { 0 }
}

/// Line 267: the thrown run is closed only while the runner is open and the generation is unchanged.
pub fn crash_keep(closed: bool, gen_now: i64, gen_start: i64) -> bool {
    assert!(gen_now >= 0 && gen_now <= COUNT && gen_start >= 0 && gen_start <= COUNT);
    !closed && gen_now == gen_start
}

/// Line 269: `attempts: event.attempts + 1`.
pub fn crash_attempts(attempts: i64) -> i64 {
    assert!(attempts >= 0 && attempts <= COUNT);
    attempts + 1
}

/// Lines 276-279 of the `finally`: bit 0 pump again (`gen same || missed`), bit 1 release the native tab
/// (`gen same && !task.enabled`; a missing task is not enabled).
pub fn finally_plan(has_woken: bool, woken: i64, gen_now: i64, gen_start: i64, enabled: bool) -> i64 {
    assert!(woken >= 0 && woken <= COUNT && gen_now >= 0 && gen_now <= COUNT && gen_start >= 0 && gen_start <= COUNT);
    let missed = has_woken && woken == gen_now;
    let same = gen_now == gen_start;
    let mut mask: i64 = 0;
    if same || missed { mask += 1; }
    if same && !enabled { mask += 2; }
    mask
}

// ---- settle (286-345) ----

/// Line 297: `retry` past `retryMax` and not a `deliver-failed` note.
pub fn settle_exhausted(res: i64, attempts: i64, retry_max: i64, deliver_failed: bool) -> bool {
    assert!(res >= 0 && res <= 4 && attempts >= 0 && attempts <= COUNT && retry_max >= 0 && retry_max <= COUNT);
    res == 4 && attempts + 1 > retry_max && !deliver_failed
}

/// Lines 298-341: 0 closed as it is, 1 done, 2 judge, 3 judge after the retries ran out, 4 human wait,
/// 5 retries ran out on `deliver-failed` (notice only), 6 retry later.
pub fn settle_kind(res: i64, attempts: i64, retry_max: i64, deliver_failed: bool) -> i64 {
    assert!(res >= 0 && res <= 4 && attempts >= 0 && attempts <= COUNT && retry_max >= 0 && retry_max <= COUNT);
    if res == 1 { return 1; }
    let exhausted = settle_exhausted(res, attempts, retry_max, deliver_failed);
    if res == 2 || exhausted { return if exhausted { 3 } else { 2 }; }
    if res == 3 { return 4; }
    if res == 4 { return if attempts + 1 > retry_max { 5 } else { 6 }; }
    0
}

/// Lines 324, 337: the state the next event is saved in: 0 pending, 1 waiting, 2 closed.
pub fn settle_state(kind: i64) -> i64 {
    assert!(kind >= 0 && kind <= 6);
    if kind == 4 { return 1; }
    if kind == 6 { return 0; }
    2
}

/// Lines 336-339: milliseconds until the next attempt, `min(delay * 3 ** (next - 1), 3600) * 1000`.
pub fn retry_after_ms(delay_s: i64, next_attempts: i64) -> i64 {
    assert!(delay_s >= 1 && delay_s <= 3600 && next_attempts >= 1 && next_attempts <= COUNT);
    let mut seconds = delay_s;
    let mut i: i64 = 1;
    while i < next_attempts && seconds < 3600 {
        seconds *= 3;
        i += 1;
    }
    if seconds > 3600 { seconds = 3600; }
    seconds * 1000
}

/// Line 316 (and 39): `firstShot && firstShot !== shot`.
pub fn first_differs(first: &str, shot: &str) -> bool {
    !first.is_empty() && first != shot
}

/// Line 318: `recent?.n ?? outcome.steps.length`.
pub fn failed_step_n(has_recent_last: bool, recent_n: i64, steps_len: i64) -> i64 {
    assert!(recent_n >= 0 && recent_n <= COUNT && steps_len >= 0 && steps_len <= COUNT);
    if has_recent_last { recent_n } else { steps_len }
}

/// Lines 311-319: the judge lines to write, as a mask: 1 task name (always), 2 retry exhausted, 4 start url,
/// 8 read url, 16 read text, 32 first shot, 64 shot, 128 failed step, 256 note.
pub fn judge_mask(exhausted: bool, has_url: bool, has_read: bool, has_read_text: bool, first_diff: bool, has_shot: bool, failed_last: bool, has_note: bool) -> i64 {
    let mut mask: i64 = 1;
    if exhausted { mask += 2; }
    if has_url { mask += 4; }
    if has_read { mask += 8; }
    if has_read && has_read_text { mask += 16; }
    if first_diff { mask += 32; }
    if has_shot { mask += 64; }
    if failed_last { mask += 128; }
    if has_note { mask += 256; }
    mask
}

// ---- runTrace (27-42) ----

/// Lines 28-41: -1 no trace (`done` / `unchanged`); else a mask of the optional fields: 1 failed, 2 crashed,
/// 4 note, 8 firstShot, 16 shot.
pub fn trace_plan(res: i64, last_failed: bool, crashed: bool, has_note: bool, first_diff: bool, has_shot: bool) -> i64 {
    assert!(res >= 0 && res <= 4);
    if res == 0 || res == 1 { return -1; }
    let mut mask: i64 = 0;
    if last_failed { mask += 1; }
    if crashed { mask += 2; }
    if has_note { mask += 4; }
    if first_diff { mask += 8; }
    if has_shot { mask += 16; }
    mask
}

/// Line 29: the first index of the steps kept: all of `recent`, else the last 30 of `steps`.
pub fn trace_start(has_recent: bool, steps_len: i64) -> i64 {
    assert!(steps_len >= 0 && steps_len <= COUNT);
    if has_recent { return 0; }
    if steps_len > 30 { steps_len - 30 } else { 0 }
}

/// Line 29: the step number: `recent` carries its own `n`, else `index + 1`.
pub fn trace_n(has_recent: bool, recent_n: i64, index: i64) -> i64 {
    assert!(recent_n >= 0 && recent_n <= COUNT && index >= 0 && index <= COUNT);
    if has_recent { recent_n } else { index + 1 }
}

// ---- commit (137-160), closeUnsaved (163-168), stop (347-360), rerun, comeBack (370-381) ----

/// Lines 141-151: the saves to do, as a mask: 1 update the event, 2 tell the downstream (closed with a result and a callback),
/// 4 hand the judge over (not when closed), 8 `finished`. 0 when there is no unsaved work.
pub fn commit_plan(has_work: bool, has_event: bool, saved_state: i64, saved_has_result: bool, has_closed_cb: bool, has_judge: bool, closed: bool, finish: bool) -> i64 {
    assert!(saved_state >= 0 && saved_state <= 2);
    if !has_work { return 0; }
    let mut mask: i64 = 0;
    if has_event {
        mask += 1;
        if saved_state == 2 && saved_has_result && has_closed_cb { mask += 2; }
    }
    if has_judge && !closed { mask += 4; }
    if finish { mask += 8; }
    mask
}

/// Line 153: the first save failure is reported once.
pub fn commit_report(reported: bool) -> bool { !reported }

/// Lines 164-168: bit 0 rewrite the unsaved event as closed (no nextAt, no result; its state is in `state_mask`),
/// bit 1 commit (the runner is open). 0 when there is no unsaved work.
pub fn close_unsaved_plan(has_work: bool, has_event: bool, event_state: i64, state_mask: i64, closed: bool) -> i64 {
    assert!(event_state >= 0 && event_state <= 2 && state_mask >= 0 && state_mask <= 7);
    if !has_work { return 0; }
    let mut mask: i64 = 0;
    if has_event && (state_mask / (if event_state == 0 { 1 } else if event_state == 1 { 2 } else { 4 })) % 2 == 1 { mask += 1; }
    if !closed { mask += 2; }
    mask
}

/// Lines 351-359: bit 0 bump the slot (generation, abort, clear the timer, `closeUnsaved`), bit 1 close the pending events
/// as `stopped` (the runner is open), bit 2 `closeUnsaved` (a slot exists). The epoch bump, cache delete and `releaseNative` always happen.
pub fn stop_plan(has_slot: bool, closed: bool) -> i64 {
    let mut mask: i64 = 0;
    if has_slot { mask += 1; }
    if !closed { mask += 2; }
    if has_slot { mask += 4; }
    mask
}

/// Lines 351, 353: a generation or epoch counter bump.
pub fn gen_bump(epoch: i64) -> i64 {
    assert!(epoch >= 0 && epoch < COUNT);
    epoch + 1
}

/// Lines 371-378: 0 pump, 1 rerun the waiting event, 2 rerun it with `resumed` (the actor is a person).
pub fn come_back_verdict(has_head: bool, head_id: &str, has_waiting: bool, waiting_id: &str, actor_person: bool) -> i64 {
    if has_head && has_waiting && head_id == waiting_id {
        if actor_person { 2 } else { 1 }
    } else {
        0
    }
}

// ---- smoke folds (bench only) ----

fn lcg(s: i64) -> i64 { (s * 1_103_515_245 + 12_345) % 2_147_483_648 }
fn bit(s: i64, d: i64) -> bool { (s / d) % 2 == 1 }
fn mix(h: i64, v: i64) -> i64 { (h * 31 + v + 1) % 1_000_000_007 }

pub fn fold_pump(n: i64, seed: i64) -> i64 {
    assert!(n >= 0 && n <= 100_000_000 && seed >= 0 && seed < 2_147_483_648);
    let mut s = seed;
    let mut h: i64 = 7;
    let mut i: i64 = 0;
    while i < n {
        s = lcg(s);
        let a = pump_gate(bit(s, 8), bit(s, 16), bit(s, 32));
        let b = pump_hold(bit(s, 64), bit(s, 128));
        let r = pump_ready(bit(s, 256), bit(s, 512));
        s = lcg(s);
        let now = 1_000_000 + (s / 16) % 1000;
        s = lcg(s);
        let next_at = 1_000_000 + (s / 16) % 1000;
        let c = pump_head(bit(s, 8), bit(s, 16), (s / 32) % 3, bit(s, 128), bit(s, 256), next_at, now, bit(s, 512));
        let d = arm_plan(bit(s, 1024), next_at, now);
        h = mix(h, a * 64 + if b { 32 } else { 0 } + if r { 16 } else { 0 } + c + d);
        i += 1;
    }
    h
}

pub fn fold_settle(n: i64, seed: i64) -> i64 {
    assert!(n >= 0 && n <= 100_000_000 && seed >= 0 && seed < 2_147_483_648);
    let mut s = seed;
    let mut h: i64 = 11;
    let mut i: i64 = 0;
    while i < n {
        s = lcg(s);
        let res = (s / 8) % 5;
        let attempts = (s / 64) % 12;
        let retry_max = (s / 1024) % 11;
        let k = settle_kind(res, attempts, retry_max, bit(s, 16384));
        let st = settle_state(k);
        let after = retry_after_ms(1 + (s / 16384) % 3600, 1 + attempts);
        s = lcg(s);
        let jm = judge_mask(bit(s, 8), bit(s, 16), bit(s, 32), bit(s, 64), bit(s, 128), bit(s, 256), bit(s, 512), bit(s, 1024));
        let tp = trace_plan(res, bit(s, 2048), bit(s, 4096), bit(s, 8192), bit(s, 16384), bit(s, 32768));
        let f = finally_plan(bit(s, 65536), (s / 64) % 4, (s / 256) % 4, (s / 1024) % 4, bit(s, 1048576));
        let cm = commit_plan(bit(s, 8), bit(s, 16), (s / 32) % 3, bit(s, 128), bit(s, 256), bit(s, 512), bit(s, 1024), bit(s, 2048));
        h = mix(mix(mix(mix(mix(h, k * 8 + st), after), jm * 64 + tp + 1), f), cm);
        i += 1;
    }
    h
}

/// One M cell: both folds over `n` generated states.
pub fn fold_both(n: i64, seed: i64) -> i64 {
    (fold_pump(n, seed) * 31 + fold_settle(n, seed)) % 1_000_000_007
}

/// One L cell: a long generated event sequence on one task slot (a pump / finish / stop / come-back mix),
/// the slot counters (generation, wake mark, running, waiting) held in locals the way the host holds them.
pub fn fold_sequence(n: i64, seed: i64) -> i64 {
    assert!(n >= 0 && n <= 100_000_000 && seed >= 0 && seed < 2_147_483_648);
    let mut s = seed;
    let mut h: i64 = 13;
    let mut epoch: i64 = 0;
    let mut woken: i64 = 0;
    let mut has_woken = false;
    let mut run_gen: i64 = 0;
    let mut running = false;
    let mut waiting = false;
    let closed = false;
    let mut pumps: i64 = 0;
    let mut i: i64 = 0;
    while i < n {
        s = lcg(s);
        let op = (s / 8) % 8;
        if running && op >= 5 {
            let plan = finally_plan(has_woken, woken, epoch, run_gen, bit(s, 4096));
            running = false;
            has_woken = false;
            if plan % 2 == 1 { pumps += 1; }
            h = mix(h, 100 + plan);
        } else if op == 4 {
            let plan = stop_plan(true, closed);
            epoch = if epoch < 1_000_000 { gen_bump(epoch) } else { 0 };
            h = mix(h, 200 + plan);
        } else if op == 3 {
            let v;
            if bit(s, 8192) {
                v = come_back_verdict(bit(s, 4096), "e1", waiting, "e1", bit(s, 16384));
            } else {
                v = come_back_verdict(bit(s, 4096), "e1", waiting, "e2", bit(s, 16384));
            }
            waiting = false;
            if v == 0 { pumps += 1; }
            h = mix(h, 300 + v);
        } else {
            pumps += 1;
        }
        while pumps > 0 {
            pumps -= 1;
            s = lcg(s);
            let g = pump_gate(closed, bit(s, 8), running);
            if g == 1 {
                woken = epoch;
                has_woken = true;
            } else if g == 2 && !pump_hold(bit(s, 16) || bit(s, 32) || bit(s, 64), waiting) && pump_ready(bit(s, 128) || bit(s, 256), true) {
                let c = pump_head(bit(s, 512) || bit(s, 1024), bit(s, 2048) && bit(s, 4096) && bit(s, 8192), (s / 16384) % 2, bit(s, 32768), bit(s, 65536), 1_000_000 + (s / 256) % 8, 1_000_000 + (s / 1024) % 8, bit(s, 131072) && bit(s, 262144));
                if c == 2 { waiting = true; }
                if c == 5 || c == 6 {
                    running = true;
                    run_gen = epoch;
                }
                h = mix(h, 400 + c);
            }
        }
        i += 1;
    }
    h
}
