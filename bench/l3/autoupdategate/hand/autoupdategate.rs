// Lair 417befa1, src/backend/engine-auto-update.ts (pure judgements only). Hand Rust shaped as the Pruv port.
// Bytes are u8, positions usize. The host keeps timers, the item map, the lane scan and every IO.

pub fn interval_ms() -> i64 { 21_600_000 }
pub fn startup_delay_ms() -> i64 { 300_000 }
pub fn soon_ms() -> i64 { 1_000 }
pub fn max_failures() -> i64 { 2 }
pub fn retry_ms() -> i64 { 5_000 }

/// `wanted(id) && engineOn(id) && read.by === 'app' && read.compare === 'newer'` (lines 77-86).
/// `engine_off` is `settings.engines[id] === false`.
pub fn eligible(settings_on: bool, engine_off: bool, engine_on: bool, by_app: bool, newer: bool) -> bool {
    if !settings_on || engine_off || !engine_on { return false; }
    by_app && newer
}

fn same_text(a: &str, b: &str) -> bool {
    let x = a.as_bytes();
    let y = b.as_bytes();
    if x.len() != y.len() { return false; }
    let mut i: usize = 0;
    while i < x.len() {
        if x[i] != y[i] { return false; }
        i += 1;
    }
    true
}

fn range_eq(s: &[u8], a: usize, b: usize, n: usize) -> bool {
    let mut i: usize = 0;
    while i < n {
        if s[a + i] != s[b + i] { return false; }
        i += 1;
    }
    true
}

fn stop_rule(has_failed: bool, count: i64, same: bool) -> bool {
    if !has_failed { return false; }
    if count < max_failures() { return false; }
    same
}

fn count_after(has_prev: bool, same: bool, prev_count: i64) -> i64 {
    if has_prev && same { prev_count + 1 } else { 1 }
}

/// `failed && failed.count >= MAX_FAILURES && failed.version === (latest ?? '')` (lines 88-91).
pub fn stopped_by_failures(has_failed: bool, fail_version: &str, fail_count: i64, latest: &str) -> bool {
    assert!(fail_count >= 0 && fail_count <= 1_000_000_000);
    stop_rule(has_failed, fail_count, same_text(fail_version, latest))
}

/// Failure counter of `fail` (line 234): same target -> count + 1, otherwise 1.
pub fn next_failure(has_prev: bool, prev_version: &str, prev_count: i64, target: &str) -> i64 {
    assert!(prev_count >= 0 && prev_count <= 1_000_000_000);
    count_after(has_prev, same_text(prev_version, target), prev_count)
}

/// `blockOf` (lines 93-98): 0 none, 1 in-use, 2 other-update. `lane_conflict` is the host's folded lane scan.
pub fn block_of(batch_active: bool, self_busy: bool, lane_conflict: bool, child_count: i64) -> i64 {
    assert!(child_count >= 0);
    if batch_active || self_busy { return 2; }
    if lane_conflict { return 2; }
    if child_count > 0 { 1 } else { 0 }
}

/// `hold` decision (lines 106-112): 0 keep (early return), else 1 + 2 (note carried) + 4 (busyCount written).
pub fn hold_code(item_state: i64, item_reason: i64, item_busy: i64, reason: i64, count: i64, carry_state: i64, carry_has_note: bool) -> i64 {
    assert!(item_state >= 0 && item_state <= 4 && item_reason >= 0 && item_reason <= 3);
    assert!(item_busy >= 0 && reason >= 1 && reason <= 3 && count >= 0 && carry_state >= 0 && carry_state <= 4);
    if item_state == 1 && item_reason == reason && ((item_busy > 0) == (count > 0)) { return 0; }
    let mut code: i64 = 1;
    if carry_has_note && carry_state >= 1 && carry_state <= 3 { code += 2; }
    if count > 0 { code += 4; }
    code
}

/// `settle` classification (lines 216-229): 1 done, 2 latest, 3 cancelled, 4 held, 5 failed with note, 6 failed no result.
pub fn settle_class(note_code: i64, ok: bool, has_text_i18n: bool, key_code: i64, win32: bool) -> i64 {
    assert!(note_code >= 0 && note_code <= 4 && key_code >= 0 && key_code <= 2);
    if note_code == 0 { return 6; }
    if ok && note_code == 1 { return 1; }
    if ok && note_code == 2 { return 2; }
    if note_code == 3 { return 3; }
    if !ok && has_text_i18n && (key_code == 1 || (key_code == 2 && win32)) { return 4; }
    5
}

/// Smoke entry: one engine over lines `<version> <o>\n` (o: f fail, u updated, h held). Returns the number of skipped lines.
pub fn replay_failures(rows: &str) -> i64 {
    let s = rows.as_bytes();
    let n = s.len();
    assert!(n <= 100_000_000);
    let mut i: usize = 0;
    let mut skipped: i64 = 0;
    let mut has = false;
    let mut vs: usize = 0;
    let mut vl: usize = 0;
    let mut count: i64 = 0;
    while i < n {
        let start = i;
        while i < n && s[i] != 32 { i += 1; }
        let len = i - start;
        let mut o: u8 = 0;
        if i < n { i += 1; }
        if i < n { o = s[i]; i += 1; }
        if i < n && s[i] == 10 { i += 1; }
        let same = has && vl == len && range_eq(s, vs, start, len);
        if stop_rule(has, count, same) {
            skipped += 1;
        } else if o == 102 {
            count = count_after(has, same, count);
            has = true;
            vs = start;
            vl = len;
        } else if o == 117 {
            has = false;
            count = 0;
        }
    }
    skipped
}
