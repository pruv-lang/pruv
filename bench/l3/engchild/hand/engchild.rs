// LMAP-UB hand Rust: the decision half of Lair 5144fa1c7 src/backend/engine-children.ts as a state-transition table.
// The module state (counts, generation, install / update jobs, reservation per engine, the terminal holds, the run counter)
// is passed in and returned; the host keeps the globals, the listener set, spawn / child events, AbortSignal / timers,
// the folder list of the win32 node launcher, and every text (WireError, labels). Bytes are walked as u8 with usize
// positions, never widened to i64 (LMAPHE-S1). Job ids are non-empty (the host makes uuids): KD-1 in README.md.
#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine { Codex, Claude, Grok, Opencode, Kiro, Qwen, Agy, Gemini, Copilot, Cursor }

/// Per-engine record: `counts`, `generation`, `installJob`, `updateJob`, `updateReserved`.
#[derive(Clone)]
pub struct EngState { pub count: usize, pub generation: u64, pub install_job: Option<String>, pub update_job: Option<String>, pub reserved: bool }
/// One `terminalHolds` row (Map insertion order is the Vec order).
#[derive(Clone)]
pub struct Hold { pub session: String, pub engine: Engine, pub runs: Vec<u64> }
pub struct Counts { pub requests: usize, pub terminals: usize }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gate { Free, Installing, Updating }
pub struct Next { pub state: EngState, pub ok: bool }
/// A count change the host applies and then notifies the engine of (listener calls, in this order).
pub struct Delta { pub engine: Engine, pub up: usize, pub down: usize }
pub struct HoldOut { pub holds: Vec<Hold>, pub delta: Vec<Delta>, pub gate: Gate }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StartCode { Eacces, Enoent, Etxtbsy, Ebusy, Eperm, Enoexec, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Retry { Return, Rethrow, Stopped, Wait }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Again { Stopped, Second }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Last { Return, Failed, Rethrow }

/// `updateReserved || updateJob` picks the updating text over the installing one.
fn updating(state: &EngState) -> bool {
    state.reserved || state.update_job.is_some()
}

fn gate_error(state: &EngState) -> Gate {
    if updating(state) { Gate::Updating } else { Gate::Installing }
}

/// engineChildCounts: terminals = run-set sizes of this engine's holds; requests = max(0, count - terminals).
pub fn child_counts(state: &EngState, holds: &[Hold], engine: Engine) -> Counts {
    let mut terminals: usize = 0;
    for held in holds {
        if held.engine == engine && terminals < 1099511627775 {
            terminals += held.runs.len();
        }
    }
    let requests = if state.count > terminals { state.count - terminals } else { 0 };
    Counts { requests, terminals }
}

/// engineLocked: an install job or a reservation holds the lock.
pub fn locked(state: &EngState) -> bool {
    state.install_job.is_some() || state.reserved
}

/// engineInstallOnlyJob: the install job unless an update job owns the lock.
pub fn install_only_job(state: &EngState) -> Option<String> {
    if state.update_job.is_some() { None } else { state.install_job.clone() }
}

/// assertEngineFree: the install check context passes; an install job or a leftover install refuses.
pub fn free_gate(state: &EngState, leftover: bool, in_check: bool) -> Gate {
    if in_check {
        return Gate::Free;
    }
    if state.install_job.is_some() || leftover {
        return gate_error(state);
    }
    Gate::Free
}

/// assertEngineOpenable: the free gate, then a running update (outside the check context) refuses.
pub fn openable_gate(state: &EngState, leftover: bool, in_check: bool) -> Gate {
    let free = free_gate(state, leftover, in_check);
    if free != Gate::Free {
        return free;
    }
    if state.update_job.is_some() && !in_check {
        return gate_error(state);
    }
    Gate::Free
}

/// reserveEngineUpdate: false when already reserved.
pub fn reserve(state: &EngState) -> Next {
    if state.reserved {
        return Next { state: state.clone(), ok: false };
    }
    let mut next = state.clone();
    next.reserved = true;
    Next { state: next, ok: true }
}

/// releaseEngineUpdate.
pub fn release_update(state: &EngState) -> EngState {
    let mut next = state.clone();
    next.reserved = false;
    next
}

/// beginEngineInstall: the job, and a new generation number.
pub fn begin_install(state: &EngState, job: &str) -> EngState {
    let mut next = state.clone();
    next.install_job = Some(job.to_string());
    next.generation += 1;
    next
}

/// endEngineInstall: clear only the matching job id (install and update separately).
pub fn end_install(state: &EngState, job: &str) -> EngState {
    let mut next = state.clone();
    if next.install_job.as_deref() == Some(job) {
        next.install_job = None;
    }
    if next.update_job.as_deref() == Some(job) {
        next.update_job = None;
    }
    next
}

/// beginEngineUpdateIfIdle: children, another install job or a leftover install refuse; else begin the install and own it as an update.
pub fn begin_update_if_idle(state: &EngState, job: &str, leftover: bool) -> Next {
    if state.count > 0 || state.install_job.is_some() || leftover {
        return Next { state: state.clone(), ok: false };
    }
    let mut next = begin_install(state, job);
    next.update_job = Some(job.to_string());
    Next { state: next, ok: true }
}

/// trackEngineProcess, up: a spawned child counts.
pub fn track_start(state: &EngState) -> EngState {
    let mut next = state.clone();
    next.count += 1;
    next
}

/// trackEngineProcess, finish: counts down once per child (`done` is the host's per-child flag); ok = changed (notify).
pub fn track_finish(state: &EngState, done: bool) -> Next {
    if done {
        return Next { state: state.clone(), ok: false };
    }
    let mut next = state.clone();
    next.count = if next.count > 0 { next.count - 1 } else { 0 };
    Next { state: next, ok: true }
}

fn copy_hold(held: &Hold) -> Hold {
    Hold { session: held.session.clone(), engine: held.engine, runs: held.runs.clone() }
}

/// holdEngineTerminal after the host took the run number: the gate (a refusal changes nothing), a hold under another
/// engine is released first (its runs go down), then the run joins the session's hold (a re-held session keeps its slot,
/// a released one moves to the end) and the engine's count goes up by one.
pub fn hold_terminal(state: &EngState, leftover: bool, in_check: bool, holds: &[Hold], session: &str, engine: Engine, run: u64) -> HoldOut {
    let gate = openable_gate(state, leftover, in_check);
    let mut out: Vec<Hold> = Vec::with_capacity(holds.len() + 1);
    let mut delta: Vec<Delta> = Vec::new();
    if gate != Gate::Free {
        for held in holds {
            out.push(copy_hold(held));
        }
        return HoldOut { holds: out, delta, gate };
    }
    let mut placed = false;
    for held in holds {
        if held.session == session {
            if held.engine == engine {
                let mut runs = held.runs.clone();
                runs.push(run);
                out.push(Hold { session: held.session.clone(), engine, runs });
                placed = true;
            } else {
                delta.push(Delta { engine: held.engine, up: 0, down: held.runs.len() });
            }
        } else {
            out.push(copy_hold(held));
        }
    }
    if !placed {
        out.push(Hold { session: session.to_string(), engine, runs: vec![run] });
    }
    delta.push(Delta { engine, up: 1, down: 0 });
    HoldOut { holds: out, delta, gate }
}

/// releaseEngineTerminal: no hold = nothing; no run = all its runs; a run = that run only (a late stop of an earlier
/// run is skipped); an emptied hold is deleted.
pub fn release_terminal(holds: &[Hold], session: &str, has_run: bool, run: u64) -> HoldOut {
    let mut out: Vec<Hold> = Vec::with_capacity(holds.len());
    let mut delta: Vec<Delta> = Vec::new();
    for held in holds {
        if held.session != session {
            out.push(copy_hold(held));
        } else if !has_run {
            delta.push(Delta { engine: held.engine, up: 0, down: held.runs.len() });
        } else {
            let mut runs: Vec<u64> = Vec::with_capacity(held.runs.len());
            let mut found = false;
            for &r in &held.runs {
                if r == run && !found {
                    found = true;
                } else {
                    runs.push(r);
                }
            }
            if found {
                delta.push(Delta { engine: held.engine, up: 0, down: 1 });
                if !runs.is_empty() {
                    out.push(Hold { session: held.session.clone(), engine: held.engine, runs });
                }
            } else {
                out.push(copy_hold(held));
            }
        }
    }
    HoldOut { holds: out, delta, gate: Gate::Free }
}

/// START_FAILURE_CODES as a fixed table compared directly.
pub fn start_code(code: &str) -> StartCode {
    match code {
        "EACCES" => StartCode::Eacces,
        "ENOENT" => StartCode::Enoent,
        "ETXTBSY" => StartCode::Etxtbsy,
        "EBUSY" => StartCode::Ebusy,
        "EPERM" => StartCode::Eperm,
        "ENOEXEC" => StartCode::Enoexec,
        _ => StartCode::Other,
    }
}

/// engineStartFailure: a WireError is left alone; only a string `code` in the table is a start failure.
pub fn start_failure(is_wire: bool, code: Option<&str>) -> bool {
    if is_wire {
        return false;
    }
    match code {
        Some(c) => start_code(c) != StartCode::Other,
        None => false,
    }
}

/// startEngine, first attempt: a pid returns; an error outside the table is rethrown; an aborted signal stops;
/// else wait two seconds.
pub fn first_attempt(started: bool, failure: bool, aborted: bool) -> Retry {
    if started {
        return Retry::Return;
    }
    if !failure {
        return Retry::Rethrow;
    }
    if aborted {
        return Retry::Stopped;
    }
    Retry::Wait
}

/// startEngine, after the two-second race: an abort stops, else the second attempt runs.
pub fn after_wait(aborted: bool) -> Again {
    if aborted { Again::Stopped } else { Again::Second }
}

/// startEngine, second attempt: a pid returns; a table error becomes the start failure, any other is rethrown.
pub fn second_attempt(started: bool, failure: bool) -> Last {
    if started {
        return Last::Return;
    }
    if failure { Last::Failed } else { Last::Rethrow }
}

/// spawnEngine's win32 launcher test: an ACP engine started from a .js / .cjs / .mjs file (ASCII case-insensitive) runs under node.exe.
pub fn needs_node(win32: bool, acp: bool, command: &str) -> bool {
    if !win32 || !acp {
        return false;
    }
    let b = command.as_bytes();
    let n = b.len();
    if n < 3 || b[n - 1].to_ascii_lowercase() != b's' || b[n - 2].to_ascii_lowercase() != b'j' {
        return false;
    }
    let c = b[n - 3];
    if c == b'.' {
        return true;
    }
    n >= 4 && b[n - 4] == b'.' && (c.to_ascii_lowercase() == b'c' || c.to_ascii_lowercase() == b'm')
}

/// The first folder (host order: command dir, PATH split on ';', four dirs up) whose node.exe the host found.
pub fn node_pick(present: &[bool]) -> Option<usize> {
    let mut i: usize = 0;
    while i < present.len() {
        if present[i] {
            return Some(i);
        }
        i += 1;
    }
    None
}
