// LMAP-EF hand Rust: the decision half of Lair 654d6c67 src/backend/branch-create.ts (createBranchRequest),
// src/backend/branch-copy.ts (branchStartRefusal, branchCopyEnd, branchFill, the decisions of copiedTurnOf and
// copiedCompactions) and src/backend/web-refusal.ts (webRefusalKind). The host keeps the async plumbing, the store,
// the git lookups, structuredClone, randomUUID and the wire texts (README.md "Entries").
// Codes: turn status running 0, waiting-approval 1, stopping 2, completed 3, failed 4, interrupted 5, unknown 6;
// engine -1 none, the ENGINE_IDS position 0..9, 10 an unknown non-empty id, 11 the empty string;
// branch kind rewind 0, edit 1, regenerate 2, compare 3; mode code 0 absent, 1 execute, 2 another mode.
// The String-map pieces (remap_cites, compaction_keep_code) are in the same file here; Pruv keeps them in maps/.
#![allow(dead_code)]
use std::collections::{HashMap, HashSet};

// ---------------------------------------------------------------- engines.ts isAcpEngine (copied from bench/l3/engblock)
pub fn is_acp_engine(engine: i64) -> bool {
    let codes: [i64; 6] = [4, 5, 6, 7, 8, 9];
    let mut k = 0;
    while k < 6 {
        if engine == codes[k] {
            return true;
        }
        k += 1;
    }
    false
}

// ---------------------------------------------------------------- records.ts copiedTurn (copied from bench/l3/threadslot)
// Boolean(turn.copiedFrom || turn.imported): the host passes the JS truthiness of each `unknown` field
pub fn copied_turn(has_copied_from: bool, has_imported: bool) -> bool {
    has_copied_from || has_imported
}

// ---------------------------------------------------------------- requests/common.ts RUNNING
pub fn running(status: i64) -> bool {
    status == 0 || status == 1 || status == 2
}

// ---------------------------------------------------------------- text
// Units a byte adds: 0 for a continuation byte, 2 for a 4-byte lead (a surrogate pair), else 1.
fn width(c: u8) -> i64 {
    if c >= 128 && c < 192 {
        return 0;
    }
    if c >= 240 {
        return 2;
    }
    1
}

// `!s.trim()`: every byte is ASCII white space (9..13, 32). KD-1: Unicode white space is not blank here.
pub fn blank(s: &str) -> bool {
    let b = s.as_bytes();
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if c != 32 && (c < 9 || c > 13) {
            return false;
        }
        k += 1;
    }
    true
}

// The byte end of `s.slice(0, max)` (UTF-16 units). KD-2: a cut inside a surrogate pair drops the whole character.
pub fn cut_end(s: &str, max: i64) -> i64 {
    let b = s.as_bytes();
    let mut n = 0;
    let mut k = 0;
    while k < b.len() {
        let w = width(b[k]);
        if w > 0 && n + w > max {
            return k as i64;
        }
        n += w;
        k += 1;
    }
    b.len() as i64
}

// ---------------------------------------------------------------- branch-copy.ts
// branchStartRefusal (58): 0 none, 1 copied, 2 running
pub fn branch_start_refusal(whole: bool, status: i64, copied: bool) -> i64 {
    if !whole {
        if copied {
            return 1;
        }
        return 0;
    }
    if running(status) {
        return 2;
    }
    0
}

// branchCopyEnd (64)
pub fn branch_copy_end(whole: bool, at: i64) -> i64 {
    if whole {
        return at + 1;
    }
    at
}

// branchFill (72): text source (0 none, 1 the input text, 2 the turn prompt) + 4 when attachments fill
pub fn branch_fill_code(whole: bool, sending: bool, kind: i64, has_text: bool, has_attachments: bool, attachments: bool) -> i64 {
    if sending || whole {
        return 0;
    }
    let mut text = 0;
    if has_text {
        text = 1;
    } else if kind == 0 {
        text = 2;
    }
    let mut fill = kind == 0;
    if has_attachments {
        fill = attachments;
    }
    if fill {
        return text + 4;
    }
    text
}

