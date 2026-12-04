// LMAP-ER hand Rust (written first; the Pruv port in ../root.pruv copies this shape). Lair 5ee126a9
// src/backend/app-action-catalog.ts, the decision half:
//   getAppAction (80)                               -> action_index
//   appActionSummary (90)                           -> summary_pick
//   VIEW_NAME (96), defaultAppActionBase (102)      -> view_prefix, base_code, has_prefix
//   CHANNEL_RANK (119), screenGrade (123)           -> channel codes (host), screen_grade
//   entryEffect (129)                               -> entry_effect
//   OUTCOME_COMMON (142), SCREEN_CODES (154), PARTIAL_APP_ACTIONS (244)
//                                                   -> outcome_word, outcome_of_row, common_outcome, screen_code,
//                                                      partial_action
//   judgeProjectFiles (160), judgeBoards (176), judgeHistoryApp (194), judgeSaves (225), judgeAppActionOutcome (254)
//                                                   -> project_files_code, boards_code, count_class, history_app_code,
//                                                      saves_code, reset_failure, error_failed, outcome_code
//   findAppActions (304)                            -> find_order, delim_len, fold, range_eq, find_in, segment_has,
//                                                      weigh, name_after, sorts_after, stable_order
// Channel codes are the CHANNEL_RANK values (request 0 .. screen 14, -1 not one of them). Outcomes: 0 done, 1 accepted,
// 2 blocked, 3 conflict, 4 partial, 5 failed, 6 unknown. The host reads the `unknown` result record into `f` (see
// outcome_code) and passes non-string string fields as "".
#![allow(dead_code)]

// ------------------------------------------------------------------ getAppAction
/// The index of the entry named `name` (the last one when names repeat, as the Map index keeps the last), -1 if none.
pub fn action_index(names: &[String], name: &str) -> i64 {
    let mut i = names.len();
    while i > 0 {
        if names[i - 1] == name {
            return (i - 1) as i64;
        }
        i -= 1;
    }
    -1
}

// ------------------------------------------------------------------ appActionSummary
/// Which text the summary shows: 0 described, 1 english, 2 doc, 3 name. A `has_` flag is "not undefined / null".
pub fn summary_pick(ko: bool, has_described: bool, has_english: bool, has_doc: bool) -> i64 {
    if has_described {
        return 0;
    }
    if !ko && has_english {
        return 1;
    }
    if has_doc {
        return 2;
    }
    3
}

// ------------------------------------------------------------------ VIEW_NAME / defaultAppActionBase
/// VIEW_NAME's prefixes, in the regex order.
pub fn view_prefix(i: usize) -> &'static str {
    if i == 0 {
        "list"
    } else if i == 1 {
        "read"
    } else if i == 2 {
        "get"
    } else if i == 3 {
        "search"
    } else if i == 4 {
        "tree"
    } else if i == 5 {
        "locate"
    } else if i == 6 {
        "find"
    } else if i == 7 {
        "status"
    } else if i == 8 {
        "preview"
    } else if i == 9 {
        "quick"
    } else {
        "open"
    }
}

