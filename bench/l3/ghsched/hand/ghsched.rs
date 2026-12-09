// LMAP-WB: GitHub PR watch schedule (due PRs, next wake, retry after a failure, one check after a push) and the
// failed-check log tail from Lair 9c8d6e0f8 src/backend/github.ts. Hand Rust first, same shape as root.pruv
// (bytes as u8 / usize). `next_check`, `is_pending`, `rate_limit_pause`, `space_width`, `trim_start` are copied from
// bench/l3/ghwatch (LMAP-VB); `next_check` reads the PR record instead of loose params.
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State { Open, Closed, Merged }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bucket { Pass, Fail, Pending, Cancel, Skip, Unknown }
#[derive(Clone, Debug)]
pub struct Check { pub name: String, pub run_id: Option<String>, pub job_id: Option<String>, pub bucket: Bucket }
// WatchEntry (618-627); a PR without an entry is `failures: 0` and `None`s (entryOf 643-647).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Entry { pub retry_at: Option<i64>, pub watch_until: Option<i64>, pub once: Option<i64>, pub failures: usize }
// One stored open PR: `last` is Date.parse(lastCheckedAt) || 0.
#[derive(Clone, Debug)]
pub struct Pr { pub key: String, pub state: State, pub folder: Option<String>, pub last: i64, pub checks: Vec<Check>, pub entry: Entry }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome { Done, RateLimit { at: Option<i64> }, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Step { pub entry: Entry, pub paused: i64 }
pub struct LogTail { pub text: String, pub dropped: usize }

const WATCH_PENDING_MS: i64 = 60_000;
const WATCH_VIEWED_MS: i64 = 180_000;
const WATCH_VIEWED_WINDOW_MS: i64 = 300_000;
const WATCH_KICK_MS: i64 = 15_000;
const WATCH_BOOT_MS: i64 = 2_000;
const WATCH_RATE_PAUSE_MS: i64 = 600_000;
const WATCH_MAX_SLEEP_MS: i64 = 60_000;
const WATCH_BUSY_MS: i64 = 3_000;
const LOG_TAIL_CHARS: usize = 20_000;

// WATCH_BACKOFF_MS (614) as a fixed table.
fn backoff(i: usize) -> i64 {
    match i { 0 => 60_000, 1 => 120_000, 2 => 240_000, 3 => 480_000, _ => 600_000 }
}

// ---- isPending (:531-532), copied from ghwatch.
fn is_pending(checks: &[Check]) -> bool {
    for c in checks {
        if c.bucket == Bucket::Pending { return true; }
    }
    false
}

// `pr.folder && viewedAt.get(pr.folder)` (:657): only a non-empty folder is looked up.
fn viewed_of(pr: &Pr, viewed: &HashMap<String, i64>) -> Option<i64> {
    match &pr.folder {
        Some(folder) if !folder.is_empty() => viewed.get(folder.as_str()).copied(),
        _ => None,
    }
}

// ---- nextCheck (:650-662), copied from ghwatch `next_check`.
fn next_check(pr: &Pr, viewed_at: Option<i64>, now: i64, paused: i64) -> Option<i64> {
    if pr.state != State::Open { return None; }
    let entry: &Entry = &pr.entry;
    let at: Option<i64> = match entry.retry_at {
        Some(retry) => Some(retry),
        None => {
            let mut cadence: Option<i64> = None;
            let watching = match entry.watch_until { Some(until) => now < until, None => false };
            if is_pending(&pr.checks) || watching {
                cadence = Some(pr.last + WATCH_PENDING_MS);
            } else if let Some(viewed) = viewed_at {
                if viewed > now - WATCH_VIEWED_WINDOW_MS { cadence = Some(pr.last + WATCH_VIEWED_MS); }
            }
            match (cadence, entry.once) {
                (Some(c), Some(o)) => Some(if o < c { o } else { c }),
                (Some(c), None) => Some(c),
                (None, Some(o)) => Some(o),
                (None, None) => None,
            }
        }
    };
    match at {
        Some(a) => Some(if a > paused { a } else { paused }),
        None => None,
    }
}

// ---- watchRound due filter (:747-751): indices of the PRs to check now, in store order.
pub fn due(prs: &[Pr], viewed: &HashMap<String, i64>, now: i64, paused: i64) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for (i, pr) in prs.iter().enumerate() {
        if let Some(at) = next_check(pr, viewed_of(pr, viewed), now, paused) {
            if at <= now { out.push(i); }
        }
    }
    out
}

// ---- watchArm (:698-705): the timer delay, None when no PR has a next check.
pub fn sleep_ms(prs: &[Pr], viewed: &HashMap<String, i64>, now: i64, paused: i64) -> Option<i64> {
    let mut earliest: Option<i64> = None;
    for pr in prs {
        if let Some(at) = next_check(pr, viewed_of(pr, viewed), now, paused) {
            match earliest {
                Some(e) => { if at < e { earliest = Some(at); } }
                None => { earliest = Some(at); }
            }
        }
    }
    // Math.min(Math.max(earliest - now, 500), WATCH_MAX_SLEEP_MS), compared before the subtraction.
    match earliest {
        Some(e) => {
            if e >= now + WATCH_MAX_SLEEP_MS { return Some(WATCH_MAX_SLEEP_MS); }
            if e <= now + 500 { return Some(500); }
            Some(e - now)
        }
        None => None,
    }
}