// copiedTurnOf (25-26): the copied status; 7 = unknown and stamp unknownResolvedAt now
pub fn copied_status(status: i64, resolved: bool) -> i64 {
    if running(status) {
        return 5;
    }
    if status == 6 && !resolved {
        return 7;
    }
    status
}

// ---------------------------------------------------------------- web-refusal.ts webRefusalKind (8)
// sites_cap: -1 no capabilities.web, 0 sites 'none', 1 another value. Result 0 none, 1 acp, 2 engine.
pub fn web_refusal_kind(engine: i64, sites_cap: i64, sites: i64, off: bool) -> i64 {
    if sites == 0 || off {
        return 0;
    }
    if sites_cap == 1 {
        return 0;
    }
    if is_acp_engine(engine) {
        return 1;
    }
    2
}

// ---------------------------------------------------------------- branch-create.ts
// `engine ?? 'codex'`
pub fn engine_or_codex(engine: i64) -> i64 {
    if engine == -1 {
        return 0;
    }
    engine
}

// line 76: `compare ? request.engine ?? source.engine : source.engine`
pub fn pick_engine(compare: bool, req_engine: i64, src_engine: i64) -> i64 {
    if compare && req_engine != -1 {
        return req_engine;
    }
    src_engine
}

// line 78
pub fn same_engine(engine: i64, src_engine: i64) -> bool {
    engine_or_codex(engine) == engine_or_codex(src_engine)
}

// Lines 64-104 in the TS order. op_bad: the host's restore-op lookup failed (67-69). asked_mode: the code of
// `atTurn.execution?.mode ?? source.mode`; asked_refused / repro_refused: deps.modeRefusal answered for that mode;
// found / top / commit / workspace: the compare-run lookups (98-102). Result: 0 none, 1 copied, 2 running, 3 restore op,
// 4 engine unknown, 5 asked mode, 6 web acp, 7 web engine, 8 repro mode, 9 compareRunUnavailable, 10 compareRunNotGit,
// 11 compareRunCommitGone, 12 noWorkspace.
pub fn branch_refusal_code(whole: bool, status: i64, copied: bool, op_bad: bool, kind: i64, req_engine: i64,
                           src_engine: i64, assistant: bool, asked_mode: i64, asked_refused: bool, sites_cap: i64,
                           sites: i64, off: bool, repro: bool, repro_mode: i64, repro_refused: bool, found: bool,
                           top: bool, commit: bool, workspace: bool) -> i64 {
    let start = branch_start_refusal(whole, status, copied);
    if start != 0 {
        return start;
    }
    if op_bad {
        return 3;
    }
    let compare = kind == 3;
    let engine = pick_engine(compare, req_engine, src_engine);
    if compare && engine == 10 {
        return 4;
    }
    if compare && !assistant && asked_mode == 2 && asked_refused {
        return 5;
    }
    if compare {
        let web = web_refusal_kind(engine_or_codex(engine), sites_cap, sites, off);
        if web != 0 {
            return 5 + web;
        }
    }
    if compare && repro && !assistant {
        if repro_refused {
            return 8;
        }
        if repro_mode == 1 {
            if !found {
                return 9;
            }
            if !top {
                return 10;
            }
            if !commit {
                return 11;
            }
            if !workspace {
                return 12;
            }
        }
    }
    0
}

// line 106-107: the effort the branch keeps. 0 null, 1 request.effort, 2 source.effort. In a compare the host passes it
// to deps.keepEffort; otherwise it is the effort (`source.effort ?? null`).
pub fn keep_effort_code(compare: bool, has_req_effort: bool, same: bool, has_req_model: bool, req_model: &str,
                        src_model: &str, has_src_effort: bool) -> i64 {
    if !compare {
        if has_src_effort {
            return 2;
        }
        return 0;
    }
    if has_req_effort {
        return 1;
    }
    if same && (!has_req_model || req_model == src_model) {
        return 2;
    }
    0
}

// lines 124-129: the wanted indexes whose copy failed (copied[i] == 0) and count as refused
pub fn attach_refused(n: i64, held_back: i64, repro: bool, copied: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if copied[i as usize] == 0 && repro && i >= held_back {
            out.push(i);
        }
        i += 1;
    }
    out
}