/// `s` starts with `p` (bytes).
pub fn has_prefix(s: &str, p: &str) -> bool {
    let (s, p) = (s.as_bytes(), p.as_bytes());
    if p.len() > s.len() {
        return false;
    }
    let mut i = 0;
    while i < p.len() {
        if s[i] != p[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// defaultAppActionBase: 0 read, 1 change. `table_view` is the host's policy table answer for request / comments /
/// coedit / notes / boards / history / app (the kind's entry says `view`).
pub fn base_code(channel: i64, kind: &str, table_view: bool) -> i64 {
    if channel == 14 {
        return 1;
    }
    if channel == 0 || channel == 8 || channel == 9 || channel == 10 || channel == 11 || channel == 12 || channel == 13 {
        if table_view {
            return 0;
        }
        return 1;
    }
    if channel == 2 {
        if kind == "searchSessions" || kind == "sessionTurns" {
            return 0;
        }
        return 1;
    }
    let mut i = 0;
    while i < 11 {
        if has_prefix(kind, view_prefix(i)) {
            return 0;
        }
        i += 1;
    }
    if kind == "check-ignored" || kind == "scripts" || kind == "exists" {
        return 0;
    }
    1
}

// ------------------------------------------------------------------ screenGrade / entryEffect
/// -1 not a screen command, 0 closed, 1 view, 2 setting, 3 read, 4 change.
pub fn screen_grade(channel: i64, ai: &str) -> i64 {
    if channel != 14 {
        return -1;
    }
    if ai == "view" {
        return 1;
    }
    if ai == "setting" {
        return 2;
    }
    if ai == "read" {
        return 3;
    }
    if ai == "change" {
        return 4;
    }
    0
}

/// Effect 0 read, 1 low, 2 change, 3 closed. `host_effect` is appActionEffect(..).effect, used when not a screen command.
pub fn entry_effect(grade: i64, host_effect: i64) -> i64 {
    if grade < 0 {
        return host_effect;
    }
    if grade == 0 {
        return 3;
    }
    if grade == 3 {
        return 0;
    }
    if grade == 4 {
        return 2;
    }
    1
}

// ------------------------------------------------------------------ outcome tables
/// OUTCOME_COMMON's words in table order (29 rows).
pub fn outcome_word(i: usize) -> &'static str {
    if i == 0 {
        "done"
    } else if i == 1 {
        "applied"
    } else if i == 2 {
        "nothing"
    } else if i == 3 {
        "cleaned"
    } else if i == 4 {
        "undone"
    } else if i == 5 {
        "discarded"
    } else if i == 6 {
        "merged"
    } else if i == 7 {
        "synced"
    } else if i == 8 {
        "rechecked"
    } else if i == 9 {
        "written"
    } else if i == 10 {
        "trashed"
    } else if i == 11 {
        "updated"
    } else if i == 12 {
        "pass"
    } else if i == 13 {
        "scheduled"
    } else if i == 14 {
        "pending"
    } else if i == 15 {
        "accepted"
    } else if i == 16 {
        "blocked"
    } else if i == 17 {
        "stale"
    } else if i == 18 {
        "skipped"
    } else if i == 19 {
        "held"
    } else if i == 20 {
        "refused"
    } else if i == 21 {
        "conflict"
    } else if i == 22 {
        "sync-conflict"
    } else if i == 23 {
        "partial"
    } else if i == 24 {
        "recovery-needed"
    } else if i == 25 {
        "failed"
    } else if i == 26 {
        "fail"
    } else if i == 27 {
        "rolled-back"
    } else {
        "unknown"
    }
}

/// The outcome of OUTCOME_COMMON's row i.
pub fn outcome_of_row(i: usize) -> i64 {
    if i < 13 {
        return 0;
    }
    if i < 16 {
        return 1;
    }
    if i < 21 {
        return 2;
    }
    if i < 23 {
        return 3;
    }
    if i < 25 {
        return 4;
    }
    if i < 28 {
        return 5;
    }
    6
}

/// `OUTCOME_COMMON[outcome] ?? 'unknown'` (own rows only, KD-1).
pub fn common_outcome(outcome: &str) -> i64 {
    let mut i = 0;
    while i < 29 {
        if outcome == outcome_word(i) {
            return outcome_of_row(i);
        }
        i += 1;
    }
    6
}

/// SCREEN_CODES (7 rows).
pub fn screen_code(i: usize) -> &'static str {
    if i == 0 {
        "hidden"
    } else if i == 1 {
        "blocked"
    } else if i == 2 {
        "target-not-visible"
    } else if i == 3 {
        "not-ready"
    } else if i == 4 {
        "no-window"
    } else if i == 5 {
        "remote-denied"
    } else {
        "closed"
    }
}

/// PARTIAL_APP_ACTIONS (9 rows).
pub fn partial_action(i: usize) -> &'static str {
    if i == 0 {
        "app.remove-restore-leftover"
    } else if i == 1 {
        "app.remote-device-rename"
    } else if i == 2 {
        "app.remote-device-view-only"
    } else if i == 3 {
        "app.remote-device-revoke"
    } else if i == 4 {
        "app.remote-screen-off"
    } else if i == 5 {
        "app.remote-screen-kick"
    } else if i == 6 {
        "app.remote-host-rename"
    } else if i == 7 {
        "app.remote-tailscale-serve"
    } else {
        "app.remote-device-revoke-all"
    }
}

