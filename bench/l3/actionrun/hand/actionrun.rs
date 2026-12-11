// Lair fc7754176, src/backend/automation/action-runner.ts (pure judgements only). Idiomatic hand Rust; root.pruv follows it.
// The host keeps timers, the slot map, epochs, the settings cache, AbortController, deps, taskOpsExchange, guard,
// changed(), engine IO and every Date call (it passes millisecond numbers). Counts and generations are usize.

const RANGE: i64 = 1_000_000_000_000_000;
const COUNT: usize = 1_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventState { Pending, Waiting, Closed }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptResult { Unchanged, Done, Judge, Human, Retry }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunCause { Time, Resume, Boot, Manual }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunRecord { Ok, Fail, Timeout, Empty }
/// `pump` entry: return, mark the wake (slot.woken = slot.gen), or go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PumpGate { Stop, Mark, Go }
/// `pump` after `openEvent`. `Rewrite*`: a manual pump first drops `nextAt` from the head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadVerdict { NoHead, Interrupted, Hold, WaitDue, Blocked, Launch, RewriteLaunch, RewriteBlocked }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchHead { Aborted, Deliver, Direct }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchTail { DeliverFailed, Aborted, ClaimRun, Run }
/// `settle` branches. `GaveUp`: retries ran out on `deliver-failed` (notice only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettleKind { Closed, Done, Judge, Exhausted, Human, GaveUp, Retry }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComeBack { Pump, Rerun, RerunByPerson }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FinallyPlan { pub pump: bool, pub release_native: bool }
/// The judge lines to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JudgeLines { pub task: bool, pub exhausted: bool, pub start_url: bool, pub read_url: bool, pub read_text: bool, pub first_shot: bool, pub shot: bool, pub failed_step: bool, pub note: bool }
/// The optional fields of a run trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TracePlan { pub failed: bool, pub crashed: bool, pub note: bool, pub first_shot: bool, pub shot: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitPlan { pub save: bool, pub calm: bool, pub closed_cb: bool, pub judge: bool, pub finish: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateSet { pub pending: bool, pub waiting: bool, pub closed: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloseUnsavedPlan { pub rewrite: bool, pub commit: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StopPlan { pub bump_slot: bool, pub close_events: bool, pub close_unsaved: bool }

pub fn retry_later_ms() -> i64 { 5_000 }
pub fn trace_steps() -> usize { 30 }
pub fn manual_cause() -> RunCause { RunCause::Manual }

/// `head.cause ?? 'time'`.
pub fn run_cause(cause: Option<RunCause>) -> RunCause {
    cause.unwrap_or(RunCause::Time)
}

// ---- pump (177-212) ----

pub fn pump_gate(closed: bool, closing: bool, running: bool) -> PumpGate {
    if closed || closing { return PumpGate::Stop; }
    if running { return PumpGate::Mark; }
    PumpGate::Go
}

/// `!commit(id, slot) || slot.waiting`: true means return.
pub fn pump_hold(commit_ok: bool, waiting: bool) -> bool { !commit_ok || waiting }

/// A task without settings or without a task record is skipped.
pub fn pump_ready(has_settings: bool, has_task: bool) -> bool { has_settings && has_task }

/// `head` is the open event's state. A claimed head wins over a waiting one.
pub fn pump_head(head: Option<EventState>, claimed: bool, manual: bool, next_at_ms: Option<i64>, now_ms: i64, blocked: bool) -> HeadVerdict {
    assert!(next_at_ms.is_none_or(|at| at >= 0 && at <= RANGE) && now_ms >= 0 && now_ms <= RANGE);
    let Some(state) = head else { return HeadVerdict::NoHead; };
    if claimed { return HeadVerdict::Interrupted; }
    if state == EventState::Waiting { return HeadVerdict::Hold; }
    let rewrite = manual && next_at_ms.is_some();
    let due = match next_at_ms {
        Some(at) if !rewrite => at,
        _ => 0,
    };
    if due > now_ms { return HeadVerdict::WaitDue; }
    if blocked { return if rewrite { HeadVerdict::RewriteBlocked } else { HeadVerdict::Blocked }; }
    if rewrite { HeadVerdict::RewriteLaunch } else { HeadVerdict::Launch }
}

