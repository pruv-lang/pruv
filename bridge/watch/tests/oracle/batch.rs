use super::*;
pub(super) struct Batcher {
    o: Options,
    r: Rules,
    at: Option<Instant>,
    names: HashSet<Vec<u8>>,
    pending: Batch,
    pub(super) inflight: bool,
}
fn empty(count: bool) -> Batch {
    Batch {
        kind: if count { Kind::Changed } else { Kind::Names },
        names: None,
        count: 0,
        hidden: 0,
        overflow: false,
        reason: None,
    }
}
enum Decision {
    Drop,
    Hide,
    Accept,
    Rescan,
}
fn decide(path: &[u8], o: &Options, r: &Rules) -> Decision {
    classify(path, o, r, cfg!(windows))
}
pub(super) fn code(path: &[u8], o: &Options, r: &Rules, win: bool) -> i64 {
    classify(path, o, r, win) as i64
}
fn classify(path: &[u8], o: &Options, r: &Rules, win: bool) -> Decision {
    if path.is_empty() || std::str::from_utf8(path).is_err() {
        return Decision::Rescan;
    }
    let mut components = path.rsplit(|&b| b == b'/' || (win && b == b'\\'));
    let leaf = components.next().unwrap();
    if (!o.recursive && leaf.len() != path.len())
        || r.ignore_suffixes.iter().any(|s| leaf.ends_with(s))
        || r.names.as_ref().is_some_and(|n| !n.contains(path))
    {
        return Decision::Drop;
    }
    // The directory entry itself is listable. Only its descendants are hidden.
    if (r.hide_dot && leaf.starts_with(b"."))
        || components.any(|p| r.hide_components.contains(p) || (r.hide_dot && p.starts_with(b".")))
    {
        Decision::Hide
    } else {
        Decision::Accept
    }
}
impl Batcher {
    pub(super) fn new(o: Options, r: Rules) -> Self {
        Self {
            pending: empty(o.count_only),
            o,
            r,
            at: None,
            names: HashSet::new(),
            inflight: false,
        }
    }
    fn rescan(&mut self, why: Reason) {
        self.names.clear();
        self.pending.kind = Kind::Rescan;
        self.pending.reason = Some(why);
        self.pending.overflow |= why == Reason::NameCap;
    }
    pub(super) fn ingest(&mut self, e: Event, now: Instant) {
        match e {
            Event::Name(p) => match decide(&p, &self.o, &self.r) {
                Decision::Drop => return,
                Decision::Rescan => self.rescan(Reason::Nameless),
                Decision::Hide => self.pending.hidden = self.pending.hidden.saturating_add(1),
                Decision::Accept if self.o.count_only => {
                    self.pending.count = self.pending.count.saturating_add(1)
                }
                Decision::Accept if self.pending.kind == Kind::Names => {
                    self.names.insert(p);
                    if self.names.len() > self.o.max_names as usize {
                        self.rescan(Reason::NameCap)
                    }
                }
                Decision::Accept => (),
            },
            Event::Nameless => self.rescan(Reason::Nameless),
            Event::Overflow => self.rescan(Reason::OsOverflow),
            _ => unreachable!(),
        }
        let at = now.checked_add(self.o.window).unwrap_or(now);
        if self.o.trailing {
            self.at = Some(at);
        } else {
            self.at.get_or_insert(at);
        }
    }
    pub(super) fn stop(&mut self, why: Reason, now: Instant) {
        self.names.clear();
        self.pending = empty(false);
        self.pending.kind = Kind::Stopped;
        self.pending.reason = Some(why);
        self.at = Some(now);
    }
    pub(super) fn deadline(&self) -> Option<Instant> {
        if self.inflight {
            None
        } else {
            self.at
        }
    }
    pub(super) fn take(&mut self) -> Batch {
        self.at = None;
        self.inflight = true;
        let mut b = std::mem::replace(&mut self.pending, empty(self.o.count_only));
        if b.kind == Kind::Names {
            let mut bytes = Vec::with_capacity(self.names.iter().map(|n| n.len() + 1).sum());
            for name in self.names.drain() {
                if !bytes.is_empty() {
                    bytes.push(0)
                }
                bytes.extend(name)
            }
            b.names = Some(bytes)
        }
        b
    }
}

// Scalar observations of the original service and backend branches.
// Keep this side independent of generated operation codes and predicates.
pub(super) fn service_event(released: bool, event: Event) -> Option<&'static str> {
    if released {
        return None;
    }
    Some(match event {
        Event::Ready => "ready",
        Event::Stop(_) => "release",
        _ => "ingest",
    })
}

pub(super) fn send(
    closed: bool,
    mut ready: bool,
    mut inflight: bool,
    accepted: Result<bool, ()>,
    terminal: bool,
) -> Option<(bool, bool, bool)> {
    if closed {
        return None;
    }
    let is_ready = std::mem::take(&mut ready);
    if !is_ready {
        inflight = true;
    }
    if !matches!(accepted, Ok(true)) {
        inflight = false;
    }
    Some((is_ready, inflight, terminal || accepted.is_err()))
}

pub(super) fn schedule(
    slots: &[(bool, bool, Option<Instant>)],
    now: Instant,
) -> (Vec<usize>, Option<Instant>) {
    let mut due = Vec::new();
    let mut deadline = None;
    for (id, &(closed, ready, at)) in slots.iter().enumerate() {
        if closed {
            continue;
        }
        if ready {
            due.push(id);
            continue;
        }
        if let Some(at) = at {
            if at <= now {
                due.push(id)
            } else {
                deadline = Some(deadline.map_or(at, |d: Instant| d.min(at)))
            }
        }
    }
    (due, deadline)
}

pub(super) fn mount(root: &Path, path: &Path, flag: u32) -> Option<Kind> {
    if root.starts_with(path) {
        return Some(Kind::Stopped);
    }
    if path.starts_with(root) || flag & 0x0f != 0 {
        return Some(Kind::Rescan);
    }
    None
}

pub(super) fn walk_error(stage: i64, code: i64) -> Option<Event> {
    match stage {
        0 => match code {
            1..=3 => None,
            4 => Some(Event::Stop(Reason::Limit)),
            _ => Some(Event::Stop(Reason::Error)),
        },
        1 if code == 1 => None,
        1 => Some(Event::Stop(Reason::Error)),
        _ => Some(Event::Nameless),
    }
}
