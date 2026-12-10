#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Field { Idle, RetryMax, RetryDelay, AiDaily, MaxDepth, MaxPerRoot, MaxPerHour }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Check { Ok, CommandLength, CommandOneLine, Range(Field), DeliverSession, DeliverPrefix }
#[derive(Clone, Copy)]
pub struct Numbers { pub idle: Option<i64>, pub retry: Option<i64>, pub delay: Option<i64>, pub daily: Option<i64> }
#[derive(Clone, Copy)]
pub struct Chain { pub depth: Option<i64>, pub root: Option<i64>, pub hour: Option<i64> }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Prefix { Absent, NotText, Text }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Deliver { Absent, Given(Prefix) }
#[derive(Clone, Copy)]
pub struct Span { pub start: usize, pub end: usize }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Patch { Absent, Value, Null }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pick { Default, Stored, Patch, Removed }

pub fn command_max() -> usize {
    2000
}

pub fn session_max() -> usize {
    200
}

pub fn value_max() -> usize {
    4000
}

pub fn default_idle() -> i64 {
    120
}

pub fn default_retry_max() -> i64 {
    3
}

pub fn default_retry_delay() -> i64 {
    5
}

pub fn default_ai_daily() -> i64 {
    10
}

pub fn field_min(field: Field) -> i64 {
    match field {
        Field::Idle => 10,
        Field::RetryMax => 0,
        Field::RetryDelay => 1,
        Field::AiDaily => 0,
        Field::MaxDepth => 0,
        Field::MaxPerRoot => 1,
        Field::MaxPerHour => 1,
    }
}

pub fn field_max(field: Field) -> i64 {
    match field {
        Field::Idle => 3600,
        Field::RetryMax => 10,
        Field::RetryDelay => 3600,
        Field::AiDaily => 1000,
        Field::MaxDepth => 20,
        Field::MaxPerRoot => 1000,
        Field::MaxPerHour => 10000,
    }
}

pub fn within(value: Option<i64>, min: i64, max: i64) -> bool {
    match value {
        Some(v) => min <= v && v <= max,
        None => false,
    }
}

fn is_space(byte: u8) -> bool {
    byte == 32 || (byte >= 9 && byte <= 13)
}

fn trim_start(s: &str) -> usize {
    let mut start = 0;
    while start < s.len() && is_space(s.as_bytes()[start]) {
        start += 1;
    }
    start
}

fn trim_end(s: &str, start: usize) -> usize {
    let mut end = s.len();
    while end > start && is_space(s.as_bytes()[end - 1]) {
        end -= 1;
    }
    end
}

pub fn trim_span(s: &str) -> Span {
    let start = trim_start(s);
    let end = trim_end(s, start);
    Span { start, end }
}

fn width(byte: u8) -> usize {
    if byte >= 128 && byte <= 191 {
        return 0;
    }
    if byte >= 240 {
        return 2;
    }
    1
}

fn units(s: &str, start: usize, end: usize) -> usize {
    let mut count = 0;
    let mut i = start;
    while i < end {
        count += width(s.as_bytes()[i]);
        i += 1;
    }
    count
}

fn control_at(s: &str, i: usize, end: usize, allow_tab: bool) -> bool {
    let byte = s.as_bytes()[i];
    (byte < 32 && (byte != 9 || !allow_tab))
        || byte == 127
        || (byte == 194 && i + 1 < end && s.as_bytes()[i + 1] >= 128 && s.as_bytes()[i + 1] <= 159)
        || (byte == 226 && i + 2 < end && s.as_bytes()[i + 1] == 128
            && (s.as_bytes()[i + 2] == 168 || s.as_bytes()[i + 2] == 169))
}

fn has_control(s: &str, start: usize, end: usize, allow_tab: bool) -> bool {
    let mut i = start;
    while i < end {
        if control_at(s, i, end, allow_tab) {
            return true;
        }
        i += 1;
    }
    false
}

pub fn command_check(command: &str) -> Check {
    let start = trim_start(command);
    let end = trim_end(command, start);
    let count = units(command, start, end);
    if count < 1 || count > command_max() {
        return Check::CommandLength;
    }
    if has_control(command, start, end, true) {
        return Check::CommandOneLine;
    }
    Check::Ok
}

pub fn deliver_check(deliver: Deliver, session: &str, prefix: &str) -> Check {
    match deliver {
        Deliver::Absent => Check::Ok,
        Deliver::Given(kind) => {
            let start = trim_start(session);
            let end = trim_end(session, start);
            if start == end || units(session, start, end) > session_max()
                || has_control(session, start, end, false)
            {
                return Check::DeliverSession;
            }
            match kind {
                Prefix::Absent => Check::Ok,
                Prefix::NotText => Check::DeliverPrefix,
                Prefix::Text => {
                    if units(prefix, 0, prefix.len()) > value_max() {
                        return Check::DeliverPrefix;
                    }
                    Check::Ok
                }
            }
        }
    }
}

pub fn numbers_check(n: Numbers) -> Check {
    if !within(n.idle, field_min(Field::Idle), field_max(Field::Idle)) {
        return Check::Range(Field::Idle);
    }
    if !within(n.retry, field_min(Field::RetryMax), field_max(Field::RetryMax)) {
        return Check::Range(Field::RetryMax);
    }
    if !within(n.delay, field_min(Field::RetryDelay), field_max(Field::RetryDelay)) {
        return Check::Range(Field::RetryDelay);
    }
    if !within(n.daily, field_min(Field::AiDaily), field_max(Field::AiDaily)) {
        return Check::Range(Field::AiDaily);
    }
    Check::Ok
}

pub fn chain_check(chain: Option<Chain>) -> Check {
    match chain {
        None => Check::Ok,
        Some(c) => {
            if !within(c.depth, field_min(Field::MaxDepth), field_max(Field::MaxDepth)) {
                return Check::Range(Field::MaxDepth);
            }
            if !within(c.root, field_min(Field::MaxPerRoot), field_max(Field::MaxPerRoot)) {
                return Check::Range(Field::MaxPerRoot);
            }
            if !within(c.hour, field_min(Field::MaxPerHour), field_max(Field::MaxPerHour)) {
                return Check::Range(Field::MaxPerHour);
            }
            Check::Ok
        }
    }
}

pub fn check_all(command: &str, n: Numbers, deliver: Deliver, session: &str, prefix: &str, chain: Option<Chain>) -> Check {
    let command_result = command_check(command);
    if command_result != Check::Ok {
        return command_result;
    }
    let numbers_result = numbers_check(n);
    if numbers_result != Check::Ok {
        return numbers_result;
    }
    let deliver_result = deliver_check(deliver, session, prefix);
    if deliver_result != Check::Ok {
        return deliver_result;
    }
    chain_check(chain)
}

pub fn keep_prefix(has_prefix: bool, prefix: &str) -> bool {
    has_prefix && prefix.len() > 0
}

pub fn merge_pick(patch: Patch, has_stored: bool) -> Pick {
    match patch {
        Patch::Null => Pick::Removed,
        Patch::Value => Pick::Patch,
        Patch::Absent => {
            if has_stored {
                return Pick::Stored;
            }
            Pick::Default
        }
    }
}