// ---- arm (215-225) ----

/// None: no timer is set (closed); else the delay `Math.max(0, at - Date.now())`.
pub fn arm_plan(closed: bool, at_ms: i64, now_ms: i64) -> Option<i64> {
    assert!(at_ms >= 0 && at_ms <= RANGE && now_ms >= 0 && now_ms <= RANGE);
    if closed { return None; }
    Some(if at_ms > now_ms { at_ms - now_ms } else { 0 })
}

// ---- launch (228-287) ----

/// No settings or no task record: do not start.
pub fn launch_ready(has_settings: bool, has_task: bool) -> bool { has_settings && has_task }

pub fn launch_head(aborted: bool, closing: bool, has_session: bool, has_deliver_fn: bool) -> LaunchHead {
    if aborted || closing { return LaunchHead::Aborted; }
    if has_session && has_deliver_fn { LaunchHead::Deliver } else { LaunchHead::Direct }
}

/// `delivered` is true when no delivery was asked for.
pub fn launch_tail(delivered: bool, aborted: bool, closing: bool, scheduled: bool) -> LaunchTail {
    if !delivered { return LaunchTail::DeliverFailed; }
    if aborted || closing { return LaunchTail::Aborted; }
    if scheduled { LaunchTail::ClaimRun } else { LaunchTail::Run }
}

/// The outcome (`aborted` is its flag, None without an outcome) is used only when the runner is open,
/// the generation is unchanged and it was not aborted.
pub fn launch_keep(aborted: Option<bool>, closed: bool, gen_now: usize, gen_start: usize) -> bool {
    assert!(gen_now <= COUNT && gen_start <= COUNT);
    aborted == Some(false) && !closed && gen_now == gen_start
}

/// The recorded run result; `unchanged` is recorded as empty.
pub fn run_result(timed_out: bool, res: ScriptResult) -> RunRecord {
    if timed_out { return RunRecord::Timeout; }
    if res == ScriptResult::Retry { return RunRecord::Fail; }
    if res == ScriptResult::Unchanged { return RunRecord::Empty; }
    RunRecord::Ok
}

/// The thrown run is closed only while the runner is open and the generation is unchanged.
pub fn crash_keep(closed: bool, gen_now: usize, gen_start: usize) -> bool {
    assert!(gen_now <= COUNT && gen_start <= COUNT);
    !closed && gen_now == gen_start
}

/// `attempts: event.attempts + 1`.
pub fn crash_attempts(attempts: usize) -> usize {
    assert!(attempts <= COUNT);
    attempts + 1
}

/// The `finally`: pump again (`gen same || missed`), release the native tab (`gen same && !task.enabled`;
/// a missing task is not enabled).
pub fn finally_plan(woken: Option<usize>, gen_now: usize, gen_start: usize, enabled: bool) -> FinallyPlan {
    assert!(woken.is_none_or(|w| w <= COUNT) && gen_now <= COUNT && gen_start <= COUNT);
    let missed = woken == Some(gen_now);
    let same = gen_now == gen_start;
    FinallyPlan { pump: same || missed, release_native: same && !enabled }
}

// ---- settle (289-348) ----

/// `retry` past `retryMax` and not a `deliver-failed` note.
pub fn settle_exhausted(res: ScriptResult, attempts: usize, retry_max: usize, deliver_failed: bool) -> bool {
    assert!(attempts <= COUNT && retry_max <= COUNT);
    res == ScriptResult::Retry && attempts + 1 > retry_max && !deliver_failed
}

