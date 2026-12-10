#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Progress,
    Done,
    Failed,
    Cancelled,
    Limit,
}

#[derive(Clone, Copy)]
pub struct Entry {
    pub state: State,
    pub received: u64,
    pub total: Option<u64>,
}

pub struct List {
    pub retired: bool,
    pub matches: bool,
    pub states: Option<Vec<State>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    Progress,
    ProgressWithTotal,
    Done,
    DoneWithPath,
    Failed,
    Cancelled,
    Limit,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Tail {
    Empty,
    StillRunning,
    End,
}

pub fn file_max() -> u64 { 100 * 1024 * 1024 }

pub fn request_max() -> u64 { 200 * 1024 * 1024 }

pub fn request_files() -> usize { 20 }

pub fn over_limit(received: u64, request_total: u64) -> bool {
    received > file_max() || request_total > request_max()
}

pub fn request_bytes(entries: &[Entry]) -> u64 {
    let mut sum = 0u64;
    for entry in entries {
        let charge = match entry.state {
            State::Progress => entry.received.max(entry.total.unwrap_or(0)),
            State::Done => entry.received,
            State::Failed | State::Cancelled | State::Limit => 0,
        };
        sum = sum.saturating_add(charge);
    }
    sum
}

pub fn file_count_refused(others: &[State]) -> bool {
    let mut counted = 0usize;
    for &state in others {
        if state == State::Progress || state == State::Done {
            counted += 1;
            if counted == request_files() {
                return true;
            }
        }
    }
    false
}

pub fn any_running(states: &[State]) -> bool {
    for &state in states {
        if state == State::Progress {
            return true;
        }
    }
    false
}

pub fn droppable_lists(lists: &[List]) -> Vec<usize> {
    let mut positions = Vec::new();
    for (index, list) in lists.iter().enumerate() {
        if list.retired && !list.states.as_deref().is_some_and(any_running) {
            positions.push(index);
        }
    }
    positions
}

pub fn retire_keys(lists: &[List]) -> Vec<usize> {
    let mut positions = Vec::new();
    for (index, list) in lists.iter().enumerate() {
        if retire_key(list.states.is_some(), list.matches) {
            positions.push(index);
        }
    }
    positions
}

pub fn drop_list(retired: bool, any_progress: bool) -> bool {
    retired && !any_progress
}

pub fn retire_key(present: bool, matches: bool) -> bool {
    present && matches
}

pub fn list_tail(empty: bool, any_progress: bool) -> Tail {
    if empty { return Tail::Empty; }
    if any_progress { return Tail::StillRunning; }
    Tail::End
}

pub fn download_line(state: State, has_total: bool, has_path: bool) -> Line {
    match state {
        State::Progress if has_total => Line::ProgressWithTotal,
        State::Progress => Line::Progress,
        State::Done if has_path => Line::DoneWithPath,
        State::Done => Line::Done,
        State::Failed => Line::Failed,
        State::Cancelled => Line::Cancelled,
        State::Limit => Line::Limit,
    }
}

pub fn wait_more(wait: i64, now: u64, deadline: u64, any_progress: bool) -> bool {
    wait > 0 && any_progress && now < deadline
}
