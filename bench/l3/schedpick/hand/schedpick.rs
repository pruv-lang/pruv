// LMAP-TG: schedule decisions (Lair src/backend/schedules.ts @ 6fc47362c). Hand Rust first.
// Bytes are walked as u8 / usize (never widened to i64).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trigger { Time, CatchUp }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SkipReason { TooOld, AppOff, NotChecked }
#[derive(Clone)]
pub struct Skip { pub reason: SkipReason, pub count: usize, pub at: i64 }
#[derive(Clone)]
pub struct RunPick { pub run: bool, pub at: i64, pub trigger: Trigger, pub skipped: Vec<Skip> }
#[derive(Clone)]
pub struct OnceAt { pub y: i64, pub mo: i64, pub d: i64, pub h: i64, pub mi: i64 }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RepeatKind { Hourly, Daily, Weekdays, Weekly, Once, Github, Every, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RepeatCheck { Good, Shape, TimeShape, Minute, Weekday, OnceAt, OncePast, Seconds, Github }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LocalCheck { Good, CommandLength, CommandOneLine, Timeout }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Raw { Absent, Bad, Object }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PrecheckCheck { Absent, Invalid, RepeatOnly, CommandLength, CommandOneLine, Good }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GhEvent { Missing, PrOpened, ChecksFailed, IssueLabeled }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field { Missing, NotArray, List }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flag { Missing, False, True, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GithubCheck {
    Good, EventRequired, BaseBranchPrOnly, BaseBranchLength, LabelsCount, LabelLength, LabelsIssueOnly,
    ActorsCount, ActorLogin, DraftPrOpenedOnly, AnyoneInvalid,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StopCheck { Empty, Good, Shape, Runs, Until, When }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DoneReason { Open, Once, Count, Until, Condition }
#[derive(Clone)]
pub struct Run { pub id: i64, pub live: bool }

// runsReached: copied unchanged from bench/l3/policy (LMAP-K, Lair 657ef63e line 417).
pub fn runs_reached(max_runs: Option<i64>, started_runs: Option<i64>) -> bool {
    match max_runs {
        Some(limit) => {
            let mut started = 0;
            match started_runs {
                Some(v) => { started = v; }
                None => {}
            }
            started >= limit
        }
        None => false,
    }
}

// ---- pickRun 131-156 over a host-given, ascending due list.
pub fn pick_run(due: &[i64], next_at: i64, now: i64, prev_tick: Option<i64>, boot_at: i64, last_tick: Option<i64>) -> RunPick {
    let mut skipped: Vec<Skip> = Vec::new();
    if next_at > now {
        return RunPick { run: false, at: 0, trigger: Trigger::Time, skipped };
    }
    if next_at < now - 604_800_000 {
        skipped.push(Skip { reason: SkipReason::TooOld, count: 0, at: next_at });
    }
    let n = due.len();
    if n == 0 {
        return RunPick { run: false, at: 0, trigger: Trigger::Time, skipped };
    }
    let chosen = due[n - 1];
    let mut has_prev = false;
    let mut prev: i64 = 0;
    match prev_tick {
        Some(p) => { has_prev = true; prev = p; }
        None => { if let Some(l) = last_tick { has_prev = true; prev = l; } }
    }
    let on_time = if has_prev { chosen > prev && prev >= now - 180_000 } else { chosen >= now - 180_000 };
    let mut app_n: usize = 0;
    let mut app_at: i64 = 0;
    let mut not_n: usize = 0;
    let mut not_at: i64 = 0;
    let mut app_first = false;
    for &at in &due[..n - 1] {
        let off = at < boot_at && matches!(last_tick, Some(l) if at > l);
        if off {
            if app_n == 0 && not_n == 0 { app_first = true; }
            app_n += 1;
            app_at = at;
        } else {
            not_n += 1;
            not_at = at;
        }
    }
    if app_first {
        if app_n > 0 { skipped.push(Skip { reason: SkipReason::AppOff, count: app_n, at: app_at }); }
        if not_n > 0 { skipped.push(Skip { reason: SkipReason::NotChecked, count: not_n, at: not_at }); }
    } else {
        if not_n > 0 { skipped.push(Skip { reason: SkipReason::NotChecked, count: not_n, at: not_at }); }
        if app_n > 0 { skipped.push(Skip { reason: SkipReason::AppOff, count: app_n, at: app_at }); }
    }
    RunPick { run: true, at: chosen, trigger: if on_time { Trigger::Time } else { Trigger::CatchUp }, skipped }
}

// ---- onceMs 67-79 calendar half (ONCE :37). The host turns the parts into local ms.
fn dig(b: &[u8], i: usize) -> Option<u8> {
    let c: u8 = b[i];
    if 48 <= c && c <= 57 { Some(c - 48) } else { None }
}

pub fn once_parts(at: &str) -> Option<OnceAt> {
    let b: &[u8] = at.as_bytes();
    if b.len() != 16 || b[4] != 45 || b[7] != 45 || b[10] != 84 || b[13] != 58 { return None; }
    let (Some(y0), Some(y1), Some(y2), Some(y3)) = (dig(b, 0), dig(b, 1), dig(b, 2), dig(b, 3)) else { return None; };
    let (Some(m0), Some(m1), Some(d0), Some(d1)) = (dig(b, 5), dig(b, 6), dig(b, 8), dig(b, 9)) else { return None; };
    let (Some(h0), Some(h1), Some(i0), Some(i1)) = (dig(b, 11), dig(b, 12), dig(b, 14), dig(b, 15)) else { return None; };
    let year = y0 as i64 * 1000 + y1 as i64 * 100 + y2 as i64 * 10 + y3 as i64;
    let month = m0 as i64 * 10 + m1 as i64;
    let day = d0 as i64 * 10 + d1 as i64;
    let hour = h0 as i64 * 10 + h1 as i64;
    let minute = i0 as i64 * 10 + i1 as i64;
    if month < 1 || month > 12 || day < 1 || day > 31 || hour > 23 || i0 > 5 { return None; }
    // new Date(y, ...) maps years 0..99 to 1900+y, so getFullYear() differs and the date is refused.
    if year < 100 { return None; }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let last = match month { 2 => if leap { 29 } else { 28 }, 4 | 6 | 9 | 11 => 30, _ => 31 };
    if day > last { return None; }
    Some(OnceAt { y: year, mo: month, d: day, h: hour, mi: minute })
}

// ---- checkRepeat 317-345 (TIME :36); the host passes `onceMs(at)` and per-field Options.
fn time_ok(time: &Option<String>) -> bool {
    match time {
        Some(t) => {
            let b = t.as_bytes();
            if b.len() != 5 { return false; }
            let (h0, h1, m0, m1) = (b[0], b[1], b[3], b[4]);
            let hour = (h0 == 48 || h0 == 49) && 48 <= h1 && h1 <= 57 || h0 == 50 && 48 <= h1 && h1 <= 51;
            hour && b[2] == 58 && 48 <= m0 && m0 <= 53 && 48 <= m1 && m1 <= 57
        }
        None => false,
    }
}

pub fn check_repeat(kind: RepeatKind, object: bool, minute: Option<i64>, time: &Option<String>, day: Option<i64>,
                    once_ms: Option<i64>, seconds: Option<i64>, now: i64) -> RepeatCheck {
    if !object { return RepeatCheck::Shape; }
    match kind {
        RepeatKind::Hourly => match minute {
            Some(m) if 0 <= m && m <= 59 => RepeatCheck::Good,
            _ => RepeatCheck::Minute,
        },
        RepeatKind::Daily | RepeatKind::Weekdays => if time_ok(time) { RepeatCheck::Good } else { RepeatCheck::TimeShape },
        RepeatKind::Weekly => match day {
            Some(d) if 0 <= d && d <= 6 => if time_ok(time) { RepeatCheck::Good } else { RepeatCheck::TimeShape },
            _ => RepeatCheck::Weekday,
        },
        RepeatKind::Once => match once_ms {
            Some(ms) => if ms <= now { RepeatCheck::OncePast } else { RepeatCheck::Good },
            None => RepeatCheck::OnceAt,
        },
        RepeatKind::Github => RepeatCheck::Github,
        RepeatKind::Every => match seconds {
            Some(s) if 1 <= s && s <= 86_400 => RepeatCheck::Good,
            _ => RepeatCheck::Seconds,
        },
        RepeatKind::Other => RepeatCheck::Shape,
    }
}

// ---- JS String.prototype.trim set, UTF-16 unit count and control checks (UTF-8 byte sequences).
// space_width / space_before / trim_start / trim_end: from bench/l3/roletarget (appsettings), copied unchanged.
fn space_width(text: &str, i: usize, wide: bool) -> usize {
    let b: &[u8] = text.as_bytes();
    let a: u8 = b[i];
    // `wide` also takes the controls checkScheduleStop replaces with a space before it trims.
    if wide {
        if a < 32 || a == 127 { return 1; }
        if a == 194 && b.len() - i >= 2 && 128 <= b[i + 1] && b[i + 1] <= 159 { return 2; }
    }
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

fn space_before(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    if space_width(text, hi - 1, wide) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2, wide) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3, wide) == 3 { return 3; }
    0
}

fn trim_start(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    let mut start: usize = lo;
    while start < hi {
        let width: usize = space_width(text, start, wide);
        if width == 0 || width > hi - start { break; }
        start += width;
    }
    start
}

fn trim_end(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    let mut end: usize = hi;
    while end > lo {
        let width: usize = space_before(text, lo, end, wide);
        if width == 0 { break; }
        end -= width;
    }
    end
}

fn trimmed(text: &str) -> &str {
    let n = text.len();
    let start = trim_start(text, 0, n, false);
    let end = trim_end(text, start, n, false);
    &text[start..end]
}

// UTF-16 length from UTF-8 bytes (4-byte sequences are two units), stopping once past `cap`.
fn units_over(text: &str, cap: usize) -> bool {
    let mut units: usize = 0;
    for b in text.bytes() {
        if b < 128 || b >= 192 {
            units += if b >= 240 { 2 } else { 1 };
            if units > cap { return true; }
        }
    }
    false
}

// CONTROL (:348) with `tab_ok == false`, COMMAND_CONTROL (shared/schedules.ts:11) with `tab_ok == true`:
// [\u0000-\u001f] (minus tab if tab_ok), \u007f, \u0080-\u009f = C2 80..C2 9F,     = E2 80 A8 / A9.
fn has_control(text: &str, tab_ok: bool) -> bool {
    let b: &[u8] = text.as_bytes();
    let mut i: usize = 0;
    while i < b.len() {
        let c: u8 = b[i];
        if c < 32 { if !(tab_ok && c == 9) { return true; } }
        else if c == 127 { return true; }
        else if c == 194 && i + 1 < b.len() && 128 <= b[i + 1] && b[i + 1] <= 159 { return true; }
        else if c == 226 && i + 2 < b.len() && b[i + 1] == 128 && (b[i + 2] == 168 || b[i + 2] == 169) { return true; }
        i += 1;
    }
    false
}

// ---- checkLocalInput 495-522, command and timeout half.
fn command_check(command: &str) -> Option<LocalCheck> {
    let t = trimmed(command);
    if t.is_empty() || units_over(t, 2000) { return Some(LocalCheck::CommandLength); }
    if has_control(t, true) { return Some(LocalCheck::CommandOneLine); }
    None
}

pub fn check_local_command(command: &str, timeout: Option<i64>, timeout_bad: bool) -> LocalCheck {
    if let Some(v) = command_check(command) { return v; }
    if timeout_bad { return LocalCheck::Timeout; }
    match timeout {
        Some(s) if s < 1 || s > 3600 => LocalCheck::Timeout,
        _ => LocalCheck::Good,
    }
}

// ---- checkPrecheck 615-628.
pub fn check_precheck(raw: Raw, repeat_github: bool, command: &str) -> PrecheckCheck {
    match raw {
        Raw::Absent => return PrecheckCheck::Absent,
        Raw::Bad => return PrecheckCheck::Invalid,
        Raw::Object => {}
    }
    if repeat_github { return PrecheckCheck::RepeatOnly; }
    match command_check(command) {
        Some(LocalCheck::CommandLength) => PrecheckCheck::CommandLength,
        Some(_) => PrecheckCheck::CommandOneLine,
        None => PrecheckCheck::Good,
    }
}

// ---- checkGithubRepeat 351-389 (GITHUB_LOGIN :347, CONTROL :348).
fn login_ok(name: &str) -> bool {
    let b = name.as_bytes();
    let core = if b.len() > 5 && &b[b.len() - 5..] == b"[bot]" { b.len() - 5 } else { b.len() };
    if core < 1 || core > 39 { return false; }
    b[..core].iter().all(|&c| (48 <= c && c <= 57) || (65 <= c && c <= 90) || (97 <= c && c <= 122) || c == 45)
}

pub fn check_github_repeat(event: GhEvent, branch: &Option<String>, branch_bad: bool, labels_kind: Field,
                           labels: &[String], authors_kind: Field, authors: &[String], drafts: Flag,
                           anyone: Flag) -> GithubCheck {
    if event == GhEvent::Missing { return GithubCheck::EventRequired; }
    if branch.is_some() || branch_bad {
        if event == GhEvent::IssueLabeled { return GithubCheck::BaseBranchPrOnly; }
        match branch {
            Some(text) if !branch_bad => {
                if trimmed(text).is_empty() || units_over(text, 100) || has_control(text, false) {
                    return GithubCheck::BaseBranchLength;
                }
            }
            _ => return GithubCheck::BaseBranchLength,
        }
    }
    if event == GhEvent::IssueLabeled {
        if labels_kind != Field::List || labels.is_empty() || labels.len() > 10 { return GithubCheck::LabelsCount; }
        for item in labels {
            let t = trimmed(item);
            if t.is_empty() || units_over(t, 50) || has_control(t, false) { return GithubCheck::LabelLength; }
        }
    } else if labels_kind == Field::NotArray || (labels_kind == Field::List && !labels.is_empty()) {
        return GithubCheck::LabelsIssueOnly;
    }
    if authors_kind != Field::Missing {
        if authors_kind != Field::List || authors.len() > 20 { return GithubCheck::ActorsCount; }
        for item in authors {
            if !login_ok(trimmed(item)) { return GithubCheck::ActorLogin; }
        }
    }
    if drafts != Flag::Missing && drafts != Flag::False
        && (drafts != Flag::True || event != GhEvent::PrOpened) { return GithubCheck::DraftPrOpenedOnly; }
    if anyone != Flag::Missing && anyone != Flag::False && anyone != Flag::True { return GithubCheck::AnyoneInvalid; }
    GithubCheck::Good
}

// ---- checkScheduleStop 548-569 (SCHEDULE_STOP_RUNS_MAX :32, SCHEDULE_STOP_WHEN_MAX :33). The host reads the
// fields: `max_runs` is Some only for an integer number (`max_bad` for any other present value), `until_ms` is the
// host's Date.parse / onceMs result (None when unparseable) and `has_until` says the field is present, `when` is the
// NFC-normalized string (Some("") for a present non-string).
pub fn check_stop(raw: Raw, max_runs: Option<i64>, max_bad: bool, has_until: bool, until_ms: Option<i64>,
                  when: &Option<String>) -> StopCheck {
    match raw {
        Raw::Absent => return StopCheck::Empty,
        Raw::Bad => return StopCheck::Shape,
        Raw::Object => {}
    }
    let mut any = false;
    if max_bad { return StopCheck::Runs; }
    if let Some(r) = max_runs {
        if r < 1 || r > 999 { return StopCheck::Runs; }
        any = true;
    }
    if has_until {
        if until_ms.is_none() { return StopCheck::Until; }
        any = true;
    }
    if let Some(text) = when {
        // [\u0000-\u0008\u000b-\u001f\u007f-\u009f\u2028\u2029] become spaces, then trim: a replaced control is one unit
        // before and after, so the length is the unit count of the range left after trimming both kinds (wide).
        let n = text.len();
        let start = trim_start(text, 0, n, true);
        let end = trim_end(text, start, n, true);
        let t = &text[start..end];
        if t.is_empty() || units_over(t, 500) { return StopCheck::When; }
        any = true;
    }
    if any { StopCheck::Good } else { StopCheck::Empty }
}

// ---- sameChatUsable 540-546: the host passes the session flags.
pub fn same_chat_usable(has_session: bool, temporary: bool, terminal: bool, run_as: bool, settings_assistant: bool,
                        foreign: bool) -> bool {
    has_session && !temporary && !terminal && !run_as && !settings_assistant && !foreign
}

// ---- scheduleDoneReason 571-575 (`done` is `item.done === true`, `repeat_once` is `item.repeat.kind === 'once'`).
pub fn done_reason(done: bool, reason: DoneReason, repeat_once: bool) -> DoneReason {
    if reason != DoneReason::Open { return reason; }
    if done && repeat_once { DoneReason::Once } else { DoneReason::Open }
}

// ---- untilPassed 577-583: `until_ms` is Date.parse(stop.until) when the string is non-empty and finite, else None.
pub fn until_passed(until_ms: Option<i64>, now: i64) -> bool {
    match until_ms { Some(at) => now >= at, None => false }
}

// ---- trimRuns 705-709: keep the first 30; a live run past that replaces the 30th.
pub fn trim_runs(runs: &[Run]) -> Vec<Run> {
    let mut live: usize = runs.len();
    for (i, run) in runs.iter().enumerate() {
        if run.live { live = i; break; }
    }
    if live < 30 || live == runs.len() {
        runs[..runs.len().min(30)].to_vec()
    } else {
        let mut out = runs[..29].to_vec();
        out.push(runs[live].clone());
        out
    }
}
