// LMAP-AU hand Rust (written first): Lair b90b6c53 src/backend/mcp-gateway.ts (GATEWAY_NAME_LIMIT,
// GATEWAY_DESCRIPTION_CHARS, GATEWAY_TOOL_LIMIT, gatewayReason, pinnedServerIds, matchServer with its onlyMatch,
// firstLineOf) and the mention grammar MCP_MENTION_SOURCE of src/shared/mcp-mention.ts:6-12 as a byte matcher.
// Constants are fns (LMAPAL-G2). Server records come as per-field params (LMAPAM-P1). Text is UTF-8 (`&str`);
// JS `slice` counts UTF-16 units and is counted by hand. `trim()` / `toLowerCase()` are ASCII here (KD-1 / KD-2).
// Codes: engine (McpEngineSet keys in the ENGINE_IDS order without agy) codex 0, claude 1, grok 2, opencode 3, kiro 4,
// qwen 5, gemini 6, copilot 7, cursor 8; scope all 0 / project 1; reason undefined -1, disabled 0, engine-off 1,
// chat-off 2, out-of-scope 3, not-found 4. README.md has the rows.
#![allow(dead_code)]

// ---------------------------------------------------------------- constants
pub fn gateway_name_limit() -> i64 {
    20
}

pub fn gateway_description_chars() -> i64 {
    200
}

pub fn gateway_tool_limit() -> i64 {
    100
}

// ---------------------------------------------------------------- gatewayReason
// server: has_server (server !== undefined), enabled, engines[code], id, scope code + scope project id;
// where: engine code, mcpOff, projectId as (has_project, project) (README LMAPAS-G1: '' is a project id, not undefined)
pub fn gateway_reason(has_server: bool, enabled: bool, engines: &[bool], id: &str, scope: i64, scope_project: &str,
                      engine: i64, mcp_off: &[String], has_project: bool, project: &str) -> i64 {
    if !has_server {
        return 4;
    }
    if !enabled {
        return 0;
    }
    if !engines[engine as usize] {
        return 1;
    }
    if includes(mcp_off, id) {
        return 2;
    }
    if scope != 0 && !(has_project && scope_project == project) {
        return 3;
    }
    -1
}

// list.includes(s)
fn includes(list: &[String], s: &str) -> bool {
    let mut k = 0;
    while k < list.len() {
        if list[k] == s {
            return true;
        }
        k += 1;
    }
    false
}

