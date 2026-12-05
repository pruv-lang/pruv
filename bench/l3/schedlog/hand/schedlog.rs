use std::collections::HashSet;

fn key_set<'a>(text: &'a str, ends: &[i64]) -> HashSet<&'a str> {
    let mut keys = HashSet::new();
    let mut start = 0;
    let mut i = 0;
    while i < ends.len() {
        let end = ends[i] as usize;
        keys.insert(&text[start..end]);
        start = end;
        i += 1;
    }
    keys
}

pub fn merge_first_plan(
    old: &str, old_ends: &[i64], new: &str, new_ends: &[i64],
    old_next: i64, old_has: bool, new_next: i64, new_has: bool,
) -> Vec<i64> {
    let keys = key_set(new, new_ends);
    let mut keep = old_ends.len();
    let mut start = 0;
    let mut i = 0;
    while i < old_ends.len() {
        let end = old_ends[i] as usize;
        if keys.contains(&old[start..end]) {
            keep = i + 1;
        }
        start = end;
        i += 1;
    }
    let (mut next, mut has) = (new_next, new_has);
    if keep < old_ends.len() {
        next = old_next;
        has = old_has;
    }
    let mut out = Vec::new();
    out.reserve(old_ends.len() - keep + 2);
    while keep < old_ends.len() {
        out.push(keep as i64);
        keep += 1;
    }
    out.push(if has { next } else { 0 });
    out.push(i64::from(has));
    out
}

pub fn merge_more_plan(
    old: &str, old_ends: &[i64], new: &str, new_ends: &[i64], new_next: i64, new_has: bool,
) -> Vec<i64> {
    let keys = key_set(old, old_ends);
    let mut out = Vec::new();
    out.reserve(new_ends.len() + 2);
    let mut start = 0;
    let mut i = 0;
    while i < new_ends.len() {
        let end = new_ends[i] as usize;
        if !keys.contains(&new[start..end]) {
            out.push(i as i64);
        }
        start = end;
        i += 1;
    }
    out.push(if new_has { new_next } else { 0 });
    out.push(i64::from(new_has));
    out
}

fn held_from(at: &[i64], has_next: bool) -> i64 {
    if has_next && !at.is_empty() {
        return at[at.len() - 1];
    }
    i64::MIN
}

fn floor_of(run_at: &[i64], runs_has_next: bool, runs_error: bool,
            eff_at: &[i64], eff_has_next: bool, eff_error: bool) -> i64 {
    let run_floor = held_from(run_at, runs_has_next && !runs_error);
    let effect_floor = held_from(eff_at, eff_has_next && !eff_error);
    if effect_floor > run_floor {
        return effect_floor;
    }
    run_floor
}

fn row_at(run_at: &[i64], eff_at: &[i64], row: i64) -> i64 {
    let i = row as usize;
    if i < run_at.len() {
        return run_at[i];
    }
    eff_at[i - run_at.len()]
}

// The bottom-up merge loop follows clipnotice. The left run wins ties.
fn stable_order(order: Vec<i64>, run_at: &[i64], eff_at: &[i64], _floor: i64) -> Vec<i64> {
    let n = order.len();
    let mut src = order;
    let mut width = 1;
    while width < n {
        let mut dst = Vec::new();
        dst.reserve(n);
        let mut lo = 0;
        while lo < n {
            let mid = (lo + width).min(n);
            let hi = (mid + width).min(n);
            let mut i = lo;
            let mut j = mid;
            while i < mid || j < hi {
                if j >= hi || (i < mid && row_at(run_at, eff_at, src[i]) >= row_at(run_at, eff_at, src[j])) {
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

pub fn visible_rows(
    effects_only: bool, run_at: &[i64], runs_has_next: bool, runs_error: bool,
    eff_at: &[i64], eff_local: &[bool], eff_unknown: &[bool], eff_has_next: bool, eff_error: bool,
) -> Vec<i64> {
    let runs = run_at.len();
    let mut out = Vec::new();
    let mut i = 0;
    if effects_only {
        out.reserve(eff_at.len());
        while i < eff_at.len() {
            out.push((runs + i) as i64);
            i += 1;
        }
        return out;
    }
    let floor = floor_of(run_at, runs_has_next, runs_error, eff_at, eff_has_next, eff_error);
    out.reserve(runs + eff_at.len());
    while i < runs {
        if run_at[i] >= floor {
            out.push(i as i64);
        }
        i += 1;
    }
    let mut j = 0;
    while j < eff_at.len() {
        if (!eff_local[j] || eff_unknown[j]) && eff_at[j] >= floor {
            out.push((runs + j) as i64);
        }
        j += 1;
    }
    stable_order(out, run_at, eff_at, floor)
}
