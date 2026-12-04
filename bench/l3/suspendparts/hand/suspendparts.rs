// LMAP-AS hand Rust (written first): Lair 6b68cbdf src/desktop/browser/tab-suspend.ts (DEFAULT_BUDGET,
// DEFAULT_AFTER_MS, DEFAULT_IDLE_MS, RETRY_MS, suspendConfig with its `whole`, planSuspend; createSuspender is not
// ported) and src/remote/reply-parts.ts (REPLY_PART_MIN, REPLY_PART_SIZE, replyParts). Constants are fns (LMAPAL-G2).
// Text is UTF-8 (`&str`); JS `.length` / `slice` count UTF-16 units and are counted by hand. `trim()` is ASCII here
// (KD-1). The tab list comes as per-field slices (LMAPAM-P1); the plan is two per-field entries. README.md has the rows.
#![allow(dead_code)]
use std::fmt::Write;

// ---------------------------------------------------------------- tab-suspend.ts constants
pub fn default_budget() -> i64 {
    5
}

pub fn default_after_ms() -> i64 {
    5 * 60 * 1000
}

pub fn default_idle_ms() -> i64 {
    15 * 60 * 1000
}

pub fn retry_ms() -> i64 {
    30_000
}

// ---------------------------------------------------------------- suspendConfig
pub struct SuspendConfig {
    pub budget: i64,
    pub after_ms: i64,
    pub idle_ms: i64,
}

// the ASCII part of the JS `trim()` set (KD-1: JS also trims the Unicode spaces)
fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

// raw !== undefined && /^\d{1,9}$/.test(raw.trim()) ? Number(raw.trim()) : fallback
fn whole(raw: &Option<String>, fallback: i64) -> i64 {
    match raw.as_deref() {
        None => fallback,
        Some(r) => {
            let b = r.as_bytes();
            let mut lo = 0;
            let mut hi = b.len();
            while lo < hi && is_space(b[lo]) {
                lo += 1;
            }
            while hi > lo && is_space(b[hi - 1]) {
                hi -= 1;
            }
            if hi - lo < 1 || hi - lo > 9 {
                return fallback;
            }
            let mut value: i64 = 0;
            let mut k = lo;
            while k < hi {
                let c = b[k];
                if c < 48 || c > 57 {
                    return fallback;
                }
                value = value * 10 + (c as i64 - 48);
                k += 1;
            }
            value
        }
    }
}

// env.LAIR_BROWSER_LIVE_BUDGET, env.LAIR_BROWSER_SUSPEND_AFTER_MS, env.LAIR_BROWSER_IDLE_SUSPEND_MS
// (borrowed `Option<String>`s, as the host holds them from `std::env::var(..).ok()`)
pub fn suspend_config(live_budget: &Option<String>, suspend_after_ms: &Option<String>, idle_suspend_ms: &Option<String>)
    -> SuspendConfig {
    SuspendConfig {
        budget: whole(live_budget, default_budget()),
        after_ms: whole(suspend_after_ms, default_after_ms()),
        idle_ms: whole(idle_suspend_ms, default_idle_ms()),
    }
}

// ---------------------------------------------------------------- planSuspend
pub struct SuspendPlan {
    pub suspend: Vec<i64>,
    pub recheck_at: Option<i64>,
}

// Number(a.agent) - Number(b.agent) || a.lastUsed - b.lastUsed > 0: tab `a` sorts after tab `b`
fn sorts_after(last_used: &[i64], agent: &[bool], a: i64, b: i64) -> bool {
    let (x, y) = (agent[a as usize], agent[b as usize]);
    if x != y {
        return x;
    }
    last_used[a as usize] > last_used[b as usize]
}

