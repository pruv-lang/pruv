use std::cell::Cell;

pub type Pid = i64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Skip,
    OtherRunning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Parent(Pid),
    Exists(Pid),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observation {
    Parent(Pid, Option<Pid>),
    Exists(Pid, bool),
}

/// Read-only process observations. Each scripted reply is tied to a request
/// and call position. The cursor and trace are fixture state.
pub struct ProcessObservations<'a> {
    script: &'a [Observation],
    trace: &'a [Cell<Option<Request>>],
    next: Cell<usize>,
}

impl<'a> ProcessObservations<'a> {
    pub fn new(script: &'a [Observation], trace: &'a [Cell<Option<Request>>]) -> Self {
        Self { script, trace, next: Cell::new(0) }
    }

    fn observe(&self, request: Request) -> Option<Observation> {
        let index = self.next.get();
        self.trace[index].set(Some(request));
        self.next.set(index + 1);
        self.script.get(index).copied()
    }

    pub fn parent_of(&self, pid: Pid) -> Option<Pid> {
        match self.observe(Request::Parent(pid)) {
            Some(Observation::Parent(expected, parent)) if expected == pid => parent,
            _ => None,
        }
    }

    pub fn exists(&self, pid: Pid) -> bool {
        matches!(self.observe(Request::Exists(pid)), Some(Observation::Exists(expected, true)) if expected == pid)
    }

    pub fn observations(&self) -> usize {
        self.next.get()
    }
}

pub fn classify(candidate: Pid, app: Pid, processes: &ProcessObservations<'_>) -> Verdict {
    let Some(first) = processes.parent_of(candidate) else {
        return if processes.exists(candidate) {
            Verdict::OtherRunning
        } else {
            Verdict::Skip
        };
    };

    let mut at = Some(first);
    let mut checked = 0usize;
    while checked < 64 {
        let Some(parent) = at else {
            break;
        };
        if parent <= 1 {
            break;
        }
        if parent == app {
            return Verdict::Skip;
        }

        at = processes.parent_of(parent);
        checked += 1;
    }
    Verdict::OtherRunning
}
