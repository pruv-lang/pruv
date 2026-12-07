#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BState {
    Open,
    Halted,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counter {
    Time,
    Delegations,
    Commands,
    Reviews,
    Checks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargeVerdict {
    Pass,
    Refuse(Counter),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockStep {
    Keep,
    Settle,
    Begin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmStep {
    NoTimer,
    FireNow,
    Wait(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FireStep {
    Ignore,
    Rearm,
    Halt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    One,
    Two,
    Four,
    Eight,
    Unlimited,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    User,
    Schedule,
    Direct,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachStep {
    Reuse,
    OpenNew,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserStep {
    Attach,
    OpenNew,
    Replace,
    ReplaceAndCarry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Quiet,
    UserEnd,
    UserMessage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Extend,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decide {
    NotFound,
    NotHalted,
    Extended,
    Ended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardErr {
    Fine,
    Missing,
    Deliverable,
    DoneLines,
    TargetsBad,
    VerifyBad,
    Conflicts,
    StateBad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub time_minutes: i64,
    pub delegations: i64,
    pub commands: i64,
    pub reviews: i64,
    pub checks: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Used {
    pub active_ms: i64,
    pub delegations: i64,
    pub commands: i64,
    pub reviews: i64,
    pub checks: i64,
    pub tools: i64,
    pub failures: i64,
    pub retries: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub state: BState,
    pub unlimited: bool,
    pub limits: Limits,
    pub used: Used,
    pub halt_reason: Option<Counter>,
    pub ended_quiet: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Charge {
    pub delegations: i64,
    pub commands: i64,
    pub reviews: i64,
    pub checks: i64,
    pub retries: i64,
}

#[derive(Debug, Clone)]
pub struct Run {
    pub key: String,
    pub waiting: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unit {
    pub time_minutes: i64,
    pub delegations: i64,
    pub commands: i64,
    pub reviews: i64,
    pub checks: i64,
    pub default_unlimited: bool,
}

#[derive(Debug, Clone)]
pub struct Verify {
    pub label: String,
    pub status: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Targets {
    pub present: bool,
    pub confirmed: i64,
    pub candidate: i64,
    pub unknown: i64,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Closed {
    pub state: BState,
    pub how: End,
    pub at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub lo: usize,
    pub hi: usize,
    pub units: usize,
}

pub fn is_halted(state: Option<BState>) -> bool {
    match state {
        Some(value) => value == BState::Halted,
        None => false,
    }
}

pub fn attach(state: Option<BState>) -> AttachStep {
    match state {
        Some(value) => {
            if value != BState::Closed {
                return AttachStep::Reuse;
            }
        }
        None => {}
    }
    AttachStep::OpenNew
}

pub fn user_message_step(state: Option<BState>, origin: Origin) -> UserStep {
    match state {
        Some(value) => {
            if value == BState::Open {
                return UserStep::Attach;
            }
            if value == BState::Closed {
                return UserStep::OpenNew;
            }
        }
        None => {
            return UserStep::OpenNew;
        }
    }
    if origin == Origin::Schedule {
        return UserStep::Replace;
    }
    UserStep::ReplaceAndCarry
}

pub fn reopen_ok(found: bool, state: BState, ended_quiet: bool) -> bool {
    found && state == BState::Closed && ended_quiet
}

pub fn close(how: End, now: i64) -> Closed {
    Closed { state: BState::Closed, how, at: now }
}

pub fn halt_ok(found: bool, state: BState) -> bool {
    found && state == BState::Open
}

pub fn close_ok(state: BState, runs: usize, quiet: bool) -> bool {
    state == BState::Open && runs == 0 && quiet
}

pub fn has_card(found: bool, card: bool) -> bool {
    found && card
}

// Refuse the first over-limit counter before applying any usage.
pub fn charge_verdict(b: Budget, what: Charge) -> ChargeVerdict {
    if b.state == BState::Closed {
        return ChargeVerdict::Pass;
    }
    if b.state == BState::Halted {
        return ChargeVerdict::Refuse(b.halt_reason.unwrap_or(Counter::Delegations));
    }
    if !b.unlimited {
        if what.delegations > 0 && b.used.delegations + what.delegations > b.limits.delegations {
            return ChargeVerdict::Refuse(Counter::Delegations);
        }
        if what.commands > 0 && b.used.commands + what.commands > b.limits.commands {
            return ChargeVerdict::Refuse(Counter::Commands);
        }
        if what.reviews > 0 && b.used.reviews + what.reviews > b.limits.reviews {
            return ChargeVerdict::Refuse(Counter::Reviews);
        }
        if what.checks > 0 && b.used.checks + what.checks > b.limits.checks {
            return ChargeVerdict::Refuse(Counter::Checks);
        }
    }
    ChargeVerdict::Pass
}

pub fn charged(b: Budget, what: Charge) -> Used {
    if b.state != BState::Open || charge_verdict(b, what) != ChargeVerdict::Pass {
        return b.used;
    }
    Used {
        active_ms: b.used.active_ms,
        delegations: b.used.delegations + what.delegations,
        commands: b.used.commands + what.commands,
        reviews: b.used.reviews + what.reviews,
        checks: b.used.checks + what.checks,
        tools: b.used.tools,
        failures: b.used.failures,
        retries: b.used.retries + what.retries,
    }
}

pub fn note_failure(used: Used, found: bool) -> Used {
    if !(found) {
        return used;
    }
    Used {
        active_ms: used.active_ms,
        delegations: used.delegations,
        commands: used.commands,
        reviews: used.reviews,
        checks: used.checks,
        tools: used.tools,
        failures: used.failures + 1,
        retries: used.retries,
    }
}

pub fn note_tool(used: Used, found: bool, seen: bool) -> Used {
    if !(found && !seen) {
        return used;
    }
    Used {
        active_ms: used.active_ms,
        delegations: used.delegations,
        commands: used.commands,
        reviews: used.reviews,
        checks: used.checks,
        tools: used.tools + 1,
        failures: used.failures,
        retries: used.retries,
    }
}

pub fn clock_step(state: BState, runs: &[Run], since: Option<i64>) -> ClockStep {
    let mut consuming = false;
    if state == BState::Open {
        let mut i: usize = 0;
        while i < runs.len()
        {
            consuming = consuming || !runs[i].waiting;
            i = i + 1;
        }
    }
    if consuming == since.is_some() {
        return ClockStep::Keep;
    }
    if consuming {
        return ClockStep::Begin;
    }
    ClockStep::Settle
}

pub fn arm_step(unlimited: bool, time_minutes: i64, active_ms: i64) -> ArmStep {
    if unlimited {
        return ArmStep::NoTimer;
    }
    let left: i64 = time_minutes * 60000 - active_ms;
    if left <= 0 {
        return ArmStep::FireNow;
    }
    ArmStep::Wait(left)
}

pub fn fire_step(state: BState, unlimited: bool, active_ms: i64, time_minutes: i64, runs: usize) -> FireStep {
    if state != BState::Open || unlimited {
        return FireStep::Ignore;
    }
    if active_ms < time_minutes * 60000 && runs > 0 {
        return FireStep::Rearm;
    }
    FireStep::Halt
}

pub fn settle_added(now: i64, since: Option<i64>) -> i64 {
    match since {
        Some(start) => {
            if now > start {
                return now - start;
            }
        }
        None => {}
    }
    0
}

fn size_times(size: Option<Size>) -> i64 {
    match size {
        Some(value) => {
            if value == Size::Two {
                return 2;
            }
            if value == Size::Four {
                return 4;
            }
            if value == Size::Eight {
                return 8;
            }
        }
        None => {}
    }
    1
}

pub fn opened_unlimited(unit: Unit, size: Option<Size>) -> bool {
    match size {
        Some(value) => value == Size::Unlimited,
        None => unit.default_unlimited,
    }
}

pub fn opened_limits(unit: Unit, size: Option<Size>) -> Limits {
    let times = size_times(size);
    Limits {
        time_minutes: times * unit.time_minutes,
        delegations: times * unit.delegations,
        commands: times * unit.commands,
        reviews: times * unit.reviews,
        checks: times * unit.checks,
    }
}

fn max_limit(a: i64, b: i64) -> i64 {
    if a >= b {
        return a;
    }
    b
}

// Some(old limits) still reports a change when first switching to unlimited.
pub fn raised(state: BState, unlimited: bool, limits: Limits, unit: Unit, size: Size) -> Option<Limits> {
    if state == BState::Closed || size == Size::One {
        return None;
    }
    if size == Size::Unlimited {
        if unlimited {
            return None;
        }
        return Some(limits);
    }
    let scaled = opened_limits(unit, Some(size));
    let next = Limits {
        time_minutes: max_limit(limits.time_minutes,
        scaled.time_minutes),
        delegations: max_limit(limits.delegations,
        scaled.delegations),
        commands: max_limit(limits.commands,
        scaled.commands),
        reviews: max_limit(limits.reviews,
        scaled.reviews),
        checks: max_limit(limits.checks,
        scaled.checks),
    };
    if next.time_minutes != limits.time_minutes || next.delegations != limits.delegations || next.commands != limits.commands || next.reviews != limits.reviews || next.checks != limits.checks {
        return Some(next);
    }
    None
}

pub fn extended_limits(limits: Limits, unit: Unit, size: Option<Size>) -> Limits {
    if size == Some(Size::Unlimited) {
        return limits;
    }
    let scaled = opened_limits(unit, size);
    Limits {
        time_minutes: limits.time_minutes + scaled.time_minutes,
        delegations: limits.delegations + scaled.delegations,
        commands: limits.commands + scaled.commands,
        reviews: limits.reviews + scaled.reviews,
        checks: limits.checks + scaled.checks,
    }
}

pub fn raise_resettle(unlimited: bool, before: Limits, after: Limits, since: Option<i64>) -> bool {
    !unlimited && since.is_some() && after.time_minutes > before.time_minutes
}

pub fn decide_step(state: Option<BState>, choice: Choice) -> Decide {
    match state {
        Some(value) => {
            if value != BState::Halted {
                return Decide::NotHalted;
            }
        }
        None => {
            return Decide::NotFound;
        }
    }
    if choice == Choice::Extend {
        return Decide::Extended;
    }
    Decide::Ended
}

// ECMAScript WhiteSpace and LineTerminator code points, encoded as UTF-8.
fn space_at(t: &str, i: usize) -> usize {
    let c: u8 = t.as_bytes()[i];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if t.len() - i >= 2 && c == 194 && t.as_bytes()[i + 1] == 160 {
        return 2;
    }
    if t.len() - i >= 3 {
        let d: u8 = t.as_bytes()[i + 1];
        let e: u8 = t.as_bytes()[i + 2];
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((e >= 128 && e <= 138) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191) {
                return 3;
            }
    }
    0
}

// Track the last non-space byte and its UTF-16 length in a single scan.
// An astral code point gets its second unit on its first continuation byte.
pub fn text_span(t: &str) -> Span {
    let mut lo: usize = 0;
    let mut hi: usize = 0;
    let mut i: usize = 0;
    let mut units: usize = 0;
    let mut through_end: usize = 0;
    while i < t.len() {
        let space: usize = space_at(t, i);
        if space > 0 {
            if hi == 0 { lo = lo + space; }
            else { through_end = through_end + 1; }
            i = i + space;
        } else {
            let c: u8 = t.as_bytes()[i];
            if c < 128 || c >= 192 {
                through_end = through_end + 1;
            } else if i > 0 && t.as_bytes()[i - 1] >= 240 {
                through_end = through_end + 1;
            }
            i = i + 1;
            hi = i;
            units = through_end;
        }
    }
    if hi == 0 {
        return Span { lo, hi: lo, units: 0 };
    }
    Span { lo, hi, units }
}

pub fn valid_text(t: &str) -> bool {
    let span: Span = text_span(t);
    span.units >= 1 && span.units <= 300
}

fn utf16_at_most_300(t: &str) -> bool {
    let mut i: usize = 0;
    let mut count: usize = 0;
    while i < t.len() {
        let c: u8 = t.as_bytes()[i];
        if c < 128 || c >= 192 { count = count + 1; }
        if c >= 240 { count = count + 1; }
        if count > 300 {
            return false;
        }
        i = i + 1;
    }
    true
}

pub fn valid_lines(lines: &[String], min: usize, max: usize) -> bool {
    if lines.len() < min || lines.len() > max {
        return false;
    }
    let mut i: usize = 0;
    while i < lines.len() {
        if !valid_text(&lines[i]) {
            return false;
        }
        i = i + 1;
    }
    true
}

fn same(t: &str, word: &str) -> bool {
    t == word
}

fn verify_status(t: &str) -> bool {
    same(t, "planned") || same(t, "done") || same(t, "skipped")
}

fn card_state(t: &str) -> bool {
    same(t, "working") || same(t, "done") || same(t, "waiting-user") || same(t, "blocked")
}

// The host provides found=false for a missing or closed budget.
pub fn check_card(
    found: bool,
    deliverable: &Option<String>,
    done: &[String],
    targets: &Targets,
    verify: &[Verify],
    conflicts: &[String],
    state_text: &Option<String>,
) -> CardErr {
    if !found {
        return CardErr::Missing;
    }
    match deliverable {
        Some(text) if valid_text(text) => {}
        _ => return CardErr::Deliverable,
    }
    if !valid_lines(done, 1, 5) {
        return CardErr::DoneLines;
    }
    if targets.present {
        let invalid_note = targets.note.as_deref().is_some_and(|note| !utf16_at_most_300(note));
        if targets.confirmed < 0 || targets.candidate < 0 || targets.unknown < 0 || invalid_note {
            return CardErr::TargetsBad;
        }
    }
    if verify.len() > 5 {
        return CardErr::VerifyBad;
    }
    for item in verify {
        if !valid_text(&item.label) || !item.status.as_deref().is_some_and(verify_status) {
            return CardErr::VerifyBad;
        }
    }
    if !valid_lines(conflicts, 0, 5) {
        return CardErr::Conflicts;
    }
    if state_text.as_deref().is_some_and(|state| !card_state(state)) {
        return CardErr::StateBad;
    }
    CardErr::Fine
}