pub fn settle_kind(res: ScriptResult, attempts: usize, retry_max: usize, deliver_failed: bool) -> SettleKind {
    assert!(attempts <= COUNT && retry_max <= COUNT);
    if res == ScriptResult::Done { return SettleKind::Done; }
    let exhausted = settle_exhausted(res, attempts, retry_max, deliver_failed);
    if res == ScriptResult::Judge || exhausted { return if exhausted { SettleKind::Exhausted } else { SettleKind::Judge }; }
    if res == ScriptResult::Human { return SettleKind::Human; }
    if res == ScriptResult::Retry { return if attempts + 1 > retry_max { SettleKind::GaveUp } else { SettleKind::Retry }; }
    SettleKind::Closed
}

/// The state the next event is saved in.
pub fn settle_state(kind: SettleKind) -> EventState {
    if kind == SettleKind::Human { return EventState::Waiting; }
    if kind == SettleKind::Retry { return EventState::Pending; }
    EventState::Closed
}

/// Milliseconds until the next attempt, `min(delay * 3 ** (next - 1), 3600) * 1000`.
pub fn retry_after_ms(delay_s: i64, next_attempts: usize) -> i64 {
    assert!(delay_s >= 1 && delay_s <= 3600 && next_attempts >= 1 && next_attempts <= COUNT);
    let mut seconds = delay_s;
    let mut i: usize = 1;
    while i < next_attempts && seconds < 3600 {
        seconds *= 3;
        i += 1;
    }
    if seconds > 3600 { seconds = 3600; }
    seconds * 1000
}

/// `firstShot && firstShot !== shot`.
pub fn first_differs(first: &str, shot: &str) -> bool {
    !first.is_empty() && first != shot
}

/// `recent?.n ?? outcome.steps.length`.
pub fn failed_step_n(recent_n: Option<usize>, steps_len: usize) -> usize {
    recent_n.unwrap_or(steps_len)
}

pub fn judge_mask(exhausted: bool, has_url: bool, has_read: bool, has_read_text: bool, first_diff: bool, has_shot: bool, failed_last: bool, has_note: bool) -> JudgeLines {
    JudgeLines { task: true, exhausted, start_url: has_url, read_url: has_read, read_text: has_read && has_read_text,
        first_shot: first_diff, shot: has_shot, failed_step: failed_last, note: has_note }
}

// ---- runTrace (26-42) ----

/// None: no trace (`done` / `unchanged`).
pub fn trace_plan(res: ScriptResult, last_failed: bool, crashed: bool, has_note: bool, first_diff: bool, has_shot: bool) -> Option<TracePlan> {
    if res == ScriptResult::Unchanged || res == ScriptResult::Done { return None; }
    Some(TracePlan { failed: last_failed, crashed, note: has_note, first_shot: first_diff, shot: has_shot })
}

/// The first index of the steps kept: all of `recent` (Some: its length), else the last 30 of `steps`.
pub fn trace_start(recent: Option<usize>, steps_len: usize) -> usize {
    if recent.is_some() { return 0; }
    if steps_len > 30 { steps_len - 30 } else { 0 }
}

/// The step number: `recent` carries its own `n`, else `index + 1`.
pub fn trace_n(recent_n: Option<usize>, index: usize) -> usize {
    assert!(index <= COUNT);
    match recent_n {
        Some(n) => n,
        None => index + 1,
    }
}

// ---- commit (138-162), closeUnsaved (165-171), stop (350-363), rerun, comeBack (373-384) ----

/// The saves to do: update the event, tell calm (closed and unchanged, runner open), tell the downstream
/// (closed with a result and a callback), hand the judge over (runner open), `finished`.
pub fn commit_plan(has_work: bool, has_event: bool, saved_state: EventState, saved_result: Option<ScriptResult>, has_closed_cb: bool, has_judge: bool, closed: bool, finish: bool) -> CommitPlan {
    if !has_work { return CommitPlan { save: false, calm: false, closed_cb: false, judge: false, finish: false }; }
    let closed_state = has_event && saved_state == EventState::Closed;
    let unchanged = saved_result == Some(ScriptResult::Unchanged);
    CommitPlan { save: has_event, calm: closed_state && unchanged && !closed,
        closed_cb: closed_state && saved_result.is_some() && has_closed_cb, judge: has_judge && !closed, finish }
}

