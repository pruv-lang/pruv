// LMAP-AW / LMAP-ADD hand Rust: Lair dc75b4738 src/shared/engine-import.ts (LAST_PLAN_LIMITS, LastPlanItem, LastPlan),
// src/backend/engine-import/plan.ts (PlanStatus, fit, codexPlan) and src/desktop/browser/tab-tidy.ts (LAST_TAB_LIMIT,
// planTidy, countByProject). Same behaviour as the TS, written first; root.pruv follows it fn by fn. Text is UTF-8;
// JS `.length` / `slice` count UTF-16 units and are counted by hand. `trim()` and `\s` are ASCII here (README KD-1); a
// cut never splits a surrogate pair (KD-2). `at` only passes through `fit`, so the host keeps it and it is not a param.
#![allow(dead_code)]

// ---------------------------------------------------------------- LAST_PLAN_LIMITS (shared/engine-import.ts)
pub fn last_plan_items() -> usize {
    30
}

pub fn last_plan_text() -> usize {
    200
}

// ---------------------------------------------------------------- text helpers
// the ASCII part of the JS `trim()` / `\s` set (KD-1)
fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

fn is_digit(b: u8) -> bool {
    b >= 48 && b <= 57
}

// t[lo..hi].trim() start and end
fn trim_start(t: &str, lo: usize, hi: usize) -> usize {
    let b = t.as_bytes();
    let mut k = lo;
    while k < hi && is_space(b[k]) {
        k += 1;
    }
    k
}

fn trim_end(t: &str, lo: usize, hi: usize) -> usize {
    let b = t.as_bytes();
    let mut k = hi;
    while k > lo && is_space(b[k - 1]) {
        k -= 1;
    }
    k
}

// `text.length > limit ? text.slice(0, limit) : text` over t[lo..hi]: the byte end of the first `limit` UTF-16 units
// (one per char below U+10000, two for a 4-byte char). A pair that would be cut is left out whole (KD-2).
fn utf16_cut(t: &str, lo: usize, hi: usize, limit: usize) -> usize {
    let b = t.as_bytes();
    let mut units: usize = 0;
    let mut k = lo;
    while k < hi {
        let c = b[k];
        if c >= 240 {
            if units + 2 > limit {
                return k;
            }
            units += 2;
        } else if c < 128 || c >= 192 {
            if units + 1 > limit {
                return k;
            }
            units += 1;
        }
        k += 1;
    }
    hi
}

// ---------------------------------------------------------------- fit (plan.ts)
// the trimmed text cut to the unit limit, or '' (the entry is skipped)
fn fit_text(t: &str) -> String {
    let lo = trim_start(t, 0, t.len());
    let hi = trim_end(t, lo, t.len());
    if hi > lo {
        let end = utf16_cut(t, lo, hi, last_plan_text());
        return t[lo..end].to_string();
    }
    String::new()
}

#[derive(Clone, Copy)]
pub enum PlanStatus { Pending, InProgress, Completed }

pub struct LastPlanItem { pub text: String, pub status: Option<PlanStatus> }

// `more == 0` is the TS plan without `more`
pub struct LastPlan { pub items: Vec<LastPlanItem>, pub more: usize }

// ---------------------------------------------------------------- codexPlan (plan.ts)
// the leading list marker (`-`, `*` or digits and `.`, then white space) of t[lo..hi]: the new start
fn strip_marker(t: &str, lo: usize, hi: usize) -> usize {
    let b = t.as_bytes();
    let mut m = lo;
    if m < hi && (b[m] == 45 || b[m] == 42) {
        m += 1;
    } else {
        while m < hi && is_digit(b[m]) {
            m += 1;
        }
        if m == lo || m >= hi || b[m] != 46 {
            return lo;
        }
        m += 1;
    }
    if m >= hi || !is_space(b[m]) {
        return lo;
    }
    m += 1;
    while m < hi && is_space(b[m]) {
        m += 1;
    }
    m
}

// ---------------------------------------------------------------- tab-tidy.ts
pub fn last_tab_limit() -> usize {
    500
}

// the TS fields the pick reads (projectKey / humanGen are only copied: the host keeps them and maps the result indices
// back to its records)
pub struct TidyInput { pub id: String, pub blocked: bool }

pub fn plan_tidy(tabs: &[TidyInput], last_tab_id: &Option<String>) -> Vec<usize> {
    let mut plan: Vec<usize> = Vec::new();
    let mut k: usize = 0;
    while k < tabs.len() {
        let tab = &tabs[k];
        let mut keep = tab.blocked;
        match last_tab_id {
            Some(last) => {
                if tab.id == *last {
                    keep = true;
                }
            }
            None => {}
        }
        if !keep {
            plan.push(k);
        }
        k += 1;
    }
    plan
}

// an owned copy of a text
fn copy_text(s: &str) -> String {
    s.to_string()
}

pub struct ProjectCount { pub project_key: String, pub count: usize }

fn find_key(counts: &[ProjectCount], key: &str) -> Option<usize> {
    let mut j: usize = 0;
    while j < counts.len() {
        if counts[j].project_key == key {
            return Some(j);
        }
        j += 1;
    }
    None
}

// `new Map<string, number>()` in insertion order: a Vec and a linear find
pub fn count_by_project(closed: &[String]) -> Vec<ProjectCount> {
    let mut counts: Vec<ProjectCount> = Vec::new();
    let mut k: usize = 0;
    while k < closed.len() {
        match find_key(&counts, &closed[k]) {
            Some(j) => {
                match counts.get_mut(j) {
                    Some(slot) => {
                        slot.count += 1;
                    }
                    None => {}
                }
            }
            None => {
                counts.push(ProjectCount { project_key: copy_text(&closed[k]), count: 1 });
            }
        }
        k += 1;
    }
    counts
}

// ==== LMAPPLAN204-G1 (rs/llvm cut)
// `None` is `undefined` (no item survived)
pub fn fit(entries: &[LastPlanItem]) -> Option<LastPlan> {
    let mut items: Vec<LastPlanItem> = Vec::new();
    let mut k: usize = 0;
    while k < entries.len() {
        let e = &entries[k];
        let item = fit_text(&e.text);
        if !item.is_empty() {
            items.push(LastPlanItem { text: item, status: e.status });
        }
        k += 1;
    }
    if items.is_empty() {
        return None;
    }
    if items.len() > last_plan_items() {
        let more = items.len() - last_plan_items();
        items.truncate(last_plan_items());
        return Some(LastPlan { items, more });
    }
    Some(LastPlan { items, more: 0 })
}

// one entry per line (split at LF, a CR before it dropped), trimmed, its list marker stripped, trimmed again; then fit
pub fn codex_plan(text: &str) -> Option<LastPlan> {
    let b = text.as_bytes();
    let n = text.len();
    let mut entries: Vec<LastPlanItem> = Vec::new();
    let mut start: usize = 0;
    while start <= n {
        let mut end = start;
        while end < n && b[end] != 10 {
            end += 1;
        }
        let mut line_end = end;
        if line_end > start && b[line_end - 1] == 13 {
            line_end -= 1;
        }
        let lo = trim_start(text, start, line_end);
        let hi = trim_end(text, lo, line_end);
        let bare = strip_marker(text, lo, hi);
        let lo2 = trim_start(text, bare, hi);
        let hi2 = trim_end(text, lo2, hi);
        entries.push(LastPlanItem { text: text[lo2..hi2].to_string(), status: None });
        start = end + 1;
    }
    fit(&entries)
}