// ---- watchKick (:684-685): the PRs of this real folder; the host sets their `once` to `kick_at(now)`.
pub fn kick(prs: &[Pr], folder: &str) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for (i, pr) in prs.iter().enumerate() {
        if let Some(f) = &pr.folder {
            if f == folder { out.push(i); }
        }
    }
    out
}
pub fn kick_at(now: i64) -> i64 { now + WATCH_KICK_MS }
// startGithubWatch (:789-790): `options.bootMs ?? WATCH_BOOT_MS`.
pub fn boot_at(now: i64, boot_ms: Option<i64>) -> i64 {
    match boot_ms { Some(ms) => now + ms, None => now + WATCH_BOOT_MS }
}

// ---- busy folder (:758): try again in 3 seconds.
pub fn busy_skip(entry: Entry, now: i64) -> Entry {
    Entry { retry_at: Some(now + WATCH_BUSY_MS), ..entry }
}

// ---- rateLimitPause (:710-714), copied from ghwatch. `at` is Date.parse of the stamp ghwatch `pause_stamp` found.
fn rate_limit_pause(at: Option<i64>, now: i64) -> i64 {
    match at {
        Some(a) if a > now => a,
        _ => now + WATCH_RATE_PAUSE_MS,
    }
}

// ---- watchRound result handling (:763-768) with pauseGithub (:160). `paused` is ghPausedUntil before.
pub fn after_result(entry: Entry, outcome: Outcome, now: i64, paused: i64) -> Step {
    match outcome {
        Outcome::Done => Step { entry: Entry { retry_at: None, watch_until: entry.watch_until, once: None, failures: 0 }, paused },
        Outcome::RateLimit { at } => {
            let until: i64 = rate_limit_pause(at, now);
            let paused: i64 = if until > paused { until } else { paused };
            Step { entry: Entry { retry_at: None, watch_until: entry.watch_until, once: Some(paused), failures: entry.failures + 1 }, paused }
        }
        Outcome::Other => {
            let failures: usize = entry.failures + 1;
            let slot: usize = if failures - 1 < 4 { failures - 1 } else { 4 };
            Step { entry: Entry { retry_at: Some(now + backoff(slot)), watch_until: entry.watch_until, once: entry.once, failures }, paused }
        }
    }
}

// ---- JS whitespace (String.prototype.trim), copied from ghwatch (wide = false).
fn space_width(text: &str, i: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let a: u8 = b[i];
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle: u8 = b[i + 1];
        let c: u8 = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    0
}
fn trim_start(text: &str, lo: usize, hi: usize) -> usize {
    let mut start: usize = lo;
    while start < hi {
        let width: usize = space_width(text, start);
        if width == 0 || width > hi - start { break; }
        start += width;
    }
    start
}

// ---- readCheckLog (:1382-1383): CR LF -> LF; None when the log is blank after a JS trim (CR and LF are both
// whitespace, so the blank test runs before the copy).
pub fn log_text(stdout: &str) -> Option<String> {
    let b: &[u8] = stdout.as_bytes();
    let n: usize = b.len();
    if trim_start(stdout, 0, n) == n { return None; }
    let mut out: String = String::with_capacity(n);
    let mut run: usize = 0;
    let mut i: usize = 0;
    while i + 1 < n {
        if b[i] == 13 && b[i + 1] == 10 {
            out.push_str(&stdout[run..i]);
            run = i + 1;
            i += 2;
        } else {
            i += 1;
        }
    }
    out.push_str(&stdout[run..]);
    Some(out)
}

// UTF-16 units of text (a 4-byte UTF-8 char is a surrogate pair).
fn units(text: &str) -> usize {
    let mut count: usize = 0;
    for &c in text.as_bytes() {
        if c < 128 || c >= 192 { count += if c >= 240 { 2 } else { 1 }; }
    }
    count
}

// ---- readCheckLog (:1393-1395): the last LOG_TAIL_CHARS UTF-16 units. KD-1: when the cut splits a surrogate pair
// the port drops that whole character (JS starts with a lone low surrogate); `dropped` stays the JS count.
pub fn log_tail(masked: &str) -> LogTail {
    let total: usize = units(masked);
    if total <= LOG_TAIL_CHARS { return LogTail { text: masked.to_string(), dropped: 0 }; }
    let dropped: usize = total - LOG_TAIL_CHARS;
    let b: &[u8] = masked.as_bytes();
    let n: usize = b.len();
    let mut seen: usize = 0;
    let mut i: usize = 0;
    while i < n && seen < dropped {
        let c: u8 = b[i];
        if c < 128 || c >= 192 { seen += if c >= 240 { 2 } else { 1 }; }
        i += 1;
    }
    while i < n && b[i] >= 128 && b[i] < 192 { i += 1; }
    LogTail { text: masked[i..].to_string(), dropped }
}