/// The first save failure is reported once.
pub fn commit_report(reported: bool) -> bool { !reported }

/// Rewrite the unsaved event as closed (when its state is in `states`), and commit (the runner is open).
pub fn close_unsaved_plan(has_work: bool, event: Option<EventState>, states: StateSet, closed: bool) -> CloseUnsavedPlan {
    if !has_work { return CloseUnsavedPlan { rewrite: false, commit: false }; }
    let rewrite = match event {
        Some(EventState::Pending) => states.pending,
        Some(EventState::Waiting) => states.waiting,
        Some(EventState::Closed) => states.closed,
        None => false,
    };
    CloseUnsavedPlan { rewrite, commit: !closed }
}

/// `stop`: bump the slot (generation, abort, clear the timer), close the pending events as `stopped` (runner open),
/// `closeUnsaved` (a slot exists). The epoch bump, cache delete and `releaseNative` always happen.
pub fn stop_plan(has_slot: bool, closed: bool) -> StopPlan {
    StopPlan { bump_slot: has_slot, close_events: !closed, close_unsaved: has_slot }
}

/// A generation or epoch counter bump.
pub fn gen_bump(epoch: usize) -> usize {
    assert!(epoch < COUNT);
    epoch + 1
}

/// Rerun the waiting event when it is still the head; `RerunByPerson` also sets `resumed`.
pub fn come_back_verdict(head_id: Option<&str>, waiting_id: Option<&str>, actor_person: bool) -> ComeBack {
    if let (Some(head), Some(waiting)) = (head_id, waiting_id) {
        if head == waiting {
            return if actor_person { ComeBack::RerunByPerson } else { ComeBack::Rerun };
        }
    }
    ComeBack::Pump
}

// ---- smoke folds (bench only) ----

fn lcg(s: i64) -> i64 { (s * 1_103_515_245 + 12_345) % 2_147_483_648 }
fn bit(s: i64, d: i64) -> bool { (s / d) % 2 == 1 }
fn mix(h: i64, v: i64) -> i64 { (h * 31 + v + 1) % 1_000_000_007 }
fn flag(b: bool, w: i64) -> i64 { if b { w } else { 0 } }

fn state_of(k: i64) -> EventState {
    if k == 0 { return EventState::Pending; }
    if k == 1 { return EventState::Waiting; }
    EventState::Closed
}

fn result_of(k: i64) -> ScriptResult {
    if k == 0 { return ScriptResult::Unchanged; }
    if k == 1 { return ScriptResult::Done; }
    if k == 2 { return ScriptResult::Judge; }
    if k == 3 { return ScriptResult::Human; }
    ScriptResult::Retry
}

fn gate_code(g: PumpGate) -> i64 {
    match g { PumpGate::Stop => 0, PumpGate::Mark => 1, PumpGate::Go => 2 }
}

fn head_code(v: HeadVerdict) -> i64 {
    match v {
        HeadVerdict::NoHead => 0, HeadVerdict::Interrupted => 1, HeadVerdict::Hold => 2, HeadVerdict::WaitDue => 3,
        HeadVerdict::Blocked => 4, HeadVerdict::Launch => 5, HeadVerdict::RewriteLaunch => 6, HeadVerdict::RewriteBlocked => 7,
    }
}

fn delay_code(d: Option<i64>) -> i64 {
    match d { Some(ms) => ms, None => -1 }
}

fn kind_code(k: SettleKind) -> i64 {
    match k {
        SettleKind::Closed => 0, SettleKind::Done => 1, SettleKind::Judge => 2, SettleKind::Exhausted => 3,
        SettleKind::Human => 4, SettleKind::GaveUp => 5, SettleKind::Retry => 6,
    }
}