// Array.prototype.sort is stable: a bottom-up merge sort of tab indices, the left run first on ties.
fn stable_order(order: Vec<i64>, last_used: &[i64], agent: &[bool]) -> Vec<i64> {
    let n = order.len();
    let mut src = order;
    let mut width = 1;
    while width < n {
        let mut dst: Vec<i64> = Vec::new();
        dst.reserve(n);
        let mut lo = 0;
        while lo < n {
            let mid = if lo + width < n { lo + width } else { n };
            let hi = if mid + width < n { mid + width } else { n };
            let mut i = lo;
            let mut j = mid;
            while i < mid || j < hi {
                if j >= hi || (i < mid && !sorts_after(last_used, agent, src[i], src[j])) {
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

// later(at): recheckAt = recheckAt === null ? at : Math.min(recheckAt, at)
fn later(recheck_at: Option<i64>, at: i64) -> Option<i64> {
    match recheck_at {
        None => Some(at),
        Some(v) => Some(if at < v { at } else { v }),
    }
}

// idle[k] is { lastUsed: last_used[k], agent: agent[k], blocked: blocked[k] }; `suspend` holds indices into idle.
fn plan_suspend(last_used: &[i64], agent: &[bool], blocked: &[bool], budget: i64, after_ms: i64, idle_ms: i64,
                now: i64) -> SuspendPlan {
    let n = last_used.len();
    let mut free: Vec<i64> = Vec::new();
    let mut k = 0;
    while k < n {
        if !blocked[k] {
            free.push(k as i64);
        }
        k += 1;
    }
    let order = stable_order(free, last_used, agent);
    let mut excess = n as i64 - budget;
    let mut suspend: Vec<i64> = Vec::new();
    let mut recheck_at: Option<i64> = None;
    let mut q = 0;
    while q < order.len() {
        let tab = order[q];
        let idle_due = last_used[tab as usize] + idle_ms;
        let mut due = idle_due;
        if excess > 0 {
            let after_due = last_used[tab as usize] + after_ms;
            if after_due < idle_due {
                due = after_due;
            }
        }
        if due <= now {
            suspend.push(tab);
            excess -= 1;
        } else {
            recheck_at = later(recheck_at, due);
        }
        q += 1;
    }
    let mut overdue = false;
    k = 0;
    while k < n {
        if blocked[k] && last_used[k] + idle_ms <= now {
            overdue = true;
            break;
        }
        k += 1;
    }
    if excess > 0 || overdue {
        recheck_at = later(recheck_at, now + retry_ms());
    }
    SuspendPlan { suspend, recheck_at }
}

pub fn plan_suspend_suspend(last_used: &[i64], agent: &[bool], blocked: &[bool], budget: i64, after_ms: i64,
                            idle_ms: i64, now: i64) -> Vec<i64> {
    plan_suspend(last_used, agent, blocked, budget, after_ms, idle_ms, now).suspend
}

pub fn plan_suspend_recheck_at(last_used: &[i64], agent: &[bool], blocked: &[bool], budget: i64, after_ms: i64,
                               idle_ms: i64, now: i64) -> Option<i64> {
    plan_suspend(last_used, agent, blocked, budget, after_ms, idle_ms, now).recheck_at
}

// ---------------------------------------------------------------- reply-parts.ts
pub fn reply_part_min() -> i64 {
    65536
}

pub fn reply_part_size() -> i64 {
    32768
}

// `text.length`: UTF-16 units, one per char below U+10000 and two above (a lead byte >= 0xF0).
fn utf16_len(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut units: i64 = 0;
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if c >= 0xF0 {
            units += 2;
        } else if c < 0x80 || c >= 0xC0 {
            units += 1;
        }
        k += 1;
    }
    units
}

fn hex_digit(d: i64) -> char {
    (if d < 10 { 48 + d } else { 87 + d }) as u8 as char
}

// `\u` and four lowercase hex digits, as JSON.stringify writes a control char or a lone surrogate
fn push_unit(mut out: String, u: i64) -> String {
    out.push_str("\\u");
    out.push(hex_digit((u >> 12) & 15));
    out.push(hex_digit((u >> 8) & 15));
    out.push(hex_digit((u >> 4) & 15));
    out.push(hex_digit(u & 15));
    out
}

// The body of a JSON.stringify string: `"` `\` and the controls escaped (\b \t \n \f \r short), the rest as is.
fn push_json_text(mut out: String, t: &str) -> String {
    let b = t.as_bytes();
    let mut run = 0;
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if c < 32 || c == 34 || c == 92 {
            out.push_str(&t[run..k]);
            if c == 34 {
                out.push_str("\\\"");
            } else if c == 92 {
                out.push_str("\\\\");
            } else if c == 8 {
                out.push_str("\\b");
            } else if c == 9 {
                out.push_str("\\t");
            } else if c == 10 {
                out.push_str("\\n");
            } else if c == 12 {
                out.push_str("\\f");
            } else if c == 13 {
                out.push_str("\\r");
            } else {
                out = push_unit(out, c as i64);
            }
            run = k + 1;
        }
        k += 1;
    }
    out.push_str(&t[run..]);
    out
}

// The scalar value of the 4-byte char at `at` (a lead byte >= 0xF0); its UTF-16 pair is
// 0xD800 + ((cp - 0x10000) >> 10), 0xDC00 + ((cp - 0x10000) & 0x3FF).
fn astral_at(b: &[u8], at: usize) -> i64 {
    ((b[at] as i64 & 7) << 18) | ((b[at + 1] as i64 & 63) << 12) | ((b[at + 2] as i64 & 63) << 6) | (b[at + 3] as i64 & 63)
}

// One part per REPLY_PART_SIZE units of `text`. A part whose end falls inside a surrogate pair ends with the lone high
// surrogate and the next part starts with the lone low one, both `\udXXX` escapes (well-formed JSON.stringify), so
// joining the decoded `d`s gives the text back.
fn reply_parts(id: &str, text: &str) -> Option<Vec<String>> {
    let len = utf16_len(text);
    if len <= reply_part_min() {
        return None;
    }
    let size = reply_part_size();
    let n = (len + size - 1) / size;
    let b = text.as_bytes();
    let mut parts: Vec<String> = Vec::new();
    parts.reserve(n as usize);
    let mut at = 0;            // byte offset of the first char not yet written
    let mut unit: i64 = 0;     // UTF-16 units before `at`
    let mut low: i64 = -1;     // the low surrogate this part starts with, -1 for none
    let mut i: i64 = 0;
    while i < n {
        let end = if (i + 1) * size < len { (i + 1) * size } else { len };
        let lo = at;
        let mut high: i64 = -1;
        let mut cp: i64 = 0;
        while at < b.len() {
            let c = b[at];
            if c >= 0xF0 && at + 3 < b.len() {
                if unit + 2 > end {
                    if unit < end {
                        cp = astral_at(b, at);
                        high = 0xD800 + ((cp - 0x10000) >> 10);
                    }
                    break;
                }
                unit += 2;
            } else if c < 0x80 || c >= 0xC0 {
                if unit + 1 > end {
                    break;
                }
                unit += 1;
            }
            at += 1;
        }
        let mut out = String::with_capacity(id.len() + (at - lo) + 80);
        out.push_str("{\"t\":\"reply-part\",\"id\":\"");
        out = push_json_text(out, id);
        out.push_str("\",\"i\":");
        write!(out, "{}", i).unwrap();
        out.push_str(",\"n\":");
        write!(out, "{}", n).unwrap();
        out.push_str(",\"d\":\"");
        if low >= 0 {
            out = push_unit(out, low);
        }
        out = push_json_text(out, &text[lo..at]);
        low = -1;
        if high >= 0 {
            out = push_unit(out, high);
            low = 0xDC00 + ((cp - 0x10000) & 1023);
            unit += 2;
            at += 1;
            while at < b.len() && b[at] >= 0x80 && b[at] < 0xC0 {
                at += 1;
            }
        }
        out.push_str("\"}");
        parts.push(out);
        i += 1;
    }
    Some(parts)
}

// replyParts(id, text) as two entries (as the Pruv port, README LG-11 row): whether there are parts, and the parts
// (empty for null).
pub fn reply_parts_some(id: &str, text: &str) -> bool {
    match reply_parts(id, text) {
        None => false,
        Some(_) => true,
    }
}

pub fn reply_parts_list(id: &str, text: &str) -> Vec<String> {
    match reply_parts(id, text) {
        None => Vec::new(),
        Some(parts) => parts,
    }
}
