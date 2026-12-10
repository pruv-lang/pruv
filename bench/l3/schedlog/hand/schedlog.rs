use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq)]
pub enum Outcome { Done, Failed, Unknown }
pub struct Effect { pub at: i64, pub action: String, pub label: String, pub result: Outcome }
#[derive(Clone, Copy)]
pub struct Stream { pub more: bool, pub failed: bool }
#[derive(Clone, Copy)]
pub enum Source { Run, Effect }
#[derive(Clone, Copy)]
pub enum Fold { Alone, Lead(usize), Member }
pub struct Shown { pub source: Source, pub index: usize, pub fold: Fold }
pub struct Page { pub from: usize, pub next: Option<u64> }

fn key_set(keys: &[String]) -> HashSet<&str> {
    let mut set = HashSet::new();
    let mut i = 0;
    while i < keys.len() {
        let key: &str = &keys[i];
        set.insert(key);
        i += 1;
    }
    set
}

pub fn merge_first(old: &[String], new: &[String], old_next: Option<u64>, new_next: Option<u64>) -> Page {
    let keys = key_set(new);
    let mut from = old.len();
    let mut i = 0;
    while i < old.len() {
        if keys.contains(old[i].as_str()) {
            from = i + 1;
        }
        i += 1;
    }
    if from < old.len() {
        return Page { from, next: old_next };
    }
    Page { from, next: new_next }
}

pub fn merge_more(old: &[String], new: &[String]) -> Vec<usize> {
    let keys = key_set(old);
    let mut out = Vec::new();
    out.reserve(new.len());
    let mut i = 0;
    while i < new.len() {
        if !keys.contains(new[i].as_str()) {
            out.push(i);
        }
        i += 1;
    }
    out
}

fn held_from(last: Option<i64>, more: bool) -> Option<i64> {
    if more {
        return last;
    }
    None
}

fn floor_of(run_at: &[i64], runs: Stream, effects: &[Effect], effect_stream: Stream) -> Option<i64> {
    let mut last_run = None;
    if !run_at.is_empty() {
        last_run = Some(run_at[run_at.len() - 1]);
    }
    let mut last_effect = None;
    if !effects.is_empty() {
        let tail = &effects[effects.len() - 1];
        last_effect = Some(tail.at);
    }
    let run_floor = held_from(last_run, runs.more && !runs.failed);
    let effect_floor = held_from(last_effect, effect_stream.more && !effect_stream.failed);
    match effect_floor {
        Some(e) => match run_floor {
            Some(r) => {
                if e > r {
                    return effect_floor;
                }
                run_floor
            }
            None => effect_floor,
        },
        None => run_floor,
    }
}

// A row is a position in the runs followed by the effects, as in Lair's concatenated array.
fn row_at(run_at: &[i64], effects: &[Effect], row: usize) -> i64 {
    if row < run_at.len() {
        return run_at[row];
    }
    let item = &effects[row - run_at.len()];
    item.at
}

// The bottom-up merge loop follows clipnotice. The left run wins ties. Pruv reads the streams in its contracts only.
fn stable_order(order: Vec<usize>, run_at: &[i64], _runs: Stream, effects: &[Effect], _effect_stream: Stream) -> Vec<usize> {
    let n = order.len();
    let mut src = order;
    let mut width = 1;
    while width < n {
        let mut dst = Vec::new();
        dst.reserve(src.len());
        let mut lo = 0;
        while lo < n {
            let mid = if lo + width < n { lo + width } else { n };
            let hi = if mid + width < n { mid + width } else { n };
            let mut i = lo;
            let mut j = mid;
            while i < mid || j < hi {
                if j >= hi || (i < mid && row_at(run_at, effects, src[i]) >= row_at(run_at, effects, src[j])) {
                    dst.push(src[i]);
                    i += 1;
                } else {
                    dst.push(src[j]);
                    j += 1;
                }
            }
            lo = hi;
        }
        src = dst;
        width *= 2;
    }
    src
}

fn same_outcome(a: Outcome, b: Outcome) -> bool {
    a == b
}

fn joins(lead: &Effect, item: &Effect) -> bool {
    lead.action == item.action && same_outcome(lead.result, item.result)
        && lead.label == item.label && lead.action != "local-command"
}

fn continues(lead: &Effect, row: usize, run_count: usize, effects: &[Effect]) -> bool {
    if row < run_count {
        return false;
    }
    joins(lead, &effects[row - run_count])
}

// Lair groupEffects: the walk looks ahead from each lead, so the lead is pushed with its final size.
fn group_effects(order: &[usize], run_count: usize, effects: &[Effect]) -> Vec<Shown> {
    let mut out = Vec::new();
    out.reserve(order.len());
    let mut i = 0;
    while i < order.len() {
        let row = order[i];
        if row < run_count {
            out.push(Shown { source: Source::Run, index: row, fold: Fold::Alone });
            i += 1;
        } else {
            let lead = &effects[row - run_count];
            let mut end = i + 1;
            while end < order.len() && continues(lead, order[end], run_count, effects) {
                end += 1;
            }
            let size = end - i;
            let fold = if size > 1 { Fold::Lead(size) } else { Fold::Alone };
            out.push(Shown { source: Source::Effect, index: row - run_count, fold });
            let mut k = i + 1;
            while k < end {
                let member = order[k];
                out.push(Shown { source: Source::Effect, index: member - run_count, fold: Fold::Member });
                k += 1;
            }
            i = end;
        }
    }
    out
}

pub fn visible_rows(effects_only: bool, run_at: &[i64], runs: Stream, effects: &[Effect], effect_stream: Stream) -> Vec<Shown> {
    let run_count = run_at.len();
    let mut order = Vec::new();
    let mut i = 0;
    if effects_only {
        order.reserve(effects.len());
        while i < effects.len() {
            order.push(run_count + i);
            i += 1;
        }
        return group_effects(&order, run_count, effects);
    }
    let floor = floor_of(run_at, runs, effects, effect_stream);
    order.reserve(run_at.len() + effects.len());
    while i < run_count {
        let at = run_at[i];
        let kept = match floor { Some(f) => at >= f, None => true };
        if kept {
            order.push(i);
        }
        i += 1;
    }
    let mut j = 0;
    while j < effects.len() {
        let item = &effects[j];
        // Settled local commands are left out of the all-rows view; the run row records them.
        let reached = match floor { Some(f) => item.at >= f, None => true };
        if (item.action != "local-command" || same_outcome(item.result, Outcome::Unknown)) && reached {
            order.push(run_count + j);
        }
        j += 1;
    }
    let sorted = stable_order(order, run_at, runs, effects, effect_stream);
    group_effects(&sorted, run_count, effects)
}