fn state_code(s: EventState) -> i64 {
    match s { EventState::Pending => 0, EventState::Waiting => 1, EventState::Closed => 2 }
}

fn judge_code(j: JudgeLines) -> i64 {
    flag(j.task, 1) + flag(j.exhausted, 2) + flag(j.start_url, 4) + flag(j.read_url, 8) + flag(j.read_text, 16)
        + flag(j.first_shot, 32) + flag(j.shot, 64) + flag(j.failed_step, 128) + flag(j.note, 256)
}

fn trace_code(t: Option<TracePlan>) -> i64 {
    match t {
        Some(p) => 1 + flag(p.failed, 1) + flag(p.crashed, 2) + flag(p.note, 4) + flag(p.first_shot, 8) + flag(p.shot, 16),
        None => 0,
    }
}

fn finally_code(p: FinallyPlan) -> i64 { flag(p.pump, 1) + flag(p.release_native, 2) }

fn commit_code(p: CommitPlan) -> i64 {
    flag(p.save, 1) + flag(p.calm, 2) + flag(p.closed_cb, 4) + flag(p.judge, 8) + flag(p.finish, 16)
}

fn stop_code(p: StopPlan) -> i64 { flag(p.bump_slot, 1) + flag(p.close_events, 2) + flag(p.close_unsaved, 4) }

fn back_code(v: ComeBack) -> i64 {
    match v { ComeBack::Pump => 0, ComeBack::Rerun => 1, ComeBack::RerunByPerson => 2 }
}

fn back_of(head: Option<&str>, first: Option<&str>, second: Option<&str>, none: Option<&str>, waiting: bool, s: i64) -> ComeBack {
    if !waiting { return come_back_verdict(head, none, bit(s, 16384)); }
    if bit(s, 8192) { return come_back_verdict(head, first, bit(s, 16384)); }
    come_back_verdict(head, second, bit(s, 16384))
}

pub fn fold_pump(n: usize, seed: i64) -> i64 {
    assert!(n <= 100_000_000 && seed >= 0 && seed < 2_147_483_648);
    let mut s = seed;
    let mut h: i64 = 7;
    let mut i: usize = 0;
    while i < n {
        s = lcg(s);
        let a = pump_gate(bit(s, 8), bit(s, 16), bit(s, 32));
        let b = pump_hold(bit(s, 64), bit(s, 128));
        let r = pump_ready(bit(s, 256), bit(s, 512));
        s = lcg(s);
        let now = 1_000_000 + (s / 16) % 1000;
        s = lcg(s);
        let next_at = 1_000_000 + (s / 16) % 1000;
        let head = if bit(s, 8) { Some(state_of((s / 32) % 3)) } else { None };
        let due = if bit(s, 256) { Some(next_at) } else { None };
        let c = pump_head(head, bit(s, 16), bit(s, 128), due, now, bit(s, 512));
        let d = arm_plan(bit(s, 1024), next_at, now);
        h = mix(h, gate_code(a) * 64 + flag(b, 32) + flag(r, 16) + head_code(c) + delay_code(d));
        i += 1;
    }
    h
}