fn in_screen_codes(code: &str) -> bool {
    let mut i = 0;
    while i < 7 {
        if code == screen_code(i) {
            return true;
        }
        i += 1;
    }
    false
}

fn in_partial_actions(name: &str) -> bool {
    let mut i = 0;
    while i < 9 {
        if name == partial_action(i) {
            return true;
        }
        i += 1;
    }
    false
}

/// The outcome codes account-reset-credit maps to failed.
fn reset_failure(outcome: &str) -> bool {
    outcome == "nothingToReset" || outcome == "noCredit" || outcome == "alreadyRedeemed" || outcome == "unsupported"
        || outcome == "busy" || outcome == "unavailable"
}

// ------------------------------------------------------------------ judgeAppActionOutcome
// f (30 slots, host-read from the record): 0 is a record (non-null object, not an array), 1 ok === false,
// 2 partial === true, 3 error tag (0 undefined / null / false, 1 a string, 2 anything else), 4 enabled === true,
// 5 registered === false, 6 record.record?.enabled === true, 7 record.record?.registered === false, 8 supported === false,
// 9 isDefault === false, 10 failedCount class, 11 failed array length (-1 not an array), 12 failed key count (a
// non-array object, else 0), 13 removed class, 14 imported class, 15 accepted === false, 16 conflict tag (0 undefined /
// null, 1 true, 2 anything else), 17 consent array length (-1), 18 trashed (1 true, 2 false, 0 else), 19 'trash' in record,
// 20 comments?.failed === true, 21 conflictCount class, 22 conflicts length, 23 appliedCount class, 24 applied length,
// 25 skippedCount class, 26 skipped length, 27 addedCount class, 28 added length, 29 'outcome' in record.
// A number class is 0 not a number, 1 > 0, 2 <= 0, 3 NaN.

/// countOf(count, list) as a class: the count's class, else the list length's, else 0 (class 2).
pub fn count_class(cls: i64, list_len: i64) -> i64 {
    if cls != 0 {
        return cls;
    }
    if list_len > 0 {
        return 1;
    }
    2
}

/// `typeof error === 'string' ? error.length > 0 : error !== undefined && error !== null && error !== false`.
pub fn error_failed(tag: i64, error: &str) -> bool {
    if tag == 1 {
        return !error.is_empty();
    }
    tag == 2
}

/// judgeHistoryApp; -1 = undefined.
fn history_app_code(name: &str, f: &[i64]) -> i64 {
    if name == "history.remove-unused-files" {
        let mut failed = f[10];
        if failed == 0 {
            failed = count_class(0, f[11]);
        }
        if failed == 2 {
            return -1;
        }
        if f[13] == 1 {
            return 4;
        }
        return 5;
    }
    if name == "app.capture-shortcut-set" {
        if (f[4] == 1 && f[5] == 1) || (f[6] == 1 && f[7] == 1) {
            return 4;
        }
        return -1;
    }
    if name == "app.set-close-behavior" {
        if f[8] == 1 {
            return 5;
        }
        return -1;
    }
    if name == "app.link-handler-set" {
        if f[9] == 1 {
            return 5;
        }
        return -1;
    }
    if name == "app.records-import" {
        let failed = count_class(f[10], 0);
        if failed == 2 {
            return -1;
        }
        if f[14] == 1 {
            return 4;
        }
        return 5;
    }
    -1
}

/// judgeSaves; -1 = undefined. `actions` = results[].action (non-string "").
fn saves_code(name: &str, f: &[i64], save_kind: &str, actions: &[String]) -> i64 {
    if name == "coedit.push" {
        if f[15] == 1 {
            return 3;
        }
        return -1;
    }
    if name == "coedit.save" || name == "coedit.reload" {
        if f[16] == 1 {
            return 3;
        }
        return -1;
    }
    if name == "project-rules.write" || name == "memory.write" {
        if save_kind == "conflict" {
            return 3;
        }
        return -1;
    }
    if name == "memory.forget" {
        if f[16] != 0 {
            return 3;
        }
        return -1;
    }
    if name == "common-rules.save" || name == "common-rules.resolve" {
        if f[17] > 0 {
            return 2;
        }
        let mut i = 0;
        while i < actions.len() {
            if actions[i] == "skipped" || actions[i] == "drift" {
                return 4;
            }
            i += 1;
        }
        return -1;
    }
    -1
}

