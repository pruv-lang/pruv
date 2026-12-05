// LMAP-FD hand Rust: Lair 67a8cfa4 src/backend/delegation/usage.ts (decision half) written as a Rust programmer would:
// per-field i64 columns (README "Entries"), slot-index grouping in first-seen order, flat per-slot sum columns,
// micro-dollar costs. The host reads the records, resolves `attemptAccount`, and assembles the result objects.
// Copied unchanged: `copied_turn` (bench/l3/threadslot/hand), `is_running` + turn status fns (bench/l3/sesswait/hand),
// `attempt_live` (bench/l3/delrestore/hand). Same pub fns in the same order as root.pruv.

// delegation / attempt status codes (delrestore): running 0, completed 1, ..., preparing 7
const RUNNING: i64 = 0;
const COMPLETED: i64 = 1;
const PREPARING: i64 = 7;
// mode codes: other 0, write 1, command 2
const WRITE: i64 = 1;
const COMMAND: i64 = 2;
// per-slot widths of usage_sum and cost_sum
const USAGE_W: usize = 7;
const COST_W: usize = 4;

// ---------------------------------------------------------------- copied: threadslot copiedTurn
pub fn copied_turn(has_copied_from: bool, has_imported: bool) -> bool {
    has_copied_from || has_imported
}

// ---------------------------------------------------------------- copied: sesswait RUNNING.has(status)
fn turn_running() -> i64 {
    0
}

fn turn_waiting_approval() -> i64 {
    1
}

fn turn_stopping() -> i64 {
    2
}

pub fn is_running(status: i64) -> bool {
    status == turn_running() || status == turn_waiting_approval() || status == turn_stopping()
}

// ---------------------------------------------------------------- copied: delrestore attemptLive
pub fn attempt_live(status: i64) -> bool {
    status == PREPARING || status == RUNNING
}

// ---------------------------------------------------------------- usageExecutions (l18)
// `ran` (l20): worker started, usage, a cost, any engine model, or completed
fn ran(started: i64, usage: i64, costed: i64, models: i64, status: i64) -> bool {
    started != 0 || usage != 0 || costed != 0 || models > 0 || status == COMPLETED
}

// command: none; write: a 0/1 flag per attempt (not live and ran); else one flag for the item (not running). The host
// lists each attempt's / the item's priorUsage before its flag.
pub fn executions_of(mode: i64, item_status: i64, att_status: &[i64], att_started: &[i64], att_usage: &[i64],
                     att_cost: &[i64], att_models: &[i64]) -> Vec<i64> {
    if mode == COMMAND {
        return Vec::new();
    }
    if mode == WRITE {
        let mut out = Vec::with_capacity(att_status.len());
        for i in 0..att_status.len() {
            out.push((!attempt_live(att_status[i]) && ran(att_started[i], att_usage[i], att_cost[i], att_models[i], att_status[i])) as i64);
        }
        return out;
    }
    vec![(item_status != RUNNING) as i64]
}

// ---------------------------------------------------------------- delegationUsageTotal (l44)
pub fn has_total(mode: i64) -> bool {
    mode != COMMAND
}

// ---------------------------------------------------------------- addUsage tokens (l29) / addUsageRow (l78)
// per slot [count, known, input, cached, output, cw present, cw sum]; slot -1 skips the row; a reset row replaces its
// slot (`rows.set(engine, { ...saved })`)
pub fn usage_sum(slots: &[i64], nslots: i64, reset: &[i64], count: &[i64], known: &[i64], input: &[i64], cached: &[i64],
                 output: &[i64], has_cw: &[i64], cw: &[i64]) -> Vec<i64> {
    let mut acc = vec![0i64; nslots as usize * USAGE_W];
    for i in 0..slots.len() {
        let s = slots[i];
        if s < 0 {
            continue;
        }
        let b = s as usize * USAGE_W;
        if reset[i] != 0 {
            acc[b] = count[i];
            acc[b + 1] = known[i];
            acc[b + 2] = input[i];
            acc[b + 3] = cached[i];
            acc[b + 4] = output[i];
            acc[b + 5] = has_cw[i];
            acc[b + 6] = cw[i];
        } else {
            acc[b] += count[i];
            acc[b + 1] += known[i];
            acc[b + 2] += input[i];
            acc[b + 3] += cached[i];
            acc[b + 4] += output[i];
            if has_cw[i] != 0 {
                acc[b + 5] = 1;
                acc[b + 6] += cw[i];
            }
        }
    }
    acc
}

// ---------------------------------------------------------------- addUsage / addUsageRow cost (micro-dollars)
// per slot [cost present, micros, costKnown present, costKnown]
pub fn cost_sum(slots: &[i64], nslots: i64, reset: &[i64], has_cost: &[i64], micros: &[i64], has_ck: &[i64], ck: &[i64]) -> Vec<i64> {
    let mut acc = vec![0i64; nslots as usize * COST_W];
    for i in 0..slots.len() {
        let s = slots[i];
        if s < 0 {
            continue;
        }
        let b = s as usize * COST_W;
        if reset[i] != 0 {
            acc[b] = has_cost[i];
            acc[b + 1] = micros[i];
            acc[b + 2] = has_ck[i];
            acc[b + 3] = ck[i];
        } else {
            if has_cost[i] != 0 {
                acc[b] = 1;
                acc[b + 1] += micros[i];
            }
            if has_ck[i] != 0 {
                acc[b + 2] = 1;
                acc[b + 3] += ck[i];
            }
        }
    }
    acc
}

// ---------------------------------------------------------------- usageRowOf (l59)
pub fn row_of(has_copied_from: bool, has_imported: bool, has_engine: bool, pending: bool, app_exit: bool, status: i64) -> bool {
    if copied_turn(has_copied_from, has_imported) {
        return false;
    }
    has_engine && !pending && !app_exit && !is_running(status)
}

// ---------------------------------------------------------------- usageOf maps (l96, l105-107)
// slot index per row in first-seen order of the (code, text) key; -1 for a row not present (no engine)
pub fn group_slots(present: &[i64], codes: &[i64], texts: &[String]) -> Vec<i64> {
    let mut out = Vec::with_capacity(codes.len());
    let mut firsts: Vec<usize> = Vec::new();
    for i in 0..codes.len() {
        if present[i] == 0 {
            out.push(-1);
            continue;
        }
        let m = firsts.len();
        let mut slot = m;
        let mut s = 0;
        while s < m {
            let f = firsts[s];
            if codes[f] == codes[i] && texts[f] == texts[i] {
                slot = s;
                s = m;
            } else {
                s += 1;
            }
        }
        if slot == m {
            firsts.push(i);
        }
        out.push(slot as i64);
    }
    out
}

// ---------------------------------------------------------------- usageOf summaries filter (l127)
pub fn summaries_of(is_summary: &[i64], completed: &[i64], reused: &[i64], new_work: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(is_summary.len());
    for i in 0..is_summary.len() {
        out.push((is_summary[i] != 0 && completed[i] != 0 && reused[i] == 0 && new_work[i] == 0) as i64);
    }
    out
}

// ---------------------------------------------------------------- usageOf compactions count (l144)
pub fn compactions_of(is_summary: &[i64], completed: &[i64]) -> i64 {
    let mut n = 0;
    for i in 0..is_summary.len() {
        if completed[i] != 0 && is_summary[i] == 0 {
            n += 1;
        }
    }
    n
}