pub fn fold_settle(n: usize, seed: i64) -> i64 {
    assert!(n <= 100_000_000 && seed >= 0 && seed < 2_147_483_648);
    let mut s = seed;
    let mut h: i64 = 11;
    let mut i: usize = 0;
    while i < n {
        s = lcg(s);
        let res = result_of((s / 8) % 5);
        let attempts = ((s / 64) % 12) as usize;
        let retry_max = ((s / 1024) % 11) as usize;
        let k = settle_kind(res, attempts, retry_max, bit(s, 16384));
        let st = settle_state(k);
        let after = retry_after_ms(1 + (s / 16384) % 3600, 1 + attempts);
        s = lcg(s);
        let jm = judge_mask(bit(s, 8), bit(s, 16), bit(s, 32), bit(s, 64), bit(s, 128), bit(s, 256), bit(s, 512), bit(s, 1024));
        let tp = trace_plan(res, bit(s, 2048), bit(s, 4096), bit(s, 8192), bit(s, 16384), bit(s, 32768));
        let woken = if bit(s, 65536) { Some(((s / 64) % 4) as usize) } else { None };
        let f = finally_plan(woken, ((s / 256) % 4) as usize, ((s / 1024) % 4) as usize, bit(s, 1048576));
        let saved = if bit(s, 128) { Some(result_of((s / 4096) % 5)) } else { None };
        let cm = commit_plan(bit(s, 8), bit(s, 16), state_of((s / 32) % 3), saved, bit(s, 256), bit(s, 512), bit(s, 1024), bit(s, 2048));
        h = mix(mix(mix(mix(mix(h, kind_code(k) * 8 + state_code(st)), after), judge_code(jm) * 64 + trace_code(tp)), finally_code(f)), commit_code(cm));
        i += 1;
    }
    h
}

/// One M cell: both folds over `n` generated states.
pub fn fold_both(n: usize, seed: i64) -> i64 {
    (fold_pump(n, seed) * 31 + fold_settle(n, seed)) % 1_000_000_007
}

/// One L cell: a long generated event sequence on one task slot (a pump / finish / stop / come-back mix),
/// the slot counters (generation, wake mark, running, waiting) held in locals the way the host holds them.
pub fn fold_sequence(n: usize, seed: i64) -> i64 {
    assert!(n <= 100_000_000 && seed >= 0 && seed < 2_147_483_648);
    let first = Some("e1");
    let second = Some("e2");
    let mut s = seed;
    let mut h: i64 = 13;
    let mut epoch: usize = 0;
    let mut woken: Option<usize> = None;
    let mut run_gen: usize = 0;
    let mut running = false;
    let mut waiting = false;
    let closed = false;
    let mut pumps: usize = 0;
    let mut i: usize = 0;
    while i < n {
        s = lcg(s);
        let op = (s / 8) % 8;
        if running && op >= 5 {
            let plan = finally_plan(woken, epoch, run_gen, bit(s, 4096));
            running = false;
            woken = None;
            if plan.pump { pumps += 1; }
            h = mix(h, 100 + finally_code(plan));
        } else if op == 4 {
            let plan = stop_plan(true, closed);
            epoch = if epoch < 1_000_000 { gen_bump(epoch) } else { 0 };
            h = mix(h, 200 + stop_code(plan));
        } else if op == 3 {
            let v = if bit(s, 4096) { back_of(first, first, second, None, waiting, s) } else { back_of(None, first, second, None, waiting, s) };
            waiting = false;
            if v == ComeBack::Pump { pumps += 1; }
            h = mix(h, 300 + back_code(v));
        } else {
            pumps += 1;
        }
        while pumps > 0 {
            pumps -= 1;
            s = lcg(s);
            let g = pump_gate(closed, bit(s, 8), running);
            if g == PumpGate::Mark {
                woken = Some(epoch);
            } else if g == PumpGate::Go && !pump_hold(bit(s, 16) || bit(s, 32) || bit(s, 64), waiting) && pump_ready(bit(s, 128) || bit(s, 256), true) {
                let head = if bit(s, 512) || bit(s, 1024) { Some(state_of((s / 16384) % 2)) } else { None };
                let due = if bit(s, 65536) { Some(1_000_000 + (s / 256) % 8) } else { None };
                let c = pump_head(head, bit(s, 2048) && bit(s, 4096) && bit(s, 8192), bit(s, 32768), due, 1_000_000 + (s / 1024) % 8, bit(s, 131072) && bit(s, 262144));
                if c == HeadVerdict::Hold { waiting = true; }
                if c == HeadVerdict::Launch || c == HeadVerdict::RewriteLaunch {
                    running = true;
                    run_gen = epoch;
                }
                h = mix(h, 400 + head_code(c));
            }
        }
        i += 1;
    }
    h
}
