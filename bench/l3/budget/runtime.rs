use std::collections::{HashMap, HashSet};
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    Start,
    Wait,
    End,
}
pub struct RunInput {
    kind: Change,
    key: String,
    waiting: bool,
}
fn update_run(runs: &mut HashMap<String, bool>, event: &RunInput) -> bool {
    match event.kind {
        Change::Start => {
            runs.insert(event.key.clone(), false);
            true
        }
        Change::Wait => match runs.get_mut(&event.key) {
            Some(v) if *v != event.waiting => {
                *v = event.waiting;
                true
            }
            _ => false,
        },
        Change::End => runs.remove(&event.key).is_some(),
    }
}
fn run_state(runs: &HashMap<String, bool>, changed: bool) -> Runs {
    let mut consuming = false;
    for waiting in runs.values() {
        if !waiting {
            consuming = true
        }
    }
    Runs {
        changed,
        any: !runs.is_empty(),
        consuming,
    }
}
fn first_activity(seen: &mut HashSet<String>, key: &str) -> bool {
    seen.insert(key.to_owned())
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    CancelRecovery,
    StopMain,
    StopDelegation,
    StopAttachedTurns,
    HoldQueued,
    Save,
    Changed,
    Announce,
    CarryHeld,
    DropHeld,
    Queue,
    Release,
    Wake,
}
pub struct Call {
    kind: Action,
    id: i64,
    reason: Option<Counter>,
}
fn action(kind: Action) -> Call {
    Call {
        kind,
        id: 0,
        reason: None,
    }
}
pub fn actions(f: &Effects, ids: &[i64]) -> Vec<Call> {
    use Action::*;
    let mut out = Vec::new();
    if f.drop_held {
        out.push(action(DropHeld))
    }
    if f.save {
        out.push(action(Save))
    }
    if f.changed && f.release {
        out.push(action(Changed))
    }
    if f.halt {
        out.push(action(CancelRecovery));
        out.push(action(StopMain));
        for &id in ids {
            out.push(Call {
                kind: StopDelegation,
                id,
                reason: None,
            })
        }
        out.push(action(StopAttachedTurns));
        out.push(action(HoldQueued));
        out.push(action(Save));
        out.push(action(Changed));
        out.push(action(Announce));
    }
    if f.changed && !f.release {
        out.push(action(Changed))
    }
    if let Some(id) = f.carry {
        out.push(Call {
            kind: CarryHeld,
            id,
            reason: None,
        })
    }
    if f.queue.is_some() {
        out.push(Call {
            kind: Queue,
            id: 0,
            reason: f.queue,
        })
    }
    if f.release {
        out.push(action(Release))
    }
    if f.wake {
        out.push(action(Wake))
    }
    out
}
fn note_tool(turns: &mut HashMap<String, HashSet<String>>, turn: &str, key: &str) -> bool {
    if let Some(seen) = turns.get_mut(turn) {
        return first_activity(seen, key);
    }
    let mut seen = HashSet::new();
    let fresh = first_activity(&mut seen, key);
    turns.insert(turn.to_owned(), seen);
    fresh
}
fn forget_turn(turns: &mut HashMap<String, HashSet<String>>, turn: &str) {
    turns.remove(turn);
}
pub fn stopped_ids(f: &Effects, ids: &[i64]) -> Vec<i64> {
    if f.halt {
        ids.to_vec()
    } else {
        Vec::new()
    }
}