/// judgeProjectFiles; -1 = undefined.
fn project_files_code(name: &str, f: &[i64]) -> i64 {
    if name == "project-files.trash" {
        if f[18] == 2 {
            return 2;
        }
        if f[18] != 1 && f[19] == 1 {
            return 6;
        }
        return -1;
    }
    if name == "project-files.rename" {
        if f[20] == 1 {
            return 4;
        }
        return -1;
    }
    -1
}

/// judgeBoards; -1 = undefined.
fn boards_code(name: &str, f: &[i64]) -> i64 {
    if name == "boards.board-move" {
        if count_class(f[21], f[22]) == 2 {
            return -1;
        }
        if count_class(f[23], f[24]) == 1 {
            return 4;
        }
        return 3;
    }
    if name == "boards.board-attach" {
        if count_class(f[25], f[26]) == 2 {
            return -1;
        }
        if count_class(f[27], f[28]) == 1 {
            return 4;
        }
        return 5;
    }
    -1
}

/// judgeAppActionOutcome.
pub fn outcome_code(name: &str, f: &[i64], code: &str, status: &str, error: &str, save_kind: &str, outcome: &str,
                    actions: &[String]) -> i64 {
    if f[0] != 1 {
        return 0;
    }
    if has_prefix(name, "screen.") {
        if f[1] == 1 {
            if code == "unconfirmed" {
                return 6;
            }
            if in_screen_codes(code) {
                return 2;
            }
            return 5;
        }
        if status == "started" {
            return 1;
        }
        return 0;
    }
    if f[1] == 1 {
        return 5;
    }
    if name == "request.task-dry-run" && status == "accepted" {
        return 1;
    }
    if f[2] == 1 && in_partial_actions(name) {
        return 4;
    }
    if error_failed(f[3], error) {
        return 5;
    }
    if has_prefix(name, "history.") || has_prefix(name, "app.") {
        let verdict = history_app_code(name, f);
        if verdict >= 0 {
            return verdict;
        }
    }
    let save_verdict = saves_code(name, f, save_kind, actions);
    if save_verdict >= 0 {
        return save_verdict;
    }
    if f[11] > 0 || f[12] > 0 {
        return 5;
    }
    if has_prefix(name, "project-files.") {
        let verdict = project_files_code(name, f);
        if verdict >= 0 {
            return verdict;
        }
    }
    if has_prefix(name, "boards.") {
        let verdict = boards_code(name, f);
        if verdict >= 0 {
            return verdict;
        }
    }
    if f[29] == 1 {
        if name == "request.account-reset-credit" {
            if outcome == "reset" {
                return 0;
            }
            if reset_failure(outcome) {
                return 5;
            }
            return 6;
        }
        return common_outcome(outcome);
    }
    0
}

// ------------------------------------------------------------------ findAppActions
/// Byte width of a split delimiter at i (`[\s,.;:/·'"()]`), 0 if none. JS `\s`: TAB..CR, SPACE, U+00A0, U+1680,
/// U+2000..U+200A, U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF.
pub fn delim_len(q: &[u8], i: usize) -> usize {
    let c = q[i];
    if c == 32 || (c >= 9 && c <= 13) || c == 44 || c == 46 || c == 59 || c == 58 || c == 47 || c == 39 || c == 34
        || c == 40 || c == 41 {
        return 1;
    }
    let n = q.len();
    if c == 0xC2 && i + 1 < n && (q[i + 1] == 0xA0 || q[i + 1] == 0xB7) {
        return 2;
    }
    if i + 2 < n {
        let (d, e) = (q[i + 1], q[i + 2]);
        if c == 0xE1 && d == 0x9A && e == 0x80 {
            return 3;
        }
        if c == 0xE2 && d == 0x80 && ((e >= 0x80 && e <= 0x8A) || e == 0xA8 || e == 0xA9 || e == 0xAF) {
            return 3;
        }
        if c == 0xE2 && d == 0x81 && e == 0x9F {
            return 3;
        }
        if c == 0xE3 && d == 0x80 && e == 0x80 {
            return 3;
        }
        if c == 0xEF && d == 0xBB && e == 0xBF {
            return 3;
        }
    }
    0
}

