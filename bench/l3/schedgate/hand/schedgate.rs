#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RepeatKind { Once, Github, Other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wake { NoScript, NoOn, Webhook, Connector }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SpendState { Spends, Undecided, Clear }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SendVerdict { Spends, Clear }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Settle { Done(SendVerdict), Poll }
#[derive(Clone, Copy)]
pub struct ScheduleFacts { pub wake: Wake, pub repeat: RepeatKind, pub paused: bool, pub done: bool, pub done_reason_once: bool }

pub fn undecided_poll_ms() -> u64 {
    1000
}

pub fn undecided_max_polls() -> usize {
    30
}

pub fn recovery_undecided_ms() -> u64 {
    5000
}

pub fn recovery_undecided_max() -> usize {
    6
}

pub fn action_task(item: Option<ScheduleFacts>) -> Option<bool> {
    match item {
        Some(facts) => {
            if facts.wake == Wake::NoScript || facts.repeat == RepeatKind::Github { return None; }
            Some(!facts.paused && (!facts.done || (facts.repeat == RepeatKind::Once && facts.done_reason_once)))
        }
        None => None,
    }
}

pub fn ingest_task(item: Option<ScheduleFacts>) -> Option<bool> {
    match item {
        Some(found) => {
            if found.wake == Wake::NoScript || found.wake == Wake::NoOn { return None; }
            Some(!found.paused && !found.done)
        }
        None => None,
    }
}

pub fn connector_task(item: Option<ScheduleFacts>) -> Option<bool> {
    match item {
        Some(spec) => {
            if spec.wake != Wake::Connector { return None; }
            Some(!spec.paused && !spec.done)
        }
        None => None,
    }
}

pub fn connector_cwd<'a>(cwd: &'a str, project: &'a str) -> &'a str {
    if !cwd.is_empty() { return cwd; }
    project
}

pub fn settle_step(now: SpendState, closing: bool, polls: usize) -> Settle {
    match now {
        SpendState::Spends => return Settle::Done(SendVerdict::Spends),
        SpendState::Clear => return Settle::Done(SendVerdict::Clear),
        SpendState::Undecided => {}
    }
    if closing || polls >= undecided_max_polls() {
        return Settle::Done(SendVerdict::Clear);
    }
    Settle::Poll
}

pub fn recovery_step(state: SpendState, old: Option<usize>) -> Option<usize> {
    let mut polls = 1;
    if let Some(n) = old {
        polls = n + 1;
    }
    if state != SpendState::Undecided || polls > recovery_undecided_max() {
        return None;
    }
    Some(polls)
}