// lines 134-137 (repro only): 0 go on, 1 attachments refused, 2 missing inputs not allowed, 3 check only
pub fn stop_code(refused: i64, missing: i64, allow_missing: bool, check: bool) -> i64 {
    if refused > 0 {
        return 1;
    }
    if missing > 0 && !allow_missing {
        return 2;
    }
    if check {
        return 3;
    }
    0
}

// line 158
pub fn branch_input_gone(text: &str, first_attachments: i64, has_delivery: bool) -> bool {
    blank(text) && first_attachments == 0 && !has_delivery
}

// line 168: missing.slice(0, 20)
pub fn missing_kept(n: i64) -> i64 {
    if n > 20 {
        return 20;
    }
    n
}

// ` · 갈래` (U+00B7, 갈 U+AC08, 래 U+B798)
fn suffix_byte(k: i64) -> u8 {
    let b: [u8; 10] = [32, 0xc2, 0xb7, 32, 0xea, 0xb0, 0x88, 0xeb, 0x9e, 0x98];
    b[k as usize]
}

// lines 152, 170: title.replace(/ · 갈래$/, '') + ' · 갈래', cut to 120 units; a settings assistant keeps the title
pub fn branch_title(title: &str, assistant: bool) -> String {
    if assistant {
        return String::from(title);
    }
    let t = title.as_bytes();
    let mut base = t.len();
    if base >= 10 {
        let mut k = 0;
        while k < 10 && t[base - 10 + k] == suffix_byte(k as i64) {
            k += 1;
        }
        if k == 10 {
            base -= 10;
        }
    }
    let mut s = String::with_capacity(base + 10);
    s.push_str(&title[..base]);
    s.push_str(" · 갈래");
    let end = cut_end(&s, 120) as usize;
    s.truncate(end);
    s
}

// line 194: the byte end of fillText.slice(0, 50_000), -1 when the text is blank (no draft)
pub fn draft_end(text: &str) -> i64 {
    if blank(text) {
        return -1;
    }
    cut_end(text, 50000)
}

// String::from (Pruv: a Vec<String> element is passed straight to a str param)
fn own(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    o.push_str(s);
    o
}

// lines 189, 191: [...new Set([...record.sessionIds, id])] (insertion order)
pub fn merge_session_ids(ids: &[String], id: &str) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(ids.len() + 1);
    let mut i = 0;
    while i < ids.len() {
        let q = own(ids[i].as_str());
        if !seen.contains(&q) {
            out.push(own(ids[i].as_str()));
            seen.insert(q);
        }
        i += 1;
    }
    let q = String::from(id);
    if !seen.contains(&q) {
        out.push(String::from(id));
        seen.insert(q);
    }
    out
}

// ---------------------------------------------------------------- String maps (Pruv: maps/root.pruv, rs/rust only)
// `ids.get(x)` per cite in order, "" when the copy does not hold it (copied ids are UUIDs, never empty): the evidence
// cite filter and remap (35-36), web cite refs (39-43), planOf / reviseOf / plan.executionTurnId (46-48), and the
// evidence attachment id remap through attachmentIds (34)
pub fn remap_cites(ids: &HashMap<String, String>, cites: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(cites.len());
    let mut i = 0;
    while i < cites.len() {
        match ids.get(cites[i].as_str()) {
            Some(v) => out.push(String::from(v.as_str())),
            None => out.push(String::new()),
        }
        i += 1;
    }
    out
}

// copiedCompactions (82-87): 0 drop, 1 keep, 2 keep with coversTurnId. after / covers "" when absent. `covered` is the
// set of copied ids (the values of ids), so `covered.has(ids.get(covers) ?? '')` is `ids` holding covers.
pub fn compaction_keep_code(ids: &HashMap<String, String>, summary_kind: bool, restart: bool, completed: bool,
                            has_summary: bool, summary: &str, after: &str, covers: &str) -> i64 {
    if !(summary_kind && restart && completed && has_summary) || blank(summary) {
        return 0;
    }
    if after.is_empty() || !ids.contains_key(after) {
        return 0;
    }
    if !covers.is_empty() && ids.contains_key(covers) {
        return 2;
    }
    1
}