/// ASCII lower case (KD-2).
pub fn fold(c: u8) -> u8 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    c
}

/// s[a..b] == t[c..d], folded.
fn range_eq(s: &[u8], a: usize, b: usize, t: &[u8], c: usize, d: usize) -> bool {
    if b - a != d - c {
        return false;
    }
    let mut k = 0;
    while k < b - a {
        if fold(s[a + k]) != fold(t[c + k]) {
            return false;
        }
        k += 1;
    }
    true
}

/// hay contains q[a..b] (folded; a word is never empty).
fn find_in(hay: &[u8], q: &[u8], a: usize, b: usize) -> bool {
    let w = b - a;
    if w > hay.len() {
        return false;
    }
    let mut p = 0;
    while p + w <= hay.len() {
        if range_eq(hay, p, p + w, q, a, b) {
            return true;
        }
        p += 1;
    }
    false
}

fn is_seg_sep(c: u8) -> bool {
    c == 46 || c == 45
}

/// One of `name.split(/[.-]/)` equals q[a..b] (folded).
fn segment_has(name: &[u8], q: &[u8], a: usize, b: usize) -> bool {
    let mut k = a;
    while k < b {
        if q[k] == 45 {
            return false;
        }
        k += 1;
    }
    let w = b - a;
    if w > name.len() {
        return false;
    }
    let mut p = 0;
    while p + w <= name.len() {
        if (p == 0 || is_seg_sep(name[p - 1])) && (p + w == name.len() || is_seg_sep(name[p + w]))
            && range_eq(name, p, p + w, q, a, b) {
            return true;
        }
        p += 1;
    }
    false
}

/// weigh(word): segment 5 else name 3, text 2, any key 1.
fn weigh(name: &str, text: &str, keys: &str, q: &[u8], a: usize, b: usize) -> i64 {
    let mut part = 0;
    if segment_has(name.as_bytes(), q, a, b) {
        part += 5;
    } else if find_in(name.as_bytes(), q, a, b) {
        part += 3;
    }
    if find_in(text.as_bytes(), q, a, b) {
        part += 2;
    }
    if find_in(keys.as_bytes(), q, a, b) {
        part += 1;
    }
    part
}

/// x > y as bytes (the name tie-break, LMAPDR-G1).
pub fn name_after(x: &str, y: &str) -> bool {
    let (x, y) = (x.as_bytes(), y.as_bytes());
    let mut i = 0;
    while i < x.len() && i < y.len() {
        if x[i] != y[i] {
            return x[i] > y[i];
        }
        i += 1;
    }
    x.len() > y.len()
}

/// a sorts after b: lower key, then the greater name.
fn sorts_after(names: &[String], key: &[i64], a: i64, b: i64) -> bool {
    let (x, y) = (key[a as usize], key[b as usize]);
    if x != y {
        return x < y;
    }
    name_after(&names[a as usize], &names[b as usize])
}

