#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimState {
    Pending,
    Done,
    Failed,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventState {
    Pending,
    Waiting,
    Closed,
    Other,
}

pub fn claim_state(fresh: bool, saved: &str) -> ClaimState {
    if fresh {
        return ClaimState::Pending;
    }
    match saved {
        "done" => ClaimState::Done,
        "failed" => ClaimState::Failed,
        "unknown" => ClaimState::Unknown,
        _ => ClaimState::Pending,
    }
}

pub fn event_state(s: &str) -> EventState {
    match s {
        "pending" => EventState::Pending,
        "waiting" => EventState::Waiting,
        "closed" => EventState::Closed,
        _ => EventState::Other,
    }
}

pub fn insert_event_allowed(open_exists: bool) -> bool {
    !open_exists
}

pub fn close_events_guard(n_states: usize) -> bool {
    n_states > 0
}

pub fn close_trim_needed(closed: usize) -> bool {
    closed > 0
}

pub fn update_trim_needed(state: EventState) -> bool {
    matches!(state, EventState::Closed)
}

pub fn ai_accept_plan(fresh: bool, count: Option<u64>) -> Option<u64> {
    if !fresh {
        return None;
    }
    match count {
        Some(n) => Some(n + 1),
        None => Some(1),
    }
}

pub fn ai_used_count(count: Option<u64>) -> u64 {
    match count {
        Some(n) => n,
        None => 0,
    }
}

pub fn answer_verdict(event: Option<EventState>) -> bool {
    matches!(event, Some(EventState::Waiting))
}