// ---------------------------------------------------------------- pinnedServerIds
// [A-Za-z0-9-]
fn is_id_byte(b: u8) -> bool {
    (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || (b >= 48 && b <= 57) || b == 45
}

// `((?:\\[\\\[\]]|[^\\\[\]\n])*)\]` from i (just after `@[`): the index of the closing `]`, or -1. A `\` only starts
// an escape and the other branch takes no `\ [ ] \n`, so the greedy run is the only way the group can end at a `]`
// (giving back any part of it leaves a name byte or a `\` where the `]` must be): no backtracking is needed.
fn name_end(p: &[u8], i: usize) -> i64 {
    let mut k = i;
    while k < p.len() {
        let b = p[k];
        if b == 92 {
            if k + 1 < p.len() && (p[k + 1] == 92 || p[k + 1] == 91 || p[k + 1] == 93) {
                k += 2;
            } else {
                return -1;
            }
        } else if b == 93 {
            return k as i64;
        } else if b == 91 || b == 10 {
            return -1;
        } else {
            k += 1;
        }
    }
    -1
}

// `([A-Za-z0-9-]{8,64})\)` from i: the index of the `)`, or -1. The greedy run stops at 64 bytes or a non-id byte;
// fewer bytes leave an id byte where the `)` must be, so again no backtracking.
fn id_end(p: &[u8], i: usize) -> i64 {
    let mut k = i;
    while k < p.len() && k - i < 64 && is_id_byte(p[k]) {
        k += 1;
    }
    if k - i >= 8 && k < p.len() && p[k] == 41 {
        return k as i64;
    }
    -1
}

// `!prompt` treats undefined and '' the same, so a plain `&str` is exact. `matchAll` with the `g` flag: a failed
// start moves one position on, a match restarts after its end. No `u` flag and every byte the pattern names is
// ASCII, so a UTF-8 byte scan finds the same matches as the UTF-16 unit scan. First-seen dedupe by a linear
// `includes`, as the TS.
pub fn pinned_server_ids(prompt: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    if prompt.is_empty() {
        return found;
    }
    let p = prompt.as_bytes();
    let mut i = 0;
    while i < p.len() {
        if p[i] == 64 && i + 1 < p.len() && p[i + 1] == 91 {
            let e = name_end(p, i + 2);
            if e >= 0 {
                let e = e as usize;
                if e + 5 < p.len() && &p[e + 1..e + 6] == b"(mcp:" {
                    let j = id_end(p, e + 6);
                    if j >= 0 {
                        let j = j as usize;
                        let id = &prompt[e + 6..j];
                        if !includes(&found, id) {
                            found.push(id.to_string());
                        }
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    found
}

// ---------------------------------------------------------------- matchServer
// ASCII A..Z -> a..z (KD-2: JS toLowerCase is Unicode)
fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 {
        return b + 32;
    }
    b
}

// a.toLowerCase() === b.toLowerCase()
fn eq_fold(a: &str, b: &str) -> bool {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    if x.len() != y.len() {
        return false;
    }
    let mut k = 0;
    while k < x.len() {
        if lower(x[k]) != lower(y[k]) {
            return false;
        }
        k += 1;
    }
    true
}

// t.toLowerCase().includes(pat.toLowerCase()), byte-wise on UTF-8 (a code point match is a byte match)
fn contains_fold(t: &str, pat: &str) -> bool {
    let (x, y) = (t.as_bytes(), pat.as_bytes());
    if y.len() > x.len() {
        return false;
    }
    let mut i = 0;
    while i <= x.len() - y.len() {
        let mut j = 0;
        while j < y.len() && lower(x[i + j]) == lower(y[j]) {
            j += 1;
        }
        if j == y.len() {
            return true;
        }
        i += 1;
    }
    false
}

// list.find(item => item === s) as an index, or -1
fn find_eq(list: &[String], s: &str) -> i64 {
    let mut k = 0;
    while k < list.len() {
        if list[k] == s {
            return k as i64;
        }
        k += 1;
    }
    -1
}

// list.find(item => item.toLowerCase() === s.toLowerCase()) as an index, or -1
fn find_fold(list: &[String], s: &str) -> i64 {
    let mut k = 0;
    while k < list.len() {
        if eq_fold(&list[k], s) {
            return k as i64;
        }
        k += 1;
    }
    -1
}

// the matched candidate's index, or -1 (undefined). The exact forms search `all`; a hit maps to the first candidate
// with that id (none: -1, the server is not swapped for another).
pub fn match_server(reference: &str, cand_ids: &[String], cand_labels: &[String], all_ids: &[String],
                    all_labels: &[String], all_slugs: &[String]) -> i64 {
    let mut exact = find_eq(all_ids, reference);
    if exact < 0 {
        exact = find_eq(all_labels, reference);
    }
    if exact < 0 {
        exact = find_eq(all_slugs, reference);
    }
    if exact < 0 {
        exact = find_fold(all_labels, reference);
    }
    if exact >= 0 {
        return find_eq(cand_ids, &all_ids[exact as usize]);
    }
    only_match(cand_labels, reference)
}

// onlyMatch(candidates, item => item.label.toLowerCase().includes(lower)): the one index, or -1 for none or two and
// more. The TS filters the whole list; the count is all it reads, so the loop stops at the second hit.
fn only_match(labels: &[String], reference: &str) -> i64 {
    let mut found: i64 = -1;
    let mut k = 0;
    while k < labels.len() {
        if contains_fold(&labels[k], reference) {
            if found >= 0 {
                return -1;
            }
            found = k as i64;
        }
        k += 1;
    }
    found
}

// ---------------------------------------------------------------- firstLineOf
// the ASCII part of the JS `trim()` set (KD-1: JS also trims the Unicode spaces)
fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

// d[lo..hi] cut to `limit` UTF-16 units: a byte that is not a continuation byte starts a char of one unit, two from a
// 4-byte lead. A pair that does not fit whole is left out (KD-3: `slice` keeps its high half).
fn cut_units(d: &str, lo: usize, hi: usize, limit: i64) -> String {
    let b = d.as_bytes();
    let mut units: i64 = 0;
    let mut k = lo;
    while k < hi {
        let c = b[k];
        if c < 128 || c >= 192 {
            let mut u: i64 = 1;
            if c >= 240 {
                u = 2;
            }
            if units + u > limit {
                return d[lo..k].to_string();
            }
            units += u;
        }
        k += 1;
    }
    d[lo..hi].to_string()
}

// description.split(/\r?\n/).find(item => item.trim()) ?? '', then trim and slice(0, GATEWAY_DESCRIPTION_CHARS).
// Each line is the run up to a `\n` without the `\r` right before it.
pub fn first_line_of(description: &str) -> String {
    let b = description.as_bytes();
    let mut start = 0;
    while start <= b.len() {
        let mut end = start;
        while end < b.len() && b[end] != 10 {
            end += 1;
        }
        let mut lo = start;
        let mut hi = end;
        if end < b.len() && hi > lo && b[hi - 1] == 13 {
            hi -= 1;
        }
        while lo < hi && is_space(b[lo]) {
            lo += 1;
        }
        while hi > lo && is_space(b[hi - 1]) {
            hi -= 1;
        }
        if lo < hi {
            return cut_units(description, lo, hi, gateway_description_chars());
        }
        if end == b.len() {
            return String::new();
        }
        start = end + 1;
    }
    String::new()
}