/// Array.prototype.sort is stable: a bottom-up merge sort of entry indices, the left run first on ties.
fn stable_order(order: Vec<i64>, names: &[String], key: &[i64]) -> Vec<i64> {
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
                if j >= hi || (i < mid && !sorts_after(names, key, src[i], src[j])) {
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

/// findAppActions' order: the catalog indexes it returns. Columns per entry: `names` (as stored), `texts` (the host's
/// lower-cased describe ko / en / english / doc join), `keys` (lower-cased param names joined with ' '), `channels`
/// (CHANNEL_RANK code or -1), `described` (1 in DESCRIBED_APP_ACTIONS). `limit` is the host's Math.floor(limit).
pub fn find_order(query: &str, names: &[String], texts: &[String], keys: &[String], channels: &[i64], described: &[i64],
                  limit: i64) -> Vec<i64> {
    let n = names.len();
    let max = if limit < 1 { 1 } else { limit };
    let q = query.as_bytes();
    let m = q.len();
    // Tokens as (start, end) ranges over the query.
    let mut ts: Vec<i64> = Vec::new();
    let mut te: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < m {
        let d = delim_len(q, i);
        if d > 0 {
            i += d;
        } else {
            let start = i;
            i += 1;
            while i < m && delim_len(q, i) == 0 {
                i += 1;
            }
            ts.push(start as i64);
            te.push(i as i64);
        }
    }
    let t = ts.len();
    let mut out: Vec<i64> = Vec::new();
    if t == 0 {
        let mut order: Vec<i64> = Vec::new();
        let mut key: Vec<i64> = vec![0; n];
        let mut e = 0;
        while e < n {
            if channels[e] >= 0 && channels[e] <= 14 {
                order.push(e as i64);
                key[e] = (14 - channels[e]) * 2 + described[e];
            }
            e += 1;
        }
        let order = stable_order(order, names, &key);
        let total = order.len();
        let mut cur: Vec<usize> = vec![0; 15];
        let mut round = 0;
        let mut more = true;
        while round < total && (out.len() as i64) < max && more {
            more = false;
            let mut c = 0;
            while c < 15 {
                if (out.len() as i64) < max && out.len() < total {
                    let mut p = cur[c];
                    while p < total && channels[order[p] as usize] != c as i64 {
                        p += 1;
                    }
                    if p < total {
                        out.push(order[p]);
                        p += 1;
                        more = true;
                    }
                    cur[c] = p;
                }
                c += 1;
            }
            round += 1;
        }
        return out;
    }
    // Hyphen words as (start, end) ranges, token k's in wfrom[k]..wto[k]: not empty and not counted (a token, or a word
    // of an earlier token).
    let mut ws: Vec<i64> = Vec::new();
    let mut we: Vec<i64> = Vec::new();
    let mut wfrom: Vec<usize> = vec![0; t];
    let mut wto: Vec<usize> = vec![0; t];
    let mut k = 0;
    while k < t {
        let (a, b) = (ts[k] as usize, te[k] as usize);
        let before = ws.len();
        let mut s = a;
        let mut j = a;
        while j <= b {
            if j == b || q[j] == 45 {
                if j > s {
                    let mut counted = false;
                    let mut u = 0;
                    while u < t && !counted {
                        counted = range_eq(q, s, j, q, ts[u] as usize, te[u] as usize);
                        u += 1;
                    }
                    let mut v = 0;
                    while v < before && !counted {
                        counted = range_eq(q, s, j, q, ws[v] as usize, we[v] as usize);
                        v += 1;
                    }
                    if !counted {
                        ws.push(s as i64);
                        we.push(j as i64);
                    }
                }
                s = j + 1;
            }
            j += 1;
        }
        wfrom[k] = before;
        wto[k] = ws.len();
        k += 1;
    }
    let mut hits: Vec<i64> = Vec::new();
    let mut score: Vec<i64> = vec![0; n];
    let mut e = 0;
    while e < n {
        let (name, text, key) = (&names[e], &texts[e], &keys[e]);
        let mut total = 0;
        let mut hit = 0;
        let mut k = 0;
        while k < t {
            let whole = weigh(name, text, key, q, ts[k] as usize, te[k] as usize);
            let mut split = 0;
            let mut count = 0;
            let mut v = wfrom[k];
            while v < wto[k] {
                let part = weigh(name, text, key, q, ws[v] as usize, we[v] as usize);
                split += part;
                if part > 0 {
                    count += 1;
                }
                v += 1;
            }
            if whole > 0 || split > 0 {
                if whole >= split {
                    hit += 1;
                } else {
                    hit += count;
                }
            }
            if whole > split {
                total += whole;
            } else {
                total += split;
            }
            k += 1;
        }
        if hit > 0 {
            score[e] = total + hit * 3 + described[e];
            hits.push(e as i64);
        }
        e += 1;
    }
    let order = stable_order(hits, names, &score);
    let mut r = 0;
    while r < order.len() && (r as i64) < max {
        out.push(order[r]);
        r += 1;
    }
    out
}
