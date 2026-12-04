// LMAP-AW hand Rust: Lair b90b6c53 src/shared/engine-import.ts (LAST_PLAN_LIMITS), src/backend/engine-import/plan.ts
// (fit, codexPlan) and src/desktop/browser/tab-tidy.ts (LAST_TAB_LIMIT, planTidy, countByProject). Same behaviour as
// the TS, written first; root.pruv follows it fn by fn. Text is UTF-8; JS `.length` / `slice` count UTF-16 units and
// are counted by hand. `trim()` and `\s` are ASCII here (README KD-1); a cut never splits a surrogate pair (KD-2).
// `at` only passes through `fit` (`at ? { at } : {}`), so the host keeps it and it is not a param.
#![allow(dead_code)]

// ---------------------------------------------------------------- LAST_PLAN_LIMITS (shared/engine-import.ts)
pub fn last_plan_items() -> i64 {
    30
}

pub fn last_plan_text() -> i64 {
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
fn trim_start(t: &str, lo: i64, hi: i64) -> i64 {
    let b = t.as_bytes();
    let mut k = lo;
    while k < hi && is_space(b[k as usize]) {
        k += 1;
    }
    k
}

fn trim_end(t: &str, lo: i64, hi: i64) -> i64 {
    let b = t.as_bytes();
    let mut k = hi;
    while k > lo && is_space(b[(k - 1) as usize]) {
        k -= 1;
    }
    k
}

// `text.length > limit ? text.slice(0, limit) : text` over t[lo..hi]: the byte end of the first `limit` UTF-16 units
// (one per char below U+10000, two for a 4-byte char). A pair that would be cut is left out whole (KD-2).
fn utf16_cut(t: &str, lo: i64, hi: i64, limit: i64) -> i64 {
    let b = t.as_bytes();
    let mut units: i64 = 0;
    let mut k = lo;
    while k < hi {
        let c = b[k as usize];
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
// const text = entry.text.trim(); `text.length > LIMIT ? text.slice(0, LIMIT) : text`, or '' (skipped)
fn fit_text(t: &str) -> String {
    let lo = trim_start(t, 0, t.len() as i64);
    let hi = trim_end(t, lo, t.len() as i64);
    if hi > lo {
        let end = utf16_cut(t, lo, hi, last_plan_text());
        return t[lo as usize..end as usize].to_string();
    }
    String::new()
}

pub struct LastPlan {
    items: Vec<String>,
    statuses: Vec<i64>,
    more: i64,
}

// entries[k] is { text: texts[k], status } with status code statuses[k] (0 pending, 1 in_progress, 2 completed,
// -1 none); the codes only pass through, so `statusOf` stays on the host. `undefined` is the plan with no items (a
// defined plan always has one); Pruv refuses `Option<LastPlan>` while LastPlan holds a `Vec<String>` (README
// LMAPAW-G1), so the hand uses the same form.
fn fit(texts: &[String], statuses: &[i64]) -> LastPlan {
    let mut items: Vec<String> = Vec::new();
    let mut codes: Vec<i64> = Vec::new();
    let mut k: i64 = 0;
    while k < texts.len() as i64 {
        let item = fit_text(&texts[k as usize]);
        if !item.is_empty() {
            items.push(item);
            codes.push(statuses[k as usize]);
        }
        k += 1;
    }
    if items.is_empty() {
        return LastPlan { items, statuses: codes, more: 0 };
    }
    let more = items.len() as i64 - last_plan_items();
    if more > 0 {
        items.truncate(last_plan_items() as usize);
        codes.truncate(last_plan_items() as usize);
        return LastPlan { items, statuses: codes, more };
    }
    LastPlan { items, statuses: codes, more: 0 }
}

// fit(...) as one entry per field (LMAPAH-G1 / LG-11): whether there is a plan, its items, their status codes, `more`
// (0 when the field is absent).
pub fn fit_some(texts: &[String], statuses: &[i64]) -> bool {
    let plan = fit(texts, statuses);
    !plan.items.is_empty()
}

pub fn fit_items(texts: &[String], statuses: &[i64]) -> Vec<String> {
    let plan = fit(texts, statuses);
    plan.items
}

pub fn fit_statuses(texts: &[String], statuses: &[i64]) -> Vec<i64> {
    let plan = fit(texts, statuses);
    plan.statuses
}

pub fn fit_more(texts: &[String], statuses: &[i64]) -> i64 {
    let plan = fit(texts, statuses);
    plan.more
}

// ---------------------------------------------------------------- codexPlan (plan.ts)
// line.replace(/^(?:[-*]|\d+\.)\s+/, '') over t[lo..hi]: the new start
fn strip_marker(t: &str, lo: i64, hi: i64) -> i64 {
    let b = t.as_bytes();
    let mut m = lo;
    if m < hi && (b[m as usize] == 45 || b[m as usize] == 42) {
        m += 1;
    } else {
        while m < hi && is_digit(b[m as usize]) {
            m += 1;
        }
        if m == lo || m >= hi || b[m as usize] != 46 {
            return lo;
        }
        m += 1;
    }
    if m >= hi || !is_space(b[m as usize]) {
        return lo;
    }
    m += 1;
    while m < hi && is_space(b[m as usize]) {
        m += 1;
    }
    m
}

// text.split(/\r?\n/).map(line => ({ text: line.trim().replace(marker, '').trim() })), then fit
fn codex_plan(text: &str) -> LastPlan {
    let b = text.as_bytes();
    let n = text.len() as i64;
    let mut entries: Vec<String> = Vec::new();
    let mut statuses: Vec<i64> = Vec::new();
    let mut start: i64 = 0;
    while start <= n {
        let mut end = start;
        while end < n && b[end as usize] != 10 {
            end += 1;
        }
        let mut line_end = end;
        if line_end > start && b[(line_end - 1) as usize] == 13 {
            line_end -= 1;
        }
        let lo = trim_start(text, start, line_end);
        let hi = trim_end(text, lo, line_end);
        let bare = strip_marker(text, lo, hi);
        let lo2 = trim_start(text, bare, hi);
        let hi2 = trim_end(text, lo2, hi);
        entries.push(text[lo2 as usize..hi2 as usize].to_string());
        statuses.push(-1);
        start = end + 1;
    }
    fit(&entries, &statuses)
}

pub fn codex_plan_some(text: &str) -> bool {
    let plan = codex_plan(text);
    !plan.items.is_empty()
}

pub fn codex_plan_items(text: &str) -> Vec<String> {
    let plan = codex_plan(text);
    plan.items
}

pub fn codex_plan_more(text: &str) -> i64 {
    let plan = codex_plan(text);
    plan.more
}

// ---------------------------------------------------------------- tab-tidy.ts
pub fn last_tab_limit() -> i64 {
    500
}

// tabs[k] is { id: ids[k], blocked: blocked[k] } (projectKey / humanGen are only copied, the host keeps them and maps
// the result indices back to its records); lastTabId is `has_last ? last : null` (LMAPAS-G1).
pub fn plan_tidy(ids: &[String], blocked: &[bool], has_last: bool, last: &str) -> Vec<i64> {
    let mut plan: Vec<i64> = Vec::new();
    let mut k: i64 = 0;
    while k < ids.len() as i64 {
        if !(blocked[k as usize] || (has_last && ids[k as usize] == last)) {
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

pub struct ProjectCount {
    key: String,
    count: i64,
}

// `new Map<string, number>()` in insertion order: a Vec and a linear find
fn count_by_project(closed: &[String]) -> Vec<ProjectCount> {
    let mut counts: Vec<ProjectCount> = Vec::new();
    let mut k: i64 = 0;
    while k < closed.len() as i64 {
        let key = closed[k as usize].as_str();
        let mut at: i64 = 0;
        while at < counts.len() as i64 && counts[at as usize].key != key {
            at += 1;
        }
        if at < counts.len() as i64 {
            counts[at as usize].count += 1;
        } else {
            counts.push(ProjectCount { key: copy_text(key), count: 1 });
        }
        k += 1;
    }
    counts
}

// [...counts].map(([projectKey, count]) => ({ projectKey, count })) as one entry per field
pub fn count_by_project_keys(closed: &[String]) -> Vec<String> {
    let counts = count_by_project(closed);
    let mut keys: Vec<String> = Vec::with_capacity(counts.len());
    let mut q: usize = 0;
    while q < counts.len() {
        keys.push(copy_text(&counts[q].key));
        q += 1;
    }
    keys
}

pub fn count_by_project_counts(closed: &[String]) -> Vec<i64> {
    let counts = count_by_project(closed);
    let mut out: Vec<i64> = Vec::with_capacity(counts.len());
    let mut q: usize = 0;
    while q < counts.len() {
        out.push(counts[q].count);
        q += 1;
    }
    out
}
